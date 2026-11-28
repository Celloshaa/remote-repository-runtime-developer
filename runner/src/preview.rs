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
use serde_json::{Value, json};
use tokio::net::TcpStream;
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

fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

// Ephemeral runtime state only; restart invalidates IDs and every access removes stale owners.
fn registry() -> &'static std::sync::Mutex<BTreeMap<String, Listener>> {
    static MAPPINGS: OnceLock<std::sync::Mutex<BTreeMap<String, Listener>>> = OnceLock::new();
    MAPPINGS.get_or_init(Default::default)
}

fn same_execution(a: &Listener, b: &Listener) -> bool {
    a.browser == b.browser
        && a.repository == b.repository
        && a.job == b.job
        && a.pid == b.pid
        && a.start == b.start
        && a.inode == b.inode
        && a.port == b.port
}

fn reconcile_registry(active: &[Listener]) {
    registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .retain(|_, old| old.browser.is_some() || active.iter().any(|now| same_execution(old, now)));
}

fn assign_id(listener: &Listener) -> String {
    let mut mappings = registry().lock().unwrap_or_else(|p| p.into_inner());
    if let Some((id, _)) = mappings
        .iter()
        .find(|(_, old)| same_execution(old, listener))
    {
        return id.clone();
    }
    loop {
        let id = uuid::Uuid::new_v4().simple().to_string();
        if !mappings.contains_key(&id) {
            mappings.insert(id.clone(), listener.clone());
            return id;
        }
    }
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

fn listeners(config: &Path, repository: Option<&Path>) -> Result<Vec<Listener>> {
    let runtime = crate::core::runtime_config::RuntimeConfig::load(config)?;
    let roots = if let Some(repository) = repository {
        BTreeSet::from([repository.to_path_buf()])
    } else {
        runtime
            .projects
            .values()
            .map(|p| PathBuf::from(&p.repository))
            .chain(
                runtime
                    .ephemeral_workspaces
                    .values()
                    .filter(|w| !w.archived)
                    .map(|w| PathBuf::from(&w.root)),
            )
            .collect()
    };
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
        let url = format!("{}/", origin(&public, &id)?);
        previews.push(json!({"kind":"local_app","public_url":url,"local_url":format!("http://localhost:{}/",listener.port),
            "state":"ready","job":format!("job:{}",listener.job),"title":format!("Local app :{}",listener.port)}));
    }
    previews.extend(browser_previews(&public).await?);
    let mut result = json!({"kind":"app_previews","previews":previews});
    if result["previews"].as_array().is_some_and(|a| a.len() == 1) {
        result["primary_url"] = result["previews"][0]["public_url"].clone();
    }
    Ok(result)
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
    let listener = registry()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(id)
        .cloned()
        .context("Preview expired or unavailable")?;
    if let Some(browser) = listener.browser {
        return browser_proxy(request, id, path, browser, shutdown).await;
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


#[derive(Clone, Debug, PartialEq, Eq)]
struct BrowserTarget {
    endpoint: String,
    target: String,
}

async fn browser_previews(public: &str) -> Result<Vec<Value>> {
    let endpoint = match crate::linux_browser::endpoint().await {
        Ok(endpoint) => endpoint,
        Err(_) => {
            registry().lock().unwrap_or_else(|p| p.into_inner()).retain(|_, row| row.browser.is_none());
            return Ok(Vec::new());
        }
    };
    let tabs: Vec<Value> = reqwest::Client::builder().no_proxy().build()?
        .get(format!("{endpoint}/json/list")).send().await?.error_for_status()?.json().await?;
    let targets: BTreeSet<String> = tabs.iter().filter(|tab| tab["type"] == "page")
        .filter_map(|tab| tab["id"].as_str().map(str::to_owned)).collect();
    registry().lock().unwrap_or_else(|p| p.into_inner()).retain(|_, row| {
        row.browser.as_ref().is_none_or(|target| target.endpoint == endpoint && targets.contains(&target.target))
    });
    let mut output = Vec::new();
    for tab in tabs.iter().filter(|tab| tab["type"] == "page") {
        let Some(target) = tab["id"].as_str() else {continue};
        let browser = BrowserTarget {endpoint:endpoint.clone(), target:target.into()};
        let listener = Listener {browser:Some(browser),repository:PathBuf::new(),job:format!("browser:{target}"),
            pid:0,inode:String::new(),start:String::new(),host:Ipv4Addr::LOCALHOST.into(),port:0};
        let id = assign_id(&listener);
        output.push(json!({"kind":"browser","public_url":format!("{}/",origin(public,&id)?),
            "local_url":tab["url"],"state":"ready","job":listener.job,
            "title":tab["title"].as_str().unwrap_or("Developer Browser"),"target_id":target}));
    }
    Ok(output)
}

async fn browser_proxy(mut request: Request<Incoming>, id: &str, path: &str,
    target: BrowserTarget, shutdown: &CancellationToken) -> Result<Response<crate::server::HttpBody>> {
    use tokio_tungstenite::{connect_async, tungstenite::{Message, protocol::Role}};
    let endpoint = crate::linux_browser::endpoint().await?;
    if endpoint != target.endpoint { bail!("Browser preview expired") }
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

        registry().lock().unwrap_or_else(|p| p.into_inner()).remove(id);
        return Ok(Response::new(Full::new(Bytes::from_static(b"Preview revoked")).boxed_unsync()));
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
            cdp.send(Message::Text(json!({"id":sequence,"method":"Page.startScreencast",
                "params":{"format":"jpeg","quality":70,"everyNthFrame":1}}).to_string().into())).await?;
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    message = cdp.next() => {
                        let Some(Ok(Message::Text(text))) = message else {break};
                        let value: Value = serde_json::from_str(&text)?;
                        if value["method"] == "Page.screencastFrame" {
                            if !registry().lock().unwrap_or_else(|p|p.into_inner()).contains_key(&id) {break}
                            let frame=&value["params"];
                            owner.send(Message::Text(json!({"image":frame["data"],"metadata":frame["metadata"]}).to_string().into())).await?;
                            // Acknowledge only after delivery. Chrome supplies backpressure.
                            sequence+=1;
                            cdp.send(Message::Text(json!({"id":sequence,"method":"Page.screencastFrameAck",
                                "params":{"sessionId":frame["sessionId"]}}).to_string().into())).await?;
                        }
                    },
                    message = owner.next() => {
                        let Some(Ok(Message::Text(text))) = message else {break};
                        if !registry().lock().unwrap_or_else(|p|p.into_inner()).contains_key(&id) {break}
                        let value: Value = serde_json::from_str(&text)?;
                        let method=value["method"].as_str().unwrap_or("");
                        let params=&value["params"];
                        // Public input is translated, never forwarded as arbitrary CDP.
                        let command=match method {
                            "pointer" if params["type"].as_str().is_some_and(|kind| ["mousePressed","mouseReleased","mouseWheel"].contains(&kind))
                                && params["x"].as_f64().is_some_and(|x| x.is_finite() && x>=0.0)
                                && params["y"].as_f64().is_some_and(|y| y.is_finite() && y>=0.0) => Some(("Input.dispatchMouseEvent",json!({
                                "type":params["type"],"x":params["x"],"y":params["y"],
                                "button":"left","clickCount":1,"deltaX":params["deltaX"].as_f64().unwrap_or(0.0),
                                "deltaY":params["deltaY"].as_f64().unwrap_or(0.0)}))),
                            "text" => params["text"].as_str().map(|text|("Input.insertText",json!({"text":text}))),
                            "key" => params["key"].as_str().filter(|key|["Tab","Enter","Backspace","Delete","Escape","ArrowLeft","ArrowRight","ArrowUp","ArrowDown"].contains(key))
                                .map(|key|("Input.dispatchKeyEvent",json!({"type":"keyDown","key":key,
                                    "windowsVirtualKeyCode":match key {"Tab"=>9,"Enter"=>13,"Backspace"=>8,"Escape"=>27,"Delete"=>46,"ArrowLeft"=>37,"ArrowUp"=>38,"ArrowRight"=>39,"ArrowDown"=>40,_=>0},
                                    "modifiers":if params["shift"]==true {8}else{0}}))),
                            _=>None,
                        };
                        if let Some((method,params))=command {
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
    fn preview_identity_never_rebinds_to_reused_port() {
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
        let mut b = a.clone();
        b.job = uuid::Uuid::new_v4().to_string();
        b.start = "2".into();
        assert!(!same_execution(&a, &b));
        let next = assign_id(&b);
        assert_ne!(id, next);
        let mut mappings = registry().lock().unwrap();
        mappings.retain(|_, entry| entry.job != a.job);
        assert!(!mappings.contains_key(&id));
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
