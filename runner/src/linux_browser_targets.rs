//! Non-blocking top-level page discovery. This connection never attaches to,
//! intercepts, emulates, pauses, or resumes a document.
use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::Duration};
use tokio::{sync::{mpsc, oneshot}, task::JoinHandle};
use tokio_tungstenite::tungstenite::Message;
use super::linux_browser::{startup_endpoint_ready, startup_stage, startup_targets_enumerated};

// Feed page lifecycle changes into Developer's existing owner revision stream.
static CHANGED: tokio::sync::Notify = tokio::sync::Notify::const_new();
pub(crate) async fn changed() { CHANGED.notified().await; }

/// Set once on Chrome's process tree. Changes require a clean Chrome restart.
pub(crate) fn environment() -> Result<Vec<(String, String)>> {
    let timezone = std::env::var("DEVELOPER_BROWSER_TIMEZONE")
        .or_else(|_| std::env::var("TZ"))
        .unwrap_or_else(|_| std::fs::read_to_string("/etc/timezone")
            .unwrap_or_else(|_| "UTC".into()).trim().to_owned());
    if timezone.is_empty() || timezone.starts_with('/') || timezone.split('/').any(|p| p == "..")
        || !timezone.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
        || !Path::new("/usr/share/zoneinfo").join(&timezone).is_file()
    { bail!("BROWSER_CONFIGURATION_INVALID: configure a valid IANA timezone"); }
    let locale = std::env::var("DEVELOPER_BROWSER_LOCALE").unwrap_or_else(|_| "en-US".into());
    let locale = locale.split('.').next().unwrap_or("").replace('_', "-");
    if locale.is_empty() || !locale.split('-').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric())) {
        bail!("BROWSER_CONFIGURATION_INVALID: configure a valid browser locale");
    }
    let posix = format!("{}.UTF-8", locale.replace('-', "_"));
    Ok(vec![("TZ".into(), timezone), ("LANG".into(), posix.clone()),
        ("LC_ALL".into(), posix), ("LANGUAGE".into(), locale)])
}

/// Identity/ownership survives observer replacement, just as Chrome does.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PageOwner {
    pub session: String,
    pub turn_id: String,
    pub repository: PathBuf,
    pub project: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct OwnedPage {
    pub target: String,
    pub title: String,
    pub url: String,
    pub owner: PageOwner,
}

#[derive(Default)]
pub(crate) struct Pages {
    config: Option<PathBuf>,
    targets: HashMap<String, Value>,
    owners: HashMap<String, PageOwner>,
}
impl Pages {
    fn restore(&mut self, config: &Path) -> Result<()> {
        if self.config.is_some() { return Ok(()); }
        for workspace in crate::workspace::list(config)? {
            let Some(root) = workspace["root"].as_str() else { continue; };
            let root = Path::new(root);
            let history = crate::repository_history::RepositoryHistory::open(config, root)?;
            for (target, value) in history.browser_owners()? {
                let owner: PageOwner = serde_json::from_value(value)?;
                if owner.repository == root { self.owners.insert(target, owner); }
            }
        }
        self.config = Some(config.to_owned());
        Ok(())
    }
    fn persist_changes(&self, previous: &HashMap<String, PageOwner>) -> Result<()> {
        let Some(config) = &self.config else { return Ok(()); };
        for (target, owner) in &self.owners {
            if previous.get(target) != Some(owner) {
                crate::repository_history::RepositoryHistory::open(config, &owner.repository)?
                    .save_browser_owner(target, Some(&serde_json::to_value(owner)?))?;
            }
        }
        for (target, owner) in previous {
            if !self.owners.contains_key(target) {
                crate::repository_history::RepositoryHistory::open(config, &owner.repository)?
                    .save_browser_owner(target, None)?;
            }
        }
        Ok(())
    }
    fn inherit(&mut self) {
        loop {
            let inherited: Vec<_> = self.targets.iter().filter_map(|(id, info)| {
                if self.owners.contains_key(id) { return None; }
                let owner = self.owners.get(info["openerId"].as_str()?)?;
                Some((id.clone(), owner.clone()))
            }).collect();
            if inherited.is_empty() { break; }
            self.owners.extend(inherited);
        }
    }
    fn update(&mut self, info: Value) {
        if info["type"] == "page" && let Some(id) = info["targetId"].as_str() {
            self.targets.insert(id.to_owned(), info);
            self.inherit();
        }
    }
    fn replace(&mut self, infos: &[Value]) -> Result<()> {
        let previous = self.owners.clone();
        self.targets.clear();
        for info in infos {
            if info["type"] == "page" && let Some(id) = info["targetId"].as_str() {
                self.targets.insert(id.to_owned(), info.clone());
            }
        }
        // Retain opener ownership until reconnect rediscovery has assigned any
        // descendants created while this connection was absent.
        self.inherit();
        self.owners.retain(|id, _| self.targets.contains_key(id));
        self.persist_changes(&previous)
    }
    pub(crate) fn claim(&mut self, target: &str, owner: PageOwner) -> Result<()> {
        if self.owners.get(target).is_some_and(|current| current.session != owner.session) {
            bail!("BROWSER_PAGE_OWNERSHIP: target belongs to another Work Session");
        }
        let previous = self.owners.clone();
        self.owners.insert(target.into(), owner);
        self.inherit();
        self.persist_changes(&previous)
    }
    pub(crate) fn owned(&self, session: &str) -> HashSet<String> {
        self.owners.iter().filter(|(_, owner)| owner.session == session)
            .map(|(id, _)| id.clone()).collect()
    }
    pub(crate) fn owned_by_turn(&self, repository: &Path, session: &str, turn_id: &str) -> Vec<String> {
        self.owners.iter().filter(|(id, owner)| self.targets.contains_key(*id)
            && owner.repository == repository && owner.session == session && owner.turn_id == turn_id)
            .map(|(id, _)| id.clone()).collect()
    }
    pub(crate) fn inventory(&self) -> Vec<OwnedPage> {
        let mut pages = self.owners.iter().filter_map(|(target, owner)| {
            let info = self.targets.get(target)?;
            Some(OwnedPage {
                target: target.clone(),
                title: info["title"].as_str().unwrap_or("Developer Browser").to_owned(),
                url: info["url"].as_str().unwrap_or_default().to_owned(),
                owner: owner.clone(),
            })
        }).collect::<Vec<_>>();
        pages.sort_by(|left, right| left.owner.repository.cmp(&right.owner.repository)
            .then_with(|| left.title.cmp(&right.title)).then_with(|| left.target.cmp(&right.target)));
        pages
    }
    pub(crate) fn is_owned(&self, target: &str) -> bool { self.owners.contains_key(target) }
    fn event(&mut self, value: &Value) -> Result<()> {
        let previous = self.owners.clone();
        match value["method"].as_str() {
            Some("Target.targetCreated" | "Target.targetInfoChanged") => self.update(value["params"]["targetInfo"].clone()),
            Some("Target.targetDestroyed") => {
                if let Some(id) = value["params"]["targetId"].as_str() {
                    self.targets.remove(id);
                    self.owners.remove(id);
                }
            }
            _ => {}
        }
        self.persist_changes(&previous)
    }
}

type Reply = oneshot::Sender<Result<Vec<Value>>>;
pub(crate) struct Observer {
    requests: mpsc::UnboundedSender<Reply>,
    failure: Arc<Mutex<Option<String>>>,
    task: JoinHandle<()>,
    deadline: Duration,
    targets_changed: Arc<tokio::sync::Notify>,
}
impl Drop for Observer {
    fn drop(&mut self) { self.task.abort(); }
}
impl Observer {
    pub(crate) async fn start(config: &Path, endpoint: &str, pages: Arc<Mutex<Pages>>) -> Result<Self> {
        pages.lock().expect("Browser pages").restore(config)?;
        let observer_config = config.to_owned();
        startup_stage("cdp_endpoint_discovery");
        let deadline = Duration::from_secs(crate::core::runtime_config::RuntimeConfig::load(config)?
            .task_policy.child_call_timeout_secs);
        let base = reqwest::Url::parse(endpoint)?;
        if base.scheme() != "http" || base.host_str() != Some("127.0.0.1")
            || base.port().is_none_or(|port| port == 0) || !base.username().is_empty()
            || base.password().is_some() || base.query().is_some() || base.fragment().is_some()
        { bail!("BROWSER_CDP_INVALID: expected a nonzero loopback endpoint"); }
        let client = reqwest::Client::builder().no_proxy().timeout(deadline).build()?;
        let version: Value = client.get(base.join("/json/version")?).send().await
            .context("Chrome did not answer /json/version")?
            .error_for_status()?.json().await.context("invalid Chrome version response")?;
        startup_endpoint_ready();
        let url = reqwest::Url::parse(version["webSocketDebuggerUrl"].as_str()
            .context("BROWSER_CDP_UNAVAILABLE: browser WebSocket absent")?)?;
        if url.scheme() != "ws" || url.host_str() != Some("127.0.0.1") || url.port() != base.port()
            || !url.path().starts_with("/devtools/browser/") || !url.username().is_empty()
            || url.password().is_some() || url.query().is_some() || url.fragment().is_some()
        { bail!("BROWSER_CDP_INVALID: unexpected browser WebSocket authority"); }
        startup_stage("cdp_transport_connection");
        let (mut socket, _) = tokio::time::timeout(deadline, tokio_tungstenite::connect_async(url.as_str()))
            .await.context("BROWSER_CDP_UNAVAILABLE: observer connect deadline")??;
        // Discovery alone does not attach to or suspend any target.
        socket.send(Message::Text(json!({"id":1,"method":"Target.setDiscoverTargets","params":{"discover":true}}).to_string().into())).await?;
        let (requests, mut receiver) = mpsc::unbounded_channel::<Reply>();
        let failure = Arc::new(Mutex::new(None));
        let failed = failure.clone();
        let targets_changed = Arc::new(tokio::sync::Notify::new());
        let notify = targets_changed.clone();
        let task = tokio::spawn(async move {
            let mut next_id = 1u64;
            let mut pending: HashMap<u64, Reply> = HashMap::new();
            let result: Result<()> = async {
                loop {
                    tokio::select! {
                        reply = receiver.recv() => {
                            let Some(reply) = reply else { return Ok(()); };
                            next_id += 1;
                            pending.insert(next_id, reply);
                            socket.send(Message::Text(json!({"id":next_id,"method":"Target.getTargets","params":{}}).to_string().into())).await?;
                        }
                        message = socket.next() => {
                            match message.context("Browser observer WebSocket closed")?? {
                                Message::Text(text) => {
                                    let value: Value = serde_json::from_str(&text)?;
                                    if let Some(id) = value["id"].as_u64() {
                                        if let Some(error) = value.get("error") {
                                            bail!("Browser observer CDP rejected command {id}: {error}");
                                        }
                                        if let Some(reply) = pending.remove(&id) {
                                            let infos = value["result"]["targetInfos"].as_array()
                                                .context("Browser observer target list absent")?.clone();
                                            pages.lock().expect("Browser pages").replace(&infos)?;
                                            let _ = reply.send(Ok(infos));
                                        }
                                    } else {
                                        pages.lock().expect("Browser pages").event(&value)?;
                                        if value["method"] == "Target.targetCreated"
                                            && value["params"]["targetInfo"]["targetId"].as_str()
                                                .is_some_and(|id| pages.lock().expect("Browser pages").is_owned(id)) {
                                            let config = observer_config.clone();
                                            tokio::spawn(async move {
                                                if let Err(error) = super::linux_browser::reconcile_ended_targets(&config, None).await {
                                                    eprintln!("BROWSER_TURN_CLEANUP_FAILED: {error:#}");
                                                }
                                            });
                                        }
                                        if matches!(value["method"].as_str(), Some("Target.targetCreated" | "Target.targetInfoChanged" | "Target.targetDestroyed")) { CHANGED.notify_one(); notify.notify_waiters(); }
                                    }
                                }
                                Message::Ping(bytes) => socket.send(Message::Pong(bytes)).await?,
                                Message::Close(_) => bail!("Browser observer WebSocket closed"),
                                _ => {}
                            }
                        }
                    }
                }
            }.await;
            if let Err(error) = result {
                let message = format!("{error:#}");
                failed.lock().expect("Browser observer failure").get_or_insert_with(|| message.clone());
                notify.notify_waiters();
                for (_, reply) in pending { let _ = reply.send(Err(anyhow::anyhow!(message.clone()))); }
            }
        });
        let observer = Self { requests, failure, task, deadline, targets_changed };
        observer.initialize_targets(endpoint).await?;
        Ok(observer)
    }

    pub(crate) async fn initialize_targets(&self, endpoint: &str) -> Result<()> {
        startup_stage("target_enumeration");
        let targets = self.snapshot().await?;
        startup_endpoint_ready();
        startup_targets_enumerated();
        startup_stage("initial_target_selection");
        if targets.iter().any(|target| target["type"] == "page") {
            return Ok(());
        }

        // This is a browser-wide check. Zero tracked Work Session pages does
        // not justify opening a tab if Chrome already has a usable page.
        startup_stage("initial_target_creation");
        let url = reqwest::Url::parse(endpoint)?.join("/json/new?about:blank")?;
        reqwest::Client::builder().no_proxy().timeout(self.deadline).build()?
            .put(url).send().await?.error_for_status()
            .context("Chrome could not open its initial blank tab")?;
        if !self.snapshot().await?.iter().any(|target| target["type"] == "page") {
            bail!("Chrome did not enumerate the initial blank tab");
        }
        Ok(())
    }
    #[cfg(test)]
    pub(crate) fn disconnect_for_test(&self) {
        *self.failure.lock().expect("Browser observer failure") = Some("fixture dropped observer transport".into());
        self.task.abort();
    }

    pub(crate) fn check(&self) -> Result<()> {
        if let Some(error) = self.failure.lock().expect("Browser observer failure").as_ref() {
            bail!("BROWSER_OBSERVER_DISCONNECTED: {error}");
        }
        if self.task.is_finished() { bail!("BROWSER_OBSERVER_DISCONNECTED: observer stopped"); }
        Ok(())
    }
    pub(crate) async fn wait_closed(&self, target: &str) -> Result<Vec<Value>> {
        tokio::time::timeout(self.deadline, async {
            loop {
                // Subscribe before querying so a destruction between the query
                // and wait cannot be missed. No timer polling or repeated close.
                let changed = self.targets_changed.notified();
                tokio::pin!(changed);
                changed.as_mut().enable();
                let targets = self.snapshot().await?;
                if targets.iter().all(|info| info["targetId"].as_str() != Some(target)) {
                    return Ok(targets);
                }
                changed.await;
            }
        }).await.context("BROWSER_TAB_CLOSE_FAILED: Chrome did not destroy the target within the CDP operation deadline")?
    }

    pub(crate) async fn snapshot(&self) -> Result<Vec<Value>> {
        self.check()?;
        let (reply, response) = oneshot::channel();
        self.requests.send(reply).context("Browser observer command channel closed")?;
        match tokio::time::timeout(self.deadline, response).await {
            Ok(Ok(result)) => result,
            result => {
                let error = self.failure.lock().expect("Browser observer failure")
                    .get_or_insert_with(|| format!("Browser observer target discovery failed: {result:?}")).clone();
                self.task.abort();
                bail!("{error}");
            }
        }
    }
}

/// Diagnostic acceptance only; never a page-start or navigation barrier.
#[cfg(test)]
pub(super) fn validate(metrics: &Value) -> Result<()> {
    for key in ["screenWidth", "screenHeight", "innerWidth", "innerHeight", "outerWidth", "outerHeight"] {
        if metrics[key].as_u64().unwrap_or(0) <= 1 { bail!("BROWSER_GEOMETRY_INVALID: {key}"); }
    }
    if metrics["innerWidth"].as_u64() > metrics["outerWidth"].as_u64()
        || metrics["innerHeight"].as_u64() > metrics["outerHeight"].as_u64() {
        bail!("BROWSER_GEOMETRY_INVALID: content viewport exceeds actual window");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linux_browser_turn_ownership_keeps_prior_and_unrelated_pages() {
        let mut pages = Pages::default();
        let info = |id: &str, opener: &str| json!({"targetId":id,"type":"page","openerId":opener});
        let owner = |turn: &str| PageOwner { session:"same-session".into(), turn_id:turn.into(),
            repository:PathBuf::from("/repository"), project:None };
        pages.replace(&[info("user", ""), info("prior", ""), info("parent", "")]);
        pages.claim("prior", owner("previous-turn")).unwrap();
        pages.claim("parent", owner("current-turn")).unwrap();
        pages.update(info("nested", "popup"));
        pages.update(info("popup", "parent"));
        let owned: HashSet<_> = pages.owned_by_turn(Path::new("/repository"), "same-session", "current-turn").into_iter().collect();
        assert_eq!(owned, ["parent", "popup", "nested"].map(str::to_owned).into());
        assert!(pages.owned_by_turn(Path::new("/other"), "same-session", "current-turn").is_empty());
        assert!(pages.owned_by_turn(Path::new("/repository"), "other-session", "current-turn").is_empty());
        for id in owned { pages.event(&json!({"method":"Target.targetDestroyed","params":{"targetId":id}})); }
        assert!(pages.owned_by_turn(Path::new("/repository"), "same-session", "current-turn").is_empty());
        assert_eq!(pages.owned_by_turn(Path::new("/repository"), "same-session", "previous-turn"), vec!["prior"]);
        assert!(pages.targets.contains_key("user"));
    }

    #[test]
    fn linux_browser_ownership_follows_openers_and_survives_rediscovery() {
        let mut pages = Pages::default();
        let info = |id: &str, opener: &str| json!({"targetId":id,"type":"page","openerId":opener,"url":"http://localhost/same"});
        pages.replace(&[info("user", ""), info("other", ""), info("root", "")]);
        let owner = |session: &str, repository: &str, project: &str| PageOwner {
            session: session.into(), turn_id: "turn".into(), repository: PathBuf::from(repository), project: Some(project.into()),
        };
        pages.claim("root", owner("work", "/repo/a", "A")).unwrap();
        pages.claim("other", owner("another", "/repo/b", "B")).unwrap();
        pages.update(info("nested", "callback"));
        pages.update(info("callback", "root"));
        pages.update(json!({"targetId":"frame","type":"iframe","openerId":"root"}));
        assert_eq!(pages.owned("work"), ["root", "callback", "nested"].map(str::to_owned).into());
        pages.replace(&[info("nested", "callback"), info("callback", "root"), info("user", ""), info("other", "")]);
        assert_eq!(pages.owned("work"), ["callback", "nested"].map(str::to_owned).into());
        let inventory = pages.inventory();
        assert!(inventory.iter().filter(|page| page.owner.session == "work")
            .all(|page| page.owner.repository == PathBuf::from("/repo/a") && page.owner.project.as_deref() == Some("A")));
        assert!(pages.claim("other", owner("work", "/repo/a", "A")).is_err());
        pages.event(&json!({"method":"Target.targetDestroyed","params":{"targetId":"nested"}}));
        assert!(!pages.owned("work").contains("nested"));
    }
}
