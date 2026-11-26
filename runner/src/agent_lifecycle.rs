//! Native Windows Agent lifecycle control.
//!
//! The Windows Agent remains the repository runtime owner. This module adds only the host
//! lifecycle boundary around it: authenticated local IPC, an Agent-owned native cloudflared
//! child, explicit Tunnel reconnect, Desktop-supervised restart, and an optional Service Control
//! Manager host. Repository leases and durable managed-execution
//! state remain owned by their existing modules.

#[cfg(any(windows, test))]
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

#[cfg(windows)]
use anyhow::Context;
#[cfg(any(windows, test))]
use anyhow::{Result, bail};
#[cfg(any(windows, test))]
use serde::{Deserialize, Serialize};

#[cfg(windows)]
const CONTROL_TOKEN_FILE: &str = "agent-control.dpapi";
#[cfg(windows)]
const CONTROL_FRAME_LIMIT: usize = 16 * 1024;

#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ControlAction {
    Status,
    ReconnectTunnel,
    RestartAgent,
    NetworkStatus,
    NetworkApply,
    NetworkTest,
    ConnectionHealth,
    CloudflareProfiles,
    CloudflareProfileActivate,
    ReconcileRemoteRelease,
    RemoteAccessApply,
}

#[cfg(any(windows, test))]
impl ControlAction {
    #[cfg(windows)]
    fn name(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::ReconnectTunnel => "reconnect_tunnel",
            Self::RestartAgent => "restart_agent",
            Self::NetworkStatus => "network_status",
            Self::NetworkApply => "network_apply",
            Self::NetworkTest => "network_test",
            Self::ConnectionHealth => "connection_health",
            Self::CloudflareProfiles => "cloudflare_profiles",
            Self::CloudflareProfileActivate => "cloudflare_profile_activate",
            Self::ReconcileRemoteRelease => "reconcile_remote_release",
            Self::RemoteAccessApply => "remote_access_apply",
        }
    }
}

#[cfg(windows)]
#[derive(Debug, Serialize, Deserialize)]
struct ControlRequest {
    token: String,
    action: ControlAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    network: Option<crate::network::NetworkMutation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    remote: Option<crate::remote_access::RemoteAccessMutation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile_id: Option<String>,
}

#[cfg(windows)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum TunnelState {
    Running,
    Discovering,
    Stopped,
    Failed,
    NotConfigured,
}

#[cfg(windows)]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct TunnelSnapshot {
    state: TunnelState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

#[cfg(windows)]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AgentSnapshot {
    state: String,
    pid: u32,
    release_version: String,
    lease_count: usize,
    running_jobs: usize,
    service_mode: bool,
    tunnel: TunnelSnapshot,
}

#[cfg(windows)]
#[derive(Debug, Default, Serialize, Deserialize)]
struct ControlResponse {
    ok: bool,
    action: String,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<AgentSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network: Option<crate::network::NetworkSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network_test: Option<crate::network::NetworkTestResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    connection_health: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cloudflare_profiles: Option<crate::remote_access::CloudflareProfilesSnapshot>,
}

#[cfg(any(windows, test))]
fn connection_health_ready(health: &serde_json::Value, runner: &str) -> bool {
    health.get("runner").and_then(serde_json::Value::as_str) == Some(runner)
        && health
            .get("remote_configured")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        && health.get("state").and_then(serde_json::Value::as_str) == Some("online")
        && [
            "agent", "runner", "edge", "tunnel", "auth", "mcp", "network",
        ]
        .iter()
        .all(|layer| {
            health
                .pointer(&format!("/layers/{layer}/state"))
                .and_then(serde_json::Value::as_str)
                == Some("ready")
        })
}

#[cfg(any(windows, test))]
const REMOTE_ACTIVATION_HEALTH_ATTEMPTS: usize = 6;
#[cfg(any(windows, test))]
const REMOTE_ACTIVATION_HEALTH_PROBE_TIMEOUT_SECS: u64 = 8;
#[cfg(any(windows, test))]
const REMOTE_ACTIVATION_HEALTH_RETRY_DELAY_SECS: u64 = 2;

#[cfg(windows)]
async fn wait_for_stable_public_health(config_dir: &Path, runner: &str) -> Result<()> {
    let mut last = "public health has not been observed yet".to_string();
    for attempt in 1..=REMOTE_ACTIVATION_HEALTH_ATTEMPTS {
        match tokio::time::timeout(
            std::time::Duration::from_secs(REMOTE_ACTIVATION_HEALTH_PROBE_TIMEOUT_SECS),
            crate::observability::owner_connection_health(config_dir, runner),
        )
        .await
        {
            Ok(Ok(health)) if connection_health_ready(&health, runner) => return Ok(()),
            Ok(Ok(health)) => {
                let state = health
                    .get("state")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown");
                last = format!("public health reported state {state}");
            }
            Ok(Err(error)) => {
                last = format!("public health probe failed: {error:#}");
            }
            Err(_) => {
                last =
                    "public health probe timed out while provider changes were converging".into();
            }
        }

        if attempt < REMOTE_ACTIVATION_HEALTH_ATTEMPTS {
            tokio::time::sleep(std::time::Duration::from_secs(
                REMOTE_ACTIVATION_HEALTH_RETRY_DELAY_SECS,
            ))
            .await;
        }
    }

    bail!(
        "stable Developer public path did not reach the required online/ready state after bounded provider convergence: {last}"
    )
}

#[cfg(any(windows, test))]
fn token_matches(expected: &str, actual: &str) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    expected
        .as_bytes()
        .iter()
        .zip(actual.as_bytes())
        .fold(0u8, |different, (left, right)| different | (left ^ right))
        == 0
}

#[cfg(windows)]
mod windows {
    use super::*;

    use std::ffi::{OsStr, c_void};
    use std::fs;
    use std::io::{self, Read as _, Seek as _, Write as _};
    use std::os::windows::ffi::OsStrExt;
    use std::process::{Command as StdCommand, Stdio};
    use std::ptr;
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
    use tokio_util::sync::CancellationToken;
    use windows_sys::Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP,
        SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_START_PENDING,
        SERVICE_STATUS, SERVICE_STATUS_HANDLE, SERVICE_STOP_PENDING, SERVICE_STOPPED,
        SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS, SetServiceStatus,
        StartServiceCtrlDispatcherW,
    };

    use crate::contract::RELEASE_VERSION;
    use crate::server::Runner;

    const PIPE_PREFIX: &str = r"\\.\pipe\OpenAI.Developer.Agent.";
    const WINDOWS_CONTROL: &str = "windows-control";
    const WINDOWS_SERVICE: &str = "windows-service";
    const WINDOWS_NETWORK: &str = "windows-network";
    const CONFIG_DIR: &str = "--config-dir";

    fn wide(value: &OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn control_token_path(config_dir: &Path) -> PathBuf {
        config_dir.join(CONTROL_TOKEN_FILE)
    }

    pub(super) fn load_or_create_control_token(config_dir: &Path) -> Result<String> {
        let path = control_token_path(config_dir);
        match fs::read(&path) {
            Ok(protected) => {
                let plaintext = crate::platform::unprotect_secret(&protected)
                    .context("cannot decrypt Developer Agent control token")?;
                let token = String::from_utf8(plaintext)
                    .context("Developer Agent control token is not valid UTF-8")?;
                if token.len() < 32 {
                    bail!("Developer Agent control token is invalid");
                }
                return Ok(token);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        }

        fs::create_dir_all(config_dir)?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let protected = crate::platform::protect_secret(token.as_bytes())
            .context("cannot protect Developer Agent control token")?;
        let temporary = config_dir.join(format!(
            ".{CONTROL_TOKEN_FILE}.{}.tmp",
            uuid::Uuid::new_v4().simple()
        ));
        fs::write(&temporary, protected)
            .with_context(|| format!("cannot write {}", temporary.display()))?;
        crate::platform::replace_file(&temporary, &path)
            .with_context(|| format!("cannot install {}", path.display()))?;
        Ok(token)
    }

    fn pipe_name(slug: &str) -> Result<String> {
        if !crate::lease::is_slug(slug) {
            bail!("invalid Runner slug for Developer Agent IPC");
        }
        Ok(format!("{PIPE_PREFIX}{slug}"))
    }

    const CLOUDFLARE_DOH: &str = "https://1.1.1.1/dns-query";
    const DOH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

    #[derive(Debug)]
    struct DohTransportFailure(String);

    impl std::fmt::Display for DohTransportFailure {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str(&self.0)
        }
    }

    impl std::error::Error for DohTransportFailure {}

    enum EdgeDohClient<'a> {
        Http(&'a reqwest::Client),
        BundledNode(&'a Path),
    }

    // Direct and Manual use live explicit edges so cloudflared does not fall
    // back to native SRV/DoT discovery. System retains native discovery.
    async fn discover_explicit_edges(
        config_dir: &Path,
        mode: crate::network::NetworkMode,
        endpoint: &str,
    ) -> Result<Vec<String>> {
        if mode == crate::network::NetworkMode::System {
            return Ok(Vec::new());
        }
        let client = crate::network::client_builder(config_dir)
            .and_then(|mut builder| {
                // Direct HTTPS to this resolver can negotiate HTTP/2 but stall
                // on the subsequent address queries. This only selects the DoH
                // HTTP version; the connector still uses the owner's protocol.
                if mode == crate::network::NetworkMode::Direct {
                    builder = builder.http1_only();
                }
                Ok(builder
                    .timeout(DOH_TIMEOUT)
                    .redirect(reqwest::redirect::Policy::none())
                    .build()?)
            })
            .map_err(|_| anyhow::anyhow!("cannot initialize the DoH HTTP client"))?;
        let result = resolve_edge_addresses(EdgeDohClient::Http(&client), endpoint).await;
        if mode == crate::network::NetworkMode::Direct
            && endpoint == CLOUDFLARE_DOH
            && result
                .as_ref()
                .is_err_and(|error| error.is::<DohTransportFailure>())
            && let Some(node) = crate::resource_resolver::Resolver::new(config_dir).component(
                "component.node-runtime.node",
                "node-runtime",
                None,
                "node",
            )
        {
            // Some direct paths reset the Rust TLS handshake. Use the
            // already-installed runtime's HTTPS client for the same queries.
            return resolve_edge_addresses(EdgeDohClient::BundledNode(&node.path), endpoint).await;
        }
        result
    }

    async fn query_bundled_doh(node: &Path, name: &str, kind: &str) -> Result<serde_json::Value> {
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

        let mut command = tokio::process::Command::new(node);
        command
            .creation_flags(CREATE_NO_WINDOW)
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .args([
                "-e",
                include_str!("tunnel_doh.cjs"),
                "--",
                CLOUDFLARE_DOH,
                name,
                kind,
            ])
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_USE_ENV_PROXY")
            .env_remove("NODE_TLS_REJECT_UNAUTHORIZED");
        let output = tokio::time::timeout(DOH_TIMEOUT, command.output())
            .await
            .with_context(|| format!("{kind} DoH request via the bundled runtime timed out"))?
            .map_err(|_| anyhow::anyhow!("could not start the bundled runtime for {kind} DoH"))?;
        if !output.status.success() {
            let status = std::str::from_utf8(&output.stderr)
                .ok()
                .and_then(|value| value.trim().parse::<u16>().ok());
            match status {
                Some(status) => bail!("{kind} DoH via the bundled runtime returned HTTP {status}"),
                None => bail!("{kind} DoH connection via the bundled runtime failed"),
            }
        }
        serde_json::from_slice(&output.stdout)
            .with_context(|| format!("{kind} DoH response via the bundled runtime is invalid JSON"))
    }

    async fn resolve_edge_addresses(
        client: EdgeDohClient<'_>,
        endpoint: &str,
    ) -> Result<Vec<String>> {
        async fn query(
            client: &EdgeDohClient<'_>,
            endpoint: &str,
            name: &str,
            kind: &str,
            record_type: u64,
        ) -> Result<Vec<String>> {
            let safe_error = |error: reqwest::Error| {
                if let Some(status) = error.status() {
                    anyhow::anyhow!("{kind} DoH returned HTTP {status}")
                } else if error.is_timeout() {
                    anyhow::Error::new(DohTransportFailure(format!("{kind} DoH request timed out")))
                } else if error.is_connect() {
                    anyhow::Error::new(DohTransportFailure(format!("{kind} DoH connection failed")))
                } else if error.is_decode() {
                    anyhow::anyhow!("{kind} DoH response is invalid JSON")
                } else {
                    anyhow::anyhow!("{kind} DoH request failed")
                }
            };
            let value = match client {
                EdgeDohClient::Http(client) => client
                    .get(endpoint)
                    .header("accept", "application/dns-json")
                    .query(&[("name", name), ("type", kind)])
                    .send()
                    .await
                    .and_then(reqwest::Response::error_for_status)
                    .map_err(safe_error)?
                    .json::<serde_json::Value>()
                    .await
                    .map_err(safe_error)?,
                EdgeDohClient::BundledNode(node) => query_bundled_doh(node, name, kind).await?,
            };
            dns_answers(&value, record_type).with_context(|| format!("{kind} DoH response"))
        }
        let records = query(
            &client,
            endpoint,
            "_v2-origintunneld._tcp.argotunnel.com",
            "SRV",
            33,
        )
        .await?;
        if records.is_empty() {
            bail!("SRV DoH response contained no edge service records");
        }
        let mut addresses = std::collections::BTreeSet::new();
        for record in records {
            let (host, port) = parse_edge_service(&record).context("SRV DoH response")?;
            let (v4, v6) = tokio::try_join!(
                query(&client, endpoint, &host, "A", 1),
                query(&client, endpoint, &host, "AAAA", 28)
            )?;
            if v4.is_empty() && v6.is_empty() {
                bail!("A and AAAA DoH responses contained no edge addresses");
            }
            for address in v4 {
                let ip: std::net::Ipv4Addr =
                    address.parse().context("invalid A DoH edge address")?;
                addresses.insert(std::net::SocketAddr::from((ip, port)).to_string());
            }
            for address in v6 {
                let ip: std::net::Ipv6Addr =
                    address.parse().context("invalid AAAA DoH edge address")?;
                addresses.insert(std::net::SocketAddr::from((ip, port)).to_string());
            }
        }
        Ok(addresses.into_iter().collect())
    }

    fn dns_answers(value: &serde_json::Value, kind: u64) -> Result<Vec<String>> {
        if value["TC"].as_bool() == Some(true) {
            bail!("DNS answer was truncated");
        }
        match value["Status"].as_u64() {
            Some(0) => {}
            Some(status) => bail!("DNS lookup failed with status {status}"),
            None => bail!("DNS status is missing or invalid"),
        }
        if value["Answer"].is_null() {
            return Ok(Vec::new());
        }
        value["Answer"]
            .as_array()
            .context("DNS answer is not an array")?
            .iter()
            .filter(|answer| answer["type"].as_u64() == Some(kind))
            .map(|answer| {
                answer["data"]
                    .as_str()
                    .map(str::to_owned)
                    .context("DNS record data is invalid")
            })
            .collect()
    }

    fn parse_edge_service(record: &str) -> Result<(String, u16)> {
        let parts: Vec<_> = record.split_whitespace().collect();
        if parts.len() != 4 {
            bail!("Invalid Cloudflare edge SRV record");
        }
        let port: u16 = parts[2]
            .parse()
            .context("Invalid Cloudflare edge SRV port")?;
        let host = parts[3].trim_end_matches('.');
        if port == 0 || !host.ends_with(".argotunnel.com") {
            bail!("Invalid Cloudflare edge SRV target");
        }
        Ok((host.to_string(), port))
    }

    fn merge_local_health(
        health: &mut serde_json::Value,
        core_ready: bool,
        tunnel: &TunnelSnapshot,
    ) {
        use serde_json::json;
        health["layers"]["agent"] = json!({"state":"ready", "message":"Authenticated local Agent control is ready.", "scope":"local"});
        health["layers"]["host"] = json!({"state":"ready", "message":"Generation host control is ready.", "scope":"local"});
        health["layers"]["runner"] = json!({"state":if core_ready {"ready"} else {"offline"},
            "message":if core_ready {"Active core answered the local version probe."} else {"Active core did not answer the local version probe."}, "scope":"local"});
        let provider_state = health
            .pointer("/layers/tunnel/state")
            .and_then(serde_json::Value::as_str);
        let public_ready = health
            .pointer("/layers/mcp/state")
            .and_then(serde_json::Value::as_str)
            == Some("ready");
        let local_issue = matches!(tunnel.state, TunnelState::Failed | TunnelState::Discovering);
        if !public_ready && (local_issue || matches!(provider_state, None | Some("unknown"))) {
            let message = tunnel
                .message
                .as_deref()
                .unwrap_or("Cloudflare Tunnel status is unavailable.");
            health["layers"]["tunnel"] = json!({
                "state":match tunnel.state {
                    TunnelState::Running | TunnelState::Discovering => "reconnecting",
                    TunnelState::NotConfigured => "not_configured",
                    _ => "offline",
                },
                "message":message, "scope":"remote"
            });
            if local_issue {
                health["summary"] = json!(message);
            }
        }
        if tunnel.state == TunnelState::Failed {
            let actions = health["actions"].as_array_mut();
            if let Some(actions) = actions
                && !actions.iter().any(|action| action == "reconnect_tunnel")
            {
                actions.push(json!("reconnect_tunnel"));
            }
        }
        if !core_ready || !public_ready {
            health["state"] = json!("degraded");
        }
    }

    struct TunnelManager {
        config_dir: PathBuf,
        child: Option<crate::platform::OwnedChild>,
        last_error: Option<String>,
        launch_gate: Arc<tokio::sync::Mutex<()>>,
        discovering: Option<&'static str>,
        retry_blocked: bool,
    }

    impl TunnelManager {
        fn new(config_dir: PathBuf) -> Self {
            Self {
                config_dir,
                child: None,
                last_error: None,
                launch_gate: Arc::new(tokio::sync::Mutex::new(())),
                discovering: None,
                retry_blocked: false,
            }
        }

        fn binary(&self) -> Option<PathBuf> {
            crate::resource_resolver::Resolver::new(&self.config_dir)
                .component(
                    "component.remote-access.cloudflared",
                    "remote-access",
                    None,
                    "cloudflared",
                )
                .map(|resource| resource.path)
        }

        fn protected_token_file(&self) -> PathBuf {
            self.config_dir
                .join(crate::remote_access::TUNNEL_SECRET_FILE)
        }

        fn legacy_token_file(&self) -> PathBuf {
            self.config_dir.join("tunnel.token")
        }

        fn configured(&self) -> bool {
            self.binary().is_some()
                && (self.protected_token_file().is_file() || self.legacy_token_file().is_file())
        }

        fn protected_token(&self) -> Result<Option<String>> {
            let path = self.protected_token_file();
            if !path.is_file() {
                return Ok(None);
            }
            let protected =
                fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
            let token = String::from_utf8(crate::platform::unprotect_secret(&protected)?)
                .context("Cloudflare Tunnel credential is not valid UTF-8")?
                .trim()
                .to_string();
            if token.is_empty() {
                bail!("Cloudflare Tunnel credential is empty");
            }
            Ok(Some(token))
        }

        fn refresh(&mut self) {
            let Some(child) = self.child.as_mut() else {
                return;
            };
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.child = None;
                    let log = connector_log_tail(&self.config_dir.join("tunnel-error.log"));
                    let (detail, blocked) = connector_exit_cause(&log);
                    self.retry_blocked = blocked;
                    self.last_error = Some(if blocked {
                        format!(
                            "Tunnel configuration was rejected: {detail}. Correct it and reconnect"
                        )
                    } else {
                        format!("Cloudflare Tunnel exited ({status}): {detail}")
                    });
                }
                Ok(None) => {}
                Err(error) => {
                    self.last_error = Some(format!("cannot inspect cloudflared: {error}"));
                    self.child = None;
                }
            }
        }

        fn start(&mut self, mode: crate::network::NetworkMode, edges: &[String]) -> Result<()> {
            self.refresh();
            if self.child.is_some() {
                return Ok(());
            }
            if !self.configured() {
                bail!("native cloudflared is not configured for this Developer instance");
            }
            let binary = self
                .binary()
                .context("Developer-managed cloudflared component is unavailable")?;
            let proxy = crate::network::tunnel_edge_proxy(&self.config_dir)
                .context("cannot load the saved Tunnel proxy")?;
            if mode != crate::network::NetworkMode::System && edges.is_empty() {
                bail!("Cloudflare edge discovery did not produce explicit addresses");
            }
            let protocol = crate::network::cloudflared_protocol(&self.config_dir)
                .context("cannot resolve the selected Tunnel protocol")?;
            let mut command = connector_command(&binary, &self.config_dir, edges, protocol, proxy);
            // Retain error evidence without debug headers or token-bearing settings logs.
            let log = fs::File::create(self.config_dir.join("tunnel-error.log"))
                .context("cannot open the local tunnel-error.log")?;
            let token = self.protected_token().map_err(|_| {
                self.retry_blocked = true;
                anyhow::anyhow!("Cloudflare Tunnel credential is unreadable or invalid. Correct it and reconnect")
            })?;
            if let Some(token) = token {
                // Cloudflare officially supports TUNNEL_TOKEN. Keep the credential out of
                // process arguments and protect it with DPAPI at rest.
                command.env("TUNNEL_TOKEN", token);
            } else {
                // Compatibility only for existing pre-Phase-12 Preview installations. A
                // successful remote-access commit removes this plaintext-at-rest file.
                command.arg("--token-file").arg(self.legacy_token_file());
            }
            command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::from(log));
            match crate::platform::spawn_owned_child(&mut command) {
                Ok(child) => {
                    self.child = Some(child);
                    self.last_error = None;
                    Ok(())
                }
                Err(error) => Err(error).context("cannot start native cloudflared"),
            }
        }

        fn stop(&mut self) -> Result<()> {
            if let Some(child) = self.child.as_mut() {
                child
                    .terminate_tree()
                    .context("cannot stop existing cloudflared process tree")?;
                child
                    .wait()
                    .context("cannot wait for cloudflared to stop")?;
                self.child = None;
            }
            Ok(())
        }

        fn snapshot(&mut self) -> TunnelSnapshot {
            self.refresh();
            if !self.configured() {
                return TunnelSnapshot {
                    state: TunnelState::NotConfigured,
                    pid: None,
                    message: Some(
                        "Native cloudflared is not installed/configured for this instance.".into(),
                    ),
                };
            }
            if let Some(child) = self.child.as_ref() {
                return TunnelSnapshot {
                    state: TunnelState::Running,
                    pid: Some(child.id()),
                    message: Some("Cloudflare Tunnel connector is running; waiting for Cloudflare registration.".into()),
                };
            }
            if let Some(message) = &self.last_error {
                return TunnelSnapshot {
                    state: TunnelState::Failed,
                    pid: None,
                    message: Some(if self.retry_blocked {
                        message.clone()
                    } else {
                        format!("{message}. Automatic recovery uses bounded backoff.")
                    }),
                };
            }
            if let Some(mode) = self.discovering {
                return TunnelSnapshot {
                    state: TunnelState::Discovering,
                    pid: None,
                    message: Some(format!("{mode} edge discovery is in progress.")),
                };
            }
            TunnelSnapshot {
                state: TunnelState::Stopped,
                pid: None,
                message: Some("Native cloudflared is stopped.".into()),
            }
        }
    }

    fn connector_command(
        binary: &Path,
        config_dir: &Path,
        edges: &[String],
        protocol: Option<&str>,
        proxy: Option<String>,
    ) -> StdCommand {
        let mut command = StdCommand::new(binary);
        command.args(["tunnel", "--no-autoupdate", "--metrics", "127.0.0.1:0"]);
        command.current_dir(config_dir);
        for address in edges {
            command.args(["--edge", address]);
        }
        command.args(["--loglevel", "error"]);
        // Manual Auto is HTTP/2. Direct/System use the owner's selected protocol.
        if let Some(protocol) = protocol {
            command.args(["--protocol", protocol]);
        }
        command.arg("run");
        command.env_remove("TUNNEL_EDGE_PROXY");
        if let Some(proxy) = proxy {
            command.env("TUNNEL_EDGE_PROXY", proxy);
        }
        command
    }

    fn connector_log_tail(path: &Path) -> String {
        // Bound the portion inspected for known, safe causes. The original
        // stderr remains in the Agent's local tunnel-error.log.
        const DIAGNOSTIC_TAIL_BYTES: u64 = 8192;
        let tail = (|| -> io::Result<Vec<u8>> {
            let mut file = fs::File::open(path)?;
            let length = file.metadata()?.len();
            file.seek(io::SeekFrom::Start(
                length.saturating_sub(DIAGNOSTIC_TAIL_BYTES),
            ))?;
            let mut bytes = Vec::new();
            file.take(DIAGNOSTIC_TAIL_BYTES).read_to_end(&mut bytes)?;
            Ok(bytes)
        })()
        .unwrap_or_default();
        String::from_utf8_lossy(&tail).to_ascii_lowercase()
    }

    fn connector_exit_cause(log: &str) -> (&'static str, bool) {
        // Only matched categories cross the IPC boundary. Log lines can
        // contain credentials or URLs, even when loglevel is error.
        for (patterns, detail, blocked) in [
            (
                &[
                    "invalid tunnel token",
                    "provided tunnel token is not valid",
                    "invalid tunnel secret",
                ][..],
                "Cloudflare rejected the Tunnel token or secret",
                true,
            ),
            (
                &["unauthorized", "authentication failed"][..],
                "Cloudflare rejected Tunnel authentication",
                true,
            ),
            (
                &["incorrect usage"][..],
                "cloudflared rejected the launch configuration",
                true,
            ),
            (
                &["lookup ", "srv record", "dns query"][..],
                "cloudflared edge DNS lookup failed",
                false,
            ),
            (
                &["tls handshake"][..],
                "TLS handshake with the Cloudflare edge failed",
                false,
            ),
            (
                &["i/o timeout", "context deadline exceeded", "timeout"][..],
                "Cloudflare edge connection timed out",
                false,
            ),
            (
                &["connection refused", "actively refused"][..],
                "Cloudflare edge connection was refused",
                false,
            ),
            (
                &[
                    "dial tcp",
                    "dialcontext",
                    "failed to dial",
                    "unable to establish connection",
                ][..],
                "cloudflared could not connect to the Cloudflare edge",
                false,
            ),
            (
                &["register tunnel", "registration"][..],
                "Cloudflare Tunnel registration failed",
                false,
            ),
        ] {
            if patterns.iter().any(|pattern| log.contains(pattern)) {
                return (detail, blocked);
            }
        }
        (
            "connector stopped; see the local tunnel-error.log for connector evidence",
            false,
        )
    }

    async fn connect_tunnel(
        config_dir: &Path,
        tunnel: &Mutex<TunnelManager>,
        reconnect: bool,
    ) -> Result<()> {
        // Serialize on-demand reconnects with supervisor launches while
        // leaving status and local control available during DoH.
        let gate = tunnel_launch_gate(tunnel);
        let _launch = gate.lock().await;
        connect_tunnel_locked(config_dir, tunnel, reconnect).await
    }

    fn tunnel_launch_gate(tunnel: &Mutex<TunnelManager>) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(&tunnel.lock().unwrap_or_else(|p| p.into_inner()).launch_gate)
    }

    async fn connect_tunnel_locked(
        config_dir: &Path,
        tunnel: &Mutex<TunnelManager>,
        reconnect: bool,
    ) -> Result<()> {
        use crate::network::NetworkMode;

        let mode;
        let label;
        {
            let mut manager = tunnel.lock().unwrap_or_else(|p| p.into_inner());
            manager.refresh();
            if !manager.configured() {
                if reconnect {
                    bail!(
                        "Connector start failed: native cloudflared is not configured for this Developer instance"
                    );
                }
                return Ok(());
            }
            if !reconnect && (manager.child.is_some() || manager.retry_blocked) {
                return Ok(());
            }
            if reconnect {
                manager.stop().context("Connector stop failed")?;
                manager.retry_blocked = false;
                manager.last_error = None;
            }
            mode = match crate::network::snapshot(config_dir) {
                Ok(network) => network.mode,
                Err(_) => {
                    manager.retry_blocked = true;
                    let message =
                        "Saved network configuration is invalid. Correct it and reconnect";
                    manager.last_error = Some(message.into());
                    bail!("{message}");
                }
            };
            label = match mode {
                NetworkMode::Manual => "Manual proxy",
                NetworkMode::Direct => "Direct",
                NetworkMode::System => "System",
            };
            manager.discovering = (mode != NetworkMode::System).then_some(label);
        }
        let discovery = discover_explicit_edges(config_dir, mode, CLOUDFLARE_DOH).await;
        let mut manager = tunnel.lock().unwrap_or_else(|p| p.into_inner());
        manager.discovering = None;
        let outcome = match discovery {
            Ok(edges) => manager.start(mode, &edges).map_err(|error| {
                if manager.retry_blocked {
                    format!("Tunnel credential/configuration rejected: {error}")
                } else {
                    format!("Connector start failed: {error}")
                }
            }),
            Err(error) => Err(format!("{label} edge discovery failed: {error:#}")),
        };
        if let Err(message) = outcome {
            manager.last_error = Some(message);
            let message = manager
                .snapshot()
                .message
                .unwrap_or_else(|| "Cloudflare Tunnel could not start.".into());
            bail!("{message}");
        }
        Ok(())
    }

    pub(crate) struct Host {
        control_task: tokio::task::JoinHandle<()>,
        supervision_task: tokio::task::JoinHandle<()>,
        _tunnel: Arc<Mutex<TunnelManager>>,
    }

    impl Drop for Host {
        fn drop(&mut self) {
            self.control_task.abort();
            self.supervision_task.abort();
            // Outstanding status requests may still hold an Arc; shutdown must
            // release the process job now rather than waiting for those requests.
            self._tunnel
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .child
                .take();
        }
    }

    impl Host {
        pub(crate) fn start(
            runner: Arc<Runner>,
            shutdown: CancellationToken,
            service_mode: bool,
        ) -> Result<Self> {
            let pipe = pipe_name(&runner.slug)?;
            // Claim the per-instance singleton before touching mutable lifecycle material or
            // starting any Agent-owned child. A concurrent loser cannot rotate the control token
            // or briefly launch a duplicate cloudflared process.
            let first_server = create_pipe_server(&pipe, true)
                .context("cannot create Developer Agent local control pipe")?;
            let token = load_or_create_control_token(&runner.config_dir)?;
            let tunnel = Arc::new(Mutex::new(TunnelManager::new(runner.config_dir.clone())));
            // Startup and recovery share the same supervisor; remote discovery never
            // blocks binding the local control endpoint.

            let supervision_tunnel = Arc::clone(&tunnel);
            let supervision_shutdown = shutdown.clone();
            let config_dir = runner.config_dir.clone();
            let supervision_task = tokio::spawn(async move {
                let _ =
                    supervise_tunnel(config_dir, supervision_tunnel, supervision_shutdown).await;
            });
            let task_tunnel = Arc::clone(&tunnel);
            let control_task = tokio::spawn(async move {
                if let Err(error) = control_loop(
                    first_server,
                    pipe,
                    token,
                    runner,
                    task_tunnel,
                    shutdown,
                    service_mode,
                )
                .await
                {
                    eprintln!("Developer Agent local control failed: {error:#}");
                }
            });
            Ok(Self {
                control_task,
                supervision_task,
                _tunnel: tunnel,
            })
        }
    }

    fn create_pipe_server(pipe: &str, first: bool) -> io::Result<NamedPipeServer> {
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first)
            .reject_remote_clients(true);
        options.create(pipe)
    }

    async fn supervise_tunnel(
        config_dir: PathBuf,
        tunnel: Arc<Mutex<TunnelManager>>,
        shutdown: CancellationToken,
    ) -> Result<()> {
        // The singleton Agent owns recovery as well as initial startup. Cloudflared
        // handles transport reconnects while alive; only replace an exited child.
        // Reuse the remote activation retry delay and back off to one attempt per
        // minute during sustained failure, without delaying local IPC readiness.
        let initial_retry =
            std::time::Duration::from_secs(REMOTE_ACTIVATION_HEALTH_RETRY_DELAY_SECS);
        let mut retry_delay = initial_retry;
        let retry = tokio::time::sleep(std::time::Duration::ZERO);
        tokio::pin!(retry);
        loop {
            tokio::select! {
                biased;
                _ = shutdown.cancelled() => return Ok(()),
                _ = &mut retry => {
                    let needs_start = {
                        let mut manager = tunnel.lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        manager.refresh();
                        manager.configured() && manager.child.is_none() && !manager.retry_blocked
                    };
                    if needs_start {
                        tokio::select! {
                            biased;
                            _ = shutdown.cancelled() => return Ok(()),
                            _ = connect_tunnel(&config_dir, &tunnel, false) => {}
                        }
                        retry_delay = (retry_delay * 2)
                            .min(std::time::Duration::from_secs(60));
                    }
                    {
                        let mut manager = tunnel.lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        manager.refresh();
                        if !needs_start && manager.child.is_some() {
                            retry_delay = initial_retry;
                        }
                    }
                    retry.as_mut().reset(tokio::time::Instant::now() + retry_delay);
                    continue;
                }
            }
        }
    }

    async fn control_loop(
        mut server: NamedPipeServer,
        pipe: String,
        token: String,
        runner: Arc<Runner>,
        tunnel: Arc<Mutex<TunnelManager>>,
        shutdown: CancellationToken,
        service_mode: bool,
    ) -> Result<()> {
        loop {
            tokio::select! {
                _ = shutdown.cancelled() => return Ok(()),
                connected = server.connect() => connected.context("cannot accept local control connection")?,
            }

            let connected = server;
            server = create_pipe_server(&pipe, false)
                .context("cannot create next Developer Agent local control pipe")?;
            let expected_token = token.clone();
            let request_runner = Arc::clone(&runner);
            let request_tunnel = Arc::clone(&tunnel);
            let request_shutdown = shutdown.clone();
            tokio::spawn(async move {
                if let Err(error) = handle_control_connection(
                    connected,
                    expected_token,
                    request_runner,
                    request_tunnel,
                    request_shutdown,
                    service_mode,
                )
                .await
                {
                    eprintln!("Developer Agent local control request failed: {error:#}");
                }
            });
        }
    }

    async fn read_frame<T>(stream: &mut T) -> Result<Vec<u8>>
    where
        T: AsyncReadExt + Unpin,
    {
        let mut header = [0u8; 4];
        stream
            .read_exact(&mut header)
            .await
            .context("cannot read local control frame length")?;
        let length = u32::from_le_bytes(header) as usize;
        if length == 0 || length > CONTROL_FRAME_LIMIT {
            bail!("Developer Agent local control frame is outside the allowed size");
        }
        let mut body = vec![0u8; length];
        stream
            .read_exact(&mut body)
            .await
            .context("cannot read local control frame")?;
        Ok(body)
    }

    async fn write_frame<T>(stream: &mut T, body: &[u8]) -> Result<()>
    where
        T: AsyncWriteExt + Unpin,
    {
        if body.is_empty() || body.len() > CONTROL_FRAME_LIMIT {
            bail!("Developer Agent local control response is outside the allowed size");
        }
        stream
            .write_all(&(body.len() as u32).to_le_bytes())
            .await
            .context("cannot write local control frame length")?;
        stream
            .write_all(body)
            .await
            .context("cannot write local control frame")?;
        stream
            .flush()
            .await
            .context("cannot flush local control response")
    }

    pub(super) fn real_runner_work(runner: &Runner) -> (usize, usize) {
        let mut active_repositories = runner.external_foreground_count();
        let mut running_jobs = 0usize;
        let config =
            crate::core::runtime_config::RuntimeConfig::load_or_default(&runner.config_dir)
                .unwrap_or_default();
        for project in config.projects.values() {
            let Ok(repository) = std::fs::canonicalize(&project.repository) else {
                continue;
            };
            if runner.leases.repository_has_active_work(&repository) {
                active_repositories += 1;
            }
            running_jobs += crate::host_job::running_jobs(&runner.config_dir, &repository)
                .map(|jobs| jobs.len())
                .unwrap_or(0);
        }
        (active_repositories, running_jobs)
    }

    fn snapshot(
        runner: &Runner,
        tunnel: &Arc<Mutex<TunnelManager>>,
        service_mode: bool,
    ) -> AgentSnapshot {
        let tunnel = tunnel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .snapshot();
        let (_, running_jobs) = real_runner_work(runner);
        AgentSnapshot {
            state: "ready".into(),
            pid: std::process::id(),
            release_version: RELEASE_VERSION.into(),
            lease_count: runner.lifecycle_lease_count(),
            running_jobs,
            service_mode,
            tunnel,
        }
    }

    async fn apply_remote_access(
        runner: &Arc<Runner>,
        tunnel: &Arc<Mutex<TunnelManager>>,
        service_mode: bool,
        action: ControlAction,
        remote: crate::remote_access::RemoteAccessMutation,
    ) -> Result<ControlResponse> {
        let previous_origin = crate::observability::install(&runner.config_dir)
            .ok()
            .and_then(|install| install.public_origin);
        let promoted_account_id = remote.install.account_id.clone();
        let promoted_api_token = remote.api_token.clone();
        let config_dir = runner.config_dir.clone();
        let slug = runner.slug.clone();
        let lease_owner = runner.lease_owner.clone();
        let listen = runner.listen().to_string();
        let prepared = tokio::task::spawn_blocking(move || {
            crate::remote_access::prepare(&config_dir, &remote, &slug, &lease_owner, &listen)
        })
        .await
        .context("remote-access commit worker failed")?;
        match prepared {
            Err(error) => Ok(ControlResponse {
                ok: false,
                action: action.name().into(),
                message: format!("Remote access was not changed: {error:#}"),
                status: Some(snapshot(runner, tunnel, service_mode)),
                ..Default::default()
            }),
            Ok(prepared) => {
                let activate = runner.set_public_origin(Some(prepared.public_origin().to_string()));
                let reconnect = if activate.is_ok() {
                    connect_tunnel(&runner.config_dir, tunnel, true).await
                } else {
                    activate
                };
                let activation = match reconnect {
                    Ok(()) => match wait_for_stable_public_health(&runner.config_dir, &runner.slug).await {
                        Ok(()) => crate::retrieval::promote_remote_primary(
                            &runner.config_dir,
                            &promoted_account_id,
                            &promoted_api_token,
                        )
                        .await
                        .context("Cloudflare primary role could not be synchronized with Workers AI"),
                        Err(error) => Err(error).context(
                            "stable Developer public path verification failed after Tunnel reconnect",
                        ),
                    },
                    Err(error) => Err(error),
                };
                match activation {
                    Ok(()) => {
                        prepared.commit();
                        Ok(ControlResponse {
                            ok: true,
                            action: action.name().into(),
                            message: "Remote access moved to the selected Cloudflare profile, the Tunnel reconnected, and the stable Developer public path was verified. Provider cleanup may now retire the known legacy d8 endpoint.".into(),
                            status: Some(snapshot(runner, tunnel, service_mode)),
                            cloudflare_profiles: Some(crate::remote_access::profiles(&runner.config_dir)?),
                            ..Default::default()
                        })
                    }
                    Err(error) => {
                        let rollback = prepared.rollback();
                        let _ = runner.set_public_origin(previous_origin);
                        let _ = connect_tunnel(&runner.config_dir, tunnel, true).await;
                        let message = match rollback {
                            Ok(()) => format!(
                                "Remote access could not be activated and verified; the previous local configuration was restored and legacy provider resources remain untouched: {error:#}"
                            ),
                            Err(rollback_error) => format!(
                                "Remote access activation failed and automatic local rollback also failed; restart Developer before making further remote-access changes. Activation: {error:#}; rollback: {rollback_error:#}"
                            ),
                        };
                        Ok(ControlResponse {
                            ok: false,
                            action: action.name().into(),
                            message,
                            status: Some(snapshot(runner, tunnel, service_mode)),
                            ..Default::default()
                        })
                    }
                }
            }
        }
    }

    async fn run_setup_provider(
        setup: PathBuf,
        config_dir: PathBuf,
        request: Vec<u8>,
        operation: &'static str,
    ) -> Result<std::process::Output> {
        tokio::task::spawn_blocking(move || -> Result<std::process::Output> {
            let mut child = StdCommand::new(&setup)
                .arg("desktop-onboarding")
                .arg("--config-dir")
                .arg(&config_dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .with_context(|| {
                    format!(
                        "cannot start verified Developer setup provider {}",
                        setup.display()
                    )
                })?;
            child
                .stdin
                .take()
                .context("Developer setup provider stdin is unavailable")?
                .write_all(&request)
                .with_context(|| format!("cannot send {operation} request"))?;
            child
                .wait_with_output()
                .with_context(|| format!("cannot wait for {operation}"))
        })
        .await
        .with_context(|| format!("{operation} worker failed"))?
    }

    async fn reconcile_remote_release(
        runner: &Arc<Runner>,
        tunnel: &Arc<Mutex<TunnelManager>>,
        service_mode: bool,
    ) -> Result<ControlResponse> {
        let action = ControlAction::ReconcileRemoteRelease;
        if !crate::remote_access::remote_configured(&runner.config_dir) {
            return Ok(ControlResponse {
                ok: true,
                action: action.name().into(),
                message: "No configured online Developer surface requires reconciliation.".into(),
                status: Some(snapshot(runner, tunnel, service_mode)),
                ..Default::default()
            });
        }

        let setup = crate::resource_resolver::Resolver::new(&runner.config_dir)
            .startup("core.setup")
            .context("cannot resolve the verified Developer setup provider")?;
        let api_token = crate::remote_access::active_api_credential(&runner.config_dir)?;
        let request = serde_json::to_vec(&serde_json::json!({
            "action": "reconcile",
            "api_token": api_token.clone(),
        }))?;
        let output = run_setup_provider(
            setup.path.clone(),
            runner.config_dir.clone(),
            request,
            "release reconciliation",
        )
        .await?;

        if !output.status.success() {
            return Ok(ControlResponse {
                ok: false,
                action: action.name().into(),
                message: format!(
                    "Online Developer release reconciliation failed in the verified setup provider ({}).",
                    output.status
                ),
                status: Some(snapshot(runner, tunnel, service_mode)),
                ..Default::default()
            });
        }

        let response: serde_json::Value = serde_json::from_slice(&output.stdout)
            .context("Developer setup provider returned invalid reconciliation JSON")?;
        match response.get("kind").and_then(serde_json::Value::as_str) {
            Some("reconciled") => {
                let changed = response
                    .get("changed")
                    .and_then(serde_json::Value::as_bool)
                    .context("Developer reconciliation response is missing changed")?;
                Ok(ControlResponse {
                    ok: true,
                    action: action.name().into(),
                    message: if changed {
                        "Online Developer UI and Worker were reconciled to the installed Desktop release."
                            .into()
                    } else {
                        "Online Developer UI already matches the installed Desktop release.".into()
                    },
                    status: Some(snapshot(runner, tunnel, service_mode)),
                    ..Default::default()
                })
            }
            Some("provisioned") => {
                let install: crate::remote_access::RemoteInstall = serde_json::from_value(
                    response
                        .get("install")
                        .cloned()
                        .context("Developer migration response is missing install metadata")?,
                )
                .context("Developer migration install metadata is invalid")?;
                let tunnel_token = response
                    .get("tunnel_token")
                    .and_then(serde_json::Value::as_str)
                    .context("Developer migration response is missing Tunnel credential")?
                    .to_string();
                let account_id = install.account_id.clone();
                let zone_id = install.zone_id.clone();
                let activated = apply_remote_access(
                    runner,
                    tunnel,
                    service_mode,
                    action,
                    crate::remote_access::RemoteAccessMutation {
                        install,
                        api_token: api_token.clone(),
                        tunnel_token,
                        profile: None,
                    },
                )
                .await?;
                if !activated.ok {
                    return Ok(activated);
                }

                let retirement = serde_json::to_vec(&serde_json::json!({
                    "action":"retire_legacy",
                    "credentials":{
                        "account_id":account_id,
                        "api_token":api_token
                    },
                    "zone_id":zone_id
                }))?;
                let retired = run_setup_provider(
                    setup.path.clone(),
                    runner.config_dir.clone(),
                    retirement,
                    "legacy Developer retirement",
                )
                .await?;
                if !retired.status.success() {
                    return Ok(ControlResponse {
                        ok: false,
                        action: action.name().into(),
                        message: format!(
                            "Stable Developer is active and verified, but legacy d8 retirement failed in the verified setup provider ({}).",
                            retired.status
                        ),
                        status: Some(snapshot(runner, tunnel, service_mode)),
                        ..Default::default()
                    });
                }
                let retired_response: serde_json::Value =
                    serde_json::from_slice(&retired.stdout)
                        .context("Developer setup provider returned invalid retirement JSON")?;
                if retired_response
                    .get("kind")
                    .and_then(serde_json::Value::as_str)
                    != Some("retired_legacy")
                {
                    bail!("Developer setup provider returned an unexpected retirement response");
                }
                let changed = retired_response
                    .get("changed")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false);
                Ok(ControlResponse {
                    ok: true,
                    action: action.name().into(),
                    message: if changed {
                        "Stable Developer was activated and verified; the ownership-verified legacy d8 Worker/ingress was retired."
                            .into()
                    } else {
                        "Stable Developer was activated and verified; legacy d8 was already retired."
                            .into()
                    },
                    status: Some(snapshot(runner, tunnel, service_mode)),
                    ..Default::default()
                })
            }
            _ => bail!("Developer setup provider returned an unexpected reconciliation response"),
        }
    }

    async fn handle_control_connection(
        mut stream: NamedPipeServer,
        expected_token: String,
        runner: Arc<Runner>,
        tunnel: Arc<Mutex<TunnelManager>>,
        shutdown: CancellationToken,
        service_mode: bool,
    ) -> Result<()> {
        let body = read_frame(&mut stream).await?;
        let request: ControlRequest =
            serde_json::from_slice(&body).context("invalid Developer Agent control request")?;
        let mut shutdown_after_response = false;

        let response = if !token_matches(&expected_token, &request.token) {
            ControlResponse {
                ok: false,
                action: request.action.name().into(),
                message: "Developer Agent control authentication failed.".into(),
                ..Default::default()
            }
        } else {
            match request.action {
                ControlAction::Status => ControlResponse {
                    ok: true,
                    action: request.action.name().into(),
                    message: "Developer Agent is ready.".into(),
                    status: Some(snapshot(&runner, &tunnel, service_mode)),
                    ..Default::default()
                },
                ControlAction::ReconnectTunnel => {
                    let reconnect = connect_tunnel(&runner.config_dir, &tunnel, true).await;
                    match reconnect {
                        Ok(()) => ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Tunnel reconnected without changing repository leases.".into(),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        },
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Tunnel reconnect failed: {error:#}"),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::RestartAgent if service_mode => ControlResponse {
                    ok: false,
                    action: request.action.name().into(),
                    message: "This Agent is hosted by Windows Service Control Manager; restart it through SCM so service ownership remains authoritative.".into(),
                    status: Some(snapshot(&runner, &tunnel, service_mode)),
                    ..Default::default()
                },
                ControlAction::RestartAgent => {
                    let (active_repositories, running_jobs) = real_runner_work(&runner);
                    if active_repositories != 0 || running_jobs != 0 {
                        ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!(
                                "Runner restart refused because real work is active ({active_repositories} repositories with foreground work, {running_jobs} durable managed jobs). Idle repository access leases do not block restart."
                            ),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        }
                    } else {
                        shutdown_after_response = true;
                        ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Agent stop acknowledged after real-work preflight. Developer Desktop will relaunch the verified core.runner resource; idle repository access leases are intentionally discarded by restart.".into(),
                            status: Some(snapshot(&runner, &tunnel, service_mode)),
                            ..Default::default()
                        }
                    }
                },
                ControlAction::NetworkStatus => match crate::network::snapshot(&runner.config_dir) {
                    Ok(network) => ControlResponse {
                        ok: true,
                        action: request.action.name().into(),
                        message: "Network settings loaded from this PC.".into(),
                        network: Some(network),
                        ..Default::default()
                    },
                    Err(error) => ControlResponse {
                        ok: false,
                        action: request.action.name().into(),
                        message: format!("Network settings could not be read: {error:#}"),
                        ..Default::default()
                    },
                },
                ControlAction::NetworkApply => {
                    let gate = tunnel_launch_gate(&tunnel);
                    let _launch = gate.lock().await;
                    let credentials_changed = request.network.as_ref().is_some_and(|mutation| {
                        mutation.password.is_some() || mutation.clear_password
                    });
                    let previous = crate::network::snapshot(&runner.config_dir)
                        .ok()
                        .map(serde_json::to_value)
                        .transpose()?;
                    let result = request
                        .network
                        .context("network_apply requires a network settings payload")
                        .and_then(|mutation| crate::network::apply_local(&runner.config_dir, mutation));
                    match result {
                        Ok(network) => {
                            let changed = credentials_changed
                                || previous.as_ref() != Some(&serde_json::to_value(&network)?);
                            let configured = tunnel.lock().unwrap_or_else(|p| p.into_inner()).configured();
                            let reconnect = if changed && configured {
                                connect_tunnel_locked(&runner.config_dir, &tunnel, true).await
                            } else { Ok(()) };
                            ControlResponse {
                            ok: reconnect.is_ok(),
                            action: request.action.name().into(),
                            message: match reconnect {
                                Ok(()) => "Developer proxy settings updated; changed Tunnel transport was reconnected. Running repository leases were preserved.".into(),
                                Err(error) => format!("Developer proxy settings were saved, but Tunnel reconnect failed: {error:#}"),
                            },
                            network: Some(network),
                            ..Default::default()
                            }
                        },
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Network settings were not changed: {error:#}"),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::NetworkTest => ControlResponse {
                    ok: true,
                    action: request.action.name().into(),
                    message: "Network diagnostics completed without changing settings.".into(),
                    network_test: Some(crate::network::test(&runner.config_dir).await),
                    ..Default::default()
                },
                ControlAction::ConnectionHealth => {
                    let mut connection_health = crate::observability::owner_connection_health(
                        &runner.config_dir,
                        &runner.slug,
                    )
                    .await.unwrap_or_else(|error| {
                        let status = error.to_string()
                            .strip_prefix("Developer Edge connection-health request returned HTTP ")
                            .and_then(|status| status.parse::<u16>().ok());
                        let message = status.map_or_else(
                            || "Public MCP verification could not obtain a health response.".into(),
                            |status| format!("Public MCP verification request returned HTTP {status}."),
                        );
                        serde_json::json!({
                            "kind":"connection_health", "runner":runner.slug,
                            "state":"degraded", "remote_configured":true,
                            "summary":message,
                            "layers":{
                                "network":{"state":"unknown","message":"Public network status could not be verified."},
                                "edge":{"state":"unknown","message":"Edge status could not be verified."},
                                "auth":{"state":"unknown","message":"Public authentication could not be verified."},
                                "mcp":{"state":"offline","message":message}
                            }, "actions":["retry","diagnose"],
                            "evidence":{"cloudflare_observability":"unavailable"}
                        })
                    });
                    let core_ready = match reqwest::Client::builder().no_proxy()
                        .timeout(std::time::Duration::from_millis(750)).build() {
                        Ok(client) => client.get(format!("http://{}/version", runner.listen()))
                            .send().await.is_ok_and(|response| response.status().is_success()
                                && response.headers().contains_key("x-developer-generation")),
                        Err(_) => false,
                    };
                    let snapshot = tunnel.lock().unwrap_or_else(|p| p.into_inner()).snapshot();
                    merge_local_health(&mut connection_health, core_ready, &snapshot);
                    ControlResponse {
                            ok: true,
                            action: request.action.name().into(),
                            message: "Local runtime and public connectivity checked separately.".into(),
                            connection_health: Some(connection_health),
                            ..Default::default()
                    }
                }
                ControlAction::CloudflareProfiles => match crate::remote_access::profiles(&runner.config_dir) {
                    Ok(profiles) => ControlResponse {
                        ok: true,
                        action: request.action.name().into(),
                        message: "Cloudflare profiles loaded from this Windows account.".into(),
                        cloudflare_profiles: Some(profiles),
                        ..Default::default()
                    },
                    Err(error) => ControlResponse {
                        ok: false,
                        action: request.action.name().into(),
                        message: format!("Cloudflare profiles are unavailable: {error:#}"),
                        ..Default::default()
                    },
                },
                ControlAction::CloudflareProfileActivate => {
                    let Some(profile_id) = request.profile_id.as_deref() else {
                        return Err(anyhow::anyhow!(
                            "cloudflare_profile_activate requires profile_id"
                        ));
                    };
                    match crate::remote_access::mutation_for_profile(&runner.config_dir, profile_id) {
                        Ok(remote) => {
                            apply_remote_access(
                                &runner,
                                &tunnel,
                                service_mode,
                                request.action,
                                remote,
                            )
                            .await?
                        }
                        Err(error) => ControlResponse {
                            ok: false,
                            action: request.action.name().into(),
                            message: format!("Cloudflare profile was not activated: {error:#}"),
                            ..Default::default()
                        },
                    }
                }
                ControlAction::ReconcileRemoteRelease => {
                    reconcile_remote_release(&runner, &tunnel, service_mode).await?
                }
                ControlAction::RemoteAccessApply => {
                    let Some(remote) = request.remote else {
                        return Err(anyhow::anyhow!(
                            "remote_access_apply requires a provisioned remote-access payload"
                        ));
                    };
                    apply_remote_access(
                        &runner,
                        &tunnel,
                        service_mode,
                        request.action,
                        remote,
                    )
                    .await?
                }
            }
        };

        let encoded = serde_json::to_vec(&response)?;
        let write_result = write_frame(&mut stream, &encoded).await;
        if shutdown_after_response {
            // Desktop owns restart. Runner only acknowledges and exits after the response has
            // been written; it never launches a replacement copy of itself.
            shutdown.cancel();
        }
        write_result
    }

    async fn control_request(
        config_dir: &Path,
        action: ControlAction,
        network: Option<crate::network::NetworkMutation>,
        remote: Option<crate::remote_access::RemoteAccessMutation>,
    ) -> Result<ControlResponse> {
        let install = crate::observability::install(config_dir)?;
        let pipe = pipe_name(&install.slug)?;
        let protected = fs::read(control_token_path(config_dir))
            .context("Developer Agent control token is unavailable; start the Agent first")?;
        let token = String::from_utf8(crate::platform::unprotect_secret(&protected)?)
            .context("Developer Agent control token is invalid")?;
        let request = serde_json::to_vec(&ControlRequest {
            token,
            action,
            network,
            remote,
            profile_id: None,
        })?;
        let mut client = ClientOptions::new()
            .open(&pipe)
            .with_context(|| format!("cannot connect to Developer Agent pipe {pipe}"))?;
        write_frame(&mut client, &request).await?;
        let response = read_frame(&mut client).await?;
        serde_json::from_slice(&response).context("invalid Developer Agent control response")
    }

    pub(crate) async fn apply_owner_credentials(
        config_dir: &Path,
        remote: crate::remote_access::RemoteAccessMutation,
    ) -> Result<()> {
        let response = control_request(
            config_dir,
            ControlAction::RemoteAccessApply,
            None,
            Some(remote),
        )
        .await?;
        if !response.ok {
            bail!("Remote credential update failed; previous identity was retained");
        }
        Ok(())
    }

    fn run_control_cli(config_dir: PathBuf, action: &str) -> Result<()> {
        let action = match action {
            "status" => ControlAction::Status,
            "connection-health" => ControlAction::ConnectionHealth,
            "reconnect-tunnel" => ControlAction::ReconnectTunnel,
            "restart-agent" => ControlAction::RestartAgent,
            "reconcile-remote-release" => ControlAction::ReconcileRemoteRelease,
            _ => bail!(
                "windows-control action must be status, connection-health, reconnect-tunnel, restart-agent, or reconcile-remote-release"
            ),
        };
        let runtime = tokio::runtime::Runtime::new()?;
        let response = runtime.block_on(control_request(&config_dir, action, None, None))?;
        println!("{}", serde_json::to_string_pretty(&response)?);
        if !response.ok {
            bail!("{}", response.message);
        }
        Ok(())
    }

    fn run_network_cli(config_dir: PathBuf, action: &str) -> Result<()> {
        let (action, network) = match action {
            "show" => (ControlAction::NetworkStatus, None),
            "test" => (ControlAction::NetworkTest, None),
            "apply" => {
                let mut input = String::new();
                io::stdin()
                    .read_to_string(&mut input)
                    .context("cannot read network settings from stdin")?;
                let mutation: crate::network::NetworkMutation =
                    serde_json::from_str(&input).context("invalid network settings JSON")?;
                (ControlAction::NetworkApply, Some(mutation))
            }
            _ => bail!("windows-network action must be show, test, or apply"),
        };
        let runtime = tokio::runtime::Runtime::new()?;
        let response = runtime.block_on(control_request(&config_dir, action, network, None))?;
        println!("{}", serde_json::to_string_pretty(&response)?);
        if !response.ok {
            bail!("{}", response.message);
        }
        Ok(())
    }

    fn parse_config_action<'a>(
        arguments: &'a [String],
        usage: &'static str,
    ) -> Result<(PathBuf, &'a str)> {
        if arguments.len() != 3 || arguments[0] != CONFIG_DIR {
            bail!(usage);
        }
        Ok((PathBuf::from(&arguments[1]), arguments[2].as_str()))
    }

    pub(crate) fn is_cli(arguments: &[String]) -> bool {
        arguments.first().is_some_and(|command| {
            matches!(
                command.as_str(),
                WINDOWS_CONTROL | WINDOWS_SERVICE | WINDOWS_NETWORK
            )
        })
    }

    pub(crate) fn run_cli(mut arguments: Vec<String>) -> Result<()> {
        let command = arguments.remove(0);
        match command.as_str() {
            WINDOWS_CONTROL => {
                let (config_dir, action) = parse_config_action(
                    &arguments,
                    "usage: repository-runner windows-control --config-dir <dir> <status|reconnect-tunnel|restart-agent|reconcile-remote-release>",
                )?;
                run_control_cli(config_dir, action)
            }
            WINDOWS_NETWORK => {
                let (config_dir, action) = parse_config_action(
                    &arguments,
                    "usage: repository-runner windows-network --config-dir <dir> <show|test|apply>",
                )?;
                run_network_cli(config_dir, action)
            }
            WINDOWS_SERVICE => {
                if arguments.len() != 2 || arguments[0] != CONFIG_DIR {
                    bail!("usage: repository-runner windows-service --config-dir <dir>");
                }
                rustls::crypto::aws_lc_rs::default_provider()
                    .install_default()
                    .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))?;
                run_service(PathBuf::from(&arguments[1]))
            }
            _ => unreachable!("is_cli filtered Windows lifecycle command"),
        }
    }

    struct ServiceContext {
        config_dir: PathBuf,
        service_name: String,
    }

    static SERVICE_CONTEXT: OnceLock<ServiceContext> = OnceLock::new();
    static SERVICE_SHUTDOWN: OnceLock<CancellationToken> = OnceLock::new();
    static SERVICE_STATUS_HANDLE_VALUE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

    fn service_name(config_dir: &Path) -> Result<String> {
        let install = crate::observability::install(config_dir)?;
        if !crate::lease::is_slug(&install.slug) {
            bail!("install.json contains an invalid Runner slug");
        }
        Ok(format!("DeveloperAgent-{}", install.slug))
    }

    fn report_service_status(state: u32, controls: u32, exit_code: u32) {
        let handle = SERVICE_STATUS_HANDLE_VALUE.load(Ordering::Acquire) as SERVICE_STATUS_HANDLE;
        if handle.is_null() {
            return;
        }
        let status = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: state,
            dwControlsAccepted: controls,
            dwWin32ExitCode: exit_code,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 0,
        };
        unsafe {
            SetServiceStatus(handle, &status);
        }
    }

    unsafe extern "system" fn service_control(
        control: u32,
        _event_type: u32,
        _event_data: *mut c_void,
        _context: *mut c_void,
    ) -> u32 {
        if matches!(control, SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN) {
            report_service_status(SERVICE_STOP_PENDING, 0, 0);
            if let Some(shutdown) = SERVICE_SHUTDOWN.get() {
                shutdown.cancel();
            }
        }
        0
    }

    unsafe extern "system" fn service_main(
        _argument_count: u32,
        _arguments: *mut windows_sys::core::PWSTR,
    ) {
        let Some(context) = SERVICE_CONTEXT.get() else {
            return;
        };
        let service_name = wide(OsStr::new(&context.service_name));
        let handle = unsafe {
            RegisterServiceCtrlHandlerExW(service_name.as_ptr(), Some(service_control), ptr::null())
        };
        if handle.is_null() {
            return;
        }
        SERVICE_STATUS_HANDLE_VALUE.store(handle.cast(), Ordering::Release);
        report_service_status(SERVICE_START_PENDING, 0, 0);

        let shutdown = CancellationToken::new();
        if SERVICE_SHUTDOWN.set(shutdown.clone()).is_err() {
            report_service_status(SERVICE_STOPPED, 0, 1);
            return;
        }
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                eprintln!("Windows service runtime failed: {error}");
                report_service_status(SERVICE_STOPPED, 0, 1);
                return;
            }
        };

        report_service_status(
            SERVICE_RUNNING,
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN,
            0,
        );
        let result = runtime.block_on(crate::generation_host::serve_with_shutdown(
            context.config_dir.clone(),
            shutdown,
            true,
        ));
        match result {
            Ok(()) => report_service_status(SERVICE_STOPPED, 0, 0),
            Err(error) => {
                eprintln!("Developer Agent Windows service failed: {error:#}");
                report_service_status(SERVICE_STOPPED, 0, 1);
            }
        }
    }

    fn run_service(config_dir: PathBuf) -> Result<()> {
        let service_name = service_name(&config_dir)?;
        SERVICE_CONTEXT
            .set(ServiceContext {
                config_dir,
                service_name: service_name.clone(),
            })
            .map_err(|_| anyhow::anyhow!("Windows service context was already initialized"))?;

        let mut name = wide(OsStr::new(&service_name));
        let mut table = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: name.as_mut_ptr(),
                lpServiceProc: Some(service_main),
            },
            SERVICE_TABLE_ENTRYW::default(),
        ];
        if unsafe { StartServiceCtrlDispatcherW(table.as_mut_ptr()) } == 0 {
            return Err(io::Error::last_os_error()).context(
                "cannot connect Developer Agent to Windows Service Control Manager; this entrypoint must be launched by SCM",
            );
        }
        Ok(())
    }

    #[cfg(test)]
    mod lifecycle_tests {
        use super::*;

        #[test]
        fn proxy_dns_accepts_live_records_and_rejects_failure_or_invalid_targets() {
            let value = serde_json::json!({"Status":0,"TC":false,"Answer":[
                {"type":33,"data":"0 1 7844 region1.v2.argotunnel.com."},
                {"type":5,"data":"ignored.example"}]});
            let answers = dns_answers(&value, 33).unwrap();
            assert_eq!(answers.len(), 1);
            assert_eq!(
                parse_edge_service(&answers[0]).unwrap(),
                ("region1.v2.argotunnel.com".into(), 7844)
            );
            assert!(dns_answers(&serde_json::json!({"Status":2}), 33).is_err());
            assert!(dns_answers(&serde_json::json!({"Status":0,"TC":true}), 33).is_err());
            assert!(parse_edge_service("0 1 7844 attacker.example.").is_err());
            assert!(parse_edge_service("0 1 0 region1.v2.argotunnel.com.").is_err());
        }

        #[tokio::test]
        async fn explicit_doh_uses_selected_path_and_builds_connector_args() {
            use crate::execution_target::InstanceSettings;
            use crate::network::{ManualProxySettings, NetworkMode, ProxyScheme};

            let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            fs::create_dir_all(&root).unwrap();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let mut request_lines = Vec::new();
                // First SRV attempt returns a failure. Both following attempts
                // complete SRV, A and AAAA discovery through their selected path.
                for attempt in 0..7 {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut request = tokio::io::BufReader::new(&mut stream);
                    use tokio::io::AsyncBufReadExt as _;
                    let mut line = String::new();
                    request.read_line(&mut line).await.unwrap();
                    request_lines.push(line.clone());
                    let mut header = String::new();
                    loop {
                        header.clear();
                        if request.read_line(&mut header).await.unwrap() == 0 || header == "\r\n" {
                            break;
                        }
                    }
                    let body = if attempt == 0 {
                        serde_json::json!({"Status":0,"TC":true})
                    } else if line.contains("type=SRV") {
                        serde_json::json!({"Status":0,"Answer":[{"type":33,"data":"0 0 7844 region1.v2.argotunnel.com."}]})
                    } else if line.contains("type=AAAA") {
                        serde_json::json!({"Status":0,"Answer":[{"type":28,"data":"2001:db8::1"}]})
                    } else {
                        assert!(line.contains("type=A"));
                        serde_json::json!({"Status":0,"Answer":[{"type":1,"data":"192.0.2.1"}]})
                    }.to_string();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    stream.write_all(response.as_bytes()).await.unwrap();
                }
                request_lines
            });
            let mut settings = InstanceSettings::default();
            settings.network.mode = NetworkMode::Direct;
            settings.network.manual = Some(ManualProxySettings {
                scheme: ProxyScheme::Http,
                host: "127.0.0.1".into(),
                port: address.port(),
                username: None,
                bypass: vec![],
            });
            settings.save(&root).unwrap();
            let endpoint = format!("http://{address}/dns-query");
            let error = discover_explicit_edges(&root, NetworkMode::Direct, &endpoint)
                .await
                .unwrap_err();
            assert_eq!(
                format!("{error:#}"),
                "SRV DoH response: DNS answer was truncated"
            );
            let direct_edges = discover_explicit_edges(&root, NetworkMode::Direct, &endpoint)
                .await
                .unwrap();
            assert_eq!(direct_edges, ["192.0.2.1:7844", "[2001:db8::1]:7844"]);
            let direct = connector_command(
                Path::new("cloudflared.exe"),
                &root,
                &direct_edges,
                crate::network::cloudflared_protocol(&root).unwrap(),
                crate::network::tunnel_edge_proxy(&root).unwrap(),
            );
            assert_eq!(
                direct.get_envs().collect::<Vec<_>>(),
                [(OsStr::new("TUNNEL_EDGE_PROXY"), None)]
            );
            let args = direct.get_args().collect::<Vec<_>>();
            let explicit_edges = args
                .windows(2)
                .filter(|pair| pair[0] == "--edge")
                .map(|pair| pair[1])
                .collect::<Vec<_>>();
            assert_eq!(
                explicit_edges,
                [
                    OsStr::new("192.0.2.1:7844"),
                    OsStr::new("[2001:db8::1]:7844")
                ]
            );

            settings.network.mode = NetworkMode::Manual;
            settings.save(&root).unwrap();
            let manual_edges = discover_explicit_edges(
                &root,
                NetworkMode::Manual,
                "http://fixture.invalid/dns-query",
            )
            .await
            .unwrap();
            assert_eq!(manual_edges, direct_edges);
            let manual = connector_command(
                Path::new("cloudflared.exe"),
                &root,
                &manual_edges,
                crate::network::cloudflared_protocol(&root).unwrap(),
                crate::network::tunnel_edge_proxy(&root).unwrap(),
            );
            let manual_proxy = format!("http://{address}");
            assert_eq!(
                manual.get_envs().collect::<Vec<_>>(),
                [(
                    OsStr::new("TUNNEL_EDGE_PROXY"),
                    Some(OsStr::new(&manual_proxy))
                )]
            );
            assert!(
                manual
                    .get_args()
                    .collect::<Vec<_>>()
                    .windows(2)
                    .any(|pair| pair == ["--protocol", "http2"])
            );
            assert!(
                discover_explicit_edges(&root, NetworkMode::System, "invalid URL")
                    .await
                    .unwrap()
                    .is_empty()
            );

            let requests = server.await.unwrap();
            assert!(
                requests[..4]
                    .iter()
                    .all(|line| line.starts_with("GET /dns-query?"))
            );
            assert!(
                requests[4..]
                    .iter()
                    .all(|line| line.starts_with("GET http://fixture.invalid/dns-query?"))
            );
            fs::remove_dir_all(root).unwrap();
        }

        #[tokio::test]
        #[ignore = "requires live direct access to the Cloudflare DoH endpoint"]
        async fn live_direct_doh_resolves_current_edges() {
            use crate::execution_target::InstanceSettings;
            use crate::network::NetworkMode;

            let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            fs::create_dir_all(&root).unwrap();
            let mut settings = InstanceSettings::default();
            settings.network.mode = NetworkMode::Direct;
            settings.save(&root).unwrap();
            if let Some(config) = std::env::var_os("DEVELOPER_LIVE_DOH_CONFIG_DIR") {
                let receipt = Path::new("components/active/node-runtime.json");
                fs::create_dir_all(root.join(receipt.parent().unwrap())).unwrap();
                fs::copy(PathBuf::from(config).join(receipt), root.join(receipt)).unwrap();
            }
            let result = discover_explicit_edges(&root, NetworkMode::Direct, CLOUDFLARE_DOH).await;
            fs::remove_dir_all(root).unwrap();
            assert!(!result.unwrap().is_empty());
        }

        #[test]
        fn connector_failure_evidence_is_bounded_and_actionable() {
            let file = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            let mut log = vec![b'x'; 16_384];
            log.extend_from_slice(b"ERR dial tcp: i/o timeout Authorization: private-token");
            fs::write(&file, log).unwrap();
            let tail = connector_log_tail(&file);
            assert_eq!(tail.len(), 8192);
            let (message, blocked) = connector_exit_cause(&tail);
            assert_eq!(message, "Cloudflare edge connection timed out");
            assert!(!blocked);
            assert_eq!(
                connector_exit_cause(
                    "provided tunnel token is not valid https://example.invalid/private-token"
                ),
                ("Cloudflare rejected the Tunnel token or secret", true)
            );
            fs::remove_file(file).unwrap();
        }

        #[tokio::test]
        async fn agent_pipe_rejects_a_second_owner() {
            let pipe = pipe_name(&format!("test-{}", uuid::Uuid::new_v4().simple())).unwrap();
            let _owner = create_pipe_server(&pipe, true).unwrap();
            assert!(create_pipe_server(&pipe, true).is_err());
        }

        #[test]
        fn local_runtime_health_is_independent_of_public_mcp_failure() {
            let mut health = serde_json::json!({"state":"online", "layers":{
                "agent":{"state":"degraded"}, "mcp":{"state":"offline"},
                "tunnel":{"state":"offline"}}});
            merge_local_health(
                &mut health,
                true,
                &TunnelSnapshot {
                    state: TunnelState::Failed,
                    pid: None,
                    message: Some(
                        "Waiting for network/proxy; automatic recovery is active.".into(),
                    ),
                },
            );
            assert_eq!(health["layers"]["agent"]["state"], "ready");
            assert_eq!(health["layers"]["runner"]["state"], "ready");
            assert_eq!(health["layers"]["mcp"]["state"], "offline");
            assert_eq!(health["state"], "degraded");
        }

        #[tokio::test]
        async fn cancelled_supervision_does_not_launch_or_wait_for_network() {
            let config = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            let tunnel = Arc::new(Mutex::new(TunnelManager::new(config.clone())));
            let shutdown = CancellationToken::new();
            shutdown.cancel();
            supervise_tunnel(config, Arc::clone(&tunnel), shutdown)
                .await
                .unwrap();
            assert!(tunnel.lock().unwrap().child.is_none());
        }
    }
}
#[cfg(windows)]
pub(crate) fn generation_control_token(config_dir: &std::path::Path) -> Result<String> {
    windows::load_or_create_control_token(config_dir)
}

#[cfg(windows)]
pub(crate) fn generation_token_matches(expected: &str, actual: &str) -> bool {
    token_matches(expected, actual)
}

#[cfg(windows)]
pub(crate) fn restart_blockers(runner: &crate::server::Runner) -> (usize, usize) {
    windows::real_runner_work(runner)
}

#[cfg(windows)]
pub(crate) fn request_desktop_restart(config_dir: &Path) -> Result<()> {
    let desktop = crate::resource_resolver::Resolver::new(config_dir).startup("core.desktop")?;
    std::process::Command::new(&desktop.path)
        .arg("--config-dir")
        .arg(config_dir)
        .arg("--restart-runner")
        .spawn()
        .with_context(|| {
            format!(
                "cannot activate verified Developer Desktop {}",
                desktop.path.display()
            )
        })?;
    Ok(())
}

#[cfg(windows)]
pub(crate) use windows::{Host, apply_owner_credentials, is_cli, run_cli};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_actions_have_stable_wire_names() {
        for (action, expected) in [
            (ControlAction::Status, "\"status\""),
            (ControlAction::ReconnectTunnel, "\"reconnect_tunnel\""),
            (ControlAction::RestartAgent, "\"restart_agent\""),
            (ControlAction::NetworkStatus, "\"network_status\""),
            (ControlAction::NetworkApply, "\"network_apply\""),
            (ControlAction::NetworkTest, "\"network_test\""),
            (ControlAction::ConnectionHealth, "\"connection_health\""),
            (ControlAction::CloudflareProfiles, "\"cloudflare_profiles\""),
            (
                ControlAction::CloudflareProfileActivate,
                "\"cloudflare_profile_activate\"",
            ),
            (
                ControlAction::ReconcileRemoteRelease,
                "\"reconcile_remote_release\"",
            ),
            (ControlAction::RemoteAccessApply, "\"remote_access_apply\""),
        ] {
            assert_eq!(serde_json::to_string(&action).unwrap(), expected);
        }
    }

    #[test]
    fn stable_public_health_requires_every_remote_layer_ready() {
        let mut health = serde_json::json!({
            "runner":"arsha",
            "remote_configured":true,
            "state":"online",
            "layers":{}
        });
        for layer in [
            "agent", "runner", "edge", "tunnel", "auth", "mcp", "network",
        ] {
            health["layers"][layer] = serde_json::json!({"state":"ready"});
        }
        assert!(connection_health_ready(&health, "arsha"));
        assert!(health["layers"].get("runtime").is_none());
        health["layers"]["mcp"]["state"] = serde_json::json!("degraded");
        assert!(!connection_health_ready(&health, "arsha"));
        health["layers"]["mcp"]["state"] = serde_json::json!("ready");
        assert!(!connection_health_ready(&health, "other"));
        health["layers"].as_object_mut().unwrap().remove("network");
        assert!(!connection_health_ready(&health, "arsha"));
    }

    #[test]
    fn token_comparison_requires_exact_value_and_length() {
        assert!(token_matches("abc123", "abc123"));
        assert!(!token_matches("abc123", "abc124"));
        assert!(!token_matches("abc123", "abc1234"));
    }
}
