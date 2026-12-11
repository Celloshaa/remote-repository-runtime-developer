//! Managed Linux app previews. Ownership is derived from live managed jobs and socket inodes.
//! There is no port scan, public arbitrary upstream, registration database or alternate backend.
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use futures_util::{future::join_all, stream, SinkExt, StreamExt};
use http_body_util::{BodyExt, Empty, Full, Limited, StreamBody};
use hyper::body::{Bytes, Incoming};
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
struct Listener {
    browser: Option<BrowserTarget>,
    repository: PathBuf,
    job: String,
    pid: u32,
    inode: String,
    start: String,
    host: IpAddr,
    port: u16,
}

struct AbortConnection(tokio::task::AbortHandle);
impl Drop for AbortConnection {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) fn origin(public_origin: &str, id: &str) -> Result<String> {
    if !valid_id(id) {
        bail!("Invalid preview identity");
    }
    let url = reqwest::Url::parse(public_origin)?;
    let host = url
        .host_str()
        .context("Preview requires a public hostname")?;
    Ok(format!("https://p-{id}.{host}"))
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

// App registrations track live jobs. Browser registrations are restored from the
// instance directory and reconciled against the independently managed Chrome.
#[derive(Clone, Debug)]
struct Registration {
    listener: Listener,
    open: bool,
}

fn registry() -> &'static std::sync::Mutex<BTreeMap<String, Registration>> {
    static MAPPINGS: OnceLock<std::sync::Mutex<BTreeMap<String, Registration>>> = OnceLock::new();
    MAPPINGS.get_or_init(Default::default)
}

fn same_target(a: &Listener, b: &Listener) -> bool {
    match (&a.browser, &b.browser) {
        (Some(a), Some(b)) => a == b,
        (None, None) => a.repository == b.repository && a.job == b.job && a.port == b.port,
        _ => false,
    }
}

fn same_execution(a: &Listener, b: &Listener) -> bool {
    same_target(a, b)
        && a.pid == b.pid
        && a.start == b.start
        && a.inode == b.inode
        && a.host == b.host
}

fn reconcile_registry(active: &[Listener]) {
    registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .retain(|_, registration| {
            registration.listener.browser.is_some()
                || active.iter().any(|now| same_target(&registration.listener, now))
        });
}

fn assign_id(listener: &Listener) -> String {
    let mut mappings = registry().lock().unwrap_or_else(|p| p.into_inner());
    if let Some((id, registration)) = mappings
        .iter_mut()
        .find(|(_, registration)| same_target(&registration.listener, listener))
    {
        registration.listener = listener.clone();
        return id.clone();
    }
    loop {
        let id = uuid::Uuid::new_v4().simple().to_string();
        if !mappings.contains_key(&id) {
            mappings.insert(
                id.clone(),
                Registration {
                    listener: listener.clone(),
                    open: true,
                },
            );
            return id;
        }
    }
}

fn preview_state(id: &str) -> Option<&'static str> {
    registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(id)
        .map(|registration| if registration.open { "open" } else { "closed" })
}

fn preview_is_open(id: &str) -> bool {
    preview_state(id) == Some("open")
}

fn set_preview_open(id: &str, open: bool) -> Result<Value> {
    if !valid_id(id) {
        bail!("Invalid preview identity");
    }
    let mut mappings = registry().lock().unwrap_or_else(|p| p.into_inner());
    let registration = mappings.get_mut(id).context("Preview expired or unavailable")?;
    registration.open = open;
    Ok(json!({"id":id,"state":if open {"open"} else {"closed"}}))
}

fn process_start(pid: u32) -> Option<String> {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()?
        .rsplit_once(") ")?
        .1
        .split_whitespace()
        .nth(19)
        .map(str::to_owned)
}

fn descendants(root: u32) -> BTreeSet<u32> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root];
    while let Some(pid) = pending.pop() {
        if !found.insert(pid) {
            continue;
        }
        if let Ok(children) = std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children")) {
            pending.extend(
                children
                    .split_whitespace()
                    .filter_map(|s| s.parse::<u32>().ok()),
            );
        }
    }
    found
}

fn browser_process(pid: u32) -> bool {
    let Ok(args) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
        return true;
    };
    args.windows(b"--remote-debugging-".len())
        .any(|part| part == b"--remote-debugging-")
}

fn inspector_port(pid: u32, port: u16) -> bool {
    let Ok(args) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
        return true;
    };
    let args = args
        .split(|b| *b == 0)
        .filter_map(|s| std::str::from_utf8(s).ok())
        .collect::<Vec<_>>();
    let inspector = args.iter().find(|s| {
        ["--inspect", "--inspect-brk", "--inspect-wait"]
            .iter()
            .any(|p| **s == *p || s.starts_with(&format!("{p}=")))
    });
    let Some(inspector) = inspector else {
        return false;
    };
    let setting = args
        .iter()
        .find_map(|s| s.strip_prefix("--inspect-port="))
        .or_else(|| inspector.split_once('=').map(|(_, v)| v));
    // 9229 is Node's documented inspector default. Dynamic inspector ports fail closed.
    let debug = setting
        .and_then(|s| s.rsplit(':').next()?.parse::<u16>().ok())
        .unwrap_or(9229);
    debug == 0 || debug == port
}

fn sockets(pid: u32) -> BTreeSet<String> {
    std::fs::read_dir(format!("/proc/{pid}/fd"))
        .into_iter()
        .flatten()
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .filter_map(|path| {
            path.to_str()?
                .strip_prefix("socket:[")?
                .strip_suffix(']')
                .map(str::to_owned)
        })
        .collect()
}

fn parse_listener(line: &str, ipv6: bool) -> Option<(IpAddr, u16, String)> {
    let fields = line.split_whitespace().collect::<Vec<_>>();
    if fields.get(3) != Some(&"0A") {
        return None;
    }
    let (address, port) = fields.get(1)?.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    if port == 0 {
        return None;
    }
    let host = if ipv6 {
        if address != "00000000000000000000000000000000"
            && address != "00000000000000000000000001000000"
        {
            return None;
        }
        IpAddr::V6(Ipv6Addr::LOCALHOST)
    } else {
        if address != "0100007F" && address != "00000000" {
            return None;
        }
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    };
    Some((host, port, fields.get(9)?.to_string()))
}

fn listener_roots(config: &Path, repository: Option<&Path>) -> Result<BTreeSet<PathBuf>> {
    let runtime = crate::core::runtime_config::RuntimeConfig::load(config)?;
    let roots = if let Some(repository) = repository {
        BTreeSet::from([repository.to_path_buf()])
    } else {
        let mut roots = BTreeSet::new();
        for (project, entry) in &runtime.projects {
            let repository = Path::new(&entry.repository);
            if !repository.is_dir() { continue; }
            for (root, _) in crate::workspace::project_roots(config, project, repository)? {
                roots.insert(root);
            }
        }
        roots.extend(runtime.ephemeral_workspaces.values()
            .filter(|workspace| !workspace.archived)
            .map(|workspace| PathBuf::from(&workspace.root)));
        roots
    };
    Ok(roots)
}

fn listeners(config: &Path, repository: Option<&Path>) -> Result<Vec<Listener>> {
    let roots = listener_roots(config, repository)?;
    let install = crate::observability::install(config)?;
    let own_port = install.listen.parse::<std::net::SocketAddr>()?.port();
    let mut output = Vec::new();
    for repository in roots {
        if !repository.is_dir() {
            continue;
        }
        for job in crate::host_job::running_jobs(config, &repository)? {
            for pid in descendants(job.pid) {
                if browser_process(pid) {
                    continue;
                }
                let Some(start) = process_start(pid) else {
                    continue;
                };
                let inodes = sockets(pid);
                if inodes.is_empty() {
                    continue;
                }
                for (file, ipv6) in [("tcp", false), ("tcp6", true)] {
                    let Ok(table) = std::fs::read_to_string(format!("/proc/{pid}/net/{file}"))
                    else {
                        continue;
                    };
                    for line in table.lines().skip(1) {
                        if let Some((host, port, inode)) = parse_listener(line, ipv6)
                            && port != own_port
                            && !inspector_port(pid, port)
                            && inodes.contains(&inode)
                        {
                            output.push(Listener {
                                browser: None,
                                repository: repository.clone(),
                                job: job.job_id.clone(),
                                pid,
                                inode,
                                start: start.clone(),
                                host,
                                port,
                            });
                        }
                    }
                }
            }
        }
    }
    output.sort_by_key(|p| (p.port, p.pid));
    output.dedup_by(|a, b| a.inode == b.inode && a.job == b.job);
    Ok(output)
}

fn still_owned(listener: &Listener) -> bool {
    process_start(listener.pid).as_deref() == Some(listener.start.as_str())
        && sockets(listener.pid).contains(&listener.inode)
}

async fn connect(listener: &Listener) -> Result<TcpStream> {
    let socket = TcpStream::connect((listener.host, listener.port)).await?;
    // No HTTP headers/body have been sent. Reject process exit or port reuse after connect.
    if !still_owned(listener) {
        bail!("Managed preview listener changed during connection");
    }
    Ok(socket)
}

async fn http_ready(listener: &Listener, budget: Duration) -> bool {
    static APPROVED: OnceLock<tokio::sync::Mutex<BTreeMap<String, bool>>> = OnceLock::new();
    let cache = APPROVED.get_or_init(Default::default);
    let key = format!("{}:{}:{}", listener.pid, listener.start, listener.inode);
    // Derived cache has no TTL or independent authority: retain only live process/socket keys.
    let cached = {
        let mut values = cache.lock().await;
        values.retain(|key, _| {
            let mut fields = key.split(':');
            let Some(pid) = fields.next().and_then(|s| s.parse::<u32>().ok()) else {
                return false;
            };
            let Some(start) = fields.next() else {
                return false;
            };
            let Some(inode) = fields.next() else {
                return false;
            };
            process_start(pid).as_deref() == Some(start) && sockets(pid).contains(inode)
        });
        values.get(&key).copied()
    };
    if let Some(approved) = cached {
        return approved && still_owned(listener);
    }
    let result = tokio::time::timeout(budget, async {
        let socket = connect(listener).await?;
        let (mut sender, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(socket)).await?;
        let task = tokio::spawn(connection);
        let _guard = AbortConnection(task.abort_handle());
        let request = Request::builder()
            .method("GET")
            .uri("/json/version")
            .header("Host", "localhost")
            .body(Empty::<Bytes>::new())?;
        let response = sender.send_request(request).await?;
        if response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .is_some_and(|h| h.starts_with("application/json"))
        {
            let bytes = Limited::new(
                response.into_body(),
                crate::server::OWNER_CAPABILITY_BODY_LIMIT,
            )
            .collect()
            .await
            .map_err(anyhow::Error::from_boxed)?
            .to_bytes();
            if let Ok(value) = serde_json::from_slice::<Value>(&bytes)
                && (value.get("webSocketDebuggerUrl").is_some()
                    || (value.get("Browser").is_some() && value.get("Protocol-Version").is_some()))
            {
                task.abort();
                bail!("Debugger services are not app previews");
            }
        }
        task.abort();
        Ok::<_, anyhow::Error>(())
    })
    .await;
    let ready = matches!(result, Ok(Ok(())));
    if ready && still_owned(listener) {
        cache.lock().await.insert(key, true);
    }
    ready
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StaticViewSpec {
    root: PathBuf,
    landing: String,
}

fn decode_preview_path(path: &str) -> Option<PathBuf> {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = bytes.get(index + 1..index + 3)?;
            let value = u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
            decoded.push(value);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    let text = std::str::from_utf8(&decoded).ok()?.trim_start_matches('/');
    if text.split('/').any(|segment| segment == ".." || segment.contains('\\')) {
        return None;
    }
    Some(PathBuf::from(text))
}

fn static_content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()).unwrap_or_default().to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

async fn static_view_response<B>(
    root: PathBuf,
    landing: String,
    request: Request<B>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let method = request.method().clone();
    if method != hyper::Method::GET && method != hyper::Method::HEAD {
        return Ok(Response::builder().status(StatusCode::METHOD_NOT_ALLOWED).body(Full::new(Bytes::new())).unwrap());
    }
    let relative = if request.uri().path() == "/" {
        PathBuf::from(landing)
    } else if let Some(path) = decode_preview_path(request.uri().path()) {
        path
    } else {
        return Ok(Response::builder().status(StatusCode::BAD_REQUEST).body(Full::new(Bytes::new())).unwrap());
    };
    let candidate = match std::fs::canonicalize(root.join(relative)) {
        Ok(path) if path.starts_with(&root) && path.is_file() => path,
        _ => return Ok(Response::builder().status(StatusCode::NOT_FOUND).body(Full::new(Bytes::new())).unwrap()),
    };
    let content_type = static_content_type(&candidate);
    let bytes = if method == hyper::Method::HEAD {
        Vec::new()
    } else {
        match tokio::fs::read(candidate).await {
            Ok(bytes) => bytes,
            Err(_) => return Ok(Response::builder().status(StatusCode::NOT_FOUND).body(Full::new(Bytes::new())).unwrap()),
        }
    };
    Ok(Response::builder()
        .header("content-type", content_type)
        .header("cache-control", "no-store")
        .body(Full::new(Bytes::from(bytes)))
        .unwrap())
}

pub(crate) async fn run_static_view(
    spec: &StaticViewSpec,
    cancellation: &CancellationToken,
) -> Result<rmcp::model::CallToolResult> {
    let root = std::fs::canonicalize(&spec.root)?;
    if !root.is_dir() {
        bail!("Static Preview root is unavailable");
    }
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    loop {
        tokio::select! {
            _ = cancellation.cancelled() => {
                return Ok(rmcp::model::CallToolResult::structured_error(json!({"cancelled":true})));
            }
            accepted = socket.accept() => {
                let (stream, _) = accepted?;
                let root = root.clone();
                let landing = spec.landing.clone();
                tokio::spawn(async move {
                    let service = hyper::service::service_fn(move |request| {
                        static_view_response(root.clone(), landing.clone(), request)
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        }
    }
}

fn static_view_restart_key(base: &str, completed_job_id: &str) -> String {
    format!("{base}:restart:{completed_job_id}")
}

fn start_or_reuse_static_view_job(
    config: &Path,
    repository: &Path,
    command: &str,
    base_idempotency_key: &str,
) -> Result<String> {
    let mut idempotency_key = base_idempotency_key.to_owned();
    loop {
        match crate::host_job::start(
            config,
            repository,
            &crate::execution_target::ExecutionTarget::Native,
            command,
            0,
            false,
            Some(&idempotency_key),
        )? {
            crate::host_job::Start::Started { job }
            | crate::host_job::Start::Existing {
                status: crate::host_job::Status::Running { job },
            } => return Ok(job.job_id),
            crate::host_job::Start::Existing {
                status: crate::host_job::Status::Complete { job, .. },
            } => {
                idempotency_key =
                    static_view_restart_key(base_idempotency_key, &job.job_id);
            }
            crate::host_job::Start::Existing {
                status: crate::host_job::Status::Idle,
            } => bail!("Static Preview job is unavailable"),
        }
    }
}

pub(crate) async fn ensure_static_file(
    config: &Path,
    repository: &Path,
    requested: &str,
    cancellation: &CancellationToken,
) -> Result<Value> {
    let relative = Path::new(requested);
    if relative.as_os_str().is_empty() || relative.is_absolute() {
        bail!("get_preview path must be repository/workspace-relative");
    }
    let repository = std::fs::canonicalize(repository)?;
    let file = std::fs::canonicalize(repository.join(relative))
        .with_context(|| format!("Preview file {requested:?} does not exist"))?;
    if !file.starts_with(&repository) || !file.is_file() {
        bail!("get_preview path must select an existing repository/workspace file");
    }
    let root = file.parent().context("Preview file has no parent directory")?.to_path_buf();
    let landing = file.file_name().and_then(|value| value.to_str()).context("Preview file name is not valid UTF-8")?.to_owned();
    let spec = StaticViewSpec { root, landing };
    let command = format!(
        "{}{}",
        crate::host_job::STATIC_VIEW_COMMAND_PREFIX,
        serde_json::to_string(&spec)?
    );
    let base_idempotency_key = format!("static-preview:{}", file.to_string_lossy());
    let job_id = start_or_reuse_static_view_job(
        config,
        &repository,
        &command,
        &base_idempotency_key,
    )?;
    let expected = format!("job:{job_id}");
    let budget = Duration::from_secs(
        crate::core::runtime_config::RuntimeConfig::load(config)?
            .task_policy
            .child_call_timeout_secs,
    );
    let result = tokio::time::timeout(budget, async {
        loop {
            let value = list(config, Some(&repository), cancellation).await?;
            if let Some(preview) = value["previews"].as_array().and_then(|items| {
                items.iter().find(|preview| preview["job"].as_str() == Some(expected.as_str()))
            }) {
                let preview = preview.clone();
                let mut result = json!({"kind":"app_previews","previews":[preview.clone()]});
                if preview["state"] == "open" {
                    result["primary_url"] = preview["public_url"].clone();
                }
                return Ok::<_, anyhow::Error>(result);
            }
            tokio::select! {
                _ = cancellation.cancelled() => bail!("Preview discovery cancelled"),
                _ = tokio::time::sleep(Duration::from_millis(50)) => {}
            }
        }
    }).await.context("Static Preview did not become ready")??;
    Ok(result)
}
pub(crate) async fn list(
    config: &Path,
    repository: Option<&Path>,
    cancellation: &CancellationToken,
) -> Result<Value> {
    let install = crate::observability::install(config)?;
    let public = install
        .public_origin
        .context("Public Developer origin is not configured")?;
    let budget = Duration::from_secs(
        crate::core::runtime_config::RuntimeConfig::load(config)?
            .task_policy
            .child_call_timeout_secs,
    );
    let active = listeners(config, None)?;
    reconcile_registry(&active);
    let owned = active
        .into_iter()
        .filter(|p| repository.is_none_or(|root| p.repository == root))
        .collect::<Vec<_>>();
    let checks = join_all(owned.iter().map(|p| http_ready(p, budget)));
    let ready = tokio::select! {_=cancellation.cancelled()=>bail!("Preview discovery cancelled"), ready=checks=>ready};
    let mut previews = Vec::new();
    let mut ports = BTreeSet::new();
    for (listener, ready) in owned.iter().zip(ready) {
        if !ready || !ports.insert(listener.port) {
            continue;
        }
        let id = assign_id(listener);
        let state = preview_state(&id).context("Preview registration disappeared")?;
        let url = format!("{}/", origin(&public, &id)?);
        previews.push(json!({"id":id,"kind":"local_app","public_url":url,
            "local_url":format!("http://localhost:{}/",listener.port),"state":state,
            "job":format!("job:{}",listener.job),"title":format!("Local app :{}",listener.port)}));
    }
    previews.extend(browser_previews(config, &public, repository).await?);
    let mut result = json!({"kind":"app_previews","previews":previews});
    if result["previews"].as_array().is_some_and(|a| a.len() == 1 && a[0]["state"] == "open") {
        result["primary_url"] = result["previews"][0]["public_url"].clone();
    }
    Ok(result)
}

pub(crate) async fn set_open(
    config: &Path,
    id: &str,
    open: bool,
    cancellation: &CancellationToken,
) -> Result<Value> {
    let current = list(config, None, cancellation).await?;
    let live = current["previews"]
        .as_array()
        .is_some_and(|previews| previews.iter().any(|preview| preview["id"] == id));
    if !live {
        bail!("Preview expired or unavailable");
    }
    let result = set_preview_open(id, open)?;
    persist_browser_previews(config)?;
    Ok(result)
}

pub(crate) async fn close_browser_tab(
    config: &Path,
    id: &str,
    cancellation: &CancellationToken,
) -> Result<Value> {
    if !valid_id(id) { bail!("Invalid preview identity"); }
    let current = list(config, None, cancellation).await?;
    let live = current["previews"].as_array().and_then(|previews| previews.iter()
        .find(|preview| preview["id"] == id && preview["kind"] == "browser"));
    if live.is_none() { bail!("Browser tab expired or unavailable"); }
    let target = registry().lock().unwrap_or_else(|p| p.into_inner()).get(id)
        .and_then(|registration| registration.listener.browser.clone())
        .context("Browser tab expired or unavailable")?;
    crate::linux_browser::close_owned_target(config, &target.target).await?;
    registry().lock().unwrap_or_else(|p| p.into_inner()).remove(id);
    persist_browser_previews(config)?;
    Ok(json!({"id":id,"closed":true,"target_id":target.target}))
}

fn strip_private_headers(headers: &mut hyper::HeaderMap) {
    let names = headers
        .keys()
        .filter(|name| {
            let name = name.as_str();
            name.starts_with("cf-") || name.starts_with("x-developer-")
        })
        .cloned()
        .collect::<Vec<_>>();
    for name in names {
        headers.remove(name);
    }
    if let Some(cookies) = headers
        .get("cookie")
        .and_then(|s| s.to_str().ok())
        .map(str::to_owned)
    {
        let cookies = cookies
            .split(';')
            .map(str::trim)
            .filter(|c| {
                !c.starts_with("CF_Authorization=")
                    && !c.starts_with("__cf")
                    && !c.starts_with("cf_")
            })
            .collect::<Vec<_>>()
            .join("; ");
        headers.remove("cookie");
        if !cookies.is_empty()
            && let Ok(value) = cookies.parse()
        {
            headers.insert("cookie", value);
        }
    }
}

pub(crate) async fn proxy(
    config: &Path,
    mut request: Request<Incoming>,
    id: &str,
    path: &str,
    shutdown: &CancellationToken,
    cancellation: &CancellationToken,
) -> Result<Response<crate::server::HttpBody>> {
    if !valid_id(id) {
        bail!("Invalid preview identity");
    }
    let active = listeners(config, None)?;
    reconcile_registry(&active);
    if preview_state(id).is_none() {
        // An owner link can be the first Preview request after a Runner restart.
        load_browser_previews(config)?;
    }
    let registration = registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(id)
        .cloned()
        .context("Preview expired or unavailable")?;
    if !registration.open {
        bail!("Preview is closed");
    }
    let listener = registration.listener;
    if let Some(browser) = listener.browser {
        return browser_proxy(config, request, id, path, browser, shutdown).await;
    }
    let port = listener.port;
    let budget = Duration::from_secs(
        crate::core::runtime_config::RuntimeConfig::load(config)?
            .task_policy
            .child_call_timeout_secs,
    );
    if !http_ready(&listener, budget).await {
        bail!("Listener is not a ready, permitted HTTP app");
    }
    let install = crate::observability::install(config)?;
    let public = install
        .public_origin
        .context("Public Developer origin is not configured")?;
    let preview_origin = origin(&public, id)?;
    let preview_host = reqwest::Url::parse(&preview_origin)?
        .host_str()
        .context("Preview hostname missing")?
        .to_owned();
    let upgrade = request
        .headers()
        .get("upgrade")
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"websocket"));
    let incoming_upgrade = upgrade.then(|| hyper::upgrade::on(&mut request));
    *request.uri_mut() = path.parse()?;
    strip_private_headers(request.headers_mut());
    // Local development Host checks stay local; forwarded host preserves the public app origin.
    request
        .headers_mut()
        .insert("host", format!("localhost:{port}").parse()?);
    request
        .headers_mut()
        .insert("x-forwarded-host", preview_host.parse()?);
    request
        .headers_mut()
        .insert("x-forwarded-proto", "https".parse()?);
    let socket = connect(&listener).await?;
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(socket)).await?;
    let token = shutdown.clone();
    tokio::spawn(async move {
        tokio::select! {_=token.cancelled()=>{}, _=connection.with_upgrades()=>{}}
    });
    let mut response = tokio::select! {_=cancellation.cancelled()=>bail!("Preview request cancelled"),response=sender.send_request(request)=>response?};
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        let client = incoming_upgrade.context("Unexpected upstream upgrade")?;
        let upstream = hyper::upgrade::on(&mut response);
        let token = shutdown.clone();
        tokio::spawn(async move {
            if let (Ok(client), Ok(upstream)) = tokio::join!(client, upstream) {
                let mut client = TokioIo::new(client);
                let mut upstream = TokioIo::new(upstream);
                tokio::select! {_=token.cancelled()=>{}, _=tokio::io::copy_bidirectional(&mut client,&mut upstream)=>{}}
            }
        });
    }
    if let Some(location) = response
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        && let Ok(url) = reqwest::Url::parse(location)
        && url
            .host_str()
            .is_some_and(|h| h == "localhost" || h == "127.0.0.1" || h == "[::1]" || h == "::1")
        && url.port_or_known_default() == Some(port)
    {
        let target = format!(
            "{}{}{}",
            preview_origin,
            url.path(),
            url.query().map(|q| format!("?{q}")).unwrap_or_default()
        );
        response.headers_mut().insert("location", target.parse()?);
    }
    let (mut parts, body) = response.into_parts();
    let cookies = parts
        .headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|cookie| {
            let mut fields = cookie.split(';');
            let first = fields.next()?.trim();
            if first.starts_with("CF_Authorization=")
                || first.starts_with("__cf")
                || first.starts_with("cf_")
            {
                return None;
            }
            let mut safe = vec![first];
            safe.extend(
                fields
                    .map(str::trim)
                    .filter(|s| !s.to_ascii_lowercase().starts_with("domain=")),
            );
            safe.join("; ").parse::<hyper::header::HeaderValue>().ok()
        })
        .collect::<Vec<_>>();
    parts.headers.remove("set-cookie");
    for cookie in cookies {
        parts.headers.append("set-cookie", cookie);
    }
    parts.headers.insert("cache-control", "no-store".parse()?);
    let frames = stream::unfold(body, |mut body| async move {
        match body.frame().await {
            Some(Ok(frame)) => Some((Ok::<_, Infallible>(frame), body)),
            _ => None,
        }
    });
    Ok(Response::from_parts(
        parts,
        StreamBody::new(frames).boxed_unsync(),
    ))
}


#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct BrowserTarget {
    endpoint: String,
    target: String,
}

fn browser_input_modifiers(params: &Value) -> u8 {
    u8::from(params["alt"].as_bool().unwrap_or(false))
        | (u8::from(params["ctrl"].as_bool().unwrap_or(false)) << 1)
        | (u8::from(params["meta"].as_bool().unwrap_or(false)) << 2)
        | (u8::from(params["shift"].as_bool().unwrap_or(false)) << 3)
}

fn browser_input_command(method: &str, params: &Value) -> Option<(&'static str, Value)> {
    match method {
        "pointer" => {
            let kind = params["type"].as_str()?;
            if !["mousePressed", "mouseReleased", "mouseMoved", "mouseWheel"].contains(&kind) {
                return None;
            }
            let x = params["x"].as_f64().filter(|value| value.is_finite() && *value >= 0.0)?;
            let y = params["y"].as_f64().filter(|value| value.is_finite() && *value >= 0.0)?;
            let mut command = json!({
                "type": kind,
                "x": x,
                "y": y,
                "modifiers": browser_input_modifiers(params),
            });
            if kind == "mouseWheel" {
                command["deltaX"] = json!(params["deltaX"].as_f64().unwrap_or(0.0));
                command["deltaY"] = json!(params["deltaY"].as_f64().unwrap_or(0.0));
            } else {
                command["button"] = json!(if kind == "mouseMoved" { "none" } else { "left" });
                command["clickCount"] = json!(params["clickCount"].as_u64().filter(|value| (1..=3).contains(value)).unwrap_or(1));
            }
            Some(("Input.dispatchMouseEvent", command))
        }
        "touch" => {
            let kind = params["type"].as_str()?;
            if !["touchStart", "touchMove", "touchEnd", "touchCancel"].contains(&kind) {
                return None;
            }
            let points = params["points"].as_array()?;
            if points.len() > 5 {
                return None;
            }
            let mut touch_points = Vec::with_capacity(points.len());
            for point in points {
                let x = point["x"].as_f64().filter(|value| value.is_finite() && *value >= 0.0)?;
                let y = point["y"].as_f64().filter(|value| value.is_finite() && *value >= 0.0)?;
                let id = point["id"].as_u64().and_then(|value| u32::try_from(value).ok()).unwrap_or(0);
                touch_points.push(json!({"x":x,"y":y,"id":id,"radiusX":1,"radiusY":1,"force":1}));
            }
            Some(("Input.dispatchTouchEvent", json!({
                "type": kind,
                "touchPoints": touch_points,
                "modifiers": browser_input_modifiers(params),
            })))
        }
        "text" => params["text"]
            .as_str()
            .filter(|text| !text.is_empty() && text.chars().count() <= 4096)
            .map(|text| ("Input.insertText", json!({"text":text}))),
        "key" => {
            let kind = params["type"].as_str().filter(|kind| ["keyDown", "keyUp"].contains(kind))?;
            let key = params["key"].as_str().filter(|key| [
                "Tab", "Enter", "Backspace", "Delete", "Escape", "ArrowLeft", "ArrowRight",
                "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown",
            ].contains(key))?;
            let code = match key {
                "Tab" => 9,
                "Enter" => 13,
                "Backspace" => 8,
                "Escape" => 27,
                "Delete" => 46,
                "ArrowLeft" => 37,
                "ArrowUp" => 38,
                "ArrowRight" => 39,
                "ArrowDown" => 40,
                "Home" => 36,
                "End" => 35,
                "PageUp" => 33,
                "PageDown" => 34,
                _ => 0,
            };
            Some(("Input.dispatchKeyEvent", json!({
                "type": kind,
                "key": key,
                "windowsVirtualKeyCode": code,
                "nativeVirtualKeyCode": code,
                "modifiers": browser_input_modifiers(params),
            })))
        }
        _ => None,
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoredBrowserPreview {
    target: BrowserTarget,
    open: bool,
}

fn browser_listener(browser: BrowserTarget, repository: PathBuf) -> Listener {
    let job = format!("browser:{}", browser.target);
    Listener {browser:Some(browser),repository,job,
        pid:0,inode:String::new(),start:String::new(),host:Ipv4Addr::LOCALHOST.into(),port:0}
}

fn load_browser_previews(config: &Path) -> Result<()> {
    static LOADED: OnceLock<std::sync::Mutex<BTreeSet<PathBuf>>> = OnceLock::new();
    let mut loaded = LOADED.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner());
    if loaded.contains(config) { return Ok(()); }
    let path = config.join("browser-previews.json");
    let records: BTreeMap<String, StoredBrowserPreview> = match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => return Err(error.into()),
    };
    let mut mappings = registry().lock().unwrap_or_else(|p| p.into_inner());
    for (id, record) in records {
        if valid_id(&id) {
            mappings.entry(id).or_insert_with(|| Registration {
                listener: browser_listener(record.target, PathBuf::new()), open: record.open,
            });
        }
    }
    loaded.insert(config.to_owned());
    Ok(())
}

fn persist_browser_previews(config: &Path) -> Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let mappings = registry().lock().unwrap_or_else(|p| p.into_inner());
    let records: BTreeMap<_, _> = mappings.iter().filter_map(|(id, registration)| {
        registration.listener.browser.as_ref().map(|target| (id, StoredBrowserPreview {
            target: target.clone(), open: registration.open,
        }))
    }).collect();
    let path = config.join("browser-previews.json");
    let bytes = serde_json::to_vec(&records)?;
    if std::fs::read(&path).is_ok_and(|old| old == bytes) { return Ok(()); }
    let temporary = config.join(format!(".browser-previews-{}", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() { let _ = std::fs::remove_file(temporary); }
    result
}

async fn browser_previews(config: &Path, public: &str, repository: Option<&Path>) -> Result<Vec<Value>> {
    let endpoint = match crate::linux_browser::existing_endpoint(config).await {
        Ok(endpoint) => endpoint,
        Err(_) => return Ok(Vec::new()),
    };
    let pages = match crate::linux_browser::owned_pages(config).await {
        Ok(pages) => pages,
        Err(_) => return Ok(Vec::new()),
    };
    load_browser_previews(config)?;
    let targets: BTreeSet<String> = pages.iter().map(|page| page.target.clone()).collect();
    registry().lock().unwrap_or_else(|p| p.into_inner()).retain(|_, registration| {
        registration.listener.browser.as_ref().is_none_or(|target| {
            target.endpoint == endpoint && targets.contains(&target.target)
        })
    });
    let mut output = Vec::new();
    for page in pages.into_iter().filter(|page| {
        page.url != "chrome://newtab/" && repository.is_none_or(|root| page.owner.repository.as_path() == root)
    }) {
        let browser = BrowserTarget {endpoint:endpoint.clone(), target:page.target.clone()};
        let listener = browser_listener(browser, page.owner.repository.clone());
        let id = assign_id(&listener);
        let state = preview_state(&id).context("Preview registration disappeared")?;
        output.push(json!({"id":id,"kind":"browser","public_url":format!("{}/",origin(public,&id)?),
            "local_url":page.url,"state":state,"job":listener.job,"title":page.title,
            "target_id":page.target,"repository":page.owner.repository.to_string_lossy(),
            "project":page.owner.project,"work_session":page.owner.session}));
    }
    persist_browser_previews(config)?;
    Ok(output)
}

async fn browser_proxy(config: &Path, mut request: Request<Incoming>, id: &str, path: &str,
    target: BrowserTarget, shutdown: &CancellationToken) -> Result<Response<crate::server::HttpBody>> {
    use tokio_tungstenite::{connect_async, tungstenite::{Message, protocol::Role}};
    let endpoint = crate::linux_browser::existing_endpoint(config).await?;
    if endpoint != target.endpoint { bail!("Browser preview expired") }
    let owned = crate::linux_browser::owned_pages(config).await?;
    if !owned.iter().any(|page| page.target == target.target) { bail!("Browser preview is not Developer-owned") }
    let tabs: Vec<Value> = reqwest::Client::builder().no_proxy().build()?
        .get(format!("{endpoint}/json/list")).send().await?.error_for_status()?.json().await?;
    let tab = tabs.iter().find(|tab| tab["id"] == target.target && tab["type"] == "page")
        .context("Browser target closed; preview expired")?;
    if path == "/" && request.method() == hyper::Method::GET {
        return Ok(Response::builder().header("content-type","text/html; charset=utf-8")
            .header("cache-control","no-store")
            .header("content-security-policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self'; frame-ancestors 'none'")
            .body(Full::new(Bytes::from_static(include_bytes!("preview-browser.html"))).boxed_unsync())?);
    }
    if path == "/revoke" && request.method() == hyper::Method::POST {
        let origin = request.headers().get("origin").and_then(|v| v.to_str().ok()).context("Owner origin required")?;
        let host = reqwest::Url::parse(origin)?.host_str().unwrap_or("").to_owned();
        if !host.starts_with(&format!("p-{id}.")) {bail!("Preview origin mismatch")}

        set_preview_open(id, false)?;
        persist_browser_previews(config)?;
        return Ok(Response::new(Full::new(Bytes::from_static(b"Preview closed")).boxed_unsync()));
    }
    if path != "/interaction" || request.method() != hyper::Method::GET {bail!("Unknown Browser preview route")}
    let origin = request.headers().get("origin").and_then(|h| h.to_str().ok()).context("Owner origin required")?;
    let origin_host = reqwest::Url::parse(origin)?.host_str().context("Invalid preview origin")?.to_owned();
    if !origin_host.starts_with(&format!("p-{id}.")) {bail!("Browser preview origin mismatch")}
    let key = request.headers().get("sec-websocket-key").context("WebSocket key required")?.to_str()?;
    let accept = tokio_tungstenite::tungstenite::handshake::derive_accept_key(key.as_bytes());
    let socket_url = tab["webSocketDebuggerUrl"].as_str().context("Browser tab unavailable")?;
    let socket = reqwest::Url::parse(socket_url)?;
    let base = reqwest::Url::parse(&endpoint)?;
    if socket.scheme() != "ws" || socket.host_str() != Some("127.0.0.1") || socket.port() != base.port()
        || socket.path() != format!("/devtools/page/{}",target.target) {bail!("Invalid Browser target socket")}
    let (mut cdp, _) = connect_async(socket_url).await?;
    let upgrade = hyper::upgrade::on(&mut request);
    let stop = shutdown.clone();
    let id = id.to_owned();
    tokio::spawn(async move {
        let result: Result<()> = async {
            let upgraded = upgrade.await?;
            let mut owner = tokio_tungstenite::WebSocketStream::from_raw_socket(TokioIo::new(upgraded),Role::Server,None).await;
            let mut sequence = 1u64;
            cdp.send(Message::Text(json!({
                "id":sequence,
                "method":"Page.startScreencast",
                "params":{
                    "format":"jpeg",
                    "quality":75,
                    "everyNthFrame":1
                }
            }).to_string().into())).await?;
            // Cloudflare closes idle WebSockets. Keep static tabs active and
            // check revocation even when Chrome emits no new images.
            let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(30));
            heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            heartbeat.tick().await;
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    _ = heartbeat.tick() => {
                        if !preview_is_open(&id) { break; }
                        owner.send(Message::Ping(Bytes::new())).await.context("preview viewer heartbeat")?;
                    }
                    message = cdp.next() => {
                        let text = match message {
                            Some(Ok(Message::Text(text))) => text,
                            Some(Ok(Message::Ping(_) | Message::Pong(_))) => { cdp.flush().await?; continue; }
                            Some(Ok(Message::Close(frame))) => { eprintln!("Browser target closed preview {id}: {frame:?}"); break; }
                            Some(Err(error)) => return Err(error).context("Chrome preview stream"),
                            Some(Ok(_)) => continue,
                            None => break,
                        };
                        let value: Value = serde_json::from_str(&text)?;
                        if value["method"] == "Page.screencastFrame" {
                            if !preview_is_open(&id) {break}
                            let frame=&value["params"];
                            owner.send(Message::Text(json!({"image":frame["data"],"metadata":frame["metadata"]}).to_string().into())).await?;
                            // Acknowledge only after delivery. Chrome supplies backpressure.
                            sequence+=1;
                            cdp.send(Message::Text(json!({"id":sequence,"method":"Page.screencastFrameAck",
                                "params":{"sessionId":frame["sessionId"]}}).to_string().into())).await?;
                        }
                    },
                    message = owner.next() => {
                        let text = match message {
                            Some(Ok(Message::Text(text))) => text,
                            Some(Ok(Message::Ping(_) | Message::Pong(_))) => { owner.flush().await?; continue; }
                            Some(Ok(Message::Close(_))) | None => break,
                            Some(Err(error)) => return Err(error).context("preview viewer stream"),
                            Some(Ok(_)) => continue,
                        };
                        if !preview_is_open(&id) {break}
                        let value: Value = serde_json::from_str(&text)?;
                        let method=value["method"].as_str().unwrap_or("");
                        let params=&value["params"];
                        // Public input is translated through a small allowlist, never forwarded as arbitrary CDP.
                        if let Some((method,params))=browser_input_command(method,params) {
                            sequence+=1;
                            cdp.send(Message::Text(json!({"id":sequence,"method":method,"params":params}).to_string().into())).await?;
                        }
                    }
                }
            }
            let _=cdp.send(Message::Text(json!({"id":sequence+1,"method":"Page.stopScreencast"}).to_string().into())).await;
            let _=owner.close(None).await;
            Ok(())
        }.await;
        if let Err(error)=result { eprintln!("Browser preview disconnected: {error}"); }
    });
    Ok(Response::builder().status(StatusCode::SWITCHING_PROTOCOLS)
        .header("upgrade","websocket").header("connection","Upgrade").header("sec-websocket-accept",accept)
        .body(Empty::<Bytes>::new().boxed_unsync())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_regression_preview_includes_only_validated_project_workspaces() {
        let root = std::env::temp_dir().join(format!("developer-preview-branches-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        let git = |args: &[&str]| {
            assert!(std::process::Command::new("git").current_dir(&repository)
                .env("GIT_AUTHOR_NAME", "Fixture").env("GIT_AUTHOR_EMAIL", "fixture@example.test")
                .env("GIT_COMMITTER_NAME", "Fixture").env("GIT_COMMITTER_EMAIL", "fixture@example.test")
                .args(args).output().unwrap().status.success());
        };
        git(&["init", "--quiet", "--initial-branch=fixture-base"]);
        git(&["commit", "--quiet", "--allow-empty", "-m", "Fixture"]);
        std::fs::write(root.join("runtime.json"), serde_json::to_vec(&json!({
            "projects":{"Fixture":{"repository":repository}}
        })).unwrap()).unwrap();
        let branch = crate::workspace::repository_branch(&root, "Fixture", &repository,
            Some("feature-fixture"), Some("fixture-base")).unwrap();
        let external = root.join("external");
        git(&["worktree", "add", "-b", "external-fixture", external.to_str().unwrap(), "fixture-base"]);
        let roots = listener_roots(&root, None).unwrap();
        assert_eq!(roots, BTreeSet::from([repository, branch.root.clone()]));
        assert_eq!(listener_roots(&root, Some(&branch.root)).unwrap(), BTreeSet::from([branch.root]));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn static_view_restarts_after_completed_generation() {
        let root = std::env::temp_dir().join(format!(
            "developer-static-preview-restart-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        let base = "static-preview:/repo/site/index.html";
        let command = "static-view-fixture";

        let mut completed = crate::host_job::test_running_job_for_request(
            &root,
            &root,
            command,
            0,
            false,
            base,
        )
        .unwrap();
        let completed_id = completed.job_id().to_owned();
        completed.complete_success().unwrap();

        let next_key = static_view_restart_key(base, &completed_id);
        let running = crate::host_job::test_running_job_for_request(
            &root,
            &root,
            command,
            0,
            false,
            &next_key,
        )
        .unwrap();
        let expected_job_id = running.job_id().to_owned();

        assert_eq!(
            start_or_reuse_static_view_job(&root, &root, command, base).unwrap(),
            expected_job_id
        );

        drop(running);
        drop(completed);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn static_view_serves_landing_and_same_folder_asset() {
        let root = std::env::temp_dir().join(format!("developer-static-preview-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("index.html"), b"<link rel=\"stylesheet\" href=\"asset.css\">").unwrap();
        std::fs::write(root.join("asset.css"), b"body{display:block}").unwrap();
        let root = std::fs::canonicalize(root).unwrap();

        let landing = static_view_response(
            root.clone(),
            "index.html".into(),
            Request::builder().uri("/").body(()).unwrap(),
        ).await.unwrap();
        assert_eq!(landing.status(), StatusCode::OK);
        let landing_body = landing.into_body().collect().await.unwrap().to_bytes();
        assert!(std::str::from_utf8(&landing_body).unwrap().contains("asset.css"));

        let asset = static_view_response(
            root.clone(),
            "index.html".into(),
            Request::builder().uri("/asset.css").body(()).unwrap(),
        ).await.unwrap();
        assert_eq!(asset.status(), StatusCode::OK);
        let asset_body = asset.into_body().collect().await.unwrap().to_bytes();
        assert_eq!(asset_body.as_ref(), b"body{display:block}");

        std::fs::remove_dir_all(root).unwrap();
    }

    async fn fixture(inspector: bool) -> (Listener, tokio::task::JoinHandle<()>) {
        use http_body_util::Full;
        use hyper::service::service_fn;
        use std::os::fd::AsRawFd;
        let socket = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        socket.set_nonblocking(true).unwrap();
        let port = socket.local_addr().unwrap().port();
        let pid = std::process::id();
        let link = std::fs::read_link(format!("/proc/{pid}/fd/{}", socket.as_raw_fd())).unwrap();
        let inode = link
            .to_str()
            .unwrap()
            .strip_prefix("socket:[")
            .unwrap()
            .strip_suffix(']')
            .unwrap()
            .to_owned();
        let listener = Listener {
            browser: None,
            repository: std::env::temp_dir(),
            job: "fixture".into(),
            pid,
            inode,
            start: process_start(pid).unwrap(),
            host: Ipv4Addr::LOCALHOST.into(),
            port,
        };
        let socket = tokio::net::TcpListener::from_std(socket).unwrap();
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = socket.accept().await {
                tokio::spawn(async move {
                    let service = service_fn(move |_: Request<Incoming>| async move {
                        Ok::<_, Infallible>(
                            Response::builder()
                                .header(
                                    "Content-Type",
                                    if inspector {
                                        "application/json"
                                    } else {
                                        "text/html"
                                    },
                                )
                                .body(Full::new(Bytes::from_static(if inspector {
                                    br#"{"Browser":"node.js/fixture","Protocol-Version":"1.1"}"#
                                } else {
                                    b"not found"
                                })))
                                .unwrap(),
                        )
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        (listener, task)
    }

    #[tokio::test]
    async fn readiness_rejects_debuggers_and_invalidates_closed_socket() {
        let budget = Duration::from_secs(
            crate::core::runtime_config::TaskPolicyConfig::default().child_call_timeout_secs,
        );
        let (app, task) = fixture(false).await;
        assert!(http_ready(&app, budget).await);
        task.abort();
        let _ = task.await;
        assert!(!http_ready(&app, budget).await);
        let (debugger, task) = fixture(true).await;
        assert!(!http_ready(&debugger, budget).await);
        task.abort();
        let _ = task.await;
    }
    #[test]
    fn preview_origin_is_stable_isolated_and_dns_safe() {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let first = origin("https://developer.example.test", &id).unwrap();
        assert_eq!(
            first,
            origin("https://developer.example.test", &id).unwrap()
        );
        let host = reqwest::Url::parse(&first).unwrap();
        let label = host.host_str().unwrap().split('.').next().unwrap();
        assert!(
            label.len() <= 63
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        );
        assert_ne!(
            first,
            origin(
                "https://developer.example.test",
                &uuid::Uuid::new_v4().simple().to_string()
            )
            .unwrap()
        );
        assert!(first.ends_with(".developer.example.test"));
        assert!(origin("https://developer.example.test", "18888").is_err());
    }
    #[test]
    fn preview_identity_tracks_logical_target_and_preserves_closed_state() {
        let a = Listener {
            browser: None,
            repository: std::env::temp_dir(),
            job: uuid::Uuid::new_v4().to_string(),
            pid: 1,
            inode: "1".into(),
            start: "1".into(),
            host: Ipv4Addr::LOCALHOST.into(),
            port: 18888,
        };
        let id = assign_id(&a);
        assert_eq!(id, assign_id(&a));
        assert_eq!(preview_state(&id), Some("open"));
        set_preview_open(&id, false).unwrap();

        let mut refreshed = a.clone();
        refreshed.pid = 2;
        refreshed.inode = "2".into();
        refreshed.start = "2".into();
        assert!(same_target(&a, &refreshed));
        assert!(!same_execution(&a, &refreshed));
        assert_eq!(assign_id(&refreshed), id);
        assert_eq!(preview_state(&id), Some("closed"));

        let mut unrelated = refreshed.clone();
        unrelated.job = uuid::Uuid::new_v4().to_string();
        assert!(!same_target(&refreshed, &unrelated));
        let next = assign_id(&unrelated);
        assert_ne!(id, next);

        let mut mappings = registry().lock().unwrap();
        mappings.remove(&id);
        mappings.remove(&next);
    }
    #[test]
    fn listener_parser_only_accepts_owned_loopback_compatible_listeners() {
        let line = "0: 0100007F:49C8 00000000:0000 0A 0 0 0 1001 0 123456";
        assert_eq!(parse_listener(line, false).unwrap().1, 18888);
        assert!(parse_listener(&line.replace("0100007F", "0101A8C0"), false).is_none());
        assert!(parse_listener(&line.replace(" 0A ", " 01 "), false).is_none());
    }
    #[test]
    fn preview_drops_control_credentials_but_keeps_application_auth() {
        let mut headers = hyper::HeaderMap::new();
        headers.insert("cf-access-jwt-assertion", "private".parse().unwrap());
        headers.insert("x-developer-transport-token", "private".parse().unwrap());
        headers.insert("authorization", "Bearer application".parse().unwrap());
        headers.insert(
            "cookie",
            "CF_Authorization=private; app_session=own".parse().unwrap(),
        );
        strip_private_headers(&mut headers);
        assert!(!headers.contains_key("cf-access-jwt-assertion"));
        assert!(!headers.contains_key("x-developer-transport-token"));
        assert_eq!(headers["cookie"], "app_session=own");
        assert_eq!(headers["authorization"], "Bearer application");
    }
}
