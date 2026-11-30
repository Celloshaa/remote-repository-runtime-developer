//! Browser-wide CDP ownership. No page scripts, UA overrides, or automation overrides.
//! The transport keeps reading events while commands are pending: a popup must
//! never be lost while its parent's configuration is in flight.
use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, path::Path, sync::{Arc, Mutex}, time::Duration};
use tokio::{sync::{mpsc, oneshot}, task::JoinHandle};
use tokio_tungstenite::tungstenite::Message;

const AUTO_ATTACH: &str = "Target.setAutoAttach";
const PREFLIGHT: &str = r#"(() => {
 const canvas = document.createElement('canvas');
 const gl = canvas.getContext('webgl');
 const gl2 = document.createElement('canvas').getContext('webgl2');
 const debug = gl && gl.getExtension('WEBGL_debug_renderer_info');
 return {
  screenWidth: screen.width, screenHeight: screen.height,
  availWidth: screen.availWidth, availHeight: screen.availHeight,
  colorDepth: screen.colorDepth,
  innerWidth, innerHeight, outerWidth, outerHeight, devicePixelRatio,
  userAgent: navigator.userAgent,
  userAgentData: navigator.userAgentData ? navigator.userAgentData.toJSON() : null,
  platform: navigator.platform, language: navigator.language,
  languages: Array.from(navigator.languages),
  locale: Intl.DateTimeFormat().resolvedOptions().locale,
  timezone: Intl.DateTimeFormat().resolvedOptions().timeZone,
  webdriver: navigator.webdriver,
  webgl: !!gl, webgl2: !!gl2,
  renderer: debug ? gl.getParameter(debug.UNMASKED_RENDERER_WEBGL) : null
 };
})()"#;

#[derive(Clone)]
struct Environment {
    timezone: String,
    locale: String,
}
impl Environment {
    fn load() -> Result<Self> {
        let timezone = std::env::var("DEVELOPER_BROWSER_TIMEZONE")
            .or_else(|_| std::env::var("TZ"))
            .unwrap_or_else(|_| std::fs::read_to_string("/etc/timezone")
                .unwrap_or_else(|_| "UTC".into()).trim().to_owned());
        let locale = std::env::var("DEVELOPER_BROWSER_LOCALE")
            .unwrap_or_else(|_| "en-US".into());
        if timezone.is_empty() || timezone.starts_with('/') || timezone.split('/').any(|p| p == "..")
            || !timezone.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
            || !Path::new("/usr/share/zoneinfo").join(&timezone).is_file()
        { bail!("BROWSER_CONFIGURATION_INVALID: configure a valid IANA timezone"); }
        let locale = locale.split('.').next().unwrap_or("").replace('_', "-");
        if locale.is_empty() || !locale.split('-').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric())) {
            bail!("BROWSER_CONFIGURATION_INVALID: configure a valid browser locale");
        }
        Ok(Self { timezone, locale })
    }
}

/// Passed to the owned Chrome/display process tree, including managed restarts.
pub(crate) fn environment() -> Result<Vec<(String, String)>> {
    let env = Environment::load()?;
    let posix = format!("{}.UTF-8", env.locale.replace('-', "_"));
    Ok(vec![("TZ".into(), env.timezone), ("LANG".into(), posix.clone()),
        ("LC_ALL".into(), posix), ("LANGUAGE".into(), env.locale)])
}

// Keep the protocol code/message available for narrowly scoped recovery.
// Display remains the same as the existing diagnostic for rejected commands.
#[derive(Debug)]
struct CdpCommandError(Value);
impl std::fmt::Display for CdpCommandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Browser CDP command rejected: {}", self.0)
    }
}
impl std::error::Error for CdpCommandError {}

fn locale_override_already_active(error: &anyhow::Error) -> bool {
    error.downcast_ref::<CdpCommandError>().is_some_and(|error| {
        error.0["code"].as_i64() == Some(-32000)
            && error.0["message"].as_str() == Some("Another locale override is already in effect")
    })
}

struct Request {
    method: String,
    params: Value,
    session: Option<String>,
    reply: oneshot::Sender<Result<Value>>,
}
#[derive(Clone)]
struct Cdp {
    requests: mpsc::UnboundedSender<Request>,
    methods: Arc<HashSet<String>>,
    deadline: Duration,
}
impl Cdp {
    fn supports(&self, method: &str) -> bool { self.methods.contains(method) }
    async fn call(&self, method: &str, params: Value, session: Option<&str>) -> Result<Value> {
        #[cfg(test)]
        eprintln!("BROWSER_GUARD_COMMAND begin method={method} session={session:?}");
        let (reply, response) = oneshot::channel();
        self.requests.send(Request { method: method.into(), params,
            session: session.map(str::to_owned), reply })
            .map_err(|_| anyhow::anyhow!("BROWSER_CDP_UNAVAILABLE: supervisor transport stopped"))?;
        let result = tokio::time::timeout(self.deadline, response).await
            .with_context(|| format!("BROWSER_PREFLIGHT_FAILED: {method} exceeded provider deadline"))?
            .context("BROWSER_CDP_UNAVAILABLE: browser disconnected")?;
        #[cfg(test)]
        eprintln!("BROWSER_GUARD_COMMAND end method={method} session={session:?} ok={}", result.is_ok());
        result
    }
}

pub(crate) struct Guard {
    transport: JoinHandle<()>,
    supervisor: JoinHandle<()>,
    navigation: JoinHandle<()>,
    failure: Arc<Mutex<Option<String>>>,
}
impl Drop for Guard {
    fn drop(&mut self) { self.supervisor.abort(); self.navigation.abort(); self.transport.abort(); }
}
impl Guard {
    pub(crate) fn check(&self) -> Result<()> {
        if let Some(error) = self.failure.lock().expect("Browser guard state").as_ref() {
            bail!("BROWSER_PREFLIGHT_FAILED: {error}");
        }
        if self.transport.is_finished() || self.supervisor.is_finished() || self.navigation.is_finished() {
            bail!("BROWSER_CDP_UNAVAILABLE: browser target supervisor stopped");
        }
        Ok(())
    }

    pub(crate) async fn start(config: &Path, endpoint: &str) -> Result<Self> {
        let deadline = Duration::from_secs(crate::core::runtime_config::RuntimeConfig::load(config)?
            .task_policy.child_call_timeout_secs);
        let env = Environment::load()?;
        let base = reqwest::Url::parse(endpoint)?;
        if base.scheme() != "http" || base.host_str() != Some("127.0.0.1")
            || base.port().is_none_or(|p| p == 0) || !base.username().is_empty()
            || base.password().is_some() || base.query().is_some() || base.fragment().is_some()
        { bail!("BROWSER_CDP_INVALID: expected private nonzero loopback endpoint"); }
        let client = reqwest::Client::builder().no_proxy().timeout(deadline).build()?;
        let version: Value = client.get(base.join("/json/version")?).send().await?
            .error_for_status()?.json().await?;
        let websocket = version["webSocketDebuggerUrl"].as_str()
            .context("BROWSER_CDP_INVALID: browser WebSocket absent")?;
        let socket_url = reqwest::Url::parse(websocket)?;
        if socket_url.scheme() != "ws" || socket_url.host_str() != Some("127.0.0.1")
            || socket_url.port() != base.port() || !socket_url.path().starts_with("/devtools/browser/")
            || !socket_url.username().is_empty() || socket_url.password().is_some()
            || socket_url.query().is_some() || socket_url.fragment().is_some()
        { bail!("BROWSER_CDP_INVALID: unexpected browser WebSocket authority"); }
        // Chrome publishes its exact installed protocol; experimental methods are
        // used only when advertised, rather than inferred from a version number.
        let protocol: Value = client.get(base.join("/json/protocol")?).send().await?
            .error_for_status()?.json().await?;
        let mut methods = HashSet::new();
        if let Some(domains) = protocol["domains"].as_array() {
            for domain in domains {
                if let (Some(name), Some(commands)) = (domain["domain"].as_str(), domain["commands"].as_array()) {
                    for command in commands {
                        if let Some(command) = command["name"].as_str() { methods.insert(format!("{name}.{command}")); }
                    }
                }
            }
        }
        let (mut socket, _) = tokio::time::timeout(deadline, tokio_tungstenite::connect_async(websocket))
            .await.context("BROWSER_CDP_UNAVAILABLE: browser connect deadline")??;
        let (tx, mut requests) = mpsc::unbounded_channel::<Request>();
        let (events_tx, mut events) = mpsc::unbounded_channel::<Value>();
        let (navigation_tx, navigation_events) = mpsc::unbounded_channel::<Value>();
        let failure = Arc::new(Mutex::new(None));
        let transport_failure = failure.clone();
        let transport = tokio::spawn(async move {
            let mut next_id = 0u64;
            let mut pending = HashMap::new();
            let result: Result<()> = async {
                loop {
                    tokio::select! {
                        request = requests.recv() => {
                            let Some(request) = request else { bail!("Browser command owner disconnected"); };
                            next_id += 1;
                            let mut message = json!({"id":next_id,"method":request.method,"params":request.params});
                            if let Some(session) = request.session { message["sessionId"] = json!(session); }
                            pending.insert(next_id, request.reply);
                            socket.send(Message::Text(message.to_string().into())).await?;
                        }
                        message = socket.next() => {
                            match message.context("Browser WebSocket closed")?? {
                                Message::Text(text) => {
                                    let value: Value = serde_json::from_str(&text)?;
                                    if let Some(id) = value["id"].as_u64() {
                                        if let Some(reply) = pending.remove(&id) {
                                            let result = if let Some(error) = value.get("error") {
                                                Err(anyhow::Error::new(CdpCommandError(error.clone())))
                                            } else { Ok(value["result"].clone()) };
                                            let _ = reply.send(result);
                                        }
                                    } else {
                                        match value["method"].as_str() {
                                            Some("Fetch.requestPaused" | "Page.frameNavigated" | "Debugger.paused") => {
                                                navigation_tx.send(value).map_err(|_| anyhow::anyhow!("Browser navigation owner disconnected"))?;
                                            }
                                            Some("Target.attachedToTarget" | "Target.detachedFromTarget" | "Target.targetDestroyed") => {
                                                navigation_tx.send(value.clone()).map_err(|_| anyhow::anyhow!("Browser navigation owner disconnected"))?;
                                                events_tx.send(value).map_err(|_| anyhow::anyhow!("Browser event owner disconnected"))?;
                                            }
                                            _ => { events_tx.send(value).map_err(|_| anyhow::anyhow!("Browser event owner disconnected"))?; }
                                        }
                                    }
                                }
                                Message::Ping(bytes) => socket.send(Message::Pong(bytes)).await?,
                                Message::Close(_) => bail!("Browser WebSocket closed"),
                                _ => {}
                            }
                        }
                    }
                }
            }.await;
            *transport_failure.lock().expect("Browser guard state") = Some(format!("{}", result.unwrap_err()));
        });
        let cdp = Cdp { requests: tx, methods: Arc::new(methods), deadline };
        let navigation_cdp = cdp.clone();
        let navigation_failure = failure.clone();
        let navigation_env = env.clone();
        let navigation = tokio::spawn(async move {
            let error = navigation_loop(&navigation_cdp, &navigation_env, navigation_events).await.unwrap_err();
            #[cfg(test)]
            eprintln!("BROWSER_NAVIGATION_FAILED {error:#}");
            *navigation_failure.lock().expect("Browser guard state") = Some(format!("{error:#}"));
        });
        let (ready_tx, ready_rx) = oneshot::channel();
        let supervisor_failure = failure.clone();
        let supervisor = tokio::spawn(async move {
            let mut ready = Some(ready_tx);
            let result: Result<()> = async {
                cdp.call("Target.setDiscoverTargets", json!({"discover":true}), None).await?;
                cdp.call(AUTO_ATTACH, browser_auto_attach(), None).await?;
                let targets = cdp.call("Target.getTargets", json!({}), None).await?;
                let mut waiting: HashSet<String> = targets["targetInfos"].as_array()
                    .context("Browser targets absent")?.iter()
                    .filter(|t| t["type"] == "page")
                    .filter_map(|t| t["targetId"].as_str().map(str::to_owned)).collect();
                if waiting.is_empty() {
                    let target = cdp.call("Target.createTarget", json!({"url":"about:blank"}), None).await?;
                    waiting.insert(target["targetId"].as_str().context("Browser initial target absent")?.into());
                }
                let mut configured = HashSet::new();
                let mut page_sessions = HashMap::new();
                let mut waiting_tabs = HashSet::<String>::new();
                if cdp.supports("SystemInfo.getProcessInfo") {
                    let processes = cdp.call("SystemInfo.getProcessInfo", json!({}), None).await?;
                    let gpu = processes["processInfo"].as_array().is_some_and(|items|
                        items.iter().any(|item| item["type"] == "GPU"));
                    eprintln!("Browser preflight gpu_process_available={gpu}");
                }
                loop {
                    let event = if ready.is_some() {
                        tokio::time::timeout(deadline, events.recv()).await
                            .context("Browser initial target attachment deadline")?
                    } else { events.recv().await };
                    let event = event.context("Browser target event stream closed")?;
                    match event["method"].as_str() {
                        Some("Target.attachedToTarget") => {
                            let params = &event["params"];
                            let session = params["sessionId"].as_str().context("Browser attachment lacks session")?;
                            let target = params["targetInfo"]["targetId"].as_str().context("Browser attachment lacks target")?;
                            let parent_session = event["sessionId"].as_str().map(str::to_owned);
                            #[cfg(test)]
                            eprintln!("BROWSER_GUARD_ATTACH target={target} session={session} parent_session={parent_session:?} type={} waiting={}",
                                params["targetInfo"]["type"], params["waitingForDebugger"]);
                            let configured_target: Result<()> = async {
                                match params["targetInfo"]["type"].as_str() {
                                    Some("tab") => {
                                        // At browser level Chrome honors waitForDebuggerOnStart
                                        // for Tab targets. Keep the tab paused while attaching
                                        // and configuring its child Page target.
                                        if params["waitingForDebugger"].as_bool() == Some(true) {
                                            waiting_tabs.insert(session.to_owned());
                                        }
                                        cdp.call(AUTO_ATTACH, auto_attach(), Some(session)).await?;
                                    }
                                    Some("page") => {
                                        configure(&cdp, &env, target, session).await?;
                                        // A Tab's browser-side navigation throttle and
                                        // window.open's renderer-side startup wait are
                                        // separate. Release the configured Page too,
                                        // even when its attachment says waiting=false.
                                        cdp.call("Runtime.runIfWaitingForDebugger", json!({}), Some(session)).await?;
                                        configured.insert(target.to_owned());
                                        page_sessions.insert(session.to_owned(), target.to_owned());
                                        waiting.remove(target);
                                    }
                                    Some("iframe") => {
                                        cdp.call(AUTO_ATTACH, auto_attach(), Some(session)).await?;
                                        cdp.call("Runtime.runIfWaitingForDebugger", json!({}), Some(session)).await?;
                                    }
                                    _ => {
                                        cdp.call("Runtime.runIfWaitingForDebugger", json!({}), Some(session)).await?;
                                    }
                                }
                                // Chrome also puts browser UI/background targets under
                                // Tabs. Their parent pause must be released too, after
                                // the child has been handled. Page children still pass
                                // full configuration/preflight before reaching here.
                                resume_parent_tab(&cdp, &mut waiting_tabs, parent_session.as_deref()).await?;
                                Ok(())
                            }.await;
                            if let Err(error) = configured_target {
                                // Closing a popup is an ordinary lifecycle event. A live
                                // target that cannot be configured is a readiness failure.
                                let targets = cdp.call("Target.getTargets", json!({}), None).await?;
                                if targets["targetInfos"].as_array().context("Browser targets absent")?
                                    .iter().any(|item| item["targetId"] == target) {
                                    return Err(error);
                                }
                                waiting.remove(target);
                                configured.remove(target);
                                page_sessions.remove(session);
                            }
                        }
                        Some("Target.detachedFromTarget") => {
                            if let Some(session) = event["params"]["sessionId"].as_str() {
                                waiting_tabs.remove(session);
                                if let Some(target) = page_sessions.remove(session) {
                                    let targets = cdp.call("Target.getTargets", json!({}), None).await?;
                                    if targets["targetInfos"].as_array().is_some_and(|items|
                                        items.iter().any(|item| item["targetId"] == target)) {
                                        bail!("Browser lost supervision of a live page target");
                                    }
                                    waiting.remove(&target);
                                    configured.remove(&target);
                                }
                            }
                        }
                        Some("Target.targetDestroyed") => {
                            if let Some(target) = event["params"]["targetId"].as_str() {
                                waiting.remove(target);
                                configured.remove(target);
                            }
                        }
                        Some("Target.targetCrashed") | Some("Inspector.targetCrashed") => bail!("Browser page crashed"),
                        _ => {}
                    }
                    if waiting.is_empty() && !configured.is_empty() {
                        if let Some(ready) = ready.take() { let _ = ready.send(Ok(())); }
                    }
                }
            }.await;
            let error = format!("{:#}", result.unwrap_err());
            #[cfg(test)]
            eprintln!("BROWSER_GUARD_FAILED {error}");
            *supervisor_failure.lock().expect("Browser guard state") = Some(error.clone());
            if let Some(ready) = ready.take() { let _ = ready.send(Err(anyhow::anyhow!(error))); }
        });
        let guard = Self { transport, supervisor, navigation, failure };
        tokio::time::timeout(deadline, ready_rx).await
            .context("BROWSER_PREFLIGHT_FAILED: target startup deadline")?
            .context("BROWSER_PREFLIGHT_FAILED: supervisor stopped during startup")??;
        guard.check()?;
        Ok(guard)
    }
}

fn browser_auto_attach() -> Value {
    // Browser-level auto-attach must select Tab rather than Page: current
    // Chromium honors waitForDebuggerOnStart on the Tab target and then
    // exposes the Page through recursive tab-session auto-attach.
    json!({
        "autoAttach":true,
        "waitForDebuggerOnStart":true,
        "flatten":true,
        "filter":[{"type":"page","exclude":true},{}]
    })
}

fn auto_attach() -> Value {
    json!({"autoAttach":true,"waitForDebuggerOnStart":true,"flatten":true})
}

async fn resume_parent_tab(cdp: &Cdp, waiting_tabs: &mut HashSet<String>, parent: Option<&str>) -> Result<()> {
    if let Some(parent) = parent {
        if waiting_tabs.remove(parent) {
            cdp.call("Runtime.runIfWaitingForDebugger", json!({}), Some(parent)).await?;
        }
    }
    Ok(())
}

struct NavigationPage {
    target: String,
    main_frame: Option<String>,
}
impl NavigationPage {
    fn new(target: &str) -> Self {
        Self { target: target.into(), main_frame: None }
    }

    fn is_top_level_document_response(&mut self, params: &Value) -> bool {
        if params["resourceType"] != "Document" || params["responseStatusCode"].as_u64().is_none() {
            return false;
        }
        let Some(frame) = params["frameId"].as_str() else { return false; };
        match self.main_frame.as_deref() {
            Some(main) => frame == main,
            None => { self.main_frame = Some(frame.into()); true }
        }
    }

    fn frame_navigated(&mut self, frame: &Value) -> Result<bool> {
        if frame.get("parentId").is_some() { return Ok(false); }
        self.main_frame = Some(frame["id"].as_str().context("Browser main frame ID absent")?.into());
        Ok(true)
    }
}

// This reader is independent of initial JS preflight. A navigation response
// must be released even while the target supervisor is waiting for a renderer
// command whose execution context depends on that response being committed.
async fn navigation_loop(cdp: &Cdp, env: &Environment, mut events: mpsc::UnboundedReceiver<Value>) -> Result<()> {
    let mut pages = HashMap::<String, NavigationPage>::new();
    while let Some(event) = events.recv().await {
        let params = &event["params"];
        match event["method"].as_str() {
            Some("Target.attachedToTarget") if params["targetInfo"]["type"] == "page" => {
                let session = params["sessionId"].as_str().context("Browser page attachment lacks session")?;
                let target = params["targetInfo"]["targetId"].as_str().context("Browser page attachment lacks target")?;
                pages.insert(session.into(), NavigationPage::new(target));
            }
            Some("Target.detachedFromTarget") => {
                if let Some(session) = params["sessionId"].as_str() { pages.remove(session); }
            }
            Some("Target.targetDestroyed") => {
                if let Some(target) = params["targetId"].as_str() { pages.retain(|_, page| page.target != target); }
            }
            Some("Fetch.requestPaused") => {
                let session = event["sessionId"].as_str().context("Browser response pause lacks session")?;
                let page = pages.get_mut(session).context("Browser response pause lacks page owner")?;
                let request = params["requestId"].as_str().context("Browser response pause lacks request")?;
                // The first response-stage Document establishes the root frame
                // before Page.frameNavigated exists; later responses must match it.
                if page.is_top_level_document_response(params) {
                    configure_window(cdp, &page.target, session).await?;
                    cdp.call("Debugger.setSkipAllPauses", json!({"skip":false}), Some(session)).await?;
                }
                cdp.call("Fetch.continueRequest", json!({"requestId":request}), Some(session)).await?;
            }
            Some("Debugger.paused") if params["reason"] == "instrumentation" => {
                let session = event["sessionId"].as_str().context("Browser script pause lacks session")?;
                let page = pages.get(session).context("Browser script pause lacks page owner")?;
                // Fetch runs before commit, when native window commands still
                // address the old widget. This pause runs after commit but before
                // the first document script, so present/verify the new widget.
                configure_window(cdp, &page.target, session).await?;
                preflight(cdp, env, &page.target, session).await?;
                cdp.call("Debugger.setSkipAllPauses", json!({"skip":true}), Some(session)).await?;
                cdp.call("Debugger.resume", json!({}), Some(session)).await?;
            }
            Some("Page.frameNavigated") => {
                if let Some(session) = event["sessionId"].as_str() {
                    if let Some(page) = pages.get_mut(session) {
                        if page.frame_navigated(&params["frame"])? {
                            // Refresh identity before reasserting native bounds.
                            configure_window(cdp, &page.target, session).await?;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    bail!("Browser navigation event stream closed")
}

async fn configure_window(cdp: &Cdp, target: &str, session: &str) -> Result<()> {
    if !cdp.supports("Browser.getWindowForTarget") || !cdp.supports("Browser.setWindowBounds")
        || !cdp.supports("Browser.getWindowBounds") {
        bail!("BROWSER_PREFLIGHT_FAILED: native Browser window control unavailable");
    }
    let window = cdp.call("Browser.getWindowForTarget", json!({"targetId":target}), None).await?;
    let id = window["windowId"].as_i64().context("Browser window ID absent")?;
    // Xvfb provides the real desktop screen. Resize the actual window rather
    // than enabling a second, emulated renderer geometry whose original window
    // rectangle can be empty during a redirect's renderer replacement.
    cdp.call("Browser.setWindowBounds", json!({"windowId":id,"bounds":{
        "windowState":"normal","left":0,"top":0,"width":1365,"height":855
    }}), None).await?;
    if cdp.supports("Target.activateTarget") {
        cdp.call("Target.activateTarget", json!({"targetId":target}), None).await?;
    }
    if cdp.supports("Page.bringToFront") {
        cdp.call("Page.bringToFront", json!({}), Some(session)).await?;
    }
    let bounds = cdp.call("Browser.getWindowBounds", json!({"windowId":id}), None).await?;
    validate_window_bounds(&bounds["bounds"])?;
    Ok(())
}

fn validate_window_bounds(bounds: &Value) -> Result<()> {
    let width = bounds["width"].as_u64().unwrap_or(0);
    let height = bounds["height"].as_u64().unwrap_or(0);
    // Restored dimensions alone can look valid for a hidden/minimized window.
    if bounds["windowState"] != "normal"
        || !(1365..=1440).contains(&width) || !(768..=900).contains(&height) {
        bail!("BROWSER_PREFLIGHT_FAILED: invalid actual browser window bounds: {bounds}");
    }
    Ok(())
}

async fn configure(cdp: &Cdp, env: &Environment, target: &str, session: &str) -> Result<()> {
    // A fresh guard may attach to a runtime previously controlled through CDP.
    // Retain Chrome's native X11 geometry consistently across all page targets.
    if cdp.supports("Emulation.clearDeviceMetricsOverride") {
        cdp.call("Emulation.clearDeviceMetricsOverride", json!({}), Some(session)).await?;
    }
    configure_window(cdp, target, session).await?;
    if cdp.supports("Emulation.setTimezoneOverride") {
        cdp.call("Emulation.setTimezoneOverride", json!({"timezoneId":env.timezone}), Some(session)).await?;
    }
    if cdp.supports("Emulation.setLocaleOverride") {
        match cdp.call("Emulation.setLocaleOverride", json!({"locale":env.locale}), Some(session)).await {
            Ok(_) => {}
            // Related page targets can share an active renderer locale override.
            // This error alone does not prove equivalence: retain it and require
            // the effective Intl/navigator locale checks below to pass.
            Err(error) if locale_override_already_active(&error) => {}
            Err(error) => return Err(error),
        }
    }
    // Install recursive supervision only after this page itself is configured.
    // This keeps a newly attached popup paused until its desktop geometry and
    // environment are ready, while still catching descendants before resume.
    cdp.call(AUTO_ATTACH, auto_attach(), Some(session)).await?;
    // Intercept only document responses; headers, bodies, authentication and
    // non-document traffic are not changed. The pause is the ordering barrier
    // that a frameNavigated notification alone cannot provide before scripts.
    cdp.call("Page.enable", json!({}), Some(session)).await?;
    cdp.call("Fetch.enable", json!({"patterns":[{"resourceType":"Document","requestStage":"Response"}]}), Some(session)).await?;
    // Keep both Page and parent Tab paused through preflight. The attachment
    // handler releases their distinct startup waits after configure succeeds.
    preflight(cdp, env, target, session).await?;
    if !cdp.supports("Debugger.setInstrumentationBreakpoint") {
        bail!("BROWSER_PREFLIGHT_FAILED: pre-script document supervision unavailable");
    }
    cdp.call("Debugger.enable", json!({}), Some(session)).await?;
    cdp.call("Debugger.setSkipAllPauses", json!({"skip":true}), Some(session)).await?;
    cdp.call("Debugger.setInstrumentationBreakpoint", json!({"instrumentation":"beforeScriptExecution"}), Some(session)).await?;
    Ok(())
}

async fn preflight(cdp: &Cdp, env: &Environment, target: &str, session: &str) -> Result<()> {
    let result = cdp.call("Runtime.evaluate", json!({"expression":PREFLIGHT,"returnByValue":true,"disableBreaks":true}), Some(session)).await?;
    if result.get("exceptionDetails").is_some() { bail!("BROWSER_PREFLIGHT_FAILED: diagnostic evaluation failed"); }
    let metrics = &result["result"]["value"];
    validate(metrics)?;
    // Timezone aliases (e.g. Etc/UTC) are canonicalized by Intl itself.
    let expected = cdp.call("Runtime.evaluate", json!({"expression":format!(
        "new Intl.DateTimeFormat({}, {{timeZone:{}}}).resolvedOptions()",
        serde_json::to_string(&env.locale)?, serde_json::to_string(&env.timezone)?),"returnByValue":true,"disableBreaks":true}), Some(session)).await?;
    verify_environment(metrics, &expected["result"]["value"], &env.locale)?;
    // Full diagnostics stay in Runner logs, not tool schemas or page-visible JS.
    eprintln!("Browser preflight target={target} metrics={metrics}");
    Ok(())
}

fn verify_environment(metrics: &Value, expected: &Value, locale: &str) -> Result<()> {
    if metrics["timezone"] != expected["timeZone"]
        || metrics["locale"] != expected["locale"]
        || !metrics["language"].as_str().is_some_and(|language| language.eq_ignore_ascii_case(locale))
        || metrics["languages"][0] != metrics["language"] {
        bail!("BROWSER_PREFLIGHT_FAILED: target timezone/locale differs from configuration");
    }
    Ok(())
}

pub(super) fn validate(metrics: &Value) -> Result<()> {
    for (key, lower, upper) in [
        ("screenWidth",1440,1440), ("screenHeight",900,900),
        ("availWidth",1365,1440), ("availHeight",768,900),
        ("innerWidth",1365,1440), ("innerHeight",768,900),
        ("outerWidth",1365,1440), ("outerHeight",768,900),
    ] {
        let value = metrics[key].as_u64().unwrap_or(0);
        if value <= 1 || value < lower || value > upper {
            bail!("BROWSER_PREFLIGHT_FAILED: {key}={value} outside canonical desktop range");
        }
    }
    if metrics["innerWidth"].as_u64() > metrics["outerWidth"].as_u64()
        || metrics["innerHeight"].as_u64() > metrics["outerHeight"].as_u64() {
        bail!("BROWSER_PREFLIGHT_FAILED: content viewport exceeds actual window bounds");
    }
    if metrics["devicePixelRatio"].as_f64() != Some(1.0) || metrics["colorDepth"].as_u64() != Some(24) {
        bail!("BROWSER_PREFLIGHT_FAILED: unexpected desktop DPR/color depth");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn committed_document_fixture(outer: u32) {
        let (requests, mut commands) = mpsc::unbounded_channel::<Request>();
        let cdp = Cdp {
            requests,
            methods: Arc::new(["Browser.getWindowForTarget", "Browser.setWindowBounds", "Browser.getWindowBounds"]
                .into_iter().map(str::to_owned).collect()),
            deadline: Duration::from_secs(crate::core::runtime_config::RuntimeConfig::default()
                .task_policy.child_call_timeout_secs),
        };
        let (events, receiver) = mpsc::unbounded_channel();
        let navigation = tokio::spawn(async move {
            navigation_loop(&cdp, &Environment {timezone:"UTC".into(), locale:"en-US".into()}, receiver).await
        });
        events.send(json!({"method":"Target.attachedToTarget","params":{
            "sessionId":"page-session","targetInfo":{"type":"page","targetId":"main"}}})).unwrap();
        events.send(json!({"method":"Debugger.paused","sessionId":"page-session","params":{
            "reason":"instrumentation"}})).unwrap();
        let metrics = json!({"screenWidth":1440,"screenHeight":900,"availWidth":1440,"availHeight":900,
            "innerWidth":1365,"innerHeight":820,"outerWidth":outer,"outerHeight":if outer == 0 {0} else {855},
            "devicePixelRatio":1,"colorDepth":24,"language":"en-US","languages":["en-US"],
            "locale":"en-US","timezone":"UTC"});
        let mut expected = vec![
            ("Browser.getWindowForTarget", json!({"windowId":7})),
            ("Browser.setWindowBounds", json!({})),
            ("Browser.getWindowBounds", json!({"bounds":{"width":1365,"height":855,"windowState":"normal"}})),
            ("Runtime.evaluate", json!({"result":{"value":metrics}})),
        ];
        if outer != 0 {
            expected.extend([
                ("Runtime.evaluate", json!({"result":{"value":{"locale":"en-US","timeZone":"UTC"}}})),
                ("Debugger.setSkipAllPauses", json!({})),
                ("Debugger.resume", json!({})),
            ]);
        }
        for (method, response) in expected {
            let command = commands.recv().await.unwrap();
            assert_eq!(command.method, method);
            if method == "Runtime.evaluate" { assert_eq!(command.params["disableBreaks"], true); }
            command.reply.send(Ok(response)).unwrap();
        }
        drop(events);
        let error = navigation.await.unwrap().unwrap_err();
        if outer == 0 { assert!(error.to_string().contains("outerWidth=0")); }
        assert!(commands.recv().await.is_none(), "invalid committed document must not resume");
    }

    #[tokio::test]
    async fn committed_callback_resumes_only_after_renderer_preflight() {
        committed_document_fixture(1365).await;
    }

    #[tokio::test]
    async fn committed_callback_with_zero_renderer_bounds_stays_paused() {
        committed_document_fixture(0).await;
    }

    #[tokio::test]
    async fn handled_non_page_child_releases_its_parent_tab_once() {
        let (requests, mut commands) = mpsc::unbounded_channel::<Request>();
        let cdp = Cdp { requests, methods: Arc::new(HashSet::new()), deadline: Duration::from_secs(
            crate::core::runtime_config::RuntimeConfig::default().task_policy.child_call_timeout_secs) };
        let owner = tokio::spawn(async move {
            let mut waiting = HashSet::from(["tab-session".to_owned()]);
            resume_parent_tab(&cdp, &mut waiting, Some("tab-session")).await.unwrap();
            assert!(waiting.is_empty());
            resume_parent_tab(&cdp, &mut waiting, Some("tab-session")).await.unwrap();
            resume_parent_tab(&cdp, &mut waiting, None).await.unwrap();
        });
        let command = commands.recv().await.unwrap();
        assert_eq!(command.method, "Runtime.runIfWaitingForDebugger");
        assert_eq!(command.session.as_deref(), Some("tab-session"));
        command.reply.send(Ok(json!({}))).unwrap();
        owner.await.unwrap();
        assert!(commands.recv().await.is_none());
    }

    async fn callback_response_window_fixture(valid_bounds: bool, activation_failure: bool) {
        let (requests, mut commands) = mpsc::unbounded_channel::<Request>();
        let cdp = Cdp {
            requests,
            methods: Arc::new(["Browser.getWindowForTarget", "Browser.setWindowBounds", "Browser.getWindowBounds", "Target.activateTarget", "Page.bringToFront"]
                .into_iter().map(str::to_owned).collect()),
            deadline: Duration::from_secs(crate::core::runtime_config::RuntimeConfig::default()
                .task_policy.child_call_timeout_secs),
        };
        let (events, receiver) = mpsc::unbounded_channel();
        let navigation = tokio::spawn(async move { navigation_loop(&cdp, &Environment {timezone:"UTC".into(), locale:"en-US".into()}, receiver).await });
        events.send(json!({"method":"Target.attachedToTarget","params":{
            "sessionId":"page-session","targetInfo":{"type":"page","targetId":"main"}}})).unwrap();
        events.send(json!({"method":"Fetch.requestPaused","sessionId":"page-session","params":{
            "requestId":"callback-response","resourceType":"Document","frameId":"main","responseStatusCode":200}})).unwrap();
        let bounds = if valid_bounds { json!({"width":1365,"height":855,"windowState":"normal"}) } else { json!({"width":0,"height":0,"windowState":"normal"}) };
        let mut expected = vec![
            ("Browser.getWindowForTarget", json!({"windowId":7})),
            ("Browser.setWindowBounds", json!({})),
            ("Target.activateTarget", json!({})),
        ];
        if !activation_failure {
            expected.push(("Page.bringToFront", json!({})));
            expected.push(("Browser.getWindowBounds", json!({"bounds":bounds})));
            if valid_bounds {
                expected.push(("Debugger.setSkipAllPauses", json!({})));
                expected.push(("Fetch.continueRequest", json!({})));
            }
        }
        for (method, response) in expected {
            let request = commands.recv().await.expect("navigation owner stopped before expected command");
            assert_eq!(request.method, method);
            if method == "Browser.getWindowForTarget" {
                assert_eq!(request.params["targetId"], "main");
            }
            if method == "Target.activateTarget" {
                assert_eq!(request.params["targetId"], "main");
                assert!(request.session.is_none());
            }
            if method == "Page.bringToFront" {
                assert_eq!(request.session.as_deref(), Some("page-session"));
            }
            if method == "Fetch.continueRequest" {
                assert_eq!(request.params["requestId"], "callback-response");
            }
            let result = if method == "Target.activateTarget" && activation_failure {
                Err(anyhow::Error::new(CdpCommandError(json!({"code":-32000,"message":"Cannot activate target"}))))
            } else { Ok(response) };
            request.reply.send(result).unwrap();
        }
        drop(events);
        let error = navigation.await.unwrap().unwrap_err();
        if activation_failure {
            assert!(error.to_string().contains("Cannot activate target"));
            assert!(commands.recv().await.is_none());
        } else if valid_bounds {
            assert!(error.to_string().contains("navigation event stream closed"));
        } else {
            assert!(error.to_string().contains("invalid actual browser window bounds"));
            // A callback with invalid actual bounds must remain intercepted.
            assert!(commands.recv().await.is_none());
        }
    }

    #[test]
    fn browser_auto_attach_selects_tab_hierarchy_not_page() {
        let params = browser_auto_attach();
        assert_eq!(params["waitForDebuggerOnStart"], true);
        assert_eq!(params["flatten"], true);
        assert_eq!(params["filter"][0], json!({"type":"page","exclude":true}));
        assert_eq!(params["filter"][1], json!({}));
    }

    #[tokio::test]
    async fn callback_response_is_released_only_after_actual_window_verification() {
        callback_response_window_fixture(true, false).await;
    }

    #[tokio::test]
    async fn callback_response_with_zero_actual_bounds_is_not_released() {
        callback_response_window_fixture(false, false).await;
    }

    #[tokio::test]
    async fn callback_response_is_not_released_when_window_activation_fails() {
        callback_response_window_fixture(true, true).await;
    }

    #[test]
    fn actual_window_requires_normal_state_as_well_as_nonzero_bounds() {
        let normal = json!({"width":1365,"height":855,"windowState":"normal"});
        assert!(validate_window_bounds(&normal).is_ok());
        for state in [json!("minimized"), json!("maximized"), json!("fullscreen"), Value::Null] {
            let mut bounds = normal.clone();
            bounds["windowState"] = state;
            assert!(validate_window_bounds(&bounds).is_err());
        }
    }

    #[test]
    fn navigation_frame_identity_is_available_before_commit_and_tracks_only_root_commits() {
        let mut page = NavigationPage::new("target");
        let initial = json!({"resourceType":"Document","frameId":"actual-root","responseStatusCode":200});
        assert!(page.is_top_level_document_response(&initial));
        assert_eq!(page.main_frame.as_deref(), Some("actual-root"));
        assert!(!page.frame_navigated(&json!({"id":"child","parentId":"actual-root"})).unwrap());
        assert_eq!(page.main_frame.as_deref(), Some("actual-root"));
        assert!(page.frame_navigated(&json!({"id":"replacement-root"})).unwrap());
        assert_eq!(page.target, "target");
        let callback = json!({"resourceType":"Document","frameId":"replacement-root","responseStatusCode":200});
        assert!(page.is_top_level_document_response(&callback));
        assert!(!page.is_top_level_document_response(&initial));
        assert!(page.frame_navigated(&json!({})).is_err());
    }

    #[test]
    fn navigation_window_repair_is_scoped_to_top_level_document_responses() {
        let mut page = NavigationPage::new("target");
        let callback = json!({"resourceType":"Document","frameId":"main","responseStatusCode":200});
        assert!(page.is_top_level_document_response(&callback));
        let redirect = json!({"resourceType":"Document","frameId":"main","responseStatusCode":302});
        assert!(page.is_top_level_document_response(&redirect));
        let iframe = json!({"resourceType":"Document","frameId":"child","responseStatusCode":200});
        assert!(!page.is_top_level_document_response(&iframe));
        let script = json!({"resourceType":"Script","frameId":"main","responseStatusCode":200});
        assert!(!page.is_top_level_document_response(&script));
        let network_failure = json!({"resourceType":"Document","frameId":"main","responseErrorReason":"Aborted"});
        assert!(!page.is_top_level_document_response(&network_failure));
    }

    #[test]
    fn locale_override_recovery_requires_exact_protocol_error() {
        let message = "Another locale override is already in effect";
        let error = anyhow::Error::new(CdpCommandError(json!({"code":-32000,"message":message})));
        assert!(locale_override_already_active(&error));
        for response in [
            json!({"code":-32601,"message":message}),
            json!({"code":-32000,"message":"Invalid locale"}),
            json!({"message":message}),
        ] {
            assert!(!locale_override_already_active(&anyhow::Error::new(CdpCommandError(response))));
        }
        // A transport error containing similar text is never a protocol collision.
        assert!(!locale_override_already_active(&anyhow::anyhow!(message)));
    }

    #[test]
    fn existing_locale_override_must_match_effective_target_environment() {
        let expected = json!({"locale":"en-US","timeZone":"UTC"});
        let matching = json!({"locale":"en-US","language":"en-US","languages":["en-US"],"timezone":"UTC"});
        assert!(verify_environment(&matching, &expected, "en-US").is_ok());
        for (field, wrong) in [
            ("locale", json!("fr-FR")),
            ("language", json!("fr-FR")),
            ("languages", json!(["fr-FR"])),
            ("timezone", json!("Europe/Paris")),
        ] {
            let mut mismatch = matching.clone();
            mismatch[field] = wrong;
            assert!(verify_environment(&mismatch, &expected, "en-US").is_err(), "accepted mismatched {field}");
        }
    }

    #[test]
    fn preflight_rejects_tiny_or_out_of_range_geometry() {
        let good = json!({"screenWidth":1440,"screenHeight":900,"availWidth":1440,"availHeight":900,
            "innerWidth":1365,"innerHeight":768,"outerWidth":1365,"outerHeight":855,
            "devicePixelRatio":1,"colorDepth":24});
        assert!(validate(&good).is_ok());
        let mut popup = good.clone();
        popup["innerHeight"] = json!(820);
        assert!(validate(&popup).is_ok());
        popup["innerHeight"] = json!(856);
        assert!(validate(&popup).is_err());
        for key in ["screenWidth", "screenHeight", "availWidth", "availHeight", "innerWidth", "innerHeight", "outerWidth", "outerHeight"] {
            for bad in [0, 1, 168, 99999] {
                let mut metrics = good.clone();
                metrics[key] = json!(bad);
                assert!(validate(&metrics).is_err(), "accepted {key}={bad}");
            }
        }
        for key in ["devicePixelRatio", "colorDepth"] {
            let mut metrics = good.clone();
            metrics[key] = json!(0);
            assert!(validate(&metrics).is_err());
        }
    }

    #[tokio::test]
    async fn dead_supervisor_fails_closed() {
        let transport = tokio::spawn(std::future::pending());
        let supervisor = tokio::spawn(async {});
        while !supervisor.is_finished() { tokio::task::yield_now().await; }
        let navigation = tokio::spawn(std::future::pending());
        let guard = Guard { transport, supervisor, navigation, failure: Arc::new(Mutex::new(None)) };
        assert!(guard.check().is_err());
    }
}
