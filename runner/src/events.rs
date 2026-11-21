//! Optional OpenAI MCP Events webhook adapter over Activity event truth.
//! Subscription metadata is persisted separately only as delivery state; event payloads are
//! always reconstructed from Activity and operation results remain behind manage_execution.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use standardwebhooks::Webhook;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::server::Runner;

pub(crate) const PRINCIPAL_HEADER: &str = "X-Developer-Event-Principal";
pub(crate) const AUTH_EXPIRES_HEADER: &str = "X-Developer-Event-Auth-Expires";

const DIRECTORY: &str = "mcp-events";
const STATE_FILE: &str = "subscriptions.json";
const STORE_VERSION: u8 = 1;
const MAX_BODY_BYTES: usize = 262_144;
const MAX_VERIFY_BODY_BYTES: usize = 16 * 1024;
const MAX_ATTEMPTS: u32 = 5;
const RETRY_MS: [u64; MAX_ATTEMPTS as usize] = [1_000, 2_000, 4_000, 8_000, 16_000];
const VERIFICATION_CACHE_SECS: u64 = 300;
const SECRET_ROTATION_SECS: u64 = 300;
const PROVIDER: &str = "openai-mcp-events";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Store {
    version: u8,
    subscriptions: Vec<Subscription>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    verifications: Vec<Verification>,
}
impl Default for Store {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            subscriptions: Vec::new(),
            verifications: Vec::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Verification {
    owner_hash: String,
    callback_url: String,
    verified_until: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pending {
    event_id: String,
    attempts: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_attempt_at_ms: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Subscription {
    id: String,
    owner_hash: String,
    name: String,
    arguments: Value,
    project: String,
    callback_url: String,
    secret_ref: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_secret_until: Option<u64>,
    expires_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending: Option<Pending>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_error: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventArguments {
    runner: String,
    project: String,
    #[serde(default)]
    operation_ref: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    mode: String,
    url: String,
    #[serde(default)]
    secret: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubscribeParams {
    name: String,
    arguments: Value,
    delivery: Delivery,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default, rename = "ttlMs")]
    ttl_ms: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnsubscribeParams {
    name: String,
    arguments: Value,
    delivery: Delivery,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn now_secs() -> u64 {
    now_ms() / 1000
}
fn state_dir(config: &Path) -> PathBuf {
    config.join(DIRECTORY)
}
fn state_file(config: &Path) -> PathBuf {
    state_dir(config).join(STATE_FILE)
}
fn private_directory(path: &Path) -> Result<()> {
    if !path.exists() {
        #[cfg(unix)]
        {
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            builder.create(path)?;
        }
        #[cfg(not(unix))]
        fs::create_dir(path)?;
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        bail!("MCP Events state directory must be a private regular directory");
    }
    #[cfg(unix)]
    if metadata.permissions().mode() & 0o077 != 0 {
        bail!("MCP Events state directory must be owner-only");
    }
    Ok(())
}
fn load(config: &Path) -> Result<Store> {
    match fs::read(state_file(config)) {
        Ok(bytes) => {
            let metadata = fs::symlink_metadata(state_file(config))?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                bail!("MCP Events subscription state must be a regular file");
            }
            #[cfg(unix)]
            if metadata.permissions().mode() & 0o077 != 0 {
                bail!("MCP Events subscription state must be owner-only");
            }
            let store: Store =
                serde_json::from_slice(&bytes).context("Invalid MCP Events state")?;
            if store.version != STORE_VERSION {
                bail!("Unsupported MCP Events state version");
            }
            Ok(store)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
        Err(error) => Err(error).context("Cannot read MCP Events state"),
    }
}
fn save(config: &Path, store: &Store) -> Result<()> {
    private_directory(&state_dir(config))?;
    let temporary = state_dir(config).join(format!(".subscriptions-{}.tmp", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&serde_json::to_vec_pretty(store)?)?;
    file.sync_all()?;
    crate::platform::replace_file(&temporary, &state_file(config))?;
    Ok(())
}

fn supported_name(name: &str) -> bool {
    matches!(
        name,
        "operation.completed"
            | "operation.failed"
            | "operation.input_required"
            | "watch.triggered"
            | "managed_execution.finished"
    )
}

fn operation_event(name: &str) -> bool {
    matches!(name, "operation.completed" | "operation.failed")
}

fn managed_execution_event(name: &str) -> bool {
    name == "managed_execution.finished"
}

fn managed_job_id(operation_ref: Option<&str>) -> Result<&str> {
    let operation_ref =
        operation_ref.context("managed_execution.finished requires operation_ref")?;
    let job_id = operation_ref
        .strip_prefix("job:")
        .context("managed_execution.finished operation_ref must start with job:")?;
    if job_id.is_empty() || job_id.contains(':') {
        bail!("managed_execution.finished operation_ref is invalid");
    }
    Ok(job_id)
}

#[derive(Clone)]
struct DeliveryCandidate {
    event_id: String,
    cursor: String,
    body: Vec<u8>,
}
fn parse_arguments(runner: &Runner, value: &Value) -> Result<(EventArguments, PathBuf, String)> {
    let arguments: EventArguments =
        serde_json::from_value(value.clone()).context("invalid event arguments")?;
    if arguments.runner != runner.slug {
        bail!("event arguments name another Runner");
    }
    if arguments.project.trim().is_empty()
        || arguments
            .operation_ref
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
    {
        bail!("event project/operation_ref must be nonempty");
    }
    let resolved = crate::core::resolve_repository(&runner.config_dir, &arguments.project)
        .map_err(|failure| anyhow::anyhow!("cannot resolve event project: {failure:?}"))?;
    Ok((
        arguments,
        resolved.canonical_repository,
        resolved.project_name,
    ))
}
fn canonical_json(value: &Value, output: &mut String) -> Result<()> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => output.push_str(&value.to_string()),
        Value::String(value) => output.push_str(&serde_json::to_string(value)?),
        Value::Array(values) => {
            output.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                canonical_json(value, output)?;
            }
            output.push(']');
        }
        Value::Object(values) => {
            output.push('{');
            let mut keys = values.keys().collect::<Vec<_>>();
            keys.sort();
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(&serde_json::to_string(key)?);
                output.push(':');
                canonical_json(&values[key], output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}
fn subscription_id(
    owner_hash: &str,
    callback_url: &str,
    name: &str,
    arguments: &Value,
) -> Result<String> {
    let mut canonical = String::new();
    canonical_json(arguments, &mut canonical)?;
    let mut digest = Sha256::new();
    for part in [owner_hash, callback_url, name, canonical.as_str()] {
        digest.update(part.as_bytes());
        digest.update([0]);
    }
    let digest = digest.finalize();
    Ok(format!(
        "sub_{}",
        digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    ))
}
fn secret_ref(id: &str) -> String {
    format!("mcp-event-{}", id.trim_start_matches("sub_"))
}
fn validate_secret(secret: &str) -> Result<()> {
    let encoded = secret
        .strip_prefix("whsec_")
        .context("webhook secret must start with whsec_")?;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .context("webhook secret is not valid base64")?;
    if !(24..=64).contains(&raw.len()) {
        bail!("webhook secret must decode to 24..64 bytes");
    }
    Webhook::new(secret).context("webhook secret is invalid")?;
    Ok(())
}
fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let octets = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_unspecified()
                || ip == Ipv4Addr::BROADCAST
                || octets[0] == 0
                || octets[0] >= 224
                || (octets[0] == 100 && (64..=127).contains(&octets[1]))
                || (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
                || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
                || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
                || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113))
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return public_ip(IpAddr::V4(mapped));
            }
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
                || (segments[0] == 0x2001 && segments[1] == 0x0db8)
                || (segments[0] & 0xffc0) == 0xfec0)
        }
    }
}
async fn callback_client(
    url: &str,
    allow_private: bool,
) -> Result<(reqwest::Client, reqwest::Url)> {
    let parsed = reqwest::Url::parse(url).context("callback URL is invalid")?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
    {
        bail!("callback URL must be an HTTPS URL without credentials or fragment");
    }
    let host = parsed.host_str().unwrap().to_owned();
    let port = parsed.port_or_known_default().unwrap_or(443);
    let addresses = tokio::net::lookup_host((host.as_str(), port))
        .await
        .context("callback hostname cannot be resolved")?
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        bail!("callback hostname has no addresses");
    }
    if !allow_private && addresses.iter().any(|address| !public_ip(address.ip())) {
        bail!("callback hostname resolves to a non-public address");
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .no_proxy()
        .resolve_to_addrs(&host, &addresses)
        .build()
        .context("cannot build callback client")?;
    Ok((client, parsed))
}
fn signed_request(
    secret: &str,
    previous_secret: Option<&str>,
    message_id: &str,
    body: &[u8],
) -> Result<(i64, String)> {
    let timestamp = now_secs() as i64;
    let current = Webhook::new(secret)?.sign(message_id, timestamp, body)?;
    let signature = if let Some(previous_secret) = previous_secret {
        format!(
            "{current} {}",
            Webhook::new(previous_secret)?.sign(message_id, timestamp, body)?
        )
    } else {
        current
    };
    Ok((timestamp, signature))
}
async fn post_signed(
    callback_url: &str,
    secret: &str,
    previous_secret: Option<&str>,
    subscription_id: &str,
    message_id: &str,
    body: &[u8],
    allow_private: bool,
) -> Result<reqwest::Response> {
    if body.len() > MAX_BODY_BYTES {
        bail!("MCP event body exceeds 256 KiB");
    }
    let (client, url) = callback_client(callback_url, allow_private).await?;
    let (timestamp, signature) = signed_request(secret, previous_secret, message_id, body)?;
    client
        .post(url)
        .header("Content-Type", "application/json")
        .header("webhook-id", message_id)
        .header("webhook-timestamp", timestamp.to_string())
        .header("webhook-signature", signature)
        .header("X-MCP-Subscription-Id", subscription_id)
        .body(body.to_vec())
        .send()
        .await
        .context("callback request failed")
}
async fn verify_callback(callback_url: &str, secret: &str, subscription_id: &str) -> Result<()> {
    let challenge = Uuid::new_v4().simple().to_string();
    let message_id = format!("msg_verification_{}", Uuid::new_v4().simple());
    let body = serde_json::to_vec(&json!({"type":"verification","challenge":challenge}))?;
    let mut response = post_signed(
        callback_url,
        secret,
        None,
        subscription_id,
        &message_id,
        &body,
        false,
    )
    .await?;
    if !response.status().is_success() {
        bail!("callback verification returned HTTP {}", response.status());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len().saturating_add(chunk.len()) > MAX_VERIFY_BODY_BYTES {
            bail!("callback verification response is too large");
        }
        bytes.extend_from_slice(&chunk);
    }
    let echoed: Value =
        serde_json::from_slice(&bytes).context("callback verification response is invalid JSON")?;
    let echoed = echoed
        .get("challenge")
        .and_then(Value::as_str)
        .context("callback verification response omitted challenge")?;
    if echoed.len() != challenge.len()
        || echoed
            .bytes()
            .zip(challenge.bytes())
            .fold(0_u8, |difference, (left, right)| {
                difference | (left ^ right)
            })
            != 0
    {
        bail!("callback verification challenge did not match");
    }
    Ok(())
}
fn rfc3339(seconds: u64) -> Result<String> {
    DateTime::<Utc>::from_timestamp(seconds as i64, 0)
        .context("subscription expiration is out of range")
        .map(|value| value.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}
fn callback_reason(error: &anyhow::Error) -> &'static str {
    let message = error.to_string().to_ascii_lowercase();
    if message.contains("challenge") {
        "challenge_failed"
    } else if message.contains("timed out") || message.contains("timeout") {
        "timeout"
    } else if message.contains("non-public") {
        "address_blocked"
    } else if message.contains("https") || message.contains("callback url") {
        "invalid_url"
    } else if message.contains("http ") {
        "http_error"
    } else if message.contains("json") || message.contains("response") {
        "invalid_response"
    } else {
        "network_error"
    }
}
fn rpc_result(id: Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
fn rpc_error(id: Value, code: i64, message: &str, reason: Option<&str>) -> Value {
    let mut error = json!({"code":code,"message":message});
    if let Some(reason) = reason {
        error["data"] = json!({"reason":reason});
    }
    json!({"jsonrpc":"2.0","id":id,"error":error})
}

async fn subscribe(
    runner: &Arc<Runner>,
    owner_hash: &str,
    auth_expires: u64,
    id: Value,
    params: Value,
) -> Value {
    let params: SubscribeParams = match serde_json::from_value(params) {
        Ok(value) => value,
        Err(error) => return rpc_error(id, -32602, &error.to_string(), None),
    };
    if !supported_name(&params.name) {
        return rpc_error(id, -32602, "unsupported event name", None);
    }
    if params.delivery.mode != "webhook" {
        return rpc_error(id, -32602, "only webhook event delivery is supported", None);
    }
    let Some(secret) = params.delivery.secret.as_deref() else {
        return rpc_error(
            id,
            -32602,
            "events/subscribe requires a signing secret",
            None,
        );
    };
    if let Err(error) = validate_secret(secret) {
        return rpc_error(id, -32602, &error.to_string(), None);
    }
    let (arguments, repository, canonical_project) =
        match parse_arguments(runner, &params.arguments) {
            Ok(value) => value,
            Err(error) => return rpc_error(id, -32602, &error.to_string(), None),
        };
    if managed_execution_event(&params.name) {
        let job_id = match managed_job_id(arguments.operation_ref.as_deref()) {
            Ok(value) => value,
            Err(error) => return rpc_error(id, -32602, &error.to_string(), None),
        };
        match crate::host_job::status(&runner.config_dir, &repository, job_id) {
            Ok(Some(
                crate::host_job::Status::Running { .. } | crate::host_job::Status::Complete { .. },
            )) => {}
            Ok(Some(crate::host_job::Status::Idle)) | Ok(None) => {
                return rpc_error(
                    id,
                    -32602,
                    "managed execution operation_ref is unknown",
                    None,
                );
            }
            Err(error) => return rpc_error(id, -32603, &error.to_string(), None),
        }
    }
    let callback = match reqwest::Url::parse(&params.delivery.url) {
        Ok(url) => url.to_string(),
        Err(error) => return rpc_error(id, -32602, &error.to_string(), None),
    };
    let subscription_id =
        match subscription_id(owner_hash, &callback, &params.name, &params.arguments) {
            Ok(value) => value,
            Err(error) => return rpc_error(id, -32603, &error.to_string(), None),
        };
    let now = now_secs();
    if auth_expires <= now {
        return rpc_error(id, -32602, "authenticated grant has expired", None);
    }
    let (existing, cached_verification_until) = {
        let _guard = runner.event_state_lock.lock().await;
        let store = match load(&runner.config_dir) {
            Ok(value) => value,
            Err(error) => return rpc_error(id, -32603, &error.to_string(), None),
        };
        (
            store
                .subscriptions
                .iter()
                .find(|existing| {
                    existing.id == subscription_id && existing.owner_hash == owner_hash
                })
                .cloned(),
            store
                .verifications
                .iter()
                .find(|verification| {
                    verification.owner_hash == owner_hash
                        && verification.callback_url == callback
                        && verification.verified_until > now
                })
                .map(|verification| verification.verified_until),
        )
    };

    // Even a cached callback must be re-resolved so DNS rebinding/private destinations fail closed.
    if let Err(error) = callback_client(&callback, false).await {
        return rpc_error(
            id,
            -32015,
            "CallbackEndpointError",
            Some(callback_reason(&error)),
        );
    }
    let verified_until = if let Some(verified_until) = cached_verification_until {
        verified_until
    } else {
        if let Err(error) = verify_callback(&callback, secret, &subscription_id).await {
            return rpc_error(
                id,
                -32015,
                "CallbackEndpointError",
                Some(callback_reason(&error)),
            );
        }
        now.saturating_add(VERIFICATION_CACHE_SECS)
    };

    let requested = params
        .ttl_ms
        .map(|milliseconds| now.saturating_add(milliseconds.saturating_add(999) / 1000))
        .unwrap_or(auth_expires);
    let expires_at = requested.min(auth_expires);
    if expires_at <= now {
        return rpc_error(id, -32602, "requested subscription lifetime is empty", None);
    }
    let initial_cursor = if let Some(cursor) = params.cursor.as_deref() {
        if operation_event(&params.name)
            && crate::activity::validate_operation_event_cursor(cursor).is_err()
        {
            return rpc_error(id, -32602, "event cursor is invalid", None);
        }
        Some(cursor.to_owned())
    } else if let Some(existing) = existing.as_ref() {
        existing.cursor.clone()
    } else if operation_event(&params.name) {
        match crate::activity::latest_operation_event_cursor(
            &runner.config_dir,
            &repository,
            &params.name,
            arguments.operation_ref.as_deref(),
        ) {
            Ok(value) => value,
            Err(error) => return rpc_error(id, -32603, &error.to_string(), None),
        }
    } else {
        None
    };

    let preserve_pending = existing
        .as_ref()
        .is_some_and(|existing| existing.cursor == initial_cursor);
    let pending = preserve_pending
        .then(|| {
            existing
                .as_ref()
                .and_then(|existing| existing.pending.clone())
        })
        .flatten();
    let last_error = preserve_pending
        .then(|| {
            existing
                .as_ref()
                .and_then(|existing| existing.last_error.clone())
        })
        .flatten();

    let secret_ref = secret_ref(&subscription_id);
    let previous_secret_ref_name = format!("{secret_ref}-previous");
    let old_current_secret = existing
        .as_ref()
        .and_then(|_| crate::vault::read(&runner.config_dir, &secret_ref).ok());
    let old_previous_ref = existing
        .as_ref()
        .and_then(|existing| existing.previous_secret_ref.clone());
    let old_previous_secret = old_previous_ref
        .as_deref()
        .and_then(|reference| crate::vault::read(&runner.config_dir, reference).ok());

    let mut previous_secret_ref = existing
        .as_ref()
        .and_then(|existing| existing.previous_secret_ref.clone())
        .filter(|_| {
            existing
                .as_ref()
                .and_then(|existing| existing.previous_secret_until)
                .is_some_and(|deadline| deadline > now)
        });
    let mut previous_secret_until = existing
        .as_ref()
        .and_then(|existing| existing.previous_secret_until)
        .filter(|deadline| *deadline > now);

    if old_current_secret
        .as_deref()
        .is_some_and(|old| old != secret)
        && let Some(old) = old_current_secret.as_deref()
    {
        if let Err(error) = crate::vault::set_owner_value(
            &runner.config_dir,
            &previous_secret_ref_name,
            PROVIDER,
            "Previous MCP Events webhook signing secret",
            old.as_bytes(),
        ) {
            return rpc_error(id, -32603, &error.to_string(), None);
        }
        previous_secret_ref = Some(previous_secret_ref_name.clone());
        previous_secret_until = Some(now.saturating_add(SECRET_ROTATION_SECS));
    }
    if let Err(error) = crate::vault::set_owner_value(
        &runner.config_dir,
        &secret_ref,
        PROVIDER,
        "MCP Events webhook signing secret",
        secret.as_bytes(),
    ) {
        if old_current_secret
            .as_deref()
            .is_some_and(|old| old != secret)
        {
            if let Some(old_previous_secret) = old_previous_secret.as_deref() {
                let _ = crate::vault::set_owner_value(
                    &runner.config_dir,
                    &previous_secret_ref_name,
                    PROVIDER,
                    "Previous MCP Events webhook signing secret",
                    old_previous_secret.as_bytes(),
                );
            } else {
                let _ =
                    crate::vault::remove_owner_value(&runner.config_dir, &previous_secret_ref_name);
            }
        }
        return rpc_error(id, -32603, &error.to_string(), None);
    }

    let subscription = Subscription {
        id: subscription_id.clone(),
        owner_hash: owner_hash.to_owned(),
        name: params.name,
        arguments: params.arguments,
        project: canonical_project,
        callback_url: callback.clone(),
        secret_ref: secret_ref.clone(),
        previous_secret_ref: previous_secret_ref.clone(),
        previous_secret_until,
        expires_at,
        cursor: initial_cursor.clone(),
        pending,
        last_error,
    };

    let _guard = runner.event_state_lock.lock().await;
    let mut store = match load(&runner.config_dir) {
        Ok(value) => value,
        Err(error) => {
            drop(_guard);
            if let Some(old_current_secret) = old_current_secret.as_deref() {
                let _ = crate::vault::set_owner_value(
                    &runner.config_dir,
                    &secret_ref,
                    PROVIDER,
                    "MCP Events webhook signing secret",
                    old_current_secret.as_bytes(),
                );
            } else {
                let _ = crate::vault::remove_owner_value(&runner.config_dir, &secret_ref);
            }
            if let Some(old_previous_secret) = old_previous_secret.as_deref() {
                let reference = old_previous_ref
                    .as_deref()
                    .unwrap_or(&previous_secret_ref_name);
                let _ = crate::vault::set_owner_value(
                    &runner.config_dir,
                    reference,
                    PROVIDER,
                    "Previous MCP Events webhook signing secret",
                    old_previous_secret.as_bytes(),
                );
            } else if previous_secret_ref.as_deref() == Some(previous_secret_ref_name.as_str()) {
                let _ =
                    crate::vault::remove_owner_value(&runner.config_dir, &previous_secret_ref_name);
            }
            return rpc_error(id, -32603, &error.to_string(), None);
        }
    };
    store.verifications.retain(|verification| {
        verification.verified_until > now
            && !(verification.owner_hash == owner_hash && verification.callback_url == callback)
    });
    store.verifications.push(Verification {
        owner_hash: owner_hash.to_owned(),
        callback_url: callback,
        verified_until,
    });
    if let Some(existing) = store
        .subscriptions
        .iter_mut()
        .find(|existing| existing.id == subscription_id)
    {
        *existing = subscription;
    } else {
        store.subscriptions.push(subscription);
    }
    if let Err(error) = save(&runner.config_dir, &store) {
        drop(_guard);
        if let Some(old_current_secret) = old_current_secret.as_deref() {
            let _ = crate::vault::set_owner_value(
                &runner.config_dir,
                &secret_ref,
                PROVIDER,
                "MCP Events webhook signing secret",
                old_current_secret.as_bytes(),
            );
        } else {
            let _ = crate::vault::remove_owner_value(&runner.config_dir, &secret_ref);
        }
        if let Some(old_previous_secret) = old_previous_secret.as_deref() {
            let reference = old_previous_ref
                .as_deref()
                .unwrap_or(&previous_secret_ref_name);
            let _ = crate::vault::set_owner_value(
                &runner.config_dir,
                reference,
                PROVIDER,
                "Previous MCP Events webhook signing secret",
                old_previous_secret.as_bytes(),
            );
        } else if previous_secret_ref.as_deref() == Some(previous_secret_ref_name.as_str()) {
            let _ = crate::vault::remove_owner_value(&runner.config_dir, &previous_secret_ref_name);
        }
        return rpc_error(id, -32603, &error.to_string(), None);
    }
    drop(_guard);
    if let Some(old_previous_ref) = old_previous_ref
        && previous_secret_ref.as_deref() != Some(old_previous_ref.as_str())
    {
        let _ = crate::vault::remove_owner_value(&runner.config_dir, &old_previous_ref);
    }
    runner.event_changed.notify_waiters();
    match rfc3339(expires_at) {
        Ok(refresh_before) => rpc_result(
            id,
            json!({
                "id":subscription_id,
                "refreshBefore":refresh_before,
                "cursor":initial_cursor,
                "truncated":false
            }),
        ),
        Err(error) => rpc_error(id, -32603, &error.to_string(), None),
    }
}

async fn unsubscribe(runner: &Arc<Runner>, owner_hash: &str, id: Value, params: Value) -> Value {
    let params: UnsubscribeParams = match serde_json::from_value(params) {
        Ok(value) => value,
        Err(error) => return rpc_error(id, -32602, &error.to_string(), None),
    };
    if !supported_name(&params.name) || params.delivery.mode != "webhook" {
        return rpc_error(id, -32602, "invalid event subscription identity", None);
    }
    let callback = match reqwest::Url::parse(&params.delivery.url) {
        Ok(url) => url.to_string(),
        Err(error) => return rpc_error(id, -32602, &error.to_string(), None),
    };
    let subscription_id =
        match subscription_id(owner_hash, &callback, &params.name, &params.arguments) {
            Ok(value) => value,
            Err(error) => return rpc_error(id, -32603, &error.to_string(), None),
        };
    let _guard = runner.event_state_lock.lock().await;
    let mut store = match load(&runner.config_dir) {
        Ok(value) => value,
        Err(error) => return rpc_error(id, -32603, &error.to_string(), None),
    };
    let removed = store
        .subscriptions
        .iter()
        .find(|subscription| {
            subscription.id == subscription_id && subscription.owner_hash == owner_hash
        })
        .cloned();
    store.subscriptions.retain(|subscription| {
        !(subscription.id == subscription_id && subscription.owner_hash == owner_hash)
    });
    if let Err(error) = save(&runner.config_dir, &store) {
        return rpc_error(id, -32603, &error.to_string(), None);
    }
    drop(_guard);
    if let Some(removed) = removed {
        let _ = crate::vault::remove_owner_value(&runner.config_dir, &removed.secret_ref);
        if let Some(previous_secret_ref) = removed.previous_secret_ref {
            let _ = crate::vault::remove_owner_value(&runner.config_dir, &previous_secret_ref);
        }
    }
    runner.event_changed.notify_waiters();
    rpc_result(id, json!({}))
}

pub(crate) async fn handle_json_rpc(
    runner: &Arc<Runner>,
    body: &[u8],
    owner_hash: &str,
    auth_expires: u64,
) -> Value {
    if owner_hash.len() != 64 || !owner_hash.bytes().all(|value| value.is_ascii_hexdigit()) {
        return rpc_error(Value::Null, -32600, "invalid authenticated principal", None);
    }
    let request: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(_) => return rpc_error(Value::Null, -32700, "Parse error", None),
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return rpc_error(id, -32600, "Invalid Request", None);
    }
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    match request.get("method").and_then(Value::as_str) {
        Some("events/subscribe") => subscribe(runner, owner_hash, auth_expires, id, params).await,
        Some("events/unsubscribe") => unsubscribe(runner, owner_hash, id, params).await,
        _ => rpc_error(id, -32601, "Method not found", None),
    }
}

fn event_payload(
    runner: &Runner,
    subscription: &Subscription,
    event: &crate::activity::ActivityEvent,
) -> Result<Vec<u8>> {
    let status = match event.name {
        "operation.completed" => "completed",
        "operation.failed" => "failed",
        _ => bail!("unsupported Activity event"),
    };
    let timestamp = DateTime::<Utc>::from_timestamp_millis(event.timestamp_ms as i64)
        .context("Activity event timestamp is out of range")?
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    serde_json::to_vec(&json!({
        "eventId":event.event_id,
        "name":event.name,
        "timestamp":timestamp,
        "data":{
            "runner":runner.slug,
            "project":subscription.project,
            "operation_ref":event.operation_ref,
            "session_id":event.session_id,
            "activity_sequence":event.event_sequence,
            "tool":event.tool,
            "status":status,
            "result_available":event.result_available,
            "result_via":"manage_execution output"
        },
        "cursor":event.cursor
    }))
    .map_err(Into::into)
}

fn managed_execution_event_id(
    runner: &Runner,
    repository: &Path,
    job: &crate::host_job::Job,
) -> String {
    let mut digest = Sha256::new();
    for part in [
        "managed_execution.finished",
        runner.slug.as_str(),
        repository.to_string_lossy().as_ref(),
        job.job_id.as_str(),
        job.state.as_str(),
        &job.completed_at.unwrap_or_default().to_string(),
        &job.exit_code
            .map_or_else(|| "null".to_string(), |value| value.to_string()),
    ] {
        digest.update(part.as_bytes());
        digest.update([0]);
    }
    format!(
        "evt_{}",
        digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

fn managed_execution_candidate(
    runner: &Runner,
    subscription: &Subscription,
    repository: &Path,
    arguments: &EventArguments,
) -> Result<Option<DeliveryCandidate>> {
    let job_id = managed_job_id(arguments.operation_ref.as_deref())?;
    let Some(status) = crate::host_job::status(&runner.config_dir, repository, job_id)? else {
        bail!("managed execution event job is unavailable");
    };
    let crate::host_job::Status::Complete { job, .. } = status else {
        return Ok(None);
    };
    let completed_at = job
        .completed_at
        .context("managed execution terminal job has no completion timestamp")?;
    let event_id = managed_execution_event_id(runner, repository, &job);
    if subscription.cursor.as_deref() == Some(event_id.as_str()) {
        return Ok(None);
    }
    let timestamp = DateTime::<Utc>::from_timestamp_millis(completed_at as i64)
        .context("managed execution completion timestamp is out of range")?
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let operation_ref = format!("job:{}", job.job_id);
    let body = serde_json::to_vec(&json!({
        "eventId":event_id,
        "name":"managed_execution.finished",
        "timestamp":timestamp,
        "data":{
            "runner":runner.slug,
            "project":subscription.project,
            "operation_ref":operation_ref,
            "job_id":job.job_id,
            "status":job.state,
            "exit_code":job.exit_code,
            "completed_at":completed_at,
            "result_available":true,
            "result_via":"manage_execution output"
        },
        "cursor":event_id
    }))?;
    Ok(Some(DeliveryCandidate {
        event_id: event_id.clone(),
        cursor: event_id,
        body,
    }))
}

async fn wait_for_managed_job_change(runner: Arc<Runner>) -> Result<()> {
    let subscriptions = {
        let _guard = runner.event_state_lock.lock().await;
        load(&runner.config_dir)?.subscriptions
    };
    let mut watchers = tokio::task::JoinSet::new();
    for subscription in subscriptions {
        if !managed_execution_event(&subscription.name) || subscription.expires_at <= now_secs() {
            continue;
        }
        let arguments: EventArguments = serde_json::from_value(subscription.arguments.clone())?;
        let resolved =
            crate::core::resolve_repository(&runner.config_dir, &subscription.project)
                .map_err(|failure| anyhow::anyhow!("event project is unavailable: {failure:?}"))?;
        let job_id = managed_job_id(arguments.operation_ref.as_deref())?;
        let Some(status) =
            crate::host_job::status(&runner.config_dir, &resolved.canonical_repository, job_id)?
        else {
            continue;
        };
        match status {
            crate::host_job::Status::Complete { .. } => {
                // Terminal delivery/retry is owned by process_once and its backoff timer.
                // Waking here would spin while a webhook retry is intentionally delayed.
                continue;
            }
            crate::host_job::Status::Running { job } => {
                let events = crate::host_job::JobEvents::new(
                    &runner.config_dir,
                    &resolved.canonical_repository,
                    job_id,
                    job.pid,
                )?;
                if !matches!(
                    crate::host_job::status(
                        &runner.config_dir,
                        &resolved.canonical_repository,
                        job_id
                    )?,
                    Some(crate::host_job::Status::Running { .. })
                ) {
                    return Ok(());
                }
                watchers.spawn(async move { events.changed().await });
            }
            crate::host_job::Status::Idle => {}
        }
    }
    if watchers.is_empty() {
        std::future::pending::<()>().await;
        unreachable!();
    }
    match watchers.join_next().await {
        Some(Ok(result)) => result,
        Some(Err(error)) => Err(anyhow::anyhow!(
            "managed execution event watcher failed: {error}"
        )),
        None => Ok(()),
    }
}

async fn update_subscription<F>(runner: &Runner, id: &str, update: F) -> Result<()>
where
    F: FnOnce(&mut Subscription),
{
    let _guard = runner.event_state_lock.lock().await;
    let mut store = load(&runner.config_dir)?;
    if let Some(subscription) = store.subscriptions.iter_mut().find(|item| item.id == id) {
        update(subscription);
        save(&runner.config_dir, &store)?;
    }
    Ok(())
}
async fn remove_subscription(runner: &Runner, id: &str) -> Result<()> {
    let _guard = runner.event_state_lock.lock().await;
    let mut store = load(&runner.config_dir)?;
    let removed = store
        .subscriptions
        .iter()
        .find(|item| item.id == id)
        .cloned();
    store.subscriptions.retain(|item| item.id != id);
    save(&runner.config_dir, &store)?;
    drop(_guard);
    if let Some(removed) = removed {
        let _ = crate::vault::remove_owner_value(&runner.config_dir, &removed.secret_ref);
        if let Some(previous_secret_ref) = removed.previous_secret_ref {
            let _ = crate::vault::remove_owner_value(&runner.config_dir, &previous_secret_ref);
        }
    }
    Ok(())
}
fn retry_pending(event_id: &str, current: Option<&Pending>, now_ms: u64) -> Pending {
    let attempts = current
        .map(|pending| pending.attempts)
        .unwrap_or(0)
        .saturating_add(1);
    let next_attempt_at_ms = if attempts >= MAX_ATTEMPTS {
        None
    } else {
        Some(now_ms.saturating_add(RETRY_MS[attempts as usize - 1]))
    };
    Pending {
        event_id: event_id.to_owned(),
        attempts,
        next_attempt_at_ms,
    }
}

async fn process_subscription(
    runner: &Arc<Runner>,
    mut subscription: Subscription,
) -> Result<Option<u64>> {
    let now = now_secs();
    if subscription.expires_at <= now {
        remove_subscription(runner, &subscription.id).await?;
        return Ok(None);
    }
    if subscription
        .previous_secret_until
        .is_some_and(|deadline| deadline <= now)
    {
        if let Some(previous_secret_ref) = subscription.previous_secret_ref.take() {
            let _ = crate::vault::remove_owner_value(&runner.config_dir, &previous_secret_ref);
        }
        subscription.previous_secret_until = None;
        update_subscription(runner, &subscription.id, |item| {
            item.previous_secret_ref = None;
            item.previous_secret_until = None;
        })
        .await?;
    }
    if let Some(pending) = &subscription.pending {
        if pending.next_attempt_at_ms.is_none() {
            return Ok(None);
        }
        let next = pending.next_attempt_at_ms.unwrap();
        if next > now_ms() {
            return Ok(Some(next - now_ms()));
        }
    }
    let resolved = crate::core::resolve_repository(&runner.config_dir, &subscription.project)
        .map_err(|failure| anyhow::anyhow!("event project is unavailable: {failure:?}"))?;
    let arguments: EventArguments = serde_json::from_value(subscription.arguments.clone())?;
    let candidate = if operation_event(&subscription.name) {
        let scan = crate::activity::next_operation_event(
            &runner.config_dir,
            &resolved.canonical_repository,
            subscription.cursor.as_deref(),
            &subscription.name,
            arguments.operation_ref.as_deref(),
        )?;
        match scan.event {
            Some(event) => Some(DeliveryCandidate {
                event_id: event.event_id.clone(),
                cursor: event.cursor.clone(),
                body: event_payload(runner, &subscription, &event)?,
            }),
            None => {
                // The filter is immutable for this subscription. When all unseen indexed
                // events were unrelated, advance the scan high-water so the next wakeup never
                // rescans the same tail. A pending delivery keeps its original replay cursor.
                if subscription.pending.is_none()
                    && scan.high_water.is_some()
                    && scan.high_water != subscription.cursor
                {
                    let high_water = scan.high_water.clone();
                    update_subscription(runner, &subscription.id, |item| {
                        item.cursor = high_water.clone();
                    })
                    .await?;
                }
                None
            }
        }
    } else if managed_execution_event(&subscription.name) {
        managed_execution_candidate(
            runner.as_ref(),
            &subscription,
            &resolved.canonical_repository,
            &arguments,
        )?
    } else {
        None
    };
    let Some(candidate) = candidate else {
        return Ok(None);
    };
    if let Some(pending) = &subscription.pending
        && pending.event_id != candidate.event_id
    {
        update_subscription(runner, &subscription.id, |item| {
            item.last_error = Some("event replay no longer matches pending event".into());
            item.pending = Some(Pending {
                event_id: pending.event_id.clone(),
                attempts: pending.attempts,
                next_attempt_at_ms: None,
            });
        })
        .await?;
        return Ok(None);
    }
    let body = candidate.body;
    if body.len() > MAX_BODY_BYTES {
        update_subscription(runner, &subscription.id, |item| {
            item.cursor = Some(candidate.cursor.clone());
            item.pending = None;
            item.last_error = Some("event exceeded 256 KiB and was not delivered".into());
        })
        .await?;
        return Ok(Some(0));
    }
    let secret = crate::vault::read(&runner.config_dir, &subscription.secret_ref)?;
    let previous_secret = if subscription
        .previous_secret_until
        .is_some_and(|deadline| deadline > now)
    {
        subscription
            .previous_secret_ref
            .as_deref()
            .map(|reference| crate::vault::read(&runner.config_dir, reference))
            .transpose()?
    } else {
        None
    };
    let response = post_signed(
        &subscription.callback_url,
        &secret,
        previous_secret.as_deref(),
        &subscription.id,
        &candidate.event_id,
        &body,
        false,
    )
    .await;
    match response {
        Ok(response) if response.status().is_success() => {
            update_subscription(runner, &subscription.id, |item| {
                item.cursor = Some(candidate.cursor.clone());
                item.pending = None;
                item.last_error = None;
            })
            .await?;
            Ok(Some(0))
        }
        Ok(response) if response.status().as_u16() == 410 => {
            remove_subscription(runner, &subscription.id).await?;
            Ok(None)
        }
        Ok(response) if response.status().as_u16() == 413 => {
            update_subscription(runner, &subscription.id, |item| {
                item.cursor = Some(candidate.cursor.clone());
                item.pending = None;
                item.last_error = Some("callback rejected event with HTTP 413".into());
            })
            .await?;
            Ok(Some(0))
        }
        outcome => {
            let message = match outcome {
                Ok(response) => format!("callback returned HTTP {}", response.status()),
                Err(error) => error.to_string(),
            };
            let pending =
                retry_pending(&candidate.event_id, subscription.pending.as_ref(), now_ms());
            let next = pending.next_attempt_at_ms;
            update_subscription(runner, &subscription.id, |item| {
                item.pending = Some(pending);
                item.last_error = Some(message);
            })
            .await?;
            Ok(next.map(|deadline| deadline.saturating_sub(now_ms())))
        }
    }
}
async fn process_once(runner: &Arc<Runner>) -> Result<(Option<u64>, bool)> {
    let subscriptions = {
        let _guard = runner.event_state_lock.lock().await;
        load(&runner.config_dir)?.subscriptions
    };
    let has_subscriptions = !subscriptions.is_empty();
    let mut next_delay: Option<u64> = None;
    for subscription in subscriptions {
        match process_subscription(runner, subscription).await {
            Ok(Some(delay)) => {
                next_delay = Some(next_delay.map_or(delay, |current| current.min(delay)));
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("MCP Events delivery is degraded: {error:#}");
            }
        }
    }
    Ok((next_delay, has_subscriptions))
}

pub(crate) fn start(runner: Arc<Runner>, cancellation: CancellationToken) {
    tokio::spawn(async move {
        loop {
            let (delay, has_subscriptions) =
                process_once(&runner).await.unwrap_or((Some(60_000), true));
            if !has_subscriptions {
                // With no subscriptions there is nothing to retry or observe. Configuration
                // changes notify event_changed, so idle Events has zero periodic wakeups.
                tokio::select! {
                    _ = cancellation.cancelled() => return,
                    _ = runner.event_changed.notified() => {},
                }
                continue;
            }
            let sleep = Duration::from_millis(delay.unwrap_or(60_000).max(1));
            let managed_change = wait_for_managed_job_change(Arc::clone(&runner));
            tokio::pin!(managed_change);
            tokio::select! {
                _ = cancellation.cancelled() => return,
                _ = runner.event_changed.notified() => {},
                _ = tokio::time::sleep(sleep) => {},
                result = &mut managed_change => {
                    if let Err(error) = result {
                        eprintln!("MCP Events managed-execution watcher is degraded: {error:#}");
                    }
                },
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_subscription_identity_canonicalizes_argument_key_order() {
        let left = json!({"runner":"r","project":"p","operation_ref":"x"});
        let right: Value =
            serde_json::from_str(r#"{"operation_ref":"x","project":"p","runner":"r"}"#).unwrap();
        assert_eq!(
            subscription_id("a", "https://example.com/cb", "operation.completed", &left).unwrap(),
            subscription_id("a", "https://example.com/cb", "operation.completed", &right).unwrap()
        );
    }

    #[test]
    fn standard_webhook_signing_matches_reference_vector_and_secret_bounds() {
        let secret = "whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD";
        validate_secret(secret).unwrap();
        let signature = Webhook::new(secret)
            .unwrap()
            .sign(
                "msg_27UH4WbU6Z5A5EzD8u03UvzRbpk",
                1649367553,
                br#"{"email":"test@example.com","username":"test_user"}"#,
            )
            .unwrap();
        assert_eq!(signature, "v1,tZ1I4/hDygAJgO5TYxiSd6Sd0kDW6hPenDe+bTa3Kkw=");
        let previous = "whsec_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        validate_secret(previous).unwrap();
        let (_, rotated) = signed_request(
            secret,
            Some(previous),
            "evt-rotation",
            br#"{"status":"completed"}"#,
        )
        .unwrap();
        assert_eq!(rotated.split_whitespace().count(), 2);
        assert!(
            rotated
                .split_whitespace()
                .all(|value| value.starts_with("v1,"))
        );
        assert!(validate_secret("whsec_YQ==").is_err());
    }

    #[test]
    fn retry_state_preserves_event_identity_and_uses_bounded_backoff() {
        let first = retry_pending("event-1", None, 10_000);
        assert_eq!(first.event_id, "event-1");
        assert_eq!(first.attempts, 1);
        assert_eq!(first.next_attempt_at_ms, Some(11_000));

        let second = retry_pending("event-1", Some(&first), 20_000);
        assert_eq!(second.event_id, "event-1");
        assert_eq!(second.attempts, 2);
        assert_eq!(second.next_attempt_at_ms, Some(22_000));

        let mut pending = second;
        for attempt in 3..=MAX_ATTEMPTS {
            pending = retry_pending("event-1", Some(&pending), 30_000 + attempt as u64);
        }
        assert_eq!(pending.event_id, "event-1");
        assert_eq!(pending.attempts, MAX_ATTEMPTS);
        assert_eq!(pending.next_attempt_at_ms, None);
    }

    #[test]
    fn subscription_cursor_and_retry_metadata_survive_reload_without_secret_material() {
        let root = std::env::temp_dir().join(format!("developer-events-state-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();

        let store = Store {
            version: STORE_VERSION,
            subscriptions: vec![Subscription {
                id: "sub_fixture".into(),
                owner_hash: "a".repeat(64),
                name: "operation.completed".into(),
                arguments: json!({"runner":"fixture","project":"repo"}),
                project: "repo".into(),
                callback_url: "https://callback.example.test/events".into(),
                secret_ref: "mcp-event-fixture".into(),
                previous_secret_ref: Some("mcp-event-fixture-previous".into()),
                previous_secret_until: Some(1_999_999_000),
                expires_at: 2_000_000_000,
                cursor: Some("cursor-before-event".into()),
                pending: Some(Pending {
                    event_id: "event-stable".into(),
                    attempts: 2,
                    next_attempt_at_ms: Some(123_456),
                }),
                last_error: Some("transient".into()),
            }],
            verifications: vec![Verification {
                owner_hash: "a".repeat(64),
                callback_url: "https://callback.example.test/events".into(),
                verified_until: 1_999_999_500,
            }],
        };
        save(&root, &store).unwrap();
        let raw = fs::read_to_string(state_file(&root)).unwrap();
        assert!(!raw.contains("whsec_"));
        assert!(!raw.contains("owner-secret"));

        let loaded = load(&root).unwrap();
        assert_eq!(loaded.subscriptions.len(), 1);
        let subscription = &loaded.subscriptions[0];
        assert_eq!(subscription.cursor.as_deref(), Some("cursor-before-event"));
        assert_eq!(
            subscription.previous_secret_ref.as_deref(),
            Some("mcp-event-fixture-previous")
        );
        assert_eq!(subscription.previous_secret_until, Some(1_999_999_000));
        assert_eq!(loaded.verifications.len(), 1);
        assert_eq!(loaded.verifications[0].verified_until, 1_999_999_500);
        let pending = subscription.pending.as_ref().unwrap();
        assert_eq!(pending.event_id, "event-stable");
        assert_eq!(pending.attempts, 2);
        assert_eq!(pending.next_attempt_at_ms, Some(123_456));
        fs::remove_dir_all(root).unwrap();
    }

    fn managed_event_fixture() -> (PathBuf, PathBuf, Arc<Runner>) {
        let root =
            std::env::temp_dir().join(format!("developer-managed-events-{}", Uuid::new_v4()));
        let repository = root.join("repository");
        fs::create_dir_all(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        fs::write(
            root.join("install.json"),
            serde_json::to_vec(&json!({
                "slug":"fixture",
                "lease_owner":"fixture-user",
                "listen":"127.0.0.1:57123"
            }))
            .unwrap(),
        )
        .unwrap();
        fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&json!({
                "projects":{
                    "Fixture":{
                        "repository":repository
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();
        let runner = Arc::new(Runner::load(root.clone()).unwrap());
        (root, repository, runner)
    }

    fn managed_subscription(job_id: &str) -> Subscription {
        Subscription {
            id: "sub_managed_fixture".into(),
            owner_hash: "a".repeat(64),
            name: "managed_execution.finished".into(),
            arguments: json!({
                "runner":"fixture",
                "project":"Fixture",
                "operation_ref":format!("job:{job_id}")
            }),
            project: "Fixture".into(),
            callback_url: "https://callback.example.test/events".into(),
            secret_ref: "mcp-event-fixture".into(),
            previous_secret_ref: None,
            previous_secret_until: None,
            expires_at: now_secs().saturating_add(600),
            cursor: None,
            pending: None,
            last_error: None,
        }
    }

    #[tokio::test]
    async fn managed_finished_event_uses_terminal_host_job_truth_and_cursor_deduplicates() {
        let (root, repository, runner) = managed_event_fixture();
        let running = crate::host_job::test_running_job(&root, &repository).unwrap();
        let job_id = running.job_id().to_string();
        let arguments = EventArguments {
            runner: "fixture".into(),
            project: "Fixture".into(),
            operation_ref: Some(format!("job:{job_id}")),
        };
        let mut subscription = managed_subscription(&job_id);
        assert!(
            managed_execution_candidate(runner.as_ref(), &subscription, &repository, &arguments)
                .unwrap()
                .is_none()
        );

        let status = crate::host_job::status(&root, &repository, &job_id)
            .unwrap()
            .unwrap();
        let crate::host_job::Status::Running { job } = status else {
            panic!("fixture job must be running");
        };
        let events = crate::host_job::JobEvents::new(&root, &repository, &job_id, job.pid).unwrap();
        crate::host_job::request_stop(&root, &repository, &job_id)
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), events.process_exited())
            .await
            .expect("managed job process exit must be observable")
            .unwrap();

        let first =
            managed_execution_candidate(runner.as_ref(), &subscription, &repository, &arguments)
                .unwrap()
                .expect("terminal job must project an event");
        let second =
            managed_execution_candidate(runner.as_ref(), &subscription, &repository, &arguments)
                .unwrap()
                .expect("unacknowledged terminal event must be replayable");
        assert_eq!(first.event_id, second.event_id);
        assert_eq!(first.cursor, second.cursor);
        let payload: Value = serde_json::from_slice(&first.body).unwrap();
        assert_eq!(payload["name"], "managed_execution.finished");
        assert_eq!(payload["data"]["operation_ref"], format!("job:{job_id}"));
        assert_eq!(payload["data"]["result_available"], true);
        assert_eq!(payload["data"]["result_via"], "manage_execution output");
        assert!(
            !String::from_utf8(first.body.clone())
                .unwrap()
                .contains("test-running-job"),
            "event payload must not contain the command"
        );

        subscription.cursor = Some(first.cursor);
        assert!(
            managed_execution_candidate(runner.as_ref(), &subscription, &repository, &arguments)
                .unwrap()
                .is_none(),
            "acknowledged cursor must suppress duplicate delivery"
        );

        drop(running);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn managed_subscription_wakes_on_job_event_without_polling() {
        let (root, repository, runner) = managed_event_fixture();
        let running = crate::host_job::test_running_job(&root, &repository).unwrap();
        let job_id = running.job_id().to_string();
        let store = Store {
            version: STORE_VERSION,
            subscriptions: vec![managed_subscription(&job_id)],
            verifications: Vec::new(),
        };
        save(&root, &store).unwrap();

        let observer = wait_for_managed_job_change(Arc::clone(&runner));
        tokio::pin!(observer);
        tokio::task::yield_now().await;
        crate::host_job::request_stop(&root, &repository, &job_id)
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), &mut observer)
            .await
            .expect("event watcher must wake on host job transition")
            .unwrap();

        drop(running);
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn terminal_managed_subscription_does_not_bypass_delivery_retry_timer() {
        let (root, repository, runner) = managed_event_fixture();
        let running = crate::host_job::test_running_job(&root, &repository).unwrap();
        let job_id = running.job_id().to_string();
        let store = Store {
            version: STORE_VERSION,
            subscriptions: vec![managed_subscription(&job_id)],
            verifications: Vec::new(),
        };
        save(&root, &store).unwrap();

        let status = crate::host_job::status(&root, &repository, &job_id)
            .unwrap()
            .unwrap();
        let crate::host_job::Status::Running { job } = status else {
            panic!("fixture job must be running");
        };
        let events = crate::host_job::JobEvents::new(&root, &repository, &job_id, job.pid).unwrap();
        crate::host_job::request_stop(&root, &repository, &job_id)
            .unwrap()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(5), events.process_exited())
            .await
            .expect("managed job process exit must be observable")
            .unwrap();

        let terminal_wait = wait_for_managed_job_change(Arc::clone(&runner));
        assert!(
            tokio::time::timeout(Duration::from_millis(75), terminal_wait)
                .await
                .is_err(),
            "terminal jobs are delivered by process_once/retry timing, not by an immediate watcher wake"
        );

        drop(running);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn callback_ssrf_filter_rejects_private_and_documentation_addresses() {
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "2001:db8::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()), "{ip}");
        }
        assert!(public_ip("8.8.8.8".parse().unwrap()));
        assert!(public_ip("2606:4700:4700::1111".parse().unwrap()));
    }
}
