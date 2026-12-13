//! Natural FloeBrowser projection for Developer-owned Chrome tabs.
//! Browser identity is derived from live Developer ownership on every request.
//! The private helper carries FloeBrowser's protocol/resources; it is never a public CDP bridge.

use std::{
    collections::BTreeMap,
    convert::Infallible,
    ffi::OsString,
    fmt::Write as _,
    path::Path,
    sync::OnceLock,
};

use anyhow::{bail, Context as _, Result};
use futures_util::stream;
use http_body_util::{BodyExt as _, StreamBody};
use hyper::{
    body::Incoming,
    client::conn::http1,
    header::{HeaderName, HeaderValue, CONNECTION, HOST as HOST_HEADER, ORIGIN, UPGRADE},
    Request, Response, StatusCode,
};
use hyper_util::rt::TokioIo;
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use tokio::{
    io::{AsyncBufReadExt as _, BufReader},
    net::TcpStream,
    sync::Mutex,
};

use crate::{
    linux_browser,
    linux_browser_targets::OwnedPage,
    platform::{self, ShellChild},
};

const RUNTIME_COMPONENT: &str = "linux-runtime";
const NODE_RESOURCE: &str = "node";
const HOST_RESOURCE: &str = "browser_projection_host";
const TOKEN_HEADER: &str = "x-developer-projection-token";
const TARGET_HEADER: &str = "x-developer-browser-target";
const ID_HEADER: &str = "x-developer-browser-id";
const ORIGIN_HEADER: &str = "x-developer-browser-origin";

struct ProjectionHost {
    child: ShellChild,
    chrome_endpoint: String,
    port: u16,
    token: String,
}

#[derive(Clone)]
struct ProjectionHostHandle {
    port: u16,
    token: String,
}

static HOST: OnceLock<Mutex<Option<ProjectionHost>>> = OnceLock::new();

fn host_state() -> &'static Mutex<Option<ProjectionHost>> {
    HOST.get_or_init(|| Mutex::new(None))
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn public_id(target: &str) -> String {
    let digest = Sha256::digest(target.as_bytes());
    let mut id = String::with_capacity(32);
    for byte in &digest[..16] {
        let _ = write!(&mut id, "{byte:02x}");
    }
    id
}

pub(crate) async fn resolve_owned_page(config: &Path, id: &str) -> Result<Option<OwnedPage>> {
    if !valid_id(id) {
        return Ok(None);
    }
    Ok(linux_browser::owned_pages(config)
        .await?
        .into_iter()
        .find(|page| public_id(&page.target) == id))
}

pub(crate) async fn list(
    config: &Path,
    public_origin: &str,
    repository: Option<&Path>,
) -> Result<Vec<Value>> {
    let public_origin = public_origin.trim_end_matches('/');
    let pages = match linux_browser::owned_pages(config).await {
        Ok(pages) => pages,
        Err(error) if linux_browser::is_not_started(&error) => return Ok(Vec::new()),
        Err(error) => return Err(error.context("Developer Browser inventory unavailable")),
    };
    Ok(pages
        .into_iter()
        .filter(|page| {
            page.url != "chrome://newtab/"
                && repository.is_none_or(|root| page.owner.repository.as_path() == root)
        })
        .map(|page| {
            let id = public_id(&page.target);
            json!({
                "id": id,
                "kind": "browser",
                "public_url": format!("{public_origin}/browser/{id}/"),
                "local_url": page.url,
                "state": "open",
                "job": format!("browser:{id}"),
                "title": page.title,
                "repository": page.owner.repository.to_string_lossy(),
                "project": page.owner.project,
                "work_session": page.owner.session,
            })
        })
        .collect())
}

pub(crate) async fn close_tab(config: &Path, id: &str) -> Result<Value> {
    let page = resolve_owned_page(config, id)
        .await?
        .context("Browser tab expired, unavailable, or not Developer-owned")?;
    linux_browser::close_owned_target(config, &page.target).await?;
    Ok(json!({"id": id, "closed": true}))
}

async fn start_host(config: &Path, chrome_endpoint: &str) -> Result<ProjectionHost> {
    let node = crate::components::resource(config, RUNTIME_COMPONENT, None, NODE_RESOURCE)
        .context("linux-runtime Node resource is unavailable")?;
    let host = crate::components::resource(config, RUNTIME_COMPONENT, None, HOST_RESOURCE)
        .context("Browser projection host resource is unavailable")?;
    let directory = host
        .parent()
        .context("Browser projection host resource has no parent")?;
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let environment = BTreeMap::from([
        (
            "DEVELOPER_BROWSER_PROJECTION_TOKEN".to_owned(),
            token.clone(),
        ),
        (
            "DEVELOPER_BROWSER_CDP_ENDPOINT".to_owned(),
            chrome_endpoint.to_owned(),
        ),
    ]);
    let arguments = vec![OsString::from(host.as_os_str())];
    let mut child =
        platform::spawn_captured_program_with_environment(&node, &arguments, directory, &environment)
            .await?;
    let stdout = child
        .take_stdout()
        .context("Browser projection host stdout is unavailable")?;
    let mut lines = BufReader::new(stdout);
    let mut line = String::new();
    tokio::select! {
        read = lines.read_line(&mut line) => {
            if read.context("Cannot read Browser projection readiness")? == 0 {
                bail!("Browser projection host exited before readiness");
            }
        }
        status = child.wait() => {
            bail!("Browser projection host exited before readiness: {}", status?);
        }
    }
    let ready: Value =
        serde_json::from_str(line.trim()).context("Invalid Browser projection readiness")?;
    let port = ready
        .get("port")
        .and_then(Value::as_u64)
        .and_then(|value| u16::try_from(value).ok())
        .filter(|port| *port != 0)
        .context("Browser projection readiness has no valid port")?;
    Ok(ProjectionHost {
        child,
        chrome_endpoint: chrome_endpoint.to_owned(),
        port,
        token,
    })
}

async fn projection_host(config: &Path) -> Result<ProjectionHostHandle> {
    let chrome_endpoint = linux_browser::existing_endpoint(config).await?;
    let mut state = host_state().lock().await;
    let reusable = match state.as_mut() {
        Some(host) if host.chrome_endpoint == chrome_endpoint => host.child.try_wait()?.is_none(),
        _ => false,
    };
    if !reusable {
        if let Some(old) = state.take() {
            let _ = old.child.terminate_tree();
        }
        *state = Some(start_host(config, &chrome_endpoint).await?);
    }
    let host = state
        .as_ref()
        .context("Browser projection host is unavailable")?;
    Ok(ProjectionHostHandle {
        port: host.port,
        token: host.token.clone(),
    })
}

fn websocket_upgrade(request: &Request<Incoming>) -> bool {
    request
        .headers()
        .get(UPGRADE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
        && request
            .headers()
            .get(CONNECTION)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| {
                value
                    .split(',')
                    .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
            })
}

fn strip_owner_headers(headers: &mut hyper::HeaderMap) {
    let remove = headers
        .keys()
        .filter(|name| {
            let name = name.as_str();
            name.starts_with("cf-")
                || name.starts_with("x-developer-")
                || name.starts_with("x-forwarded-")
                || name.eq_ignore_ascii_case("forwarded")
                || name.eq_ignore_ascii_case("authorization")
                || name.eq_ignore_ascii_case("cookie")
        })
        .cloned()
        .collect::<Vec<_>>();
    for name in remove {
        headers.remove(name);
    }
}

async fn bridge_upgrades(
    incoming: hyper::upgrade::OnUpgrade,
    upstream: hyper::upgrade::OnUpgrade,
) {
    let (Ok(incoming), Ok(upstream)) = tokio::join!(incoming, upstream) else {
        return;
    };
    let mut incoming = TokioIo::new(incoming);
    let mut upstream = TokioIo::new(upstream);
    let _ = tokio::io::copy_bidirectional(&mut incoming, &mut upstream).await;
}

pub(crate) async fn proxy(
    config: &Path,
    mut request: Request<Incoming>,
    id: &str,
    public_path: &str,
) -> Result<Response<crate::server::HttpBody>> {
    let page = resolve_owned_page(config, id)
        .await?
        .context("Browser tab expired, unavailable, or not Developer-owned")?;
    let host = projection_host(config).await?;
    let public_origin = crate::observability::install(config)?
        .public_origin
        .context("Public Developer origin is not configured")?;
    let public_origin = public_origin.trim_end_matches('/');

    let upgrade = websocket_upgrade(&request);
    if upgrade {
        let origin = request
            .headers()
            .get(ORIGIN)
            .and_then(|value| value.to_str().ok())
            .context("Browser projection WebSocket Origin is required")?;
        if origin != public_origin {
            bail!("Browser projection WebSocket Origin mismatch");
        }
    }
    if request.method() == hyper::Method::POST {
        let origin = request
            .headers()
            .get(ORIGIN)
            .and_then(|value| value.to_str().ok())
            .context("Browser projection POST Origin is required")?;
        if origin != public_origin {
            bail!("Browser projection POST Origin mismatch");
        }
    }

    let incoming_upgrade = upgrade.then(|| hyper::upgrade::on(&mut request));
    *request.uri_mut() = public_path.parse()?;
    strip_owner_headers(request.headers_mut());
    request
        .headers_mut()
        .insert(HOST_HEADER, format!("127.0.0.1:{}", host.port).parse()?);
    request.headers_mut().insert(
        HeaderName::from_static(TOKEN_HEADER),
        HeaderValue::from_str(&host.token)?,
    );
    request.headers_mut().insert(
        HeaderName::from_static(TARGET_HEADER),
        HeaderValue::from_str(&page.target)?,
    );
    request.headers_mut().insert(
        HeaderName::from_static(ID_HEADER),
        HeaderValue::from_str(id)?,
    );
    request.headers_mut().insert(
        HeaderName::from_static(ORIGIN_HEADER),
        HeaderValue::from_str(public_origin)?,
    );

    let socket = TcpStream::connect(("127.0.0.1", host.port))
        .await
        .context("Cannot connect to Browser projection host")?;
    let (mut sender, connection) = http1::handshake(TokioIo::new(socket)).await?;
    tokio::spawn(async move {
        let _ = connection.with_upgrades().await;
    });
    let mut response = sender
        .send_request(request)
        .await
        .context("Browser projection host request failed")?;

    if let Some(incoming_upgrade) = incoming_upgrade {
        if response.status() == StatusCode::SWITCHING_PROTOCOLS {
            let upstream_upgrade = hyper::upgrade::on(&mut response);
            tokio::spawn(bridge_upgrades(incoming_upgrade, upstream_upgrade));
        }
    }

    let (mut parts, body) = response.into_parts();
    parts
        .headers
        .insert("cache-control", "no-store".parse()?);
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
