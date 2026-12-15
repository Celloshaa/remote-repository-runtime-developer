//! Runner instance-scoped loopback surface: `POST /r/<self-slug>` and local-only `GET /version`.
//! The only owner UI is the Edge `/r` application; no Runner embeds or serves UI assets.
//!
//! Every MCP POST is validated against its mirrored routing headers, because the Runner is
//! one of the two body processors of `CONTRACT.json.mcpTransport.bodyProcessorValidation`.

use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result};
use futures_util::stream;
use http_body_util::{BodyExt, Full, Limited, StreamBody, combinators::UnsyncBoxBody};
use hyper::body::{Bytes, Frame, Incoming};
use hyper::header::{ACCEPT, ALLOW, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, ORIGIN};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

use crate::contract::{CONTRACT_SHA256, MCP_REVISION, ManageProjectsInput, RELEASE_VERSION};
use crate::lease::LeaseMap;
use crate::{core, observability};

pub(crate) type HttpBody = UnsyncBoxBody<Bytes, Infallible>;

const VERSION_PATH: &str = "/version";
const JSON: &str = "application/json";
const EVENT_STREAM: &str = "text/event-stream";
pub(crate) const OWNER_CAPABILITY_BODY_LIMIT: usize = 16 * 1024;

const OWNER_PROJECT_BODY_LIMIT: usize = crate::repository_policy::MAX_BYTES + 1024;
// CONTRACT.json.heavyCompute.internalHeader. Missing/unknown is deliberately LOCAL.
const HEAVY_COMPUTE_HEADER: &str = "X-Repository-Heavy-Compute";
#[cfg(windows)]
pub(crate) const GENERATION_LEASE_HEADER: &str = "x-developer-generation-lease";
#[cfg(windows)]
pub(crate) const GENERATION_LEASE_RELEASE_HEADER: &str = "x-developer-generation-lease-release";
#[cfg(windows)]
pub(crate) const GENERATION_TASK_HEADER: &str = "x-developer-generation-task";
#[cfg(windows)]
pub(crate) const GENERATION_TASK_RELEASE_HEADER: &str = "x-developer-generation-task-release";
#[cfg(windows)]
pub(crate) const GENERATION_TOKEN_HEADER: &str = "x-developer-generation-token";
#[cfg(windows)]
pub(crate) const GENERATION_RESTART_HEADER: &str = "x-developer-generation-restart";
#[cfg(windows)]
const GENERATION_SHUTDOWN_PATH: &str = "/_developer/generation/shutdown";

const OWNER_ALL_DOMAINS: &[&str] = &[
    "projects",
    "active_work",
    "runs",
    "connection",
    "execution",
    "capabilities",
    "components",
    "network",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OwnerChangeRevisions {
    projects: u64,
    active_work: u64,
    runs: u64,
    connection: u64,
    execution: u64,
    capabilities: u64,
    components: u64,
    network: u64,
}

impl OwnerChangeRevisions {
    fn changed_domains(self, previous: Self) -> Vec<&'static str> {
        let mut domains = Vec::new();
        if self.projects != previous.projects {
            domains.push("projects");
        }
        if self.active_work != previous.active_work {
            domains.push("active_work");
        }
        if self.runs != previous.runs {
            domains.push("runs");
        }
        if self.connection != previous.connection {
            domains.push("connection");
        }
        if self.execution != previous.execution {
            domains.push("execution");
        }
        if self.capabilities != previous.capabilities {
            domains.push("capabilities");
        }
        if self.components != previous.components {
            domains.push("components");
        }
        if self.network != previous.network {
            domains.push("network");
        }
        domains
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OwnerChangeKind {
    Configuration(OwnerConfigurationDomains),
    Job,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OwnerConfigurationDomains {
    projects: bool,
    connection: bool,
    execution: bool,
    capabilities: bool,
    components: bool,
    network: bool,
}

impl OwnerConfigurationDomains {
    fn is_empty(self) -> bool {
        !self.projects
            && !self.connection
            && !self.execution
            && !self.capabilities
            && !self.components
            && !self.network
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OwnerConfigurationSnapshot {
    runtime: Option<[u8; 32]>,
    instance: Option<[u8; 32]>,
    remote: OwnerRemoteConfigurationSnapshot,
}

fn owner_file_digest(path: &Path) -> Result<Option<[u8; 32]>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(Sha256::digest(bytes).into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

type OwnerRemoteConfigurationSnapshot = (
    Option<[u8; 32]>,
    Option<[u8; 32]>,
    Option<[u8; 32]>,
    Option<[u8; 32]>,
    Option<[u8; 32]>,
    Option<[u8; 32]>,
);

#[cfg(any(windows, test))]
fn owner_remote_configuration_snapshot(
    config_dir: &Path,
) -> Result<OwnerRemoteConfigurationSnapshot> {
    Ok((
        owner_file_digest(&config_dir.join(crate::remote_access::INSTALL_FILE))?,
        owner_file_digest(&config_dir.join(crate::remote_access::CLOUDFLARE_SECRET_FILE))?,
        owner_file_digest(&config_dir.join(crate::remote_access::TUNNEL_SECRET_FILE))?,
        owner_file_digest(&config_dir.join(crate::remote_access::LEGACY_CLOUDFLARE_SECRET_FILE))?,
        owner_file_digest(&config_dir.join(crate::remote_access::LEGACY_TUNNEL_SECRET_FILE))?,
        owner_file_digest(&config_dir.join(crate::remote_access::PROFILE_INDEX_FILE))?,
    ))
}

#[cfg(all(not(windows), not(test)))]
fn owner_remote_configuration_snapshot(
    _config_dir: &Path,
) -> Result<OwnerRemoteConfigurationSnapshot> {
    Ok((None, None, None, None, None, None))
}

impl OwnerConfigurationSnapshot {
    fn load(config_dir: &Path) -> Result<Self> {
        Ok(Self {
            runtime: owner_file_digest(&config_dir.join(crate::core::runtime_config::FILE_NAME))?,
            instance: owner_file_digest(
                &config_dir.join(crate::execution_target::INSTANCE_SETTINGS_FILE),
            )?,
            remote: owner_remote_configuration_snapshot(config_dir)?,
        })
    }

    fn changed_domains(&self, previous: &Self) -> OwnerConfigurationDomains {
        let mut changed = OwnerConfigurationDomains::default();
        if self.runtime != previous.runtime {
            changed.projects = true;
            changed.capabilities = true;
            changed.components = true;
        }
        if self.instance != previous.instance {
            changed.projects = true;
            changed.execution = true;
            changed.network = true;
        }
        if self.remote != previous.remote {
            changed.connection = true;
            changed.network = true;
        }
        changed
    }
}

/// The immutable process state of LIFECYCLE.md §18 step 4: the exact Origin values this
/// Runner accepts. Nothing else is loaded at startup and no Cloudflare API call is made.
pub(crate) struct Runner {
    origins: std::sync::RwLock<Vec<String>>,
    pub(crate) slug: String,
    pub(crate) lease_owner: String,
    listen: String,
    bind_listen: String,
    generation_token: Option<String>,
    external_lease_count: AtomicUsize,
    external_foreground_count: AtomicUsize,
    pub(crate) config_dir: PathBuf,
    pub(crate) leases: LeaseMap,
    pub(crate) project_transition: Arc<tokio::sync::RwLock<()>>,
    pub(crate) event_state_lock: tokio::sync::Mutex<()>,
    pub(crate) event_changed: tokio::sync::Notify,
    owner_change_revision: tokio::sync::watch::Sender<OwnerChangeRevisions>,
}

fn validate_public_origin(public_origin: Option<String>) -> Result<Vec<String>> {
    let Some(public_origin) = public_origin else {
        return Ok(Vec::new());
    };
    let remote =
        reqwest::Url::parse(&public_origin).context("install public_origin is not a valid URL")?;
    if remote.scheme() != "https"
        || remote.host_str().is_none()
        || remote.port().is_some()
        || remote.username() != ""
        || remote.password().is_some()
        || remote.path() != "/"
        || remote.query().is_some()
        || remote.fragment().is_some()
        || remote.origin().ascii_serialization() != public_origin
    {
        anyhow::bail!("install public_origin must be an exact canonical HTTPS origin");
    }
    Ok(vec![public_origin])
}

impl Runner {
    /// Load and validate the exact installation state of one explicit local instance.
    pub(crate) fn load(config_dir: PathBuf) -> Result<Self> {
        Self::load_with_generation(config_dir, None, None)
    }

    #[cfg(windows)]
    pub(crate) fn load_generation_core(
        config_dir: PathBuf,
        bind_listen: String,
        generation_token: String,
    ) -> Result<Self> {
        Self::load_with_generation(config_dir, Some(bind_listen), Some(generation_token))
    }

    fn load_with_generation(
        config_dir: PathBuf,
        bind_override: Option<String>,
        generation_token: Option<String>,
    ) -> Result<Self> {
        let install = observability::install(&config_dir)?;
        if !crate::lease::is_slug(&install.slug) {
            anyhow::bail!("install.json contains an invalid Runner slug");
        }
        if !crate::lease::is_owner(&install.lease_owner) {
            anyhow::bail!("install.json contains an invalid lease owner");
        }
        let address: SocketAddr = install
            .listen
            .parse()
            .with_context(|| format!("install listener {:?} is invalid", install.listen))?;
        match address.ip() {
            IpAddr::V4(ip) if ip == Ipv4Addr::LOCALHOST && address.port() != 0 => {}
            _ => anyhow::bail!("install listener must be exactly 127.0.0.1:<1..65535>"),
        }
        let bind_listen = bind_override.unwrap_or_else(|| install.listen.clone());
        let bind_address: SocketAddr = bind_listen
            .parse()
            .with_context(|| format!("Runner bind listener {bind_listen:?} is invalid"))?;
        match bind_address.ip() {
            IpAddr::V4(ip) if ip == Ipv4Addr::LOCALHOST && bind_address.port() != 0 => {}
            _ => anyhow::bail!("Runner bind listener must be exactly 127.0.0.1:<1..65535>"),
        }
        let origins = validate_public_origin(install.public_origin)?;
        crate::host_job::reconcile_stale(&config_dir)
            .context("cannot reconcile stale durable managed execution state")?;
        let (owner_change_revision, _) =
            tokio::sync::watch::channel(OwnerChangeRevisions::default());
        Ok(Self {
            origins: std::sync::RwLock::new(origins),
            slug: install.slug,
            lease_owner: install.lease_owner,
            listen: install.listen,
            bind_listen,
            generation_token,
            external_lease_count: AtomicUsize::new(0),
            external_foreground_count: AtomicUsize::new(0),
            config_dir,
            leases: LeaseMap::default(),
            project_transition: Arc::new(tokio::sync::RwLock::new(())),
            event_state_lock: tokio::sync::Mutex::new(()),
            event_changed: tokio::sync::Notify::new(),
            owner_change_revision,
        })
    }

    pub(crate) fn origin_allowed(&self, origin: Option<&str>) -> bool {
        match origin {
            // Origin is validated only when present; it is not an authorization mechanism.
            None => true,
            Some(origin) => self
                .origins
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .iter()
                .any(|allowed| allowed == origin),
        }
    }

    #[cfg(windows)]
    pub(crate) fn bind_listen(&self) -> &str {
        &self.bind_listen
    }

    #[cfg(windows)]
    pub(crate) fn generation_token(&self) -> Option<&str> {
        self.generation_token.as_deref()
    }

    #[cfg(windows)]
    pub(crate) fn set_external_lease_count(&self, leases: usize) {
        self.external_lease_count.store(leases, Ordering::Release);
    }

    #[cfg(windows)]
    pub(crate) fn begin_external_foreground(&self) {
        self.external_foreground_count
            .fetch_add(1, Ordering::AcqRel);
    }

    #[cfg(windows)]
    pub(crate) fn end_external_foreground(&self) {
        self.external_foreground_count
            .fetch_sub(1, Ordering::AcqRel);
    }

    #[cfg(windows)]
    pub(crate) fn lifecycle_lease_count(&self) -> usize {
        self.leases
            .len()
            .saturating_add(self.external_lease_count.load(Ordering::Acquire))
    }

    #[cfg(windows)]
    pub(crate) fn external_foreground_count(&self) -> usize {
        self.external_foreground_count.load(Ordering::Acquire)
    }

    pub(crate) fn local_origin(&self) -> String {
        format!("http://{}", self.listen)
    }

    pub(crate) fn public_origin(&self) -> Option<String> {
        self.origins
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .first()
            .cloned()
    }

    #[cfg(windows)]
    pub(crate) fn listen(&self) -> &str {
        &self.listen
    }

    #[cfg(windows)]
    pub(crate) fn set_public_origin(&self, public_origin: Option<String>) -> Result<()> {
        let origins = validate_public_origin(public_origin)?;
        *self
            .origins
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = origins;
        Ok(())
    }

    fn mcp_path(&self) -> String {
        format!("/r/{}", self.slug)
    }
}

/// LIFECYCLE.md §18 in order: bind or fail, verify the Phase-0-approved provider-free native
/// integration path, then serve. The empty LeaseMap and the single Runner-wide configuration
/// mutex of step 3 belong to that native runtime and are created with it, so nothing is
/// started before step 2 succeeds.
pub async fn serve(config_dir: PathBuf) -> Result<()> {
    let shutdown = CancellationToken::new();
    #[cfg(target_os = "linux")]
    let signal = {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        let cancellation = shutdown.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = terminate.recv() => {},
                _ = tokio::signal::ctrl_c() => {},
            }
            cancellation.cancel();
        })
    };
    let result = serve_with_shutdown(config_dir, shutdown, false).await;
    #[cfg(target_os = "linux")]
    signal.abort();
    result
}

pub(crate) async fn serve_with_shutdown(
    config_dir: PathBuf,
    shutdown: CancellationToken,
    service_mode: bool,
) -> Result<()> {
    serve_instance(config_dir, shutdown, service_mode, None, None, true).await
}

#[cfg(windows)]
pub(crate) async fn serve_generation_core(
    config_dir: PathBuf,
    bind_listen: String,
    generation_token: String,
) -> Result<()> {
    serve_instance(
        config_dir,
        CancellationToken::new(),
        false,
        Some(bind_listen),
        Some(generation_token),
        false,
    )
    .await
}

async fn serve_instance(
    config_dir: PathBuf,
    shutdown: CancellationToken,
    service_mode: bool,
    bind_override: Option<String>,
    generation_token: Option<String>,
    own_lifecycle: bool,
) -> Result<()> {
    crate::platform::validate_runner_host()?;
    #[cfg(windows)]
    if own_lifecycle {
        crate::remote_access::recover(&config_dir)
            .context("cannot recover an interrupted remote-access configuration change")?;
        crate::windows_release::reconcile(&config_dir)
            .context("cannot reconcile packaged Developer engineering capabilities")?;
    }
    #[cfg(windows)]
    let runner = Arc::new(match (bind_override, generation_token) {
        (Some(bind), Some(token)) => Runner::load_generation_core(config_dir, bind, token)?,
        (None, None) => Runner::load(config_dir)?,
        _ => anyhow::bail!("generation core bind/token must be supplied together"),
    });
    #[cfg(not(windows))]
    let runner = {
        let _ = (bind_override, generation_token);
        Arc::new(Runner::load(config_dir)?)
    };

    // Recovery uses existing persisted ownership, not a timer or idle timeout.
    let recovery_runner = Arc::clone(&runner);
    tokio::spawn(async move {
        for error in crate::turn_resources::reconcile(&recovery_runner).await {
            eprintln!("TURN_RESOURCE_CLEANUP_FAILED: {error}");
        }
    });

    #[cfg(windows)]
    if own_lifecycle {
        start_baseline_components(Arc::clone(&runner));
    }

    let listener = TcpListener::bind(&runner.bind_listen)
        .await
        .with_context(|| format!("cannot bind {}", runner.bind_listen))?;

    // Platform readiness is emitted only after the process listener is actually bound.
    crate::platform::notify_ready(std::env::var_os("NOTIFY_SOCKET").as_deref())
        .context("cannot notify the service manager that the Runner is ready")?;

    #[cfg(windows)]
    let _lifecycle = if own_lifecycle {
        Some(crate::agent_lifecycle::Host::start(
            Arc::clone(&runner),
            shutdown.clone(),
            service_mode,
        )?)
    } else {
        None
    };
    #[cfg(not(windows))]
    let _ = (service_mode, own_lifecycle);

    crate::events::start(Arc::clone(&runner), shutdown.clone());
    start_owner_observer(Arc::clone(&runner), shutdown.clone());
    println!("Runner listening on http://{}", runner.bind_listen);
    accept(listener, runner, shutdown).await
}

#[cfg(windows)]
pub(crate) fn start_baseline_components(runner: Arc<Runner>) {
    tokio::spawn(async move {
        let providers = active_provider_names(&runner);
        match crate::components::mutate(
            &runner.config_dir,
            crate::components::MutationRequest {
                action: "install-baseline".into(),
                id: None,
            },
            &providers,
            Some(runner.project_transition.as_ref()),
        )
        .await
        {
            Ok(_) => {
                let _transition = runner.project_transition.write().await;
                if let Err(error) = crate::windows_release::reconcile(&runner.config_dir) {
                    eprintln!("Developer baseline component reconciliation failed: {error:#}");
                }
            }
            Err(error) => {
                eprintln!("Developer baseline component installation deferred: {error:#}");
            }
        }
    });
}

/// One connection per accepted loopback socket. The duplicated read-only socket exists only
/// to observe peer disconnect while Hyper owns transport reads. Cancellation is propagated to
/// the active request-owned tool so process-backed tools cannot outlive their caller.
async fn accept(
    listener: TcpListener,
    runner: Arc<Runner>,
    shutdown: CancellationToken,
) -> Result<()> {
    let mut connections = tokio::task::JoinSet::new();
    loop {
        let accepted = tokio::select! {
            _ = shutdown.cancelled() => break,
            accepted = listener.accept() => Some(accepted.context("the loopback listener failed")?),
            completed = connections.join_next(), if !connections.is_empty() => {
                if let Some(Err(error)) = completed {
                    eprintln!("loopback connection task failed: {error}");
                }
                None
            }
        };
        let Some((stream, _)) = accepted else {
            continue;
        };
        let (transport, observer) =
            duplicate_stream(stream).context("cannot create the connection-disconnect observer")?;
        let runner = Arc::clone(&runner);
        let process_shutdown = shutdown.clone();
        connections.spawn(async move {
            let cancellation = CancellationToken::new();
            let observer_cancellation = cancellation.clone();
            let monitor = tokio::spawn(crate::platform::observe_disconnect(
                observer,
                observer_cancellation,
            ));
            let service_cancellation = cancellation.clone();
            let service_process_shutdown = process_shutdown.clone();
            let service = service_fn(move |request: Request<Incoming>| {
                let runner = Arc::clone(&runner);
                let request_cancellation = service_cancellation.clone();
                let process_shutdown = service_process_shutdown.clone();
                async move {
                    Ok::<_, Infallible>(
                        route(runner, request, &request_cancellation, &process_shutdown).await,
                    )
                }
            });
            let connection = http1::Builder::new()
                .serve_connection(TokioIo::new(transport), service)
                .with_upgrades();
            tokio::pin!(connection);
            let result = tokio::select! {
                result = &mut connection => result,
                _ = process_shutdown.cancelled() => {
                    cancellation.cancel();
                    connection.as_mut().graceful_shutdown();
                    connection.await
                }
            };
            if let Err(error) = result {
                eprintln!("loopback connection failed: {error}");
            }
            cancellation.cancel();
            monitor.abort();
        });
    }
    while let Some(completed) = connections.join_next().await {
        if let Err(error) = completed {
            eprintln!("loopback connection task failed during shutdown: {error}");
        }
    }
    Ok(())
}

fn duplicate_stream(stream: TcpStream) -> std::io::Result<(TcpStream, TcpStream)> {
    let transport = stream.into_std()?;
    let observer = transport.try_clone()?;
    Ok((
        TcpStream::from_std(transport)?,
        TcpStream::from_std(observer)?,
    ))
}

#[cfg(target_os = "linux")]
pub(crate) fn owner_preview_roots(config: &std::path::Path, project: &str) -> Result<std::collections::BTreeSet<PathBuf>> {
    let resolved = crate::core::resolve_repository(config, project)
        .map_err(|_| anyhow::anyhow!("Preview project is unavailable"))?;
    Ok(crate::workspace::project_roots(config, project, &resolved.canonical_repository)?
        .into_iter().map(|(root, _)| root).collect())
}

/// Instance MCP, owner Activity and local version only; no embedded SPA.
async fn route(
    runner: Arc<Runner>,
    request: Request<Incoming>,
    cancellation: &CancellationToken,
    process_shutdown: &CancellationToken,
) -> Response<HttpBody> {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let mcp_path = runner.mcp_path();

    #[cfg(target_os = "linux")]
    if let Some(target) = path.strip_prefix(&format!("{mcp_path}/previews/")) {
        let mut parts = target.split('/');
        let id = parts.next().unwrap_or_default();
        let action = parts.next().unwrap_or_default();
        if parts.next().is_some() || !crate::preview::valid_id(id) {
            return not_found();
        }
        if method != Method::POST {
            return not_allowed("POST");
        }
        let result = match action {
            "open" => crate::preview::set_open(&runner.config_dir, id, true, cancellation).await,
            "close" => crate::preview::set_open(&runner.config_dir, id, false, cancellation).await,
            "close-tab" => crate::preview::close_browser_tab(&runner.config_dir, id, cancellation).await,
            _ => return not_found(),
        };
        return match result {
            Ok(value) => { notify_repository_outputs(&runner); json_response(StatusCode::OK, &value) },
            Err(error) => json_response(
                // A failed Chrome close is not evidence that the tab vanished.
                if action == "close-tab" { StatusCode::BAD_GATEWAY } else { StatusCode::NOT_FOUND },
                &json!({"error":"PreviewUnavailable","message":error.to_string()}),
            ),
        };
    }
    #[cfg(target_os = "linux")]
    if path == format!("{mcp_path}/previews") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        let query = reqwest::Url::parse(&format!(
            "http://preview.invalid/?{}",
            request.uri().query().unwrap_or_default()
        ));
        let project = query.ok().and_then(|url| {
            url.query_pairs()
                .find_map(|(key, value)| (key == "project").then(|| value.into_owned()))
        });
        let roots = match project.as_deref() {
            Some(project) => match owner_preview_roots(&runner.config_dir, project) {
                Ok(roots) => Some(roots),
                Err(_) => return not_found(),
            },
            None => None,
        };
        // Owner navigation is Project-wide; native lease Preview remains Workspace-scoped.
        return match crate::preview::list(&runner.config_dir, None, cancellation).await {
            Ok(mut value) => {
                if let Some(roots) = roots
                    && let Some(previews) = value["previews"].as_array_mut()
                {
                    previews.retain(|preview| {
                        if preview["kind"] == "browser" {
                            preview["repository"]
                                .as_str()
                                .is_some_and(|repository| roots.contains(std::path::Path::new(repository)))
                        } else {
                            preview["id"]
                                .as_str()
                                .is_some_and(|id| crate::preview::belongs_to_repositories(id, &roots))
                        }
                    });
                    value.as_object_mut().expect("Preview inventory is an object").remove("primary_url");
                }
                json_response(StatusCode::OK, &value)
            },
            Err(error) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error":error.to_string()}),
            ),
        };
    }
    #[cfg(target_os = "linux")]
    if let Some(target) = path.strip_prefix(&format!("{mcp_path}/browser/")) {
        let Some((id, projection_path)) = target.split_once('/') else {
            return not_found();
        };
        if !crate::browser_projection::valid_id(id) {
            return not_found();
        }
        let projection_path = format!(
            "/browser/{id}/{}{}",
            projection_path,
            request
                .uri()
                .query()
                .map(|query| format!("?{query}"))
                .unwrap_or_default()
        );
        return match crate::browser_projection::proxy(
            &runner.config_dir,
            request,
            id,
            &projection_path,
        )
        .await
        {
            Ok(response) => response,
            Err(error) => {
                eprintln!("Browser projection unavailable for {id}: {error:#}");
                json_response(
                    StatusCode::NOT_FOUND,
                    &json!({"error":"PreviewUnavailable","message":"Browser preview is unavailable."}),
                )
            }
        };
    }
    #[cfg(target_os = "linux")]
    if let Some(target) = path.strip_prefix(&format!("{mcp_path}/preview/")) {
        let Some((id, app_path)) = target.split_once('/') else {
            return not_found();
        };
        let app_path = format!(
            "/{}{}",
            app_path,
            request
                .uri()
                .query()
                .map(|q| format!("?{q}"))
                .unwrap_or_default()
        );
        return match crate::preview::proxy(
            &runner.config_dir,
            request,
            id,
            &app_path,
            process_shutdown,
            cancellation,
        )
        .await
        {
            Ok(response) => response,
            Err(error) => json_response(
                StatusCode::NOT_FOUND,
                &json!({"error":"PreviewUnavailable","message":error.to_string()}),
            ),
        };
    }

    #[cfg(windows)]
    if path == GENERATION_SHUTDOWN_PATH {
        if method != Method::POST {
            return not_allowed("POST");
        }
        let Some(expected) = runner.generation_token() else {
            return not_found();
        };
        let supplied = request
            .headers()
            .get(GENERATION_TOKEN_HEADER)
            .and_then(|value| value.to_str().ok());
        if supplied != Some(expected) {
            return forbidden();
        }
        process_shutdown.cancel();
        return json_response(StatusCode::OK, &json!({"state":"shutting_down"}));
    }

    if path == format!("{mcp_path}/observe") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        if !accepts_event_stream(&request) {
            return json_response(
                StatusCode::NOT_ACCEPTABLE,
                &json!({"error":"Accept must include text/event-stream"}),
            );
        }
        return owner_stream_route(Arc::clone(&runner), cancellation.clone());
    }

    if path == format!("{mcp_path}/usage") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        let snapshot = crate::usage::snapshot(&runner.config_dir).await;
        return json_response(
            StatusCode::OK,
            &serde_json::to_value(snapshot).unwrap_or_else(|_| {
                json!({
                    "error": "Usage snapshot unavailable"
                })
            }),
        );
    }

    if path == format!("{mcp_path}/connection") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_connection_route(&runner).await;
    }

    if path == format!("{mcp_path}/onboarding") {
        if method != Method::GET && method != Method::PUT {
            return not_allowed("GET, PUT");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_onboarding_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/projects") {
        if method != Method::GET && method != Method::PUT && method != Method::POST {
            return not_allowed("GET, PUT, POST");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_projects_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/runs") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_runs_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/execution") {
        if method != Method::GET && method != Method::PUT && method != Method::POST {
            return not_allowed("GET, PUT, POST");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_execution_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/network") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_network_route(&runner);
    }

    if path == format!("{mcp_path}/network/test") {
        if method != Method::POST {
            return not_allowed("POST");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_network_test_route(&runner).await;
    }

    if path == format!("{mcp_path}/memory") {
        if method != Method::GET && method != Method::PUT && method != Method::DELETE {
            return not_allowed("GET, PUT, DELETE");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_memory_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/components") {
        if method != Method::GET && method != Method::PUT {
            return not_allowed("GET, PUT");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return components_route(Arc::clone(&runner), request).await;
    }

    if path == format!("{mcp_path}/artifacts/content") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return artifact_content_route(&runner, request).await;
    }
    if path == format!("{mcp_path}/artifacts") {
        if method != Method::GET && method != Method::PUT {
            return not_allowed("GET, PUT");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return artifacts_route(Arc::clone(&runner), request).await;
    }

    if path == format!("{mcp_path}/capabilities") {
        if method != Method::GET && method != Method::PUT {
            return not_allowed("GET, PUT");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return capabilities_route(Arc::clone(&runner), request, cancellation).await;
    }

    if path == format!("{mcp_path}/credentials") {
        if method != Method::GET && method != Method::POST {
            return not_allowed("GET, POST");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_credentials_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/workers-ai") {
        if method != Method::GET && method != Method::PUT {
            return not_allowed("GET, PUT");
        }
        if method == Method::PUT
            && !runner.origin_allowed(
                request
                    .headers()
                    .get(ORIGIN)
                    .and_then(|value| value.to_str().ok()),
            )
        {
            return forbidden();
        }
        if method == Method::PUT {
            let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
                .collect()
                .await
            {
                Ok(body) => body.to_bytes(),
                Err(_) => {
                    return json_response(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        &json!({"error":"Workers AI settings exceed the owner request limit"}),
                    );
                }
            };
            let mut value: Value = match serde_json::from_slice(&bytes) {
                Ok(value) => value,
                Err(_) => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Invalid settings"}),
                    );
                }
            };
            // Settings own account/activation metadata; token edits belong to Tokens & proxy.
            if let Some(account) = value.get_mut("primary").and_then(Value::as_object_mut) {
                if account.contains_key("api_token") {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Edit tokens in Tokens & proxy"}),
                    );
                }
                let token =
                    crate::vault::read(&runner.config_dir, crate::retrieval::PRIMARY_CREDENTIAL)
                        .unwrap_or_default();
                account.insert("api_token".into(), json!(token));
            }
            if let Some(backups) = value.get_mut("backups").and_then(Value::as_array_mut) {
                for (index, backup) in backups.iter_mut().enumerate() {
                    let Some(account) = backup.as_object_mut() else {
                        return json_response(
                            StatusCode::BAD_REQUEST,
                            &json!({"error":"Invalid backup settings"}),
                        );
                    };
                    if account.contains_key("api_token") {
                        return json_response(
                            StatusCode::BAD_REQUEST,
                            &json!({"error":"Edit tokens in Tokens & proxy"}),
                        );
                    }
                    let id = crate::retrieval::backup_credential_id(index);
                    let token = crate::vault::read(&runner.config_dir, &id).unwrap_or_default();
                    account.insert("api_token".into(), json!(token));
                }
            }
            let settings: crate::retrieval::Settings = match serde_json::from_value(value) {
                Ok(settings) => settings,
                Err(_) => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Invalid settings"}),
                    );
                }
            };
            if let Err(error) = crate::retrieval::save(&runner.config_dir, settings).await {
                return json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()}));
            }
        }
        return match crate::retrieval::load(&runner.config_dir) {
            Ok(settings) => json_response(
                StatusCode::OK,
                &json!({"settings":{
                    "primary":{"account_id":settings.primary.account_id},
                    "backups":settings.backups.into_iter().map(|account|json!({"account_id":account.account_id})).collect::<Vec<_>>(),
                    "state":settings.state
                },"model":crate::retrieval::MODEL}),
            ),
            Err(_) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error":"Workers AI settings unavailable"}),
            ),
        };
    }

    if path == format!("{mcp_path}/events") {
        if method != Method::POST {
            return not_allowed("POST");
        }
        let owner_hash = match request
            .headers()
            .get(crate::events::PRINCIPAL_HEADER)
            .and_then(|value| value.to_str().ok())
        {
            Some(value) => value.to_owned(),
            None => return forbidden(),
        };
        let auth_expires = match request
            .headers()
            .get(crate::events::AUTH_EXPIRES_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok())
        {
            Some(value) => value,
            None => return forbidden(),
        };
        let body = match Limited::new(request.into_body(), 64 * 1024).collect().await {
            Ok(body) => body.to_bytes(),
            Err(_) => {
                return json_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    &json!({"jsonrpc":"2.0","id":Value::Null,"error":{"code":-32600,"message":"Invalid Request"}}),
                );
            }
        };
        let response =
            crate::events::handle_json_rpc(&runner, &body, &owner_hash, auth_expires).await;
        return json_response(StatusCode::OK, &response);
    }

    if path == format!("{mcp_path}/activity/receipt") {
        if method != Method::POST {
            return not_allowed("POST");
        }
        return activity_receipt_route(&runner, request).await;
    }

    if path == format!("{mcp_path}/history/observe") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        if !accepts_event_stream(&request) {
            return json_response(
                StatusCode::NOT_ACCEPTABLE,
                &json!({"error":"Accept must include text/event-stream"}),
            );
        }
        return owner_history_stream_route(Arc::clone(&runner), &request, cancellation.clone());
    }

    if path == format!("{mcp_path}/history") {
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return match method {
            Method::GET => owner_history_route(&runner, &request, false),
            Method::POST => owner_guidance_send_route(&runner, request).await,
            Method::PUT => owner_history_close_turn_route(&runner, &request).await,
            Method::DELETE => owner_history_delete_route(&runner, &request),
            _ => not_allowed("GET, POST, PUT, DELETE"),
        };
    }

    if path == format!("{mcp_path}/history/log") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        return owner_history_route(&runner, &request, true);
    }

    if path == format!("{mcp_path}/activity") {
        if method != Method::GET {
            return not_allowed("GET");
        }
        if !runner.origin_allowed(
            request
                .headers()
                .get(ORIGIN)
                .and_then(|value| value.to_str().ok()),
        ) {
            return forbidden();
        }
        if request
            .uri()
            .query()
            .is_some_and(|query| query.split('&').any(|part| part.starts_with("payload=")))
        {
            return activity_diagnostic_route(&runner, &request);
        }
        return json_response(
            StatusCode::GONE,
            &json!({
                "error":"RepositoryHistoryMoved",
                "message":"Repository history is available through the owner /history surface or model open_repository/query_history/read_log_item."
            }),
        );
    }
    if path == mcp_path {
        return if method == Method::POST {
            mcp_post(Arc::clone(&runner), request, cancellation).await
        } else {
            not_allowed("POST")
        };
    }
    if path == VERSION_PATH {
        return if method == Method::GET {
            version()
        } else {
            not_allowed("GET")
        };
    }
    if method == Method::GET {
        return not_found();
    }
    not_allowed("GET, POST, DELETE")
}

/// its `http_status:404` catch-all, so this never leaves the machine.
fn colab_offload_enabled(header: Option<&str>) -> bool {
    header == Some("colab")
}

#[cfg(windows)]
fn append_generation_handle(headers: &mut hyper::HeaderMap, header: &'static str, handle: &str) {
    if let Ok(value) = hyper::header::HeaderValue::from_str(handle) {
        headers.append(header, value);
    }
}

#[cfg(windows)]
fn stamp_generation_affinity_headers(
    headers: &mut hyper::HeaderMap,
    method: Option<&str>,
    name: Option<&str>,
    bytes: &[u8],
) {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return;
    };
    let Some(result) = value.get("result") else {
        return;
    };

    if method == Some("tools/call")
        && name == Some("open_repository")
        && let Some(lease) = result
            .get("structuredContent")
            .and_then(|structured| structured.get("lease"))
            .and_then(Value::as_str)
    {
        append_generation_handle(headers, GENERATION_LEASE_HEADER, lease);
    }

    let Some(task_id) = result.get("taskId").and_then(Value::as_str) else {
        return;
    };
    let terminal = result
        .get("status")
        .and_then(Value::as_str)
        .is_some_and(|status| matches!(status, "completed" | "failed" | "cancelled"));
    append_generation_handle(
        headers,
        if terminal {
            GENERATION_TASK_RELEASE_HEADER
        } else {
            GENERATION_TASK_HEADER
        },
        task_id,
    );
}

#[cfg(windows)]
fn restart_requested_by_response(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|value| value.get("result").cloned())
        .and_then(|result| result.get("structuredContent").cloned())
        .and_then(|structured| structured.get("kind").cloned())
        .and_then(|kind| kind.as_str().map(str::to_owned))
        .as_deref()
        == Some("runner_restart_requested")
}

fn version() -> Response<HttpBody> {
    static BUILD_SHA256: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let build = BUILD_SHA256.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|path| crate::resource_resolver::sha256_file(&path).ok())
    });
    let Some(build) = build else {
        return json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({"error":"BuildIdentityUnavailable"}),
        );
    };
    json_response(
        StatusCode::OK,
        &json!({
            "release_version": RELEASE_VERSION,
            "mcp_revision": MCP_REVISION,
            "contract_sha256": CONTRACT_SHA256,
            "build_sha256": build,
        }),
    )
}

/// One MCP POST handled directly by rmcp Streamable HTTP.
async fn mcp_post(
    runner: Arc<Runner>,
    request: Request<
        impl hyper::body::Body<Data = Bytes, Error: std::fmt::Display> + Send + 'static,
    >,
    cancellation: &CancellationToken,
) -> Response<HttpBody> {
    use rmcp::transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    };
    use tower::ServiceExt as _;

    if !runner.origin_allowed(
        request
            .headers()
            .get(ORIGIN)
            .and_then(|value| value.to_str().ok()),
    ) {
        return forbidden();
    }
    let (mut parts, body) = request.into_parts();
    if parts
        .headers
        .get(crate::contract::CONTRACT_HEADER)
        .is_some_and(|digest| digest.as_bytes() != CONTRACT_SHA256.as_bytes())
    {
        return json_response(
            StatusCode::CONFLICT,
            &json!({
                "error": "ContractGenerationMismatch",
                "expected": CONTRACT_SHA256,
                "received": parts.headers.get(crate::contract::CONTRACT_HEADER).and_then(|v| v.to_str().ok()),
            }),
        );
    }
    #[cfg(windows)]
    let generation_method = parts
        .headers
        .get(crate::contract::HEADER_MCP_METHOD)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    #[cfg(windows)]
    let generation_name = parts
        .headers
        .get(crate::contract::HEADER_MCP_NAME)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    #[cfg(windows)]
    let generation_lease = parts
        .headers
        .get(crate::contract::HEADER_MCP_PARAM_LEASE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    // The SDK uses substring media checks. Parse exact media types before delegation,
    // then canonicalize only these transport headers for its case-sensitive matcher.
    let json_media = parts
        .headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<mime::Mime>().ok())
        .is_some_and(|value| value.essence_str() == "application/json");
    if !json_media {
        return json_response(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            &json!({"error":"Content-Type must be application/json"}),
        );
    }
    let accepted = parts
        .headers
        .get(hyper::header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            value
                .split(',')
                .filter_map(|item| item.trim().parse::<mime::Mime>().ok())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if !["application/json", "text/event-stream"]
        .iter()
        .all(|required| {
            accepted
                .iter()
                .any(|value| value.essence_str() == *required)
        })
    {
        return json_response(
            StatusCode::NOT_ACCEPTABLE,
            &json!({"error":"Accept must list application/json and text/event-stream"}),
        );
    }
    parts.headers.insert(
        CONTENT_TYPE,
        hyper::header::HeaderValue::from_static("application/json"),
    );
    parts.headers.insert(
        hyper::header::ACCEPT,
        hyper::header::HeaderValue::from_static("application/json, text/event-stream"),
    );
    // rmcp 3.5 still maps every body-deserialization failure to plain-text415.
    // Retain bytes for error classification only; valid MCP parsing stays SDK-owned.
    // This extra payload retention is the cost of correcting the SDK boundary without a fork.
    let bytes = match body.collect().await {
        Ok(body) => body.to_bytes(),
        Err(error) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Cannot read request body","message":error.to_string()}),
            );
        }
    };
    let capture = Arc::new(crate::activity::transport::Capture::new(
        bytes.clone(),
        &parts.headers,
    ));
    let request = Request::from_parts(parts, Full::new(bytes.clone()));
    let colab_offload_enabled = request
        .headers()
        .get(HEAVY_COMPUTE_HEADER)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| colab_offload_enabled(Some(value)));

    let handler =
        crate::mcp_server::DeveloperServer::new(Arc::clone(&runner), colab_offload_enabled)
            .with_request_capture(Arc::clone(&capture));
    let config = StreamableHttpServerConfig::default()
        .disable_allowed_hosts()
        .disable_allowed_origins()
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_sse_retry(None)
        // No product requirement supports the SDK default4MiB ceiling. Addressability
        // and the deployed provider remain the actual capacity boundaries.
        .with_max_request_body_bytes(usize::MAX)
        .with_legacy_session_mode(false)
        .with_stateless_protocol_metadata_required(true)
        .with_cancellation_token(cancellation.child_token());
    let service: StreamableHttpService<crate::mcp_server::DeveloperServer, LocalSessionManager> =
        StreamableHttpService::new(move || Ok(handler.clone()), Default::default(), config);

    let service_result = crate::activity::transport::REQUEST
        .scope(Arc::clone(&capture), service.oneshot(request))
        .await;
    match service_result {
        Ok(response) if response.status() == StatusCode::UNSUPPORTED_MEDIA_TYPE => {
            malformed_json_response(&bytes)
        }
        Ok(response) => {
            let (mut parts, body) = response.into_parts();
            let response_bytes = match body.collect().await {
                Ok(body) => body.to_bytes(),
                Err(error) => {
                    return json_response(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &json!({"error":"InternalError","message":error.to_string()}),
                    );
                }
            };
            if let Some(context) = capture.serialized(&response_bytes)
                && let Ok(value) = hyper::header::HeaderValue::from_str(&context)
            {
                parts
                    .headers
                    .insert(crate::activity::transport::CONTEXT_HEADER, value);
            }
            #[cfg(windows)]
            if runner.generation_token().is_some() {
                stamp_generation_affinity_headers(
                    &mut parts.headers,
                    generation_method.as_deref(),
                    generation_name.as_deref(),
                    &response_bytes,
                );
                if generation_method.as_deref() == Some("tools/call")
                    && generation_name.as_deref() == Some("close_repository")
                    && let Some(lease) = generation_lease.as_deref()
                    && runner.leases.get(lease).is_none()
                {
                    append_generation_handle(
                        &mut parts.headers,
                        GENERATION_LEASE_RELEASE_HEADER,
                        lease,
                    );
                }
            }
            #[cfg(windows)]
            if restart_requested_by_response(&response_bytes) {
                if runner.generation_token().is_some() {
                    parts.headers.insert(
                        GENERATION_RESTART_HEADER,
                        hyper::header::HeaderValue::from_static("1"),
                    );
                } else {
                    let config_dir = runner.config_dir.clone();
                    tokio::spawn(async move {
                        // Legacy direct mode keeps the existing Desktop-owned restart authority.
                        tokio::task::yield_now().await;
                        if let Err(error) =
                            crate::agent_lifecycle::request_desktop_restart(&config_dir)
                        {
                            eprintln!("Developer Desktop restart activation failed: {error:#}");
                        }
                    });
                }
            }
            Response::from_parts(parts, Full::new(response_bytes).boxed_unsync())
        }
        Err(error) => json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({"error":"InternalError","message":error.to_string()}),
        ),
    }
}

fn malformed_json_response(bytes: &[u8]) -> Response<HttpBody> {
    let (code, message, id) = match serde_json::from_slice::<Value>(bytes) {
        Err(_) => (-32700, "Parse error", None),
        Ok(value) => (
            -32600,
            "Invalid request",
            value
                .get("id")
                .filter(|id| id.is_string() || id.as_i64().is_some() || id.as_u64().is_some())
                .cloned(),
        ),
    };
    let mut response = json!({"jsonrpc":"2.0","error":{"code":code,"message":message}});
    if let Some(id) = id {
        response["id"] = id;
    }
    json_response(StatusCode::BAD_REQUEST, &response)
}

/// A disallowed Origin on `POST /r/<self-slug>`, in the Edge Worker's wording so both entry points
/// refuse a cross-origin browser identically.
fn forbidden() -> Response<HttpBody> {
    json_response(StatusCode::FORBIDDEN, &json!({ "error": "Forbidden" }))
}

fn not_found() -> Response<HttpBody> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Full::new(Bytes::new()).boxed_unsync())
        .expect("an empty 404 is always constructible")
}

/// The wrong method on one of the fixed local paths.
fn not_allowed(allow: &str) -> Response<HttpBody> {
    Response::builder()
        .status(StatusCode::METHOD_NOT_ALLOWED)
        .header(ALLOW, allow)
        .body(Full::new(Bytes::new()).boxed_unsync())
        .expect("an empty 405 is always constructible")
}

fn json_response(status: StatusCode, body: &Value) -> Response<HttpBody> {
    let bytes = serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec());
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, JSON)
        .body(Full::new(Bytes::from(bytes)).boxed_unsync())
        .expect("a JSON response is always constructible")
}

/// Edge authorizes the owner before forwarding through the existing service-auth tunnel.
/// Loopback is the local owner boundary, matching the existing Runner deployment model.
async fn capability_snapshot(
    runner: &Runner,
    project: &str,
    cancellation: &CancellationToken,
) -> Result<Value> {
    let config = crate::core::runtime_config::RuntimeConfig::load(&runner.config_dir)?;
    let project_config = config
        .projects
        .get(project)
        .with_context(|| format!("project {project:?} is unavailable"))?;
    let repository = std::fs::canonicalize(&project_config.repository)
        .with_context(|| format!("repository {:?} is unavailable", project_config.repository))?;
    let lease = runner.leases.get_by_repository(&repository);
    let lease_active = lease.is_some();
    let active_servers = lease
        .as_ref()
        .map(|lease| lease.runtime.owner_server_names())
        .unwrap_or_default();
    let active_skills = lease
        .as_ref()
        .map(|lease| lease.runtime.owner_skill_identities())
        .unwrap_or_default();
    let enabled_servers = config
        .servers
        .iter()
        .filter(|(_, server)| server.enabled)
        .map(|(name, _)| name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let _ = cancellation; // Live provider tests are explicit owner actions.
    let mut server_names = config
        .servers
        .keys()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    server_names.extend(active_servers.iter().cloned());
    let mut mcp_servers = Vec::new();
    for name in server_names {
        let configured_on_runner = config.servers.contains_key(&name);
        let enabled = enabled_servers.contains(&name);
        let active_in_current_lease = lease.as_ref().map(|_| active_servers.contains(&name));
        let mut row = crate::mcp_lifecycle::safe_inventory(&name, config.servers.get(&name));
        row["configured_on_runner"] = json!(configured_on_runner);
        row["enabled"] = json!(enabled);
        row["active_in_current_lease"] = json!(active_in_current_lease);
        row["projects"] = json!(if enabled {
            vec![project.to_string()]
        } else {
            Vec::<String>::new()
        });
        row["active_projects"] = json!(if active_in_current_lease == Some(true) {
            vec![project.to_string()]
        } else {
            Vec::<String>::new()
        });
        row["readiness_kind"] = json!(if enabled {
            "not-probed"
        } else {
            "not-applicable"
        });
        row["readiness_state"] = json!(if enabled {
            "configured-not-probed"
        } else {
            "disabled-on-runner"
        });
        row["remediation"] = json!(
            "Configuration is not a live health check. Test this provider explicitly in the selected repository when needed."
        );
        mcp_servers.push(row);
    }

    let inventory = crate::skills::inventory(&runner.config_dir)?;
    let current_items = inventory
        .get("skills")
        .and_then(Value::as_array)
        .context("Skill inventory is unavailable")?;
    let mut skills = std::collections::BTreeMap::<String, Value>::new();
    for item in current_items {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .context("Skill inventory name is unavailable")?;
        let mut row = json!({
            "name": name,
            "lifecycle_class": item["lifecycle_class"],
            "installed": item["installed"],
            "enabled": item["enabled"],
            "removed": item["removed"],
            "active_in_current_lease": lease.as_ref().map(|_| active_skills.contains_key(name)),
            "dependency_complete": item["dependency_complete"],
            "allowed_actions": item["allowed_actions"],
            "blocked_actions": item["blocked_actions"],
            "provenance": item["provenance"]
        });
        if let Some(remediation) = item.get("remediation") {
            row["remediation"] = remediation.clone();
        }
        skills.insert(name.to_string(), row);
    }
    for (name, identity) in active_skills {
        skills.entry(name.clone()).or_insert_with(|| {
            let reason =
                "This Skill remains in the current immutable lease but is absent from the current Runner registry.";
            json!({
                "name": name,
                "lifecycle_class": identity["lifecycle_class"],
                "installed": false,
                "enabled": false,
                "removed": true,
                "active_in_current_lease": true,
                "dependency_complete": true,
                "allowed_actions": [],
                "blocked_actions": [
                    {"action":"update","reason":reason},
                    {"action":"enable","reason":reason},
                    {"action":"disable","reason":reason},
                    {"action":"remove","reason":reason},
                    {"action":"reinstall","reason":reason}
                ],
                "provenance": identity["provenance"],
                "remediation": "Close/reopen the lease to drop the retained Skill, or reinstall the Skill for future leases."
            })
        });
    }

    let value = json!({
        "project": project,
        "lease_active": lease_active,
        "projects": [project],
        "mcp_servers": mcp_servers,
        "skills": skills.into_values().collect::<Vec<_>>()
    });
    // CONTRACT.json is the wire authority. Generated types are synchronized at
    // the static freeze gate; deserialization here prevents owner DTO drift.
    let typed: crate::contract::OwnerCapabilitiesResponse = serde_json::from_value(value)?;
    Ok(serde_json::to_value(typed)?)
}

async fn global_capability_snapshot(
    runner: &Runner,
    cancellation: &CancellationToken,
) -> Result<Value> {
    let config = crate::core::runtime_config::RuntimeConfig::load(&runner.config_dir)?;
    let mut projects = config.projects.keys().cloned().collect::<Vec<_>>();
    projects.sort();
    let mut lease_active = false;
    let mut servers = std::collections::BTreeMap::<String, Value>::new();
    let inventory = crate::skills::inventory(&runner.config_dir)?;
    let mut skills = std::collections::BTreeMap::<String, Value>::new();
    for item in inventory["skills"].as_array().into_iter().flatten() {
        let name = item["name"]
            .as_str()
            .context("Capability Skill name is unavailable")?
            .to_string();
        let mut row = json!({
            "name": name,
            "lifecycle_class": item["lifecycle_class"],
            "installed": item["installed"],
            "enabled": item["enabled"],
            "removed": item["removed"],
            "active_in_current_lease": false,
            "dependency_complete": item["dependency_complete"],
            "allowed_actions": item["allowed_actions"],
            "blocked_actions": item["blocked_actions"],
            "provenance": item["provenance"]
        });
        if let Some(remediation) = item.get("remediation") {
            row["remediation"] = remediation.clone();
        }
        skills.insert(name, row);
    }

    for (name, server) in &config.servers {
        let mut row = crate::mcp_lifecycle::safe_inventory(name, Some(server));
        row["configured_on_runner"] = json!(true);
        row["enabled"] = json!(server.enabled);
        row["active_in_current_lease"] = json!(false);
        row["projects"] = json!([]);
        row["active_projects"] = json!([]);
        row["readiness_kind"] = json!(if server.enabled {
            "not-probed"
        } else {
            "not-applicable"
        });
        row["readiness_state"] = json!(if server.enabled {
            "configured-not-probed"
        } else {
            "disabled-on-runner"
        });
        servers.insert(name.clone(), row);
    }
    for project in &projects {
        let snapshot = capability_snapshot(runner, project, cancellation).await?;
        lease_active |= snapshot["lease_active"].as_bool().unwrap_or(false);

        for row in snapshot["mcp_servers"].as_array().into_iter().flatten() {
            let name = row["name"]
                .as_str()
                .context("Capability MCP name is unavailable")?
                .to_string();
            let entry = servers.entry(name).or_insert_with(|| {
                let mut initial = row.clone();
                initial["projects"] = json!([]);
                initial["active_projects"] = json!([]);
                initial["enabled"] = json!(false);
                initial["active_in_current_lease"] = json!(false);
                initial
            });
            if row["enabled"].as_bool() == Some(true) {
                entry["enabled"] = json!(true);
                if let Some(array) = entry["projects"].as_array_mut() {
                    array.push(json!(project));
                }
            }
            if row["active_in_current_lease"].as_bool() == Some(true) {
                entry["active_in_current_lease"] = json!(true);
                if let Some(array) = entry["active_projects"].as_array_mut() {
                    array.push(json!(project));
                }
            }
            if entry["readiness_kind"] != row["readiness_kind"]
                || entry["readiness_state"] != row["readiness_state"]
            {
                entry["readiness_kind"] = json!("not-probed");
                entry["readiness_state"] = json!("varies-by-repository");
                entry["remediation"] = json!(
                    "Readiness differs by repository. Use the repository-scoped capability operation or representative provider tool when an exact live check is required."
                );
            }
        }

        for row in snapshot["skills"].as_array().into_iter().flatten() {
            let name = row["name"]
                .as_str()
                .context("Capability Skill name is unavailable")?
                .to_string();
            let entry = skills.entry(name).or_insert_with(|| row.clone());
            if row["active_in_current_lease"].as_bool() == Some(true) {
                entry["active_in_current_lease"] = json!(true);
            }
        }
    }

    let value = json!({
        "project": "global",
        "lease_active": lease_active,
        "projects": projects,
        "mcp_servers": servers.into_values().collect::<Vec<_>>(),
        "skills": skills.into_values().collect::<Vec<_>>()
    });
    let typed: crate::contract::OwnerCapabilitiesResponse = serde_json::from_value(value)?;
    Ok(serde_json::to_value(typed)?)
}

async fn owner_connection_route(runner: &Runner) -> Response<HttpBody> {
    #[cfg(any(windows, target_os = "linux"))]
    {
        match crate::observability::owner_connection_health(&runner.config_dir, &runner.slug).await
        {
            Ok(health) => json_response(StatusCode::OK, &health),
            Err(error) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error": error.to_string()}),
            ),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = runner;
        json_response(
            StatusCode::NOT_IMPLEMENTED,
            &json!({"error":"Connection health is not supported on this platform."}),
        )
    }
}
fn owner_network_route(runner: &Runner) -> Response<HttpBody> {
    match crate::network::snapshot(&runner.config_dir) {
        Ok(snapshot) => json_response(
            StatusCode::OK,
            &serde_json::to_value(snapshot).unwrap_or_else(|_| json!({})),
        ),
        Err(error) => json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            &json!({"error": error.to_string()}),
        ),
    }
}

async fn owner_network_test_route(runner: &Runner) -> Response<HttpBody> {
    json_response(
        StatusCode::OK,
        &serde_json::to_value(crate::network::test(&runner.config_dir).await)
            .unwrap_or_else(|_| json!({})),
    )
}

fn run_output_metadata(
    status: crate::host_job::Status,
    at_end: bool,
) -> Option<(crate::host_job::Job, bool)> {
    match status {
        crate::host_job::Status::Running { job } => Some((job, false)),
        crate::host_job::Status::Complete { job, .. } => Some((job, at_end)),
        crate::host_job::Status::Idle => None,
    }
}

async fn owner_runs_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    let query = request.uri().query().unwrap_or_default();
    let url = match reqwest::Url::parse(&format!("http://runs.invalid/?{query}")) {
        Ok(url) => url,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid Runs query"}),
            );
        }
    };
    let project = url
        .query_pairs()
        .find_map(|(key, value)| (key == "project").then(|| value.into_owned()));
    let Some(project) = project.filter(|value| !value.trim().is_empty()) else {
        return json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Runs requires a registered project"}),
        );
    };
    let resolved = match crate::core::resolve_repository(&runner.config_dir, &project) {
        Ok(resolved) => resolved,
        Err(_) => {
            return json_response(
                StatusCode::NOT_FOUND,
                &json!({"error":"Registered project is unavailable"}),
            );
        }
    };
    let value = |name: &str| {
        url.query_pairs()
            .find_map(|(key, value)| (key == name).then(|| value.into_owned()))
    };

    if let Some(job_id) = value("job").filter(|value| !value.is_empty()) {
        let offset = value("offset")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(0);
        let max_bytes = value("max_bytes")
            .and_then(|value| value.parse::<usize>().ok())
            .unwrap_or(16_384);
        if max_bytes == 0 || max_bytes > 65_536 {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Runs output max_bytes must be between 1 and 65536"}),
            );
        }
        return match crate::host_job::read_log_with_limit(
            &runner.config_dir,
            &resolved.canonical_repository,
            &job_id,
            offset,
            max_bytes,
        ) {
            Ok(Some(chunk)) => {
                let status = match crate::host_job::status(
                    &runner.config_dir,
                    &resolved.canonical_repository,
                    &job_id,
                ) {
                    Ok(Some(status)) => status,
                    Ok(None) => {
                        return json_response(
                            StatusCode::NOT_FOUND,
                            &json!({"error":"Run not found"}),
                        );
                    }
                    Err(error) => {
                        return json_response(
                            StatusCode::SERVICE_UNAVAILABLE,
                            &json!({"error":error.to_string()}),
                        );
                    }
                };
                match run_output_metadata(status, chunk.at_end) {
                    Some((job, done)) => json_response(
                        StatusCode::OK,
                        &json!({
                            "state":"output",
                            "job_id":chunk.job_id,
                            "offset":chunk.offset,
                            "next_offset":chunk.next_offset,
                            "output":chunk.data,
                            "done":done,
                            "job_state":job.state,
                            "exit_code":job.exit_code,
                            "completed_at":job.completed_at
                        }),
                    ),
                    None => json_response(StatusCode::NOT_FOUND, &json!({"error":"Run not found"})),
                }
            }
            Ok(None) => json_response(StatusCode::NOT_FOUND, &json!({"error":"Run not found"})),
            Err(error) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error":error.to_string()}),
            ),
        };
    }

    let offset = value("offset")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let limit = value("limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(10);
    if limit == 0 || limit > 50 {
        return json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Runs limit must be between 1 and 50"}),
        );
    }
    match crate::host_job::jobs_page(
        &runner.config_dir,
        &resolved.canonical_repository,
        offset,
        limit,
    ) {
        Ok((jobs, has_more)) => {
            let next_offset = offset.saturating_add(jobs.len());
            json_response(
                StatusCode::OK,
                &json!({
                    "state":"jobs",
                    "jobs":jobs,
                    "offset":offset,
                    "limit":limit,
                    "next_offset":next_offset,
                    "has_more":has_more
                }),
            )
        }
        Err(error) => json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            &json!({"error":error.to_string()}),
        ),
    }
}
async fn owner_execution_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    if request.method() == Method::GET {
        return match crate::execution_environment::snapshot(&runner.config_dir, &runner.leases)
            .await
        {
            Ok(snapshot) => json_response(
                StatusCode::OK,
                &serde_json::to_value(snapshot).unwrap_or_else(|_| json!({})),
            ),
            Err(error) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error": error.to_string()}),
            ),
        };
    }

    let method = request.method().clone();
    let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
        .collect()
        .await
    {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &json!({"error":"Execution environment operation exceeds the owner request limit"}),
            );
        }
    };

    if method == Method::PUT {
        let mutation: crate::execution_environment::SettingsMutation =
            match serde_json::from_slice(&bytes) {
                Ok(value) => value,
                Err(_) => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Invalid execution environment settings operation"}),
                    );
                }
            };
        {
            let _transition = runner.project_transition.write().await;
            if let Err(error) =
                crate::execution_environment::mutate_settings(&runner.config_dir, mutation)
            {
                return json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()}));
            }
        }
        return match crate::execution_environment::snapshot(&runner.config_dir, &runner.leases)
            .await
        {
            Ok(snapshot) => json_response(
                StatusCode::OK,
                &serde_json::to_value(snapshot).unwrap_or_else(|_| json!({})),
            ),
            Err(error) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error":error.to_string()}),
            ),
        };
    }

    let action: crate::execution_environment::ProviderAction = match serde_json::from_slice(&bytes)
    {
        Ok(value) => value,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid WSL recovery operation"}),
            );
        }
    };
    match crate::execution_environment::provider_action(action).await {
        Ok(result) => {
            let status = if result.accepted {
                StatusCode::OK
            } else {
                StatusCode::CONFLICT
            };
            json_response(
                status,
                &serde_json::to_value(result).unwrap_or_else(|_| json!({})),
            )
        }
        Err(error) => json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()})),
    }
}

async fn owner_credentials_route(
    runner: &Runner,
    request: Request<Incoming>,
) -> Response<HttpBody> {
    let result = if request.method() == Method::GET {
        crate::owner_credentials::snapshot(&runner.config_dir)
    } else {
        let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
            .collect()
            .await
        {
            Ok(body) => body.to_bytes(),
            Err(_) => {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &json!({"error":"Invalid credential request"}),
                );
            }
        };
        match serde_json::from_slice::<crate::owner_credentials::Mutation>(&bytes) {
            Ok(mutation) => crate::owner_credentials::mutate(&runner.config_dir, mutation)
                .await
                .and_then(|()| crate::owner_credentials::snapshot(&runner.config_dir)),
            Err(_) => Err(anyhow::anyhow!("Invalid credential request")),
        }
    };
    let mut response = match result {
        Ok(snapshot) => json_response(StatusCode::OK, &snapshot),
        // Provider/IO errors may contain input. The owner can retry/resolve without echoing it.
        Err(_) => json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Credential operation failed. Check the source, resolve conflicts, or validate the replacement before retrying."}),
        ),
    };
    response.headers_mut().insert(
        hyper::header::CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn owner_onboarding_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    if request.method() == Method::GET {
        return match crate::onboarding::read(&runner.config_dir) {
            Ok(state) => json_response(
                StatusCode::OK,
                &serde_json::to_value(state)
                    .unwrap_or_else(|_| json!({"error":"Onboarding state unavailable"})),
            ),
            Err(error) => {
                json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()}))
            }
        };
    }

    let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
        .collect()
        .await
    {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &json!({"error":"Onboarding update exceeds the owner request limit"}),
            );
        }
    };
    let mutation: crate::onboarding::OnboardingMutation = match serde_json::from_slice(&bytes) {
        Ok(mutation) => mutation,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid onboarding update"}),
            );
        }
    };
    match crate::onboarding::apply(&runner.config_dir, mutation) {
        Ok(state) => json_response(
            StatusCode::OK,
            &serde_json::to_value(state)
                .unwrap_or_else(|_| json!({"error":"Onboarding state unavailable"})),
        ),
        Err(error) => json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()})),
    }
}

fn owner_repository_action_supported(input: &ManageProjectsInput) -> bool {
    matches!(
        input,
        ManageProjectsInput::InspectRepository(_)
            | ManageProjectsInput::InitializeRepository(_)
            | ManageProjectsInput::ListRemoteRepositories(_)
            | ManageProjectsInput::CloneRepository(_)
            | ManageProjectsInput::FetchRepository(_)
            | ManageProjectsInput::PullRepository(_)
            | ManageProjectsInput::PushRepository(_)
            | ManageProjectsInput::Create(_)
    )
}

fn owner_repository_action_read_only(input: &ManageProjectsInput) -> bool {
    matches!(
        input,
        ManageProjectsInput::InspectRepository(_) | ManageProjectsInput::ListRemoteRepositories(_)
    )
}

fn owner_history_query(
    request: &Request<Incoming>,
) -> Result<std::collections::BTreeMap<String, String>> {
    let query = request.uri().query().unwrap_or_default();
    let parsed = reqwest::Url::parse(&format!("http://owner.invalid/?{query}"))
        .context("owner history query is invalid")?;
    let mut values = std::collections::BTreeMap::new();
    for (key, value) in parsed.query_pairs() {
        let key = key.into_owned();
        if values.insert(key.clone(), value.into_owned()).is_some() {
            anyhow::bail!("owner history query parameter {key} must appear only once");
        }
    }
    Ok(values)
}

fn owner_history_i64(
    values: &std::collections::BTreeMap<String, String>,
    key: &str,
) -> Result<Option<i64>> {
    values
        .get(key)
        .map(|value| {
            value
                .parse::<i64>()
                .with_context(|| format!("owner history {key} must be an integer"))
        })
        .transpose()
}


#[derive(Clone, Debug)]
struct OwnerHistoryTarget {
    project: String,
    repository: Option<PathBuf>,
}

fn owner_history_target(
    runner: &Runner,
    values: &std::collections::BTreeMap<String, String>,
) -> Result<OwnerHistoryTarget> {
    let project = values.get("project").map(String::as_str).filter(|value| !value.trim().is_empty());
    let repository = values.get("repository").map(String::as_str).filter(|value| !value.trim().is_empty());
    match (project, repository) {
        (Some(project), None) => Ok(OwnerHistoryTarget {
            project: project.to_owned(),
            repository: None,
        }),
        (None, Some(repository)) => {
            let canonical = std::fs::canonicalize(repository)
                .with_context(|| format!("owner history repository is unavailable: {repository}"))?;
            let mut matching = runner
                .leases
                .live_leases()
                .into_iter()
                .filter(|lease| lease.canonical_repository == canonical);
            let lease = matching
                .next()
                .context("owner history repository is not a live Developer workspace")?;
            let project = lease.project_name.clone();
            if matching.any(|candidate| candidate.project_name != project) {
                anyhow::bail!("owner history repository is ambiguous");
            }
            Ok(OwnerHistoryTarget {
                project,
                repository: Some(canonical),
            })
        }
        (Some(_), Some(_)) => anyhow::bail!("owner history accepts exactly one of project or repository"),
        (None, None) => anyhow::bail!("owner history project or repository is required"),
    }
}

impl OwnerHistoryTarget {
    fn root(
        &self,
        runner: &Runner,
        conversation_id: Option<&str>,
        turn_id: Option<&str>,
        item_id: Option<&str>,
    ) -> Result<PathBuf> {
        match &self.repository {
            Some(repository) => Ok(repository.clone()),
            None => crate::native::owner_history_repository(
                runner,
                &self.project,
                conversation_id,
                turn_id,
                item_id,
            ),
        }
    }

    fn history(
        &self,
        runner: &Runner,
        query: &crate::native::OwnerRepositoryHistoryQuery,
    ) -> Result<Value> {
        match &self.repository {
            Some(repository) => crate::native::owner_repository_history_exact(
                runner,
                &self.project,
                repository,
                query,
            ),
            None => crate::native::owner_repository_history(runner, &self.project, query),
        }
    }

    fn log_item(&self, runner: &Runner, item_id: &str) -> Result<Value> {
        match &self.repository {
            Some(repository) => crate::native::owner_repository_log_item_exact(
                runner,
                repository,
                item_id,
            ),
            None => crate::native::owner_repository_log_item(runner, &self.project, item_id),
        }
    }

    fn live_turn_state(
        &self,
        runner: &Runner,
        conversation_id: &str,
        turn_id: &str,
    ) -> Result<(Option<(Arc<crate::lease::Lease>, Arc<crate::activity::Session>)>, bool)> {
        match &self.repository {
            Some(repository) => {
                owner_live_turn_state_exact(runner, repository, conversation_id, turn_id)
            }
            None => owner_live_turn_state(runner, &self.project, conversation_id, turn_id),
        }
    }

    fn resolve_live_turn(
        &self,
        runner: &Runner,
        conversation_id: &str,
        turn_id: &str,
    ) -> Result<(Arc<crate::lease::Lease>, Arc<crate::activity::Session>)> {
        let (matched, conversation_live) = self.live_turn_state(runner, conversation_id, turn_id)?;
        if let Some(matched) = matched {
            return Ok(matched);
        }
        if !conversation_live {
            anyhow::bail!("owner history Conversation is not live");
        }
        anyhow::bail!("owner history Turn is not the current live Turn")
    }
}

fn owner_history_route(
    runner: &Runner,
    request: &Request<Incoming>,
    log_detail: bool,
) -> Response<HttpBody> {
    let result = (|| -> Result<Value> {
        let values = owner_history_query(request)?;
        let target = owner_history_target(runner, &values)?;
        if values.get("action").map(String::as_str) == Some("guidance") {
            let conversation = values.get("conversation_id").context("Guidance requires conversation_id")?;
            let turn_id = values.get("turn_id").context("Guidance requires turn_id")?;
            let root = target.root(runner, Some(conversation), Some(turn_id), None)?;
            let history = crate::repository_history::RepositoryHistory::open(&runner.config_dir, &root)?;
            let turn = history.turn(conversation, turn_id)?.context("Turn unavailable")?;
            if turn.status == "deleted" { anyhow::bail!("Source Turn deleted"); }
            return Ok(json!({"thread":history.guidance(turn_id)?,"active":turn.status=="active"}));
        }
        if log_detail {
            let item_id = values
                .get("item_id")
                .filter(|value| !value.trim().is_empty())
                .context("owner history item_id is required")?;
            return target.log_item(runner, item_id);
        }
        let query = crate::native::OwnerRepositoryHistoryQuery {
            branch: values.get("branch").cloned(),
            view: values.get("view").cloned(),
            scope: values.get("scope").cloned(),
            conversation_id: values.get("conversation_id").cloned(),
            cursor: values.get("cursor").cloned(),
            turn_id: values.get("turn_id").cloned(),
            log_cursor: values.get("log_cursor").cloned(),
            log_limit: owner_history_i64(&values, "log_limit")?,
            artifact_cursor: values.get("artifact_cursor").cloned(),
            artifact_limit: owner_history_i64(&values, "artifact_limit")?,
            tool: values.get("tool").cloned(),
            kind: values.get("kind").cloned(),
            status: values.get("status").cloned(),
            limit: owner_history_i64(&values, "limit")?,
        };
        target.history(runner, &query)
    })();
    let mut response = match result {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(error) => json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"RepositoryHistoryUnavailable","message":error.to_string()}),
        ),
    };
    response.headers_mut().insert(
        hyper::header::CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    response
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnerGuidanceInput {
    message_id: Option<String>,
    owner_text: String,
    close_after_response: bool,
}

async fn owner_guidance_send_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    let result = async {
        let values = owner_history_query(&request)?;
        if values.get("action").map(String::as_str) != Some("guidance") { anyhow::bail!("Unsupported history action"); }
        let target = owner_history_target(runner, &values)?;
        let conversation = values.get("conversation_id").context("Guidance requires conversation_id")?;
        let turn = values.get("turn_id").context("Guidance requires turn_id")?;
        // The durable active Turn owns the request, even if its model/Runner
        // connection has stopped. A live lease is only needed to wake observers.
        let root = target.root(runner, Some(conversation), Some(turn), None)?;
        let (live, _) = target.live_turn_state(runner, conversation, turn)?;
        let bytes = Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT).collect().await
            .map_err(|error| anyhow::anyhow!("Guidance request body could not be read: {error}"))?.to_bytes();
        let input: OwnerGuidanceInput = serde_json::from_slice(&bytes)?;
        let history = crate::repository_history::RepositoryHistory::open(&runner.config_dir, &root)?;
        let record = history.append_guidance_once(conversation, turn, &input.owner_text, input.close_after_response, crate::activity::now(), &input.message_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()))?;
        if let Some((_, session)) = live { session.changed.notify_waiters(); }
        Ok::<_, anyhow::Error>(json!({"message":record}))
    }.await;
    match result {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(error) => json_response(StatusCode::BAD_REQUEST, &json!({"error":"GuidanceUnavailable","message":error.to_string()})),
    }
}

fn owner_history_delete_route(runner: &Runner, request: &Request<Incoming>) -> Response<HttpBody> {
    let result = (|| -> Result<Value> {
        let values = owner_history_query(request)?;
        let project = values
            .get("project")
            .filter(|value| !value.trim().is_empty())
            .context("owner history project is required")?;
        let action = values
            .get("action")
            .filter(|value| !value.trim().is_empty())
            .context("owner history delete action is required")?;
        let resolved = core::resolve_repository(&runner.config_dir, project)
            .map_err(|_| anyhow::anyhow!("repository history project is unavailable"))?;
        let root = if action == "reset_handoff" { resolved.canonical_repository.clone() } else {
            crate::native::owner_history_repository(runner, project,
                values.get("conversation_id").map(String::as_str), values.get("turn_id").map(String::as_str), None)?
        };
        let history = crate::repository_history::RepositoryHistory::open(&runner.config_dir, &root)?;
        if action == "clear_guidance" {
            let conversation = values.get("conversation_id").context("Guidance requires conversation_id")?;
            let turn = values.get("turn_id").context("Guidance requires turn_id")?;
            let deleted = history.clear_guidance(conversation, turn)?;
            if let Ok((_, session)) = resolve_owner_live_turn(runner, project, conversation, turn) { session.changed.notify_waiters(); }
            return Ok(json!({"deleted":deleted}));
        }
        // Handoff belongs to the repository, including repositories with no Conversations.
        if action == "reset_handoff" {
            if values.get("confirm").map(String::as_str) != Some("RESET_HANDOFF") {
                anyhow::bail!("owner history reset_handoff requires confirm=RESET_HANDOFF");
            }
            let deleted = u64::from(history.reset_handoff()?);
            return Ok(json!({
                "kind":"repository_history_mutation",
                "action":action,
                "project":project,
                "conversation_id":null,
                "deleted":deleted,
                "protected_conversation_id":null,
                "protected_turn_id":null,
                "handoff":history.handoff()?,
            }));
        }
        let conversation = match values.get("conversation_id") {
            Some(conversation_id) => Some(history.conversation(conversation_id)?.context("owner history Conversation is unavailable")?),
            None => history.latest_conversation()?,
        };
        let mut live_sessions = Vec::<(String, String)>::new();
        for lease in runner
            .leases
            .live_leases()
            .into_iter()
            .filter(|lease| lease.project_repository() == resolved.canonical_repository)
        {
            let sessions = lease
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for (conversation_id, session) in sessions.iter() {
                if let Some(turn_id) = session.current_turn_id() {
                    live_sessions.push((conversation_id.clone(), turn_id));
                }
            }
        }
        live_sessions.sort();
        live_sessions.dedup();
        let deleted_at = crate::activity::now();

        let deleted = match action.as_str() {
            "delete_turn" => {
                if values.get("confirm").map(String::as_str) != Some("DELETE_TURN") {
                    anyhow::bail!("owner history delete_turn requires confirm=DELETE_TURN");
                }
                let turn_id = values
                    .get("turn_id")
                    .filter(|value| !value.trim().is_empty())
                    .context("owner history turn_id is required")?;
                if live_sessions
                    .iter()
                    .any(|(_, live_turn_id)| live_turn_id == turn_id)
                {
                    anyhow::bail!("owner history live Turn cannot be deleted");
                }
                history.delete_turn(&conversation.as_ref().context("owner history Conversation is unavailable")?.conversation_id, turn_id, deleted_at)?
            }
            "delete_all" => {
                if values.get("confirm").map(String::as_str) != Some("DELETE") {
                    anyhow::bail!("owner history delete_all requires confirm=DELETE");
                }
                let protected = live_sessions
                    .iter()
                    .map(|(conversation_id, turn_id)| {
                        (conversation_id.clone(), Some(turn_id.clone()))
                    })
                    .collect::<Vec<_>>();
                let mut deleted = 0;
                for (root, _) in crate::workspace::project_roots(&runner.config_dir, project, &resolved.canonical_repository)? {
                    let history = crate::repository_history::RepositoryHistory::open(&runner.config_dir, &root)?;
                    deleted += history.purge_repository_except_live(&protected, deleted_at)?.0;
                }
                deleted
            }
            _ => anyhow::bail!("owner history delete action is unsupported"),
        };
        let protected_conversation_id = live_sessions
            .first()
            .map(|(conversation_id, _)| conversation_id.clone());
        let protected_turn_id = live_sessions.first().map(|(_, turn_id)| turn_id.clone());

        Ok(json!({
            "kind":"repository_history_mutation",
            "action": action,
            "project": project,
            "conversation_id": conversation.as_ref().map(|c| &c.conversation_id),
            "deleted": deleted,
            "protected_conversation_id": protected_conversation_id,
            "protected_turn_id": protected_turn_id,
        }))
    })();

    let mut response = match result {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(error) => {
            let message = error.to_string();
            let status = if message.contains("live Turn cannot be deleted") {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_REQUEST
            };
            json_response(
                status,
                &json!({"error":"RepositoryHistoryMutationRejected","message":message}),
            )
        }
    };
    response.headers_mut().insert(
        hyper::header::CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn owner_history_close_turn_route(
    runner: &Runner,
    request: &Request<Incoming>,
) -> Response<HttpBody> {
    let result = (|| -> Result<Value> {
        let values = owner_history_query(request)?;
        let action = values
            .get("action")
            .filter(|value| !value.trim().is_empty())
            .context("owner history close action is required")?;
        if action != "close_turn" {
            anyhow::bail!("owner history PUT action is unsupported");
        }
        let target = owner_history_target(runner, &values)?;
        let conversation_id = values
            .get("conversation_id")
            .filter(|value| !value.trim().is_empty())
            .context("owner history conversation_id is required")?;
        let turn_id = values
            .get("turn_id")
            .filter(|value| !value.trim().is_empty())
            .context("owner history turn_id is required")?;

        let root = target.root(
            runner,
            values.get("conversation_id").map(String::as_str),
            values.get("turn_id").map(String::as_str),
            None,
        )?;
        let history = crate::repository_history::RepositoryHistory::open(&runner.config_dir, &root)?;
        let turn = history
            .turn(conversation_id, turn_id)?
            .context("owner history Turn is unavailable")?;
        if turn.completed_at.is_some() || turn.status != "active" {
            return Ok(json!({
                "kind":"repository_history_mutation",
                "action":"close_turn",
                "project":target.project.as_str(),
                "conversation_id":conversation_id,
                "turn_id":turn_id,
                "status":turn.status,
                "closed":true,
                "already_closed":true
            }));
        }

        let final_state = json!({
            "outcome":"interrupted",
            "summary":"Closed manually by repository owner",
            "reason":"owner_close_turn"
        });
        let (live, _) = target.live_turn_state(runner, conversation_id, turn_id)?;
        if let Some((lease, session)) = live {
            let transition = lease
                .execution
                .begin_repository_transition()
                .map_err(|conflict| {
                    anyhow::anyhow!("owner history close_turn execution conflict: {conflict:?}")
                })?;
            if transition.foreground_count() > 0 {
                anyhow::bail!("This Turn cannot be closed yet because a foreground invocation is active. Try again after the current operation finishes.");
            }
            if runner.leases.lease_owns_repository_work(&lease)
                && runner
                    .leases
                    .repository_has_active_work(&lease.canonical_repository)
            {
                anyhow::bail!("This Turn cannot be closed yet because a repository work claim is active. Try again after the current operation finishes.");
            }
            history.finalize_turn_with_state(
                conversation_id,
                turn_id,
                crate::activity::now(),
                "interrupted",
                Some(&final_state),
            )?;
            session.changed.notify_waiters();
            lease.activity.changed.notify_waiters();
        } else {
            // Persisted history can outlive its lease/session. With no exact live owner,
            // closing only finalizes the orphaned history row and cannot interrupt live work.
            history.finalize_turn_with_state(
                conversation_id,
                turn_id,
                crate::activity::now(),
                "interrupted",
                Some(&final_state),
            )?;
        }

        Ok(json!({
            "kind":"repository_history_mutation",
            "action":"close_turn",
            "project":target.project.as_str(),
            "conversation_id":conversation_id,
            "turn_id":turn_id,
            "status":"interrupted",
            "closed":true,
            "already_closed":false
        }))
    })();

    if result.is_ok() {
        for error in crate::turn_resources::reconcile(runner).await {
            eprintln!("TURN_RESOURCE_CLEANUP_FAILED: {error}");
        }
    }
    let mut response = match result {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(error) => {
            let message = error.to_string();
            let conflict = message.contains("not live")
                || message.contains("current live Turn")
                || message.contains("ambiguous")
                || message.contains("execution conflict")
                || message.contains("foreground invocation")
                || message.contains("work claim is active")
                || message.contains("already finalized");
            json_response(
                if conflict {
                    StatusCode::CONFLICT
                } else {
                    StatusCode::BAD_REQUEST
                },
                &json!({"error":"RepositoryHistoryCloseTurnRejected","message":message}),
            )
        }
    };
    response.headers_mut().insert(
        hyper::header::CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn owner_projects_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    if request.method() == Method::GET {
        return match crate::core::owner_projects(&runner.config_dir, &runner.leases) {
            Ok(value) => {
                let mut body = serde_json::to_value(value).unwrap_or_else(|_| json!({}));
                body["active_sessions"] = json!(crate::activity::active_sessions(
                    &runner.config_dir,
                    &runner.leases
                ));
                json_response(StatusCode::OK, &body)
            }
            Err(_) => json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error":"Repository directory unavailable"}),
            ),
        };
    }

    let method = request.method().clone();
    let bytes = match Limited::new(request.into_body(), OWNER_PROJECT_BODY_LIMIT)
        .collect()
        .await
    {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &json!({"error":"Repository operation exceeds the owner request limit"}),
            );
        }
    };
    let payload: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid repository operation"}),
            );
        }
    };

    if method == Method::PUT {
        if let Some(root) = payload.get("repository_root").and_then(Value::as_str) {
            let _transition = runner.project_transition.write().await;
            return match crate::core::set_repository_root(&runner.config_dir, root) {
                Ok(repository_root) => json_response(
                    StatusCode::OK,
                    &json!({"changed":true,"repository_root":repository_root}),
                ),
                Err(crate::core::CoreFailure::Tool { message, .. }) => {
                    json_response(StatusCode::BAD_REQUEST, &json!({"error":message}))
                }
                Err(_) => json_response(
                    StatusCode::BAD_REQUEST,
                    &json!({"error":"Repository root change failed"}),
                ),
            };
        }

        let Some(project) = payload.get("project").and_then(Value::as_str) else {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"project is required"}),
            );
        };
        let Some(visible) = payload.get("visible").and_then(Value::as_bool) else {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"visible is required"}),
            );
        };
        let _transition = runner.project_transition.write().await;
        return match crate::core::set_project_visibility(&runner.config_dir, project, visible) {
            Ok(()) => json_response(
                StatusCode::OK,
                &json!({"changed":true,"project":project,"visible":visible}),
            ),
            Err(crate::core::CoreFailure::Tool {
                code: crate::contract::ToolErrorContentCode::ProjectNotFound,
                ..
            }) => json_response(StatusCode::NOT_FOUND, &json!({"error":"ProjectNotFound"})),
            Err(_) => json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Repository visibility change failed"}),
            ),
        };
    }

    if let Some(action) = payload.get("action").and_then(Value::as_str)
        && matches!(
            action,
            "repository_status" | "switch_branch" | "create_zip" | "create_backup"
        )
    {
        let Some(project) = payload.get("project").and_then(Value::as_str) else {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"project is required"}),
            );
        };
        let branch = payload.get("branch").and_then(Value::as_str);
        let _transition = if action == "repository_status" {
            None
        } else {
            Some(runner.project_transition.write().await)
        };
        return match crate::core::projects::owner_repository_management(
            &runner.config_dir,
            project,
            action,
            branch,
            &runner.leases,
        ) {
            Ok(value) => json_response(StatusCode::OK, &value),
            Err(crate::core::projects::ProjectFailure::InvalidConfig(message)) => {
                json_response(StatusCode::BAD_REQUEST, &json!({"error":message}))
            }
            Err(crate::core::projects::ProjectFailure::ProjectNotFound) => {
                json_response(StatusCode::NOT_FOUND, &json!({"error":"Project not found"}))
            }
            Err(crate::core::projects::ProjectFailure::RepositoryNotFound) => json_response(
                StatusCode::NOT_FOUND,
                &json!({"error":"Repository not found"}),
            ),
            Err(_) => json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Repository management action failed"}),
            ),
        };
    }
    if payload.get("action").and_then(Value::as_str) == Some("repository_policy") {
        let result = (|| -> Result<Value> {
            let project = payload.get("project").and_then(Value::as_str).context("project is required")?;
            let repository = crate::core::projects::resolve_repository(&runner.config_dir, project)
                .map_err(|_| anyhow::anyhow!("Registered repository unavailable"))?;
            if let Some(content) = payload.get("content") {
                let content = content.as_str().context("Repository Policy content must be text")?;
                crate::repository_policy::write(&repository.canonical_repository, content)?;
            }
            crate::repository_policy::snapshot(&repository.canonical_repository)
        })();
        return match result {
            Ok(value) => json_response(StatusCode::OK, &value),
            Err(error) => json_response(StatusCode::BAD_REQUEST,
                &json!({"error":format!("Repository Policy: {error:#}")})),
        };
    }
    let input: ManageProjectsInput = match serde_json::from_value(payload) {
        Ok(input) => input,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid repository action"}),
            );
        }
    };
    if let Err(message) = input.validate() {
        return json_response(StatusCode::BAD_REQUEST, &json!({"error":message}));
    }
    if !owner_repository_action_supported(&input) {
        return json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Unsupported owner repository action"}),
        );
    }

    match crate::core::manage_projects(
        &runner.config_dir,
        input,
        &runner.leases,
        runner.project_transition.as_ref(),
    )
    .await
    {
        Ok(value) => json_response(
            StatusCode::OK,
            &serde_json::to_value(value).unwrap_or_else(|_| json!({})),
        ),
        Err(crate::core::CoreFailure::Tool { message, .. }) => {
            json_response(StatusCode::BAD_REQUEST, &json!({"error":message}))
        }
        Err(_) => json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Repository action failed"}),
        ),
    }
}

async fn owner_memory_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    let mut arguments = Map::new();
    match *request.method() {
        Method::GET => {
            arguments.insert("action".into(), json!("list"));
        }
        Method::PUT => {
            let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
                .collect()
                .await
            {
                Ok(body) => body.to_bytes(),
                Err(_) => {
                    return json_response(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        &json!({"error":"Runner Memory operation exceeds the owner request limit"}),
                    );
                }
            };
            arguments = match serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|value| value.as_object().cloned())
            {
                Some(value) => value,
                None => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Invalid Runner Memory operation"}),
                    );
                }
            };
            arguments.insert("action".into(), json!("record-or-update"));
        }
        Method::DELETE => {
            let url = match reqwest::Url::parse(&format!("http://localhost{}", request.uri())) {
                Ok(url) => url,
                Err(_) => {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Invalid Runner Memory request"}),
                    );
                }
            };
            let mut id = None;
            for (key, value) in url.query_pairs() {
                if key != "id" || id.is_some() {
                    return json_response(
                        StatusCode::BAD_REQUEST,
                        &json!({"error":"Runner Memory DELETE accepts exactly one id"}),
                    );
                }
                id = Some(value.into_owned());
            }
            let Some(id) = id else {
                return json_response(StatusCode::BAD_REQUEST, &json!({"error":"id is required"}));
            };
            arguments.insert("action".into(), json!("forget"));
            arguments.insert("id".into(), json!(id));
        }
        _ => return not_allowed("GET, PUT, DELETE"),
    }
    let _transition = runner.project_transition.write().await;
    match crate::runner_memory::owner_manage(&runner.config_dir, &runner.slug, &arguments) {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(crate::runner_memory::Failure::Invalid(message)) => {
            json_response(StatusCode::BAD_REQUEST, &json!({"error":message}))
        }
        Err(crate::runner_memory::Failure::Internal(_)) => json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            &json!({"error":"Runner Memory store unavailable"}),
        ),
    }
}

async fn mcp_capability_operation(
    runner: &Runner,
    project: &str,
    operation: &Map<String, Value>,
    action: &str,
    cancellation: &CancellationToken,
) -> Result<Value> {
    async fn perform(
        runner: &Runner,
        project: &str,
        operation: &Map<String, Value>,
        action: &str,
        cancellation: &CancellationToken,
    ) -> Result<Value> {
        let result = if action == "install-mcp" {
            crate::mcp_lifecycle::install_npm(&runner.config_dir, operation, cancellation).await?
        } else if matches!(action, "repair-mcp" | "reinstall-mcp") {
            let name = operation
                .get("name")
                .and_then(Value::as_str)
                .context("MCP name is required")?;
            let providers = active_provider_names(runner);
            crate::mcp_lifecycle::repair_or_reinstall(
                &runner.config_dir,
                name,
                action == "reinstall-mcp",
                &providers,
                cancellation,
            )
            .await?
        } else {
            crate::mcp_lifecycle::manage(&runner.config_dir, project, operation).await?
        };
        let requires_lease_reopen =
            result.changed && !runner.leases.repositories().is_empty() && action != "test-mcp";
        let mut response =
            json!({"changed":result.changed,"requires_lease_reopen":requires_lease_reopen});
        if let Some(test) = result.test {
            response["test"] = test;
        }
        Ok(response)
    }

    if action == "test-mcp" {
        let _transition = runner.project_transition.read().await;
        perform(runner, project, operation, action, cancellation).await
    } else {
        let _transition = runner.project_transition.write().await;
        perform(runner, project, operation, action, cancellation).await
    }
}

fn active_provider_names(runner: &Runner) -> std::collections::BTreeSet<String> {
    let providers = runner
        .leases
        .live_leases()
        .into_iter()
        .flat_map(|lease| lease.runtime.owner_server_names().into_iter())
        .collect::<std::collections::BTreeSet<_>>();
    #[cfg(windows)]
    let mut providers = providers;
    #[cfg(windows)]
    if runner.config_dir.join("tunnel-token.dpapi").is_file()
        || runner.config_dir.join("tunnel.token").is_file()
    {
        providers.insert("remote-access".into());
    }
    providers
}

pub(crate) async fn component_operation(
    runner: &Runner,
    payload: crate::components::MutationRequest,
) -> anyhow::Result<Value> {
    if payload.action == "list" {
        let _transition = runner.project_transition.read().await;
        return serde_json::to_value(crate::components::snapshot(
            &runner.config_dir,
            &active_provider_names(runner),
        )?)
        .context("Component inventory cannot be serialized");
    }
    let staged_install = matches!(
        payload.action.as_str(),
        "install" | "install-selected" | "install-baseline" | "update-all"
    );
    let result = async {
        let providers = active_provider_names(runner);
        if staged_install {
            let result = crate::components::mutate(
                &runner.config_dir,
                payload,
                &providers,
                Some(runner.project_transition.as_ref()),
            )
            .await?;
            #[cfg(windows)]
            {
                let _transition = runner.project_transition.write().await;
                crate::windows_release::reconcile(&runner.config_dir)
                    .context("cannot reconcile components after mutation")?;
            }
            Ok::<_, anyhow::Error>(result)
        } else {
            let _transition = runner.project_transition.write().await;
            let result =
                crate::components::mutate(&runner.config_dir, payload, &providers, None).await?;
            #[cfg(windows)]
            crate::windows_release::reconcile(&runner.config_dir)
                .context("cannot reconcile components after mutation")?;
            Ok::<_, anyhow::Error>(result)
        }
    }
    .await;

    serde_json::to_value(result?).context("Component operation cannot be serialized")
}

async fn components_route(runner: Arc<Runner>, request: Request<Incoming>) -> Response<HttpBody> {
    if request.method() == Method::GET {
        return match component_operation(
            &runner,
            crate::components::MutationRequest {
                action: "list".into(),
                id: None,
            },
        )
        .await
        {
            Ok(value) => json_response(StatusCode::OK, &value),
            Err(error) => {
                json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()}))
            }
        };
    }

    let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
        .collect()
        .await
    {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &json!({"error":"Component operation exceeds the owner request limit"}),
            );
        }
    };
    let payload: crate::components::MutationRequest = match serde_json::from_slice(&bytes) {
        Ok(payload) => payload,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid component operation"}),
            );
        }
    };

    match component_operation(&runner, payload).await {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(error) => json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()})),
    }
}

async fn artifacts_route(runner: Arc<Runner>, request: Request<Incoming>) -> Response<HttpBody> {
    let arguments = if request.method() == Method::GET {
        Map::from_iter([("action".into(), Value::String("list".into()))])
    } else {
        let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
            .collect()
            .await
        {
            Ok(body) => body.to_bytes(),
            Err(_) => {
                return json_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    &json!({"error":"Artifact operation exceeds the owner request limit"}),
                );
            }
        };
        match serde_json::from_slice::<Map<String, Value>>(&bytes) {
            Ok(arguments) => arguments,
            Err(_) => {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &json!({"error":"Invalid artifact operation"}),
                );
            }
        }
    };

    let _transition = runner.project_transition.write().await;
    match crate::artifacts::manage(&runner.config_dir, &arguments) {
        Ok(result) => { if result["changed"] == true { notify_repository_outputs(&runner); } json_response(StatusCode::OK, &result) },
        Err(error) => json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()})),
    }
}

fn artifact_content_type(path: &Path) -> (&'static str, bool) {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "txt" | "md" | "log" => ("text/plain; charset=utf-8", true),
        "json" => ("application/json", true),
        "pdf" => ("application/pdf", true),
        "png" => ("image/png", true),
        "jpg" | "jpeg" => ("image/jpeg", true),
        "gif" => ("image/gif", true),
        "webp" => ("image/webp", true),
        "html" | "htm" => ("text/html; charset=utf-8", false),
        _ => ("application/octet-stream", false),
    }
}

async fn artifact_content_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    let url = match reqwest::Url::parse(&format!("http://localhost{}", request.uri())) {
        Ok(url) => url,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid artifact content request"}),
            );
        }
    };
    let mut id = None;
    for (key, value) in url.query_pairs() {
        if key != "id" || id.is_some() {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Artifact content accepts exactly one id parameter"}),
            );
        }
        id = Some(value.into_owned());
    }
    let Some(id) = id.filter(|value| !value.trim().is_empty()) else {
        return json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Artifact content id is required"}),
        );
    };
    let artifact = match crate::artifacts::registered(&runner.config_dir, &id) {
        Ok(Some(artifact)) => artifact,
        Ok(None) => return not_found(),
        Err(_) => {
            return json_response(
                StatusCode::SERVICE_UNAVAILABLE,
                &json!({"error":"Artifact inventory unavailable"}),
            );
        }
    };
    if artifact.stale || !artifact.path.is_file() {
        return json_response(
            StatusCode::GONE,
            &json!({"error":"Artifact content is stale or missing"}),
        );
    }
    let file = match tokio::fs::File::open(&artifact.path).await {
        Ok(file) => file,
        Err(_) => {
            return json_response(
                StatusCode::GONE,
                &json!({"error":"Artifact content is unavailable"}),
            );
        }
    };
    let (content_type, inline_safe) = artifact_content_type(&artifact.path);
    let stream = stream::unfold(file, |mut file| async move {
        let mut buffer = vec![0_u8; 64 * 1024];
        match file.read(&mut buffer).await {
            Ok(0) => None,
            Ok(read) => {
                buffer.truncate(read);
                Some((
                    Ok::<Frame<Bytes>, Infallible>(Frame::data(Bytes::from(buffer))),
                    file,
                ))
            }
            Err(_) => None,
        }
    });
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, content_type)
        .header(CACHE_CONTROL, "no-store")
        .header("x-content-type-options", "nosniff");
    if !inline_safe {
        builder = builder.header(CONTENT_DISPOSITION, "attachment");
    }
    builder
        .body(StreamBody::new(stream).boxed_unsync())
        .expect("artifact content response is constructible")
}

async fn capabilities_route(
    runner: Arc<Runner>,
    request: Request<Incoming>,
    cancellation: &CancellationToken,
) -> Response<HttpBody> {
    if request.method() == Method::GET {
        let result = async {
            let url = reqwest::Url::parse(&format!("http://localhost{}", request.uri()))?;
            let mut project = None;
            for (key, value) in url.query_pairs() {
                if key != "project" || project.is_some() {
                    anyhow::bail!("Capabilities accepts exactly one project parameter");
                }
                project = Some(value.into_owned());
            }
            let _transition = runner.project_transition.read().await;
            match project {
                Some(project) => capability_snapshot(&runner, &project, cancellation).await,
                None => global_capability_snapshot(&runner, cancellation).await,
            }
        }
        .await;
        return match result {
            Ok(value) => json_response(StatusCode::OK, &value),
            Err(error) => {
                json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()}))
            }
        };
    }

    let bytes = match Limited::new(request.into_body(), OWNER_CAPABILITY_BODY_LIMIT)
        .collect()
        .await
    {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &json!({"error":"Capability operation exceeds the owner request limit"}),
            );
        }
    };
    let payload: crate::contract::OwnerCapabilityMutationRequest =
        match serde_json::from_slice(&bytes) {
            Ok(payload) => payload,
            Err(_) => {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    &json!({"error":"Invalid capability operation"}),
                );
            }
        };
    if let Err(error) = payload.validate() {
        return json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Invalid capability operation","message":error}),
        );
    }
    let result = async {
        let project = payload.project.unwrap_or_default();
        let mut operation = serde_json::to_value(payload.operation)?
            .as_object()
            .cloned()
            .context("Capability operation is invalid")?;
        let action = operation
            .get("action")
            .and_then(Value::as_str)
            .context("Capability action is required")?
            .to_string();
        let name = operation
            .get("name")
            .and_then(Value::as_str)
            .context("Capability name is required")?
            .to_string();
        if crate::mcp_lifecycle::is_action(&action) {
            return mcp_capability_operation(&runner, &project, &operation, &action, cancellation)
                .await;
        }
        if matches!(action.as_str(), "install" | "update") {
            let source_path = operation
                .remove("runner_source_path")
                .context("Runner source path is required")?;
            operation.insert("source_path".into(), source_path);
        }

        let _transition = runner.project_transition.write().await;
        let active_before = runner
            .leases
            .live_leases()
            .iter()
            .any(|lease| lease.runtime.owner_skill_identities().contains_key(&name));
        let before_package_sha256 = if action == "update" {
            crate::skills::inventory(&runner.config_dir)?
                .get("skills")
                .and_then(Value::as_array)
                .and_then(|skills| {
                    skills
                        .iter()
                        .find(|skill| skill.get("name").and_then(Value::as_str) == Some(&name))
                })
                .and_then(|skill| skill.pointer("/provenance/package_sha256"))
                .and_then(Value::as_str)
                .map(str::to_string)
        } else {
            None
        };

        let domain = crate::skills::manage(&runner.config_dir, &operation)?;
        let changed = domain
            .get("changed")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                if action == "update" {
                    domain
                        .get("sha256")
                        .and_then(Value::as_str)
                        .is_none_or(|after| before_package_sha256.as_deref() != Some(after))
                } else {
                    true
                }
            });
        let active_after_expected = matches!(action.as_str(), "enable" | "install" | "reinstall")
            || (active_before && !matches!(action.as_str(), "disable" | "remove"));
        let requires_lease_reopen = changed && active_before != active_after_expected;
        Ok::<Value, anyhow::Error>(json!({
            "changed": changed,
            "requires_lease_reopen": requires_lease_reopen
        }))
    }
    .await;
    match result {
        Ok(value) => {
            let typed: crate::contract::OwnerCapabilityMutationResponse =
                match serde_json::from_value(value) {
                    Ok(value) => value,
                    Err(error) => {
                        return json_response(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            &json!({"error":format!("Capability response contract mismatch: {error}")}),
                        );
                    }
                };
            json_response(
                StatusCode::OK,
                &serde_json::to_value(typed).unwrap_or_else(|_| json!({})),
            )
        }
        Err(error) => json_response(StatusCode::BAD_REQUEST, &json!({"error":error.to_string()})),
    }
}

fn activity_payload_page(bytes: &[u8], payload: &str, offset: usize, max_bytes: usize) -> Value {
    let start = offset.min(bytes.len());
    let end = start.saturating_add(max_bytes).min(bytes.len());
    json!({
        "kind":"activity_payload_page",
        "payload":payload,
        "offset":start,
        "next_offset":end,
        "total_bytes":bytes.len(),
        "at_end":end == bytes.len(),
        "bytes":&bytes[start..end]
    })
}

fn activity_diagnostic_route(runner: &Runner, request: &Request<Incoming>) -> Response<HttpBody> {
    let result = (|| -> Result<Value> {
        let url = reqwest::Url::parse(&format!("http://localhost{}", request.uri()))?;
        let mut project = None;
        let mut session = None;
        let mut payload = None;
        let mut offset = None;
        let mut max_bytes = None;
        for (key, value) in url.query_pairs() {
            let value = value.into_owned();
            match key.as_ref() {
                "project" => {
                    if project.replace(value).is_some() {
                        anyhow::bail!("Duplicate Activity project parameter");
                    }
                }
                "session" => {
                    if session.replace(value).is_some() {
                        anyhow::bail!("Duplicate Activity session parameter");
                    }
                }
                "payload" => {
                    if payload.replace(value).is_some() {
                        anyhow::bail!("Duplicate Activity payload parameter");
                    }
                }
                "offset" => {
                    if offset.replace(value).is_some() {
                        anyhow::bail!("Duplicate Activity offset parameter");
                    }
                }
                "max_bytes" => {
                    if max_bytes.replace(value).is_some() {
                        anyhow::bail!("Duplicate Activity max_bytes parameter");
                    }
                }
                _ => anyhow::bail!("Unknown Activity diagnostic parameter"),
            }
        }
        let project = project.context("Activity project is required")?;
        let session = session.context("Activity session is required")?;
        let payload = payload.context("Activity payload identity is required")?;
        let offset = offset
            .as_deref()
            .unwrap_or("0")
            .parse::<usize>()
            .context("Activity diagnostic offset is invalid")?;
        let max_bytes = max_bytes
            .as_deref()
            .unwrap_or("16384")
            .parse::<usize>()
            .context("Activity diagnostic max_bytes is invalid")?;
        if max_bytes == 0 {
            anyhow::bail!("Activity diagnostic max_bytes must be positive");
        }
        let resolved = core::resolve_repository(&runner.config_dir, &project)
            .map_err(|_| anyhow::anyhow!("Activity project is unavailable"))?;
        let bytes = crate::activity::transport::payload(
            &runner.config_dir,
            &resolved.canonical_repository,
            &session,
            &payload,
        )?;
        Ok(activity_payload_page(&bytes, &payload, offset, max_bytes))
    })();
    match result {
        Ok(value) => json_response(StatusCode::OK, &value),
        Err(_) => json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"ActivityUnavailable","message":"Activity diagnostic payload could not be read."}),
        ),
    }
}

async fn activity_receipt_route(runner: &Runner, request: Request<Incoming>) -> Response<HttpBody> {
    let bytes = match Limited::new(request.into_body(), 16 * 1024).collect().await {
        Ok(body) => body.to_bytes(),
        Err(_) => {
            return json_response(
                StatusCode::PAYLOAD_TOO_LARGE,
                &json!({"error":"Invalid Activity receipt"}),
            );
        }
    };
    let receipt: crate::activity::transport::Receipt = match serde_json::from_slice(&bytes) {
        Ok(receipt) => receipt,
        Err(_) => {
            return json_response(
                StatusCode::BAD_REQUEST,
                &json!({"error":"Invalid Activity receipt"}),
            );
        }
    };
    let result = (|| {
        let url = reqwest::Url::parse(&format!("http://activity.invalid/?{}", receipt.context))?;
        let projects = url
            .query_pairs()
            .filter(|(key, _)| key == "project")
            .map(|(_, value)| value.into_owned())
            .collect::<Vec<_>>();
        if projects.len() != 1 {
            anyhow::bail!("Invalid Activity receipt context");
        }
        let resolved = core::resolve_repository(&runner.config_dir, &projects[0])
            .map_err(|_| anyhow::anyhow!("Activity project is unavailable"))?;
        crate::activity::transport::receipt(
            &runner.config_dir,
            &resolved.canonical_repository,
            receipt,
        )
    })();
    let mut response = match result {
        Ok(()) => json_response(StatusCode::OK, &json!({"recorded":true})),
        Err(_) => json_response(
            StatusCode::BAD_REQUEST,
            &json!({"error":"Invalid Activity receipt"}),
        ),
    };
    response.headers_mut().insert(
        hyper::header::CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    response
}

async fn any_owner_activity_changed(leases: &LeaseMap) {
    let mut watchers = tokio::task::JoinSet::new();
    for lease in leases.live_leases() {
        let activity = Arc::clone(&lease.activity);
        watchers.spawn(async move {
            activity.changed.notified().await;
        });
        let sessions = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for session in sessions {
            watchers.spawn(async move {
                session.changed.notified().await;
            });
        }
    }
    if watchers.is_empty() {
        std::future::pending::<()>().await;
    }
    let _ = watchers.join_next().await;
    watchers.abort_all();
}

async fn any_owner_job_changed(config: &std::path::Path, leases: &LeaseMap) -> Result<()> {
    let mut watchers = tokio::task::JoinSet::new();
    for lease in leases.live_leases() {
        for job in crate::host_job::running_jobs(config, &lease.canonical_repository)? {
            let events = crate::host_job::JobEvents::new(
                config,
                &lease.canonical_repository,
                &job.job_id,
                job.pid,
            )?;
            watchers.spawn(async move { events.changed().await });
        }
    }
    if watchers.is_empty() {
        std::future::pending::<()>().await;
    }
    let result = match watchers.join_next().await {
        Some(Ok(result)) => result,
        Some(Err(error)) => Err(anyhow::anyhow!("owner job observer failed: {error}")),
        None => Ok(()),
    };
    watchers.abort_all();
    result
}

async fn wait_for_owner_configuration_change(
    config_dir: &Path,
) -> Result<OwnerConfigurationDomains> {
    let events = crate::host_job::DirectoryEvents::new(config_dir)?;
    let mut previous = OwnerConfigurationSnapshot::load(config_dir)?;
    loop {
        events.changed().await?;
        let current = OwnerConfigurationSnapshot::load(config_dir)?;
        let changed = current.changed_domains(&previous);
        previous = current;
        if !changed.is_empty() {
            return Ok(changed);
        }
    }
}

async fn wait_for_owner_change(
    runner: &Runner,
    cancellation: &CancellationToken,
) -> Result<OwnerChangeKind> {
    tokio::select! {
        result = wait_for_owner_configuration_change(&runner.config_dir) => {
            result.map(OwnerChangeKind::Configuration)
        },
        result = any_owner_job_changed(&runner.config_dir, &runner.leases) => {
            result.map(|_| OwnerChangeKind::Job)
        },
        _ = browser_preview_changed() => Ok(OwnerChangeKind::Job),
        _ = any_owner_activity_changed(&runner.leases) => Ok(OwnerChangeKind::Job),
        _ = cancellation.cancelled() => anyhow::bail!("Owner observation cancelled"),
    }
}

pub(crate) fn notify_repository_outputs(runner: &Runner) {
    publish_owner_change(runner, OwnerChangeKind::Job);
}

async fn browser_preview_changed() {
    #[cfg(target_os = "linux")]
    crate::linux_browser_targets::changed().await;
    #[cfg(not(target_os = "linux"))]
    std::future::pending::<()>().await;
}

fn publish_owner_change(runner: &Runner, kind: OwnerChangeKind) {
    runner
        .owner_change_revision
        .send_modify(|current| match kind {
            OwnerChangeKind::Job => {
                current.active_work = current.active_work.saturating_add(1);
                current.runs = current.runs.saturating_add(1);
            }
            OwnerChangeKind::Configuration(changed) => {
                if changed.projects {
                    current.projects = current.projects.saturating_add(1);
                }
                if changed.connection {
                    current.connection = current.connection.saturating_add(1);
                }
                if changed.execution {
                    current.execution = current.execution.saturating_add(1);
                }
                if changed.capabilities {
                    current.capabilities = current.capabilities.saturating_add(1);
                }
                if changed.components {
                    current.components = current.components.saturating_add(1);
                }
                if changed.network {
                    current.network = current.network.saturating_add(1);
                }
            }
        });
}

fn start_owner_observer(runner: Arc<Runner>, cancellation: CancellationToken) {
    tokio::spawn(async move {
        loop {
            let mut revisions = runner.owner_change_revision.subscribe();
            let kind = tokio::select! {
                _ = revisions.changed() => continue,
                result = wait_for_owner_change(&runner, &cancellation) => match result { Ok(kind) => kind, Err(_) => return },
                _ = crate::turn_resources::wait_for_idle_resources(&runner.leases) => {
                    for error in crate::turn_resources::quiesce_idle_resources(&runner, std::time::Instant::now(), crate::turn_resources::IDLE_RESOURCE_GRACE).await {
                        eprintln!("TURN_RESOURCE_CLEANUP_FAILED: {error}");
                    }
                    OwnerChangeKind::Job
                }
            };
            publish_owner_change(&runner, kind);
        }
    });
}

fn owner_change_sse(domains: &[&str]) -> Bytes {
    let revision = uuid::Uuid::new_v4().to_string();
    let data = json!({
        "revision": revision,
        "domains": domains,
        "release_version": RELEASE_VERSION
    });
    Bytes::from(format!(
        "id: {revision}\nevent: owner.changed\ndata: {}\n\n",
        serde_json::to_string(&data).expect("owner change payload is serializable")
    ))
}

fn owner_stream_route(runner: Arc<Runner>, cancellation: CancellationToken) -> Response<HttpBody> {
    let changes = runner.owner_change_revision.subscribe();
    let previous = *changes.borrow();
    let stream = stream::unfold(
        (changes, true, previous, cancellation),
        |(mut changes, initial, previous, cancellation)| async move {
            let (domains, current) = if initial {
                (OWNER_ALL_DOMAINS.to_vec(), previous)
            } else {
                let changed = tokio::select! {
                    result = changes.changed() => result.is_ok(),
                    _ = cancellation.cancelled() => false,
                };
                if !changed {
                    return None;
                }
                let current = *changes.borrow_and_update();
                (current.changed_domains(previous), current)
            };
            Some((
                Ok::<Frame<Bytes>, Infallible>(Frame::data(owner_change_sse(&domains))),
                (changes, false, current, cancellation),
            ))
        },
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, EVENT_STREAM)
        .header(
            hyper::header::CACHE_CONTROL,
            "no-store, no-cache, no-transform",
        )
        .body(StreamBody::new(stream).boxed_unsync())
        .expect("an owner event stream response is always constructible")
}

fn history_change_sse(project: &str, conversation_id: &str, turn_id: &str) -> Bytes {
    let revision = uuid::Uuid::new_v4().to_string();
    let data = json!({
        "revision": revision,
        "project": project,
        "conversation_id": conversation_id,
        "turn_id": turn_id,
        "release_version": RELEASE_VERSION
    });
    Bytes::from(format!(
        "id: {revision}\nevent: activity.changed\ndata: {}\n\n",
        serde_json::to_string(&data).expect("history change payload is serializable")
    ))
}

fn owner_live_turn_state_exact(
    runner: &Runner,
    repository: &Path,
    conversation_id: &str,
    turn_id: &str,
) -> Result<(Option<(Arc<crate::lease::Lease>, Arc<crate::activity::Session>)>, bool)> {
    let mut conversation_live = false;
    let mut matched = None;
    for lease in runner
        .leases
        .live_leases()
        .into_iter()
        .filter(|lease| lease.canonical_repository == repository)
    {
        let session = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned();
        if let Some(session) = session {
            conversation_live = true;
            if session.current_turn_id().as_deref() == Some(turn_id) {
                if matched.is_some() {
                    anyhow::bail!("owner history live Turn is ambiguous");
                }
                matched = Some((lease, session));
            }
        }
    }
    Ok((matched, conversation_live))
}

fn owner_live_turn_state(
    runner: &Runner,
    project: &str,
    conversation_id: &str,
    turn_id: &str,
) -> Result<(Option<(Arc<crate::lease::Lease>, Arc<crate::activity::Session>)>, bool)> {
    let repository = core::resolve_repository(&runner.config_dir, project)
        .map_err(|_| anyhow::anyhow!("repository history project is unavailable"))?
        .canonical_repository;
    let mut conversation_live = false;
    let mut matched = None;
    for lease in runner
        .leases
        .live_leases()
        .into_iter()
        .filter(|lease| lease.project_repository() == repository)
    {
        let session = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(conversation_id)
            .cloned();
        if let Some(session) = session {
            conversation_live = true;
            if session.current_turn_id().as_deref() == Some(turn_id) {
                if matched.is_some() {
                    anyhow::bail!("owner history live Turn is ambiguous");
                }
                matched = Some((lease, session));
            }
        }
    }
    Ok((matched, conversation_live))
}

fn resolve_owner_live_turn(
    runner: &Runner,
    project: &str,
    conversation_id: &str,
    turn_id: &str,
) -> Result<(Arc<crate::lease::Lease>, Arc<crate::activity::Session>)> {
    let (matched, conversation_live) = owner_live_turn_state(runner, project, conversation_id, turn_id)?;
    if let Some(matched) = matched {
        return Ok(matched);
    }
    if !conversation_live {
        anyhow::bail!("owner history Conversation is not live");
    }
    anyhow::bail!("owner history Turn is not the current live Turn")
}
fn owner_history_stream_route(
    runner: Arc<Runner>,
    request: &Request<Incoming>,
    cancellation: CancellationToken,
) -> Response<HttpBody> {
    let resolved = (|| -> Result<(Arc<crate::activity::Session>, String, String, String)> {
        let values = owner_history_query(request)?;
        let target = owner_history_target(&runner, &values)?;
        let conversation_id = values
            .get("conversation_id")
            .filter(|value| !value.trim().is_empty())
            .cloned()
            .context("owner history conversation_id is required")?;
        let turn_id = values
            .get("turn_id")
            .filter(|value| !value.trim().is_empty())
            .cloned()
            .context("owner history turn_id is required")?;
        let (_, session) = target.resolve_live_turn(&runner, &conversation_id, &turn_id)?;
        Ok((session, target.project, conversation_id, turn_id))
    })();

    let (session, project, conversation_id, turn_id) = match resolved {
        Ok(value) => value,
        Err(error) => {
            let message = error.to_string();
            if message.contains("not live") || message.contains("current live Turn") {
                let payload = format!("event: activity.closed\ndata: {}\n\n", json!({"message":message}));
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(CONTENT_TYPE, EVENT_STREAM)
                    .header(hyper::header::CACHE_CONTROL, "no-store, no-cache, no-transform")
                    .body(Full::new(Bytes::from(payload)).boxed_unsync())
                    .expect("a repository history closed event response is always constructible");
            }
            return json_response(
                StatusCode::CONFLICT,
                &json!({"error":"RepositoryHistoryNotLive","message":message}),
            );
        }
    };

    let stream = stream::unfold(
        (
            session,
            true,
            project,
            conversation_id,
            turn_id,
            cancellation,
        ),
        |(session, initial, project, conversation_id, turn_id, cancellation)| async move {
            if !initial {
                let changed = tokio::select! {
                    _ = session.changed.notified() => true,
                    _ = cancellation.cancelled() => false,
                };
                if !changed {
                    return None;
                }
            }
            let payload = history_change_sse(&project, &conversation_id, &turn_id);
            Some((
                Ok::<Frame<Bytes>, Infallible>(Frame::data(payload)),
                (
                    session,
                    false,
                    project,
                    conversation_id,
                    turn_id,
                    cancellation,
                ),
            ))
        },
    );

    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, EVENT_STREAM)
        .header(
            hyper::header::CACHE_CONTROL,
            "no-store, no-cache, no-transform",
        )
        .body(StreamBody::new(stream).boxed_unsync())
        .expect("a repository history event stream response is always constructible")
}

fn accepts_event_stream(request: &Request<Incoming>) -> bool {
    request
        .headers()
        .get(ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split(',')
                .map(str::trim)
                .any(|media| media.split(';').next() == Some(EVENT_STREAM))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(target_os = "linux", windows))]
    use tokio::io::AsyncWriteExt;

    fn protocol_test_runner_at(config_dir: std::path::PathBuf) -> Arc<Runner> {
        let (owner_change_revision, _) =
            tokio::sync::watch::channel(OwnerChangeRevisions::default());
        Arc::new(Runner {
            config_dir,
            origins: std::sync::RwLock::new(vec!["https://example.test".into()]),
            slug: "test".into(),
            lease_owner: "fixture-user".into(),
            listen: "127.0.0.1:1".into(),
            bind_listen: "127.0.0.1:1".into(),
            generation_token: None,
            external_lease_count: AtomicUsize::new(0),
            external_foreground_count: AtomicUsize::new(0),
            leases: LeaseMap::default(),
            project_transition: Arc::new(tokio::sync::RwLock::new(())),
            event_state_lock: tokio::sync::Mutex::new(()),
            event_changed: tokio::sync::Notify::new(),
            owner_change_revision,
        })
    }

    fn protocol_test_runner() -> Arc<Runner> {
        protocol_test_runner_at(std::env::temp_dir())
    }

    async fn artifact_http_get(
        runner: Arc<Runner>,
        target: &str,
        origin: Option<&str>,
    ) -> (u16, Option<String>, Option<String>, Bytes) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server_runner = Arc::clone(&runner);
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            http1::Builder::new()
                .keep_alive(false)
                .serve_connection(
                    TokioIo::new(stream),
                    service_fn(move |request| {
                        let runner = Arc::clone(&server_runner);
                        async move {
                            let cancellation = CancellationToken::new();
                            let shutdown = CancellationToken::new();
                            Ok::<_, Infallible>(
                                route(runner, request, &cancellation, &shutdown).await,
                            )
                        }
                    }),
                )
                .await
                .unwrap();
        });
        let url = format!("http://{address}{target}");
        let client = reqwest::Client::new();
        let mut request = client.get(url).header(reqwest::header::CONNECTION, "close");
        if let Some(origin) = origin {
            request = request.header(reqwest::header::ORIGIN, origin);
        }
        let response = request.send().await.unwrap();
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let disposition = response
            .headers()
            .get(reqwest::header::CONTENT_DISPOSITION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let bytes = response.bytes().await.unwrap();
        server.await.unwrap();
        (status, content_type, disposition, bytes)
    }

    #[tokio::test]
    async fn owner_change_revisions_are_domain_precise_and_wake_all_subscribers() {
        let runner = protocol_test_runner();
        let mut first = runner.owner_change_revision.subscribe();
        let mut second = runner.owner_change_revision.subscribe();

        publish_owner_change(&runner, OwnerChangeKind::Job);

        tokio::time::timeout(std::time::Duration::from_secs(1), first.changed())
            .await
            .expect("first owner subscriber must wake")
            .expect("owner publisher must remain live");
        tokio::time::timeout(std::time::Duration::from_secs(1), second.changed())
            .await
            .expect("second owner subscriber must wake")
            .expect("owner publisher must remain live");
        let job = *first.borrow_and_update();
        assert_eq!(
            job.changed_domains(OwnerChangeRevisions::default()),
            vec!["active_work", "runs"]
        );
        assert_eq!(*second.borrow(), job);

        publish_owner_change(
            &runner,
            OwnerChangeKind::Configuration(OwnerConfigurationDomains {
                projects: true,
                capabilities: true,
                components: true,
                ..OwnerConfigurationDomains::default()
            }),
        );
        first
            .changed()
            .await
            .expect("runtime configuration update must wake");
        let runtime = *first.borrow_and_update();
        assert_eq!(
            runtime.changed_domains(job),
            vec!["projects", "capabilities", "components"]
        );

        publish_owner_change(
            &runner,
            OwnerChangeKind::Configuration(OwnerConfigurationDomains {
                connection: true,
                network: true,
                ..OwnerConfigurationDomains::default()
            }),
        );
        first
            .changed()
            .await
            .expect("remote configuration update must wake");
        let remote = *first.borrow_and_update();
        assert_eq!(
            remote.changed_domains(runtime),
            vec!["connection", "network"]
        );
    }

    #[test]
    fn owner_configuration_snapshot_filters_unrelated_root_writes() {
        let root = std::env::temp_dir().join(format!(
            "developer-owner-config-domains-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&root).unwrap();

        let baseline = OwnerConfigurationSnapshot::load(&root).unwrap();
        std::fs::write(root.join("runner-memory.json"), b"unrelated").unwrap();
        let unrelated = OwnerConfigurationSnapshot::load(&root).unwrap();
        assert!(unrelated.changed_domains(&baseline).is_empty());

        std::fs::write(
            root.join(crate::core::runtime_config::FILE_NAME),
            b"runtime-authority",
        )
        .unwrap();
        let runtime = OwnerConfigurationSnapshot::load(&root).unwrap();
        assert_eq!(
            runtime.changed_domains(&unrelated),
            OwnerConfigurationDomains {
                projects: true,
                capabilities: true,
                components: true,
                ..OwnerConfigurationDomains::default()
            }
        );

        std::fs::write(
            root.join(crate::execution_target::INSTANCE_SETTINGS_FILE),
            b"instance-authority",
        )
        .unwrap();
        let instance = OwnerConfigurationSnapshot::load(&root).unwrap();
        assert_eq!(
            instance.changed_domains(&runtime),
            OwnerConfigurationDomains {
                projects: true,
                execution: true,
                network: true,
                ..OwnerConfigurationDomains::default()
            }
        );

        std::fs::write(
            root.join(crate::remote_access::INSTALL_FILE),
            b"remote-authority",
        )
        .unwrap();
        let remote = OwnerConfigurationSnapshot::load(&root).unwrap();
        assert_eq!(
            remote.changed_domains(&instance),
            OwnerConfigurationDomains {
                connection: true,
                network: true,
                ..OwnerConfigurationDomains::default()
            }
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    fn protocol_request(body: Bytes) -> Request<Full<Bytes>> {
        Request::builder()
            .method(Method::POST)
            .uri("/r/test")
            .header(hyper::header::HOST, "127.0.0.1")
            .header(CONTENT_TYPE, "application/json")
            .header(hyper::header::ACCEPT, "application/json, text/event-stream")
            .header("MCP-Protocol-Version", MCP_REVISION)
            .header("Mcp-Method", "tools/list")
            .body(Full::new(body))
            .unwrap()
    }

    #[test]
    fn activity_diagnostic_payload_pages_reconstruct_large_evidence_without_gaps() {
        let bytes = (0..70 * 1024)
            .map(|index| (index % 251) as u8)
            .collect::<Vec<_>>();
        let mut reconstructed = Vec::new();
        let mut offset = 0;
        loop {
            let page = activity_payload_page(&bytes, "payload-fixture", offset, 16 * 1024);
            assert_eq!(page["payload"], "payload-fixture");
            assert_eq!(page["offset"].as_u64(), Some(offset as u64));
            assert_eq!(page["total_bytes"].as_u64(), Some(bytes.len() as u64));
            let chunk = page["bytes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|byte| byte.as_u64().unwrap() as u8)
                .collect::<Vec<_>>();
            assert!(chunk.len() <= 16 * 1024);
            reconstructed.extend_from_slice(&chunk);
            let next = page["next_offset"].as_u64().unwrap() as usize;
            assert_eq!(next, offset + chunk.len());
            if page["at_end"] == true {
                break;
            }
            assert!(next > offset);
            offset = next;
        }
        assert_eq!(reconstructed, bytes);
    }

    #[test]
    fn runs_output_done_requires_terminal_job_and_end_of_log() {
        let job = |state: &str| crate::host_job::Job {
            job_id: "job-1".into(),
            command: "echo test".into(),
            state: state.into(),
            pid: 1,
            started_at: 1,
            completed_at: None,
            exit_code: None,
            stdout_tail: String::new(),
            stderr_tail: String::new(),
        };

        let (_, running_done) = run_output_metadata(
            crate::host_job::Status::Running {
                job: job("running"),
            },
            true,
        )
        .unwrap();
        assert!(!running_done);

        let (_, partial_terminal_done) = run_output_metadata(
            crate::host_job::Status::Complete {
                job: job("completed"),
                result: crate::contract::JsonObject::new(),
            },
            false,
        )
        .unwrap();
        assert!(!partial_terminal_done);

        let (_, terminal_done) = run_output_metadata(
            crate::host_job::Status::Complete {
                job: job("completed"),
                result: crate::contract::JsonObject::new(),
            },
            true,
        )
        .unwrap();
        assert!(terminal_done);
    }

    #[test]
    fn owner_repository_route_accepts_inspection_without_write_transition() {
        let inspect: ManageProjectsInput = serde_json::from_value(json!({
            "action": "inspect_repository",
            "repository": r"C:\Canonical\Repo"
        }))
        .unwrap();
        assert!(owner_repository_action_supported(&inspect));
        assert!(owner_repository_action_read_only(&inspect));

        let initialize: ManageProjectsInput = serde_json::from_value(json!({
            "action": "initialize_repository",
            "repository": r"C:\Canonical\NewRepo"
        }))
        .unwrap();
        assert!(owner_repository_action_supported(&initialize));
        assert!(!owner_repository_action_read_only(&initialize));

        let clone: ManageProjectsInput = serde_json::from_value(json!({
            "action": "clone_repository",
            "github_repository": "owner/repo"
        }))
        .unwrap();
        assert!(owner_repository_action_supported(&clone));
        assert!(!owner_repository_action_read_only(&clone));

        let create: ManageProjectsInput = serde_json::from_value(json!({
            "action": "create",
            "project": "sample",
            "working_dirs": [r"C:\Canonical\Repo"]
        }))
        .unwrap();
        assert!(owner_repository_action_supported(&create));
        assert!(!owner_repository_action_read_only(&create));
    }

    #[test]
    fn live_guidance_result_delivery_requires_exact_active_turn_correlation() {
        let root = std::env::temp_dir().join(format!("guidance-correlation-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        std::fs::write(root.join("runtime.json"), serde_json::to_vec(&json!({"projects":{"Fixture":{"repository":repository}}})).unwrap()).unwrap();
        let history = crate::repository_history::RepositoryHistory::open(&root, &repository).unwrap();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn,_) = history.ensure_turn("chat",Some("first"),Some(b"work"),2,None).unwrap();
        history.append_guidance("chat",&turn.turn_id,"Use the existing path",false,3).unwrap();
        let runner = protocol_test_runner_at(root.clone());
        assert!(crate::native::result_guidance(&runner,None).unwrap().is_none());
        assert!(crate::native::result_guidance(&runner,Some(&json!({"repository":repository,"session_id":"chat","turn_id":turn.turn_id}))).unwrap().is_none());
        let mut correlation = json!({"repository":repository,"session_id":"wrong-chat","turn_id":turn.turn_id,"linked_event_id":"exact-result"});
        assert!(crate::native::result_guidance(&runner,Some(&correlation)).unwrap().is_none());
        correlation["session_id"] = json!("chat");
        let guidance=crate::native::result_guidance(&runner,Some(&correlation)).unwrap().unwrap();
        assert_eq!(guidance["thread"][0]["owner"],"Use the existing path");
        assert_eq!(history.guidance(&turn.turn_id).unwrap()[0].delivered_event_id.as_deref(),Some("exact-result"));
        assert_eq!(crate::native::result_guidance(&runner,Some(&correlation)).unwrap(), Some(guidance));
        drop(history);drop(runner);std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn live_guidance_owner_reply_survives_without_live_model_lease() {
        let root = std::env::temp_dir().join(format!("guidance-owner-reply-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        std::fs::write(root.join("runtime.json"), serde_json::to_vec(&json!({"projects":{"Fixture":{"repository":repository}}})).unwrap()).unwrap();
        let history = crate::repository_history::RepositoryHistory::open(&root, &repository).unwrap();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("host"), Some(b"work"), 2, None).unwrap();
        history.append_review_with_owner_input_requests("chat", crate::repository_history::AutoLogItemWrite {
            item_id: "review:question", turn_id: &turn.turn_id, occurred_at: 3,
            kind: "review", tool: None, summary: "Need owner input", status: Some("success"),
            request_preview: None, result_preview: None, detail: None,
        }, &["Which option should I use?"]).unwrap();
        let runner = protocol_test_runner_at(root.clone());
        assert!(runner.leases.live_leases().is_empty());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/r/test/history?project=Fixture&action=guidance&conversation_id=chat&turn_id={}", listener.local_addr().unwrap(), turn.turn_id);
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(accept(listener, runner, shutdown.clone()));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let body = json!({"owner_text":"Use option A", "message_id":uuid::Uuid::new_v4().to_string(), "close_after_response":false});
        let foreign = client.post(&url).header("Origin", "https://foreign.test").json(&body).send().await.unwrap();
        assert_eq!(foreign.status(), StatusCode::FORBIDDEN);
        let response = client.post(&url).json(&body).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{}", response.text().await.unwrap());
        assert_eq!(history.guidance(&turn.turn_id).unwrap()[1].owner_text, "Use option A");
        assert_eq!(client.post(&url).json(&body).send().await.unwrap().status(), StatusCode::OK);
        assert_eq!(history.guidance(&turn.turn_id).unwrap().len(), 2, "idempotent owner send");
        let (resumed, created) = history.ensure_turn("chat", Some("resume"), Some(b"continue"), 4, None).unwrap();
        assert!(!created);
        assert_eq!(resumed.turn_id, turn.turn_id);
        assert!(history.deliver_guidance(&turn.turn_id, "next-result").unwrap().is_some());
        shutdown.cancel();
        task.await.unwrap().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn repository_policy_owner_api_edits_only_the_registered_file() {
        let root = std::env::temp_dir().join(format!("policy-owner-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let config = serde_json::to_vec(&json!({"projects":{"Fixture":{"repository":repository,"instructions":"configured"}}})).unwrap();
        std::fs::write(root.join("runtime.json"), &config).unwrap();
        let runner = protocol_test_runner_at(root.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/r/test/projects", listener.local_addr().unwrap());
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(accept(listener, runner, shutdown.clone()));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let missing: Value = client.post(&url).json(&json!({"action":"repository_policy","project":"Fixture"}))
            .send().await.unwrap().json().await.unwrap();
        assert_eq!(missing["exists"], false);
        assert_eq!(missing["path"], ".developer/PROJECT_POLICY.md");
        assert!(!repository.join(".developer").exists());
        for content in ["Owner first policy", "Owner edited policy"] {
            let response = client.post(&url).json(&json!({"action":"repository_policy","project":"Fixture","content":content}))
                .send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body: Value = response.json().await.unwrap();
            assert_eq!(body["content"], content);
            assert_eq!(body["exists"], true);
            assert_eq!(std::fs::read_to_string(repository.join(".developer/PROJECT_POLICY.md")).unwrap(), content);
            assert_eq!(std::fs::read(root.join("runtime.json")).unwrap(), config);
            // No Git initialization/publication, even for an otherwise empty directory.
            assert!(!repository.join(".git").exists());
        }
        let rejected = client.post(&url).header("Origin", "https://foreign.test")
            .json(&json!({"action":"repository_policy","project":"Fixture","content":"Untrusted"}))
            .send().await.unwrap();
        assert_eq!(rejected.status(), StatusCode::FORBIDDEN);
        let oversized = client.post(&url)
            .json(&json!({"action":"repository_policy","project":"Fixture","content":"x".repeat(crate::repository_policy::MAX_BYTES + 1)}))
            .send().await.unwrap();
        assert_eq!(oversized.status(), StatusCode::BAD_REQUEST);
        assert_eq!(std::fs::read_to_string(repository.join(".developer/PROJECT_POLICY.md")).unwrap(), "Owner edited policy");
        let unknown = client.post(&url).json(&json!({"action":"repository_policy","project":"Unknown","content":"Never created"}))
            .send().await.unwrap();
        assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
        shutdown.cancel();
        task.await.unwrap().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn patch_249_owner_reset_and_exact_turn_delete_http() {
        let root = std::env::temp_dir().join(format!("owner-reset-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&json!({
                "projects":{"Fixture":{"repository":repository}}
            }))
            .unwrap(),
        )
        .unwrap();
        let history =
            crate::repository_history::RepositoryHistory::open(&root, &repository).unwrap();
        history
            .replace_handoff(&json!({"goal":"fixture"}), 1)
            .unwrap();
        let mut runner = protocol_test_runner();
        Arc::get_mut(&mut runner).unwrap().config_dir = root.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(accept(listener, runner, shutdown.clone()));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!(
            "{origin}/r/test/history?project=Fixture&action=reset_handoff&confirm=RESET_HANDOFF"
        );
        for expected in [1, 0] {
            let response = client.delete(&url).send().await.unwrap();
            let status = response.status();
            let body: Value = response.json().await.unwrap();
            assert_eq!(status, StatusCode::OK, "{body}");
            assert_eq!(body["deleted"], expected);
            assert!(body["handoff"].is_null());
            assert!(history.latest_conversation().unwrap().is_none());
        }
        history
            .ensure_conversation("model-chat", 2, "fixture")
            .unwrap();
        let (turn, _) = history
            .ensure_turn(
                "model-chat",
                Some("interaction"),
                Some(b"exact prompt"),
                3,
                None,
            )
            .unwrap();
        history
            .replace_handoff(&json!({"goal":"new fixture"}), 4)
            .unwrap();
        let response = client
            .delete(format!("{url}&conversation_id=unavailable-chat"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body: Value = response.json().await.unwrap();
        assert!(body["handoff"].is_null());
        let inspect = format!("{origin}/r/test/history?project=Fixture&scope=repository&limit=10");
        for _ in 0..2 {
            let page: Value = client
                .get(&inspect)
                .send()
                .await
                .unwrap()
                .json()
                .await
                .unwrap();
            assert_eq!(page["turn_id"], turn.turn_id);
            assert_eq!(page["history"]["turns"].as_array().unwrap().len(), 1);
            assert_eq!(page["history"]["turns"][0]["status"], "active");
            assert!(page["handoff"].is_null());
        }
        assert_eq!(
            history
                .turn("model-chat", &turn.turn_id)
                .unwrap()
                .unwrap()
                .prompt_bytes
                .as_deref(),
            Some(b"exact prompt".as_slice())
        );
        let observe_url = format!(
            "{origin}/r/test/history/observe?project=Fixture&conversation_id=model-chat&turn_id={}",
            turn.turn_id
        );
        let response = client
            .get(&observe_url)
            .header(hyper::header::ACCEPT, EVENT_STREAM)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[hyper::header::CONTENT_TYPE], EVENT_STREAM);
        let body = response.text().await.unwrap();
        assert!(body.contains("event: activity.closed"), "{body}");
        assert!(body.contains("Conversation is not live"), "{body}");

        let close_url = format!(
            "{origin}/r/test/history?project=Fixture&conversation_id=model-chat&action=close_turn&turn_id={}",
            turn.turn_id
        );
        let response = client.put(&close_url).send().await.unwrap();
        let status = response.status();
        let body: Value = response.json().await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "interrupted");
        assert_eq!(body["closed"], true);
        assert_eq!(body["already_closed"], false);
        assert_eq!(
            history
                .turn("model-chat", &turn.turn_id)
                .unwrap()
                .unwrap()
                .status,
            "interrupted"
        );
        let response = client.put(&close_url).send().await.unwrap();
        let status = response.status();
        let body: Value = response.json().await.unwrap();
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "interrupted");
        assert_eq!(body["already_closed"], true);

        let (older, _) = history
            .ensure_turn(
                "model-chat",
                Some("delete-target"),
                Some(b"delete only me"),
                5,
                None,
            )
            .unwrap();
        history
            .append_log_item(crate::repository_history::LogItemWrite {
                item_id: "delete-exact-log",
                turn_id: &older.turn_id,
                ordinal: 0,
                occurred_at: 6,
                kind: "ran",
                tool: Some("fixture"),
                status: Some("ok"),
                summary: "deleted evidence",
                detail: Some(&json!({"output":"exact detail"})),
                request_preview: None,
                result_preview: None,
            })
            .unwrap();
        history
            .append_artifact(crate::repository_history::ArtifactWrite {
                artifact_id: "delete-exact-artifact",
                turn_id: &older.turn_id,
                ordinal: 0,
                created_at: 6,
                label: "deleted artifact",
                uri: "artifact://delete-exact",
                metadata: None,
            })
            .unwrap();
        history
            .finalize_turn("model-chat", &older.turn_id, 7, "completed")
            .unwrap();
        let delete_url = format!(
            "{origin}/r/test/history?project=Fixture&conversation_id=model-chat&action=delete_turn&turn_id={}",
            older.turn_id
        );
        assert_eq!(
            client.delete(&delete_url).send().await.unwrap().status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            client
                .delete(format!("{delete_url}&confirm=DELETE_TURN"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert!(
            history
                .turn("model-chat", &older.turn_id)
                .unwrap()
                .is_none()
        );
        assert!(history.read_log_item("delete-exact-log").unwrap().is_none());
        let retained_artifacts = history.artifact_page(&older.turn_id, None, 20).unwrap().0;
        assert_eq!(retained_artifacts.len(), 1);
        assert_eq!(retained_artifacts[0].artifact_id, "delete-exact-artifact");
        assert!(history.turn("model-chat", &turn.turn_id).unwrap().is_some());
        assert!(history.handoff().unwrap().is_none());
        shutdown.cancel();
        task.await.unwrap().unwrap();
        drop(history);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn managed_system_skill_override_provenance_matches_generated_contracts() {
        let value = json!({
            "kind":"managed-system-override",
            "source_url":"https://example.test/efficient-continuous-delivery",
            "version":"v1",
            "package_sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            "fallback":"release"
        });
        let owner: crate::contract::OwnerCapabilitiesResponseSkillsItemProvenance =
            serde_json::from_value(value.clone()).unwrap();
        assert!(matches!(owner.kind,
            crate::contract::OwnerCapabilitiesResponseSkillsItemProvenanceKind::ManagedSystemOverride));
        assert!(matches!(owner.fallback,
            Some(crate::contract::OwnerCapabilitiesResponseSkillsItemProvenanceFallback::Release)));
        let managed: crate::contract::ManageSkillsOutputVariant1SkillsItemProvenance =
            serde_json::from_value(value).unwrap();
        assert!(matches!(managed.kind,
            crate::contract::ManageSkillsOutputVariant1SkillsItemProvenanceKind::ManagedSystemOverride));
        assert!(matches!(managed.fallback,
            Some(crate::contract::ManageSkillsOutputVariant1SkillsItemProvenanceFallback::Release)));
    }

    #[tokio::test]
    async fn global_provider_inventory_and_configuration_do_not_require_a_repository() {
        let root = std::env::temp_dir().join(format!(
            "developer-global-provider-inventory-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("install.json"),
            br#"{"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"}"#,
        )
        .unwrap();
        std::fs::write(root.join("runtime.json"),br#"{"servers":{"gitnexus":{"lifecycle":"owner","execution_binding":"repository","command":"missing-provider","args":["mcp"]}},"enabled_skills":[],"removed_skills":[],"projects":{}}"#).unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        let snapshot = global_capability_snapshot(&runner, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(snapshot["mcp_servers"].as_array().unwrap().len(), 1);
        assert_eq!(snapshot["mcp_servers"][0]["name"], "gitnexus");
        assert_eq!(snapshot["mcp_servers"][0]["enabled"], true);
        assert_eq!(snapshot["mcp_servers"][0]["readiness_kind"], "not-probed");
        assert!(
            snapshot["mcp_servers"][0]
                .get("configured_for_project")
                .is_none()
        );
        let typed: crate::contract::OwnerCapabilitiesResponse =
            serde_json::from_value(snapshot).unwrap();
        typed.validate().unwrap();
        let request: crate::contract::OwnerCapabilityMutationRequest =
            serde_json::from_value(json!({"operation":{"action":"disable-mcp","name":"gitnexus"}}))
                .unwrap();
        request.validate().unwrap();
        assert!(request.project.is_none());
        let response = mcp_capability_operation(
            &runner,
            "",
            json!({"action":"disable-mcp","name":"gitnexus"})
                .as_object()
                .unwrap(),
            "disable-mcp",
            &CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(response["changed"], true);
        let snapshot = global_capability_snapshot(&runner, &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(snapshot["mcp_servers"][0]["enabled"], false);
        assert_eq!(
            runner.leases.repositories().len(),
            0,
            "inventory/configuration never starts execution"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn malformed_json_and_message_shapes_are_standard_rpc_errors() {
        for (body, code, id) in [
            ("{", -32700, None),
            (r#"{"jsonrpc":"2.0","id":19,"method":4}"#, -32600, Some(19)),
        ] {
            let response = mcp_post(
                protocol_test_runner(),
                protocol_request(Bytes::from(body)),
                &CancellationToken::new(),
            )
            .await;
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            let value: Value =
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            assert_eq!(value["error"]["code"], code);
            assert_eq!(value.get("id").and_then(Value::as_i64), id);
        }
    }

    #[tokio::test]
    async fn incompatible_contract_is_rejected_before_json_deserialization() {
        let mut request = protocol_request(Bytes::from_static(b"not even JSON"));
        request.headers_mut().insert(
            crate::contract::CONTRACT_HEADER,
            hyper::header::HeaderValue::from_static("stale-generation"),
        );
        let response = mcp_post(protocol_test_runner(), request, &CancellationToken::new()).await;
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let value: Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(value["error"], "ContractGenerationMismatch");
        assert_eq!(value["expected"], CONTRACT_SHA256);
    }

    #[tokio::test]
    async fn exact_media_types_and_duplicate_headers_are_validated() {
        let body = Bytes::from(serde_json::to_vec(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":MCP_REVISION,"io.modelcontextprotocol/clientCapabilities":{}}}})).unwrap());
        let mut request = protocol_request(body.clone());
        request
            .headers_mut()
            .insert(CONTENT_TYPE, "application/jsonp".parse().unwrap());
        assert_eq!(
            mcp_post(protocol_test_runner(), request, &CancellationToken::new())
                .await
                .status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
        let mut request = protocol_request(body.clone());
        request.headers_mut().insert(
            CONTENT_TYPE,
            "Application/JSON; charset=utf-8".parse().unwrap(),
        );
        assert_eq!(
            mcp_post(protocol_test_runner(), request, &CancellationToken::new())
                .await
                .status(),
            StatusCode::OK
        );
        let mut request = protocol_request(body);
        request
            .headers_mut()
            .append("Mcp-Method", "tools/list".parse().unwrap());
        assert_eq!(
            mcp_post(protocol_test_runner(), request, &CancellationToken::new())
                .await
                .status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn requests_above_sdk_default_ceiling_are_not_artificially_rejected() {
        // A finite test input above the SDK's former4MiB default; never a product ceiling.
        let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":MCP_REVISION,"io.modelcontextprotocol/clientCapabilities":{},"test-payload":"x".repeat(5*1024*1024)}}});
        let response = mcp_post(
            protocol_test_runner(),
            protocol_request(Bytes::from(serde_json::to_vec(&body).unwrap())),
            &CancellationToken::new(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn owner_credentials_stay_in_canonical_surface_and_reject_foreign_origins() {
        let root = std::env::temp_dir().join(format!("owner-http-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut runner = protocol_test_runner();
        Arc::get_mut(&mut runner).unwrap().config_dir = root.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(accept(listener, runner, shutdown.clone()));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let mutation = json!({"action":"save","id":"fixture.owner","provider":"fixture","label":"Fixture","value":"full-synthetic-owner-token"});
        let rejected = client
            .post(format!("{origin}/r/test/credentials"))
            .header("Origin", "https://foreign.test")
            .json(&mutation)
            .send()
            .await
            .unwrap();
        assert_eq!(rejected.status(), reqwest::StatusCode::FORBIDDEN);
        assert!(!crate::vault::contains(&root, "fixture.owner").unwrap());
        let saved = client
            .post(format!("{origin}/r/test/credentials"))
            .header("Origin", "https://example.test")
            .json(&mutation)
            .send()
            .await
            .unwrap();
        assert_eq!(saved.status(), reqwest::StatusCode::OK);
        assert_eq!(saved.headers()["cache-control"], "no-store");
        assert!(
            saved
                .text()
                .await
                .unwrap()
                .contains("full-synthetic-owner-token")
        );
        let rejected = client
            .get(format!("{origin}/r/test/credentials"))
            .header("Origin", "https://foreign.test")
            .send()
            .await
            .unwrap();
        assert_eq!(rejected.status(), reqwest::StatusCode::FORBIDDEN);
        assert!(
            !rejected
                .text()
                .await
                .unwrap()
                .contains("full-synthetic-owner-token")
        );
        let owner = client
            .get(format!("{origin}/r/test/credentials"))
            .header("Origin", "https://example.test")
            .send()
            .await
            .unwrap();
        assert_eq!(owner.headers()["cache-control"], "no-store");
        assert!(
            owner
                .text()
                .await
                .unwrap()
                .contains("full-synthetic-owner-token")
        );
        for path in ["projects", "workers-ai"] {
            let response = client
                .get(format!("{origin}/r/test/{path}"))
                .header("Origin", "https://example.test")
                .send()
                .await
                .unwrap();
            assert!(
                !response
                    .text()
                    .await
                    .unwrap()
                    .contains("full-synthetic-owner-token")
            );
        }
        let invalid=client.post(format!("{origin}/r/test/credentials")).header("Origin","https://example.test").json(&json!({"action":"save","id":"../invalid","provider":"fixture","label":"Fixture","value":"full-synthetic-owner-token"})).send().await.unwrap();
        assert_eq!(invalid.status(), reqwest::StatusCode::BAD_REQUEST);
        assert!(
            !invalid
                .text()
                .await
                .unwrap()
                .contains("full-synthetic-owner-token")
        );
        let competing = client
            .post(format!("{origin}/r/test/projects"))
            .header("Origin", "https://example.test")
            .json(&json!({"action":"set_github_credential","token":"full-synthetic-owner-token"}))
            .send()
            .await
            .unwrap();
        assert_eq!(competing.status(), reqwest::StatusCode::BAD_REQUEST);
        assert!(
            !competing
                .text()
                .await
                .unwrap()
                .contains("full-synthetic-owner-token")
        );
        let competing=client.put(format!("{origin}/r/test/workers-ai")).header("Origin","https://example.test")
            .json(&json!({"primary":{"account_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","api_token":"full-synthetic-owner-token"},"backup":null,"state":"draft"})).send().await.unwrap();
        assert_eq!(competing.status(), reqwest::StatusCode::BAD_REQUEST);
        assert!(
            !competing
                .text()
                .await
                .unwrap()
                .contains("full-synthetic-owner-token")
        );

        let oversized = client
            .put(format!("{origin}/r/test/workers-ai"))
            .header("Origin", "https://example.test")
            .header("Content-Type", "application/json")
            .body("x".repeat(OWNER_CAPABILITY_BODY_LIMIT + 1))
            .send()
            .await
            .unwrap();
        assert_eq!(
            oversized.status(),
            reqwest::StatusCode::PAYLOAD_TOO_LARGE,
            "workers-ai must enforce the canonical owner request limit"
        );

        let retired_activity = client
            .put(format!("{origin}/r/test/activity"))
            .header("Origin", "https://example.test")
            .header("Content-Type", "application/json")
            .body("x".repeat(OWNER_CAPABILITY_BODY_LIMIT + 1))
            .send()
            .await
            .unwrap();
        assert_eq!(
            retired_activity.status(),
            reqwest::StatusCode::METHOD_NOT_ALLOWED,
            "R7D retired semantic Activity mutation; only GET diagnostics remain"
        );
        assert!(!crate::vault::contains(&root, crate::core::GITHUB_CREDENTIAL_ID).unwrap());
        assert!(!crate::vault::contains(&root, crate::retrieval::PRIMARY_CREDENTIAL).unwrap());
        shutdown.cancel();
        task.await.unwrap().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn external_agent_shutdown_stops_the_accept_loop() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let runner = protocol_test_runner();
        let observed_runner = Arc::clone(&runner);
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(accept(listener, runner, shutdown.clone()));
        shutdown.cancel();
        tokio::time::timeout(std::time::Duration::from_secs(1), task)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(observed_runner.leases.single_repository().is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn readiness_notification_supports_filesystem_and_abstract_addresses() {
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::{SocketAddr, UnixDatagram};
        let path = std::env::temp_dir().join(format!("developer-notify-{}", uuid::Uuid::new_v4()));
        let filesystem = UnixDatagram::bind(&path).unwrap();
        filesystem.set_nonblocking(true).unwrap();
        crate::platform::notify_ready(Some(path.as_os_str())).unwrap();
        let mut message = [0; 7];
        assert_eq!(filesystem.recv(&mut message).unwrap(), 7);
        assert_eq!(&message, b"READY=1");
        std::fs::remove_file(&path).unwrap();

        let name = format!("developer-notify-{}", uuid::Uuid::new_v4());
        let abstract_socket =
            UnixDatagram::bind_addr(&SocketAddr::from_abstract_name(name.as_bytes()).unwrap())
                .unwrap();
        abstract_socket.set_nonblocking(true).unwrap();
        let environment_value = format!("@{name}");
        crate::platform::notify_ready(Some(std::ffi::OsStr::new(&environment_value))).unwrap();
        assert_eq!(abstract_socket.recv(&mut message).unwrap(), 7);
        assert_eq!(&message, b"READY=1");
        crate::platform::notify_ready(None).unwrap();
        assert!(crate::platform::notify_ready(Some(std::ffi::OsStr::new("relative"))).is_err());
    }

    #[cfg(any(target_os = "linux", windows))]
    #[tokio::test]
    async fn disconnect_events_ignore_unread_request_bytes_and_observe_peer_close() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        let (server, _) = listener.accept().await.unwrap();
        let cancellation = CancellationToken::new();
        let monitor = tokio::spawn(crate::platform::observe_disconnect(
            server,
            cancellation.clone(),
        ));
        client
            .write_all(b"unread HTTP request bytes")
            .await
            .unwrap();
        tokio::task::yield_now().await;
        assert!(!cancellation.is_cancelled());
        drop(client);
        tokio::time::timeout(std::time::Duration::from_secs(2), cancellation.cancelled())
            .await
            .unwrap();
        monitor.await.unwrap();
    }

    #[tokio::test]
    async fn artifact_content_route_streams_only_registered_local_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "developer-artifact-content-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let runner = protocol_test_runner_at(root.clone());
        let markdown = root.join("known.md");
        let expected = b"# known\nexact bytes\n";
        std::fs::write(&markdown, expected).unwrap();
        crate::artifacts::manage(
            &root,
            json!({
                "action":"register",
                "id":"known-doc",
                "path":markdown,
                "package_type":"document"
            })
            .as_object()
            .unwrap(),
        )
        .unwrap();

        let base = runner.mcp_path();
        let (status, content_type, disposition, body) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?id=known-doc"),
            Some("https://example.test"),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(content_type.as_deref(), Some("text/plain; charset=utf-8"));
        assert!(disposition.is_none());
        assert_eq!(body.as_ref(), expected);

        let (unknown, _, _, _) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?id=missing"),
            Some("https://example.test"),
        )
        .await;
        assert_eq!(unknown, 404);

        let (raw_path, _, _, _) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?path=C%3A%5Csecret.txt"),
            Some("https://example.test"),
        )
        .await;
        assert_eq!(raw_path, 400);

        let (traversal, _, _, _) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?id=..%2Fsecret.txt"),
            Some("https://example.test"),
        )
        .await;
        assert_eq!(traversal, 404);

        let (cross_origin, _, _, _) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?id=known-doc"),
            Some("https://evil.example"),
        )
        .await;
        assert_eq!(cross_origin, 403);

        let stale = root.join("stale.md");
        std::fs::write(&stale, "stale").unwrap();
        crate::artifacts::manage(
            &root,
            json!({
                "action":"register",
                "id":"stale-doc",
                "path":stale,
                "package_type":"document"
            })
            .as_object()
            .unwrap(),
        )
        .unwrap();
        std::fs::remove_file(root.join("stale.md")).unwrap();
        let (stale_status, _, _, _) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?id=stale-doc"),
            Some("https://example.test"),
        )
        .await;
        assert_eq!(stale_status, 410);

        let html = root.join("unsafe.html");
        std::fs::write(&html, "<script>unsafe</script>").unwrap();
        crate::artifacts::manage(
            &root,
            json!({
                "action":"register",
                "id":"unsafe-html",
                "path":html,
                "package_type":"document"
            })
            .as_object()
            .unwrap(),
        )
        .unwrap();
        let (html_status, html_type, html_disposition, html_body) = artifact_http_get(
            Arc::clone(&runner),
            &format!("{base}/artifacts/content?id=unsafe-html"),
            Some("https://example.test"),
        )
        .await;
        assert_eq!(html_status, 200);
        assert_eq!(html_type.as_deref(), Some("text/html; charset=utf-8"));
        assert_eq!(html_disposition.as_deref(), Some("attachment"));
        assert_eq!(html_body.as_ref(), b"<script>unsafe</script>");

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn artifact_content_is_edge_proxy_only_without_cloud_persistence_route() {
        let routing = include_str!("../../edge/src/routing.ts");
        assert!(routing.contains("'/artifacts/content': 'proxied'"));
        assert!(!routing.contains("'/artifacts/content': 'internal'"));
        assert!(!routing.contains("'/artifacts/content': 'composed'"));
        let worker = include_str!("../../edge/src/worker.ts");
        assert!(worker.contains("return routeOwnerArtifacts(request, env, slug);"));
        assert!(worker.contains("const content = url.pathname.endsWith('/artifacts/content');"));
    }
}
