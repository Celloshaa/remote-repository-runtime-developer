//! Machine-scoped application HTTP proxy policy and diagnostics.
//!
//! This module owns Developer's explicit host proxy policy. Application/control-plane HTTP uses
//! it directly; the Windows Agent also projects Manual mode into the patched Cloudflare edge
//! dialer. WSL networking remains distribution-owned.
//! Non-secret preferences live in instance-settings.json; the optional proxy password lives in
//! the existing Vault.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

const PROXY_CREDENTIAL_ID: &str = "network.proxy.password";
#[cfg(any(windows, test))]
const PROXY_CREDENTIAL_PROVIDER: &str = "network";
#[cfg(any(windows, test))]
const PROXY_CREDENTIAL_LABEL: &str = "Developer manual proxy password";
const LOOPBACK_BYPASS: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkMode {
    #[default]
    System,
    Direct,
    Manual,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TunnelProtocol {
    #[default]
    Auto,
    Http2,
    Quic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyScheme {
    Http,
    Https,
}

impl ProxyScheme {
    fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualProxySettings {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default)]
    pub bypass: Vec<String>,
}

impl ManualProxySettings {
    fn validate(&self) -> Result<()> {
        if self.host.is_empty()
            || self.host.trim() != self.host
            || self.host.chars().any(char::is_control)
            || self.host.contains(['/', '@'])
            || self.port == 0
        {
            bail!("manual proxy requires a valid host and nonzero port");
        }
        if self
            .username
            .as_deref()
            .is_some_and(|value| value.trim() != value || value.chars().any(char::is_control))
        {
            bail!("manual proxy username contains invalid whitespace or control characters");
        }
        for entry in &self.bypass {
            if entry.is_empty()
                || entry.trim() != entry
                || entry.chars().any(char::is_control)
                || entry.contains("://")
            {
                bail!("proxy bypass entries must be host, domain, IP, CIDR, or * values");
            }
        }
        let _ = proxy_url(self)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSettings {
    #[serde(default)]
    pub mode: NetworkMode,
    #[serde(default)]
    pub tunnel_protocol: TunnelProtocol,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<ManualProxySettings>,
}

impl NetworkSettings {
    pub fn validate(&self) -> Result<()> {
        if self.mode == NetworkMode::Manual {
            self.manual
                .as_ref()
                .context("manual proxy mode requires proxy settings")?
                .validate()?;
            if self.tunnel_protocol == TunnelProtocol::Quic {
                bail!(
                    "QUIC Tunnel transport is unavailable with a manual TCP proxy; use Auto or HTTP/2"
                );
            }
        } else if let Some(manual) = &self.manual {
            // Preserve an inactive manual profile for easy switching back, but keep it valid.
            manual.validate()?;
        }
        Ok(())
    }
}

#[cfg(any(windows, test))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkMutation {
    pub mode: NetworkMode,
    #[serde(default)]
    pub tunnel_protocol: TunnelProtocol,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<ManualProxySettings>,
    #[serde(default)]
    pub preserve_manual: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default)]
    pub clear_password: bool,
}

#[cfg(any(windows, test))]
impl NetworkMutation {
    fn validate(&self) -> Result<()> {
        NetworkSettings {
            mode: self.mode,
            tunnel_protocol: self.tunnel_protocol,
            manual: self.manual.clone(),
        }
        .validate()?;
        if self.password.is_some() && self.clear_password {
            bail!("proxy password cannot be set and cleared in the same operation");
        }
        if let Some(password) = &self.password {
            if password.is_empty() || password.len() > 4096 || password.contains('\0') {
                bail!("proxy password is invalid");
            }
            if self
                .manual
                .as_ref()
                .and_then(|manual| manual.username.as_deref())
                .is_none()
            {
                bail!("proxy username is required when saving a proxy password");
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualProxyView {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub bypass: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    pub authentication_configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSnapshot {
    pub mode: NetworkMode,
    pub tunnel_protocol: TunnelProtocol,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual: Option<ManualProxyView>,
    pub mutation_scope: String,
    pub application_http: String,
    pub tunnel_transport: String,
    pub wsl_networking: String,
    pub test_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkTestState {
    Ready,
    Failed,
    NotApplicable,
    NotConfigured,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkTestLayer {
    pub state: NetworkTestState,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkTestResult {
    pub mode: NetworkMode,
    pub application_http: NetworkTestLayer,
    pub windows_host: NetworkTestLayer,
    pub wsl: NetworkTestLayer,
    pub tunnel: NetworkTestLayer,
}

fn proxy_url(settings: &ManualProxySettings) -> Result<reqwest::Url> {
    let host = if settings.host.contains(':')
        && !settings.host.starts_with('[')
        && !settings.host.ends_with(']')
    {
        format!("[{}]", settings.host)
    } else {
        settings.host.clone()
    };
    let value = format!("{}://{}:{}", settings.scheme.as_str(), host, settings.port);
    let url = reqwest::Url::parse(&value).context("manual proxy URL is invalid")?;
    if url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || !matches!(url.path(), "" | "/")
        || url.query().is_some()
        || url.fragment().is_some()
    {
        bail!("manual proxy must contain only scheme, host, and port");
    }
    Ok(url)
}

fn effective_bypass(settings: &ManualProxySettings) -> String {
    let mut entries = BTreeSet::new();
    for entry in LOOPBACK_BYPASS {
        entries.insert(entry.to_string());
    }
    for entry in &settings.bypass {
        entries.insert(entry.clone());
    }
    entries.into_iter().collect::<Vec<_>>().join(",")
}

pub(crate) struct BrowserProxyPolicy {
    pub(crate) server: String,
    pub(crate) bypass: String,
    pub(crate) username: Option<String>,
    pub(crate) password: Option<String>,
}

pub(crate) fn browser_proxy_policy(config_dir: &Path) -> Result<BrowserProxyPolicy> {
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?.network;
    settings.validate()?;
    #[cfg(target_os = "linux")]
    if settings.mode == NetworkMode::Direct {
        return Ok(BrowserProxyPolicy {
            server: "direct://".into(),
            bypass: String::new(),
            username: None,
            password: None,
        });
    }
    if settings.mode != NetworkMode::Manual {
        bail!("configured Browser proxy is unavailable");
    }
    let manual = settings
        .manual
        .as_ref()
        .context("configured Browser proxy is unavailable")?;
    let mut server = proxy_url(manual)?.to_string();
    if server.ends_with('/') {
        server.pop();
    }
    let username = manual.username.clone();
    let password = match username.as_ref() {
        Some(_) => {
            if !crate::vault::contains(config_dir, PROXY_CREDENTIAL_ID)? {
                bail!("configured Browser proxy authentication is unavailable");
            }
            Some(crate::vault::read(config_dir, PROXY_CREDENTIAL_ID)?)
        }
        None => None,
    };
    Ok(BrowserProxyPolicy {
        server,
        bypass: effective_bypass(manual),
        username,
        password,
    })
}

pub fn client_builder(config_dir: &Path) -> Result<reqwest::ClientBuilder> {
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?.network;
    settings.validate()?;
    client_builder_for(config_dir, &settings)
}

pub fn mcp_client_builder(config_dir: &Path) -> Result<reqwest::ClientBuilder> {
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?.network;
    settings.validate()?;
    let builder = reqwest::Client::builder();
    match settings.mode {
        NetworkMode::System => Ok(builder),
        NetworkMode::Direct => Ok(builder.no_proxy()),
        NetworkMode::Manual => {
            let manual = settings
                .manual
                .as_ref()
                .context("manual proxy mode requires proxy settings")?;
            let mut proxy = reqwest::Proxy::all(proxy_url(manual)?.as_str())?
                .no_proxy(reqwest::NoProxy::from_string(&effective_bypass(manual)));
            if let Some(username) = manual.username.as_deref()
                && crate::vault::contains(config_dir, PROXY_CREDENTIAL_ID)?
            {
                let password = crate::vault::read(config_dir, PROXY_CREDENTIAL_ID)?;
                proxy = proxy.basic_auth(username, &password);
            }
            Ok(builder.proxy(proxy))
        }
    }
}

fn client_builder_for(
    config_dir: &Path,
    settings: &NetworkSettings,
) -> Result<reqwest::ClientBuilder> {
    let builder = reqwest::Client::builder();
    match settings.mode {
        NetworkMode::System => Ok(builder),
        NetworkMode::Direct => Ok(builder.no_proxy()),
        NetworkMode::Manual => {
            let manual = settings
                .manual
                .as_ref()
                .context("manual proxy mode requires proxy settings")?;
            let mut proxy = reqwest::Proxy::all(proxy_url(manual)?.as_str())?
                .no_proxy(reqwest::NoProxy::from_string(&effective_bypass(manual)));
            if let Some(username) = manual.username.as_deref()
                && crate::vault::contains(config_dir, PROXY_CREDENTIAL_ID)?
            {
                let password = crate::vault::read(config_dir, PROXY_CREDENTIAL_ID)?;
                proxy = proxy.basic_auth(username, &password);
            }
            Ok(builder.proxy(proxy))
        }
    }
}

#[cfg(any(windows, test))]
pub fn tunnel_edge_proxy(config_dir: &Path) -> Result<Option<String>> {
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?.network;
    settings.validate()?;
    if settings.mode != NetworkMode::Manual {
        return Ok(None);
    }
    let manual = settings
        .manual
        .as_ref()
        .context("manual proxy mode requires proxy settings")?;
    let mut url = proxy_url(manual)?;
    if let Some(username) = manual.username.as_deref()
        && crate::vault::contains(config_dir, PROXY_CREDENTIAL_ID)?
    {
        let password = crate::vault::read(config_dir, PROXY_CREDENTIAL_ID)?;
        url.set_username(username).map_err(|_| {
            anyhow::anyhow!("manual proxy username cannot be encoded for Tunnel transport")
        })?;
        url.set_password(Some(&password)).map_err(|_| {
            anyhow::anyhow!("manual proxy password cannot be encoded for Tunnel transport")
        })?;
    }
    let mut value = url.to_string();
    if value.ends_with('/') {
        value.pop();
    }
    Ok(Some(value))
}

#[cfg(any(windows, test))]
pub fn cloudflared_protocol(config_dir: &Path) -> Result<Option<&'static str>> {
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?.network;
    settings.validate()?;
    if settings.mode == NetworkMode::Manual {
        return Ok(Some("http2"));
    }
    Ok(match settings.tunnel_protocol {
        TunnelProtocol::Auto => None,
        TunnelProtocol::Http2 => Some("http2"),
        TunnelProtocol::Quic => Some("quic"),
    })
}
pub fn snapshot(config_dir: &Path) -> Result<NetworkSnapshot> {
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?.network;
    settings.validate()?;
    let credential_saved = crate::vault::contains(config_dir, PROXY_CREDENTIAL_ID)?;
    let manual = settings.manual.as_ref().map(|manual| ManualProxyView {
        scheme: manual.scheme,
        host: manual.host.clone(),
        port: manual.port,
        username: manual.username.clone(),
        bypass: manual.bypass.clone(),
        authentication_configured: manual.username.is_some() && credential_saved,
    });
    Ok(NetworkSnapshot {
        mode: settings.mode,
        tunnel_protocol: settings.tunnel_protocol,
        manual,
        mutation_scope: "local_agent_only".into(),
        application_http: "developer_http_control_plane_and_remote_mcp".into(),
        tunnel_transport: "manual_proxy_projected_to_agent_owned_cloudflared_on_reconnect".into(),
        wsl_networking: "separate_distribution_owned_network".into(),
        test_available: true,
    })
}

#[cfg(any(windows, test))]
pub fn apply_local(config_dir: &Path, mut mutation: NetworkMutation) -> Result<NetworkSnapshot> {
    let mut settings = crate::execution_target::InstanceSettings::load(config_dir)?;
    if mutation.preserve_manual {
        if mutation.manual.is_some() {
            bail!("network mutation cannot replace and preserve the manual proxy at the same time");
        }
        mutation.manual = settings.network.manual.clone();
    }
    mutation.validate()?;

    if let Some(password) = mutation.password.as_deref() {
        crate::vault::set_owner_value(
            config_dir,
            PROXY_CREDENTIAL_ID,
            PROXY_CREDENTIAL_PROVIDER,
            PROXY_CREDENTIAL_LABEL,
            password.as_bytes(),
        )?;
    } else if mutation.clear_password {
        crate::vault::remove_owner_value(config_dir, PROXY_CREDENTIAL_ID)?;
    }

    settings.network = NetworkSettings {
        mode: mutation.mode,
        tunnel_protocol: mutation.tunnel_protocol,
        manual: mutation.manual,
    };
    settings.save(config_dir)?;
    snapshot(config_dir)
}

/// Secret-free transport evidence for owner and model diagnostics. No URL, proxy host,
/// username, password, HTTP header or raw provider error crosses this boundary.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct TransportFailure {
    pub layer: &'static str,
    pub kind: &'static str,
    pub proxy_mode: NetworkMode,
    pub message: &'static str,
}

impl std::fmt::Display for TransportFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message)
    }
}
impl std::error::Error for TransportFailure {}

pub(crate) fn transport_failure(config_dir: &Path, kind: &'static str) -> TransportFailure {
    let mode = crate::execution_target::InstanceSettings::load(config_dir)
        .map(|settings| settings.network.mode)
        .unwrap_or_default();
    TransportFailure {
        layer: "application_http",
        kind,
        proxy_mode: mode,
        message: match kind {
            "proxy_authentication" => "The configured HTTP proxy rejected authentication.",
            "timeout" => "Application HTTP timed out using the configured proxy mode.",
            "connection" => {
                "Application HTTP could not connect using the configured proxy mode; proxy and destination reachability require diagnosis."
            }
            "http_status" => "The application HTTP destination rejected the request.",
            _ => "The remote MCP HTTP transport failed using the configured proxy mode.",
        },
    }
}

pub(crate) fn classify_http_error(config_dir: &Path, error: &reqwest::Error) -> TransportFailure {
    let kind = if error.status().is_some_and(|status| status.as_u16() == 407) {
        "proxy_authentication"
    } else if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connection"
    } else if error.status().is_some() {
        "http_status"
    } else {
        "transport"
    };
    transport_failure(config_dir, kind)
}

// Preserve protocol/application errors; only typed HTTP failures become network evidence.
pub(crate) fn classify_mcp_error(config_dir: &Path, error: anyhow::Error) -> anyhow::Error {
    fn classify(
        config: &Path,
        cause: &(dyn std::error::Error + 'static),
    ) -> Option<TransportFailure> {
        use rmcp::service::{ClientInitializeError, ServiceError};
        use rmcp::transport::streamable_http_client::StreamableHttpError;
        if let Some(http) = cause.downcast_ref::<reqwest::Error>() {
            let kind = if http.status().is_some_and(|status| status.as_u16() == 407) {
                "proxy_authentication"
            } else if http.is_timeout() {
                "timeout"
            } else if http.is_connect() {
                "connection"
            } else if http.status().is_some() {
                "http_status"
            } else {
                "transport"
            };
            return Some(transport_failure(config, kind));
        }
        // rmcp's typed wrapper fields are not all std::error::source links.
        if let Some(ClientInitializeError::TransportError { error, .. }) =
            cause.downcast_ref::<ClientInitializeError>()
        {
            return classify(config, error.error.as_ref());
        }
        if let Some(ServiceError::TransportSend(error)) = cause.downcast_ref::<ServiceError>() {
            return classify(config, error.error.as_ref());
        }
        if let Some(StreamableHttpError::Client(error)) =
            cause.downcast_ref::<StreamableHttpError<reqwest::Error>>()
        {
            return classify(config, error);
        }
        cause.source().and_then(|source| classify(config, source))
    }
    for cause in error.chain() {
        if let Some(failure) = classify(config_dir, cause) {
            return failure.into();
        }
    }
    error
}

fn request_failure(config_dir: &Path, error: &reqwest::Error) -> NetworkTestLayer {
    let failure = classify_http_error(config_dir, error);
    NetworkTestLayer {
        state: NetworkTestState::Failed,
        message: failure.message.into(),
    }
}

async fn application_http_test(config_dir: &Path) -> NetworkTestLayer {
    let install = match crate::observability::install(config_dir) {
        Ok(install) => install,
        Err(_) => {
            return NetworkTestLayer {
                state: NetworkTestState::NotConfigured,
                message: "Developer remote origin is not configured.".into(),
            };
        }
    };
    let Some(public_origin) = install.public_origin.as_deref() else {
        return NetworkTestLayer {
            state: NetworkTestState::NotConfigured,
            message: "Developer remote origin is not configured.".into(),
        };
    };
    let client = match client_builder(config_dir).and_then(|builder| {
        builder
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(Into::into)
    }) {
        Ok(client) => client,
        Err(_) => {
            return NetworkTestLayer {
                state: NetworkTestState::Failed,
                message: "The configured application HTTP proxy settings are invalid.".into(),
            };
        }
    };
    match client.get(public_origin).send().await {
        Ok(response) if response.status().as_u16() == 407 => NetworkTestLayer {
            state: NetworkTestState::Failed,
            message: transport_failure(config_dir, "proxy_authentication")
                .message
                .into(),
        },
        Ok(response) => NetworkTestLayer {
            state: NetworkTestState::Ready,
            message: format!(
                "Application HTTP reached the configured remote origin (HTTP {}).",
                response.status().as_u16()
            ),
        },
        Err(error) => request_failure(config_dir, &error),
    }
}

#[cfg(any(windows, test))]
fn configured_wsl_distributions(config_dir: &Path) -> Result<Vec<String>> {
    use crate::execution_target::ExecutionTargetConfig;

    let settings = crate::execution_target::InstanceSettings::load(config_dir)?;
    let runtime = crate::core::runtime_config::RuntimeConfig::load_or_default(config_dir)?;
    let mut distributions = BTreeSet::new();
    if let Some(ExecutionTargetConfig::Wsl { distribution }) = settings.default_execution_target {
        distributions.insert(distribution);
    }
    for project in runtime.projects.values() {
        if let Some(ExecutionTargetConfig::Wsl { distribution }) = &project.execution_target {
            distributions.insert(distribution.clone());
        }
    }
    Ok(distributions.into_iter().collect())
}

#[cfg(windows)]
async fn wsl_test(config_dir: &Path) -> NetworkTestLayer {
    let distributions = match configured_wsl_distributions(config_dir) {
        Ok(distributions) => distributions,
        Err(_) => {
            return NetworkTestLayer {
                state: NetworkTestState::Unavailable,
                message: "WSL network context could not be read.".into(),
            };
        }
    };
    if distributions.is_empty() {
        return NetworkTestLayer {
            state: NetworkTestState::NotApplicable,
            message: "No configured repository currently uses WSL; WSL networking was not tested."
                .into(),
        };
    }
    let host = crate::observability::install(config_dir)
        .ok()
        .and_then(|install| install.public_origin)
        .and_then(|origin| reqwest::Url::parse(&origin).ok())
        .and_then(|url| url.host_str().map(str::to_owned));
    let Some(host) = host else {
        return NetworkTestLayer {
            state: NetworkTestState::NotConfigured,
            message: "Developer remote origin is not configured for a WSL DNS check.".into(),
        };
    };
    let mut ready = Vec::new();
    let mut unavailable = Vec::new();
    let mut failed = Vec::new();
    for distribution in distributions {
        let output = crate::execution_target::run_wsl_output(
            &distribution,
            [
                "sh",
                "-lc",
                "command -v getent >/dev/null 2>&1 || exit 127; getent ahosts \"$1\" >/dev/null 2>&1",
                "developer-network-test",
                &host,
            ],
        )
        .await;
        match output {
            Ok(output) if output.status.success() => ready.push(distribution),
            Ok(output) if output.status.code() == Some(127) => unavailable.push(distribution),
            Ok(_) | Err(_) => failed.push(distribution),
        }
    }
    if !failed.is_empty() {
        return NetworkTestLayer {
            state: NetworkTestState::Failed,
            message: format!(
                "WSL distribution(s) {} could not resolve the configured remote host or run the independent check. This is separate from Windows application HTTP proxy routing.",
                failed.join(", ")
            ),
        };
    }
    if !unavailable.is_empty() {
        return NetworkTestLayer {
            state: NetworkTestState::Unavailable,
            message: format!(
                "WSL distribution(s) {} do not provide the DNS check used by Developer; their network was not changed or inferred from the Windows proxy setting.",
                unavailable.join(", ")
            ),
        };
    }
    NetworkTestLayer {
        state: NetworkTestState::Ready,
        message: format!(
            "WSL distribution(s) {} resolved the configured remote host using their own network stacks.",
            ready.join(", ")
        ),
    }
}

#[cfg(not(windows))]
async fn wsl_test(_config_dir: &Path) -> NetworkTestLayer {
    NetworkTestLayer {
        state: NetworkTestState::NotApplicable,
        message: "WSL networking is available only on the Windows host.".into(),
    }
}

pub async fn test(config_dir: &Path) -> NetworkTestResult {
    let mode = crate::execution_target::InstanceSettings::load(config_dir)
        .map(|settings| settings.network.mode)
        .unwrap_or_default();
    let application_http = application_http_test(config_dir).await;
    let windows_host = if cfg!(windows) {
        NetworkTestLayer {
            state: application_http.state.clone(),
            message: "Windows host application HTTP uses the configured Developer proxy mode."
                .into(),
        }
    } else {
        NetworkTestLayer {
            state: NetworkTestState::NotApplicable,
            message: "Windows host diagnostics are not available on this platform.".into(),
        }
    };
    let wsl = wsl_test(config_dir).await;
    NetworkTestResult {
        mode,
        application_http,
        windows_host,
        wsl,
        tunnel: NetworkTestLayer {
            state: NetworkTestState::NotApplicable,
            message: "Cloudflare Tunnel remains Agent-owned; when Developer proxy mode is Manual, the same explicit proxy is projected into the signed proxy-aware cloudflared edge dialer.".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("developer-network-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_direct_browser_uses_direct_policy_without_proxy_credentials() {
        let root = root();
        let mut settings = crate::execution_target::InstanceSettings::default();
        settings.network.mode = NetworkMode::Direct;
        settings.save(&root).unwrap();
        let policy = browser_proxy_policy(&root).unwrap();
        assert_eq!(policy.server, "direct://");
        assert!(policy.username.is_none() && policy.password.is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn proxy_failure_is_shared_secret_free_model_and_owner_evidence() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let root = root();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let mut settings = crate::execution_target::InstanceSettings::default();
        settings.network.mode = NetworkMode::Manual;
        settings.network.manual = Some(ManualProxySettings {
            scheme: ProxyScheme::Http,
            host: "127.0.0.1".into(),
            port: address.port(),
            username: None,
            bypass: vec![],
        });
        settings.save(&root).unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 4096];
            let _ = socket.read(&mut request).await.unwrap();
            socket.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap();
        });
        let error = mcp_client_builder(&root)
            .unwrap()
            .build()
            .unwrap()
            .get("http://fixture.invalid/SYNTHETIC_PRIVATE_TOKEN")
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap_err();
        let transport = rmcp::transport::DynamicTransportError::from_parts(
            "streamable_http",
            std::any::TypeId::of::<reqwest::Client>(),
            Box::new(rmcp::transport::streamable_http_client::StreamableHttpError::Client(error)),
        );
        let wrapped = rmcp::service::ClientInitializeError::TransportError {
            error: transport,
            context: "initialize".into(),
        };
        let failure = classify_mcp_error(&root, anyhow::Error::new(wrapped));
        let result = crate::mcp::internal_tool_error(&failure);
        let value = &result["structuredContent"]["details"]["diagnostic"];
        assert_eq!(value["layer"], "application_http");
        assert_eq!(value["kind"], "proxy_authentication");
        assert_eq!(value["proxy_mode"], "manual");
        let encoded = serde_json::to_string(&result).unwrap();
        assert!(!encoded.contains("SYNTHETIC_PRIVATE_TOKEN"));
        assert!(!encoded.contains("fixture.invalid"));
        assert!(!encoded.contains("causes"));
        server.await.unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn provider_errors_are_not_reclassified_as_proxy_failures() {
        let root = root();
        let error = classify_mcp_error(&root, anyhow::anyhow!("provider rejected a tool argument"));
        assert!(error.downcast_ref::<TransportFailure>().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn modes_are_distinct_and_manual_keeps_loopback_bypass() {
        let root = root();
        let system = NetworkSettings::default();
        assert_eq!(system.mode, NetworkMode::System);
        let _ = client_builder_for(&root, &system).unwrap();

        let direct = NetworkSettings {
            mode: NetworkMode::Direct,
            tunnel_protocol: TunnelProtocol::Auto,
            manual: None,
        };
        let _ = client_builder_for(&root, &direct).unwrap();

        let manual = ManualProxySettings {
            scheme: ProxyScheme::Http,
            host: "proxy.example".into(),
            port: 8080,
            username: None,
            bypass: vec!["example.test".into()],
        };
        assert_eq!(
            effective_bypass(&manual),
            "127.0.0.1,::1,example.test,localhost"
        );
        let _ = client_builder_for(
            &root,
            &NetworkSettings {
                mode: NetworkMode::Manual,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: Some(manual),
            },
        )
        .unwrap();
    }

    #[test]
    fn wsl_diagnostics_include_machine_default_and_project_overrides() {
        let root = root();
        fs::write(
            root.join(crate::execution_target::INSTANCE_SETTINGS_FILE),
            br#"{
  "default_execution_target": { "kind": "wsl", "distribution": "Ubuntu" }
}"#,
        )
        .unwrap();
        fs::write(
            root.join(crate::core::runtime_config::FILE_NAME),
            br#"{
  "servers": {},
  "enabled_skills": [],
  "removed_skills": [],
  "projects": {
    "one": {
      "repository": "C:\\repo-one",
      "execution_target": { "kind": "wsl", "distribution": "Debian" }
    },
    "two": {
      "repository": "C:\\repo-two",
      "execution_target": { "kind": "native" }
    }
  }
}"#,
        )
        .unwrap();
        assert_eq!(
            configured_wsl_distributions(&root).unwrap(),
            vec!["Debian".to_string(), "Ubuntu".to_string()]
        );
    }

    #[test]
    fn mutation_never_serializes_proxy_password_into_instance_settings() {
        let root = root();
        let mutation = NetworkMutation {
            mode: NetworkMode::Manual,
            tunnel_protocol: TunnelProtocol::Auto,
            manual: Some(ManualProxySettings {
                scheme: ProxyScheme::Https,
                host: "proxy.example".into(),
                port: 8443,
                username: Some("alice".into()),
                bypass: vec!["internal.example".into()],
            }),
            preserve_manual: false,
            password: Some("secret-sentinel".into()),
            clear_password: false,
        };
        apply_local(&root, mutation).unwrap();
        let bytes = fs::read(root.join(crate::execution_target::INSTANCE_SETTINGS_FILE)).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(!text.contains("secret-sentinel"));
        assert!(crate::vault::contains(&root, PROXY_CREDENTIAL_ID).unwrap());
        assert_eq!(
            crate::vault::read(&root, PROXY_CREDENTIAL_ID).unwrap(),
            "secret-sentinel"
        );
        let encoded = serde_json::to_string(&snapshot(&root).unwrap()).unwrap();
        assert!(!encoded.contains("secret-sentinel"));
        assert!(encoded.contains("alice"));
    }

    #[test]
    fn tunnel_edge_proxy_projects_only_active_manual_mode() {
        let root = root();
        apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::Manual,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: Some(ManualProxySettings {
                    scheme: ProxyScheme::Http,
                    host: "127.0.0.1".into(),
                    port: 10808,
                    username: None,
                    bypass: Vec::new(),
                }),
                preserve_manual: false,
                password: None,
                clear_password: false,
            },
        )
        .unwrap();
        assert_eq!(
            tunnel_edge_proxy(&root).unwrap().as_deref(),
            Some("http://127.0.0.1:10808")
        );

        apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::Direct,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: None,
                preserve_manual: true,
                password: None,
                clear_password: false,
            },
        )
        .unwrap();
        assert_eq!(tunnel_edge_proxy(&root).unwrap(), None);
    }

    #[test]
    fn tunnel_edge_proxy_reads_auth_from_vault_without_exposing_it_in_snapshot() {
        let root = root();
        apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::Manual,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: Some(ManualProxySettings {
                    scheme: ProxyScheme::Https,
                    host: "proxy.example".into(),
                    port: 8443,
                    username: Some("alice@example.com".into()),
                    bypass: Vec::new(),
                }),
                preserve_manual: false,
                password: Some("s e/c?ret".into()),
                clear_password: false,
            },
        )
        .unwrap();
        let projected = tunnel_edge_proxy(&root).unwrap().unwrap();
        assert!(projected.starts_with("https://alice%40example.com:"));
        assert!(projected.ends_with("@proxy.example:8443"));
        assert!(!projected.contains("s e/c?ret"));

        let visible = serde_json::to_string(&snapshot(&root).unwrap()).unwrap();
        assert!(visible.contains("alice@example.com"));
        assert!(!visible.contains("s e/c?ret"));
    }

    #[tokio::test]
    async fn manual_routes_through_proxy_while_direct_does_not() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::time::Duration;

        let root = root();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let proxy = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut buffer = [0u8; 1024];
            loop {
                let read = stream.read(&mut buffer).unwrap();
                if read == 0 {
                    break;
                }
                bytes.extend_from_slice(&buffer[..read]);
                if bytes.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            stream
                .write_all(
                    b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .unwrap();
            String::from_utf8_lossy(&bytes).into_owned()
        });

        let manual = NetworkSettings {
            mode: NetworkMode::Manual,
            tunnel_protocol: TunnelProtocol::Auto,
            manual: Some(ManualProxySettings {
                scheme: ProxyScheme::Http,
                host: "127.0.0.1".into(),
                port,
                username: None,
                bypass: Vec::new(),
            }),
        };
        let response = client_builder_for(&root, &manual)
            .unwrap()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap()
            .get("http://developer-proxy-test.invalid/probe")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), reqwest::StatusCode::NO_CONTENT);
        let request = proxy.join().unwrap();
        assert!(request.contains("http://developer-proxy-test.invalid/probe"));

        let direct = NetworkSettings {
            mode: NetworkMode::Direct,
            tunnel_protocol: TunnelProtocol::Auto,
            manual: Some(manual.manual.unwrap()),
        };
        let result = client_builder_for(&root, &direct)
            .unwrap()
            .timeout(Duration::from_secs(2))
            .build()
            .unwrap()
            .get("http://developer-proxy-test.invalid/probe")
            .send()
            .await;
        assert!(
            result.is_err(),
            "direct mode unexpectedly reused the manual proxy"
        );
    }

    #[test]
    fn mode_switch_can_preserve_private_manual_profile() {
        let root = root();
        apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::Manual,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: Some(ManualProxySettings {
                    scheme: ProxyScheme::Https,
                    host: "proxy.example".into(),
                    port: 8443,
                    username: Some("alice".into()),
                    bypass: vec!["internal.example".into()],
                }),
                preserve_manual: false,
                password: Some("secret".into()),
                clear_password: false,
            },
        )
        .unwrap();

        let system = apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::System,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: None,
                preserve_manual: true,
                password: None,
                clear_password: false,
            },
        )
        .unwrap();
        assert_eq!(system.mode, NetworkMode::System);

        let stored = crate::execution_target::InstanceSettings::load(&root).unwrap();
        assert_eq!(
            stored
                .network
                .manual
                .as_ref()
                .and_then(|manual| manual.username.as_deref()),
            Some("alice")
        );

        let manual = apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::Manual,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: None,
                preserve_manual: true,
                password: None,
                clear_password: false,
            },
        )
        .unwrap();
        assert_eq!(manual.mode, NetworkMode::Manual);
        assert!(
            manual
                .manual
                .as_ref()
                .is_some_and(|proxy| proxy.authentication_configured)
        );
    }

    #[test]
    fn invalid_manual_proxy_and_password_combinations_are_rejected() {
        let root = root();
        let missing = NetworkMutation {
            mode: NetworkMode::Manual,
            tunnel_protocol: TunnelProtocol::Auto,
            manual: None,
            preserve_manual: false,
            password: None,
            clear_password: false,
        };
        assert!(apply_local(&root, missing).is_err());

        let password_without_user = NetworkMutation {
            mode: NetworkMode::Manual,
            tunnel_protocol: TunnelProtocol::Auto,
            manual: Some(ManualProxySettings {
                scheme: ProxyScheme::Http,
                host: "proxy.example".into(),
                port: 8080,
                username: None,
                bypass: Vec::new(),
            }),
            preserve_manual: false,
            password: Some("secret".into()),
            clear_password: false,
        };
        assert!(apply_local(&root, password_without_user).is_err());
    }

    #[test]
    fn tunnel_protocol_respects_owner_choice_and_manual_proxy_constraint() {
        let root = root();

        for (protocol, expected) in [
            (TunnelProtocol::Auto, None),
            (TunnelProtocol::Http2, Some("http2")),
            (TunnelProtocol::Quic, Some("quic")),
        ] {
            apply_local(
                &root,
                NetworkMutation {
                    mode: NetworkMode::Direct,
                    tunnel_protocol: protocol,
                    manual: None,
                    preserve_manual: false,
                    password: None,
                    clear_password: false,
                },
            )
            .unwrap();
            assert_eq!(cloudflared_protocol(&root).unwrap(), expected);
        }

        let manual = ManualProxySettings {
            scheme: ProxyScheme::Http,
            host: "127.0.0.1".into(),
            port: 8080,
            username: None,
            bypass: Vec::new(),
        };
        assert!(
            apply_local(
                &root,
                NetworkMutation {
                    mode: NetworkMode::Manual,
                    tunnel_protocol: TunnelProtocol::Quic,
                    manual: Some(manual.clone()),
                    preserve_manual: false,
                    password: None,
                    clear_password: false,
                },
            )
            .is_err()
        );
        apply_local(
            &root,
            NetworkMutation {
                mode: NetworkMode::Manual,
                tunnel_protocol: TunnelProtocol::Auto,
                manual: Some(manual),
                preserve_manual: false,
                password: None,
                clear_password: false,
            },
        )
        .unwrap();
        assert_eq!(cloudflared_protocol(&root).unwrap(), Some("http2"));
    }
}
