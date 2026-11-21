use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr, TcpListener as StdTcpListener};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::task::{Context as TaskContext, Poll};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use http_body_util::{BodyExt, Full, combinators::UnsyncBoxBody};
use hyper::body::{Body, Bytes, Frame, Incoming};
use hyper::client::conn::http1 as client_http1;
use hyper::header::{HeaderValue, ORIGIN};
use hyper::server::conn::http1 as server_http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

use crate::contract::{
    CONTRACT_HEADER, HEADER_MCP_METHOD, HEADER_MCP_NAME, HEADER_MCP_PARAM_LEASE,
};
use crate::server::{
    GENERATION_LEASE_HEADER, GENERATION_LEASE_RELEASE_HEADER, GENERATION_RESTART_HEADER,
    GENERATION_TASK_HEADER, GENERATION_TASK_RELEASE_HEADER, GENERATION_TOKEN_HEADER, Runner,
};

const HOST_HEADER: &str = "x-developer-generation-host";
const MANAGEMENT_PATH: &str = "/_developer/generation";
const TASK_IDS_HEADER: &str = "Mcp-Param-Task-Ids";
const CORE_SHUTDOWN_PATH: &str = "/_developer/generation/shutdown";
const READY_ATTEMPTS: usize = 100;
const READY_DELAY: Duration = Duration::from_millis(50);
const CORE_STOP_ATTEMPTS: usize = 50;
const CORE_STOP_DELAY: Duration = Duration::from_millis(100);

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type HostBody = UnsyncBoxBody<Bytes, BoxError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AffinityKind {
    Lease,
    Task,
}

#[derive(Clone, Copy, Debug)]
struct Affinity {
    generation: u64,
    kind: AffinityKind,
}

struct CoreGeneration {
    id: u64,
    executable: PathBuf,
    sha256: String,
    release: String,
    contract: String,
    endpoint: String,
    token: String,
    child: Mutex<crate::platform::OwnedChild>,
    active_requests: AtomicUsize,
    accepted_work: AtomicBool,
}

struct HostState {
    active: Arc<CoreGeneration>,
    candidate: Option<Arc<CoreGeneration>>,
    draining: Vec<Arc<CoreGeneration>>,
    affinities: HashMap<String, Affinity>,
}

struct GenerationHost {
    config_dir: PathBuf,
    runner: Arc<Runner>,
    state: Mutex<HostState>,
    next_generation: AtomicU64,
    shutdown: CancellationToken,
}

#[derive(Debug, Deserialize)]
struct ManagementRequest {
    action: String,
    #[serde(default)]
    candidate: Option<PathBuf>,
}

#[derive(Debug, Serialize)]
struct ManagementStatus {
    contract_prepare_mode: &'static str,
    active_generation: u64,
    active_release: String,
    active_executable: String,
    candidate_generation: Option<u64>,
    candidate_release: Option<String>,
    candidate_executable: Option<String>,
    draining_generations: Vec<u64>,
    lease_affinities: usize,
    task_affinities: usize,
}

#[derive(Debug, Deserialize)]
struct VersionPayload {
    release_version: String,
    contract_sha256: String,
    mcp_revision: String,
}

struct RequestGuard {
    host: Weak<GenerationHost>,
    generation: Arc<CoreGeneration>,
    restart_after_response: bool,
}

impl RequestGuard {
    fn new(host: &Arc<GenerationHost>, generation: Arc<CoreGeneration>) -> Self {
        generation.active_requests.fetch_add(1, Ordering::AcqRel);
        host.runner.begin_external_foreground();
        Self {
            host: Arc::downgrade(host),
            generation,
            restart_after_response: false,
        }
    }
}

impl Drop for RequestGuard {
    fn drop(&mut self) {
        self.generation
            .active_requests
            .fetch_sub(1, Ordering::AcqRel);
        let Some(host) = self.host.upgrade() else {
            return;
        };
        host.runner.end_external_foreground();
        let restart = self.restart_after_response;
        tokio::spawn(async move {
            if restart {
                if let Err(error) = host.restart_from_startup().await {
                    eprintln!("generation restart failed after response: {error:#}");
                }
            } else {
                host.try_drain().await;
            }
        });
    }
}

struct TrackedIncoming {
    inner: Incoming,
    _guard: RequestGuard,
}

impl Body for TrackedIncoming {
    type Data = Bytes;
    type Error = hyper::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        Pin::new(&mut self.inner).poll_frame(context)
    }
}

pub(crate) fn is_cli(arguments: &[String]) -> bool {
    matches!(
        arguments.first().map(String::as_str),
        Some("generation-host" | "generation-host-bridge" | "serve-core" | "windows-generation")
    )
}

pub(crate) fn run_cli(arguments: Vec<String>) -> Result<()> {
    match arguments.first().map(String::as_str) {
        Some("generation-host") => {
            let config_dir = parse_config_only(&arguments[1..], "generation-host")?;
            install_crypto()?;
            crate::resource_resolver::Resolver::new(&config_dir).validate_runner_startup()?;
            tokio::runtime::Runtime::new()?.block_on(serve(config_dir))
        }
        Some("generation-host-bridge") => {
            let config_dir = parse_config_only(&arguments[1..], "generation-host-bridge")?;
            install_crypto()?;
            crate::resource_resolver::Resolver::new(&config_dir)
                .startup_registered_release("core.runner")?;
            tokio::runtime::Runtime::new()?.block_on(serve_bridge(config_dir))
        }
        Some("serve-core") => {
            let (config_dir, listen) = parse_core_args(&arguments[1..])?;
            let token = std::env::var("DEVELOPER_GENERATION_TOKEN")
                .context("serve-core requires DEVELOPER_GENERATION_TOKEN")?;
            install_crypto()?;
            tokio::runtime::Runtime::new()?.block_on(crate::server::serve_generation_core(
                config_dir, listen, token,
            ))
        }
        Some("windows-generation") => {
            let (config_dir, action, candidate) = parse_management_args(&arguments[1..])?;
            install_crypto()?;
            let response = tokio::runtime::Runtime::new()?.block_on(management_call(
                &config_dir,
                &action,
                candidate.as_deref(),
            ))?;
            println!("{}", serde_json::to_string_pretty(&response)?);
            Ok(())
        }
        _ => bail!("unknown generation lifecycle command"),
    }
}

fn install_crypto() -> Result<()> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))
}

fn parse_config_only(arguments: &[String], command: &str) -> Result<PathBuf> {
    if arguments.len() != 2 || arguments[0] != "--config-dir" {
        bail!("usage: repository-runner {command} --config-dir <dir>");
    }
    Ok(PathBuf::from(&arguments[1]))
}

fn parse_core_args(arguments: &[String]) -> Result<(PathBuf, String)> {
    if arguments.len() != 4 || arguments[0] != "--config-dir" || arguments[2] != "--listen" {
        bail!("usage: repository-runner serve-core --config-dir <dir> --listen <127.0.0.1:port>");
    }
    Ok((PathBuf::from(&arguments[1]), arguments[3].clone()))
}

fn parse_management_args(arguments: &[String]) -> Result<(PathBuf, String, Option<PathBuf>)> {
    if arguments.len() < 3 || arguments[0] != "--config-dir" {
        bail!(
            "usage: repository-runner windows-generation --config-dir <dir> <status|prepare|commit|abort|rollback|restart|shutdown> [--candidate <runner.exe>]"
        );
    }
    let config_dir = PathBuf::from(&arguments[1]);
    let action = arguments[2].clone();
    let candidate = if arguments.len() == 5 && arguments[3] == "--candidate" {
        Some(PathBuf::from(&arguments[4]))
    } else if arguments.len() == 3 {
        None
    } else {
        bail!(
            "usage: repository-runner windows-generation --config-dir <dir> <status|prepare|commit|abort|rollback|restart|shutdown> [--candidate <runner.exe>]"
        );
    };
    if action == "prepare" && candidate.is_none() {
        bail!("windows-generation prepare requires --candidate <runner.exe>");
    }
    Ok((config_dir, action, candidate))
}

pub(crate) async fn serve(config_dir: PathBuf) -> Result<()> {
    serve_internal(config_dir, CancellationToken::new(), false, false).await
}

async fn serve_bridge(config_dir: PathBuf) -> Result<()> {
    serve_internal(config_dir, CancellationToken::new(), false, true).await
}

pub(crate) async fn serve_with_shutdown(
    config_dir: PathBuf,
    shutdown: CancellationToken,
    service_mode: bool,
) -> Result<()> {
    serve_internal(config_dir, shutdown, service_mode, false).await
}

async fn serve_internal(
    config_dir: PathBuf,
    shutdown: CancellationToken,
    service_mode: bool,
    adopt_registered_release: bool,
) -> Result<()> {
    crate::platform::validate_runner_host()?;
    crate::remote_access::recover(&config_dir)
        .context("cannot recover interrupted remote-access state before generation host startup")?;
    if adopt_registered_release {
        crate::windows_release::reconcile_registered_release(&config_dir)
    } else {
        crate::windows_release::reconcile(&config_dir)
    }
    .context("cannot reconcile packaged Developer capabilities before generation host startup")?;

    let runner = Arc::new(Runner::load(config_dir.clone())?);
    let resolver = crate::resource_resolver::Resolver::new(&config_dir);
    let startup = if adopt_registered_release {
        resolver.startup_registered_release("core.runner")?
    } else {
        resolver.startup("core.runner")?
    };
    let first = spawn_core(&config_dir, 1, &startup.path).await?;
    let host = Arc::new(GenerationHost {
        config_dir: config_dir.clone(),
        runner: Arc::clone(&runner),
        state: Mutex::new(HostState {
            active: first,
            candidate: None,
            draining: Vec::new(),
            affinities: HashMap::new(),
        }),
        next_generation: AtomicU64::new(2),
        shutdown: shutdown.clone(),
    });

    crate::server::start_baseline_components(Arc::clone(&runner));
    let listener = TcpListener::bind(runner.listen())
        .await
        .with_context(|| format!("cannot bind generation host {}", runner.listen()))?;
    crate::platform::notify_ready(std::env::var_os("NOTIFY_SOCKET").as_deref())
        .context("cannot notify service manager that generation host is ready")?;
    let _lifecycle =
        crate::agent_lifecycle::Host::start(Arc::clone(&runner), shutdown.clone(), service_mode)?;

    println!(
        "Runner generation host listening on http://{}",
        runner.listen()
    );
    accept(listener, Arc::clone(&host)).await?;
    host.stop_all().await;
    Ok(())
}

async fn accept(listener: TcpListener, host: Arc<GenerationHost>) -> Result<()> {
    let mut connections = tokio::task::JoinSet::new();
    loop {
        let accepted = tokio::select! {
            _ = host.shutdown.cancelled() => break,
            accepted = listener.accept() => Some(accepted.context("generation host listener failed")?),
            completed = connections.join_next(), if !connections.is_empty() => {
                if let Some(Err(error)) = completed {
                    eprintln!("generation host connection task failed: {error}");
                }
                None
            }
        };
        let Some((stream, _)) = accepted else {
            continue;
        };
        let host = Arc::clone(&host);
        connections.spawn(async move {
            let service = service_fn(move |request| {
                let host = Arc::clone(&host);
                async move { Ok::<_, Infallible>(route(host, request).await) }
            });
            if let Err(error) = server_http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .with_upgrades()
                .await
            {
                eprintln!("generation host loopback connection failed: {error}");
            }
        });
    }
    while let Some(completed) = connections.join_next().await {
        if let Err(error) = completed {
            eprintln!("generation host connection task failed during shutdown: {error}");
        }
    }
    Ok(())
}

async fn route(host: Arc<GenerationHost>, mut request: Request<Incoming>) -> Response<HostBody> {
    let path = request.uri().path().to_string();
    if path == MANAGEMENT_PATH {
        return management_route(host, request).await;
    }

    if let Some(origin) = request
        .headers()
        .get(ORIGIN)
        .and_then(|value| value.to_str().ok())
        && !host.runner.origin_allowed(Some(origin))
    {
        return local_json(
            StatusCode::FORBIDDEN,
            json!({"error":"Origin is not allowed"}),
        );
    }

    let may_accept_durable_work = request_may_accept_durable_work(request.headers());
    let generation = match host.select_generation(request.headers()) {
        Ok(generation) => generation,
        Err(message) => {
            return local_json(
                StatusCode::CONFLICT,
                json!({"error":format!("{message:#}")}),
            );
        }
    };
    if may_accept_durable_work {
        generation.accepted_work.store(true, Ordering::Release);
    }
    let mut guard = RequestGuard::new(&host, Arc::clone(&generation));

    request.headers_mut().remove(ORIGIN);
    for header in [
        GENERATION_TOKEN_HEADER,
        GENERATION_LEASE_HEADER,
        GENERATION_LEASE_RELEASE_HEADER,
        GENERATION_TASK_HEADER,
        GENERATION_TASK_RELEASE_HEADER,
        GENERATION_RESTART_HEADER,
    ] {
        request.headers_mut().remove(header);
    }
    request.headers_mut().insert(
        CONTRACT_HEADER,
        HeaderValue::from_str(&generation.contract).expect("generation contract digest is ASCII"),
    );

    let stream = match TcpStream::connect(&generation.endpoint).await {
        Ok(stream) => stream,
        Err(error) => {
            return local_json(
                StatusCode::BAD_GATEWAY,
                json!({"error":"generation core unavailable","message":error.to_string()}),
            );
        }
    };
    let (mut sender, connection) = match client_http1::handshake(TokioIo::new(stream)).await {
        Ok(pair) => pair,
        Err(error) => {
            return local_json(
                StatusCode::BAD_GATEWAY,
                json!({"error":"generation core handshake failed","message":error.to_string()}),
            );
        }
    };
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            eprintln!("generation core client connection failed: {error}");
        }
    });

    let response = match sender.send_request(request).await {
        Ok(response) => response,
        Err(error) => {
            return local_json(
                StatusCode::BAD_GATEWAY,
                json!({"error":"generation core request failed","message":error.to_string()}),
            );
        }
    };
    let (mut parts, body) = response.into_parts();

    let leases = take_header_values(&mut parts.headers, GENERATION_LEASE_HEADER);
    for lease in leases {
        host.record_affinity(lease, generation.id, AffinityKind::Lease);
    }
    let released_leases = take_header_values(&mut parts.headers, GENERATION_LEASE_RELEASE_HEADER);
    for lease in released_leases {
        host.release_affinity(&lease, generation.id, AffinityKind::Lease);
    }
    let tasks = take_header_values(&mut parts.headers, GENERATION_TASK_HEADER);
    for task in tasks {
        host.record_affinity(task, generation.id, AffinityKind::Task);
    }
    let released_tasks = take_header_values(&mut parts.headers, GENERATION_TASK_RELEASE_HEADER);
    for task in released_tasks {
        host.release_affinity(&task, generation.id, AffinityKind::Task);
    }
    guard.restart_after_response = parts.headers.remove(GENERATION_RESTART_HEADER).is_some();

    if path == "/version" {
        parts.headers.insert(
            "x-developer-generation",
            HeaderValue::from_str(&generation.id.to_string()).expect("generation is numeric"),
        );
        parts.headers.insert(
            "x-developer-build-sha256",
            HeaderValue::from_str(&generation.sha256).expect("SHA-256 is ASCII"),
        );
        parts
            .headers
            .insert(HOST_HEADER, HeaderValue::from_static("1"));
    }

    let tracked = TrackedIncoming {
        inner: body,
        _guard: guard,
    };
    let body = tracked
        .map_err(|error| -> BoxError { Box::new(error) })
        .boxed_unsync();
    Response::from_parts(parts, body)
}

async fn management_route(
    host: Arc<GenerationHost>,
    request: Request<Incoming>,
) -> Response<HostBody> {
    if request.method() != Method::POST {
        return local_json(
            StatusCode::METHOD_NOT_ALLOWED,
            json!({"error":"POST required"}),
        );
    }
    let supplied = request
        .headers()
        .get(GENERATION_TOKEN_HEADER)
        .and_then(|value| value.to_str().ok());
    let expected = match crate::agent_lifecycle::generation_control_token(&host.config_dir) {
        Ok(token) => token,
        Err(error) => {
            return local_json(
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"error":"generation control token unavailable","message":error.to_string()}),
            );
        }
    };
    if !supplied
        .is_some_and(|value| crate::agent_lifecycle::generation_token_matches(&expected, value))
    {
        return local_json(
            StatusCode::FORBIDDEN,
            json!({"error":"generation control authentication failed"}),
        );
    }

    let bytes = match request.into_body().collect().await {
        Ok(body) => body.to_bytes(),
        Err(error) => {
            return local_json(
                StatusCode::BAD_REQUEST,
                json!({"error":"cannot read generation request","message":error.to_string()}),
            );
        }
    };
    let command: ManagementRequest = match serde_json::from_slice(&bytes) {
        Ok(command) => command,
        Err(error) => {
            return local_json(
                StatusCode::BAD_REQUEST,
                json!({"error":"invalid generation request","message":error.to_string()}),
            );
        }
    };

    match host.manage(command).await {
        Ok(value) => local_json(StatusCode::OK, value),
        Err(error) => local_json(
            StatusCode::CONFLICT,
            json!({"error":"generation operation refused","message":format!("{error:#}")}),
        ),
    }
}

impl GenerationHost {
    fn select_generation(&self, headers: &hyper::HeaderMap) -> Result<Arc<CoreGeneration>> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if let Some(generation) = select_affinity_generation_id(headers, &state.affinities)? {
            return generation_by_id(&state, generation)
                .context("selected affinity generation is unavailable");
        }

        let requested_contract = header_text(headers, CONTRACT_HEADER);
        if requested_contract.is_none() {
            return Ok(Arc::clone(&state.active));
        }

        let draining = state
            .draining
            .iter()
            .map(|generation| (generation.id, generation.contract.as_str()))
            .collect::<Vec<_>>();
        let generation = select_contract_generation_id(
            (state.active.id, state.active.contract.as_str()),
            state
                .candidate
                .as_ref()
                .map(|candidate| (candidate.id, candidate.contract.as_str())),
            &draining,
            requested_contract,
        )?;
        generation_by_id(&state, generation).context("selected contract generation is unavailable")
    }

    fn record_affinity(&self, handle: String, generation: u64, kind: AffinityKind) {
        let lease_count = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state
                .affinities
                .insert(handle, Affinity { generation, kind });
            state
                .affinities
                .values()
                .filter(|affinity| affinity.kind == AffinityKind::Lease)
                .count()
        };
        self.runner.set_external_lease_count(lease_count);
    }

    fn release_affinity(&self, handle: &str, generation: u64, kind: AffinityKind) {
        let lease_count =
            {
                let mut state = self
                    .state
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                if state.affinities.get(handle).is_some_and(|affinity| {
                    affinity.generation == generation && affinity.kind == kind
                }) {
                    state.affinities.remove(handle);
                }
                state
                    .affinities
                    .values()
                    .filter(|affinity| affinity.kind == AffinityKind::Lease)
                    .count()
            };
        self.runner.set_external_lease_count(lease_count);
    }

    async fn manage(self: &Arc<Self>, command: ManagementRequest) -> Result<Value> {
        match command.action.as_str() {
            "status" => Ok(serde_json::to_value(self.status())?),
            "prepare" => {
                let candidate = command.candidate.context("prepare requires candidate")?;
                self.prepare(candidate).await?;
                Ok(serde_json::to_value(self.status())?)
            }
            "commit" => {
                self.commit().await?;
                Ok(serde_json::to_value(self.status())?)
            }
            "abort" => {
                self.abort().await?;
                Ok(serde_json::to_value(self.status())?)
            }
            "rollback" => {
                self.rollback().await?;
                Ok(serde_json::to_value(self.status())?)
            }
            "restart" => {
                self.restart_from_startup().await?;
                Ok(serde_json::to_value(self.status())?)
            }
            "shutdown" => {
                self.shutdown.cancel();
                Ok(json!({"state":"shutting_down"}))
            }
            other => bail!("unknown generation action {other:?}"),
        }
    }

    fn status(&self) -> ManagementStatus {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ManagementStatus {
            contract_prepare_mode: "private_identity",
            active_generation: state.active.id,
            active_release: state.active.release.clone(),
            active_executable: state.active.executable.display().to_string(),
            candidate_generation: state.candidate.as_ref().map(|generation| generation.id),
            candidate_release: state
                .candidate
                .as_ref()
                .map(|generation| generation.release.clone()),
            candidate_executable: state
                .candidate
                .as_ref()
                .map(|generation| generation.executable.display().to_string()),
            draining_generations: state
                .draining
                .iter()
                .map(|generation| generation.id)
                .collect(),
            lease_affinities: state
                .affinities
                .values()
                .filter(|affinity| affinity.kind == AffinityKind::Lease)
                .count(),
            task_affinities: state
                .affinities
                .values()
                .filter(|affinity| affinity.kind == AffinityKind::Task)
                .count(),
        }
    }

    async fn prepare(&self, executable: PathBuf) -> Result<()> {
        {
            let state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.candidate.is_some() {
                bail!("a candidate generation is already prepared");
            }
        }
        let id = self.next_generation.fetch_add(1, Ordering::AcqRel);
        let candidate = spawn_core(&self.config_dir, id, &executable).await?;
        if let Err(error) = verify_candidate_identity(&candidate).await {
            stop_core(candidate).await;
            return Err(error);
        }
        let concurrent = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.candidate.is_some() {
                true
            } else {
                state.candidate = Some(Arc::clone(&candidate));
                false
            }
        };
        if concurrent {
            stop_core(candidate).await;
            bail!("a candidate generation was prepared concurrently");
        }
        Ok(())
    }

    async fn commit(self: &Arc<Self>) -> Result<()> {
        let candidate = {
            let state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state
                .candidate
                .as_ref()
                .cloned()
                .context("no candidate generation is prepared")?
        };
        let startup = crate::resource_resolver::Resolver::new(&self.config_dir)
            .startup_for_release("core.runner", &candidate.release)
            .context("candidate startup authority is not valid")?;
        let startup_path = std::fs::canonicalize(&startup.path)
            .with_context(|| format!("cannot canonicalize {}", startup.path.display()))?;
        if startup_path != candidate.executable {
            bail!(
                "startup authority points to {} instead of prepared candidate {}",
                startup_path.display(),
                candidate.executable.display()
            );
        }
        let digest = crate::resource_resolver::sha256_file(&startup_path)?;
        if digest != candidate.sha256 {
            bail!("prepared candidate integrity no longer matches startup authority");
        }
        if startup.version.as_deref() != Some(candidate.release.as_str()) {
            bail!("prepared candidate version no longer matches startup authority");
        }
        verify_candidate_contract(&self.config_dir, &candidate).await?;

        {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let prepared = state
                .candidate
                .take()
                .context("candidate disappeared during commit")?;
            if prepared.id != candidate.id {
                bail!("candidate changed during commit");
            }
            candidate.accepted_work.store(false, Ordering::Release);
            let old = std::mem::replace(&mut state.active, candidate);
            state.draining.push(old);
        }
        self.try_drain().await;
        Ok(())
    }

    async fn abort(&self) -> Result<()> {
        let candidate = {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .candidate
                .take()
        };
        if let Some(candidate) = candidate {
            stop_core(candidate).await;
        }
        Ok(())
    }

    async fn rollback(self: &Arc<Self>) -> Result<()> {
        let prior = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .draining
            .last()
            .cloned()
            .context("no prior generation is available for rollback")?;
        verify_candidate_contract(&self.config_dir, &prior).await?;
        let failed = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.active.accepted_work.load(Ordering::Acquire) {
                bail!(
                    "rollback refused after the candidate generation accepted work; preserve both generations for explicit recovery"
                );
            }
            if state
                .affinities
                .values()
                .any(|affinity| affinity.generation == state.active.id)
            {
                bail!("rollback refused because candidate affinities exist");
            }
            if state.draining.last().map(|old| old.id) != Some(prior.id) {
                bail!("rollback generation changed during readiness validation");
            }
            let old = state.draining.pop().expect("validated rollback generation");
            std::mem::replace(&mut state.active, old)
        };
        stop_core(failed).await;
        Ok(())
    }

    async fn restart_from_startup(self: &Arc<Self>) -> Result<()> {
        let startup =
            crate::resource_resolver::Resolver::new(&self.config_dir).startup("core.runner")?;
        self.prepare(startup.path).await?;
        if let Err(error) = self.commit().await {
            let _ = self.abort().await;
            return Err(error);
        }
        Ok(())
    }

    async fn try_drain(self: &Arc<Self>) {
        if global_running_jobs(&self.config_dir) != 0 {
            return;
        }
        let drained = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let affinity_generations = state
                .affinities
                .values()
                .map(|affinity| affinity.generation)
                .collect::<HashSet<_>>();
            let mut drained = Vec::new();
            state.draining.retain(|generation| {
                let ready = generation_ready_to_drain(
                    generation.id,
                    generation.active_requests.load(Ordering::Acquire),
                    &affinity_generations,
                );
                if ready {
                    drained.push(Arc::clone(generation));
                    false
                } else {
                    true
                }
            });
            drained
        };
        for generation in drained {
            tokio::spawn(stop_core(generation));
        }
    }

    async fn stop_all(&self) {
        let generations = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut generations = vec![Arc::clone(&state.active)];
            if let Some(candidate) = state.candidate.take() {
                generations.push(candidate);
            }
            generations.append(&mut state.draining);
            generations
        };
        for generation in generations {
            stop_core(generation).await;
        }
    }
}

fn request_may_accept_durable_work(headers: &hyper::HeaderMap) -> bool {
    if header_text(headers, HEADER_MCP_METHOD) != Some("tools/call") {
        return false;
    }
    !matches!(
        header_text(headers, HEADER_MCP_NAME),
        Some("capabilities" | "open_repository" | "query_history")
    )
}

fn select_generation_id(
    active_generation: u64,
    headers: &hyper::HeaderMap,
    affinities: &HashMap<String, Affinity>,
) -> Result<u64> {
    Ok(select_affinity_generation_id(headers, affinities)?.unwrap_or(active_generation))
}

fn select_affinity_generation_id(
    headers: &hyper::HeaderMap,
    affinities: &HashMap<String, Affinity>,
) -> Result<Option<u64>> {
    if let Some(lease) = header_text(headers, HEADER_MCP_PARAM_LEASE) {
        return affinities
            .get(lease)
            .filter(|affinity| affinity.kind == AffinityKind::Lease)
            .map(|affinity| Some(affinity.generation))
            .context("lease affinity is not live in this generation host");
    }

    let method = header_text(headers, HEADER_MCP_METHOD);
    if matches!(method, Some("tasks/get" | "tasks/update" | "tasks/cancel"))
        && let Some(task) = header_text(headers, HEADER_MCP_NAME)
    {
        return affinities
            .get(task)
            .filter(|affinity| affinity.kind == AffinityKind::Task)
            .map(|affinity| Some(affinity.generation))
            .context("task affinity is not live in this generation host");
    }

    if method == Some("subscriptions/listen")
        && let Some(raw) = header_text(headers, TASK_IDS_HEADER)
    {
        let task_ids: Vec<String> =
            serde_json::from_str(raw).context("Mcp-Param-Task-Ids is invalid")?;
        let mut generations = HashSet::new();
        for task_id in task_ids {
            let affinity = affinities
                .get(&task_id)
                .filter(|affinity| affinity.kind == AffinityKind::Task)
                .context("subscription includes an unknown task affinity")?;
            generations.insert(affinity.generation);
        }
        if generations.len() != 1 {
            bail!("subscription task affinities span multiple core generations");
        }
        return generations
            .into_iter()
            .next()
            .map(Some)
            .context("subscription task affinity list is empty");
    }

    Ok(None)
}

fn select_contract_generation_id(
    active: (u64, &str),
    candidate: Option<(u64, &str)>,
    draining: &[(u64, &str)],
    requested_contract: Option<&str>,
) -> Result<u64> {
    let Some(requested_contract) = requested_contract else {
        return Ok(active.0);
    };
    if active.1 == requested_contract {
        return Ok(active.0);
    }
    if let Some((generation, contract)) = candidate
        && contract == requested_contract
    {
        return Ok(generation);
    }
    if let Some((generation, _)) = draining
        .iter()
        .rev()
        .find(|(_, contract)| *contract == requested_contract)
    {
        return Ok(*generation);
    }
    bail!(
        "ContractGenerationMismatch: no live generation matches requested contract {requested_contract}"
    )
}

fn generation_ready_to_drain(
    generation: u64,
    active_requests: usize,
    affinity_generations: &HashSet<u64>,
) -> bool {
    active_requests == 0 && !affinity_generations.contains(&generation)
}

fn generation_by_id(state: &HostState, id: u64) -> Option<Arc<CoreGeneration>> {
    if state.active.id == id {
        return Some(Arc::clone(&state.active));
    }
    if let Some(candidate) = &state.candidate
        && candidate.id == id
    {
        return Some(Arc::clone(candidate));
    }
    state
        .draining
        .iter()
        .find(|generation| generation.id == id)
        .cloned()
}

fn global_running_jobs(config_dir: &Path) -> usize {
    let config =
        crate::core::runtime_config::RuntimeConfig::load_or_default(config_dir).unwrap_or_default();
    config
        .projects
        .values()
        .filter_map(|project| std::fs::canonicalize(&project.repository).ok())
        .map(|repository| {
            crate::host_job::running_jobs(config_dir, &repository)
                .map(|jobs| jobs.len())
                .unwrap_or(0)
        })
        .sum()
}

async fn spawn_core(config_dir: &Path, id: u64, executable: &Path) -> Result<Arc<CoreGeneration>> {
    let executable = std::fs::canonicalize(executable).with_context(|| {
        format!(
            "cannot canonicalize generation core {}",
            executable.display()
        )
    })?;
    if !executable.is_file() {
        bail!("generation core is not a file: {}", executable.display());
    }
    let sha256 = crate::resource_resolver::sha256_file(&executable)?;
    let endpoint = reserve_loopback_endpoint()?;
    let token = format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let mut command = Command::new(&executable);
    command
        .arg("serve-core")
        .arg("--config-dir")
        .arg(config_dir)
        .arg("--listen")
        .arg(&endpoint)
        .env("DEVELOPER_GENERATION_TOKEN", &token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = crate::platform::spawn_owned_child(&mut command)
        .with_context(|| format!("cannot start generation core {}", executable.display()))?;
    let core = Arc::new(CoreGeneration {
        id,
        executable,
        sha256,
        release: String::new(),
        contract: String::new(),
        endpoint,
        token,
        child: Mutex::new(child),
        active_requests: AtomicUsize::new(0),
        accepted_work: AtomicBool::new(false),
    });
    let version = match wait_ready(&core).await {
        Ok(version) => version,
        Err(error) => {
            let _ = core
                .child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .terminate_tree();
            return Err(error);
        }
    };
    let core = Arc::try_unwrap(core)
        .map_err(|_| anyhow::anyhow!("generation core leaked during startup"))?;
    Ok(Arc::new(CoreGeneration {
        release: version.release_version,
        contract: version.contract_sha256,
        ..core
    }))
}

fn reserve_loopback_endpoint() -> Result<String> {
    let listener = StdTcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .context("cannot reserve private generation loopback endpoint")?;
    Ok(listener.local_addr()?.to_string())
}

async fn wait_ready(core: &CoreGeneration) -> Result<VersionPayload> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .context("cannot create generation readiness client")?;
    let url = format!("http://{}/version", core.endpoint);
    let mut last = "not ready".to_string();
    for _ in 0..READY_ATTEMPTS {
        {
            let mut child = core
                .child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(status) = child.try_wait()? {
                bail!("generation core exited before readiness: {status}");
            }
        }
        match client.get(&url).send().await {
            Ok(response) if response.status().is_success() => {
                return response
                    .json::<VersionPayload>()
                    .await
                    .context("generation /version response is invalid");
            }
            Ok(response) => last = format!("HTTP {}", response.status()),
            Err(error) => last = error.to_string(),
        }
        tokio::time::sleep(READY_DELAY).await;
    }
    bail!("generation core did not become ready: {last}")
}

async fn verify_candidate_identity(core: &CoreGeneration) -> Result<VersionPayload> {
    let version = wait_ready(core).await?;
    if version.release_version != core.release || version.contract_sha256 != core.contract {
        bail!("ContractGenerationMismatch: prepared candidate identity changed");
    }
    Ok(version)
}

async fn verify_candidate_contract(config_dir: &Path, core: &CoreGeneration) -> Result<()> {
    let version = verify_candidate_identity(core).await?;
    crate::observability::verify_contract_generation(
        config_dir,
        &version.release_version,
        &version.contract_sha256,
        &version.mcp_revision,
    )
    .await
}

async fn stop_core(core: Arc<CoreGeneration>) {
    let client = reqwest::Client::new();
    let url = format!("http://{}{}", core.endpoint, CORE_SHUTDOWN_PATH);
    let _ = client
        .post(url)
        .header(GENERATION_TOKEN_HEADER, &core.token)
        .send()
        .await;
    for _ in 0..CORE_STOP_ATTEMPTS {
        let exited = {
            let mut child = core
                .child
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            matches!(child.try_wait(), Ok(Some(_)))
        };
        if exited {
            return;
        }
        tokio::time::sleep(CORE_STOP_DELAY).await;
    }
    eprintln!(
        "generation core {} did not stop gracefully; terminating its exact owned process tree",
        core.id
    );
    let _ = core
        .child
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .terminate_tree();
}

fn take_header_values(headers: &mut hyper::HeaderMap, name: &'static str) -> Vec<String> {
    let values = headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect::<Vec<_>>();
    headers.remove(name);
    values
}

fn header_text<'a>(headers: &'a hyper::HeaderMap, name: &'static str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn local_json(status: StatusCode, value: Value) -> Response<HostBody> {
    let bytes = Bytes::from(serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec()));
    let body = Full::new(bytes)
        .map_err(|never: Infallible| -> BoxError { match never {} })
        .boxed_unsync();
    Response::builder()
        .status(status)
        .header(hyper::header::CONTENT_TYPE, "application/json")
        .body(body)
        .expect("static generation host response is valid")
}

async fn management_call(
    config_dir: &Path,
    action: &str,
    candidate: Option<&Path>,
) -> Result<Value> {
    let install = crate::observability::install(config_dir)?;
    let token = crate::agent_lifecycle::generation_control_token(config_dir)?;
    let client = reqwest::Client::new();
    let mut body = json!({"action":action});
    if let Some(candidate) = candidate {
        body["candidate"] = Value::String(candidate.display().to_string());
    }
    let response = client
        .post(format!("http://{}{}", install.listen, MANAGEMENT_PATH))
        .header(GENERATION_TOKEN_HEADER, token)
        .json(&body)
        .send()
        .await
        .context("cannot reach Developer generation host")?;
    let status = response.status();
    let value = response
        .json::<Value>()
        .await
        .context("generation host response is invalid")?;
    if !status.is_success() {
        bail!("generation host returned {status}: {value}");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn management_cli_requires_candidate_only_for_prepare() {
        let parsed = parse_management_args(&[
            "--config-dir".into(),
            "C:\\Developer".into(),
            "status".into(),
        ])
        .unwrap();
        assert_eq!(parsed.1, "status");
        assert!(parsed.2.is_none());

        assert!(
            parse_management_args(&[
                "--config-dir".into(),
                "C:\\Developer".into(),
                "prepare".into(),
            ])
            .is_err()
        );
    }

    #[test]
    fn affinity_routing_keeps_old_handles_and_sends_new_work_to_active_generation() {
        let mut affinities = HashMap::new();
        affinities.insert(
            "fixture-user:11111111-1111-4111-8111-111111111111".into(),
            Affinity {
                generation: 1,
                kind: AffinityKind::Lease,
            },
        );
        affinities.insert(
            "runner:arsha:bridge:task-old".into(),
            Affinity {
                generation: 1,
                kind: AffinityKind::Task,
            },
        );

        let mut lease_headers = hyper::HeaderMap::new();
        lease_headers.insert(
            HEADER_MCP_PARAM_LEASE,
            HeaderValue::from_static("fixture-user:11111111-1111-4111-8111-111111111111"),
        );
        assert_eq!(
            select_generation_id(2, &lease_headers, &affinities).unwrap(),
            1
        );

        let mut task_headers = hyper::HeaderMap::new();
        task_headers.insert(HEADER_MCP_METHOD, HeaderValue::from_static("tasks/get"));
        task_headers.insert(
            HEADER_MCP_NAME,
            HeaderValue::from_static("runner:arsha:bridge:task-old"),
        );
        assert_eq!(
            select_generation_id(2, &task_headers, &affinities).unwrap(),
            1
        );

        let mut new_work = hyper::HeaderMap::new();
        new_work.insert(HEADER_MCP_METHOD, HeaderValue::from_static("tools/call"));
        new_work.insert(HEADER_MCP_NAME, HeaderValue::from_static("open_repository"));
        assert_eq!(select_generation_id(2, &new_work, &affinities).unwrap(), 2);
    }

    #[test]
    fn contract_routing_bridges_active_candidate_and_draining_generations() {
        assert_eq!(
            select_contract_generation_id(
                (2, "contract-old"),
                Some((3, "contract-new")),
                &[(1, "contract-older")],
                Some("contract-old"),
            )
            .unwrap(),
            2
        );
        assert_eq!(
            select_contract_generation_id(
                (2, "contract-old"),
                Some((3, "contract-new")),
                &[(1, "contract-older")],
                Some("contract-new"),
            )
            .unwrap(),
            3
        );
        assert_eq!(
            select_contract_generation_id(
                (3, "contract-new"),
                None,
                &[(1, "contract-older"), (2, "contract-old")],
                Some("contract-old"),
            )
            .unwrap(),
            2
        );
        let error = select_contract_generation_id(
            (3, "contract-new"),
            None,
            &[(2, "contract-old")],
            Some("contract-missing"),
        )
        .unwrap_err();
        assert!(format!("{error:#}").contains("ContractGenerationMismatch"));
    }

    #[test]
    fn subscription_affinity_rejects_cross_generation_tasks() {
        let mut affinities = HashMap::new();
        affinities.insert(
            "runner:arsha:bridge:one".into(),
            Affinity {
                generation: 1,
                kind: AffinityKind::Task,
            },
        );
        affinities.insert(
            "runner:arsha:bridge:two".into(),
            Affinity {
                generation: 2,
                kind: AffinityKind::Task,
            },
        );

        let mut headers = hyper::HeaderMap::new();
        headers.insert(
            HEADER_MCP_METHOD,
            HeaderValue::from_static("subscriptions/listen"),
        );
        headers.insert(
            TASK_IDS_HEADER,
            HeaderValue::from_static("[\"runner:arsha:bridge:one\",\"runner:arsha:bridge:two\"]"),
        );
        let error = select_generation_id(2, &headers, &affinities).unwrap_err();
        assert!(
            format!("{error:#}").contains("span multiple core generations"),
            "{error:#}"
        );
    }

    #[test]
    fn draining_generation_waits_for_requests_and_affinities() {
        let mut affinity_generations = HashSet::from([1_u64]);
        assert!(!generation_ready_to_drain(1, 0, &affinity_generations));

        affinity_generations.clear();
        assert!(!generation_ready_to_drain(1, 1, &affinity_generations));
        assert!(generation_ready_to_drain(1, 0, &affinity_generations));
    }

    #[test]
    fn rollback_lockout_ignores_read_only_protocol_and_open_calls() {
        let mut headers = hyper::HeaderMap::new();
        headers.insert(HEADER_MCP_METHOD, HeaderValue::from_static("tools/list"));
        assert!(!request_may_accept_durable_work(&headers));

        headers.insert(HEADER_MCP_METHOD, HeaderValue::from_static("tools/call"));
        headers.insert(HEADER_MCP_NAME, HeaderValue::from_static("open_repository"));
        assert!(!request_may_accept_durable_work(&headers));

        headers.insert(HEADER_MCP_NAME, HeaderValue::from_static("query_history"));
        assert!(!request_may_accept_durable_work(&headers));

        headers.insert(HEADER_MCP_NAME, HeaderValue::from_static("invoke"));
        assert!(request_may_accept_durable_work(&headers));
    }
}
