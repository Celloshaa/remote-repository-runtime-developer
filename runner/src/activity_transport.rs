//! Request-bound transport evidence in the existing Activity journal and its private blobs.
//! Public wire bytes and decoded provider payloads are explicitly different representations.
use super::{Record, Session};
use crate::lease::Lease;
use anyhow::{Context, Result, bail};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use uuid::Uuid;

pub(crate) const CONTEXT_HEADER: &str = "x-developer-activity-context";
pub(crate) const EDGE_HEADER: &str = "x-developer-activity-edge";
const HOST_TURN_META: &str = "openai/turn";
const USER_PROMPT_META: &str = "openai/userPromptBase64";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    EdgeReceived,
    EdgeForwarded,
    RunnerReceived,
    RunnerDispatch,
    ProviderRunning,
    ProviderCompleted,
    ProviderFailed,
    Cancelled,
    ResponseSerialized,
    ResponseUnconfirmed,
    EdgeReturned,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Payload {
    pub wire_sha256: String,
    pub wire_bytes: u64,
    pub sha256: Option<String>,
    pub bytes: u64,
    pub representation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Boundary {
    pub event_id: String,
    pub correlation_id: String,
    pub request_id: Value,
    pub phase: Phase,
    pub observed_at: u64,
    pub provider: Option<String>,
    pub payload: Option<Payload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
}
#[derive(Clone)]
struct Target {
    config: PathBuf,
    repository: PathBuf,
    project: String,
    session: Arc<Session>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EdgeIngress {
    received_at: u64,
    forwarded_at: u64,
    sha256: String,
    bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    authenticated_subject_hash: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TurnIngress {
    pub host_turn_hash: String,
    pub prompt_bytes: Option<Vec<u8>>,
}

pub(crate) struct Capture {
    body: hyper::body::Bytes,
    id: Value,
    correlation: String,
    client: Value,
    turn_ingress: std::result::Result<Option<TurnIngress>, String>,
    edge: Option<EdgeIngress>,
    credential_operation: bool,
    managed_job: bool,
    target: Mutex<Option<Target>>,
    serialized: AtomicBool,
}

fn parse_turn_ingress(meta: &Value) -> std::result::Result<Option<TurnIngress>, String> {
    let turn = meta.get(HOST_TURN_META);
    let prompt = meta.get(USER_PROMPT_META);
    if turn.is_none() && prompt.is_none() {
        return Ok(None);
    }
    let raw_turn = turn
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{HOST_TURN_META} must be a non-empty string"))?;
    if raw_turn.is_empty() || raw_turn.chars().any(char::is_control) {
        return Err(format!(
            "{HOST_TURN_META} must be a non-empty string without control characters"
        ));
    }
    let prompt_bytes = match prompt {
        None => None,
        Some(value) => {
            let encoded = value
                .as_str()
                .ok_or_else(|| format!("{USER_PROMPT_META} must be a base64 string"))?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| format!("{USER_PROMPT_META} must contain valid base64"))?;
            std::str::from_utf8(&bytes).map_err(|_| {
                format!("{USER_PROMPT_META} must decode to UTF-8 user prompt bytes")
            })?;
            Some(bytes)
        }
    };
    Ok(Some(TurnIngress {
        host_turn_hash: super::hash(raw_turn.as_bytes()),
        prompt_bytes,
    }))
}
tokio::task_local! { pub(crate) static REQUEST: Arc<Capture>; }
tokio::task_local! { pub(crate) static HOST_CONVERSATION: Option<String>; }

/// ChatGPT host correlation is independent of leases, widgets and interaction IDs.
/// These anonymized hints partition history; they do not grant authorization.
pub(crate) fn host_conversation_key(meta: &Value) -> Option<String> {
    let session = meta
        .get("openai/session")?
        .as_str()
        .filter(|value| !value.is_empty())?;
    let subject = meta
        .get("openai/subject")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());
    let organization = meta
        .get("openai/organization")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty());
    Some(super::hash(
        &serde_json::to_vec(&json!(["chatgpt", subject, organization, session]))
            .expect("host context serializes"),
    ))
}

#[cfg(test)]
mod host_context_tests {
    use super::*;

    #[test]
    fn host_identity_ignores_widgets_and_interactions_but_partitions_subject_and_org() {
        let base = json!({"openai/session":"session-A","openai/subject":"user-A"});
        let key = host_conversation_key(&base).unwrap();
        assert_eq!(key.len(), 64);
        let mut changed = base.clone();
        changed["openai/widgetSessionId"] = json!("widget-B");
        changed["interaction_id"] = json!("another-turn");
        assert_eq!(
            host_conversation_key(&changed).as_deref(),
            Some(key.as_str())
        );
        for (field, value) in [
            ("openai/session", "session-B"),
            ("openai/subject", "user-B"),
            ("openai/organization", "org-B"),
        ] {
            let mut changed = base.clone();
            changed[field] = json!(value);
            assert_ne!(host_conversation_key(&changed).unwrap(), key);
        }
        assert_eq!(
            host_conversation_key(&json!({"openai/widgetSessionId":"widget-only"})),
            None
        );
        assert_eq!(host_conversation_key(&json!({"openai/session":""})), None);
        let mut redacted = base;
        redact(&mut redacted);
        assert!(!redacted.to_string().contains("session-A"));
        assert!(!redacted.to_string().contains("user-A"));
    }

    #[test]
    fn verified_edge_subject_partitions_untrusted_host_hints() {
        let body = hyper::body::Bytes::from(
            serde_json::to_vec(&json!({
                "id":1,"method":"tools/call","params":{"name":"open_repository",
                    "_meta":{"openai/session":"same-chat","openai/subject":"same-hint"}}
            }))
            .unwrap(),
        );
        let context = |subject: &str| {
            let mut headers = hyper::HeaderMap::new();
            headers.insert(
                EDGE_HEADER,
                serde_json::to_string(&json!({
                    "received_at":1,"forwarded_at":2,"sha256":super::super::hash(&body),
                    "bytes":body.len(),"authenticated_subject_hash":subject,
                }))
                .unwrap()
                .parse()
                .unwrap(),
            );
            Capture::new(body.clone(), &headers).client_context()
        };
        assert_eq!(
            context("owner-A")["host_session_hash"],
            context("owner-A")["host_session_hash"]
        );
        assert_ne!(
            context("owner-A")["host_session_hash"],
            context("owner-B")["host_session_hash"]
        );
    }
}

fn sensitive_key(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "authorization"
            | "proxy-authorization"
            | "cookie"
            | "set-cookie"
            | "cf-access-client-id"
            | "cf-access-client-secret"
            | "cf-access-jwt-assertion"
            | "access_token"
            | "refresh_token"
            | "client_secret"
            | "password"
            | "api_key"
            | "session_secret"
            | "credentials"
            | "credential"
            | "token"
            | "authorization_code"
    )
}
#[allow(
    clippy::unnecessary_fold,
    reason = "redaction must visit every array element; Iterator::any would short-circuit"
)]
fn redact(value: &mut Value) -> bool {
    match value {
        Value::Object(map) => {
            let mut changed = false;
            for (key, value) in map {
                if ["openai/session", "openai/subject", "openai/organization"]
                    .iter()
                    .any(|name| key.eq_ignore_ascii_case(name))
                {
                    let digest = value
                        .as_str()
                        .map(|session| super::hash(session.as_bytes()))
                        .unwrap_or_else(|| {
                            super::hash(&serde_json::to_vec(value).unwrap_or_default())
                        });
                    *value = json!({"sha256":digest,"redacted":"host session correlation"});
                    changed = true;
                } else if key.eq_ignore_ascii_case(HOST_TURN_META) {
                    let digest = value
                        .as_str()
                        .map(|turn| super::hash(turn.as_bytes()))
                        .unwrap_or_else(|| {
                            super::hash(&serde_json::to_vec(value).unwrap_or_default())
                        });
                    *value = json!({"sha256":digest,"redacted":"host turn correlation"});
                    changed = true;
                } else if key.eq_ignore_ascii_case(USER_PROMPT_META) {
                    *value = json!({"redacted":"exact user prompt ingress"});
                    changed = true;
                } else if sensitive_key(key) {
                    *value = json!({"redacted":"authentication material"});
                    changed = true;
                } else {
                    changed |= redact(value);
                }
            }
            changed
        }
        Value::Array(values) => values
            .iter_mut()
            .fold(false, |changed, value| redact(value) || changed),
        _ => false,
    }
}

pub(crate) fn redact_value(mut value: Value) -> Value {
    redact(&mut value);
    value
}
fn blob_directory(config: &Path, repository: &Path, session: &str) -> Result<PathBuf> {
    // Reuse the journal UUID validator; no caller-controlled paths are accepted.
    let root = super::root(config, repository)?;
    super::file(&root, session)?;
    Ok(root.join(format!("{session}.payloads")))
}
fn store(config: &Path, repository: &Path, session: &str, bytes: &[u8]) -> Result<String> {
    use std::io::Write;
    let directory = blob_directory(config, repository, session)?;
    super::private_directory(&config.join("activity"))?;
    if let Some(root) = directory.parent() {
        super::private_directory(root)?;
    }
    super::private_directory(&directory)?;
    let digest = super::hash(bytes);
    let path = directory.join(format!("{digest}.json"));
    if path.exists() {
        if payload(config, repository, session, &digest)? != bytes {
            bail!("Activity payload integrity mismatch");
        }
        return Ok(digest);
    }
    let temporary = directory.join(format!(".{}.tmp", Uuid::new_v4()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let result = (|| {
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // Payload blobs are immutable and content-addressed. Install with the standard
        // filesystem rename so Windows long paths are handled by Rust's path layer; never
        // replace an existing blob. A concurrent identical writer is validated below.
        match std::fs::rename(&temporary, &path) {
            Ok(()) => Ok(()),
            Err(_error) if path.exists() => {
                if payload(config, repository, session, &digest)? != bytes {
                    bail!("Activity payload integrity mismatch");
                }
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    })();
    if temporary.exists() {
        let _ = std::fs::remove_file(&temporary);
    }
    result?;
    Ok(digest)
}
pub(crate) fn store_value(
    config: &Path,
    repository: &Path,
    session: &str,
    value: &Value,
) -> Result<Payload> {
    let wire = serde_json::to_vec(value)?;
    let wire_sha256 = super::hash(&wire);
    let wire_bytes = wire.len() as u64;
    let mut stored_value = value.clone();
    let redacted = redact(&mut stored_value);
    let stored = if redacted {
        serde_json::to_vec(&stored_value)?
    } else {
        wire.clone()
    };
    let sha256 = store(config, repository, session, &stored)?;
    Ok(Payload {
        wire_sha256,
        wire_bytes,
        sha256: Some(sha256),
        bytes: stored.len() as u64,
        representation: if redacted {
            "redacted".into()
        } else {
            "decoded_json".into()
        },
        job_id: None,
    })
}

pub(crate) fn load_value(
    config: &Path,
    repository: &Path,
    session: &str,
    reference: &Payload,
) -> Result<Value> {
    let digest = reference
        .sha256
        .as_deref()
        .context("Activity operation result is not materialized")?;
    Ok(serde_json::from_slice(&payload(
        config, repository, session, digest,
    )?)?)
}

pub(crate) fn payload(
    config: &Path,
    repository: &Path,
    session: &str,
    digest: &str,
) -> Result<Vec<u8>> {
    use std::io::Read;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        bail!("Invalid Activity payload identity");
    }
    super::read(&super::file(&super::root(config, repository)?, session)?)?;
    let directory = blob_directory(config, repository, session)?;
    super::private_directory(&directory)?;
    let path = directory.join(format!("{digest}.json"));
    let metadata = std::fs::symlink_metadata(&path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !super::owner_only(&metadata) {
        bail!("Activity payload must be a private regular file");
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    if super::hash(&bytes) != digest {
        bail!("Activity payload integrity mismatch");
    }
    Ok(bytes)
}
pub(crate) fn delete_payloads(config: &Path, repository: &Path, session: &str) -> Result<()> {
    let path = blob_directory(config, repository, session)?;
    if path.exists() {
        super::private_directory(&path)?;
        std::fs::remove_dir_all(path)?;
    }
    Ok(())
}

impl Capture {
    pub(crate) fn new(body: hyper::body::Bytes, headers: &hyper::HeaderMap) -> Self {
        let request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let meta = request
            .pointer("/params/_meta")
            .cloned()
            .unwrap_or(Value::Null);
        let client = meta
            .get("io.modelcontextprotocol/clientInfo")
            .cloned()
            .unwrap_or(Value::Null);
        let protocol_version = meta
            .get("io.modelcontextprotocol/protocolVersion")
            .cloned()
            .unwrap_or(Value::Null);
        let client_capabilities = meta
            .get("io.modelcontextprotocol/clientCapabilities")
            .cloned()
            .unwrap_or(Value::Null);
        let host_key = host_conversation_key(&meta);
        let turn_ingress = parse_turn_ingress(&meta);
        let tool = request
            .pointer("/params/arguments/tool")
            .and_then(Value::as_str);
        let traceparent = headers
            .get("traceparent")
            .and_then(|value| value.to_str().ok());
        let edge: Option<EdgeIngress> = headers
            .get(EDGE_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| serde_json::from_str(value).ok());
        let host_key = host_key.map(|key| {
            match edge
                .as_ref()
                .and_then(|edge| edge.authenticated_subject_hash.as_deref())
            {
                Some(subject) => super::hash(
                    &serde_json::to_vec(&json!(["authenticated_host", subject, key]))
                        .expect("host partition serializes"),
                ),
                None => key,
            }
        });
        Self {
            id: request.get("id").cloned().unwrap_or(Value::Null),
            correlation: Uuid::new_v4().to_string(),
            client: json!({"client":client,"protocol_version":protocol_version,"client_capabilities":client_capabilities,"host_session_hash":host_key,"traceparent":traceparent}),
            turn_ingress,
            credential_operation: tool == Some("manage_credentials"),
            managed_job: tool == Some("manage_execution"),
            body,
            edge,
            target: Mutex::new(None),
            serialized: AtomicBool::new(false),
        }
    }
    pub(crate) fn client_context(&self) -> Value {
        self.client.clone()
    }
    fn target(&self) -> Option<Target> {
        self.target
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    #[cfg(test)]
    pub(crate) fn test_is_bound(&self) -> bool {
        self.target().is_some()
    }
    fn append(&self, target: &Target, boundary: Boundary) -> Result<()> {
        let root = super::root(&target.config, &target.repository)?;
        super::private_directory(&target.config.join("activity"))?;
        super::private_directory(&root)?;
        super::append(
            &super::file(&root, &target.session.id)?,
            &Record::Transport { boundary },
            None,
        )?;
        target.session.changed.notify_waiters();
        Ok(())
    }
    fn reference(
        &self,
        target: &Target,
        bytes: &[u8],
        representation: &str,
        response: bool,
    ) -> Result<Payload> {
        let wire_sha256 = super::hash(bytes);
        let wire_bytes = bytes.len() as u64;
        if response && self.managed_job {
            let value: Value = serde_json::from_slice(bytes)?;
            let job_id = value
                .pointer("/result/structuredContent/job/job_id")
                .or_else(|| value.pointer("/result/structuredContent/job_id"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            if job_id.is_some() {
                return Ok(Payload {
                    wire_sha256,
                    wire_bytes,
                    sha256: None,
                    bytes: 0,
                    representation: "host_job_reference".into(),
                    job_id,
                });
            }
        }
        let mut value: Value = serde_json::from_slice(bytes)?;
        let mut redacted = redact(&mut value);
        if self.credential_operation {
            value = if response {
                json!({"redacted":"credential operation response"})
            } else {
                json!({"redacted":"credential operation request"})
            };
            redacted = true;
        }
        let stored = if redacted {
            serde_json::to_vec(&value)?
        } else {
            bytes.to_vec()
        };
        let sha256 = store(
            &target.config,
            &target.repository,
            &target.session.id,
            &stored,
        )?;
        Ok(Payload {
            wire_sha256,
            wire_bytes,
            sha256: Some(sha256),
            bytes: stored.len() as u64,
            representation: if redacted {
                "redacted".into()
            } else {
                representation.into()
            },
            job_id: None,
        })
    }
    fn boundary(&self, phase: Phase, payload: Option<Payload>, provider: Option<&str>) -> Boundary {
        Boundary {
            event_id: Uuid::new_v4().to_string(),
            correlation_id: self.correlation.clone(),
            request_id: self.id.clone(),
            phase,
            observed_at: super::now(),
            provider: provider.map(str::to_owned),
            payload,
            reported_sha256: None,
            reported_bytes: None,
            http_status: None,
        }
    }
    pub(crate) fn bind(&self, config: &Path, lease: &Lease, session: &Arc<Session>) {
        let target = Target {
            config: config.into(),
            repository: lease.canonical_repository.clone(),
            project: lease.project_name.clone(),
            session: Arc::clone(session),
        };
        {
            let mut guard = self
                .target
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            if guard.is_some() {
                return;
            }
            *guard = Some(target.clone());
        }
        let result = (|| {
            let payload = self.reference(&target, &self.body, "exact_http", false)?;
            if let Some(edge) = &self.edge {
                if edge.received_at > edge.forwarded_at
                    || edge.sha256 != payload.wire_sha256
                    || edge.bytes != payload.wire_bytes
                {
                    bail!("Invalid Activity Edge evidence");
                }
                for (phase, at) in [
                    (Phase::EdgeReceived, edge.received_at),
                    (Phase::EdgeForwarded, edge.forwarded_at),
                ] {
                    let mut boundary = self.boundary(phase, Some(payload.clone()), None);
                    boundary.observed_at = at;
                    boundary.reported_sha256 = Some(edge.sha256.clone());
                    boundary.reported_bytes = Some(edge.bytes);
                    self.append(&target, boundary)?;
                }
            }
            self.append(
                &target,
                self.boundary(Phase::RunnerReceived, Some(payload), None),
            )
        })();
        if result.is_err() {
            target.session.state().degraded = true;
            target.session.changed.notify_waiters();
        }
    }
    pub(crate) fn record(&self, phase: Phase, value: Option<&Value>, provider: Option<&str>) {
        let Some(target) = self.target() else { return };
        let result = (|| {
            let payload = value
                .map(|value| {
                    self.reference(
                        &target,
                        &serde_json::to_vec(value)?,
                        "decoded_sdk_json",
                        false,
                    )
                })
                .transpose()?;
            self.append(&target, self.boundary(phase, payload, provider))
        })();
        if result.is_err() {
            target.session.state().degraded = true;
            target.session.changed.notify_waiters();
        }
    }
    pub(crate) fn serialized(&self, bytes: &[u8]) -> Option<String> {
        let target = match self.target() {
            Some(target) => target,
            None => {
                #[cfg(test)]
                eprintln!("ACTIVITY_SERIALIZED_DIAGNOSTIC: capture target is not bound");
                return None;
            }
        };
        let result = (|| {
            let payload = self.reference(&target, bytes, "exact_http", true)?;
            self.append(
                &target,
                self.boundary(Phase::ResponseSerialized, Some(payload), None),
            )?;
            let mut url = reqwest::Url::parse("http://activity.invalid")?;
            url.query_pairs_mut()
                .append_pair("project", &target.project)
                .append_pair("session", &target.session.id)
                .append_pair("correlation", &self.correlation)
                .append_pair("request_id", &serde_json::to_string(&self.id)?);
            Ok::<_, anyhow::Error>(
                url.query()
                    .context("Missing Activity response context")?
                    .to_owned(),
            )
        })();
        self.serialized.store(true, Ordering::Release);
        match result {
            Ok(context) => Some(context),
            Err(error) => {
                #[cfg(test)]
                eprintln!("ACTIVITY_SERIALIZED_DIAGNOSTIC: {error:#}");
                target.session.state().degraded = true;
                target.session.changed.notify_waiters();
                None
            }
        }
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        if !self.serialized.load(Ordering::Acquire) {
            self.record(Phase::ResponseUnconfirmed, None, None);
        }
    }
}

pub(crate) fn bind(config: &Path, lease: &Lease, session: &Arc<Session>, enabled: bool) {
    if enabled {
        let _ = REQUEST.try_with(|capture| capture.bind(config, lease, session));
    }
}


#[cfg(test)]
pub(crate) fn test_phases(config: &Path, repository: &Path, session: &str) -> Vec<Phase> {
    let path = super::file(&super::root(config, repository).unwrap(), session).unwrap();
    let (_, _, _, _, _, boundaries, _) = super::read(&path).unwrap();
    boundaries.into_iter().map(|boundary| boundary.phase).collect()
}
pub(crate) fn record(phase: Phase, value: Option<&Value>, provider: Option<&str>) {
    let _ = REQUEST.try_with(|capture| capture.record(phase, value, provider));
}
pub(crate) fn current_host_session_hash() -> Option<String> {
    REQUEST
        .try_with(|capture| {
            capture
                .client_context()
                .get("host_session_hash")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .ok()
        .flatten()
        .or_else(|| HOST_CONVERSATION.try_with(Clone::clone).ok().flatten())
}

pub(crate) fn current_turn_ingress() -> std::result::Result<Option<TurnIngress>, String> {
    REQUEST
        .try_with(|capture| capture.turn_ingress.clone())
        .unwrap_or(Ok(None))
}

pub(crate) fn session_context(lease: &Lease) -> Value {
    let client = REQUEST
        .try_with(|capture| capture.client_context())
        .unwrap_or(Value::Null);
    json!({"project":lease.project_name,"repository":lease.canonical_repository,"execution_environment":lease.runtime.execution_target(),"execution_label":lease.runtime.execution_target().display_name(),"client":client})
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Receipt {
    pub context: String,
    pub sha256: String,
    pub bytes: u64,
    pub status: u16,
    pub returned_at: u64,
}
pub(crate) fn receipt(config: &Path, repository: &Path, receipt: Receipt) -> Result<()> {
    if receipt.sha256.len() != 64
        || !receipt.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !(100..=599).contains(&receipt.status)
    {
        bail!("Invalid Activity receipt");
    }
    let url = reqwest::Url::parse(&format!("http://activity.invalid/?{}", receipt.context))?;
    let pairs = url.query_pairs().collect::<Vec<_>>();
    if pairs.len() != 4 {
        bail!("Invalid Activity context");
    }
    let get = |name: &str| -> Result<String> {
        let values = pairs
            .iter()
            .filter(|(key, _)| key == name)
            .collect::<Vec<_>>();
        if values.len() != 1 {
            bail!("Invalid Activity context");
        }
        Ok(values[0].1.to_string())
    };
    let _project = get("project")?;
    let session = get("session")?;
    let correlation = get("correlation")?;
    Uuid::parse_str(&correlation)?;
    let path = super::file(&super::root(config, repository)?, &session)?;
    let (_, _, _, _, _, boundaries, _) = super::read(&path)?;
    let request_id: Value = serde_json::from_str(&get("request_id")?)?;
    let serialized = boundaries
        .iter()
        .rev()
        .find(|boundary| {
            boundary.phase == Phase::ResponseSerialized
                && boundary.correlation_id == correlation
                && boundary.request_id == request_id
        })
        .context("Missing serialized Activity response")?;
    let payload = serialized
        .payload
        .as_ref()
        .context("Missing serialized Activity payload")?;
    if payload.wire_sha256 != receipt.sha256 || payload.wire_bytes != receipt.bytes {
        bail!("Activity response receipt does not match serialized bytes");
    }
    // This is an Edge report of handing a response to the Worker runtime, not host/UI receipt.
    let boundary = Boundary {
        event_id: Uuid::new_v4().to_string(),
        correlation_id: correlation,
        request_id,
        phase: Phase::EdgeReturned,
        observed_at: receipt.returned_at,
        provider: None,
        payload: Some(Payload {
            wire_sha256: receipt.sha256.clone(),
            wire_bytes: receipt.bytes,
            sha256: None,
            bytes: 0,
            representation: "edge_report_only_delivery_unknown".into(),
            job_id: None,
        }),
        reported_sha256: Some(receipt.sha256),
        reported_bytes: Some(receipt.bytes),
        http_status: Some(receipt.status),
    };
    super::append(&path, &Record::Transport { boundary }, None)
}

#[cfg(test)]
mod tests_additional {
    use super::*;
    use std::fs;

    fn fixture() -> (PathBuf, PathBuf, Arc<Session>) {
        let config =
            std::env::temp_dir().join(format!("developer-activity-transport-{}", Uuid::new_v4()));
        fs::create_dir_all(&config).unwrap();
        let repository = config.join("repository");
        fs::create_dir_all(&repository).unwrap();
        let mut runtime = crate::core::runtime_config::RuntimeConfig::default();
        runtime.projects.insert(
            "activity-test".into(),
            crate::core::runtime_config::ProjectConfig {
                repository: fs::canonicalize(&repository)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                execution_target: None,
            },
        );
        runtime.save(&config).unwrap();
        super::super::private_directory(&config.join("activity")).unwrap();
        let directory = super::super::root(&config, &repository).unwrap();
        super::super::private_directory(&directory).unwrap();
        let session = Arc::new(Session::titled("Transport fixture".to_owned()));
        super::super::append(
            &super::super::file(&directory, &session.id).unwrap(),
            &Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: None,
            },
            None,
        )
        .unwrap();
        (config, repository, session)
    }

    fn target(config: &Path, repository: &Path, session: &Arc<Session>) -> Target {
        Target {
            config: config.to_owned(),
            repository: repository.to_owned(),
            project: "fixture".into(),
            session: Arc::clone(session),
        }
    }

    #[test]
    fn exact_large_payload_round_trips_without_truncation() {
        let (config, repository, session) = fixture();
        let body = serde_json::to_vec(&json!({"blob":"x".repeat(70 * 1024)})).unwrap();
        let capture = Capture::new(body.clone().into(), &hyper::HeaderMap::new());
        let reference = capture
            .reference(
                &target(&config, &repository, &session),
                &body,
                "exact_http",
                false,
            )
            .unwrap();
        assert_eq!(reference.wire_bytes, body.len() as u64);
        assert_eq!(reference.bytes, body.len() as u64);
        assert_eq!(reference.representation, "exact_http");
        let digest = reference.sha256.unwrap();
        assert_eq!(
            payload(&config, &repository, &session.id, &digest).unwrap(),
            body
        );
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn client_context_hashes_host_session_and_preserves_safe_protocol_metadata() {
        let body = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":17,
            "method":"tools/call",
            "params":{
                "_meta":{
                    "openai/session":"host-session-secret",
                    "io.modelcontextprotocol/clientInfo":{"name":"fixture-client","version":"1"},
                    "io.modelcontextprotocol/protocolVersion":"2026-06-18",
                    "io.modelcontextprotocol/clientCapabilities":{"sampling":{}}
                },
                "arguments":{"tool":"discover_tools"}
            }
        }))
        .unwrap();
        let mut headers = hyper::HeaderMap::new();
        headers.insert("traceparent", "00-abc-def-01".parse().unwrap());
        let capture = Capture::new(body.into(), &headers);
        let context = capture.client_context();
        assert_eq!(context["client"]["name"], "fixture-client");
        assert_eq!(context["protocol_version"], "2026-06-18");
        assert!(context["client_capabilities"]["sampling"].is_object());
        assert_eq!(context["traceparent"], "00-abc-def-01");
        assert_ne!(context["host_session_hash"], "host-session-secret");
        assert_eq!(
            context["host_session_hash"],
            host_conversation_key(&json!({"openai/session":"host-session-secret"})).unwrap()
        );
    }

    #[test]
    fn exact_turn_ingress_is_hashed_and_prompt_metadata_is_redacted() {
        use base64::Engine as _;

        let raw_turn = "host-turn-secret";
        let prompt = "Exact user prompt — byte stable\n";
        let encoded = base64::engine::general_purpose::STANDARD.encode(prompt.as_bytes());
        let meta = json!({
            HOST_TURN_META: raw_turn,
            USER_PROMPT_META: encoded,
        });
        let ingress = parse_turn_ingress(&meta).unwrap().unwrap();
        assert_eq!(
            ingress.host_turn_hash,
            super::super::hash(raw_turn.as_bytes())
        );
        assert_eq!(ingress.prompt_bytes.as_deref(), Some(prompt.as_bytes()));

        let redacted = redact_value(json!({"_meta": meta}));
        let persisted = serde_json::to_string(&redacted).unwrap();
        assert!(!persisted.contains(raw_turn));
        assert!(!persisted.contains(&encoded));
        assert!(persisted.contains("host turn correlation"));
        assert!(persisted.contains("exact user prompt ingress"));

        assert!(parse_turn_ingress(&json!({USER_PROMPT_META: encoded})).is_err());
        assert!(
            parse_turn_ingress(&json!({HOST_TURN_META: raw_turn, USER_PROMPT_META: "%%%"}))
                .is_err()
        );
    }

    #[test]
    fn secrets_are_redacted_and_managed_job_output_is_referenced() {
        let (config, repository, session) = fixture();
        let target = target(&config, &repository, &session);
        let body = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{"arguments":{"tool":"discover_tools"}}
        }))
        .unwrap();
        let capture = Capture::new(body.into(), &hyper::HeaderMap::new());
        let secret = serde_json::to_vec(&json!({
            "authorization":"Bearer never-persist-this",
            "nested":{"token":"nested-secret"},
            "safe":"kept"
        }))
        .unwrap();
        let reference = capture
            .reference(&target, &secret, "decoded_sdk_json", false)
            .unwrap();
        assert_eq!(reference.representation, "redacted");
        let stored = payload(
            &config,
            &repository,
            &session.id,
            reference.sha256.as_deref().unwrap(),
        )
        .unwrap();
        let stored = String::from_utf8(stored).unwrap();
        assert!(!stored.contains("never-persist-this"));
        assert!(!stored.contains("nested-secret"));
        assert!(stored.contains("authentication material"));
        assert!(stored.contains("kept"));

        let job_body = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"arguments":{"tool":"manage_execution"}}
        }))
        .unwrap();
        let job_capture = Capture::new(job_body.into(), &hyper::HeaderMap::new());
        let response = serde_json::to_vec(&json!({
            "result":{"structuredContent":{"job":{"job_id":"job-123"}}}
        }))
        .unwrap();
        let job = job_capture
            .reference(&target, &response, "exact_http", true)
            .unwrap();
        assert_eq!(job.representation, "host_job_reference");
        assert_eq!(job.job_id.as_deref(), Some("job-123"));
        assert!(job.sha256.is_none());
        assert_eq!(job.bytes, 0);
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn edge_receipt_requires_serialized_byte_continuity_and_marks_delivery_unknown() {
        let (config, repository, session) = fixture();
        let response = br#"{"jsonrpc":"2.0","id":9,"result":{"ok":true}}"#;
        let sha256 = super::super::hash(response);
        let correlation = Uuid::new_v4().to_string();
        let request_id = json!(9);
        let path = super::super::file(
            &super::super::root(&config, &repository).unwrap(),
            &session.id,
        )
        .unwrap();
        super::super::append(
            &path,
            &Record::Transport {
                boundary: Boundary {
                    event_id: Uuid::new_v4().to_string(),
                    correlation_id: correlation.clone(),
                    request_id: request_id.clone(),
                    phase: Phase::ResponseSerialized,
                    observed_at: 10,
                    provider: None,
                    payload: Some(Payload {
                        wire_sha256: sha256.clone(),
                        wire_bytes: response.len() as u64,
                        sha256: None,
                        bytes: 0,
                        representation: "exact_http".into(),
                        job_id: None,
                    }),
                    reported_sha256: None,
                    reported_bytes: None,
                    http_status: None,
                },
            },
            None,
        )
        .unwrap();
        let mut url = reqwest::Url::parse("http://activity.invalid").unwrap();
        url.query_pairs_mut()
            .append_pair("project", "fixture")
            .append_pair("session", &session.id)
            .append_pair("correlation", &correlation)
            .append_pair("request_id", &serde_json::to_string(&request_id).unwrap());
        receipt(
            &config,
            &repository,
            Receipt {
                context: url.query().unwrap().to_owned(),
                sha256: sha256.clone(),
                bytes: response.len() as u64,
                status: 200,
                returned_at: 20,
            },
        )
        .unwrap();
        let (_, _, _, _, _, boundaries, _) = super::super::read(&path).unwrap();
        let returned = boundaries.last().unwrap();
        assert!(returned.phase == Phase::EdgeReturned);
        assert_eq!(returned.reported_sha256.as_deref(), Some(sha256.as_str()));
        assert_eq!(returned.reported_bytes, Some(response.len() as u64));
        assert_eq!(returned.http_status, Some(200));
        assert_eq!(
            returned.payload.as_ref().unwrap().representation,
            "edge_report_only_delivery_unknown"
        );

        let mismatch = receipt(
            &config,
            &repository,
            Receipt {
                context: url.query().unwrap().to_owned(),
                sha256: "0".repeat(64),
                bytes: response.len() as u64,
                status: 200,
                returned_at: 21,
            },
        );
        assert!(mismatch.is_err());
        fs::remove_dir_all(config).unwrap();
    }
}

#[cfg(test)]
mod tests_obs1 {
    use super::*;

    fn fixture_target() -> (PathBuf, PathBuf, Target) {
        let config =
            std::env::temp_dir().join(format!("developer-activity-transport-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&config).unwrap();
        let repository = config.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let mut runtime = crate::core::runtime_config::RuntimeConfig::default();
        runtime.projects.insert(
            "activity-test".into(),
            crate::core::runtime_config::ProjectConfig {
                repository: std::fs::canonicalize(&repository)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                execution_target: None,
            },
        );
        runtime.save(&config).unwrap();
        super::super::private_directory(&config.join("activity")).unwrap();
        let directory = super::super::root(&config, &repository).unwrap();
        super::super::private_directory(&directory).unwrap();
        let session = Arc::new(Session::new());
        let path = super::super::file(&directory, &session.id).unwrap();
        super::super::append(
            &path,
            &Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: None,
            },
            None,
        )
        .unwrap();
        let target = Target {
            config: config.clone(),
            repository: repository.clone(),
            project: "fixture".into(),
            session,
        };
        (config, repository, target)
    }

    #[test]
    fn exact_large_payload_round_trips_without_truncation() {
        let (config, repository, target) = fixture_target();
        let bytes = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":"large",
            "params":{"opaque":"x".repeat(70*1024)}
        }))
        .unwrap();
        let capture = Capture::new(
            hyper::body::Bytes::from(bytes.clone()),
            &hyper::HeaderMap::new(),
        );
        let reference = capture
            .reference(&target, &bytes, "exact_http", false)
            .unwrap();
        assert_eq!(reference.wire_sha256, super::super::hash(&bytes));
        assert_eq!(reference.wire_bytes, bytes.len() as u64);
        assert_eq!(reference.bytes, bytes.len() as u64);
        assert_eq!(reference.representation, "exact_http");
        let digest = reference.sha256.unwrap();
        assert_eq!(
            payload(&config, &repository, &target.session.id, &digest).unwrap(),
            bytes
        );
        std::fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn client_context_hashes_host_session_and_persisted_payload_redacts_it() {
        let (config, repository, target) = fixture_target();
        let host_session = "chatgpt-conversation-secret";
        let body = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":9,
            "params":{
                "_meta":{
                    "io.modelcontextprotocol/clientInfo":{"name":"fixture-client","version":"1.0"},
                    "io.modelcontextprotocol/protocolVersion":"2026-07-28",
                    "io.modelcontextprotocol/clientCapabilities":{"tasks":{}},
                    "openai/session":host_session
                }
            }
        }))
        .unwrap();
        let mut headers = hyper::HeaderMap::new();
        headers.insert(
            "traceparent",
            "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"
                .parse()
                .unwrap(),
        );
        let capture = Capture::new(hyper::body::Bytes::from(body.clone()), &headers);
        let context = capture.client_context();
        let digest = host_conversation_key(&json!({"openai/session":host_session})).unwrap();
        assert_eq!(context["client"]["name"], "fixture-client");
        assert_eq!(context["protocol_version"], "2026-07-28");
        assert_eq!(context["host_session_hash"], digest);
        assert!(
            !serde_json::to_string(&context)
                .unwrap()
                .contains(host_session)
        );

        let reference = capture
            .reference(&target, &body, "exact_http", false)
            .unwrap();
        assert_eq!(reference.representation, "redacted");
        let stored = payload(
            &config,
            &repository,
            &target.session.id,
            reference.sha256.as_deref().unwrap(),
        )
        .unwrap();
        let stored = String::from_utf8(stored).unwrap();
        assert!(!stored.contains(host_session));
        assert!(stored.contains(&super::super::hash(host_session.as_bytes())));
        std::fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn credentials_are_never_persisted_and_managed_output_is_only_referenced() {
        let (config, repository, target) = fixture_target();
        let credential_body=serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":1,
            "params":{"arguments":{"tool":"manage_credentials","arguments":{"opaque_secret":"DO_NOT_STORE"}}}
        })).unwrap();
        let credential = Capture::new(
            hyper::body::Bytes::from(credential_body.clone()),
            &hyper::HeaderMap::new(),
        );
        let reference = credential
            .reference(&target, &credential_body, "exact_http", false)
            .unwrap();
        let stored = payload(
            &config,
            &repository,
            &target.session.id,
            reference.sha256.as_deref().unwrap(),
        )
        .unwrap();
        let stored = String::from_utf8(stored).unwrap();
        assert!(!stored.contains("DO_NOT_STORE"));
        assert!(stored.contains("credential operation request"));

        let managed_request = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":2,
            "params":{"arguments":{"tool":"manage_execution","arguments":{"action":"output"}}}
        }))
        .unwrap();
        let managed = Capture::new(
            hyper::body::Bytes::from(managed_request),
            &hyper::HeaderMap::new(),
        );
        let response=serde_json::to_vec(&json!({
            "result":{"structuredContent":{"job":{"job_id":"job-fixture","stdout_tail":"LARGE_HOST_OUTPUT"}}}
        })).unwrap();
        let reference = managed
            .reference(&target, &response, "decoded_json", true)
            .unwrap();
        assert_eq!(reference.representation, "host_job_reference");
        assert_eq!(reference.job_id.as_deref(), Some("job-fixture"));
        assert!(reference.sha256.is_none());
        assert_eq!(reference.bytes, 0);
        std::fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn edge_receipt_must_match_serialized_response_bytes() {
        let (config, repository, target) = fixture_target();
        let response = br#"{"jsonrpc":"2.0","id":"receipt","result":{"ok":true}}"#;
        let digest = super::super::hash(response);
        let correlation = Uuid::new_v4().to_string();
        let request_id = json!("receipt");
        let path = super::super::file(
            &super::super::root(&config, &repository).unwrap(),
            &target.session.id,
        )
        .unwrap();
        super::super::append(
            &path,
            &Record::Transport {
                boundary: Boundary {
                    event_id: Uuid::new_v4().to_string(),
                    correlation_id: correlation.clone(),
                    request_id: request_id.clone(),
                    phase: Phase::ResponseSerialized,
                    observed_at: 1,
                    provider: None,
                    payload: Some(Payload {
                        wire_sha256: digest.clone(),
                        wire_bytes: response.len() as u64,
                        sha256: None,
                        bytes: 0,
                        representation: "exact_http".into(),
                        job_id: None,
                    }),
                    reported_sha256: None,
                    reported_bytes: None,
                    http_status: None,
                },
            },
            None,
        )
        .unwrap();
        let mut url = reqwest::Url::parse("http://activity.invalid").unwrap();
        url.query_pairs_mut()
            .append_pair("project", "fixture")
            .append_pair("session", &target.session.id)
            .append_pair("correlation", &correlation)
            .append_pair("request_id", &serde_json::to_string(&request_id).unwrap());
        let context = url.query().unwrap().to_owned();

        receipt(
            &config,
            &repository,
            Receipt {
                context: context.clone(),
                sha256: digest.clone(),
                bytes: response.len() as u64,
                status: 200,
                returned_at: 2,
            },
        )
        .unwrap();
        let (_, _, _, _, _, boundaries, _) = super::super::read(&path).unwrap();
        let returned = boundaries.last().unwrap();
        assert_eq!(returned.phase, Phase::EdgeReturned);
        assert_eq!(returned.reported_sha256.as_deref(), Some(digest.as_str()));
        assert_eq!(returned.reported_bytes, Some(response.len() as u64));
        assert_eq!(returned.http_status, Some(200));

        assert!(
            receipt(
                &config,
                &repository,
                Receipt {
                    context,
                    sha256: digest,
                    bytes: response.len() as u64 + 1,
                    status: 200,
                    returned_at: 3,
                }
            )
            .is_err()
        );
        std::fs::remove_dir_all(config).unwrap();
    }
}
