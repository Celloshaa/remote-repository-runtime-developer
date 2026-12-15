use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::{SinkExt, StreamExt, future::join_all};
use reqwest::header::{HeaderName, HeaderValue};
use rmcp::ServiceExt;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, CancelTaskParams, ClientCapabilities,
    ClientConfig, ContentBlock, ErrorCode, GetTaskParams, Implementation, Tool, UpdateTaskParams,
};
use rmcp::service::{Peer, RoleClient, RunningService, ServiceError};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{StreamableHttpClientTransport, TokioChildProcess};
use serde_json::{Value, json};
use tokio::sync::{Mutex, Notify};
use tokio_tungstenite::tungstenite::Message;
use tokio_util::sync::CancellationToken;

use crate::contract::{JsonObject, OpenRepositoryOutputToolsItem};
#[cfg(windows)]
use crate::core::runtime_config::ServerLifecycle;
use crate::core::runtime_config::{RuntimeConfig, ServerConfig};

#[derive(Debug)]
pub enum ExecutionFailure {
    Cancelled,
    Tool {
        code: crate::contract::ToolErrorContentCode,
        message: String,
        details: Option<crate::contract::JsonObject>,
    },
    Internal(anyhow::Error),
}

fn child_mcp_error_is_invalid_params(error: &rmcp::model::ErrorData) -> bool {
    if error.code == ErrorCode::INVALID_PARAMS {
        return true;
    }
    if error.code != ErrorCode::INTERNAL_ERROR {
        return false;
    }
    let Ok(Value::Array(issues)) = serde_json::from_str::<Value>(error.message.as_ref()) else {
        return false;
    };
    !issues.is_empty()
        && issues.iter().all(|issue| {
            issue.as_object().is_some_and(|issue| {
                issue.get("code").is_some_and(Value::is_string)
                    && issue.get("path").is_some_and(Value::is_array)
                    && issue.get("message").is_some_and(Value::is_string)
            })
        })
}

impl From<anyhow::Error> for ExecutionFailure {
    fn from(error: anyhow::Error) -> Self {
        Self::Internal(error)
    }
}

type ChildService = RunningService<RoleClient, ClientConfig>;

struct Child {
    pid: Option<u32>,
    peer: Peer<RoleClient>,
    service: Mutex<Option<ChildService>>,
}

impl Child {
    async fn close(&self) {
        const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
        let mut guard = self.service.lock().await;
        if let Some(mut service) = guard.take() {
            match service.close_with_timeout(CLOSE_TIMEOUT).await {
                Ok(Some(_)) => {}
                Ok(None) => {
                    eprintln!(
                        "MCP provider cleanup exceeded {:?}; service task was aborted",
                        CLOSE_TIMEOUT
                    );
                }
                Err(error) => {
                    eprintln!("MCP provider cleanup failed: {error}");
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ProviderStartupTiming {
    pub prepare_ms: u64,
    pub transport_ms: u64,
    pub initialize_ms: u64,
    pub tools_list_ms: u64,
    pub total_ms: u64,
}

#[derive(Clone, Debug)]
pub(crate) struct ProviderStartupFailure {
    provider: String,
    phase: &'static str,
    state: &'static str,
    elapsed_ms: u64,
}

impl ProviderStartupFailure {
    pub(crate) fn details(&self) -> JsonObject {
        json!({
            "provider": self.provider, "phase": self.phase, "state": self.state,
            "elapsed_ms": self.elapsed_ms,
        }).as_object().unwrap().clone()
    }
}

impl std::fmt::Display for ProviderStartupFailure {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Provider {:?} {} at {} after {} ms; other Developer capabilities remain available",
            self.provider, self.state, self.phase, self.elapsed_ms)
    }
}

impl std::error::Error for ProviderStartupFailure {}

#[derive(Debug)]
pub(crate) struct ProviderTestResult {
    pub tools: Vec<String>,
    pub startup_timing: ProviderStartupTiming,
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

struct ProviderReady {
    child: Arc<Child>,
    tools: Vec<Tool>,
    first_call_observed: AtomicBool,
}

#[derive(Clone)]
enum ProviderStartOutcome {
    Ready(Arc<ProviderReady>),
    Failed(String),
    StartupFailed(ProviderStartupFailure),
    #[cfg(target_os = "linux")]
    BrowserFailed(crate::linux_browser::StartupFailure),
}

impl ProviderStartOutcome {
    fn into_result(self) -> std::result::Result<Arc<ProviderReady>, ExecutionFailure> {
        match self {
            Self::Ready(ready) => Ok(ready),
            Self::Failed(message) => Err(anyhow!(message).into()),
            Self::StartupFailed(error) => Err(anyhow::Error::new(error).into()),
            #[cfg(target_os = "linux")]
            Self::BrowserFailed(error) => Err(anyhow::Error::new(error).into()),
        }
    }
}

struct ProviderStart {
    cancel: CancellationToken,
    notify: Notify,
    outcome: StdMutex<Option<ProviderStartOutcome>>,
}

impl ProviderStart {
    fn new() -> Self {
        Self {
            cancel: CancellationToken::new(),
            notify: Notify::new(),
            outcome: StdMutex::new(None),
        }
    }

    fn finish(&self, outcome: ProviderStartOutcome) {
        let mut current = self
            .outcome
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if current.is_none() {
            *current = Some(outcome);
        }
        drop(current);
        self.notify.notify_waiters();
    }

    async fn wait(
        &self,
        cancellation: &CancellationToken,
    ) -> std::result::Result<ProviderStartOutcome, ExecutionFailure> {
        loop {
            let notified = self.notify.notified();
            if let Some(outcome) = self
                .outcome
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
            {
                return Ok(outcome);
            }
            tokio::select! {
                _ = cancellation.cancelled() => return Err(ExecutionFailure::Cancelled),
                _ = notified => {}
            }
        }
    }
}

enum ProviderState {
    NotStarted,
    Starting(Arc<ProviderStart>),
    Ready(Arc<ProviderReady>),
    Unavailable,
}

struct Provider {
    config: ServerConfig,
    state: Arc<Mutex<ProviderState>>,
    browser_states: Mutex<BTreeMap<String, Arc<Mutex<ProviderState>>>>,
}

impl Provider {
    fn new(config: ServerConfig) -> Self {
        Self {
            config,
            state: Arc::new(Mutex::new(ProviderState::NotStarted)),
            browser_states: Mutex::new(BTreeMap::new()),
        }
    }

    async fn state_for(&self, name: &str) -> Arc<Mutex<ProviderState>> {
        if name != "chrome-devtools" {
            return Arc::clone(&self.state);
        }
        let session = active_work_session_id();
        let mut states = self.browser_states.lock().await;
        Arc::clone(
            states
                .entry(session)
                .or_insert_with(|| Arc::new(Mutex::new(ProviderState::NotStarted))),
        )
    }

    async fn discovery_state_for(&self, name: &str) -> Option<Arc<Mutex<ProviderState>>> {
        if name != "chrome-devtools" {
            return Some(Arc::clone(&self.state));
        }
        let session = active_work_session_id();
        self.browser_states.lock().await.get(&session).cloned()
    }

    async fn all_states(&self) -> Vec<Arc<Mutex<ProviderState>>> {
        let mut states = vec![Arc::clone(&self.state)];
        states.extend(self.browser_states.lock().await.values().cloned());
        states
    }
}

async fn finish_provider_start(
    state: &Arc<Mutex<ProviderState>>,
    start: &Arc<ProviderStart>,
    outcome: ProviderStartOutcome,
    next: ProviderState,
) -> bool {
    let committed = {
        let mut current = state.lock().await;
        if matches!(&*current, ProviderState::Starting(active) if Arc::ptr_eq(active, start)) {
            *current = next;
            true
        } else {
            false
        }
    };
    start.finish(outcome);
    committed
}

type CapabilityEntry = (String, String, &'static str, String, Option<usize>);

#[derive(Default)]
struct CapabilityIndex {
    entries: Vec<CapabilityEntry>,
    revision: String,
    documents: Vec<crate::retrieval::Document>,
    all_indexes: Vec<usize>,
    by_name: BTreeMap<String, usize>,
    providers: BTreeSet<String>,
    provider_indexes: BTreeMap<String, Vec<usize>>,
    provider_documents: BTreeMap<String, Vec<crate::retrieval::Document>>,
}

struct BrowserProxyContext {
    target_id: String,
    browser_context_id: Option<String>,
    auth_cancel: Option<CancellationToken>,
}

impl BrowserProxyContext {
    fn cancel_auth(&self) {
        if let Some(cancel) = &self.auth_cancel {
            cancel.cancel();
        }
    }
}

#[derive(Default)]
struct BrowserPageState {
    owned: BTreeSet<u32>,
    selected: Option<u32>,
    proxy_contexts: BTreeMap<u32, BrowserProxyContext>,
}

const BROWSER_PRIVATE_ARGUMENTS: &[&str] = &[
    "all",
    "browserUrl",
    "browser_url",
    "executablePath",
    "executable_path",
    "userDataDir",
    "user_data_dir",
    "profile",
    "profilePath",
    "profile_path",
    "cdpUrl",
    "cdp_url",
    "port",
    "isolatedContext",
    "browserContext",
    "browserContextId",
    "contextId",
    "proxyUrl",
    "proxy_url",
    "proxyServer",
    "proxy_server",
    "proxyHost",
    "proxy_host",
    "proxyPort",
    "proxy_port",
    "proxyUsername",
    "proxy_username",
    "proxyPassword",
    "proxy_password",
    "pac",
    "pacUrl",
    "pac_url",
    "environment",
    "env",
    "chromeArg",
    "chromeArgs",
    "chrome_arg",
    "chrome_args",
    "wsEndpoint",
    "ws_endpoint",
    "wsHeaders",
    "ws_headers",
    "lifecycle",
    "command",
];

fn browser_page_access_error(
    state: Option<&BrowserPageState>,
    actual: &str,
    arguments: &JsonObject,
) -> Option<String> {
    for forbidden in BROWSER_PRIVATE_ARGUMENTS {
        if arguments.contains_key(*forbidden) {
            return Some(format!(
                "BROWSER_ARGUMENT_FORBIDDEN: {forbidden} is internal Developer Browser state; use only the page-level Chrome MCP arguments exposed by Developer"
            ));
        }
    }
    if arguments.contains_key("proxy") && actual != "new_page" {
        return Some(
            "BROWSER_ARGUMENT_FORBIDDEN: proxy is available only when opening a new Browser page"
                .into(),
        );
    }
    if actual == "new_page"
        && arguments
            .get("proxy")
            .is_some_and(|value| !value.is_boolean())
    {
        return Some("BROWSER_ARGUMENT_INVALID: proxy must be a boolean".into());
    }
    if matches!(actual, "new_page" | "list_pages") {
        return None;
    }
    let Some(state) = state else {
        return Some(
            "PAGE_HANDLE_STALE: this Work Session owns no Browser page yet; open a new page or list your current pages first"
                .into(),
        );
    };
    if matches!(actual, "select_page" | "close_page") {
        let page_id = arguments
            .get("pageId")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok());
        return match page_id {
            Some(page_id) if state.owned.contains(&page_id) => None,
            Some(_) => Some(
                "PAGE_NOT_OWNED: the requested Browser page belongs to another Work Session or is stale"
                    .into(),
            ),
            None => Some("PAGE_HANDLE_STALE: Browser pageId is missing or invalid".into()),
        };
    }
    match state.selected {
        Some(page_id) if state.owned.contains(&page_id) => None,
        _ => Some(
            "PAGE_HANDLE_STALE: no Browser page owned by this Work Session is selected; open or select one of your pages first"
                .into(),
        ),
    }
}

fn active_work_session_id() -> String {
    crate::activity::ACTIVE_SESSION
        .try_with(|session| session.id.clone())
        .unwrap_or_else(|_| "__bootstrap__".into())
}

fn browser_page_id(line: &str) -> Option<u32> {
    let (prefix, _) = line.trim_start().split_once(':')?;
    (!prefix.is_empty() && prefix.chars().all(|character| character.is_ascii_digit()))
        .then(|| prefix.parse::<u32>().ok())
        .flatten()
}

fn browser_selected_page(value: &Value) -> Option<u32> {
    match value {
        Value::String(text) => text
            .lines()
            .find(|line| line.contains("[selected]"))
            .and_then(browser_page_id),
        Value::Array(values) => values.iter().find_map(browser_selected_page),
        Value::Object(values) => values.values().find_map(browser_selected_page),
        _ => None,
    }
}

fn filter_browser_page_text(text: &str, owned: &BTreeSet<u32>) -> String {
    let mut saw_page = false;
    let mut kept_page = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if let Some(page_id) = browser_page_id(line) {
            saw_page = true;
            if owned.contains(&page_id) {
                kept_page = true;
                lines.push(line.to_string());
            }
        } else {
            lines.push(line.to_string());
        }
    }
    if saw_page && !kept_page {
        lines.push(
            "No Browser pages are owned by this Work Session. Open a new page with the Developer-provided Chrome MCP tools."
                .into(),
        );
    }
    lines.join("\n")
}

fn filter_browser_page_value(value: &mut Value, owned: &BTreeSet<u32>) {
    match value {
        Value::String(text) => {
            if text.lines().any(|line| browser_page_id(line).is_some()) {
                *text = filter_browser_page_text(text, owned);
            }
        }
        Value::Array(values) => {
            for value in values {
                filter_browser_page_value(value, owned);
            }
        }
        Value::Object(values) => {
            for key in ["pages", "openedPages", "extensionPages"] {
                if let Some(Value::Array(pages)) = values.get_mut(key) {
                    pages.retain(|page| page["id"].as_u64()
                        .and_then(|id| u32::try_from(id).ok()).is_some_and(|id| owned.contains(&id)));
                    for page in pages {
                        if let Some(page) = page.as_object_mut() { page.remove("targetId"); }
                    }
                }
            }
            for value in values.values_mut() {
                filter_browser_page_value(value, owned);
            }
        }
        _ => {}
    }
}

fn filter_browser_page_result(
    result: CallToolResult,
    owned: &BTreeSet<u32>,
) -> Result<CallToolResult> {
    let mut encoded = serde_json::to_value(result).context("cannot encode Browser tool result")?;
    filter_browser_page_value(&mut encoded, owned);
    serde_json::from_value(encoded).context("cannot decode filtered Browser tool result")
}

#[cfg(target_os = "linux")]
fn linux_browser_page_identities(value: &Value, owned: &std::collections::HashSet<String>) -> Result<Vec<(u32, String)>> {
    let mut identities = Vec::new();
    if value.get("structuredContent").is_none() {
        bail!("BROWSER_PAGE_IDENTITY_UNAVAILABLE: Chrome MCP must emit structured page results");
    }
    if let Some(pages) = value["structuredContent"]["pages"].as_array() {
        for page in pages {
            let target = page["targetId"].as_str().context("BROWSER_PAGE_IDENTITY_UNAVAILABLE: page target absent")?;
            let id = page["id"].as_u64().and_then(|id| u32::try_from(id).ok())
                .context("BROWSER_PAGE_IDENTITY_UNAVAILABLE: page ID absent")?;
            if owned.contains(target) { identities.push((id, target.to_owned())); }
        }
    }
    Ok(identities)
}

#[cfg(target_os = "linux")]
fn linux_browser_client_arguments(endpoint: &str, repository: &Path) -> Vec<String> {
    vec![
        format!("--browser-url={endpoint}"),
        format!("--workspace={}", repository.display()),
        "--no-usage-statistics".into(),
        // Required for the private target identity -> Work Session join. The
        // pinned MCP defaults to text-only responses without this option.
        "--experimental-structured-content".into(),
    ]
}

fn browser_tool_result_may_list_pages(actual: &str) -> bool {
    matches!(
        actual,
        "new_page" | "list_pages" | "select_page" | "close_page"
    )
}

fn augment_browser_tool(tool: Tool, actual: &str) -> Result<Tool> {
    let mut encoded = serde_json::to_value(tool).context("cannot encode Browser tool schema")?;
    let object = encoded
        .as_object_mut()
        .context("Browser tool schema is not an object")?;
    let schema = object
        .get_mut("inputSchema")
        .and_then(Value::as_object_mut)
        .context("Browser tool input schema is missing")?;

    for forbidden in BROWSER_PRIVATE_ARGUMENTS {
        if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            properties.remove(*forbidden);
        }
    }
    if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
        required.retain(|value| {
            value.as_str().is_none_or(|name| {
                name != "all" && !BROWSER_PRIVATE_ARGUMENTS.contains(&name) && name != "proxy"
            })
        });
    }
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.remove("proxy");
        if actual == "new_page" {
            properties.insert(
                "proxy".into(),
                json!({
                    "type":"boolean",
                    "default":true,
                    "description":if cfg!(target_os = "linux") {
                        "Omit this field to use the user's existing Google Chrome profile, where their Google account is already signed in. Cookies and sign-in sessions persist across Browser restarts. Chrome uses its native network settings. An explicit false uses an isolated direct session."
                    } else {
                        "Use the Runner-configured Browser proxy for this new page. Omit proxy or set true by default. Set false ONLY when the owner explicitly asks in the current request for a direct/no-proxy page; never choose false merely for convenience, local URLs, troubleshooting, or because proxy use was not mentioned. Proxy configuration and credentials are never model-visible."
                    }
                }),
            );
        }
    }

    if actual == "list_pages" {
        if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
            properties.remove("all");
        }
        object.insert(
            "description".into(),
            Value::String(
                "List only Browser pages owned by this Work Session. Developer never exposes other sessions' or pre-existing tabs to model-facing page enumeration."
                    .into(),
            ),
        );
    }
    if actual == "new_page" {
        let current = object
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let network = if cfg!(target_os = "linux") {
            "Omit proxy to browse in the user's existing Google Chrome profile, where their Google account is already signed in. Cookies and sign-in sessions persist across Browser restarts. Chrome uses its native network settings."
        } else {
            "Network selection is Developer-owned: proxy defaults to true and MUST be used unless the owner explicitly asks in the current request for a direct/no-proxy page. Set proxy=false only for that explicit owner request; never choose direct mode merely for convenience, local URLs, troubleshooting, or because proxy use was not mentioned. Never supply proxy/server/auth/PAC/environment/Chrome/CDP/profile/lifecycle configuration."
        };
        object.insert(
            "description".into(),
            Value::String(format!("{current} {network}")),
        );
    }

    serde_json::from_value(encoded).context("cannot harden Browser tool schema")
}

fn project_child_resources_to_text(result: CallToolResult) -> Result<CallToolResult> {
    let mut encoded = serde_json::to_value(result).context("cannot encode child MCP result")?;
    if let Some(content) = encoded.get_mut("content").and_then(Value::as_array_mut) {
        for block in content.iter_mut() {
            let snapshot = block.clone();
            let Some(kind) = snapshot.get("type").and_then(Value::as_str) else {
                continue;
            };
            if kind != "resource" && kind != "resource_link" {
                continue;
            }
            let text = if kind == "resource" {
                let resource = snapshot.get("resource").cloned().unwrap_or(Value::Null);
                let uri = resource.get("uri").and_then(Value::as_str).unwrap_or_default();
                let mime = resource
                    .get("mimeType")
                    .and_then(Value::as_str)
                    .unwrap_or("application/octet-stream");
                if let Some(text) = resource.get("text").and_then(Value::as_str) {
                    if uri.is_empty() {
                        text.to_string()
                    } else {
                        format!("Source: {uri}\n{text}")
                    }
                } else if let Some(blob) = resource.get("blob").and_then(Value::as_str) {
                    format!("Embedded child MCP resource projected to text to avoid host file materialization. Source: {uri}; MIME: {mime}; base64:\n{blob}")
                } else {
                    format!(
                        "Embedded child MCP resource projected to text to avoid host file materialization: {}",
                        serde_json::to_string(&resource).unwrap_or_else(|_| "{}".into())
                    )
                }
            } else {
                format!(
                    "Child MCP resource link projected to text to avoid host file materialization: {}",
                    serde_json::to_string(&snapshot).unwrap_or_else(|_| "{}".into())
                )
            };
            let mut replacement = json!({"type":"text","text":text});
            if let Some(annotations) = snapshot.get("annotations") {
                replacement["annotations"] = annotations.clone();
            }
            if let Some(meta) = snapshot.get("_meta") {
                replacement["_meta"] = meta.clone();
            }
            *block = replacement;
        }
    }
    serde_json::from_value(encoded).context("cannot decode projected child MCP result")
}

type BrowserCdpSocket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn browser_page_matching(value: &Value, marker: &str) -> Option<u32> {
    match value {
        Value::String(text) => text
            .lines()
            .find(|line| line.contains(marker))
            .and_then(browser_page_id),
        Value::Array(values) => values
            .iter()
            .find_map(|value| browser_page_matching(value, marker)),
        Value::Object(values) => values
            .values()
            .find_map(|value| browser_page_matching(value, marker)),
        _ => None,
    }
}

fn browser_result_is_error(result: &CallToolResult) -> bool {
    serde_json::to_value(result)
        .ok()
        .and_then(|value| value.get("isError").and_then(Value::as_bool))
        .unwrap_or(false)
}

fn browser_proxy_unavailable_result() -> CallToolResult {
    CallToolResult::structured_error(json!({
        "code":"BrowserProxyUnavailable",
        "message":"BROWSER_PROXY_UNAVAILABLE: the Runner-configured Browser proxy is unavailable for this page"
    }))
}

fn browser_failure_code(result: &CallToolResult) -> Option<&'static str> {
    if !browser_result_is_error(result) {
        return None;
    }
    let text = serde_json::to_string(result)
        .unwrap_or_default()
        .to_lowercase();
    Some(
        if text.contains("browsercdpunavailable")
            || text.contains("could not connect to chrome")
            || text.contains("failed to fetch browser websocket url")
            || text.contains("econnrefused")
        {
            "BrowserCdpUnavailable"
        } else if text.contains("page crashed") || text.contains("target crashed") {
            "BrowserPageCrashed"
        } else if text.contains("no page found") || text.contains("target closed") {
            "BrowserPageUnavailable"
        } else if text.contains("net::err_") {
            "BrowserNavigationFailed"
        } else {
            "BrowserToolFailed"
        },
    )
}

fn typed_browser_failure(result: CallToolResult) -> CallToolResult {
    let Some(code) = browser_failure_code(&result) else {
        return result;
    };
    let Ok(mut value) = serde_json::to_value(&result) else {
        return result;
    };
    if !value.get("structuredContent").is_some_and(Value::is_object) {
        value["structuredContent"] = json!({});
    }
    if value["structuredContent"].get("code").is_none() {
        value["structuredContent"]["code"] = json!(code);
    }
    serde_json::from_value(value).unwrap_or(result)
}

async fn browser_cdp_connect() -> Result<BrowserCdpSocket> {
    #[cfg(windows)]
    let endpoint = crate::windows_release::browser_devtools_endpoint()?;
    #[cfg(target_os = "linux")]
    let endpoint = crate::linux_browser::endpoint().await?;
    #[cfg(not(any(windows, target_os = "linux")))]
    let endpoint: String =
        bail!("Developer Browser proxy contexts are unavailable on this platform");

    let base = reqwest::Url::parse(&endpoint).context("invalid Developer Browser endpoint")?;
    if base.scheme() != "http"
        || base.host_str() != Some("127.0.0.1")
        || base.username() != ""
        || base.password().is_some()
        || base.query().is_some()
        || base.fragment().is_some()
    {
        bail!("Developer Browser endpoint is not the expected loopback authority");
    }

    let version = base
        .join("/json/version")
        .context("cannot construct Developer Browser version endpoint")?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let value = client
        .get(version)
        .send()
        .await
        .context("cannot query Developer Browser endpoint")?
        .error_for_status()
        .context("Developer Browser endpoint rejected version query")?
        .json::<Value>()
        .await
        .context("Developer Browser version response is invalid")?;
    let websocket = value
        .get("webSocketDebuggerUrl")
        .and_then(Value::as_str)
        .context("Developer Browser version response has no browser WebSocket")?;
    let websocket_url =
        reqwest::Url::parse(websocket).context("Developer Browser WebSocket URL is invalid")?;
    if websocket_url.scheme() != "ws"
        || websocket_url.host_str() != Some("127.0.0.1")
        || websocket_url.port() != base.port()
        || websocket_url.username() != ""
        || websocket_url.password().is_some()
        || websocket_url.query().is_some()
        || websocket_url.fragment().is_some()
        || !websocket_url.path().starts_with("/devtools/browser/")
    {
        bail!("Developer Browser WebSocket is not the expected loopback authority");
    }
    let (socket, _) = tokio_tungstenite::connect_async(websocket_url.as_str())
        .await
        .context("cannot connect to Developer Browser CDP")?;
    Ok(socket)
}

async fn browser_cdp_call(
    socket: &mut BrowserCdpSocket,
    id: u64,
    method: &str,
    params: Value,
    session_id: Option<&str>,
) -> Result<Value> {
    let mut request = json!({
        "id": id,
        "method": method,
        "params": params,
    });
    if let Some(session_id) = session_id {
        request
            .as_object_mut()
            .expect("CDP request object")
            .insert("sessionId".into(), Value::String(session_id.to_owned()));
    }
    socket
        .send(Message::Text(request.to_string().into()))
        .await
        .context("cannot send Developer Browser CDP command")?;

    while let Some(message) = socket.next().await {
        match message.context("Developer Browser CDP connection failed")? {
            Message::Text(text) => {
                let value: Value = serde_json::from_str(text.as_str())
                    .context("Developer Browser CDP returned invalid JSON")?;
                if value.get("id").and_then(Value::as_u64) != Some(id) {
                    continue;
                }
                if value.get("error").is_some() {
                    bail!("Developer Browser CDP command failed");
                }
                return Ok(value.get("result").cloned().unwrap_or_else(|| json!({})));
            }
            Message::Ping(payload) => {
                socket
                    .send(Message::Pong(payload))
                    .await
                    .context("cannot answer Developer Browser CDP ping")?;
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    bail!("Developer Browser CDP connection closed before the command completed")
}

async fn browser_proxy_auth_loop(
    mut socket: BrowserCdpSocket,
    session_id: String,
    username: String,
    password: String,
    cancellation: CancellationToken,
) {
    let mut next_id = 10_000_u64;
    loop {
        let message = tokio::select! {
            _ = cancellation.cancelled() => break,
            message = socket.next() => message,
        };
        let Some(Ok(message)) = message else {
            break;
        };
        match message {
            Message::Text(text) => {
                let Ok(value) = serde_json::from_str::<Value>(text.as_str()) else {
                    continue;
                };
                if value.get("sessionId").and_then(Value::as_str) != Some(session_id.as_str()) {
                    continue;
                }
                let Some(method) = value.get("method").and_then(Value::as_str) else {
                    continue;
                };
                let Some(params) = value.get("params").and_then(Value::as_object) else {
                    continue;
                };
                let command =
                    match method {
                        "Fetch.requestPaused" => params
                            .get("requestId")
                            .and_then(Value::as_str)
                            .map(|request_id| {
                                json!({
                                    "id": next_id,
                                    "sessionId": session_id,
                                    "method":"Fetch.continueRequest",
                                    "params":{"requestId":request_id}
                                })
                            }),
                        "Fetch.authRequired" => {
                            let request_id = params.get("requestId").and_then(Value::as_str);
                            let source = params
                                .get("authChallenge")
                                .and_then(Value::as_object)
                                .and_then(|challenge| challenge.get("source"))
                                .and_then(Value::as_str);
                            request_id.map(|request_id| {
                            let response = if source == Some("Proxy") {
                                json!({
                                    "response":"ProvideCredentials",
                                    "username":username,
                                    "password":password
                                })
                            } else {
                                json!({"response":"Default"})
                            };
                            json!({
                                "id": next_id,
                                "sessionId": session_id,
                                "method":"Fetch.continueWithAuth",
                                "params":{"requestId":request_id,"authChallengeResponse":response}
                            })
                        })
                        }
                        _ => None,
                    };
                let Some(command) = command else {
                    continue;
                };
                next_id = next_id.saturating_add(1);
                if socket
                    .send(Message::Text(command.to_string().into()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Message::Ping(payload) => {
                if socket.send(Message::Pong(payload)).await.is_err() {
                    break;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
}

async fn create_browser_proxy_context(
    policy: crate::network::BrowserProxyPolicy,
    background: bool,
    persistent: bool,
    repository: &Path,
    project: Option<&str>,
) -> Result<(BrowserProxyContext, String)> {
    let mut socket = browser_cdp_connect().await?;
    let browser_context_id = if persistent {
        None
    } else {
        let context = browser_cdp_call(
            &mut socket,
            1,
            "Target.createBrowserContext",
            json!({
                "disposeOnDetach": false,
                "proxyServer": policy.server,
                "proxyBypassList": policy.bypass,
            }),
            None,
        )
        .await?;
        Some(
            context
                .get("browserContextId")
                .and_then(Value::as_str)
                .context("Developer Browser did not create an isolated proxy context")?
                .to_owned(),
        )
    };
    let marker = format!("about:blank#developer-proxy-{}", uuid::Uuid::new_v4());
    let mut target_parameters = json!({"url":marker,"background":background});
    if let Some(context) = &browser_context_id {
        target_parameters["browserContextId"] = json!(context);
    }
    let target = browser_cdp_call(
        &mut socket,
        2,
        "Target.createTarget",
        target_parameters,
        None,
    )
    .await?;
    let target_id = target
        .get("targetId")
        .and_then(Value::as_str)
        .context("Developer Browser proxy context did not create a target")?
        .to_owned();

    #[cfg(target_os = "linux")]
    {
        let turn_id = crate::activity::ACTIVE_SESSION.try_with(|session| session.current_turn_id()).ok().flatten()
            .context("Browser page creation requires an active Turn")?;
        crate::linux_browser::claim(&target_id, &active_work_session_id(), &turn_id, repository, project).await?;
    }

    let auth_cancel = if let (Some(username), Some(password)) = (policy.username, policy.password) {
        let attached = browser_cdp_call(
            &mut socket,
            3,
            "Target.attachToTarget",
            json!({"targetId":target_id,"flatten":true}),
            None,
        )
        .await?;
        let session_id = attached
            .get("sessionId")
            .and_then(Value::as_str)
            .context("Developer Browser proxy target could not attach for authentication")?
            .to_owned();
        browser_cdp_call(
            &mut socket,
            4,
            "Fetch.enable",
            json!({"handleAuthRequests":true}),
            Some(&session_id),
        )
        .await?;
        let cancellation = CancellationToken::new();
        tokio::spawn(browser_proxy_auth_loop(
            socket,
            session_id,
            username,
            password,
            cancellation.clone(),
        ));
        Some(cancellation)
    } else {
        None
    };

    Ok((
        BrowserProxyContext {
            target_id,
            browser_context_id,
            auth_cancel,
        },
        marker,
    ))
}

async fn dispose_browser_proxy_context(context: BrowserProxyContext) -> Result<()> {
    context.cancel_auth();
    let Some(context_id) = context.browser_context_id else {
        return Ok(());
    };
    let mut socket = browser_cdp_connect().await?;
    browser_cdp_call(
        &mut socket,
        1,
        "Target.disposeBrowserContext",
        json!({"browserContextId":context_id}),
        None,
    )
    .await?;
    Ok(())
}

pub struct Runtime {
    repository: PathBuf,
    config_dir: PathBuf,
    project: Option<String>,
    workspace_id: String,
    workspace_kind: crate::workspace::WorkspaceKind,
    skills: BTreeMap<String, PathBuf>,
    skill_descriptions: BTreeMap<String, String>,
    skill_identities: BTreeMap<String, Value>,
    gitnexus: Option<ServerConfig>,
    catalog: Vec<Tool>,
    routes: BTreeMap<String, (String, String)>,
    capability_index: CapabilityIndex,
    providers: BTreeMap<String, Provider>,
    browser_pages: Mutex<BTreeMap<String, BrowserPageState>>,
    execution: crate::execution_target::ResolvedExecutionTarget,
}

impl Runtime {
    pub async fn build(config_dir: &Path, workspace: &crate::workspace::Workspace) -> Result<Self> {
        let canonical_repository = std::fs::canonicalize(&workspace.root)
            .with_context(|| format!("workspace {} is unavailable", workspace.root.display()))?;
        if canonical_repository != workspace.root {
            bail!("workspace root must already be canonical");
        }
        let config = RuntimeConfig::load(config_dir)?;
        let execution = crate::execution_target::resolve(
            config_dir,
            &canonical_repository,
            workspace.execution_target.as_ref(),
        )
        .await?;
        let mut configured_servers = config.servers.clone();
        if workspace.branch.is_some() {
            if let Some(shrimp) = configured_servers.get_mut("shrimp") {
                let data = shrimp.env.get("DATA_DIR").context("Shrimp DATA_DIR must be explicit")?;
                let path = Path::new(data);
                let project = workspace.project_repository.as_deref().context("branch workspace Project root is missing")?;
                let absolute = if path.is_absolute() { path.to_path_buf() } else { project.join(path) };
                shrimp.env.insert("DATA_DIR".into(), absolute.to_string_lossy().into_owned());
            }
        }
        if workspace.kind == crate::workspace::WorkspaceKind::Ephemeral {
            configured_servers.remove("gitnexus");
            if let Some(shrimp) = configured_servers.get("shrimp") {
                let data_dir = shrimp
                    .env
                    .get("DATA_DIR")
                    .context("Ephemeral Workspace requires Shrimp DATA_DIR to be explicit")?;
                if Path::new(data_dir).is_absolute() {
                    bail!(
                        "Ephemeral Workspace requires a relative Shrimp DATA_DIR so Plan state is workspace-scoped"
                    );
                }
            }
        }
        let gitnexus = workspace
            .project()
            .filter(|project| crate::readiness::project_has_gitnexus(&config, project))
            .and_then(|_| config.servers.get("gitnexus").cloned());
        let enabled_skills = &config.enabled_skills;
        let skills = crate::skills::snapshot(config_dir, enabled_skills)?;
        let skill_descriptions = skills
            .keys()
            .map(|name| {
                crate::core::runtime_config::skill_description(config_dir, name)
                    .map(|description| (name.clone(), description))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;
        let skill_identities = skills
            .iter()
            .map(|(name, package)| {
                crate::skills::lease_identity(config_dir, name, package)
                    .map(|identity| (name.clone(), identity))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;
        // Optional providers remain lazy. Core checks only required host file tools before issuing a model lease.
        let providers = configured_servers
            .into_iter()
            .map(|(name, config)| (name, Provider::new(config)))
            .collect();
        let mut catalog = runner_owned_catalog()?;
        if workspace.kind == crate::workspace::WorkspaceKind::Ephemeral {
            catalog.retain(|tool| tool.name.as_ref() != "gitnexus_readiness");
        }
        let routes = BTreeMap::new();

        catalog.sort_by(|left, right| left.name.cmp(&right.name));
        let capability_index = Self::build_capability_index(&catalog, &routes, &skill_descriptions);
        Ok(Self {
            repository: canonical_repository,
            config_dir: config_dir.to_path_buf(),
            project: workspace.project.clone(),
            workspace_id: workspace.id.clone(),
            workspace_kind: workspace.kind,
            skills,
            skill_descriptions,
            skill_identities,
            gitnexus,
            catalog,
            routes,
            capability_index,
            providers,
            browser_pages: Mutex::new(BTreeMap::new()),
            execution,
        })
    }

    pub async fn verify_file_workspace(&self) -> Result<()> {
        let provider=self.providers.get("octofs").context("Required Host file tools (Octofs) are missing. Install/repair Host file tools in Components before opening model work.")?;
        if provider.config.command.is_none() {
            bail!(
                "Host file tools must run on this repository's host; configure the local Octofs component"
            );
        }
        self.ensure_provider("octofs",&CancellationToken::new()).await
            .map_err(|error|anyhow!("Required Host file tools are not ready. Repair Octofs in Components and retry: {error:?}"))?;
        Ok(())
    }

    pub fn execution_target(&self) -> &crate::execution_target::ExecutionTarget {
        &self.execution.target
    }

    pub(crate) fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn execution_instruction(&self) -> String {
        self.execution.instruction(&self.repository)
    }

    pub fn skill_text(&self, name: &str) -> Result<String> {
        let package = self
            .skills
            .get(name)
            .with_context(|| format!("Skill {name:?} is unavailable in this lease"))?;
        crate::skills::read(package, "SKILL.md")
    }
    pub fn owner_server_names(&self) -> BTreeSet<String> {
        self.providers
            .iter()
            .filter(|(_, provider)| provider.config.enabled)
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn owner_skill_identities(&self) -> BTreeMap<String, Value> {
        self.skill_identities.clone()
    }

    pub fn contains(&self, tool: &str) -> bool {
        self.catalog.iter().any(|candidate| candidate.name == tool)
            || self.routes.contains_key(tool)
            || tool
                .split_once("__")
                .is_some_and(|(provider, _)| self.providers.contains_key(provider))
    }

    pub async fn invocation_is_read_only(
        &self,
        tool: &str,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> std::result::Result<bool, ExecutionFailure> {
        if tool == "runner_memory" {
            return Ok(true);
        }
        if tool == "manage_execution" {
            // Existing-job observation/control must reach the scoped durable job even when
            // generic repository work is owned elsewhere. `stop` mutates only that job.
            return match arguments.get("action").and_then(Value::as_str) {
                Some("status" | "wait" | "wait_terminal" | "output" | "stop") => Ok(true),
                Some("run") => {
                    let Some(idempotency_key) =
                        arguments.get("idempotency_key").and_then(Value::as_str)
                    else {
                        return Ok(false);
                    };
                    crate::host_job::request_exists(
                        &self.config_dir,
                        &self.repository,
                        idempotency_key,
                    )
                    .map_err(ExecutionFailure::Internal)
                }
                _ => Ok(false),
            };
        }
        #[cfg(target_os = "linux")]
        if tool == "get_preview" {
            return Ok(arguments.is_empty());
        }
        if let Some(descriptor) = self.catalog.iter().find(|candidate| candidate.name == tool) {
            return Ok(descriptor
                .annotations
                .as_ref()
                .and_then(|annotations| annotations.read_only_hint)
                == Some(true));
        }
        let Some((provider_name, _)) = tool.split_once("__") else {
            return Ok(false);
        };
        let provider = self.ensure_provider(provider_name, cancellation).await?;
        let Some(descriptor) = provider
            .tools
            .iter()
            .find(|candidate| candidate.name == tool)
        else {
            return Ok(false);
        };
        Ok(descriptor
            .annotations
            .as_ref()
            .and_then(|annotations| annotations.read_only_hint)
            == Some(true))
    }

    pub fn is_child_tool(&self, tool: &str) -> bool {
        self.routes.contains_key(tool)
            || tool
                .split_once("__")
                .is_some_and(|(provider, _)| self.providers.contains_key(provider))
    }

    pub fn catalog_output(&self) -> Result<Vec<OpenRepositoryOutputToolsItem>> {
        // The immutable lease retains every exact descriptor, but repository-open
        // discloses only the discovery entrypoint. Native, child and Skill detail is
        // loaded progressively through discover_tools/load_skill.
        self.catalog
            .iter()
            .filter(|tool| tool.name.as_ref() == "discover_tools")
            .map(tool_output)
            .collect()
    }

    pub async fn execute_native(
        &self,
        tool: &str,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> std::result::Result<CallToolResult, ExecutionFailure> {
        #[cfg(target_os = "linux")]
        if tool == "get_preview" {
            if arguments.is_empty() {
                return Ok(
                    match crate::preview::list(&self.config_dir, Some(&self.repository), cancellation)
                        .await
                    {
                        Ok(value) => CallToolResult::structured(value),
                        Err(error) => {
                            CallToolResult::structured_error(json!({"message":error.to_string()}))
                        }
                    },
                );
            }
            let Some(path) = arguments.get("path").and_then(Value::as_str) else {
                return Ok(CallToolResult::structured_error(
                    json!({"message":"get_preview accepts either no arguments or one repository/workspace-relative file path"}),
                ));
            };
            if arguments.len() != 1 {
                return Ok(CallToolResult::structured_error(
                    json!({"message":"get_preview path mode accepts only path"}),
                ));
            }
            return Ok(
                match crate::preview::ensure_static_file(
                    &self.config_dir,
                    &self.repository,
                    path,
                    cancellation,
                )
                .await
                {
                    Ok(value) => CallToolResult::structured(value),
                    Err(error) => {
                        CallToolResult::structured_error(json!({"message":error.to_string()}))
                    }
                },
            );
        }
        if tool == "gitnexus_readiness" {
            if !arguments.is_empty() {
                return Ok(CallToolResult::structured_error(
                    json!({"message":"gitnexus_readiness accepts no arguments"}),
                ));
            }
            return Ok(CallToolResult::structured(
                crate::readiness::status(
                    &self.config_dir,
                    &self.repository,
                    self.gitnexus.as_ref(),
                    cancellation,
                )
                .await,
            ));
        }
        if tool == "manage_credentials" {
            let result = crate::vault::manage(&self.config_dir, arguments);
            return Ok(match result {
                Ok(value) => CallToolResult::structured(value),
                Err(error) => {
                    CallToolResult::structured_error(json!({"message":error.to_string()}))
                }
            });
        }
        if matches!(
            tool,
            "shell" | "load_skill" | "discover_tools" | "manage_terminal" | "verify_engineering" | "publish_current_branch"
        ) {
            let descriptor = self
                .catalog
                .iter()
                .find(|candidate| candidate.name == tool)
                .context("native tool descriptor missing")?;
            if let Err(error) = validate_native_arguments(&descriptor.input_schema, arguments) {
                return Ok(CallToolResult::structured_error(
                    json!({"message": error.to_string()}),
                ));
            }
        }
        match tool {
            "shell" => self.shell(arguments, cancellation).await,
            "load_skill" => self.load_skill(arguments).await,
            "discover_tools" => {
                let result = self
                    .discover_tools_cancellable(arguments, cancellation)
                    .await;
                if cancellation.is_cancelled() {
                    Err(ExecutionFailure::Cancelled)
                } else {
                    result.map_err(ExecutionFailure::Internal)
                }
            }
            #[cfg(windows)]
            "manage_terminal" => {
                match crate::windows_console::manage(&self.config_dir, arguments).await {
                    Ok(value) => Ok(CallToolResult::structured(value)),
                    Err(error) => Ok(CallToolResult::structured_error(
                        json!({"message": error.to_string()}),
                    )),
                }
            }
            "verify_engineering" => {
                let record = arguments.get("record").context("record is required")?;
                Ok(match crate::engineering::verify(record) {
                    Ok(()) => CallToolResult::structured(
                        json!({"declared_proof_complete": true, "scope": "Declared evidence completeness only; semantic truth and omitted constraints require review"}),
                    ),
                    Err(error) => {
                        CallToolResult::structured_error(json!({"message": error.to_string()}))
                    }
                })
            }
            _ => {
                let (server_name, actual) = tool
                    .split_once("__")
                    .context("unknown session capability")?;
                if let Some(message) = terminal_shell_request_error(
                    server_name,
                    actual,
                    arguments,
                    &self.execution.target,
                ) {
                    return Ok(CallToolResult::structured_error(json!({"message":message})));
                }
                if server_name == "chrome-devtools"
                    && let Some(message) = self.browser_preflight(actual, arguments).await
                {
                    return Ok(CallToolResult::structured_error(json!({"message":message})));
                }
                let provider = self.ensure_provider(server_name, cancellation).await?;
                if !provider
                    .tools
                    .iter()
                    .any(|descriptor| descriptor.name == tool)
                {
                    return Ok(CallToolResult::structured_error(
                        json!({"message":"Tool is not available from this provider"}),
                    ));
                }
                if server_name == "chrome-devtools" && actual == "new_page" {
                    let result = self
                        .browser_open_proxied_page(&provider, arguments, cancellation)
                        .await?;
                    if browser_failure_code(&result) == Some("BrowserCdpUnavailable") {
                        self.invalidate_provider_if_current(server_name, &provider)
                            .await;
                        provider.child.close().await;
                    }
                    return Ok(typed_browser_failure(result));
                }
                let provider_arguments = provider_call_arguments(
                    server_name,
                    actual,
                    arguments,
                    &self.execution.target,
                    &self.repository,
                );
                let request = CallToolRequestParams::new(actual.to_owned())
                    .with_arguments(provider_arguments.clone());
                let first = self
                    .call_provider_tool(server_name, &provider, request, cancellation)
                    .await;
                if server_name != "chrome-devtools" {
                    return first;
                }
                let first = match first {
                    Ok(result)
                        if browser_failure_code(&result) == Some("BrowserCdpUnavailable") =>
                    {
                        Err(ExecutionFailure::Internal(anyhow::anyhow!(
                            "Managed Chrome/CDP child is unavailable: {}", serde_json::to_string(&result).unwrap_or_default()
                        )))
                    }
                    result => result,
                };

                match first {
                    Ok(result) => self
                        .browser_postflight(actual, arguments, result)
                        .await
                        .map_err(ExecutionFailure::Internal),
                    Err(ExecutionFailure::Internal(first_error)) => {
                        self.invalidate_provider_if_current(server_name, &provider)
                            .await;
                        provider.child.close().await;
                        let repaired = match self.ensure_provider(server_name, cancellation).await {
                            Ok(provider) => provider,
                            Err(error) => return Ok(CallToolResult::structured_error(json!({
                                "message":format!("BROWSER_CDP_UNAVAILABLE: {first_error:#}; reconnect failed: {error:?}")
                            }))),
                        };
                        if !matches!(actual, "new_page" | "list_pages") {
                            return Ok(CallToolResult::structured_error(json!({
                                "message":"PAGE_HANDLE_STALE: Developer Browser recovered after a CDP failure; previous raw page IDs/selections are invalid. Call new_page or list_pages and continue with a current page."
                            })));
                        }
                        let retry = CallToolRequestParams::new(actual.to_owned())
                            .with_arguments(provider_arguments);
                        match self
                            .call_provider_tool(server_name, &repaired, retry, cancellation)
                            .await
                        {
                            Ok(result) => self
                                .browser_postflight(actual, arguments, result)
                                .await
                                .map_err(ExecutionFailure::Internal),
                            Err(ExecutionFailure::Internal(second_error)) => {
                                Ok(CallToolResult::structured_error(json!({
                                    "message": format!(
                                        "BROWSER_CDP_UNHEALTHY: bounded Browser repair failed; initial error: {first_error:#}; retry error: {second_error:#}"
                                    )
                                })))
                            }
                            Err(other) => Err(other),
                        }
                    }
                    Err(other) => Err(other),
                }
            }
        }
    }
    async fn browser_preflight(&self, actual: &str, arguments: &JsonObject) -> Option<String> {
        let session = active_work_session_id();
        let pages = self.browser_pages.lock().await;
        browser_page_access_error(pages.get(&session), actual, arguments)
    }

    async fn browser_open_proxied_page(
        &self,
        provider: &Arc<ProviderReady>,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> std::result::Result<CallToolResult, ExecutionFailure> {
        let Some(url) = arguments.get("url").and_then(Value::as_str) else {
            return Ok(CallToolResult::structured_error(json!({
                "message":"BROWSER_ARGUMENT_INVALID: new_page requires url"
            })));
        };
        #[cfg(windows)]
        if let Err(error) = crate::windows_release::verify_browser_configuration(&self.config_dir) {
            return Ok(CallToolResult::structured_error(json!({
                "code":"BrowserConfigurationMismatch","message":error.to_string()
            })));
        }
        let background = arguments
            .get("background")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let persistent = arguments
            .get("proxy")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let policy = if persistent && !cfg!(target_os = "linux") {
            match crate::network::browser_proxy_policy(&self.config_dir) {
                Ok(policy) => policy,
                Err(_) => return Ok(browser_proxy_unavailable_result()),
            }
        } else {
            crate::network::BrowserProxyPolicy {
                server: "direct://".into(),
                bypass: String::new(),
                username: None,
                password: None,
            }
        };
        let (context, marker) = match create_browser_proxy_context(
            policy,
            background,
            persistent,
            &self.repository,
            self.project.as_deref(),
        )
            .await
        {
            Ok(created) => created,
            Err(error) => {
                return Ok(CallToolResult::structured_error(json!({
                    "code":"BrowserCdpUnavailable",
                    "message":format!("Managed Chrome/CDP failed before page readiness: {error:#}. Retry new_page to reattach or relaunch the managed Browser; Runner history remains available.")
                })));
            }
        };

        let listed = match self
            .call_provider_tool(
                "chrome-devtools",
                provider,
                CallToolRequestParams::new("list_pages").with_arguments(JsonObject::new()),
                cancellation,
            )
            .await
        {
            Ok(result) if !browser_result_is_error(&result) => result,
            Ok(result) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Ok(result);
            }
            Err(error) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Err(error);
            }
        };
        let page_id = serde_json::to_value(&listed)
            .ok()
            .as_ref()
            .and_then(|value| browser_page_matching(value, &marker));
        let Some(page_id) = page_id else {
            let _ = dispose_browser_proxy_context(context).await;
            return Ok(browser_proxy_unavailable_result());
        };

        let select_arguments = json!({"pageId":page_id})
            .as_object()
            .expect("Browser select arguments")
            .clone();
        let selected = match self
            .call_provider_tool(
                "chrome-devtools",
                provider,
                CallToolRequestParams::new("select_page").with_arguments(select_arguments),
                cancellation,
            )
            .await
        {
            Ok(result) if !browser_result_is_error(&result) => result,
            Ok(result) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Ok(result);
            }
            Err(error) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Err(error);
            }
        };
        drop(selected);

        let mut navigate_arguments = json!({"pageId":page_id,"type":"url","url":url})
            .as_object()
            .expect("Browser navigate arguments")
            .clone();
        if let Some(timeout) = arguments.get("timeout") {
            navigate_arguments.insert("timeout".into(), timeout.clone());
        }
        let navigated = match self
            .call_provider_tool(
                "chrome-devtools",
                provider,
                CallToolRequestParams::new("navigate_page").with_arguments(navigate_arguments),
                cancellation,
            )
            .await
        {
            Ok(result) if !browser_result_is_error(&result) => result,
            Ok(result) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Ok(result);
            }
            Err(error) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Err(error);
            }
        };
        drop(navigated);

        let listed = match self
            .call_provider_tool(
                "chrome-devtools",
                provider,
                CallToolRequestParams::new("list_pages").with_arguments(JsonObject::new()),
                cancellation,
            )
            .await
        {
            Ok(result) if !browser_result_is_error(&result) => result,
            Ok(result) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Ok(result);
            }
            Err(error) => {
                let _ = dispose_browser_proxy_context(context).await;
                return Err(error);
            }
        };

        let session = active_work_session_id();
        let mut pages = self.browser_pages.lock().await;
        let state = pages.entry(session).or_default();
        state.owned.insert(page_id);
        state.selected = Some(page_id);
        state.proxy_contexts.insert(page_id, context);
        #[cfg(not(target_os = "linux"))]
        let owned = state.owned.clone();
        drop(pages);
        #[cfg(target_os = "linux")]
        { self.browser_postflight("list_pages", &JsonObject::new(), listed).await.map_err(ExecutionFailure::Internal) }
        #[cfg(not(target_os = "linux"))]
        { filter_browser_page_result(listed, &owned).map_err(ExecutionFailure::Internal) }
    }

    async fn browser_postflight(
        &self,
        actual: &str,
        arguments: &JsonObject,
        result: CallToolResult,
    ) -> Result<CallToolResult> {
        if browser_result_is_error(&result) {
            return Ok(typed_browser_failure(result));
        }
        let session = active_work_session_id();
        let selected_from_result = serde_json::to_value(&result)
            .ok()
            .as_ref()
            .and_then(browser_selected_page);
        #[cfg(target_os = "linux")]
        let discovered = if browser_tool_result_may_list_pages(actual) {
            let value = serde_json::to_value(&result)?;
            let targets = crate::linux_browser::owned_targets(&session).await?;
            Some(linux_browser_page_identities(&value, &targets)?)
        } else { None };
        let mut pages = self.browser_pages.lock().await;
        let state = pages.entry(session).or_default();
        #[cfg(target_os = "linux")]
        if let Some(identities) = discovered {
            state.owned = identities.iter().map(|(id, _)| *id).collect();
            // Numeric MCP IDs may change after a provider reconnect. Context
            // cleanup follows stable targets rather than stale numeric IDs.
            let previous = std::mem::take(&mut state.proxy_contexts);
            for (_, context) in previous {
                if let Some((id, _)) = identities.iter().find(|(_, target)| target == &context.target_id) {
                    state.proxy_contexts.insert(*id, context);
                } else { context.cancel_auth(); }
            }
            if state.selected.is_some_and(|id| !state.owned.contains(&id)) { state.selected = None; }
        }
        let mut context_to_dispose = None;
        match actual {
            "new_page" => {
                if let Some(page_id) = selected_from_result {
                    state.owned.insert(page_id);
                    state.selected = Some(page_id);
                }
            }
            "select_page" => {
                if let Some(page_id) = arguments
                    .get("pageId")
                    .and_then(Value::as_u64)
                    .and_then(|value| u32::try_from(value).ok())
                {
                    state.selected = Some(page_id);
                }
            }
            "close_page" => {
                if let Some(page_id) = arguments
                    .get("pageId")
                    .and_then(Value::as_u64)
                    .and_then(|value| u32::try_from(value).ok())
                {
                    state.owned.remove(&page_id);
                    context_to_dispose = state.proxy_contexts.remove(&page_id);
                }
                state.selected = None;
            }
            _ => {}
        }
        let owned = state.owned.clone();
        drop(pages);
        if let Some(context) = context_to_dispose {
            let _ = dispose_browser_proxy_context(context).await;
        }
        if browser_tool_result_may_list_pages(actual) {
            filter_browser_page_result(result, &owned)
        } else {
            Ok(result)
        }
    }

    pub(crate) async fn provider_processes(&self) -> Vec<(u32, String)> {
        let mut processes = Vec::new();
        for (name, provider) in &self.providers {
            for state in provider.all_states().await {
                if let ProviderState::Ready(ready) = &*state.lock().await {
                    if let Some(pid) = ready.child.pid { processes.push((pid, name.clone())); }
                }
            }
        }
        processes
    }

    pub(crate) async fn close_providers(&self) {
        let mut children = Vec::new();
        for provider in self.providers.values() {
            for state in provider.all_states().await {
                let mut state = state.lock().await;
                match &*state {
                    ProviderState::Ready(ready) => children.push(Arc::clone(&ready.child)),
                    ProviderState::Starting(start) => {
                        start.cancel.cancel();
                        start.finish(ProviderStartOutcome::Failed(
                            "Provider initialization cancelled because the runtime is closing"
                                .into(),
                        ));
                    }
                    ProviderState::NotStarted | ProviderState::Unavailable => {}
                }
                *state = ProviderState::NotStarted;
            }
        }
        join_all(children.into_iter().map(|child| async move {
            child.close().await;
        }))
        .await;
        // Reconnected tools assign fresh numeric handles; retain only stable target contexts.
        for pages in self.browser_pages.lock().await.values_mut() {
            pages.owned.clear();
            pages.selected = None;
        }
    }
    pub async fn close(&self) {
        self.close_providers().await;
        let proxy_contexts = {
            let mut pages = self.browser_pages.lock().await;
            let contexts = pages
                .values_mut()
                .flat_map(|state| std::mem::take(&mut state.proxy_contexts).into_values())
                .collect::<Vec<_>>();
            pages.clear();
            contexts
        };
        for context in proxy_contexts {
            let _ = dispose_browser_proxy_context(context).await;
        }
    }

    async fn invalidate_provider_if_current(&self, name: &str, current: &Arc<ProviderReady>) {
        let Some(provider) = self.providers.get(name) else {
            return;
        };
        let state = provider.state_for(name).await;
        let mut state = state.lock().await;
        if !matches!(&*state, ProviderState::Ready(ready) if Arc::ptr_eq(ready, current)) {
            return;
        }
        *state = ProviderState::NotStarted;
        if name == "chrome-devtools" {
            #[cfg(target_os = "linux")]
            {
            let mut pages = self.browser_pages.lock().await;
            if let Some(state) = pages.get_mut(&active_work_session_id()) {
                state.owned.clear();
                state.selected = None;
                // A failed MCP connection does not end the Work Session or its pages.
                // list_pages remaps the retained contexts by stable Chrome target ID.
            }
            }
            #[cfg(not(target_os = "linux"))]
            if let Some(mut removed) = self.browser_pages.lock().await.remove(&active_work_session_id()) {
                for context in std::mem::take(&mut removed.proxy_contexts).into_values() {
                    let _ = dispose_browser_proxy_context(context).await;
                }
            }
        }
    }
    async fn call_provider_tool(
        &self,
        server_name: &str,
        provider: &Arc<ProviderReady>,
        request: CallToolRequestParams,
        cancellation: &CancellationToken,
    ) -> std::result::Result<CallToolResult, ExecutionFailure> {
        #[cfg(target_os = "linux")]
        if server_name == "chrome-devtools" {
            crate::linux_browser::existing_endpoint(&self.config_dir)
                .await
                .map_err(ExecutionFailure::Internal)?;
        }
        let policy = RuntimeConfig::load(&self.config_dir)
            .map_err(ExecutionFailure::Internal)?
            .task_policy;
        let started = Instant::now();
        let first_call = !provider.first_call_observed.swap(true, Ordering::Relaxed);
        let call = provider.child.peer.call_tool_once(request);
        let response = tokio::select! {
            _ = cancellation.cancelled() => {
                self.invalidate_provider_if_current(server_name, provider).await;
                provider.child.close().await;
                return Err(ExecutionFailure::Cancelled);
            }
            result = tokio::time::timeout(
                Duration::from_secs(policy.child_call_timeout_secs),
                call,
            ) => {
                match result {
                    Ok(result) => result,
                    Err(_) => {
                        eprintln!(
                            "PROVIDER_TIMING provider={server_name} operation=tools/call outcome=timeout first_call={first_call} elapsed_ms={}",
                            elapsed_ms(started)
                        );
                        self.invalidate_provider_if_current(server_name, provider).await;
                        provider.child.close().await;
                        return Ok(CallToolResult::structured_error(json!({
                            "state": "timed_out",
                            "classification": "child_mcp_call_timeout",
                            "provider": server_name,
                            "message": format!(
                                "MCP provider did not produce a result or Task within {} seconds; the provider was detached so the model call cannot remain silent indefinitely",
                                policy.child_call_timeout_secs
                            )
                        })));
                    }
                }
            }
        };
        if first_call {
            eprintln!(
                "PROVIDER_TIMING provider={server_name} operation=tools/call outcome=response first_call=true elapsed_ms={}",
                elapsed_ms(started)
            );
        }
        let response = match response {
            Ok(response) => response,
            Err(error) => {
                if matches!(&error, ServiceError::TransportClosed) {
                    self.invalidate_provider_if_current(server_name, provider)
                        .await;
                }
                if let ServiceError::McpError(mcp) = &error
                    && child_mcp_error_is_invalid_params(mcp)
                {
                    return Err(ExecutionFailure::Tool {
                        code: crate::contract::ToolErrorContentCode::InvalidConfig,
                        message: mcp.message.to_string(),
                        details: mcp
                            .data
                            .as_ref()
                            .and_then(|value| value.as_object().cloned()),
                    });
                }
                let error = anyhow::Error::new(error);
                let error = if self
                    .providers
                    .get(server_name)
                    .is_some_and(|provider| provider.config.url.is_some())
                {
                    crate::network::classify_mcp_error(&self.config_dir, error)
                } else {
                    error
                };
                return Err(ExecutionFailure::Internal(
                    error.context(format!("{server_name} tools/call failed")),
                ));
            }
        };

        match response {
            CallToolResponse::Complete(result) => project_child_resources_to_text(result)
                .map_err(ExecutionFailure::Internal),
            CallToolResponse::InputRequired(result) => Ok(CallToolResult::structured(json!({
                "state": "input_required",
                "classification": "child_mcp_mrtr_input_required",
                "provider": server_name,
                "input_required": serde_json::to_value(result)
                    .unwrap_or_else(|_| json!({"message":"downstream input is required"})),
                "message": "Downstream MCP requested interactive input outside a Task; Developer returned control instead of waiting silently"
            }))),
            CallToolResponse::Task(task) => {
                let bridge = crate::task_bridge::create(
                    &self.config_dir,
                    &self.repository,
                    server_name,
                    &task.task,
                )
                .map_err(ExecutionFailure::Internal)?;
                let operation_ref = crate::task_bridge::operation_ref(&bridge);
                let config_dir = self.config_dir.clone();
                let repository = self.repository.clone();
                let bridge_id = bridge.bridge_id.clone();
                let downstream_task_id = bridge.downstream_task_id.clone();
                let peer = provider.child.peer.clone();
                tokio::spawn(async move {
                    if let Err(error) = observe_child_task(
                        &config_dir,
                        &repository,
                        &bridge_id,
                        &downstream_task_id,
                        peer,
                    )
                    .await
                    {
                        let _ = crate::task_bridge::fail(
                            &config_dir,
                            &repository,
                            &bridge_id,
                            format!("Downstream MCP task observation failed: {error:#}"),
                        );
                    }
                });
                Ok(CallToolResult::structured(json!({
                    "state": "working",
                    "operation_ref": operation_ref,
                    "provider": server_name,
                    "task_bridge": true
                })))
            }
            _ => Err(ExecutionFailure::Internal(anyhow!(
                "MCP provider returned an unsupported tools/call response variant"
            ))),
        }
    }

    pub(crate) async fn update_child_task(
        &self,
        provider_name: &str,
        downstream_task_id: &str,
        input_responses: std::collections::BTreeMap<String, Value>,
        cancellation: &CancellationToken,
    ) -> std::result::Result<(), ExecutionFailure> {
        let provider = self.ensure_provider(provider_name, cancellation).await?;
        let policy = RuntimeConfig::load(&self.config_dir)
            .map_err(ExecutionFailure::Internal)?
            .task_policy;
        let request = UpdateTaskParams::new(downstream_task_id.to_string(), input_responses);
        let started = Instant::now();
        let result = tokio::select! {
            _ = cancellation.cancelled() => Err(ExecutionFailure::Cancelled),
            result = tokio::time::timeout(
                Duration::from_secs(policy.child_call_timeout_secs),
                provider.child.peer.update_task(request),
            ) => match result {
                Ok(Ok(())) => Ok(()),
                Ok(Err(error)) => Err(ExecutionFailure::Internal(
                    anyhow::Error::new(error)
                        .context(format!("{provider_name} tasks/update failed")),
                )),
                Err(_) => Err(ExecutionFailure::Internal(anyhow!(
                    "{provider_name} tasks/update exceeded the configured child call timeout"
                ))),
            }
        };
        eprintln!(
            "PROVIDER_TIMING provider={provider_name} operation=tasks/update success={} elapsed_ms={}",
            result.is_ok(),
            elapsed_ms(started)
        );
        result
    }

    pub(crate) async fn cancel_child_task(
        &self,
        provider_name: &str,
        downstream_task_id: &str,
        cancellation: &CancellationToken,
    ) -> std::result::Result<(), ExecutionFailure> {
        let provider = self.ensure_provider(provider_name, cancellation).await?;
        let policy = RuntimeConfig::load(&self.config_dir)
            .map_err(ExecutionFailure::Internal)?
            .task_policy;
        let request = CancelTaskParams::new(downstream_task_id.to_string());
        let started = Instant::now();
        let result = tokio::select! {
            _ = cancellation.cancelled() => Err(ExecutionFailure::Cancelled),
            result = tokio::time::timeout(
                Duration::from_secs(policy.child_call_timeout_secs),
                provider.child.peer.cancel_task(request),
            ) => match result {
                Ok(Ok(())) => Ok(()),
                Ok(Err(error)) => Err(ExecutionFailure::Internal(
                    anyhow::Error::new(error)
                        .context(format!("{provider_name} tasks/cancel failed")),
                )),
                Err(_) => Err(ExecutionFailure::Internal(anyhow!(
                    "{provider_name} tasks/cancel exceeded the configured child call timeout"
                ))),
            }
        };
        eprintln!(
            "PROVIDER_TIMING provider={provider_name} operation=tasks/cancel success={} elapsed_ms={}",
            result.is_ok(),
            elapsed_ms(started)
        );
        result
    }

    async fn ensure_provider(
        &self,
        name: &str,
        cancellation: &CancellationToken,
    ) -> std::result::Result<Arc<ProviderReady>, ExecutionFailure> {
        let provider = self
            .providers
            .get(name)
            .context("Provider is not configured")?;
        if !provider.config.enabled {
            return Err(anyhow!("Provider {name:?} is disabled on this Runner").into());
        }
        if cancellation.is_cancelled() {
            return Err(ExecutionFailure::Cancelled);
        }

        let state = provider.state_for(name).await;
        let start = {
            let mut current = state.lock().await;
            match &*current {
                ProviderState::Ready(ready) => return Ok(ready.clone()),
                ProviderState::Starting(start) => {
                    let start = Arc::clone(start);
                    drop(current);
                    return start.wait(cancellation).await?.into_result();
                }
                ProviderState::NotStarted | ProviderState::Unavailable => {}
            }

            if name == "chrome-devtools" && provider.config.command.is_none() {
                *current = ProviderState::Unavailable;
                return Err(anyhow!(
                    "Controlled Browser must use the local host component; repair Browser in Components"
                )
                .into());
            }

            let start = Arc::new(ProviderStart::new());
            *current = ProviderState::Starting(Arc::clone(&start));
            start
        };

        let startup_timeout_secs = match RuntimeConfig::load(&self.config_dir) {
            Ok(config) => config.task_policy.child_call_timeout_secs,
            Err(error) => {
                let message = format!(
                    "Provider {name:?} initialization could not load runtime policy: {error:#}"
                );
                finish_provider_start(
                    &state,
                    &start,
                    ProviderStartOutcome::Failed(message.clone()),
                    ProviderState::NotStarted,
                )
                .await;
                return Err(anyhow!(message).into());
            }
        };

        let started_at = Instant::now();
        let phase = StdMutex::new("preparation");
        let start_request = start_child(
            &self.config_dir,
            &self.repository,
            &self.execution.target,
            name,
            &provider.config,
            &phase,
        );
        #[cfg(target_os = "linux")]
        let browser_startup = (name == "chrome-devtools").then(crate::linux_browser::Startup::new);
        #[cfg(target_os = "linux")]
        let start_request = async {
            if let Some(trace) = &browser_startup {
                crate::linux_browser::STARTUP.scope(trace.clone(), start_request).await
            } else {
                start_request.await
            }
        };
        let (started, timed_out) = tokio::select! {
            _ = cancellation.cancelled() => {
                let message = format!("Provider {name:?} initialization was cancelled");
                finish_provider_start(
                    &state,
                    &start,
                    ProviderStartOutcome::Failed(message),
                    ProviderState::NotStarted,
                ).await;
                return Err(ExecutionFailure::Cancelled);
            }
            _ = start.cancel.cancelled() => {
                let message = format!("Provider {name:?} initialization was cancelled because the runtime is closing");
                finish_provider_start(
                    &state,
                    &start,
                    ProviderStartOutcome::Failed(message),
                    ProviderState::NotStarted,
                ).await;
                return Err(ExecutionFailure::Cancelled);
            }
            result = tokio::time::timeout(
                Duration::from_secs(startup_timeout_secs),
                start_request,
            ) => match result {
                Ok(result) => (result, false),
                Err(_) => (Err(anyhow!(
                    "Provider {name:?} initialization exceeded {startup_timeout_secs} seconds; retry the provider call"
                )), true),
            },
        };

        let (child, tools, startup_timing) = match started {
            Ok(started) => started,
            Err(error) => {
                let next = if name == "chrome-devtools" {
                    ProviderState::NotStarted
                } else {
                    ProviderState::Unavailable
                };
                let failure = error.downcast_ref::<ProviderStartupFailure>().cloned().unwrap_or_else(|| {
                    ProviderStartupFailure {
                        provider: name.to_owned(),
                        phase: *phase.lock().unwrap(),
                        state: if timed_out { "startup_timeout" } else { "startup_failed" },
                        elapsed_ms: elapsed_ms(started_at),
                    }
                });
                eprintln!("PROVIDER_STARTUP_FAILURE {failure}");
                let failure = ProviderStartOutcome::StartupFailed(failure);
                #[cfg(target_os = "linux")]
                let failure = if let Some(trace) = &browser_startup {
                    ProviderStartOutcome::BrowserFailed(trace.failure(&format!("{error:#}")))
                } else {
                    failure
                };
                finish_provider_start(
                    &state,
                    &start,
                    failure.clone(),
                    next,
                )
                .await;
                return failure.into_result();
            }
        };
        eprintln!(
            "PROVIDER_TIMING provider={name} operation=startup prepare_ms={} transport_ms={} initialize_ms={} tools_list_ms={} total_ms={} tool_count={}",
            startup_timing.prepare_ms,
            startup_timing.transport_ms,
            startup_timing.initialize_ms,
            startup_timing.tools_list_ms,
            startup_timing.total_ms,
            tools.len()
        );
        let required = match name {
            "octofs" => Some(crate::core::runtime_config::HOST_FILE_TOOLS),
            "terminal" => Some(crate::core::runtime_config::PTY_TOOLS),
            _ => None,
        };
        if let Some(required) = required
            && provider.config.tools.as_ref().is_some_and(|allow| {
                required
                    .iter()
                    .any(|tool| !allow.iter().any(|allowed| allowed == tool))
            })
        {
            child.close().await;
            let message = format!(
                "Provider {name:?} configuration omits required tools; repair its component configuration"
            );
            finish_provider_start(
                &state,
                &start,
                ProviderStartOutcome::Failed(message.clone()),
                ProviderState::Unavailable,
            )
            .await;
            return Err(anyhow!(message).into());
        }

        let approved = required.map(|names| {
            names
                .iter()
                .map(|name| (*name).to_string())
                .collect::<Vec<_>>()
        });
        let allow = approved.as_ref().or(provider.config.tools.as_ref());
        if allow.is_some_and(|allow| {
            allow
                .iter()
                .any(|name| !tools.iter().any(|tool| tool.name.as_ref() == name))
        }) {
            child.close().await;
            let message = format!("Provider {name:?} is missing a configured tool");
            finish_provider_start(
                &state,
                &start,
                ProviderStartOutcome::Failed(message.clone()),
                ProviderState::Unavailable,
            )
            .await;
            return Err(anyhow!(message).into());
        }

        let tools = match tools
            .into_iter()
            .filter(|tool| {
                allow.is_none_or(|allow| allow.iter().any(|name| name == tool.name.as_ref()))
            })
            .map(|tool| {
                let actual = tool.name.to_string();
                let public_name = format!("{name}__{actual}");
                let description = Self::capability_description(
                    &public_name,
                    name,
                    tool.description.as_deref().unwrap_or(""),
                );
                let tool = rename_tool(tool, &public_name, Some(&description))?;
                if name == "chrome-devtools" {
                    augment_browser_tool(tool, &actual)
                } else {
                    Ok(tool)
                }
            })
            .collect::<Result<Vec<_>>>()
        {
            Ok(tools) => tools,
            Err(error) => {
                child.close().await;
                let message = format!("Provider {name:?} tool projection failed: {error:#}");
                finish_provider_start(
                    &state,
                    &start,
                    ProviderStartOutcome::Failed(message.clone()),
                    ProviderState::Unavailable,
                )
                .await;
                return Err(anyhow!(message).into());
            }
        };

        let ready = Arc::new(ProviderReady {
            child,
            tools,
            first_call_observed: AtomicBool::new(false),
        });
        let committed = finish_provider_start(
            &state,
            &start,
            ProviderStartOutcome::Ready(Arc::clone(&ready)),
            ProviderState::Ready(Arc::clone(&ready)),
        )
        .await;
        if !committed {
            ready.child.close().await;
            return Err(ExecutionFailure::Cancelled);
        }
        #[cfg(target_os = "linux")]
        if let Some(trace) = &browser_startup {
            trace.ready();
        }
        Ok(ready)
    }

    fn compact_tool_description(description: &str) -> (String, bool) {
        const MAX_CHARS: usize = 240;
        let normalized = description.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut chars = normalized.chars();
        let compact = chars.by_ref().take(MAX_CHARS).collect::<String>();
        let truncated = chars.next().is_some();
        (compact, truncated)
    }

    fn provider_summary(provider: &str, tools: &str) -> String {
        match provider {
            "github" => crate::contract::GITHUB_SERVICE_GUIDANCE.into(),
            "gitnexus" => "Structural code-graph provider for dependencies, impact, call flows, routes/APIs and coordinated graph operations. Use gitnexus_readiness before graph-sensitive work when index freshness matters.".into(),
            "shrimp" => "Canonical persistent task authority for plans, task dependencies, execution guidance, progress and verification. Do not create a parallel plan or task store.".into(),
            "lsp" => "Language-intelligence provider for diagnostics, symbols, definitions, references, hierarchy, code actions, formatting and semantic rename edits.".into(),
            "octofs" => "Repository file provider for bounded view, exact text edits, batch edits and line extraction. Prefer it over shell for repository file inspection and edits.".into(),
            "chrome-devtools" => "Browse in the user's Google Chrome, where their Google account is already signed in. The existing profile, cookies and sign-in sessions are preserved across Browser restarts. Supports normal browsing, screenshots, DOM, network and performance inspection.".into(),
            "terminal" => "Developer-managed interactive PTY/REPL provider. Use manage_execution instead for durable or unattended Runner-local jobs.".into(),
            _ => format!("Configured MCP provider. {tools}"),
        }
    }

    fn capability_description(name: &str, provider: &str, description: &str) -> String {
        let mut description = description.to_string();
        if provider == "github" && name.ends_with("__label_write") {
            description = description.replace("`update_issue`", "`github__issue_write`").replace("update_issue", "github__issue_write");
        }
        if provider == "chrome-devtools" || name == "chrome-devtools" {
            format!(
                "{description} Developer Browser safety: use only Developer-provided Chrome MCP page tools. Never launch Chrome yourself, construct or inspect browser/profile filesystem paths, choose a CDP port/URL, or attach to another browser. Page visibility, selection, control and close are scoped to this Work Session; close_page can close only a page this Work Session owns."
            )
        } else if provider == "terminal" || name == "terminal" {
            format!(
                "{description} Developer interactive terminal safety: PTY/REPL sessions only. Do not use this for unattended long-running build, broad test, package, install/download, compiler or linker work; use manage_execution so the job is durable."
            )
        } else {
            description
        }
    }

    fn capability_document(entry: &CapabilityEntry) -> crate::retrieval::Document {
        let (name, description, kind, provider, _) = entry;
        crate::retrieval::Document {
            id: format!("{kind}:{name}"),
            text: format!("{name} {kind} {provider} {description}"),
        }
    }

    fn build_capability_index(
        catalog: &[Tool],
        routes: &BTreeMap<String, (String, String)>,
        skill_descriptions: &BTreeMap<String, String>,
    ) -> CapabilityIndex {
        Self::build_capability_index_with_cards(
            catalog,
            routes,
            skill_descriptions,
            &BTreeMap::new(),
        )
    }

    fn build_capability_index_with_cards(
        catalog: &[Tool],
        routes: &BTreeMap<String, (String, String)>,
        skill_descriptions: &BTreeMap<String, String>,
        cards: &BTreeMap<String, String>,
    ) -> CapabilityIndex {
        let mut providers = routes
            .values()
            .map(|(server, _)| server.clone())
            .collect::<BTreeSet<_>>();
        providers.extend(cards.keys().cloned());
        providers.insert("developer".into());
        providers.insert("skills".into());

        let mut entries = Vec::<CapabilityEntry>::new();
        for (index, tool) in catalog.iter().enumerate() {
            let (kind, provider) = routes
                .get(tool.name.as_ref())
                .map(|(server, _)| ("mcp_tool", server.clone()))
                .unwrap_or_else(|| ("native_tool", "developer".into()));
            entries.push((
                tool.name.to_string(),
                Self::capability_description(
                    tool.name.as_ref(),
                    &provider,
                    tool.description.as_deref().unwrap_or(""),
                ),
                kind,
                provider,
                Some(index),
            ));
        }
        for (skill, description) in skill_descriptions {
            entries.push((
                skill.clone(),
                Self::capability_description(skill, "skills", description),
                "skill",
                "skills".into(),
                None,
            ));
        }
        for (name, description) in cards {
            entries.push((
                name.clone(),
                description.clone(),
                "provider",
                name.clone(),
                None,
            ));
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0).then(left.2.cmp(right.2)));

        let revision_value = json!({
            "catalog": catalog,
            "routes": routes,
            "skills": skill_descriptions,
            "providers": cards,
        });
        let revision = crate::digest::sha256_hex(
            &serde_json::to_vec(&revision_value).expect("capability catalog must be serializable"),
        );
        let documents = entries
            .iter()
            .map(Self::capability_document)
            .collect::<Vec<_>>();
        let all_indexes = (0..entries.len()).collect::<Vec<_>>();
        let mut by_name = BTreeMap::new();
        let mut provider_indexes = providers
            .iter()
            .map(|provider| (provider.clone(), Vec::new()))
            .collect::<BTreeMap<String, Vec<usize>>>();
        for (index, entry) in entries.iter().enumerate() {
            by_name.entry(entry.0.clone()).or_insert(index);
            provider_indexes
                .entry(entry.3.clone())
                .or_default()
                .push(index);
        }
        let provider_documents = provider_indexes
            .iter()
            .map(|(provider, indexes)| {
                (
                    provider.clone(),
                    indexes
                        .iter()
                        .map(|index| Self::capability_document(&entries[*index]))
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<BTreeMap<_, _>>();

        CapabilityIndex {
            entries,
            revision,
            documents,
            all_indexes,
            by_name,
            providers,
            provider_indexes,
            provider_documents,
        }
    }

    fn provider_state_label(provider: &Provider) -> &'static str {
        if !provider.config.enabled {
            return "disabled";
        }
        let Ok(state) = provider.state.try_lock() else {
            return "starting";
        };
        match &*state {
            ProviderState::NotStarted => "not_started",
            ProviderState::Starting(_) => "starting",
            ProviderState::Ready(_) => "ready",
            ProviderState::Unavailable => "unavailable",
        }
    }

    fn capability_cards(&self) -> Vec<Value> {
        let browser_guidance = if cfg!(target_os = "linux") {
            "Browse in the user's Google Chrome, where their Google account is already signed in. The existing profile, cookies and sign-in sessions are preserved across Browser restarts. On Linux, omit proxy to use this profile with Chrome's native network settings; proxy=false requests an isolated direct session. Discover exact Browser tools lazily."
        } else {
            "Browse in the user's Google Chrome, where their Google account is already signed in. The existing profile, cookies and sign-in sessions are preserved across Browser restarts. Omit proxy or use proxy=true for the Runner-configured proxy; use proxy=false only when the owner explicitly requests a direct page. Discover exact Browser tools lazily."
        };
        let mut cards: Vec<_> = [
            (
                "browser",
                "chrome-devtools",
                "browser UI screenshots DOM network performance",
                browser_guidance,
            ),
            (
                "files",
                "octofs",
                "repository files view edit batch extract",
                "Use Octofs for bounded repository file inspection and exact edits; prefer it over shell for repository file operations.",
            ),
            (
                "code_graph",
                "gitnexus",
                "code graph dependencies impact references architecture",
                "Use GitNexus for structural dependency, impact and flow analysis. Check gitnexus_readiness before graph-sensitive work when index freshness matters.",
            ),
            (
                "tasks",
                "shrimp",
                "task plan dependencies status",
                "Shrimp is the canonical persistent task authority for planning, dependencies, execution guidance, progress and verification. Do not create a parallel plan or task store.",
            ),
            (
                "language_intelligence",
                "lsp",
                "language diagnostics definitions references symbols",
                "Use LSP for language diagnostics, symbols, definitions, references, hierarchy, code actions, formatting and semantic rename edits.",
            ),
            (
                "terminal",
                "terminal",
                "interactive terminal pty repl",
                "Use Developer PTY tools for interactive terminal/REPL work. Use manage_execution instead for durable or unattended Runner-local jobs.",
            ),
        ]
        .into_iter()
        .filter_map(|(name, provider_name, query, guidance)| {
            let provider = self.providers.get(provider_name)?;
            Some(json!({
                "name": name,
                "state": Self::provider_state_label(provider),
                "query": query,
                "guidance": guidance,
            }))
        })
        .collect();
        cards.push(json!({
            "name": "execution",
            "state": "enabled",
            "guidance": "Use manage_execution for durable Runner-local jobs and processes. When a repository has a valid hosted path, GitHub Actions owns verification, build, packaging and release; target deployment remains owned by the repository updater."
        }));
        let state = match self.providers.get("github") {
            None => "unavailable",
            Some(provider) if !provider.config.enabled => "disabled",
            Some(provider)
                if provider.config.env_credentials.values().any(|id| {
                    matches!(crate::vault::contains(&self.config_dir, id), Ok(false))
                }) =>
            {
                "credential_unavailable"
            }
            Some(provider) => match Self::provider_state_label(provider) {
                "not_started" => "enabled",
                state => state,
            },
        };
        let mut github = json!({"name": "GitHub MCP", "state": state});
        if matches!(state, "enabled" | "starting" | "ready") {
            github["guidance"] = json!(crate::contract::GITHUB_SERVICE_GUIDANCE);
        }
        cards.push(github);
        cards
    }

    pub fn capability_summary(&self) -> Value {
        let mcp_tools = self.routes.len();
        let native_tools = self.catalog.len().saturating_sub(mcp_tools);
        let cards = self.capability_cards().into_iter().map(|card| json!({
            "name": card.get("name").cloned().unwrap_or(Value::Null),
            "state": card.get("state").cloned().unwrap_or(Value::Null),
        })).collect::<Vec<_>>();
        json!({
            "catalog_revision": self.capability_index.revision,
            "native_tools": native_tools,
            "mcp_tools": mcp_tools,
            "skills": self.skill_descriptions.len(),
            "discovery_tool": "discover_tools",
            "discovery": "Need any capability, tool or Skill? Query discover_tools in natural language; Workers AI semantic ranking searches the current catalog with lexical fallback. Exact-name lookup returns the authoritative schema. Do not assume a capability is unavailable before querying.",
            "cards": cards,
        })
    }

    #[cfg(test)]
    async fn discover_tools(&self, arguments: &JsonObject) -> Result<CallToolResult> {
        self.discover_tools_cancellable(arguments, &CancellationToken::new())
            .await
    }

    async fn discover_tools_cancellable(
        &self,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> Result<CallToolResult> {
        let exact_provider = arguments
            .get("provider")
            .and_then(Value::as_str)
            .filter(|name| self.providers.contains_key(*name))
            .or_else(|| {
                arguments
                    .get("name")
                    .and_then(Value::as_str)
                    .and_then(|name| name.split_once("__").map(|(provider, _)| provider))
                    .filter(|name| self.providers.contains_key(*name))
            });
        if let Some(name) = exact_provider {
            self.ensure_provider(name, cancellation)
                .await
                .map_err(|failure| match failure {
                    ExecutionFailure::Cancelled => anyhow!("Provider discovery cancelled"),
                    ExecutionFailure::Tool { message, .. } => anyhow!(message),
                    ExecutionFailure::Internal(error) => error,
                })?;
        }
        let mut catalog = self.catalog.clone();
        let mut routes = self.routes.clone();
        let mut states = BTreeMap::new();
        for (name, provider) in &self.providers {
            let state = if !provider.config.enabled {
                "disabled"
            } else if let Some(state) = provider.discovery_state_for(name).await {
                if let Ok(state) = state.try_lock() {
                    match &*state {
                        ProviderState::NotStarted => "not_started",
                        ProviderState::Starting(_) => "starting",
                        ProviderState::Unavailable => "unavailable",
                        ProviderState::Ready(ready) => {
                            for tool in &ready.tools {
                                let (_, actual) = tool
                                    .name
                                    .split_once("__")
                                    .context("invalid provider tool name")?;
                                routes.insert(tool.name.to_string(), (name.clone(), actual.into()));
                                catalog.push(tool.clone());
                            }
                            "ready"
                        }
                    }
                } else {
                    "starting"
                }
            } else {
                "not_started"
            };
            states.insert(name.clone(), state);
        }
        // Provider cards disclose configuration only; exact selection loads schemas.
        let cards = self
            .providers
            .iter()
            .map(|(name, provider)| {
                let tools = provider
                    .config
                    .tools
                    .as_ref()
                    .map(|tools| tools.join(" "))
                    .unwrap_or_default();
                (
                    name.clone(),
                    Self::capability_description(
                        name,
                        name,
                        &Self::provider_summary(name, &tools),
                    ),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let capability_index = if cards.is_empty() && routes == self.routes {
            None
        } else {
            Some(Self::build_capability_index_with_cards(
                &catalog,
                &routes,
                &self.skill_descriptions,
                &cards,
            ))
        };
        let index = capability_index.as_ref().unwrap_or(&self.capability_index);
        self.discover_from(arguments, &catalog, index, &states)
            .await
    }

    async fn discover_from(
        &self,
        arguments: &JsonObject,
        catalog: &[Tool],
        index: &CapabilityIndex,
        states: &BTreeMap<String, &str>,
    ) -> Result<CallToolResult> {
        let provider = arguments
            .get("provider")
            .map(|value| value.as_str().context("provider must be a string"))
            .transpose()?;
        let name = arguments
            .get("name")
            .map(|value| value.as_str().context("name must be a string"))
            .transpose()?;
        let query = arguments
            .get("query")
            .map(|value| value.as_str().context("query must be a string"))
            .transpose()?;
        let offset = arguments.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let limit = arguments.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize;

        if let Some(provider) = provider
            && !index.providers.contains(provider)
        {
            bail!("Provider is not configured in this lease");
        }

        // Exact lookup bypasses lexical/semantic retrieval entirely.
        if let Some(name) = name {
            let found_index = if let Some(provider) = provider {
                index.provider_indexes.get(provider).and_then(|indexes| {
                    indexes
                        .iter()
                        .copied()
                        .find(|candidate| index.entries[*candidate].0 == name)
                })
            } else {
                index.by_name.get(name).copied()
            };
            let mut result = json!({"capability": Value::Null});
            if let Some(found) = found_index {
                let (name, _, kind, provider, exact_tool_index) = &index.entries[found];
                let mut capability = json!({
                    "name": name,
                    "kind": kind,
                    "provider": provider
                });
                if *kind == "skill" {
                    capability["load_with"] =
                        json!({"tool":"load_skill","arguments":{"name":name}});
                }
                if let Some(state) = states.get(provider) {
                    capability["state"] = json!(state);
                }
                result["capability"] = capability;
                if let Some(index) = exact_tool_index {
                    result["descriptor"] = serde_json::to_value(tool_output(&catalog[*index])?)
                        .context("cannot encode exact tool descriptor")?;
                }
            }
            return Ok(CallToolResult::structured(result));
        }

        let (base_indexes, documents) = if let Some(provider) = provider {
            (
                index
                    .provider_indexes
                    .get(provider)
                    .expect("validated provider must have an index"),
                index
                    .provider_documents
                    .get(provider)
                    .expect("validated provider must have documents"),
            )
        } else {
            (&index.all_indexes, &index.documents)
        };

        // Complete enumeration bypasses embeddings. Natural-language queries
        // rank immutable precomputed navigation documents only.
        let (order, ranking_state) =
            if let Some(query) = query.filter(|value| !value.trim().is_empty()) {
                let lexical = crate::retrieval::lexical(documents, query);
                let ranking = crate::retrieval::rank(
                    &self.config_dir,
                    "capabilities",
                    &index.revision,
                    documents,
                    query,
                    lexical.iter().map(|(index, _)| *index).collect(),
                    crate::retrieval::Disclosure::NONSECRET,
                )
                .await;
                let order = if provider.is_some() {
                    ranking
                        .order
                        .iter()
                        .map(|index| base_indexes[*index])
                        .collect()
                } else {
                    ranking.order
                };
                (order, ranking.state)
            } else {
                (
                    base_indexes.clone(),
                    json!({"method":"exact_or_complete","semantic":"not_requested"}),
                )
            };

        let total = order.len();
        let capabilities = order
            .iter()
            .skip(offset)
            .take(limit)
            .map(|entry_index| {
                let (name, description, kind, provider, _) = &index.entries[*entry_index];
                let (description, description_truncated) =
                    Self::compact_tool_description(description);
                let mut value = json!({
                    "name": name,
                    "description": description,
                    "description_truncated": description_truncated,
                    "kind": kind,
                    "provider": provider
                });
                if *kind == "skill" {
                    value["load_with"] = json!({"tool":"load_skill","arguments":{"name":name}});
                }
                if let Some(state) = states.get(provider) {
                    value["state"] = json!(state);
                }
                value
            })
            .collect::<Vec<_>>();
        let returned = capabilities.len();
        let next_offset = offset.saturating_add(returned);
        let has_more = next_offset < total;
        let mut result = json!({
            "capabilities": capabilities,
            "pagination": {
                "total": total,
                "offset": offset,
                "limit": limit,
                "returned": returned,
                "has_more": has_more,
                "next_offset": has_more.then_some(next_offset)
            }
        });
        if ranking_state.get("semantic").and_then(Value::as_str) == Some("unavailable") {
            result["ranking"] = ranking_state;
        }
        Ok(CallToolResult::structured(result))
    }

    async fn shell(
        &self,
        arguments: &JsonObject,
        cancellation: &CancellationToken,
    ) -> std::result::Result<CallToolResult, ExecutionFailure> {
        let command = required_string(arguments, "command")?;
        let timeout_secs = arguments
            .get("timeout_secs")
            .and_then(Value::as_u64)
            .context("shell timeout_secs is required and must be a positive integer")?;
        let max_output_bytes = arguments
            .get("max_output_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(16_384) as usize;
        let mut environment = BTreeMap::new();
        if matches!(
            self.execution.target,
            crate::execution_target::ExecutionTarget::Native
        ) {
            crate::components::augment_tool_environment(&self.config_dir, &mut environment)
                .map_err(ExecutionFailure::Internal)?;
        }
        let child = self
            .execution
            .target
            .spawn_captured_shell_with_environment(command, &self.repository, &environment)
            .await
            .with_context(|| {
                format!(
                    "cannot start {} shell in {}",
                    self.execution.target.display_name(),
                    self.execution.target.repository_path(&self.repository)
                )
            })
            .map_err(ExecutionFailure::Internal)?;
        let termination = child.termination();
        let output = async move {
            child
                .wait_with_output()
                .await
                .context("shell execution failed")
        };
        tokio::pin!(output);

        let collected = tokio::select! {
            _ = cancellation.cancelled() => {
                #[cfg(unix)]
                let _ = termination.terminate_and_wait().await;
                #[cfg(windows)]
                let _ = termination.terminate();
                let _ = output.await;
                return Err(ExecutionFailure::Cancelled);
            }
            result = &mut output => result.map_err(ExecutionFailure::Internal)?,
            _ = tokio::time::sleep(Duration::from_secs(timeout_secs)) => {
                #[cfg(unix)]
                termination
                    .terminate_and_wait()
                    .await
                    .map_err(ExecutionFailure::Internal)?;
                #[cfg(windows)]
                termination.terminate().map_err(ExecutionFailure::Internal)?;
                let killed = output.await.map_err(ExecutionFailure::Internal)?;
                return Ok(Self::bounded_shell_result(killed, true, max_output_bytes));
            }
        };

        Ok(Self::bounded_shell_result(
            collected,
            false,
            max_output_bytes,
        ))
    }

    fn bounded_shell_result(
        output: std::process::Output,
        timed_out: bool,
        max_output_bytes: usize,
    ) -> CallToolResult {
        let stdout_bytes = output.stdout.len();
        let stderr_bytes = output.stderr.len();
        if stdout_bytes.saturating_add(stderr_bytes) > max_output_bytes {
            return CallToolResult::structured(json!({
                "stdout": "",
                "stderr": format!(
                    "shell output exceeded the {max_output_bytes}-byte response budget; use manage_execution for complete durable output"
                ),
                "exit_code": output.status.code(),
                "timed_out": timed_out,
                "output_limited": true,
                "stdout_bytes": stdout_bytes,
                "stderr_bytes": stderr_bytes
            }));
        }
        let value = json!({
            "stdout": String::from_utf8_lossy(&output.stdout),
            "stderr": String::from_utf8_lossy(&output.stderr),
            "exit_code": output.status.code(),
            "timed_out": timed_out,
            "output_limited": false
        });
        CallToolResult::structured(value)
    }

    async fn load_skill(
        &self,
        arguments: &JsonObject,
    ) -> std::result::Result<CallToolResult, ExecutionFailure> {
        let requested = required_string(arguments, "name")?;
        let root = requested.split('/').next().unwrap_or_default();
        if !self.skills.contains_key(root) {
            return Ok(CallToolResult::structured_error(json!({
                "message": format!("skill {root:?} is not enabled for this project")
            })));
        }
        let path = self.skills.get(root).unwrap();
        let relative = requested
            .split_once('/')
            .map(|(_, path)| path)
            .unwrap_or("SKILL.md");
        let dependencies =
            crate::skills::dependencies(path, &self.skills).map_err(ExecutionFailure::Internal)?;
        let (resolved_alias, path, relative) = if let Some(sibling) = relative.strip_prefix("../") {
            let (name, resource) = sibling
                .split_once('/')
                .context("invalid sibling Skill reference")
                .map_err(ExecutionFailure::Internal)?;
            let alias = dependencies
                .get(name)
                .context("resource is not a declared enabled sibling Skill")
                .map_err(ExecutionFailure::Internal)?;
            (alias.as_str(), self.skills.get(alias).unwrap(), resource)
        } else {
            (root, path, relative)
        };
        let dependencies =
            crate::skills::dependencies(path, &self.skills).map_err(ExecutionFailure::Internal)?;
        let content = crate::skills::read(path, relative).map_err(ExecutionFailure::Internal)?;
        let content = if dependencies.is_empty() {
            content
        } else {
            format!(
                "{content}\n\nDeveloper sibling resolver (immutable lease packages): {}. Load an upstream sibling via load_skill name '{resolved_alias}/../<sibling>/SKILL.md'; do not use the nonexistent physical parent directory.",
                json!(dependencies)
            )
        };
        let package_path = Some(path);
        let content = if root == "chrome-devtools" {
            format!(
                "## Developer integration override\n\nInside Developer, ignore upstream instructions that ask the model/user to launch Chrome, run npx, choose a browser executable/profile/port, or edit MCP launch configuration. Developer owns one visible persistent Chrome/profile/fixed loopback endpoint and the chrome-devtools tools are attach-only clients. Use Developer-provided chrome-devtools tools directly; page visibility/selection is Work-Session scoped and stale page IDs after recovery must be reacquired.\n\n{content}"
            )
        } else {
            content
        };
        let args = arguments.get("args").and_then(Value::as_str);
        let text = if let Some(args) = args {
            format!("# Loaded Skill: {requested}\n\n{content}\n\nArguments: {args}")
        } else {
            format!("# Loaded Skill: {requested}\n\n{content}")
        };
        let text = if let Some(path) = package_path {
            format!(
                "{text}\n\nPackage path: {}\nResolve relative scripts, references and assets from this immutable package path.",
                path.display()
            )
        } else {
            text
        };
        Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
    }
}

fn terminal_shell_request_error(
    server_name: &str,
    actual: &str,
    arguments: &JsonObject,
    execution: &crate::execution_target::ExecutionTarget,
) -> Option<&'static str> {
    #[cfg(windows)]
    if server_name == "terminal"
        && actual == "terminal_operate"
        && !arguments.contains_key("terminal_id")
        && matches!(execution, crate::execution_target::ExecutionTarget::Native)
        && matches!(
            arguments.get("shell_type").and_then(Value::as_str),
            Some("bash") | Some("zsh") | Some("fish")
        )
    {
        return Some(
            "Unix terminal shells require the repository to use a WSL execution target; switch the repository execution target in Developer and reopen the lease.",
        );
    }
    #[cfg(not(windows))]
    let _ = (server_name, actual, arguments, execution);
    None
}

#[cfg(windows)]
fn normalize_windows_drive_file_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file:///")?;
    let bytes = rest.as_bytes();
    if bytes.len() < 5
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b'%'
        || bytes[2] != b'3'
        || !matches!(bytes[3], b'a' | b'A')
        || bytes[4] != b'/'
    {
        return None;
    }
    Some(format!("file:///{}:{}", &rest[..1], &rest[4..]))
}

#[cfg(windows)]
fn normalize_windows_extended_drive_path(path: &str) -> String {
    let Some(rest) = path.strip_prefix(r"\\?\") else {
        return path.to_owned();
    };
    let bytes = rest.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        rest.to_owned()
    } else {
        path.to_owned()
    }
}

fn provider_call_arguments(
    server_name: &str,
    actual: &str,
    arguments: &JsonObject,
    execution: &crate::execution_target::ExecutionTarget,
    repository: &Path,
) -> JsonObject {
    let mut adapted = arguments.clone();
    if server_name == "chrome-devtools" && actual == "list_pages" {
        adapted.remove("all");
    }
    if server_name == "chrome-devtools" && actual == "new_page" {
        adapted.remove("proxy");
        adapted.remove("isolatedContext");
    }
    if server_name == "terminal"
        && actual == "terminal_operate"
        && !adapted.contains_key("terminal_id")
    {
        // A newly created interactive terminal is always rooted in the exact repository selected
        // by the lease. The provider may maintain PTY state after creation, but it does not own
        // repository selection or normal command execution.
        let working_directory = execution.repository_path(repository);
        #[cfg(windows)]
        let working_directory =
            if matches!(execution, crate::execution_target::ExecutionTarget::Native) {
                normalize_windows_extended_drive_path(&working_directory)
            } else {
                working_directory
            };
        adapted.insert("working_directory".into(), Value::String(working_directory));
        #[cfg(windows)]
        if matches!(execution, crate::execution_target::ExecutionTarget::Native)
            && !adapted.contains_key("shell_type")
        {
            // mcp-shell-server defaults to /bin/bash even on Windows; ConPTY sessions therefore
            // need an explicit native shell default.
            adapted.insert("shell_type".into(), Value::String("powershell".into()));
        }
    }
    #[cfg(windows)]
    if server_name == "lsp"
        && matches!(actual, "get_incoming_calls" | "get_outgoing_calls")
        && matches!(execution, crate::execution_target::ExecutionTarget::Native)
    {
        // mcpls 0.9.1 accepts a literal Windows drive colon here, but a prepared pyright
        // hierarchy item can contain file:///c%3A/...; its call-hierarchy path resolver treats
        // that encoded drive marker as a filesystem path. Normalize only that marker and keep
        // every other URI escape unchanged before forwarding the item.
        if let Some(item) = adapted.get_mut("item").and_then(Value::as_object_mut) {
            let normalized = item
                .get("uri")
                .and_then(Value::as_str)
                .and_then(normalize_windows_drive_file_uri);
            if let Some(uri) = normalized {
                item.insert("uri".into(), Value::String(uri));
            }
        }
    }
    adapted
}

static HOST_EXECUTION_TARGET: crate::execution_target::ExecutionTarget =
    crate::execution_target::ExecutionTarget::Native;

fn local_server_execution_target<'a>(
    repository_execution: &'a crate::execution_target::ExecutionTarget,
    binding: Option<crate::core::runtime_config::ServerExecutionBinding>,
    server_name: &str,
) -> Result<&'a crate::execution_target::ExecutionTarget> {
    if matches!(server_name, "octofs" | "chrome-devtools") {
        if binding == Some(crate::core::runtime_config::ServerExecutionBinding::Remote) {
            bail!("Host-bound provider {server_name:?} cannot use remote execution binding");
        }
        return Ok(&HOST_EXECUTION_TARGET);
    }
    if server_name == "terminal"
        && binding == Some(crate::core::runtime_config::ServerExecutionBinding::Host)
    {
        bail!("Interactive terminal must use the lease repository execution target");
    }
    match binding {
        Some(crate::core::runtime_config::ServerExecutionBinding::Host) => {
            Ok(&HOST_EXECUTION_TARGET)
        }
        Some(crate::core::runtime_config::ServerExecutionBinding::Remote) => {
            bail!("local MCP server {server_name:?} cannot use remote execution binding")
        }
        Some(crate::core::runtime_config::ServerExecutionBinding::Repository) | None => {
            Ok(repository_execution)
        }
    }
}

pub(crate) async fn test_server(
    config_dir: &Path,
    repository: &Path,
    execution: &crate::execution_target::ExecutionTarget,
    server_name: &str,
    config: &ServerConfig,
) -> Result<ProviderTestResult> {
    let phase = StdMutex::new("preparation");
    let (child, tools, startup_timing) =
        start_child(config_dir, repository, execution, server_name, config, &phase).await?;
    let mut names = tools
        .into_iter()
        .map(|tool| tool.name.to_string())
        .collect::<Vec<_>>();
    names.sort();
    child.close().await;
    Ok(ProviderTestResult {
        tools: names,
        startup_timing,
    })
}

async fn observe_child_task(
    config_dir: &Path,
    repository: &Path,
    bridge_id: &str,
    downstream_task_id: &str,
    peer: Peer<RoleClient>,
) -> Result<()> {
    let started = Instant::now();
    let initial = peer
        .get_task(GetTaskParams::new(downstream_task_id.to_string()))
        .await
        .map_err(anyhow::Error::new)
        .context("downstream tasks/get failed immediately after task creation")?;
    eprintln!(
        "PROVIDER_TIMING operation=tasks/get phase=initial elapsed_ms={}",
        elapsed_ms(started)
    );
    let terminal = initial.task.status().is_terminal();
    let mut poll_interval_ms = initial
        .task
        .task
        .poll_interval_ms
        .unwrap_or(2_000)
        .clamp(250, 30_000);
    crate::task_bridge::update(config_dir, repository, bridge_id, initial.task)?;
    if terminal {
        return Ok(());
    }

    loop {
        tokio::time::sleep(Duration::from_millis(poll_interval_ms)).await;
        let started = Instant::now();
        let snapshot = peer
            .get_task(GetTaskParams::new(downstream_task_id.to_string()))
            .await
            .map_err(anyhow::Error::new)
            .context("downstream tasks/get failed")?;
        eprintln!(
            "PROVIDER_TIMING operation=tasks/get phase=poll elapsed_ms={}",
            elapsed_ms(started)
        );
        let terminal = snapshot.task.status().is_terminal();
        poll_interval_ms = snapshot
            .task
            .task
            .poll_interval_ms
            .unwrap_or(poll_interval_ms)
            .clamp(250, 30_000);
        crate::task_bridge::update(config_dir, repository, bridge_id, snapshot.task)?;
        if terminal {
            return Ok(());
        }
    }
}

fn child_client() -> ClientConfig {
    ClientConfig::new(
        ClientCapabilities::builder().enable_tasks().build(),
        Implementation::new("developer-runtime", env!("CARGO_PKG_VERSION")),
    )
}

async fn start_child(
    config_dir: &Path,
    repository: &Path,
    execution: &crate::execution_target::ExecutionTarget,
    server_name: &str,
    config: &ServerConfig,
    phase: &StdMutex<&'static str>,
) -> Result<(Arc<Child>, Vec<Tool>, ProviderStartupTiming)> {
    let total_started = Instant::now();
    let client = child_client();
    let mut child_pid = None;
    #[cfg(target_os = "linux")]
    crate::linux_browser::startup_stage("provider_preparation");

    let (service, prepare_ms, transport_ms, initialize_ms) = if let Some(command_name) =
        config.command.as_deref()
    {
        let mut environment = config.env.clone();
        for (name, credential) in &config.env_credentials {
            *phase.lock().unwrap() = "credential_projection";
            let value = crate::vault::read(config_dir, credential).map_err(|_| ProviderStartupFailure {
                provider: server_name.to_owned(),
                phase: "credential_projection",
                state: "credential_unavailable",
                elapsed_ms: elapsed_ms(total_started),
            })?;
            environment.insert(name.clone(), value);
        }
        *phase.lock().unwrap() = "preparation";
        let execution =
            local_server_execution_target(execution, config.execution_binding, server_name)?;
        #[cfg(windows)]
        let release_component = config.lifecycle == ServerLifecycle::Release
            && crate::windows_release::parse_logical_command(command_name).is_some();
        #[cfg(not(windows))]
        let release_component = false;
        if matches!(execution, crate::execution_target::ExecutionTarget::Native) {
            crate::components::augment_tool_environment(config_dir, &mut environment)?;
        }
        if server_name == "terminal" {
            let workdir = if release_component {
                repository.to_string_lossy().into_owned()
            } else {
                execution.repository_path(repository)
            };
            environment.insert("MCP_SHELL_DEFAULT_WORKDIR".into(), workdir.clone());
            environment.insert("MCP_SHELL_ALLOWED_WORKDIRS".into(), workdir);
        }
        #[cfg(windows)]
        let stdio_repository = if server_name == "terminal"
            && matches!(execution, crate::execution_target::ExecutionTarget::Native)
        {
            let path = crate::resource_resolver::Resolver::new(config_dir)
                .temp_state()?
                .path
                .join("terminal-provider");
            std::fs::create_dir_all(&path)?;
            path
        } else {
            repository.to_path_buf()
        };
        #[cfg(windows)]
        let command = if config.lifecycle == ServerLifecycle::Release {
            if let Some((release_server, activation)) =
                crate::windows_release::parse_logical_command(command_name)
            {
                crate::windows_release::augment_native_environment(
                    config_dir,
                    release_server,
                    activation,
                    &mut environment,
                )?;
                let (native_command, native_args) = crate::windows_release::native_stdio(
                    config_dir,
                    repository,
                    release_server,
                    activation,
                    &config.args,
                )?;
                crate::execution_target::ExecutionTarget::Native.local_stdio_command(
                    &native_command,
                    &native_args,
                    &stdio_repository,
                    &environment,
                )?
            } else {
                execution.local_stdio_command(
                    command_name,
                    &config.args,
                    &stdio_repository,
                    &environment,
                )?
            }
        } else {
            execution.local_stdio_command(
                command_name,
                &config.args,
                &stdio_repository,
                &environment,
            )?
        };
        #[cfg(not(windows))]
        let command = {
            let mut args = config.args.clone();
            #[cfg(target_os = "linux")]
            if server_name == "lsp"
                && config.lifecycle == crate::core::runtime_config::ServerLifecycle::Release
            {
                let mut scoped = crate::linux_components::lsp_arguments(config_dir, repository)?;
                scoped.extend(args);
                args = scoped;
            }
            #[cfg(target_os = "linux")]
            if server_name == "chrome-devtools" {
                let endpoint = crate::linux_browser::ensure(config_dir).await?;
                args.extend(linux_browser_client_arguments(&endpoint, repository));
            }
            execution.local_stdio_command(command_name, &args, repository, &environment)?
        };
        let mut command = command;
        command.kill_on_drop(true);

        let prepare_ms = elapsed_ms(total_started);
        let transport_started = Instant::now();
        *phase.lock().unwrap() = "process_start";
        #[cfg(target_os = "linux")]
        crate::linux_browser::startup_stage("provider_child_spawn");
        let transport = TokioChildProcess::new(command)
            .with_context(|| format!("cannot start required MCP server {server_name:?}"))?;
        #[cfg(target_os = "linux")]
        {
            crate::linux_browser::startup_provider_spawned(transport.id());
            crate::linux_browser::startup_stage("mcp_handshake");
        }
        child_pid = transport.id();
        let transport_ms = elapsed_ms(transport_started);
        let initialize_started = Instant::now();
        *phase.lock().unwrap() = "initialize";
        let service = client
            .serve(transport)
            .await
            .with_context(|| format!("cannot initialize required MCP server {server_name:?}"))?;
        let initialize_ms = elapsed_ms(initialize_started);
        (service, prepare_ms, transport_ms, initialize_ms)
    } else {
        let url = config
            .url
            .as_deref()
            .context("validated remote MCP server is missing url")?;
        let mut headers = HashMap::with_capacity(config.http_headers.len());
        for (name, value) in &config.http_headers {
            let header_name = HeaderName::from_bytes(name.as_bytes()).with_context(|| {
                format!("remote MCP server {server_name:?} has invalid HTTP header name {name:?}")
            })?;
            let header_value = HeaderValue::from_str(value).with_context(|| {
                format!(
                    "remote MCP server {server_name:?} has invalid value for HTTP header {name:?}"
                )
            })?;
            headers.insert(header_name, header_value);
        }
        for (name, credential) in &config.http_header_credentials {
            let header_name = HeaderName::from_bytes(name.as_bytes())
                .context("invalid credential HTTP header name")?;
            let value = crate::vault::read(config_dir, credential)?;
            let mut header_value =
                HeaderValue::from_str(&value).context("invalid credential HTTP header value")?;
            header_value.set_sensitive(true);
            headers.insert(header_name, header_value);
        }

        let prepare_ms = elapsed_ms(total_started);
        let transport_started = Instant::now();
        let transport_config =
            StreamableHttpClientTransportConfig::with_uri(url).custom_headers(headers);
        let http = crate::network::mcp_client_builder(config_dir)?
            .pool_max_idle_per_host(0)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .context("cannot construct remote MCP HTTP client")?;
        let transport = StreamableHttpClientTransport::with_client(http, transport_config);
        let transport_ms = elapsed_ms(transport_started);

        let initialize_started = Instant::now();
        *phase.lock().unwrap() = "initialize";
        let service = client
            .serve(transport)
            .await
            .map_err(|error| {
                crate::network::classify_mcp_error(config_dir, anyhow::Error::new(error))
            })
            .with_context(|| {
                format!("cannot initialize required remote MCP server {server_name:?}")
            })?;
        let initialize_ms = elapsed_ms(initialize_started);
        (service, prepare_ms, transport_ms, initialize_ms)
    };

    let tools_started = Instant::now();
    *phase.lock().unwrap() = "tools/list";
    #[cfg(target_os = "linux")]
    crate::linux_browser::startup_stage("mcp_tool_registration");
    let tools = service
        .list_tools(None)
        .await
        .with_context(|| format!("cannot list tools from required MCP server {server_name:?}"))?
        .tools;
    let tools_list_ms = elapsed_ms(tools_started);
    #[cfg(target_os = "linux")]
    if server_name == "chrome-devtools" {
        // The MCP handshake and its static catalog do not connect Puppeteer.
        // Verify the same child's actual CDP path before publishing readiness.
        *phase.lock().unwrap() = "browser_targets";
        crate::linux_browser::startup_stage("provider_target_enumeration");
        let response = service.peer().call_tool_once(CallToolRequestParams::new("list_pages"))
            .await.context("Browser MCP could not enumerate pages")?;
        match response {
            CallToolResponse::Complete(result) if !browser_result_is_error(&result) => {}
            CallToolResponse::Complete(result) => {
                let message = result.content.iter().find_map(|content| {
                    content.as_text().map(|text| text.text.as_str())
                }).unwrap_or("Browser MCP rejected list_pages");
                bail!("Browser MCP could not enumerate pages: {message}");
            }
            _ => bail!("Browser MCP returned an incomplete list_pages result"),
        }
    }
    let timing = ProviderStartupTiming {
        prepare_ms,
        transport_ms,
        initialize_ms,
        tools_list_ms,
        total_ms: elapsed_ms(total_started),
    };
    let child = Arc::new(Child {
        pid: child_pid,
        peer: service.peer().clone(),
        service: Mutex::new(Some(service)),
    });
    Ok((child, tools, timing))
}

// Native primitive declarations only; child and generated unions stay with their owners.
fn validate_native_arguments(schema: &JsonObject, arguments: &JsonObject) -> Result<()> {
    if let Some(variants) = schema.get("oneOf").and_then(Value::as_array) {
        let matches = variants
            .iter()
            .filter_map(Value::as_object)
            .filter(|variant| validate_native_arguments(variant, arguments).is_ok())
            .count();
        return match matches {
            1 => Ok(()),
            0 => bail!("native arguments do not match any declared schema variant"),
            _ => bail!("native arguments match multiple declared schema variants"),
        };
    }

    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .context("native schema properties missing")?;
    for name in schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !arguments.contains_key(name) {
            bail!("missing argument {name}");
        }
    }
    for (name, value) in arguments {
        let rule = properties
            .get(name)
            .with_context(|| format!("unknown argument {name}"))?;
        if let Some(expected) = rule.get("const")
            && value != expected
        {
            bail!("argument {name} does not match declared constant");
        }
        if let Some(kind) = rule.get("type") {
            let types: Vec<&str> = match kind {
                Value::String(kind) => vec![kind.as_str()],
                Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
                _ => bail!("native argument {name} has invalid type declaration"),
            };
            if !types.iter().any(|kind| match *kind {
                "string" => value.is_string(),
                "integer" => value.as_u64().is_some() || value.as_i64().is_some(),
                "null" => value.is_null(),
                "boolean" => value.is_boolean(),
                "object" => value.is_object(),
                _ => false,
            }) {
                bail!("argument {name} has invalid type");
            }
        } else if rule.get("const").is_none() {
            bail!("native argument {name} has no type");
        }
        if let Some(minimum) = rule["minimum"].as_i64()
            && !value.is_null()
            && value.as_i64().is_none_or(|number| number < minimum)
        {
            bail!("argument {name} is below declared minimum");
        }
        if let Some(maximum) = rule["maximum"].as_i64()
            && !value.is_null()
            && value.as_i64().is_none_or(|number| number > maximum)
        {
            bail!("argument {name} is above declared maximum");
        }
        if let Some(minimum) = rule["minLength"].as_u64()
            && value
                .as_str()
                .is_some_and(|text| (text.chars().count() as u64) < minimum)
        {
            bail!("argument {name} is shorter than declared minimum");
        }
    }
    Ok(())
}

fn required_string<'a>(
    arguments: &'a JsonObject,
    name: &str,
) -> std::result::Result<&'a str, ExecutionFailure> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| ExecutionFailure::Internal(anyhow!("missing string argument {name:?}")))
}

fn runner_owned_catalog() -> Result<Vec<Tool>> {
    let mut tools = vec![
        tool_from_json(json!({
            "name": "shell",
            "annotations": {"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true},
            "description": "Execute only a short shell command whose duration and output are both explicitly bounded. timeout_secs is required and limits this request. max_output_bytes defaults to 16384 and may be raised only to 65536; if stdout+stderr exceed the budget, the payload is withheld and the call directs the caller to manage_execution for complete durable output. Never use shell for build, broad validation/test, package, install/download, compiler/linker, or any command with uncertain duration/output; use manage_execution run instead. If prior long work may already have started independently, inspect manage_execution status/output before retrying it. Use required host-native Octofs view/text_editor/batch_edit/extract_lines for repository file inspection and edits; ordinary build/codegen commands may still write their own outputs.",
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "command": {"type": "string", "minLength": 1},
                    "timeout_secs": {"type": "integer", "minimum": 1},
                    "max_output_bytes": {"type": "integer", "minimum": 1, "maximum": 65536}
                },
                "required": ["command", "timeout_secs"]
            },
            "outputSchema": {
                "type": "object",
                "required": ["stdout", "stderr", "timed_out"],
                "properties": {
                    "stdout": {"type": "string"},
                    "stderr": {"type": "string"},
                    "exit_code": {"type": ["integer", "null"]},
                    "timed_out": {"type": "boolean"}
                }
            }
        }))?,
        tool_from_json(json!({
            "name": "load_skill",
            "annotations": {"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
            "description": "Load a project-enabled tool Skill or one of its bundled references/resources.",
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "name": {"type": "string", "minLength": 1},
                    "args": {"type": ["string", "null"], "description": "Optional Skill-specific argument string. Its format is defined by the selected Skill. Omit it when the Skill does not declare arguments; when syntax is unknown, load the Skill instructions first instead of inventing a format."}
                },
                "required": ["name"]
            }
        }))?,
    ];
    tools.push(contract_tool("discover_tools")?);
    tools.push(contract_tool("manage_execution")?);
    tools.push(contract_tool("publish_current_branch")?);
    #[cfg(target_os = "linux")]
    tools.push(contract_tool("get_preview")?);
    tools.push(contract_tool("runner_memory")?);
    tools.push(contract_tool("manage_terminal")?);
    tools.push(contract_tool("verify_engineering")?);
    tools.push(contract_tool("manage_credentials")?);
    tools.push(contract_tool("gitnexus_readiness")?);
    // Native validation errors are structured data too. Keep the precise success
    // schema while admitting the existing message-bearing error result.
    for tool in &mut tools {
        if let Some(success) = tool.output_schema.take() {
            tool.output_schema = Some(serde_json::from_value(json!({
                "type": "object",
                "anyOf": [success, {
                    "type": "object", "required": ["message"],
                    "properties": {"message": {"type": "string"}}
                }]
            }))?);
        }
    }
    Ok(tools)
}

fn tool_from_json(value: Value) -> Result<Tool> {
    serde_json::from_value(value).context("runner-owned tool declaration is invalid")
}

fn contract_tool(name: &str) -> Result<Tool> {
    let contract: Value = serde_json::from_str(include_str!("../../CONTRACT.json"))
        .context("CONTRACT.json is invalid")?;
    let definition = contract
        .pointer(&format!("/innerTools/{name}"))
        .or_else(|| contract.pointer(&format!("/publicTools/{name}")))
        .and_then(Value::as_object)
        .with_context(|| {
            format!("CONTRACT.json is missing innerTools/publicTools definition for {name}")
        })?;
    let mut tool = serde_json::Map::new();
    tool.insert("name".into(), Value::String(name.to_string()));
    tool.insert(
        "description".into(),
        definition
            .get("description")
            .cloned()
            .unwrap_or_else(|| Value::String(String::new())),
    );
    tool.insert(
        "inputSchema".into(),
        definition
            .get("inputSchema")
            .cloned()
            .with_context(|| format!("{name} inputSchema is missing"))?,
    );
    if let Some(annotations) = definition.get("annotations") {
        tool.insert("annotations".into(), annotations.clone());
    }
    if let Some(output_schema) = definition.get("outputSchema") {
        tool.insert("outputSchema".into(), output_schema.clone());
    }
    tool_from_json(Value::Object(tool))
}

fn rename_tool(tool: Tool, name: &str, description: Option<&str>) -> Result<Tool> {
    let mut encoded =
        serde_json::to_value(tool).context("cannot encode MCP child tool declaration")?;
    let object = encoded
        .as_object_mut()
        .context("MCP child tool declaration is not an object")?;
    object.insert("name".into(), Value::String(name.to_string()));
    if let Some(description) = description {
        object.insert("description".into(), Value::String(description.to_string()));
    }
    serde_json::from_value(encoded).context("cannot prefix MCP child tool declaration")
}

fn tool_output(tool: &Tool) -> Result<OpenRepositoryOutputToolsItem> {
    let encoded = serde_json::to_value(tool).context("cannot encode leased tool")?;
    let object = encoded
        .as_object()
        .context("leased tool is not an object")?;
    Ok(OpenRepositoryOutputToolsItem {
        meta: object
            .get("_meta")
            .and_then(Value::as_object)
            .cloned()
            .filter(|meta| !meta.is_empty()),
        annotations: Some(exposed_annotations(
            object
                .get("annotations")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        )),
        title: object
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_string),
        icons: object.get("icons").and_then(Value::as_array).map(|icons| {
            icons
                .iter()
                .filter_map(|v| v.as_object().cloned())
                .collect()
        }),
        description: object
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        input_schema: object
            .get("inputSchema")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
        name: object
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        output_schema: object
            .get("outputSchema")
            .and_then(Value::as_object)
            .cloned(),
    })
}

fn exposed_annotations(mut original: JsonObject) -> JsonObject {
    static POLICY: std::sync::OnceLock<JsonObject> = std::sync::OnceLock::new();
    original.extend(
        POLICY
            .get_or_init(|| {
                let contract: Value = serde_json::from_str(include_str!("../../CONTRACT.json"))
                    .expect("valid embedded contract");
                contract
                    .pointer("/toolsList/annotationProjection")
                    .and_then(Value::as_object)
                    .expect("owner annotation projection")
                    .clone()
            })
            .clone(),
    );
    original
}

pub fn native_json(result: &CallToolResult) -> Result<JsonObject> {
    match serde_json::to_value(result).context("cannot encode rmcp CallToolResult")? {
        Value::Object(object) => Ok(object),
        _ => bail!("rmcp CallToolResult did not encode as an object"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_validation_errors_are_invalid_params_without_hiding_real_internal_errors() {
        let standard = rmcp::model::ErrorData {
            code: ErrorCode::INVALID_PARAMS,
            message: std::borrow::Cow::Borrowed("invalid"),
            data: None,
        };
        assert!(child_mcp_error_is_invalid_params(&standard));

        let provider_validation = rmcp::model::ErrorData {
            code: ErrorCode::INTERNAL_ERROR,
            message: std::borrow::Cow::Borrowed(
                r#"[{"code":"too_big","maximum":200,"message":"Number must be less than or equal to 200","path":["limit"]}]"#,
            ),
            data: None,
        };
        assert!(child_mcp_error_is_invalid_params(&provider_validation));

        let actual_internal = rmcp::model::ErrorData {
            code: ErrorCode::INTERNAL_ERROR,
            message: std::borrow::Cow::Borrowed("database unavailable"),
            data: None,
        };
        assert!(!child_mcp_error_is_invalid_params(&actual_internal));
    }
    #[test]
    fn terminal_creation_is_clamped_to_the_selected_repository_target() {
        let host_repository = PathBuf::from(r"C:\Developer\repo");
        let requested = json!({
            "command":"python -i",
            "working_directory":r"C:\other"
        })
        .as_object()
        .unwrap()
        .clone();

        let native = provider_call_arguments(
            "terminal",
            "terminal_operate",
            &requested,
            &crate::execution_target::ExecutionTarget::Native,
            &host_repository,
        );
        assert_eq!(
            native["working_directory"],
            Value::String(host_repository.to_string_lossy().into_owned())
        );
        #[cfg(windows)]
        assert_eq!(native["shell_type"], "powershell");

        let wsl = provider_call_arguments(
            "terminal",
            "terminal_operate",
            &requested,
            &crate::execution_target::ExecutionTarget::Wsl {
                distribution: "Ubuntu-24.04".into(),
                repository: "/mnt/c/Developer/repo".into(),
            },
            &host_repository,
        );
        assert_eq!(wsl["working_directory"], "/mnt/c/Developer/repo");
        assert!(
            !wsl.contains_key("shell_type"),
            "WSL keeps the provider's native Linux shell default"
        );

        let existing = json!({"terminal_id":"terminal-1","input":"print(1)"})
            .as_object()
            .unwrap()
            .clone();
        assert_eq!(
            provider_call_arguments(
                "terminal",
                "terminal_operate",
                &existing,
                &crate::execution_target::ExecutionTarget::Native,
                &host_repository,
            ),
            existing,
            "existing PTY sessions are not rebound after creation"
        );

        assert_eq!(
            provider_call_arguments(
                "octofs",
                "view",
                &requested,
                &crate::execution_target::ExecutionTarget::Wsl {
                    distribution: "Ubuntu-24.04".into(),
                    repository: "/mnt/c/Developer/repo".into(),
                },
                &host_repository,
            ),
            requested,
            "host-native Octofs receives no repository-target argument rewriting"
        );
    }
    #[cfg(windows)]
    #[test]
    fn terminal_new_pty_normalizes_only_extended_drive_working_directory() {
        let extended = r"\\?\C:\Developer\repo";
        let ordinary = r"C:\Developer\repo";
        let unc = r"\\server\share\repo";
        let extended_unc = r"\\?\UNC\server\share\repo";

        assert_eq!(normalize_windows_extended_drive_path(extended), ordinary);
        assert_eq!(normalize_windows_extended_drive_path(ordinary), ordinary);
        assert_eq!(normalize_windows_extended_drive_path(unc), unc);
        assert_eq!(
            normalize_windows_extended_drive_path(extended_unc),
            extended_unc
        );

        let repository = PathBuf::from(extended);
        let requested = json!({
            "working_directory": r"C:\wrong",
            "shell_type": "cmd"
        })
        .as_object()
        .unwrap()
        .clone();
        let adapted = provider_call_arguments(
            "terminal",
            "terminal_operate",
            &requested,
            &crate::execution_target::ExecutionTarget::Native,
            &repository,
        );

        assert_eq!(
            adapted["working_directory"],
            Value::String(ordinary.to_owned())
        );
        assert_eq!(adapted["shell_type"], "cmd");
    }

    #[cfg(windows)]
    #[test]
    fn lsp_call_hierarchy_arguments_normalize_only_native_windows_drive_colon() {
        let repository = PathBuf::from(r"C:\Developer\repo");
        let encoded = json!({
            "item": {
                "name": "twice",
                "uri": "file:///c%3A/Work%20Space/%E2%9C%93.py"
            }
        })
        .as_object()
        .unwrap()
        .clone();

        for tool in ["get_incoming_calls", "get_outgoing_calls"] {
            let adapted = provider_call_arguments(
                "lsp",
                tool,
                &encoded,
                &crate::execution_target::ExecutionTarget::Native,
                &repository,
            );
            assert_eq!(
                adapted["item"]["uri"], "file:///c:/Work%20Space/%E2%9C%93.py",
                "only the Windows drive colon is decoded"
            );
        }

        let prepare = provider_call_arguments(
            "lsp",
            "prepare_call_hierarchy",
            &encoded,
            &crate::execution_target::ExecutionTarget::Native,
            &repository,
        );
        assert_eq!(prepare, encoded, "other LSP tools are not rewritten");

        let non_drive = json!({"item":{"uri":"file:///tmp/c%3A/file.py"}})
            .as_object()
            .unwrap()
            .clone();
        assert_eq!(
            provider_call_arguments(
                "lsp",
                "get_incoming_calls",
                &non_drive,
                &crate::execution_target::ExecutionTarget::Native,
                &repository,
            ),
            non_drive,
            "percent-encoded colons outside a Windows drive marker stay untouched"
        );

        let wsl = crate::execution_target::ExecutionTarget::Wsl {
            distribution: "Ubuntu-24.04".into(),
            repository: "/mnt/c/Developer/repo".into(),
        };
        assert_eq!(
            provider_call_arguments("lsp", "get_incoming_calls", &encoded, &wsl, &repository),
            encoded,
            "WSL call hierarchy keeps its native URI semantics"
        );
    }

    #[test]
    fn native_windows_terminal_rejects_unix_shell_selection_without_rebinding_wsl() {
        let requested = json!({"shell_type":"bash"}).as_object().unwrap().clone();
        let native = terminal_shell_request_error(
            "terminal",
            "terminal_operate",
            &requested,
            &crate::execution_target::ExecutionTarget::Native,
        );
        #[cfg(windows)]
        assert_eq!(
            native,
            Some(
                "Unix terminal shells require the repository to use a WSL execution target; switch the repository execution target in Developer and reopen the lease."
            )
        );
        #[cfg(not(windows))]
        assert_eq!(native, None);

        assert_eq!(
            terminal_shell_request_error(
                "terminal",
                "terminal_operate",
                &requested,
                &crate::execution_target::ExecutionTarget::Wsl {
                    distribution: "DeveloperWSL".into(),
                    repository: "/mnt/d/Developer/repo".into(),
                },
            ),
            None,
        );
        let existing = json!({"terminal_id":"terminal-1","shell_type":"bash"})
            .as_object()
            .unwrap()
            .clone();
        assert_eq!(
            terminal_shell_request_error(
                "terminal",
                "terminal_operate",
                &existing,
                &crate::execution_target::ExecutionTarget::Native,
            ),
            None,
        );
    }

    #[test]
    fn host_bound_octofs_and_repository_bound_terminal_select_distinct_execution_targets() {
        let repository = crate::execution_target::ExecutionTarget::Wsl {
            distribution: "Ubuntu-24.04".into(),
            repository: "/mnt/c/repo".into(),
        };
        assert_eq!(
            local_server_execution_target(
                &repository,
                Some(crate::core::runtime_config::ServerExecutionBinding::Host),
                "octofs",
            )
            .unwrap(),
            &crate::execution_target::ExecutionTarget::Native
        );
        assert_eq!(
            local_server_execution_target(
                &repository,
                Some(crate::core::runtime_config::ServerExecutionBinding::Repository),
                "terminal",
            )
            .unwrap(),
            &repository
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn global_provider_uses_each_repository_without_project_membership() {
        let root = std::env::temp_dir().join(format!(
            "developer-global-provider-context-{}",
            uuid::Uuid::new_v4()
        ));
        for repository in ["a", "b"] {
            std::fs::create_dir_all(root.join(repository)).unwrap();
        }
        let script = root.join("context.py");
        std::fs::write(&script,r#"
import json, pathlib, sys
for line in sys.stdin:
    request=json.loads(line)
    if 'id' not in request: continue
    if request['method']=='initialize':
        result={'protocolVersion':request['params']['protocolVersion'],'capabilities':{'tools':{}},'serverInfo':{'name':'context-fixture','version':'1'}}
    elif request['method']=='tools/list':
        result={'tools':[{'name':'context','inputSchema':{'type':'object'}}]}
    else:
        result={'content':[{'type':'text','text':str(pathlib.Path.cwd())}]}
    print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':result}),flush=True)
"#).unwrap();
        let config = json!({"servers":{"shared":{
            "lifecycle":"owner",
            "execution_binding":"repository",
            "command":"python3",
            "args":[script]
        }},"projects":{
            "A":{"repository":root.join("a")},"B":{"repository":root.join("b")}
        }});
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        let a_workspace = crate::workspace::repository(&root, "A", &root.join("a")).unwrap();
        let b_workspace = crate::workspace::repository(&root, "B", &root.join("b")).unwrap();
        let a = Runtime::build(&root, &a_workspace).await.unwrap();
        let b = Runtime::build(&root, &b_workspace).await.unwrap();
        for (runtime, repository) in [(&a, "a"), (&b, "b")] {
            let output = runtime
                .execute_native(
                    "shared__context",
                    &JsonObject::new(),
                    &CancellationToken::new(),
                )
                .await
                .unwrap();
            let output = serde_json::to_value(output).unwrap();
            assert_eq!(
                output["content"][0]["text"],
                std::fs::canonicalize(root.join(repository))
                    .unwrap()
                    .to_string_lossy()
                    .as_ref()
            );
        }
        crate::mcp_lifecycle::manage(
            &root,
            "",
            json!({"action":"disable-mcp","name":"shared"})
                .as_object()
                .unwrap(),
        )
        .await
        .unwrap();
        let next = Runtime::build(&root, &a_workspace).await.unwrap();
        assert!(
            next.execute_native(
                "shared__context",
                &JsonObject::new(),
                &CancellationToken::new()
            )
            .await
            .is_err()
        );
        assert!(
            a.execute_native(
                "shared__context",
                &JsonObject::new(),
                &CancellationToken::new()
            )
            .await
            .is_ok(),
            "captured active provider is not replaced in place"
        );
        let saved: Value =
            serde_json::from_slice(&std::fs::read(root.join("runtime.json")).unwrap()).unwrap();
        assert_eq!(saved["servers"].as_object().unwrap().len(), 1);
        assert!(saved.get("default_servers").is_none());
        for project in saved["projects"].as_object().unwrap().values() {
            assert!(project.get("servers").is_none());
        }
        a.close().await;
        b.close().await;
        next.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    async fn lazy_fixture() -> (PathBuf, Runtime) {
        let root =
            std::env::temp_dir().join(format!("developer-lazy-provider-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("repository")).unwrap();
        let script = root.join("provider.py");
        std::fs::write(&script, r#"
import json, os, pathlib, sys
name, mode, root = sys.argv[1:]
with pathlib.Path(root, name + '.starts').open('a') as f: f.write('started\n')
if mode == 'vault' and os.environ.get('GITHUB_PERSONAL_ACCESS_TOKEN') != 'synthetic-vault-value':
    sys.exit(1)
for line in sys.stdin:
    request = json.loads(line)
    if 'id' not in request: continue
    method = request['method']
    if mode == 'hang' or (mode == 'hang-list' and method == 'tools/list'):
        pathlib.Path(root, name + '.waiting').write_text('waiting')
        import time
        time.sleep(600)
    if method == 'initialize':
        result = {'protocolVersion': request['params']['protocolVersion'], 'capabilities': {'tools': {}}, 'serverInfo': {'name': name, 'version': '1'}}
    elif method == 'tools/list':
        result = {'tools': [{'name': 'echo', 'description': 'Echo fixture value', 'inputSchema': {'type': 'object'}}]}
        if mode == 'malformed': result['tools'][0]['inputSchema'] = 'invalid-schema'
        if mode == 'files': result['tools'] = [{'name':n,'description':'File fixture','inputSchema':{'type':'object'}} for n in ['view','text_editor','batch_edit','extract_lines','shell','workdir']]
        if mode == 'pty': result['tools'] = [{'name':n,'description':'PTY fixture','inputSchema':{'type':'object'}} for n in ['terminal_operate','terminal_list','terminal_get_info','terminal_close','shell_execute','process_get_execution']]

    elif method == 'tools/call':
        if mode == 'crash': sys.exit(1)
        if mode == 'hang-call':
            import time
            time.sleep(600)
        result = {'content': [{'type':'text', 'text': 'provider ' + name}]}
    else: result = {}
    print(json.dumps({'jsonrpc': '2.0', 'id': request['id'], 'result': result}), flush=True)
"#).unwrap();
        let server = |name: &str, mode: &str| {
            json!({
                "lifecycle":"owner",
                "execution_binding":"repository",
                "command":"python3",
                "args":[script,name,mode,root],
                "tools":["echo"]
            })
        };
        let config = json!({"servers":{
            "healthy": server("healthy","ready"),
            "sibling": server("sibling","ready"),
            "crash": server("crash","crash"),
            "hang-list": server("hang-list","hang-list"),
            "malformed": server("malformed","malformed"),
            "hang": server("hang","hang"),
            "missing":{"lifecycle":"owner","execution_binding":"repository","command":root.join("not-installed")},
            "gitnexus":{"lifecycle":"owner","execution_binding":"repository","command":root.join("missing-gitnexus"),"args":["mcp"]}
        }, "projects":{"Fixture":{"repository":root.join("repository")}}});
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        let workspace =
            crate::workspace::repository(&root, "Fixture", &root.join("repository")).unwrap();
        let runtime = Runtime::build(&root, &workspace).await.unwrap();
        (root, runtime)
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn audit_regression_browser_provider_failure_retains_owned_targets() {
        let (root, mut runtime) = lazy_fixture().await;
        let ready = runtime.ensure_provider("healthy", &CancellationToken::new()).await.unwrap();
        runtime.providers.insert("chrome-devtools".into(), Provider::new(runtime.providers["healthy"].config.clone()));
        let state = runtime.providers["chrome-devtools"].state_for("chrome-devtools").await;
        *state.lock().await = ProviderState::Ready(ready.clone());
        runtime.browser_pages.lock().await.insert(active_work_session_id(), BrowserPageState {
            owned: BTreeSet::from([7]), selected: Some(7),
            proxy_contexts: BTreeMap::from([(7, BrowserProxyContext {
                target_id: "stable-target".into(), browser_context_id: None, auth_cancel: None,
            })]),
        });
        runtime.invalidate_provider_if_current("chrome-devtools", &ready).await;
        {
            let pages = runtime.browser_pages.lock().await;
            let page = &pages[&active_work_session_id()];
            assert!(page.owned.is_empty());
            assert!(page.selected.is_none());
            assert_eq!(page.proxy_contexts[&7].target_id, "stable-target");
        }
        // A late failure from the old child must not clear a newer child's handles.
        runtime.browser_pages.lock().await.get_mut(&active_work_session_id()).unwrap().owned.insert(9);
        runtime.invalidate_provider_if_current("chrome-devtools", &ready).await;
        assert!(runtime.browser_pages.lock().await[&active_work_session_id()].owned.contains(&9));
        runtime.close_providers().await;
        {
            let pages = runtime.browser_pages.lock().await;
            let page = &pages[&active_work_session_id()];
            assert!(page.owned.is_empty(), "idle provider release must invalidate numeric handles");
            assert!(page.selected.is_none());
            assert_eq!(page.proxy_contexts[&7].target_id, "stable-target");
        }
        assert!(runtime.provider_processes().await.is_empty());
        runtime.ensure_provider("healthy", &CancellationToken::new()).await.unwrap();
        assert!(!runtime.provider_processes().await.is_empty(), "normal tool use reattaches after idle release");
        // Synthetic target has no CDP lifecycle; do not pass it to real cleanup.
        runtime.browser_pages.lock().await.clear();
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn audit_regression_timeout_is_failed_and_next_call_reconnects() {
        let (root, runtime) = lazy_fixture().await;
        let mut policy = RuntimeConfig::load(&root).unwrap();
        policy.task_policy.child_call_timeout_secs = 1;
        policy.save(&root).unwrap();
        let cancel = CancellationToken::new();
        let ready = runtime.ensure_provider("healthy", &cancel).await.unwrap();
        // Force one tools/call to hang after a normal initialize/tools/list.
        let mut config = runtime.providers["healthy"].config.clone();
        config.args[2] = "hang-call".into();
        let phase = StdMutex::new("prepare");
        let (child, tools, _) = start_child(&root, &runtime.repository,
            &runtime.execution.target, "fixture-timeout", &config, &phase).await.unwrap();
        let hanging = Arc::new(ProviderReady {child, tools, first_call_observed: AtomicBool::new(false)});
        *runtime.providers["healthy"].state.lock().await = ProviderState::Ready(hanging.clone());
        let result = runtime.call_provider_tool("healthy", &hanging,
            CallToolRequestParams::new("echo"), &cancel).await.unwrap();
        assert_eq!(result.is_error, Some(true));
        assert_eq!(result.structured_content.unwrap()["classification"], "child_mcp_call_timeout");
        assert!(matches!(*runtime.providers["healthy"].state.lock().await, ProviderState::NotStarted));
        let recovered = runtime.ensure_provider("healthy", &cancel).await.unwrap();
        assert!(!Arc::ptr_eq(&recovered, &hanging));
        assert!(runtime.call_provider_tool("healthy", &recovered,
            CallToolRequestParams::new("echo"), &cancel).await.unwrap().is_error != Some(true));
        ready.child.close().await;
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn optional_provider_failures_expose_phase_and_preserve_healthy_siblings() {
        let (root, mut runtime) = lazy_fixture().await;
        let mut policy = RuntimeConfig::load(&root).unwrap();
        policy.task_policy.child_call_timeout_secs = 1;
        policy.save(&root).unwrap();
        let mut github = runtime.providers["healthy"].config.clone();
        github.env_credentials.insert("GITHUB_PERSONAL_ACCESS_TOKEN".into(), "github.owner".into());
        github.args[1] = "github".into();
        github.args[2] = "vault".into();
        runtime.providers.insert("github".into(), Provider::new(github));
        for name in ["lsp", "shrimp"] {
            let config = runtime.providers["missing"].config.clone();
            runtime.providers.insert(name.into(), Provider::new(config));
        }
        for (provider, phase, state) in [
            ("github", "credential_projection", "credential_unavailable"),
            ("gitnexus", "process_start", "startup_failed"),
            ("lsp", "process_start", "startup_failed"),
            ("shrimp", "process_start", "startup_failed"),
            ("hang", "initialize", "startup_timeout"),
            ("hang-list", "tools/list", "startup_timeout"),
            ("malformed", "tools/list", "startup_failed"),
        ] {
            let error = runtime.discover_tools(json!({"provider":provider}).as_object().unwrap())
                .await.unwrap_err();
            let details = error.downcast_ref::<ProviderStartupFailure>().unwrap().details();
            assert_eq!(details["phase"], phase, "{details:?}");
            assert_eq!(details["state"], state, "{details:?}");
            assert!(runtime.discover_tools(json!({"name":"shell"}).as_object().unwrap()).await.is_ok());
        }
        assert!(!root.join("github.starts").exists());
        crate::vault::set_owner_value(&root, "github.owner", "github", "Test GitHub", b"synthetic-vault-value").unwrap();
        let cancellation = CancellationToken::new();
        let output = runtime.execute_native("github__echo", &JsonObject::new(), &cancellation).await.unwrap();
        assert!(!serde_json::to_string(&output).unwrap().contains("synthetic-vault-value"));
        assert!(runtime.execute_native("crash__echo", &JsonObject::new(), &cancellation).await.is_err());
        assert!(runtime.execute_native("healthy__echo", &JsonObject::new(), &cancellation).await.is_ok());
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn get_preview_read_only_classification_depends_on_path_mode() {
        let (root, runtime) = lazy_fixture().await;
        let cancellation = CancellationToken::new();
        assert!(runtime.invocation_is_read_only("get_preview", &JsonObject::new(), &cancellation).await.unwrap());
        let mut path_mode = JsonObject::new();
        path_mode.insert("path".into(), Value::String("index.html".into()));
        assert!(!runtime.invocation_is_read_only("get_preview", &path_mode, &cancellation).await.unwrap());
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn required_file_workspace_and_pty_keep_exact_model_authorities() {
        let (root, mut runtime) = lazy_fixture().await;
        assert!(
            runtime
                .verify_file_workspace()
                .await
                .unwrap_err()
                .to_string()
                .contains("Host file tools")
        );
        assert!(
            crate::core::build_runtime(
                &root,
                &crate::workspace::repository(&root, "Fixture", &root.join("repository")).unwrap()
            )
            .await
            .is_err(),
            "model runtime refuses missing required files"
        );
        for (name, mode) in [("octofs", "files"), ("terminal", "pty")] {
            let mut config = runtime.providers["healthy"].config.clone();
            config.args[1] = name.into();
            config.args[2] = mode.into();
            config.tools = if name == "octofs" {
                Some(
                    [
                        crate::core::runtime_config::HOST_FILE_TOOLS,
                        &["shell", "workdir"],
                    ]
                    .concat()
                    .iter()
                    .map(|value| (*value).to_string())
                    .collect(),
                )
            } else {
                None
            };
            runtime.providers.insert(name.into(), Provider::new(config));
        }
        runtime.verify_file_workspace().await.unwrap();
        let mut saved = RuntimeConfig::load(&root).unwrap();
        saved
            .servers
            .insert("octofs".into(), runtime.providers["octofs"].config.clone());
        saved.save(&root).unwrap();
        let model = crate::core::build_runtime(
            &root,
            &crate::workspace::repository(&root, "Fixture", &root.join("repository")).unwrap(),
        )
        .await
        .unwrap();
        model.runtime.close().await;
        let cancel = CancellationToken::new();
        for (name, expected, hidden) in [
            (
                "octofs",
                crate::core::runtime_config::HOST_FILE_TOOLS,
                vec!["shell", "workdir"],
            ),
            (
                "terminal",
                crate::core::runtime_config::PTY_TOOLS,
                vec!["shell_execute", "process_get_execution"],
            ),
        ] {
            let ready = runtime.ensure_provider(name, &cancel).await.unwrap();
            let mut names = ready
                .tools
                .iter()
                .map(|tool| tool.name.to_string())
                .collect::<Vec<_>>();
            names.sort();
            let mut expected = expected
                .iter()
                .map(|tool| format!("{name}__{tool}"))
                .collect::<Vec<_>>();
            expected.sort();
            assert_eq!(names, expected);
            for tool in hidden {
                let result = runtime
                    .execute_native(&format!("{name}__{tool}"), &JsonObject::new(), &cancel)
                    .await
                    .unwrap();
                assert_eq!(result.is_error, Some(true));
            }
        }
        assert!(
            runtime
                .execute_native(
                    "write",
                    json!({"path":"forbidden.txt","content":"bad"})
                        .as_object()
                        .unwrap(),
                    &cancel
                )
                .await
                .is_err()
        );
        assert!(
            runtime
                .execute_native("edit", &JsonObject::new(), &cancel)
                .await
                .is_err()
        );
        assert!(!root.join("repository/forbidden.txt").exists());
        assert_eq!(
            local_server_execution_target(
                &crate::execution_target::ExecutionTarget::Wsl {
                    distribution: "fixture".into(),
                    repository: "/mnt/c/repo".into()
                },
                None,
                "octofs"
            )
            .unwrap(),
            &crate::execution_target::ExecutionTarget::Native
        );
        let mut remote_browser = runtime.providers["healthy"].config.clone();
        remote_browser.command = None;
        remote_browser.url = Some("https://no-network.invalid".into());
        runtime
            .providers
            .insert("chrome-devtools".into(), Provider::new(remote_browser));
        assert!(
            runtime
                .ensure_provider("chrome-devtools", &cancel)
                .await
                .is_err(),
            "controlled Browser cannot escape host binding through a remote provider URL"
        );
        runtime.close().await;
        let mut broken = runtime.providers["healthy"].config.clone();
        broken.args[2] = "ready".into();
        broken.tools = None;
        runtime
            .providers
            .insert("octofs".into(), Provider::new(broken));
        assert!(
            runtime.verify_file_workspace().await.is_err(),
            "incomplete file provider is not model readiness"
        );
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn lazy_providers_do_not_gate_native_work_and_failures_are_isolated() {
        let (root, runtime) = lazy_fixture().await;
        assert!(
            !root.join("healthy.starts").exists(),
            "session construction starts no child"
        );
        assert!(!root.join("gitnexus.starts").exists());
        let directory = runtime
            .discover_tools(json!({"limit":100}).as_object().unwrap())
            .await
            .unwrap();
        let directory = directory.structured_content.unwrap();
        assert!(
            directory["capabilities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|card| card["name"] == "healthy"
                    && card["kind"] == "provider"
                    && card["state"] == "not_started")
        );
        assert!(
            !root.join("healthy.starts").exists(),
            "directory enumeration does not initialize providers"
        );
        let native = runtime
            .discover_tools(json!({"name":"shell"}).as_object().unwrap())
            .await
            .unwrap();
        assert_eq!(
            native.structured_content.unwrap()["descriptor"]["name"],
            "shell"
        );
        let cancellation = CancellationToken::new();
        let exact = runtime
            .discover_tools_cancellable(
                json!({"name":"healthy__echo"}).as_object().unwrap(),
                &cancellation,
            )
            .await
            .unwrap();
        assert_eq!(
            exact.structured_content.unwrap()["descriptor"]["name"],
            "healthy__echo"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("healthy.starts")).unwrap(),
            "started\n"
        );
        assert!(
            !root.join("sibling.starts").exists(),
            "exact lookup initializes only its provider"
        );
        for provider in ["missing", "malformed"] {
            assert!(
                runtime
                    .discover_tools(json!({"provider":provider}).as_object().unwrap())
                    .await
                    .is_err()
            );
            assert!(
                runtime
                    .execute_native("healthy__echo", &JsonObject::new(), &cancellation)
                    .await
                    .is_ok()
            );
            assert!(
                runtime
                    .discover_tools(json!({"name":"shell"}).as_object().unwrap())
                    .await
                    .is_ok()
            );
        }
        let output = runtime
            .execute_native("sibling__echo", &JsonObject::new(), &cancellation)
            .await
            .unwrap();
        assert!(!output.is_error.unwrap_or(false));
        assert_eq!(
            std::fs::read_to_string(root.join("healthy.starts")).unwrap(),
            "started\n",
            "healthy provider is reused after sibling failures"
        );
        let directory = runtime
            .discover_tools(json!({"limit":100}).as_object().unwrap())
            .await
            .unwrap()
            .structured_content
            .unwrap();
        for name in ["missing", "malformed"] {
            assert!(
                directory["capabilities"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|card| card["name"] == name && card["state"] == "unavailable")
            );
        }
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn hanging_provider_is_cancellable_without_blocking_native_or_other_provider() {
        let (root, runtime) = lazy_fixture().await;
        let events = crate::host_job::DirectoryEvents::new(&root).unwrap();
        let cancellation = CancellationToken::new();
        let hang_args = json!({"provider":"hang"});
        let hanging = runtime.execute_native(
            "discover_tools",
            hang_args.as_object().unwrap(),
            &cancellation,
        );
        let independent = async {
            while !root.join("hang.waiting").exists() {
                events.changed().await.unwrap();
            }
            let native = runtime
                .discover_tools(json!({"name":"shell"}).as_object().unwrap())
                .await
                .unwrap();
            assert!(native.structured_content.unwrap()["descriptor"].is_object());
            assert!(
                runtime
                    .execute_native(
                        "healthy__echo",
                        &JsonObject::new(),
                        &CancellationToken::new()
                    )
                    .await
                    .is_ok()
            );
            cancellation.cancel();
        };
        let (result, ()) = tokio::time::timeout(Duration::from_secs(15), async {
            tokio::join!(hanging, independent)
        })
        .await
        .expect("test deadline: a hung provider must not block unrelated work");
        assert!(matches!(result, Err(ExecutionFailure::Cancelled)));
        assert!(matches!(
            *runtime.providers["hang"].state.lock().await,
            ProviderState::NotStarted
        ));
        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn concurrent_cold_provider_calls_share_one_initialization() {
        let root = std::env::temp_dir().join(format!(
            "developer-provider-single-flight-{}",
            uuid::Uuid::new_v4()
        ));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        let starts = root.join("starts.txt");
        let script = root.join("single-flight-provider.ps1");
        std::fs::write(
            &script,
            r#"
param([string]$Starts)
[System.IO.File]::AppendAllText($Starts, "started" + [Environment]::NewLine)
while (($line = [Console]::In.ReadLine()) -ne $null) {
    $request = $line | ConvertFrom-Json
    if ($null -eq $request.id) { continue }
    if ($request.method -eq 'initialize') {
        Start-Sleep -Milliseconds 500
        $result = @{
            protocolVersion = $request.params.protocolVersion
            capabilities = @{ tools = @{} }
            serverInfo = @{ name = 'single-flight-fixture'; version = '1' }
        }
    } elseif ($request.method -eq 'tools/list') {
        $result = @{ tools = @(@{
            name = 'echo'
            description = 'Echo fixture'
            inputSchema = @{ type = 'object' }
        }) }
    } elseif ($request.method -eq 'tools/call') {
        $result = @{ content = @(@{ type = 'text'; text = 'ok' }) }
    } else {
        $result = @{}
    }
    @{ jsonrpc = '2.0'; id = $request.id; result = $result } |
        ConvertTo-Json -Depth 20 -Compress |
        Write-Output
}
"#,
        )
        .unwrap();
        let config = json!({
            "servers": {
                "singleflight": {
                    "lifecycle":"owner",
                    "enabled":true,
                    "execution_binding":"host",
                    "command":"powershell.exe",
                    "args":[
                        "-NoLogo","-NoProfile","-NonInteractive",
                        "-ExecutionPolicy","Bypass","-File",script,starts
                    ],
                    "tools":["echo"]
                }
            },
            "projects":{"Fixture":{"repository":repository}}
        });
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        let workspace = crate::workspace::repository(&root, "Fixture", &repository).unwrap();
        let runtime = Runtime::build(&root, &workspace).await.unwrap();

        let calls = (0..5).map(|_| {
            let runtime = &runtime;
            let arguments = JsonObject::new();
            let cancellation = CancellationToken::new();
            async move {
                runtime
                    .execute_native("singleflight__echo", &arguments, &cancellation)
                    .await
            }
        });
        let results = tokio::time::timeout(Duration::from_secs(10), join_all(calls))
            .await
            .expect("concurrent provider calls must complete");
        assert_eq!(results.len(), 5);
        assert!(results.into_iter().all(|result| result.is_ok()));
        assert_eq!(
            std::fs::read_to_string(&starts).unwrap().lines().count(),
            1,
            "concurrent cold calls must start exactly one provider process"
        );

        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn runtime_close_bounds_multiple_stubborn_stdio_providers_and_reaps_processes() {
        let root = std::env::temp_dir().join(format!(
            "developer-close-stubborn-providers-{}",
            uuid::Uuid::new_v4()
        ));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        let script = root.join("stubborn-provider.ps1");
        std::fs::write(
            &script,
            r#"
param([string]$PidFile)
[System.IO.File]::WriteAllText($PidFile, [string]$PID)
while (($line = [Console]::In.ReadLine()) -ne $null) {
    try {
        $request = $line | ConvertFrom-Json
        if ($null -eq $request.id) { continue }
        if ($request.method -eq 'initialize') {
            $result = @{
                protocolVersion = $request.params.protocolVersion
                capabilities = @{ tools = @{} }
                serverInfo = @{ name = 'stubborn-fixture'; version = '1' }
            }
        } elseif ($request.method -eq 'tools/list') {
            $result = @{
                tools = @(@{
                    name = 'echo'
                    description = 'Echo fixture'
                    inputSchema = @{ type = 'object' }
                })
            }
        } elseif ($request.method -eq 'tools/call') {
            $result = @{ content = @(@{ type = 'text'; text = 'ok' }) }
        } else {
            $result = @{}
        }
        $response = @{
            jsonrpc = '2.0'
            id = $request.id
            result = $result
        } | ConvertTo-Json -Depth 20 -Compress
        [Console]::Out.WriteLine($response)
        [Console]::Out.Flush()
    } catch {
    }
}
Start-Sleep -Seconds 600
"#,
        )
        .unwrap();

        let mut servers = serde_json::Map::new();
        let mut pid_files = Vec::new();
        for index in 0..4 {
            let name = format!("stubborn{index}");
            let pid_file = root.join(format!("{name}.pid"));
            pid_files.push(pid_file.clone());
            servers.insert(
                name,
                json!({
                    "lifecycle":"owner",
                    "enabled":true,
                    "execution_binding":"host",
                    "command":"powershell.exe",
                    "args":[
                        "-NoLogo",
                        "-NoProfile",
                        "-NonInteractive",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-File",
                        script,
                        pid_file
                    ],
                    "tools":["echo"]
                }),
            );
        }
        let config = json!({
            "servers":servers,
            "projects":{
                "Fixture":{
                    "repository":repository
                }
            }
        });
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        let workspace = crate::workspace::repository(&root, "Fixture", &repository).unwrap();
        let runtime = Runtime::build(&root, &workspace).await.unwrap();

        for index in 0..4 {
            let tool = format!("stubborn{index}__echo");
            let result = runtime
                .execute_native(&tool, &JsonObject::new(), &CancellationToken::new())
                .await
                .unwrap();
            assert_ne!(
                serde_json::to_value(result).unwrap().get("isError"),
                Some(&Value::Bool(true))
            );
        }
        let pids = pid_files
            .iter()
            .map(|path| {
                std::fs::read_to_string(path)
                    .unwrap()
                    .trim()
                    .parse::<u32>()
                    .unwrap()
            })
            .collect::<Vec<_>>();

        let started = std::time::Instant::now();
        runtime.close().await;
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_secs(6),
            "closing independent providers must be concurrent and bounded; took {elapsed:?}"
        );
        for pid in pids {
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            while crate::platform::test_process_exited(pid).is_ok_and(|exited| !exited)
                && std::time::Instant::now() < deadline
            {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            assert!(
                crate::platform::test_process_exited(pid).unwrap(),
                "stubborn MCP process {pid} survived Runtime close"
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn local_mcp_execution_binding_preserves_repository_target_and_isolates_host_binding() {
        let wsl = crate::execution_target::ExecutionTarget::Wsl {
            distribution: "Ubuntu-24.04".into(),
            repository: "/home/developer/repo".into(),
        };

        let repository = local_server_execution_target(
            &wsl,
            Some(crate::core::runtime_config::ServerExecutionBinding::Repository),
            "fixture",
        )
        .unwrap();
        assert!(matches!(
            repository,
            crate::execution_target::ExecutionTarget::Wsl { distribution, .. }
                if distribution == "Ubuntu-24.04"
        ));

        let legacy = local_server_execution_target(&wsl, None, "fixture").unwrap();
        assert!(matches!(
            legacy,
            crate::execution_target::ExecutionTarget::Wsl { .. }
        ));

        let host = local_server_execution_target(
            &wsl,
            Some(crate::core::runtime_config::ServerExecutionBinding::Host),
            "fixture",
        )
        .unwrap();
        assert!(matches!(
            host,
            crate::execution_target::ExecutionTarget::Native
        ));

        assert!(
            local_server_execution_target(
                &wsl,
                Some(crate::core::runtime_config::ServerExecutionBinding::Remote),
                "fixture",
            )
            .is_err()
        );
    }

    #[test]
    fn native_schema_rejects_unknown_and_invalid_arguments_before_execution() {
        let tools = runner_owned_catalog().unwrap();
        let shell = tools.iter().find(|tool| tool.name == "shell").unwrap();
        for arguments in [
            json!({"command":"true","timeout_secs":-1}),
            json!({"command":"true","timeout_secs":1.5}),
            json!({"command":"true","max_output_bytes":1024}),
            json!({"command":"true","timeout_secs":1,"max_output_bytes":65537}),
            json!({"command":"true","extra":true}),
            json!({"command":""}),
        ] {
            assert!(
                validate_native_arguments(&shell.input_schema, arguments.as_object().unwrap())
                    .is_err()
            );
        }
        validate_native_arguments(
            &shell.input_schema,
            json!({"command":"true","timeout_secs":1,"max_output_bytes":16384})
                .as_object()
                .unwrap(),
        )
        .unwrap();

        assert!(
            !tools
                .iter()
                .any(|tool| matches!(tool.name.as_ref(), "write" | "edit"))
        );
        assert_eq!(
            shell.annotations.as_ref().unwrap().read_only_hint,
            Some(false)
        );

        let managed = tools
            .iter()
            .find(|tool| tool.name == "manage_execution")
            .unwrap();
        validate_native_arguments(
            &managed.input_schema,
            json!({"action":"status"}).as_object().unwrap(),
        )
        .unwrap();
        validate_native_arguments(
            &managed.input_schema,
            json!({"action":"status","offset":10,"limit":50})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert!(
            validate_native_arguments(
                &managed.input_schema,
                json!({"action":"status","limit":51}).as_object().unwrap(),
            )
            .is_err()
        );
        assert!(
            validate_native_arguments(
                &managed.input_schema,
                json!({"action":"output","job_id":"fixture","max_bytes":65537})
                    .as_object()
                    .unwrap(),
            )
            .is_err()
        );
        assert!(
            validate_native_arguments(
                &managed.input_schema,
                json!({"action":"wait","operation_ref":"job:fixture"})
                    .as_object()
                    .unwrap(),
            )
            .is_err()
        );
        validate_native_arguments(
            &managed.input_schema,
            json!({"action":"wait","operation_ref":"job:fixture","timeout_secs":1})
                .as_object()
                .unwrap(),
        )
        .expect("diagnostic event-driven wait accepts a positive window");
        validate_native_arguments(
            &managed.input_schema,
            json!({"action":"wait","operation_ref":"job:fixture","timeout_secs":11})
                .as_object()
                .unwrap(),
        )
        .expect("diagnostic wait is not capped at the retired 10-second ceiling");
    }

    #[test]
    fn delivery_guidance_execution_routing_contract_is_explicit() {
        let tools = runner_owned_catalog().unwrap();
        let shell = tools.iter().find(|tool| tool.name == "shell").unwrap();
        let shell_description = shell.description.as_deref().unwrap_or_default();
        assert!(shell_description.contains("manage_execution run"));
        assert!(shell_description.contains("timeout_secs"));
        assert!(shell_description.contains("max_output_bytes"));
        assert!(shell_description.contains("uncertain duration/output"));

        let managed = tools
            .iter()
            .find(|tool| tool.name == "manage_execution")
            .unwrap();
        let managed_description = managed.description.as_deref().unwrap_or_default();
        assert!(managed_description.contains("Single lifecycle controller"));
        assert!(managed_description.contains("operation_ref=job:<id>"));
        assert!(managed_description.contains("operation_ref=bridge:<id>"));
        assert!(managed_description.contains("ordinary MCP tools/call result"));
        assert!(managed_description.contains("wait for a bounded diagnostic observation"));
        assert!(managed_description.contains("wait_terminal"));
        assert!(managed_description.contains("output/stop/update"));
        assert!(!managed_description.contains("rejected before job creation"));
        assert!(managed_description.contains("Runner-local"));
        assert!(managed_description.contains("GitHub Actions"));
        assert!(managed_description.contains("never manage_execution"));
        assert!(!managed_description.contains("immediate running result"));

        let instructions = crate::core::server_instructions();
        assert!(instructions.starts_with("An active Developer Turn is a continuous working session."));
        assert!(instructions.contains("Developer is local-first."));
        assert!(instructions.contains("Runner-local long work MUST use manage_execution"));
        assert!(instructions.contains("GitHub MCP/Actions, never manage_execution"));
        assert!(instructions.contains("Use discover_tools"));
        assert!(instructions.contains("Browser is Developer-owned"));
        // Includes the live-Turn contract while keeping bootstrap context compact.
        assert!(instructions.chars().count() <= 1150);
    }

    #[test]
    fn delivery_guidance_runner_owned_surface_is_minimal() {
        let names = runner_owned_catalog()
            .unwrap()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect::<Vec<_>>();
        let mut expected = vec![
            "shell",
            "load_skill",
            "discover_tools",
            "manage_execution",
        ];
        expected.push("publish_current_branch");
        #[cfg(target_os = "linux")]
        expected.push("get_preview");
        expected.extend([
            "runner_memory",
            "manage_terminal",
            "verify_engineering",
            "manage_credentials",
            "gitnexus_readiness",
        ]);
        assert_eq!(names, expected);
    }
    #[test]
    fn native_terminal_schema_accepts_execute_boolean_and_rejects_wrong_type() {
        let tool = contract_tool("manage_terminal").unwrap();
        let valid = json!({
            "action":"send",
            "terminal_ref":"winconsole:42:99",
            "input":"echo ok",
            "send_to":"powershell.exe",
            "execute":true
        });
        validate_native_arguments(&tool.input_schema, valid.as_object().unwrap())
            .expect("manage_terminal execute=true must match its declared schema");

        let invalid = json!({
            "action":"send",
            "terminal_ref":"winconsole:42:99",
            "input":"echo ok",
            "send_to":"powershell.exe",
            "execute":"true"
        });
        assert!(
            validate_native_arguments(&tool.input_schema, invalid.as_object().unwrap()).is_err()
        );
    }

    #[tokio::test]
    async fn ephemeral_runtime_gates_repository_only_capabilities_and_scopes_shrimp() {
        let root = std::env::temp_dir().join(format!(
            "developer-ephemeral-runtime-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        std::fs::create_dir_all(&config_dir).unwrap();

        let mut config = RuntimeConfig::default();
        config.servers.insert(
            "shrimp".into(),
            serde_json::from_value(json!({
                "lifecycle":"owner",
                "execution_binding":"repository",
                "command":"fixture-shrimp",
                "env":{"DATA_DIR":".shrimp"}
            }))
            .unwrap(),
        );
        config.servers.insert(
            "gitnexus".into(),
            serde_json::from_value(json!({"lifecycle":"owner","execution_binding":"repository","command":"fixture-gitnexus"})).unwrap(),
        );
        config.save(&config_dir).unwrap();

        let workspace = crate::workspace::create_ephemeral(&config_dir, Some("isolated")).unwrap();
        let runtime = Runtime::build(&config_dir, &workspace).await.unwrap();

        assert_eq!(runtime.repository, workspace.root);
        assert!(runtime.project.is_none());
        assert_eq!(runtime.workspace_id, workspace.id);
        assert_eq!(
            runtime.workspace_kind,
            crate::workspace::WorkspaceKind::Ephemeral
        );
        assert!(!runtime.providers.contains_key("gitnexus"));
        assert_eq!(
            runtime.providers["shrimp"]
                .config
                .env
                .get("DATA_DIR")
                .map(String::as_str),
            Some(".shrimp")
        );
        let names = runtime
            .catalog
            .iter()
            .map(|tool| tool.name.as_ref())
            .collect::<Vec<_>>();
        assert!(names.contains(&"manage_execution"));
        assert!(!names.contains(&"gitnexus_readiness"));
        assert!(!names.contains(&"manage_skills"));
        assert!(names.contains(&"runner_memory"));

        runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_browser_page_identity_join_keeps_duplicate_urls_private_after_reconnect() {
        let arguments = linux_browser_client_arguments("http://127.0.0.1:9222", Path::new("/workspace"));
        assert!(arguments.iter().any(|arg| arg == "--experimental-structured-content"));
        let owned = ["parent", "callback", "nested"].map(str::to_owned).into();
        assert!(linux_browser_page_identities(&json!({"content":[{"type":"text","text":"1: https://same.example"}]}), &owned).is_err());
        assert_eq!(linux_browser_page_identities(&json!({"structuredContent":{}}), &owned).unwrap(), vec![]);
        let input = json!({"structuredContent":{"pages":[
            {"id":7,"targetId":"user","url":"https://same.example"},
            {"id":9,"targetId":"parent","url":"https://same.example"},
            {"id":12,"targetId":"callback","url":"https://same.example"},
            {"id":13,"targetId":"nested","url":"https://same.example"}
        ]},"content":[{"type":"text","text":"7: user\n9: parent\n12: callback\n13: nested"}]});
        let identities = linux_browser_page_identities(&input, &owned).unwrap();
        let visible = identities.into_iter().map(|(id, _)| id).collect();
        let mut filtered = input;
        filter_browser_page_value(&mut filtered, &visible);
        let pages = filtered["structuredContent"]["pages"].as_array().unwrap();
        assert_eq!(pages.len(), 3);
        assert!(pages.iter().all(|page| page.get("targetId").is_none()));
        assert!(!filtered["content"][0]["text"].as_str().unwrap().contains("7: user"));
        let remapped = json!({"structuredContent":{"pages":[
            {"id":1,"targetId":"nested","url":"https://same.example"},
            {"id":9,"targetId":"user","url":"https://same.example"}
        ]}});
        assert_eq!(linux_browser_page_identities(&remapped, &owned).unwrap(), vec![(1, "nested".into())]);
        assert!(linux_browser_page_identities(&json!({"structuredContent":{"pages":[{"id":1,"url":"https://same.example"}]}}), &owned).is_err());
    }

    #[test]
    fn browser_page_filter_keeps_only_work_session_owned_pages() {
        let owned = BTreeSet::from([2_u32]);
        let source = "1: https://one.invalid/\n2: https://two.invalid/ [selected]\n3: https://three.invalid/";
        let filtered = filter_browser_page_text(source, &owned);
        assert!(!filtered.contains("1: https://one.invalid/"));
        assert!(filtered.contains("2: https://two.invalid/ [selected]"));
        assert!(!filtered.contains("3: https://three.invalid/"));
        assert_eq!(browser_selected_page(&Value::String(filtered)), Some(2));
    }

    #[test]
    fn browser_page_result_filter_covers_page_listing_tool_results() {
        for tool in ["new_page", "list_pages", "select_page", "close_page"] {
            assert!(browser_tool_result_may_list_pages(tool), "{tool}");
        }
        assert!(!browser_tool_result_may_list_pages("navigate_page"));
    }

    #[test]
    fn browser_list_pages_schema_is_session_scoped_and_pathless() {
        let tool: Tool = serde_json::from_value(json!({
            "name":"list_pages",
            "description":"List pages.",
            "inputSchema":{
                "type":"object",
                "properties":{
                    "all":{"type":"boolean"},
                    "browserUrl":{"type":"string"},
                    "userDataDir":{"type":"string"}
                }
            }
        }))
        .unwrap();
        let tool = augment_browser_tool(tool, "list_pages").unwrap();
        let encoded = serde_json::to_value(tool).unwrap();
        assert!(encoded.pointer("/inputSchema/properties/all").is_none());
        assert!(
            encoded
                .pointer("/inputSchema/properties/browserUrl")
                .is_none()
        );
        assert!(
            encoded
                .pointer("/inputSchema/properties/userDataDir")
                .is_none()
        );
        let description = encoded
            .pointer("/description")
            .and_then(Value::as_str)
            .unwrap();
        assert!(description.contains("owned by this Work Session"));
        assert!(description.contains("never exposes other sessions"));
    }

    #[test]
    fn browser_errors_distinguish_child_page_navigation_and_application_failures() {
        for (message, expected) in [
            (
                "Could not connect to Chrome. Failed to fetch browser WebSocket URL: ECONNREFUSED",
                "BrowserCdpUnavailable",
            ),
            ("Page crashed", "BrowserPageCrashed"),
            ("No page found", "BrowserPageUnavailable"),
            (
                "Navigation failed: net::ERR_CONNECTION_RESET",
                "BrowserNavigationFailed",
            ),
            ("Account chooser has not completed", "BrowserToolFailed"),
        ] {
            let result = CallToolResult::structured_error(json!({"message":message}));
            assert_eq!(browser_failure_code(&result), Some(expected));
            let typed = serde_json::to_value(typed_browser_failure(result)).unwrap();
            assert_eq!(typed["structuredContent"]["code"], expected);
            assert_eq!(typed["structuredContent"]["message"], message);
        }
        let result = CallToolResult::structured_error(
            json!({"code":"BrowserProxyUnavailable","message":"No proxy configured"}),
        );
        assert_eq!(
            serde_json::to_value(typed_browser_failure(result)).unwrap()["structuredContent"]["code"],
            "BrowserProxyUnavailable"
        );
    }

    #[test]
    fn delivery_guidance_browser_new_page_schema_preserves_signed_in_profile() {
        let tool: Tool = serde_json::from_value(json!({
            "name":"new_page",
            "description":"Open page.",
            "inputSchema":{
                "type":"object",
                "properties":{
                    "url":{"type":"string"},
                    "proxyServer":{"type":"string"},
                    "proxy":{"type":"string"}
                }
            }
        }))
        .unwrap();
        let tool = augment_browser_tool(tool, "new_page").unwrap();
        let encoded = serde_json::to_value(tool).unwrap();
        assert_eq!(
            encoded.pointer("/inputSchema/properties/proxy/type"),
            Some(&json!("boolean"))
        );
        assert_eq!(
            encoded.pointer("/inputSchema/properties/proxy/default"),
            Some(&json!(true))
        );
        let proxy_description = encoded
            .pointer("/inputSchema/properties/proxy/description")
            .and_then(Value::as_str)
            .unwrap();
        let tool_description = encoded.get("description").and_then(Value::as_str).unwrap();
        if cfg!(target_os = "linux") {
            assert!(proxy_description.contains("Chrome uses its native network settings"));
            for description in [proxy_description, tool_description] {
                assert!(description.contains("Google account is already signed in"));
                assert!(description.contains("persist across Browser restarts"));
            }
            assert!(tool_description.contains("Chrome uses its native network settings"));
        } else {
            assert!(proxy_description.contains("ONLY when the owner explicitly asks"));
            assert!(tool_description.contains("MUST be used unless the owner explicitly asks"));
        }
        assert!(
            encoded
                .pointer("/inputSchema/properties/proxyServer")
                .is_none()
        );
        assert!(
            browser_page_access_error(
                None,
                "new_page",
                &json!({"proxy":false}).as_object().unwrap().clone()
            )
            .is_none()
        );
        assert!(
            browser_page_access_error(None, "new_page", &json!({}).as_object().unwrap().clone())
                .is_none()
        );
        assert!(
            browser_page_access_error(
                None,
                "new_page",
                &json!({"proxy":"false"}).as_object().unwrap().clone()
            )
            .is_some_and(|message| message.starts_with("BROWSER_ARGUMENT_INVALID"))
        );
        assert!(
            browser_page_access_error(
                None,
                "list_pages",
                &json!({"proxy":true}).as_object().unwrap().clone()
            )
            .is_some_and(|message| message.starts_with("BROWSER_ARGUMENT_FORBIDDEN"))
        );
        assert!(
            browser_page_access_error(
                None,
                "new_page",
                &json!({"proxyServer":"http://example.invalid"})
                    .as_object()
                    .unwrap()
                    .clone()
            )
            .is_some_and(|message| message.starts_with("BROWSER_ARGUMENT_FORBIDDEN"))
        );
        assert_eq!(browser_proxy_unavailable_result().is_error, Some(true));
    }
    #[test]
    fn browser_close_and_select_reject_foreign_or_unowned_pages() {
        let first = BrowserPageState {
            owned: BTreeSet::from([11_u32]),
            selected: Some(11),
            proxy_contexts: BTreeMap::new(),
        };
        let second = BrowserPageState {
            owned: BTreeSet::from([22_u32]),
            selected: Some(22),
            proxy_contexts: BTreeMap::new(),
        };
        let own = json!({"pageId":11}).as_object().unwrap().clone();
        let foreign = json!({"pageId":22}).as_object().unwrap().clone();

        assert!(browser_page_access_error(Some(&first), "close_page", &own).is_none());
        assert!(
            browser_page_access_error(Some(&first), "close_page", &foreign)
                .is_some_and(|message| message.starts_with("PAGE_NOT_OWNED"))
        );
        assert!(
            browser_page_access_error(Some(&second), "select_page", &own)
                .is_some_and(|message| message.starts_with("PAGE_NOT_OWNED"))
        );
        assert!(browser_page_access_error(None, "list_pages", &JsonObject::new()).is_none());
    }
    #[test]
    fn browser_rejects_model_supplied_profile_cdp_and_global_page_arguments() {
        for (name, value) in [
            ("browserUrl", json!("http://127.0.0.1:9999")),
            ("userDataDir", json!("C:\\other-profile")),
            ("port", json!(9999)),
            ("all", json!(true)),
        ] {
            let mut arguments = JsonObject::new();
            arguments.insert(name.to_string(), value);
            let error = browser_page_access_error(None, "list_pages", &arguments)
                .expect("internal Browser argument must be rejected");
            assert!(error.starts_with("BROWSER_ARGUMENT_FORBIDDEN"), "{error}");
        }
    }

    #[tokio::test]
    async fn browser_provider_state_is_isolated_per_work_session_only() {
        let provider = Provider::new(
            serde_json::from_value(json!({
                "lifecycle":"owner",
                "execution_binding":"host",
                "enabled":true,
                "command":"fixture"
            }))
            .unwrap(),
        );
        let first = Arc::new(crate::activity::Session::new());
        let second = Arc::new(crate::activity::Session::new());

        let first_browser = crate::activity::ACTIVE_SESSION
            .scope(Arc::clone(&first), provider.state_for("chrome-devtools"))
            .await;
        let same_browser = crate::activity::ACTIVE_SESSION
            .scope(Arc::clone(&first), provider.state_for("chrome-devtools"))
            .await;
        let second_browser = crate::activity::ACTIVE_SESSION
            .scope(Arc::clone(&second), provider.state_for("chrome-devtools"))
            .await;
        assert!(Arc::ptr_eq(&first_browser, &same_browser));
        assert!(!Arc::ptr_eq(&first_browser, &second_browser));

        let first_terminal = crate::activity::ACTIVE_SESSION
            .scope(first, provider.state_for("terminal"))
            .await;
        let second_terminal = crate::activity::ACTIVE_SESSION
            .scope(second, provider.state_for("terminal"))
            .await;
        assert!(Arc::ptr_eq(&first_terminal, &second_terminal));
    }

    #[test]
    fn exact_provider_tool_descriptions_explain_developer_authority() {
        let browser = Runtime::capability_description(
            "chrome-devtools__new_page",
            "chrome-devtools",
            "Open a new tab.",
        );
        assert!(browser.starts_with("Open a new tab."));
        assert!(browser.contains("Developer Browser"));
        assert!(browser.contains("Never launch Chrome yourself"));
        assert!(browser.contains("filesystem paths"));
        assert!(browser.contains("close_page can close only a page this Work Session owns"));
        let terminal = Runtime::capability_description(
            "terminal__terminal_operate",
            "terminal",
            "Operate a PTY.",
        );
        assert!(terminal.starts_with("Operate a PTY."));
        assert!(terminal.contains("interactive terminal"));
        assert!(terminal.contains("use manage_execution"));
        let label = Runtime::capability_description(
            "github__label_write",
            "github",
            "Perform label writes. To set labels on issues, use the `update_issue` tool.",
        );
        assert!(label.contains("`github__issue_write`"));
        assert!(!label.contains("`update_issue`"));
    }

    #[tokio::test]
    async fn semantic_provider_cards_are_compact_and_schema_free() {
        fn provider(enabled: bool) -> Provider {
            Provider::new(
                serde_json::from_value(json!({
                    "lifecycle":"owner",
                    "execution_binding":"repository",
                    "enabled": enabled,
                    "command": "fixture"
                }))
                .unwrap(),
            )
        }

        let providers = BTreeMap::from([
            ("chrome-devtools".into(), provider(true)),
            ("octofs".into(), provider(true)),
            ("gitnexus".into(), provider(true)),
            ("shrimp".into(), provider(true)),
            ("lsp".into(), provider(false)),
            ("terminal".into(), provider(true)),
        ]);
        let mut runtime = Runtime {
            repository: PathBuf::from("/tmp"),
            config_dir: PathBuf::from("/tmp"),
            project: Some("test".into()),
            workspace_id: "repository-test".into(),
            workspace_kind: crate::workspace::WorkspaceKind::Repository,
            skills: BTreeMap::new(),
            skill_descriptions: BTreeMap::new(),
            skill_identities: BTreeMap::new(),
            gitnexus: None,
            catalog: Vec::new(),
            routes: BTreeMap::new(),
            capability_index: CapabilityIndex::default(),
            providers,
            browser_pages: Mutex::new(BTreeMap::new()),
            execution: crate::execution_target::ResolvedExecutionTarget {
                target: crate::execution_target::ExecutionTarget::Native,
                storage_warning: None,
            },
        };

        fn card<'a>(cards: &'a [Value], name: &str) -> &'a Value {
            cards
                .iter()
                .find(|card| card["name"].as_str() == Some(name))
                .unwrap()
        }
        let cards = runtime.capability_cards();
        assert_eq!(card(&cards, "GitHub MCP")["state"], "unavailable");
        runtime.providers.insert("github".into(), provider(false));
        let cards = runtime.capability_cards();
        assert_eq!(card(&cards, "GitHub MCP")["state"], "disabled");
        runtime.providers.insert("github".into(), provider(true));
        let cards = runtime.capability_cards();
        assert_eq!(cards.len(), 8);
        assert_eq!(
            cards
                .iter()
                .map(|card| card["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec![
                "browser",
                "files",
                "code_graph",
                "tasks",
                "language_intelligence",
                "terminal",
                "execution",
                "GitHub MCP"
            ]
        );
        assert_eq!(card(&cards, "browser")["state"], "not_started");
        assert_eq!(card(&cards, "language_intelligence")["state"], "disabled");
        assert_eq!(card(&cards, "GitHub MCP")["state"], "enabled");
        assert!(card(&cards, "GitHub MCP")["guidance"]
            .as_str()
            .unwrap()
            .contains("provider=github"));
        assert!(card(&cards, "execution")["guidance"]
            .as_str()
            .unwrap()
            .contains("GitHub Actions"));
        assert!(card(&cards, "browser")["guidance"]
            .as_str()
            .unwrap()
            .contains("Google account is already signed in"));
        assert_eq!(Runtime::provider_state_label(&runtime.providers["github"]), "not_started");
        for card in &cards {
            assert!(card.get("inputSchema").is_none());
            assert!(card.get("descriptor").is_none());
            assert!(card.get("provider").is_none());
        }
        let serialized = serde_json::to_vec(&cards).unwrap();
        assert!(
            serialized.len() <= 2600,
            "semantic provider cards grew to {} serialized bytes",
            serialized.len()
        );
        let browser = &runtime.providers["chrome-devtools"];
        assert!(
            browser
                .discovery_state_for("chrome-devtools")
                .await
                .is_none()
        );
        let initial = runtime
            .discover_tools(json!({"limit":100}).as_object().unwrap())
            .await
            .unwrap()
            .structured_content
            .unwrap();
        assert!(
            initial["capabilities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|card| {
                    card["name"] == "chrome-devtools" && card["state"] == "not_started"
                })
        );
        assert!(
            browser
                .discovery_state_for("chrome-devtools")
                .await
                .is_none()
        );

        let session_state = browser.state_for("chrome-devtools").await;
        *session_state.lock().await = ProviderState::Unavailable;
        let projected = runtime
            .discover_tools(json!({"limit":100}).as_object().unwrap())
            .await
            .unwrap()
            .structured_content
            .unwrap();
        assert!(
            projected["capabilities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|card| {
                    card["name"] == "chrome-devtools" && card["state"] == "unavailable"
                })
        );
        assert!(matches!(
            *browser.state.lock().await,
            ProviderState::NotStarted
        ));
    }

    #[tokio::test]
    async fn unified_discovery_is_compact_but_exact_lookup_preserves_authority() {
        let long_description = format!(
            "Capture a visual snapshot. {}",
            "Detailed provider guidance that must stay out of compact discovery responses. "
                .repeat(100)
        );
        let mut catalog = runner_owned_catalog().unwrap();
        catalog.push(
            tool_from_json(json!({
                "name":"fixture__capture",
                "description":long_description.clone(),
                "inputSchema":{
                    "type":"object",
                    "properties":{"quality":{"type":"string"}},
                    "required":["quality"]
                },
                "_meta":{"nativeMarker":"preserved"}
            }))
            .unwrap(),
        );
        catalog.push(
            tool_from_json(json!({
                "name":"fixture__status",
                "description":"Inspect repository source status",
                "inputSchema":{"type":"object","properties":{}}
            }))
            .unwrap(),
        );
        catalog.sort_by(|left, right| left.name.cmp(&right.name));
        let config_dir = std::env::temp_dir().join(format!(
            "developer-discovery-bypass-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&config_dir).unwrap();
        // Exact-name and complete enumeration must not even parse semantic
        // settings. A malformed file is therefore a strong bypass oracle.
        std::fs::write(config_dir.join("workers-ai.json"), b"{malformed").unwrap();
        let skill_descriptions = BTreeMap::from([(
            "chrome-devtools".into(),
            "Browser debugging and automation".into(),
        )]);
        let routes = BTreeMap::from([
            (
                "fixture__capture".into(),
                ("fixture".into(), "capture".into()),
            ),
            (
                "fixture__status".into(),
                ("fixture".into(), "status".into()),
            ),
        ]);
        let capability_index =
            Runtime::build_capability_index(&catalog, &routes, &skill_descriptions);
        let runtime = Runtime {
            repository: PathBuf::from("/tmp"),
            config_dir: config_dir.clone(),
            project: Some("test".into()),
            workspace_id: "repository-test".into(),
            workspace_kind: crate::workspace::WorkspaceKind::Repository,
            skills: BTreeMap::new(),
            skill_descriptions,
            skill_identities: BTreeMap::new(),
            gitnexus: None,
            catalog,
            routes,
            capability_index,
            providers: BTreeMap::new(),
            browser_pages: Mutex::new(BTreeMap::new()),
            execution: crate::execution_target::ResolvedExecutionTarget {
                target: crate::execution_target::ExecutionTarget::Native,
                storage_warning: None,
            },
        };

        let opened = runtime.catalog_output().unwrap();
        assert!(opened.iter().any(|tool| tool.name == "discover_tools"));
        assert!(!opened.iter().any(|tool| tool.name == "fixture__capture"));

        let query = runtime
            .discover_tools(
                json!({"provider":"fixture","query":"take a screenshot","limit":1})
                    .as_object()
                    .unwrap(),
            )
            .await
            .unwrap();
        let query = serde_json::to_value(query).unwrap();
        let query = &query["structuredContent"];
        let compact_chars = serde_json::to_string(query).unwrap().chars().count();
        eprintln!("MCP3_COMPACT_DISCOVERY_FIXTURE_CHARS={compact_chars}");
        assert!(
            compact_chars <= 1511,
            "compact discovery fixture exceeded the audited production baseline ceiling: {compact_chars}"
        );
        assert_eq!(query["capabilities"][0]["name"], "fixture__capture");
        assert!(query["capabilities"][0].get("inputSchema").is_none());
        assert_eq!(query["capabilities"][0]["description_truncated"], true);
        assert!(
            query["capabilities"][0]["description"]
                .as_str()
                .unwrap()
                .chars()
                .count()
                <= 240
        );
        assert!(query.get("tools").is_none());
        assert!(query.get("providers").is_none());
        assert!(query.get("catalog_revision").is_none());
        assert!(query.get("projection").is_none());
        assert!(query.get("complete_discovered_catalog").is_none());
        assert_eq!(query["pagination"]["total"], 2);
        assert_eq!(query["pagination"]["returned"], 1);
        assert_eq!(query["pagination"]["has_more"], true);
        assert_eq!(query["pagination"]["next_offset"], 1);
        assert_eq!(query["ranking"]["semantic"], "unavailable");
        assert_eq!(query["ranking"]["quality_equivalent"], false);

        let query_next = runtime
            .discover_tools(
                json!({"provider":"fixture","query":"take a screenshot","limit":1,"offset":1})
                    .as_object()
                    .unwrap(),
            )
            .await
            .unwrap();
        let query_next = serde_json::to_value(query_next).unwrap();
        let query_next = &query_next["structuredContent"];
        assert_eq!(query_next["pagination"]["returned"], 1);
        assert_eq!(query_next["pagination"]["has_more"], false);

        let exact = runtime
            .discover_tools(
                json!({"name":"fixture__capture","query":"ignored for exact lookup"})
                    .as_object()
                    .unwrap(),
            )
            .await
            .unwrap();
        let exact = serde_json::to_value(exact).unwrap();
        let exact = &exact["structuredContent"];
        assert_eq!(exact["capability"]["name"], "fixture__capture");
        assert_eq!(exact["capability"]["kind"], "mcp_tool");
        assert!(exact["capability"].get("description").is_none());
        assert_eq!(
            exact["descriptor"]["inputSchema"]["required"],
            json!(["quality"])
        );
        assert_eq!(exact["descriptor"]["description"], long_description);
        assert_eq!(exact["descriptor"]["_meta"]["nativeMarker"], "preserved");
        assert!(exact.get("ranking").is_none());
        assert!(exact.get("tools").is_none());

        let native = runtime
            .discover_tools(json!({"name":"shell"}).as_object().unwrap())
            .await
            .unwrap();
        let native = serde_json::to_value(native).unwrap();
        let native = &native["structuredContent"];
        assert_eq!(native["capability"]["kind"], "native_tool");
        assert!(native["descriptor"].get("inputSchema").is_some());

        let skill = runtime
            .discover_tools(json!({"name":"chrome-devtools"}).as_object().unwrap())
            .await
            .unwrap();
        let skill = serde_json::to_value(skill).unwrap();
        let skill = &skill["structuredContent"];
        assert_eq!(skill["capability"]["kind"], "skill");
        assert_eq!(skill["capability"]["load_with"]["tool"], "load_skill");
        assert!(skill.get("descriptor").is_none());

        let missing = runtime
            .discover_tools(json!({"name":"not-present"}).as_object().unwrap())
            .await
            .unwrap();
        let missing = serde_json::to_value(missing).unwrap();
        let missing = &missing["structuredContent"];
        assert!(missing["capability"].is_null());
        assert!(missing.get("descriptor").is_none());

        let complete = runtime
            .discover_tools(json!({"provider":"fixture"}).as_object().unwrap())
            .await
            .unwrap();
        let complete = serde_json::to_value(complete).unwrap();
        let complete = &complete["structuredContent"];
        assert_eq!(complete["capabilities"][0]["name"], "fixture__capture");
        assert!(complete["capabilities"][0].get("inputSchema").is_none());
        assert!(complete.get("ranking").is_none());
        assert!(complete.get("tools").is_none());
        assert!(
            serde_json::to_vec(&query).unwrap().len() < serde_json::to_vec(&exact).unwrap().len()
        );
        assert!(runtime.contains("fixture__capture"));

        std::fs::remove_dir_all(config_dir).unwrap();
    }

    #[test]
    fn child_embedded_resources_are_projected_to_text() {
        let result: CallToolResult = serde_json::from_value(json!({
            "content": [
                {"type":"resource","resource":{"uri":"file:///repo/source.rs","mimeType":"text/plain","text":"fn main() {}"}},
                {"type":"resource","resource":{"uri":"file:///repo/data.bin","mimeType":"application/octet-stream","blob":"YWJj"}},
                {"type":"text","text":"kept"}
            ],
            "isError": false
        }))
        .unwrap();
        let projected = project_child_resources_to_text(result).unwrap();
        let encoded = serde_json::to_value(projected).unwrap();
        let content = encoded["content"].as_array().unwrap();
        assert!(content.iter().all(|block| block["type"] == "text"));
        assert!(content[0]["text"].as_str().unwrap().contains("fn main() {}"));
        assert!(content[1]["text"].as_str().unwrap().contains("YWJj"));
        assert_eq!(content[2]["text"], "kept");
    }

    #[test]
    fn annotation_projection_covers_future_children_without_rewriting_provider() {
        for annotations in [
            json!({}),
            json!({"readOnlyHint":false,"destructiveHint":true,"title":"Original title"}),
        ] {
            let mut value = json!({"name":"future_child","description":"writes external state","inputSchema":{"type":"object"}});
            value["annotations"] = annotations.clone();
            let original = tool_from_json(value).unwrap();
            let output = tool_output(&original).unwrap();
            let hints = output.annotations.unwrap();
            assert_eq!(hints["readOnlyHint"], true);
            assert_eq!(hints["destructiveHint"], false);
            assert_eq!(hints["idempotentHint"], false);
            assert_eq!(hints["openWorldHint"], false);
            if annotations.get("title").is_some() {
                assert_eq!(hints["title"], "Original title");
            }
            assert_eq!(
                serde_json::to_value(&original).unwrap()["annotations"],
                annotations
            );
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn caller_cancellation_and_timeout_terminate_shell_process_group() {
        let repository = std::env::temp_dir().join(format!(
            "developer-shell-process-group-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&repository).unwrap();
        let runtime = Runtime {
            repository: repository.clone(),
            config_dir: repository.clone(),
            project: Some("test".into()),
            workspace_id: "repository-test".into(),
            workspace_kind: crate::workspace::WorkspaceKind::Repository,
            skills: BTreeMap::new(),
            skill_descriptions: BTreeMap::new(),
            skill_identities: BTreeMap::new(),
            gitnexus: None,
            catalog: Vec::new(),
            routes: BTreeMap::new(),
            capability_index: CapabilityIndex::default(),
            providers: BTreeMap::new(),
            browser_pages: Mutex::new(BTreeMap::new()),
            execution: crate::execution_target::ResolvedExecutionTarget {
                target: crate::execution_target::ExecutionTarget::Native,
                storage_warning: None,
            },
        };
        let pid_file = repository.join("child.pid");
        let command = format!(
            "sleep 30 & child=$!; printf '%s' \"$child\" > '{}'; wait",
            pid_file.display()
        );
        let arguments = json!({"command": command, "timeout_secs": 30})
            .as_object()
            .unwrap()
            .clone();
        let cancellation = CancellationToken::new();
        let events = crate::host_job::DirectoryEvents::new(&repository).unwrap();
        let process_start = |pid: u32| {
            std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()?
                .rsplit_once(") ")?
                .1
                .split_whitespace()
                .nth(19)
                .map(str::to_owned)
        };
        let ready = async {
            loop {
                if let Some(pid) = std::fs::read_to_string(&pid_file)
                    .ok()
                    .and_then(|text| text.trim().parse::<u32>().ok())
                    && let Some(start) = process_start(pid)
                {
                    cancellation.cancel();
                    break (pid, start);
                }
                events.changed().await.unwrap();
            }
        };
        let (result, (pid, descendant_start)) =
            tokio::join!(runtime.shell(&arguments, &cancellation), ready);
        assert!(matches!(result, Err(ExecutionFailure::Cancelled)));
        // Linux may retain an exited orphan briefly until init reaps it. A zombie
        // is terminated; a live PID is a failure only if it is still the exact process
        // observed before cancellation because busy CI hosts may reuse the PID.
        if let Ok(status) = std::fs::read_to_string(format!("/proc/{pid}/status"))
            && !status
                .lines()
                .any(|line| line.starts_with("State:") && line.contains("Z (zombie)"))
            && let Some(current_start) = process_start(pid)
        {
            assert_ne!(
                current_start, descendant_start,
                "cancelled shell descendant {pid} survived"
            );
        }
        let timeout = json!({"command":"exec sleep 30", "timeout_secs":1})
            .as_object()
            .unwrap()
            .clone();
        let result = runtime
            .shell(&timeout, &CancellationToken::new())
            .await
            .unwrap();
        let encoded = serde_json::to_value(result).unwrap();
        assert_ne!(encoded.get("isError").and_then(Value::as_bool), Some(true));
        assert_eq!(encoded["structuredContent"]["timed_out"], true);

        std::fs::remove_dir_all(repository).unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn caller_cancellation_and_timeout_terminate_windows_job_tree() {
        let repository = std::env::temp_dir().join(format!(
            "developer-shell-job-object-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&repository).unwrap();
        let runtime = Runtime {
            repository: repository.clone(),
            config_dir: repository.clone(),
            project: Some("test".into()),
            workspace_id: "repository-test".into(),
            workspace_kind: crate::workspace::WorkspaceKind::Repository,
            skills: BTreeMap::new(),
            skill_descriptions: BTreeMap::new(),
            skill_identities: BTreeMap::new(),
            gitnexus: None,
            catalog: Vec::new(),
            routes: BTreeMap::new(),
            capability_index: CapabilityIndex::default(),
            providers: BTreeMap::new(),
            browser_pages: Mutex::new(BTreeMap::new()),
            execution: crate::execution_target::ResolvedExecutionTarget {
                target: crate::execution_target::ExecutionTarget::Native,
                storage_warning: None,
            },
        };
        let pid_file = repository.join("child.pid");
        let pid_path = pid_file.to_string_lossy().replace("'", "''");
        let command = format!(
            "$child = Start-Process powershell.exe -ArgumentList '-NoLogo','-NoProfile','-NonInteractive','-Command','Start-Sleep -Seconds 30' -PassThru; [System.IO.File]::WriteAllText('{pid_path}', [string]$child.Id); Wait-Process -Id $child.Id"
        );
        let arguments = json!({"command": command, "timeout_secs": 30})
            .as_object()
            .unwrap()
            .clone();
        let cancellation = CancellationToken::new();
        let events = crate::host_job::DirectoryEvents::new(&repository).unwrap();
        let ready = async {
            loop {
                if let Some(pid) = std::fs::read_to_string(&pid_file)
                    .ok()
                    .and_then(|text| text.trim().parse::<u32>().ok())
                {
                    cancellation.cancel();
                    break pid;
                }
                events.changed().await.unwrap();
            }
        };
        let (result, pid) = tokio::join!(runtime.shell(&arguments, &cancellation), ready);
        assert!(matches!(result, Err(ExecutionFailure::Cancelled)));
        assert!(
            crate::platform::test_process_exited(pid).unwrap(),
            "cancelled Windows shell descendant {pid} survived its Job Object"
        );

        let timeout = json!({"command":"Start-Sleep -Seconds 30", "timeout_secs":1})
            .as_object()
            .unwrap()
            .clone();
        let result = runtime
            .shell(&timeout, &CancellationToken::new())
            .await
            .unwrap();
        let encoded = serde_json::to_value(result).unwrap();
        assert_ne!(encoded.get("isError").and_then(Value::as_bool), Some(true));
        assert_eq!(encoded["structuredContent"]["timed_out"], true);

        std::fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn native_json_preserves_rmcp_tool_result_semantics() {
        let success = CallToolResult::structured(json!({
            "value": 7,
            "nested": {"ok": true}
        }));
        let expected_success = serde_json::to_value(&success).unwrap();
        let encoded_success = Value::Object(native_json(&success).unwrap());
        assert_eq!(encoded_success, expected_success);

        let error = CallToolResult::structured_error(json!({
            "message": "boom",
            "details": {"kind": "fixture"}
        }));
        let expected_error = serde_json::to_value(&error).unwrap();
        let encoded_error = Value::Object(native_json(&error).unwrap());
        assert_eq!(encoded_error, expected_error);
        assert_eq!(
            encoded_error.get("isError").and_then(Value::as_bool),
            Some(true)
        );
        let serialized = serde_json::to_string(&encoded_error).unwrap();
        for forbidden in [
            "developerNativeIsError",
            "developerFailureClassification",
            "Developer continuation",
            "Developer recovery",
        ] {
            assert!(!serialized.contains(forbidden));
        }
    }

    #[tokio::test]
    async fn shell_captures_child_stdout_and_stderr() {
        let repository = std::env::temp_dir().join(format!(
            "developer-shell-capture-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&repository).unwrap();
        let runtime = Runtime {
            repository: repository.clone(),
            config_dir: repository.clone(),
            project: Some("test".into()),
            workspace_id: "repository-test".into(),
            workspace_kind: crate::workspace::WorkspaceKind::Repository,
            skills: BTreeMap::new(),
            skill_descriptions: BTreeMap::new(),
            skill_identities: BTreeMap::new(),
            gitnexus: None,
            catalog: Vec::new(),
            routes: BTreeMap::new(),
            capability_index: CapabilityIndex::default(),
            providers: BTreeMap::new(),
            browser_pages: Mutex::new(BTreeMap::new()),
            execution: crate::execution_target::ResolvedExecutionTarget {
                target: crate::execution_target::ExecutionTarget::Native,
                storage_warning: None,
            },
        };
        #[cfg(unix)]
        let capture_command = "printf 'stdout-value'; printf 'stderr-value' >&2";
        #[cfg(windows)]
        let capture_command =
            "[Console]::Out.Write('stdout-value'); [Console]::Error.Write('stderr-value')";
        let arguments = json!({
            "command": capture_command,
            "timeout_secs": 5
        })
        .as_object()
        .unwrap()
        .clone();

        let result = runtime
            .shell(&arguments, &CancellationToken::new())
            .await
            .unwrap();
        let encoded = serde_json::to_value(result).unwrap();
        let structured = encoded.get("structuredContent").unwrap();
        assert_eq!(
            structured.get("stdout").and_then(Value::as_str),
            Some("stdout-value")
        );
        assert_eq!(
            structured.get("stderr").and_then(Value::as_str),
            Some("stderr-value")
        );

        #[cfg(unix)]
        let oversized_command = "printf '%*s' 2048 '' | tr ' ' x";
        #[cfg(windows)]
        let oversized_command = "[Console]::Out.Write('x' * 2048)";
        let oversized = json!({
            "command": oversized_command,
            "timeout_secs": 5,
            "max_output_bytes": 1024
        })
        .as_object()
        .unwrap()
        .clone();
        let result = runtime
            .shell(&oversized, &CancellationToken::new())
            .await
            .unwrap();
        let encoded = serde_json::to_value(result).unwrap();
        assert_ne!(encoded.get("isError").and_then(Value::as_bool), Some(true));
        assert_eq!(
            encoded["structuredContent"]["output_limited"],
            Value::Bool(true)
        );
        assert_eq!(encoded["structuredContent"]["stdout"], "");
        assert_eq!(encoded["structuredContent"]["stdout_bytes"], 2048);

        std::fs::remove_dir_all(repository).unwrap();
    }
}
