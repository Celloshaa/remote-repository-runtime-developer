//! Owner-only, fail-open Activity journal. Mechanical invocation evidence and sparse authored
//! task checkpoints are separate records. Existing directory events provide resume; there is no
//! polling, queue, database, or second observability authority. Full-fidelity transport payloads
//! live only in private Activity blobs and are referenced by digest from the journal.
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::contract::InvokeInput;
use crate::host_job::DirectoryEvents;
use crate::lease::{Lease, LeaseMap};

#[path = "activity_transport.rs"]
pub(crate) mod transport;

const SETTINGS_FILE: &str = "activity-settings.json";

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    pub enabled: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self { enabled: true }
    }
}

pub(crate) fn load_settings(config: &Path) -> Result<Settings> {
    match fs::read(config.join(SETTINGS_FILE)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).context("Invalid Activity settings")?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn save_settings(config: &Path, settings: Settings) -> Result<()> {
    fs::create_dir_all(config)?;
    let temporary = config.join(format!(".activity-settings-{}.tmp", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(&serde_json::to_vec_pretty(&settings)?)?;
    file.sync_all()?;
    fs::rename(&temporary, config.join(SETTINGS_FILE))?;
    #[cfg(unix)]
    fs::File::open(config)?.sync_all()?;
    Ok(())
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
fn hash(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn root(config: &Path, repository: &Path) -> Result<PathBuf> {
    let key = crate::workspace::state_key(config, repository)?;
    Ok(config.join("activity").join(key))
}
fn file(root: &Path, session: &str) -> Result<PathBuf> {
    let id = Uuid::parse_str(session).context("Invalid Activity session")?;
    if id.to_string() != session {
        bail!("Invalid Activity session");
    }
    Ok(root.join(format!("{session}.jsonl")))
}
fn owner_only(metadata: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        metadata.permissions().mode() & 0o077 == 0
    }
    #[cfg(windows)]
    {
        // Windows Activity files inherit the ACL of the per-user instance root.
        // Provisioning/ownership of that root belongs to the Windows Agent lifecycle;
        // Activity itself persists only the existing redacted allowlist, never credentials.
        let _ = metadata;
        true
    }
}

fn private_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata)
            if metadata.is_dir() && !metadata.file_type().is_symlink() && owner_only(&metadata) =>
        {
            Ok(())
        }
        Ok(_) => bail!("Activity directory must be private and regular"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            #[cfg(unix)]
            {
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder.create(path)?;
            }
            #[cfg(windows)]
            fs::create_dir(path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

#[derive(Default)]
struct State {
    sequence: u64,
    task: Option<String>,
    degraded: bool,
    running: usize,
    authored_semantic: u64,
}
pub(crate) struct Session {
    pub id: String,
    pub started_at: u64,
    pub title: Option<String>,
    state: Mutex<State>,
    pub changed: Notify,
}
impl Session {
    pub fn new() -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            started_at: now(),
            title: None,
            state: Mutex::new(State::default()),
            changed: Notify::new(),
        }
    }
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn titled(title: String) -> Self {
        Self {
            title: Some(title),
            ..Self::new()
        }
    }

    pub fn is_running(&self) -> bool {
        self.state().running != 0
    }

    pub(crate) fn has_checkpoint(&self) -> bool {
        self.state().authored_semantic != 0
    }

    pub(crate) fn mark_degraded(&self) {
        self.state().degraded = true;
        self.changed.notify_waiters();
    }
}

tokio::task_local! {
    pub(crate) static ACTIVE_SESSION: Arc<Session>;
}

fn current_session(lease: &Lease) -> Arc<Session> {
    ACTIVE_SESSION
        .try_with(Arc::clone)
        .unwrap_or_else(|_| Arc::clone(&lease.activity))
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum JournalKind {
    Finding,
    Decision,
    #[default]
    Milestone,
    Verification,
    Blocker,
    Handoff,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    Running,
    Success,
    Failed,
    Cancelled,
    Unknown,
}
tokio::task_local! {
    // Request lifetime only. The existing journal remains the persisted authority.
    // Scope follows the dispatch future so concurrent MCP requests cannot cross-contaminate.
    pub(crate) static REQUEST_ID: rmcp::model::RequestId;
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Span {
    span_id: String,
    session_id: String,
    trace_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_id: Option<rmcp::model::RequestId>,
    parent_span_id: Option<String>,
    sequence: u64,
    repository: String,
    runner: String,
    /// Opaque non-secret identity; never the bearer lease token.
    lease: String,
    task_id: Option<String>,
    tool: String,
    action: Option<String>,
    summary: String,
    started_at: u64,
    ended_at: Option<u64>,
    status: Status,
    detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plan_progress: Option<Value>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Operation {
    pub operation_ref: String,
    pub session_id: String,
    pub tool: String,
    pub started_at: u64,
    pub updated_at: u64,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<transport::Payload>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Checkpoint {
    checkpoint_id: String,
    session_id: String,
    sequence: u64,
    repository: String,
    runner: String,
    /// Opaque non-secret identity; never the bearer lease token.
    lease: String,
    task_id: Option<String>,
    #[serde(default)]
    kind: JournalKind,
    text: String,
    created_at: u64,
    /// Compression hint only. Current task/runtime truth is always reconstructed mechanically.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    covers_through: Option<u64>,
    /// Revisions of authoritative sources observed when this checkpoint was authored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_revisions: Option<Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
// Records are serialized one at a time, never stored in an enum collection.
// Boxing the normal span would add a heap allocation to every journal event.
#[allow(clippy::large_enum_variant)]
enum Record {
    Session {
        session_id: String,
        started_at: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context: Option<Value>,
    },
    Transport {
        boundary: transport::Boundary,
    },
    Operation {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        event_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        event_sequence: Option<u64>,
        operation: Operation,
    },
    Span {
        event_id: String,
        event_sequence: u64,
        span: Span,
    },
    Checkpoint {
        event_id: String,
        event_sequence: u64,
        checkpoint: Checkpoint,
    },
    End {
        outcome: String,
        ended_at: u64,
    },
}

// Deliberate owner-safe prose, NOT automatic capture of raw input/result payloads.
// Unsafe prose is omitted from Activity without changing called-tool semantics.
// Semantic truth remains model-reported, not certified by this mechanical boundary.
pub(crate) fn safe_checkpoint(text: &str) -> Option<String> {
    let text = text.trim();
    let lower = text.to_lowercase();
    if text.is_empty()
        || [
            "https://",
            "http://",
            "bearer ",
            "authorization:",
            "cookie:",
            "access_token",
            "refresh_token",
            "api_key",
            "password=",
            "password:",
            "password :",
            "api key:",
            "api key :",
            "token:",
            "token :",
            "secret:",
            "secret :",
            "token=",
            "secret=",
            "-----begin",
            "eyj",
            "`",
        ]
        .iter()
        .any(|x| lower.contains(x))
        || lower.split_whitespace().any(|word| {
            let word = word.trim_start_matches(|c: char| !c.is_alphanumeric());
            ["sk-", "ghp_", "github_pat_"]
                .iter()
                .any(|prefix| word.starts_with(prefix))
        })
        || text.chars().any(|c| c.is_control() && c != '\n')
    {
        return None;
    }
    Some(text.to_owned())
}

pub(crate) fn end(config: &Path, lease: &Lease, outcome: Option<&str>) {
    let session = current_session(lease);
    let result = (|| {
        let directory = root(config, &lease.canonical_repository)?;
        private_directory(&config.join("activity"))?;
        private_directory(&directory)?;
        append(
            &file(&directory, &session.id)?,
            &Record::End {
                outcome: outcome.unwrap_or("released_unknown").into(),
                ended_at: now(),
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: Some(transport::session_context(lease)),
            }),
        )
    })();
    if result.is_err() {
        session.state().degraded = true;
    }
    session.changed.notify_waiters();
}

pub(crate) fn begin_session(config: &Path, lease: &Lease, session: &Session) -> Result<()> {
    let directory = root(config, &lease.canonical_repository)?;
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    append(
        &file(&directory, &session.id)?,
        &Record::Session {
            session_id: session.id.clone(),
            started_at: session.started_at,
            title: session.title.clone(),
            context: Some(transport::session_context(lease)),
        },
        None,
    )
}

// Extract only supported action enums; payloads, paths, URLs, commands, headers, results and
// provider error text NEVER enter the journal. Unknown actions are deliberately omitted.
fn action(input: &InvokeInput) -> Option<String> {
    let value = input.arguments.get("action")?.as_str()?;
    let supported: &[&str] = match input.tool.as_str() {
        "manage_execution" => &["run", "status", "wait", "stop", "output"],
        "manage_learning" => &["record-or-update", "forget", "list", "search", "get"],
        "manage_skills" => &[
            "list",
            "preflight",
            "install",
            "update",
            "enable",
            "disable",
            "remove",
            "reinstall",
            "baseline",
        ],
        "manage_credentials" => &["list", "register"],
        _ => &[],
    };
    supported.contains(&value).then(|| value.to_owned())
}
fn summary(tool: &str) -> String {
    match tool {
        "shell" => "اجرای دستور در مخزن",
        "load_skill" => "خواندن راهنمای مهندسی یا مهارت",
        "shrimp__execute_task" => "فعال‌سازی وظیفهٔ مشخص در برنامه",
        "shrimp__verify_task" => "بررسی پذیرش وظیفهٔ برنامه",
        "manage_execution" => "مدیریت اجرای پایدار",
        "manage_learning" => "مدیریت دانش تأییدشده",
        "manage_skills" => "مدیریت مهارت‌های پروژه",
        "verify_engineering" => "بررسی شواهد مهندسی",
        "gitnexus_readiness" => "بررسی آمادگی گراف معماری",
        _ => "فراخوانی ابزار مخزن",
    }
    .to_owned()
}
fn append(path: &Path, record: &Record, header: Option<&Record>) -> Result<()> {
    let mut options = OpenOptions::new();
    options.append(true).read(true).create(true);
    #[cfg(unix)]
    {
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut file = options.open(path)?;
    file.lock()?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || !owner_only(&metadata) {
        bail!("Activity journal must be a private regular file");
    }
    let mut bytes = Vec::new();
    if file.metadata()?.len() == 0
        && let Some(header) = header
    {
        serde_json::to_writer(&mut bytes, header)?;
        bytes.push(b'\n');
    }
    serde_json::to_writer(&mut bytes, record)?;
    bytes.push(b'\n');
    file.write_all(&bytes)?;
    // Close/write event is the live signal. fsync per call is not an owner durability requirement;
    // persisted history survives UI/Runner restarts, not a claimed power-loss transaction guarantee.
    Ok(())
}

fn quarantine_tail(path: &Path, committed_len: usize, tail: &[u8]) -> Result<()> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("Invalid Activity journal path")?;
    let quarantine = path.with_file_name(format!(
        "{file_name}.tail-{committed_len}-{}.quarantine",
        hash(tail)
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    match options.open(&quarantine) {
        Ok(mut file) => {
            let metadata = file.metadata()?;
            if !metadata.is_file() || !owner_only(&metadata) {
                bail!("Activity recovery quarantine must be a private regular file");
            }
            file.write_all(tail)?;
            file.sync_all()?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            let metadata = fs::symlink_metadata(&quarantine)?;
            if !metadata.is_file()
                || metadata.file_type().is_symlink()
                || !owner_only(&metadata)
                || fs::read(&quarantine)? != tail
            {
                bail!("Activity recovery quarantine does not match the incomplete tail");
            }
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn journal_records(path: &Path) -> Result<Option<Vec<Record>>> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Invalid private Activity journal");
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut file = options.open(path)?;
    file.lock()?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || !owner_only(&metadata) {
        bail!("Invalid private Activity journal");
    }

    let mut records = Vec::new();
    let mut committed_len = 0u64;
    let mut incomplete_tail = None;
    {
        let mut reader = BufReader::new(&mut file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let read = reader.read_until(b'\n', &mut line)?;
            if read == 0 {
                break;
            }
            if line.last() != Some(&b'\n') {
                incomplete_tail = Some(line.clone());
                break;
            }
            committed_len = committed_len
                .checked_add(read as u64)
                .context("Activity journal length overflow")?;
            let record = &line[..line.len() - 1];
            if record.is_empty() {
                continue;
            }
            records.push(
                serde_json::from_slice::<Record>(record)
                    .context("Invalid committed Activity journal record")?,
            );
        }
    }

    if let Some(tail) = incomplete_tail {
        let committed =
            usize::try_from(committed_len).context("Activity journal is too large to recover")?;
        quarantine_tail(path, committed, &tail)?;
        if committed_len == 0 {
            drop(file);
            fs::remove_file(path)?;
            return Ok(None);
        }
        file.set_len(committed_len)?;
        file.sync_data()?;
    }

    Ok(Some(records))
}
pub(crate) struct Observation {
    session: Arc<Session>,
    path: PathBuf,
    span: Option<Span>,
    cancellation: CancellationToken,
}
impl Observation {
    pub fn finish(mut self, status: Status) {
        self.complete(status);
    }
    fn complete(&mut self, status: Status) {
        let Some(mut span) = self.span.take() else {
            return;
        };
        span.status = status;
        span.ended_at = (status != Status::Unknown).then(now);
        span.detail=match status {
            Status::Failed => Some("Tool reported failure. Inspect the original tool response for details; payloads are not retained here.".into()),
            Status::Cancelled => Some("The request-owned invocation was cancelled; any independently managed job retains its own lifecycle.".into()),
            Status::Unknown => Some("Invocation observation ended without a confirmed result.".into()),
            _ => None,
        };
        let mut state = self.session.state();
        state.sequence += 1;
        state.running = state.running.saturating_sub(1);
        let record = Record::Span {
            event_id: Uuid::new_v4().to_string(),
            event_sequence: state.sequence,
            span,
        };
        if append(&self.path, &record, None).is_err() {
            state.degraded = true;
        }
        drop(state);
        self.session.changed.notify_waiters();
    }
}
impl Drop for Observation {
    fn drop(&mut self) {
        if self.span.is_none() {
            return;
        }
        // SDK future abandonment is cleanup, not a serialization lock or background writer queue.
        // A runtime shutdown can leave an unfinished record, shown as Unknown on restart.
        let status = if self.cancellation.is_cancelled() {
            Status::Cancelled
        } else {
            Status::Unknown
        };
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let mut abandoned = Self {
                session: Arc::clone(&self.session),
                path: self.path.clone(),
                span: self.span.take(),
                cancellation: self.cancellation.clone(),
            };
            handle.spawn_blocking(move || abandoned.complete(status));
        }
    }
}
// One allowlist shared by live recording and secret-bearing projection acceptance.
#[allow(clippy::too_many_arguments)]
fn projected_span(
    session: &Session,
    repository: &Path,
    runner: &str,
    lease_identity: &str,
    task_id: Option<String>,
    input: &InvokeInput,
    known: bool,
    sequence: u64,
) -> Span {
    let tool = if known {
        input.tool.clone()
    } else {
        "unknown_tool".into()
    };
    let action = if known { action(input) } else { None };
    let summary = match action.as_deref() {
        Some(action) => format!(
            "{} · {}",
            summary(&tool),
            match action {
                "run" => "شروع اجرا",
                "stop" => "توقف اجرا",
                "wait" => "انتظار برای نتیجه",
                "status" => "بررسی وضعیت",
                "output" => "خواندن خروجی",
                "list" => "نمایش فهرست",
                "search" => "جست‌وجو",
                "get" => "خواندن مورد مشخص",
                "record-or-update" => "ثبت یا به‌روزرسانی",
                "forget" => "حذف مورد مشخص",
                "register" => "ثبت مرجع",
                "enable" => "فعال‌سازی",
                "disable" => "غیرفعال‌سازی",
                _ => "بررسی درخواست",
            }
        ),
        None => summary(&tool),
    };
    Span {
        span_id: Uuid::new_v4().to_string(),
        session_id: session.id.clone(),
        trace_id: session.id.clone(),
        request_id: REQUEST_ID.try_with(Clone::clone).ok(),
        parent_span_id: None,
        sequence,
        repository: repository.to_string_lossy().into_owned(),
        runner: runner.into(),
        lease: hash(lease_identity.as_bytes()),
        task_id,
        summary,
        tool,
        action,
        started_at: now(),
        ended_at: None,
        status: Status::Running,
        detail: None,
        plan_progress: None,
    }
}

pub(crate) fn start(
    config: &Path,
    runner: &str,
    lease: &Arc<Lease>,
    input: &InvokeInput,
    cancellation: &CancellationToken,
) -> Option<Observation> {
    let session = current_session(lease);
    let mut state = session.state();
    // One Shrimp read supplies exact-task validation and a compact historical progress snapshot.
    let progress =
        crate::plan::activity_progress(config, &lease.project_name, state.task.as_deref()).ok();
    if state.task.is_some()
        && progress
            .as_ref()
            .is_none_or(|p| p["task"]["status"] != "in_progress")
    {
        state.task = None;
    }
    state.sequence += 1;
    let known = lease.runtime.contains(&input.tool);
    let mut span = projected_span(
        &session,
        &lease.canonical_repository,
        runner,
        &lease.token(),
        state.task.clone(),
        input,
        known,
        state.sequence,
    );
    span.plan_progress = progress.map(|mut p| {
        if span.task_id.is_none() {
            p["task"] = Value::Null;
        }
        p
    });
    let result = (|| {
        let directory = root(config, &lease.canonical_repository)?;
        private_directory(&config.join("activity"))?;
        private_directory(&directory)?;
        let path = file(&directory, &session.id)?;
        append(
            &path,
            &Record::Span {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: state.sequence,
                span: span.clone(),
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: Some(transport::session_context(lease)),
            }),
        )?;
        Ok::<_, anyhow::Error>(path)
    })();
    let observation = match result {
        Ok(path) => {
            state.running += 1;
            Some(Observation {
                session: Arc::clone(&session),
                path,
                span: Some(span),
                cancellation: cancellation.clone(),
            })
        }
        Err(_) => {
            state.degraded = true;
            None
        }
    };
    drop(state);
    session.changed.notify_waiters();
    observation
}

pub(crate) fn record_checkpoint(
    config: &Path,
    runner: &str,
    lease: &Lease,
    kind: JournalKind,
    text: &str,
) -> Result<()> {
    if text.chars().count() > 480 {
        bail!("progress text must be at most 480 characters");
    }
    let text = safe_checkpoint(text).context(
        "progress text must be non-empty owner-safe prose without URLs, credentials, secrets, raw commands, or code",
    )?;
    let session = current_session(lease);
    let plan_revision = crate::plan::snapshot(config, &lease.project_name, None)
        .ok()
        .and_then(|value| value["revision"].as_str().map(str::to_owned));
    let mut state = session.state();
    let progress =
        crate::plan::activity_progress(config, &lease.project_name, state.task.as_deref()).ok();
    if state.task.is_some()
        && progress
            .as_ref()
            .is_none_or(|p| p["task"]["status"] != "in_progress")
    {
        state.task = None;
    }
    state.sequence += 1;
    let checkpoint = Checkpoint {
        checkpoint_id: Uuid::new_v4().to_string(),
        session_id: session.id.clone(),
        sequence: state.sequence,
        repository: lease.canonical_repository.to_string_lossy().into_owned(),
        runner: runner.to_owned(),
        lease: hash(lease.token().as_bytes()),
        task_id: state.task.clone(),
        kind,
        text,
        created_at: now(),
        covers_through: Some(state.sequence),
        source_revisions: Some(json!({
            "plan": plan_revision,
            "activity_sequence": state.sequence,
        })),
    };
    let directory = root(config, &lease.canonical_repository)?;
    let result = (|| {
        private_directory(&config.join("activity"))?;
        private_directory(&directory)?;
        append(
            &file(&directory, &session.id)?,
            &Record::Checkpoint {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: state.sequence,
                checkpoint,
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: Some(transport::session_context(lease)),
            }),
        )
    })();
    if result.is_err() {
        state.degraded = true;
    } else {
        state.authored_semantic += 1;
    }
    drop(state);
    session.changed.notify_waiters();
    result
}

pub(crate) fn reconcile_task(config: &Path, lease: &Lease, input: &InvokeInput) {
    if input.tool != "shrimp__execute_task" {
        return;
    }
    let Some(id) = input.arguments.get("taskId").and_then(Value::as_str) else {
        return;
    };
    if Uuid::parse_str(id).is_err() {
        return;
    }
    if crate::plan::task_status(config, &lease.project_name, id)
        .ok()
        .flatten()
        .as_deref()
        == Some("in_progress")
    {
        current_session(lease).state().task = Some(id.to_owned());
    }
}

type JournalReplay = (
    String,
    u64,
    Vec<Span>,
    Vec<Checkpoint>,
    Option<Value>,
    Vec<transport::Boundary>,
    Vec<Operation>,
);

fn replay_records(records: Vec<Record>) -> Result<JournalReplay> {
    let mut boundaries = Vec::new();
    let mut session = None;
    let mut spans = BTreeMap::new();
    let mut operations = BTreeMap::new();
    let mut checkpoints = Vec::new();
    let mut ending = None;
    for record in records {
        match record {
            Record::Session {
                session_id,
                started_at,
                ..
            } => {
                session = Some((session_id, started_at));
            }
            Record::Transport { boundary } => boundaries.push(boundary),
            Record::Operation { operation, .. } => {
                operations.insert(operation.operation_ref.clone(), operation);
            }
            Record::Span { span, .. } => {
                spans.insert(span.span_id.clone(), span);
            }
            Record::Checkpoint { checkpoint, .. } => checkpoints.push(checkpoint),
            Record::End { outcome, ended_at } => {
                ending = Some(json!({"outcome":outcome,"ended_at":ended_at}))
            }
        }
    }
    let (id, started) = session.context("Missing Activity session header")?;
    let mut spans = spans.into_values().collect::<Vec<_>>();
    spans.sort_by_key(|s| s.sequence);
    checkpoints.sort_by_key(|checkpoint| checkpoint.sequence);
    let mut operations = operations.into_values().collect::<Vec<_>>();
    operations.sort_by_key(|operation| operation.started_at);
    Ok((
        id,
        started,
        spans,
        checkpoints,
        ending,
        boundaries,
        operations,
    ))
}

fn read_optional(path: &Path) -> Result<Option<JournalReplay>> {
    journal_records(path)?.map(replay_records).transpose()
}

fn read(path: &Path) -> Result<JournalReplay> {
    read_optional(path)?.context("Activity journal has no committed records")
}
fn operation_identity(operation_ref: &str) -> Result<(String, String)> {
    let mut parts = operation_ref.split(':');
    if parts.next() != Some("call") {
        bail!("Invalid deferred operation reference");
    }
    let session = parts
        .next()
        .context("Invalid deferred operation reference")?
        .to_owned();
    let operation = parts
        .next()
        .context("Invalid deferred operation reference")?
        .to_owned();
    if parts.next().is_some() {
        bail!("Invalid deferred operation reference");
    }
    let session_id = Uuid::parse_str(&session).context("Invalid deferred operation session")?;
    let operation_id =
        Uuid::parse_str(&operation).context("Invalid deferred operation identity")?;
    if session_id.to_string() != session || operation_id.to_string() != operation {
        bail!("Invalid deferred operation reference");
    }
    Ok((session, operation))
}

pub(crate) fn new_operation_ref(session: &Session) -> String {
    format!("call:{}:{}", session.id, Uuid::new_v4())
}

pub(crate) fn start_operation(
    config: &Path,
    lease: &Lease,
    session: &Arc<Session>,
    operation_ref: &str,
    tool: &str,
) -> Result<Operation> {
    let (session_id, _) = operation_identity(operation_ref)?;
    if session_id != session.id {
        bail!("Deferred operation does not belong to the active semantic session");
    }
    let started_at = now();
    let operation = Operation {
        operation_ref: operation_ref.to_owned(),
        session_id,
        tool: tool.to_owned(),
        started_at,
        updated_at: started_at,
        status: Status::Running,
        result: None,
    };
    append(
        &file(&root(config, &lease.canonical_repository)?, &session.id)?,
        &Record::Operation {
            event_id: None,
            event_sequence: None,
            operation: operation.clone(),
        },
        None,
    )?;
    session.changed.notify_waiters();
    Ok(operation)
}

#[allow(
    clippy::too_many_arguments,
    reason = "Activity operation record is written from explicit authority fields"
)]
pub(crate) fn finish_operation(
    config: &Path,
    lease: &Lease,
    session: &Arc<Session>,
    operation_ref: &str,
    tool: &str,
    started_at: u64,
    status: Status,
    result: Option<&Value>,
) -> Result<Operation> {
    let (session_id, _) = operation_identity(operation_ref)?;
    if session_id != session.id || status == Status::Running {
        bail!("Invalid deferred operation completion");
    }
    let result = result
        .map(|value| {
            transport::store_value(config, &lease.canonical_repository, &session.id, value)
        })
        .transpose()?;
    let operation = Operation {
        operation_ref: operation_ref.to_owned(),
        session_id,
        tool: tool.to_owned(),
        started_at,
        updated_at: now(),
        status,
        result,
    };
    let (event_id, event_sequence) = if matches!(status, Status::Success | Status::Failed) {
        let mut state = session.state();
        state.sequence += 1;
        (Some(Uuid::new_v4().to_string()), Some(state.sequence))
    } else {
        (None, None)
    };
    append(
        &file(&root(config, &lease.canonical_repository)?, &session.id)?,
        &Record::Operation {
            event_id,
            event_sequence,
            operation: operation.clone(),
        },
        None,
    )?;
    session.changed.notify_waiters();
    Ok(operation)
}

pub(crate) fn operation(
    config: &Path,
    repository: &Path,
    operation_ref: &str,
) -> Result<Option<Operation>> {
    let (session, _) = operation_identity(operation_ref)?;
    let path = file(&root(config, repository)?, &session)?;
    if !path.is_file() {
        return Ok(None);
    }
    let (_, _, _, _, _, _, operations) = read(&path)?;
    Ok(operations
        .into_iter()
        .find(|operation| operation.operation_ref == operation_ref))
}

pub(crate) fn operation_result(
    config: &Path,
    repository: &Path,
    operation: &Operation,
) -> Result<Option<Value>> {
    operation
        .result
        .as_ref()
        .map(|reference| {
            transport::load_value(config, repository, &operation.session_id, reference)
        })
        .transpose()
}

pub(crate) fn mark_operation_unknown(
    config: &Path,
    repository: &Path,
    operation_ref: &str,
) -> Result<Option<Operation>> {
    let Some(mut operation) = operation(config, repository, operation_ref)? else {
        return Ok(None);
    };
    if operation.status != Status::Running {
        return Ok(Some(operation));
    }
    operation.status = Status::Unknown;
    operation.updated_at = now();
    append(
        &file(&root(config, repository)?, &operation.session_id)?,
        &Record::Operation {
            event_id: None,
            event_sequence: None,
            operation: operation.clone(),
        },
        None,
    )?;
    Ok(Some(operation))
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
struct EventCursor {
    updated_at: u64,
    session_id: String,
    event_sequence: u64,
    event_id: String,
}

#[derive(Clone)]
pub(crate) struct ActivityEvent {
    pub event_id: String,
    pub name: &'static str,
    pub timestamp_ms: u64,
    pub cursor: String,
    pub operation_ref: String,
    pub session_id: String,
    pub event_sequence: u64,
    pub tool: String,
    pub result_available: bool,
}

fn encode_event_cursor(cursor: &EventCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

fn decode_event_cursor(value: &str) -> Result<EventCursor> {
    if value.is_empty() || value.len() > 4096 || !value.len().is_multiple_of(2) {
        bail!("Invalid Activity event cursor");
    }
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for index in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[index..index + 2])?;
        decoded.push(u8::from_str_radix(pair, 16).context("Invalid Activity event cursor")?);
    }
    serde_json::from_slice(&decoded).context("Invalid Activity event cursor")
}

fn event_name(status: Status) -> Option<&'static str> {
    match status {
        Status::Success => Some("operation.completed"),
        Status::Failed => Some("operation.failed"),
        _ => None,
    }
}

pub(crate) fn operation_events(
    config: &Path,
    repository: &Path,
    cursor: Option<&str>,
    name: &str,
    operation_ref: Option<&str>,
) -> Result<Vec<ActivityEvent>> {
    let after = cursor.map(decode_event_cursor).transpose()?;
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(Vec::new());
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;

    let mut events = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            != Some("jsonl")
        {
            continue;
        }
        let Some(records) = journal_records(&entry.path())? else {
            continue;
        };
        for record in records {
            let Record::Operation {
                event_id: Some(event_id),
                event_sequence: Some(event_sequence),
                operation,
            } = record
            else {
                continue;
            };
            let Some(event_name) = event_name(operation.status) else {
                continue;
            };
            if event_name != name
                || operation_ref.is_some_and(|expected| expected != operation.operation_ref)
            {
                continue;
            }
            let key = EventCursor {
                updated_at: operation.updated_at,
                session_id: operation.session_id.clone(),
                event_sequence,
                event_id: event_id.clone(),
            };
            if after.as_ref().is_some_and(|cursor| key <= *cursor) {
                continue;
            }
            events.push((
                key,
                ActivityEvent {
                    event_id,
                    name: event_name,
                    timestamp_ms: operation.updated_at,
                    cursor: String::new(),
                    operation_ref: operation.operation_ref,
                    session_id: operation.session_id,
                    event_sequence,
                    tool: operation.tool,
                    result_available: operation.result.is_some(),
                },
            ));
        }
    }
    events.sort_by(|(left, _), (right, _)| left.cmp(right));
    events
        .into_iter()
        .map(|(cursor, mut event)| {
            event.cursor = encode_event_cursor(&cursor)?;
            Ok(event)
        })
        .collect()
}

pub(crate) fn latest_operation_event_cursor(
    config: &Path,
    repository: &Path,
    name: &str,
    operation_ref: Option<&str>,
) -> Result<Option<String>> {
    Ok(
        operation_events(config, repository, None, name, operation_ref)?
            .into_iter()
            .last()
            .map(|event| event.cursor),
    )
}

#[derive(Clone, Serialize, Deserialize)]
struct ContinuityBound {
    session_id: String,
    max_sequence: u64,
}

#[derive(Clone, Serialize, Deserialize)]
struct ContinuityCursor {
    version: u8,
    workspace: String,
    bootstrap_revision: String,
    bounds: Vec<ContinuityBound>,
    total: usize,
    offset: usize,
}

pub(crate) struct ContinuityMaterial {
    pub history_revision: String,
    pub checkpoint_state: &'static str,
    pub checkpoint_preview: Vec<Value>,
    pub checkpoint_total: usize,
    pub operations: Vec<Value>,
    bounds: Vec<ContinuityBound>,
}

fn checkpoint_value(checkpoint: &Checkpoint) -> Value {
    let mut value = json!({
        "checkpoint_id": checkpoint.checkpoint_id,
        "session_id": checkpoint.session_id,
        "sequence": checkpoint.sequence,
        "text": checkpoint.text,
        "kind": checkpoint.kind,
        "created_at": checkpoint.created_at,
    });
    if let Some(task_id) = &checkpoint.task_id {
        value["task_id"] = Value::String(task_id.clone());
    }
    if let Some(covers_through) = checkpoint.covers_through {
        value["covers_through"] = json!(covers_through);
    }
    if let Some(source_revisions) = &checkpoint.source_revisions {
        value["source_revisions"] = source_revisions.clone();
    }
    value
}

#[allow(
    clippy::type_complexity,
    reason = "private journal tuple mirrors the persisted Activity record parts"
)]
fn continuity_journals(
    config: &Path,
    repository: &Path,
) -> Result<Vec<(String, u64, u64, Vec<Checkpoint>, Vec<Operation>)>> {
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(Vec::new());
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    let mut journals = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            != Some("jsonl")
        {
            continue;
        }
        match read_optional(&entry.path()) {
            Ok(Some((session_id, started_at, spans, checkpoints, _, _, operations))) => {
                if file(&directory, &session_id)? != entry.path() {
                    bail!("Activity journal path does not match its session identity");
                }
                let max_observed_sequence = spans
                    .iter()
                    .map(|span| span.sequence)
                    .chain(checkpoints.iter().map(|checkpoint| checkpoint.sequence))
                    .max()
                    .unwrap_or(0);
                journals.push((
                    session_id,
                    started_at,
                    max_observed_sequence,
                    checkpoints,
                    operations,
                ));
            }
            Ok(None) => continue,
            Err(error) => {
                return Err(error).context("Activity continuity requires valid private journals");
            }
        }
    }
    journals.sort_by_key(|(_, started_at, _, _, _)| std::cmp::Reverse(*started_at));
    Ok(journals)
}

pub(crate) fn prior_host_session(
    config: &Path,
    repository: &Path,
    host_session_hash: &str,
) -> Result<bool> {
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(false);
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            != Some("jsonl")
        {
            continue;
        }
        let Some(records) = journal_records(&entry.path())? else {
            continue;
        };
        let context = match records.into_iter().next() {
            Some(Record::Session {
                session_id,
                context,
                ..
            }) if file(&directory, &session_id)? == entry.path() => context,
            _ => bail!("Invalid Activity header"),
        };
        if context
            .as_ref()
            .and_then(|value| value.pointer("/client/host_session_hash"))
            .and_then(Value::as_str)
            == Some(host_session_hash)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn should_suppress_bootstrap(
    config: &Path,
    repository: &Path,
    host_session_hash: Option<&str>,
) -> Result<bool> {
    host_session_hash
        .map(|hash| prior_host_session(config, repository, hash))
        .transpose()
        .map(|value| value.unwrap_or(false))
}

fn classify_checkpoint(latest: Option<(&Checkpoint, u64)>, plan_revision: &str) -> &'static str {
    let Some((checkpoint, max_observed_sequence)) = latest else {
        return "missing";
    };
    let plan_matches = checkpoint
        .source_revisions
        .as_ref()
        .and_then(|value| value["plan"].as_str())
        == Some(plan_revision);
    let covers_current = checkpoint
        .covers_through
        .is_some_and(|covers| covers >= max_observed_sequence);
    if plan_matches && covers_current {
        "fresh"
    } else {
        "stale"
    }
}

pub(crate) fn continuity_material(
    config: &Path,
    lease: &Lease,
    plan_revision: &str,
) -> Result<ContinuityMaterial> {
    let mut journals = continuity_journals(config, &lease.canonical_repository)?;

    // Reconcile child operations that survived only as persisted running records. A missing
    // active future is explicit interruption/unknown; it is never replayed.
    let stale_running = journals
        .iter()
        .flat_map(|(_, _, _, _, operations)| operations.iter())
        .filter(|operation| {
            operation.status == Status::Running
                && lease.active_operation(&operation.operation_ref).is_none()
        })
        .map(|operation| operation.operation_ref.clone())
        .collect::<Vec<_>>();
    for operation_ref in stale_running {
        let _ = mark_operation_unknown(config, &lease.canonical_repository, &operation_ref)?;
    }
    if journals.iter().any(|(_, _, _, _, operations)| {
        operations.iter().any(|operation| {
            operation.status == Status::Running
                && lease.active_operation(&operation.operation_ref).is_none()
        })
    }) {
        journals = continuity_journals(config, &lease.canonical_repository)?;
    }

    let mut checkpoints = Vec::new();
    let mut bounds = Vec::new();
    let mut operations = Vec::new();
    let mut latest_checkpoint: Option<(Checkpoint, u64)> = None;

    for (session_id, _, max_observed_sequence, session_checkpoints, session_operations) in journals
    {
        if let Some(max_sequence) = session_checkpoints
            .iter()
            .map(|checkpoint| checkpoint.sequence)
            .max()
        {
            bounds.push(ContinuityBound {
                session_id: session_id.clone(),
                max_sequence,
            });
        }
        for checkpoint in session_checkpoints {
            let replace_latest = latest_checkpoint.as_ref().is_none_or(|(current, _)| {
                (
                    checkpoint.created_at,
                    checkpoint.sequence,
                    checkpoint.session_id.as_str(),
                ) > (
                    current.created_at,
                    current.sequence,
                    current.session_id.as_str(),
                )
            });
            if replace_latest {
                latest_checkpoint = Some((checkpoint.clone(), max_observed_sequence));
            }
            checkpoints.push(checkpoint);
        }
        for operation in session_operations {
            operations.push(json!({
                "operation_ref": operation.operation_ref,
                "tool": operation.tool,
                "status": operation.status,
                "started_at": operation.started_at,
                "updated_at": operation.updated_at,
                "result_available": operation.result.is_some(),
                "result_via": operation.result.as_ref().map(|_| "manage_operation output"),
            }));
        }
    }

    checkpoints.sort_by(|left, right| {
        (right.created_at, right.session_id.as_str(), right.sequence).cmp(&(
            left.created_at,
            left.session_id.as_str(),
            left.sequence,
        ))
    });
    operations
        .sort_by_key(|value| std::cmp::Reverse(value["updated_at"].as_u64().unwrap_or_default()));

    let checkpoint_state = classify_checkpoint(
        latest_checkpoint
            .as_ref()
            .map(|(checkpoint, max_observed_sequence)| (checkpoint, *max_observed_sequence)),
        plan_revision,
    );

    let checkpoint_values = checkpoints.iter().map(checkpoint_value).collect::<Vec<_>>();
    let history_revision = hash(&serde_json::to_vec(&json!({
        "bounds": bounds,
        "checkpoints": checkpoint_values,
        "operations": operations,
    }))?);
    let mut continuity_operations = operations
        .iter()
        .filter(|operation| matches!(operation["status"].as_str(), Some("running" | "unknown")))
        .cloned()
        .collect::<Vec<_>>();
    continuity_operations.extend(
        operations
            .iter()
            .filter(|operation| {
                !matches!(operation["status"].as_str(), Some("running" | "unknown"))
            })
            .take(8)
            .cloned(),
    );

    Ok(ContinuityMaterial {
        history_revision,
        checkpoint_state,
        checkpoint_preview: checkpoint_values.into_iter().take(4).collect(),
        checkpoint_total: checkpoints.len(),
        operations: continuity_operations,
        bounds,
    })
}

pub(crate) fn revision(value: &Value) -> Result<String> {
    Ok(hash(&serde_json::to_vec(value)?))
}

fn encode_cursor(cursor: &ContinuityCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

#[derive(Debug)]
struct ContinuityInputError(String);

impl std::fmt::Display for ContinuityInputError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ContinuityInputError {}

fn continuity_input_error(message: &str) -> anyhow::Error {
    anyhow::Error::new(ContinuityInputError(message.to_owned()))
}

pub(crate) fn is_continuity_input_error(error: &anyhow::Error) -> bool {
    error.downcast_ref::<ContinuityInputError>().is_some()
}

fn decode_cursor(value: &str) -> Result<ContinuityCursor> {
    if value.is_empty() || value.len() > 65_536 || !value.len().is_multiple_of(2) {
        return Err(continuity_input_error("Invalid continuity cursor"));
    }
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for index in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[index..index + 2])
            .map_err(|_| continuity_input_error("Invalid continuity cursor"))?;
        decoded.push(
            u8::from_str_radix(pair, 16)
                .map_err(|_| continuity_input_error("Invalid continuity cursor"))?,
        );
    }
    let cursor: ContinuityCursor = serde_json::from_slice(&decoded)
        .map_err(|_| continuity_input_error("Invalid continuity cursor"))?;
    if cursor.version != 1
        || cursor.bootstrap_revision.len() != 64
        || !cursor
            .bootstrap_revision
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(continuity_input_error("Invalid continuity cursor"));
    }
    let mut sessions = std::collections::HashSet::new();
    for bound in &cursor.bounds {
        let session = Uuid::parse_str(&bound.session_id)
            .map_err(|_| continuity_input_error("Invalid continuity cursor"))?;
        if session.to_string() != bound.session_id || !sessions.insert(bound.session_id.clone()) {
            return Err(continuity_input_error("Invalid continuity cursor"));
        }
    }
    Ok(cursor)
}

pub(crate) fn continuity_cursor(
    config: &Path,
    repository: &Path,
    bootstrap_revision: &str,
    material: &ContinuityMaterial,
    offset: usize,
) -> Result<Option<String>> {
    if offset >= material.checkpoint_total {
        return Ok(None);
    }
    encode_cursor(&ContinuityCursor {
        version: 1,
        workspace: crate::workspace::id_for_root(config, repository)?,
        bootstrap_revision: bootstrap_revision.to_owned(),
        bounds: material.bounds.clone(),
        total: material.checkpoint_total,
        offset,
    })
    .map(Some)
}

pub(crate) fn continuity_page(
    config: &Path,
    repository: &Path,
    cursor: &str,
    limit: usize,
) -> Result<Value> {
    if !(1..=20).contains(&limit) {
        return Err(continuity_input_error(
            "continuity page limit must be between 1 and 20",
        ));
    }
    let mut cursor = decode_cursor(cursor)?;
    if cursor.workspace != crate::workspace::id_for_root(config, repository)? {
        return Err(continuity_input_error(
            "continuity cursor belongs to another workspace",
        ));
    }

    let bounds = cursor
        .bounds
        .iter()
        .map(|bound| (bound.session_id.as_str(), bound.max_sequence))
        .collect::<BTreeMap<_, _>>();
    let mut checkpoints = continuity_journals(config, repository)?
        .into_iter()
        .flat_map(|(session_id, _, _, checkpoints, _)| {
            let max_sequence = bounds.get(session_id.as_str()).copied();
            checkpoints.into_iter().filter(move |checkpoint| {
                max_sequence.is_some_and(|maximum| checkpoint.sequence <= maximum)
            })
        })
        .collect::<Vec<_>>();
    checkpoints.sort_by(|left, right| {
        (right.created_at, right.session_id.as_str(), right.sequence).cmp(&(
            left.created_at,
            left.session_id.as_str(),
            left.sequence,
        ))
    });
    if checkpoints.len() != cursor.total {
        bail!("revision-pinned Activity continuity history is no longer available");
    }

    let end = cursor.offset.saturating_add(limit).min(checkpoints.len());
    let items = checkpoints[cursor.offset..end]
        .iter()
        .map(checkpoint_value)
        .collect::<Vec<_>>();
    cursor.offset = end;
    let complete = end == checkpoints.len();
    let next_cursor = if complete {
        None
    } else {
        Some(encode_cursor(&cursor)?)
    };
    let mut value = json!({
        "bootstrap_revision": cursor.bootstrap_revision,
        "items": items,
        "complete": complete,
    });
    if let Some(next_cursor) = next_cursor {
        value["next_cursor"] = Value::String(next_cursor);
    }
    Ok(value)
}

fn active_session_last_activity(snapshot: &Value, started_at: u64) -> u64 {
    let span_times = snapshot["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|span| [span["started_at"].as_u64(), span["ended_at"].as_u64()])
        .flatten();
    let checkpoint_times = snapshot["checkpoints"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|checkpoint| checkpoint["created_at"].as_u64());
    let operation_times = snapshot["operations"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|operation| {
            [
                operation["started_at"].as_u64(),
                operation["updated_at"].as_u64(),
            ]
        })
        .flatten();
    span_times
        .chain(checkpoint_times)
        .chain(operation_times)
        .fold(started_at, u64::max)
}

/// Owner-facing projection of live semantic sessions. Runtime/session truth stays in
/// LeaseMap + Activity; Shrimp remains task-state authority. No session database exists.
pub(crate) fn active_sessions(config: &Path, leases: &LeaseMap) -> Vec<Value> {
    let mut projected = Vec::new();
    for lease in leases.live_leases() {
        let sessions = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .cloned()
            .collect::<Vec<_>>();
        if sessions.is_empty() {
            continue;
        }

        let continuity = crate::plan::continuity(config, &lease.project_name).ok();
        let mut urgent: Option<(u8, u64, Value)> = None;
        let mut latest: Option<(u64, Option<Value>)> = None;

        for session in sessions {
            let snapshot = snapshot(
                config,
                &lease.canonical_repository,
                leases,
                Some(&session.id),
            )
            .ok();
            let ended = snapshot
                .as_ref()
                .is_some_and(|value| !value["ending"].is_null());
            let context = snapshot
                .as_ref()
                .and_then(|value| value["sessions"].as_array())
                .and_then(|sessions| {
                    sessions.iter().find(|candidate| {
                        candidate["session_id"].as_str() == Some(session.id.as_str())
                    })
                })
                .and_then(|candidate| candidate.get("context"))
                .cloned()
                .unwrap_or(Value::Null);
            let deferred = !ended
                && snapshot
                    .as_ref()
                    .and_then(|value| value["operations"].as_array())
                    .is_some_and(|operations| {
                        operations
                            .iter()
                            .any(|operation| operation["status"].as_str() == Some("running"))
                    });
            let running = !ended && session.is_running();
            let last_activity = snapshot
                .as_ref()
                .map(|value| {
                    active_session_last_activity(value, session.started_at).max(
                        value["ending"]["ended_at"]
                            .as_u64()
                            .unwrap_or(session.started_at),
                    )
                })
                .unwrap_or(session.started_at);

            let candidate = (!ended).then(|| {
                let state = if running {
                    "running"
                } else if deferred {
                    "deferred"
                } else {
                    "ready"
                };
                let current_task = continuity
                    .as_ref()
                    .and_then(|value| value.get("current_task"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let next_action = continuity
                    .as_ref()
                    .and_then(|value| value["next_action"].as_str())
                    .unwrap_or_default();
                json!({
                    "session_id": session.id,
                    "title": session.title.as_deref().unwrap_or(&lease.project_name),
                    "project": lease.project_name,
                    "repository": lease.canonical_repository.to_string_lossy(),
                    "execution_environment": lease.runtime.execution_target(),
                    "execution_label": lease.runtime.execution_target().display_name(),
                    "client": context.get("client").cloned().unwrap_or(Value::Null),
                    "current_task": current_task,
                    "next_action": next_action,
                    "state": state,
                    "started_at": session.started_at,
                    "last_activity": last_activity,
                    "running": running,
                    "deferred": deferred
                })
            });

            if running || deferred {
                let priority = if running { 2 } else { 1 };
                if let Some(value) = candidate.clone()
                    && urgent
                        .as_ref()
                        .is_none_or(|(best_priority, best_activity, _)| {
                            (priority, last_activity) > (*best_priority, *best_activity)
                        })
                {
                    urgent = Some((priority, last_activity, value));
                }
            }
            if latest
                .as_ref()
                .is_none_or(|(best_activity, _)| last_activity > *best_activity)
            {
                latest = Some((last_activity, candidate));
            }
        }

        let current = urgent
            .map(|(_, _, value)| value)
            .or_else(|| latest.and_then(|(_, value)| value));
        if let Some(session) = current {
            projected.push(session);
        }
    }
    projected.sort_by(|left, right| {
        right["last_activity"]
            .as_u64()
            .cmp(&left["last_activity"].as_u64())
            .then_with(|| {
                left["title"]
                    .as_str()
                    .unwrap_or_default()
                    .cmp(right["title"].as_str().unwrap_or_default())
            })
    });
    let mut repositories = std::collections::BTreeSet::new();
    projected.retain(|session| {
        session["repository"]
            .as_str()
            .is_some_and(|repository| repositories.insert(repository.to_owned()))
    });
    projected
}

pub(crate) fn snapshot(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    selected: Option<&str>,
) -> Result<Value> {
    let live = leases.get_by_repository(repository);
    let _guard = live.as_ref().map(|lease| lease.activity.state());
    let mut degraded = _guard.as_ref().is_some_and(|s| s.degraded);
    let directory = root(config, repository)?;
    let mut sessions = Vec::new();
    if directory.exists() {
        private_directory(&config.join("activity"))?;
        private_directory(&directory)?;
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            if entry.path().extension().and_then(|e| e.to_str()) != Some("jsonl") {
                continue;
            }
            let header = (|| {
                let records = journal_records(&entry.path())?
                    .context("Activity journal has no committed records")?;
                let (session_id, started_at, title, context) = match records.first() {
                    Some(Record::Session {
                        session_id,
                        started_at,
                        title,
                        context,
                    }) if file(&directory, session_id)? == entry.path() => (
                        session_id.clone(),
                        *started_at,
                        title.clone(),
                        context.clone(),
                    ),
                    _ => bail!("Invalid Activity header"),
                };
                let (_, _, spans, checkpoints, ending, boundaries, operations) =
                    replay_records(records)?;
                let mut last_activity = started_at;
                for span in &spans {
                    last_activity = last_activity.max(span.started_at);
                    if let Some(ended_at) = span.ended_at {
                        last_activity = last_activity.max(ended_at);
                    }
                }
                for checkpoint in &checkpoints {
                    last_activity = last_activity.max(checkpoint.created_at);
                }
                for boundary in &boundaries {
                    last_activity = last_activity.max(boundary.observed_at);
                }
                for operation in &operations {
                    last_activity = last_activity.max(operation.updated_at);
                }
                if let Some(ended_at) = ending.as_ref().and_then(|value| value["ended_at"].as_u64())
                {
                    last_activity = last_activity.max(ended_at);
                }
                Ok(json!({
                    "session_id":session_id,
                    "started_at":started_at,
                    "title":title,
                    "context":context,
                    "last_activity":last_activity,
                    "ending":ending
                }))
            })();
            match header {
                Ok(value) => sessions.push(value),
                Err(_) => degraded = true,
            }
        }
    }
    let mut live_session_ids = std::collections::HashSet::new();
    let mut current = live.as_ref().map(|lease| lease.activity.id.clone());
    if let Some(lease) = &live {
        live_session_ids.insert(lease.activity.id.clone());
        let semantic_sessions = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .cloned()
            .collect::<Vec<_>>();
        if let Some(latest) = semantic_sessions
            .iter()
            .max_by_key(|session| session.started_at)
        {
            current = Some(latest.id.clone());
        }
        for session in semantic_sessions {
            live_session_ids.insert(session.id.clone());
            if !sessions
                .iter()
                .any(|candidate| candidate["session_id"].as_str() == Some(&session.id))
            {
                sessions.push(json!({
                    "session_id":session.id,
                    "started_at":session.started_at,
                    "title":session.title,
                    "context":{
                        "project":lease.project_name,
                        "repository":lease.canonical_repository,
                        "execution_environment":lease.runtime.execution_target(),
                        "execution_label":lease.runtime.execution_target().display_name(),
                        "client":Value::Null
                    },
                    "last_activity":session.started_at,
                    "ending":Value::Null
                }));
            }
        }
        if !sessions
            .iter()
            .any(|candidate| candidate["session_id"].as_str() == Some(&lease.activity.id))
        {
            sessions.push(json!({
                "session_id":lease.activity.id,
                "started_at":lease.activity.started_at,
                "title":lease.activity.title,
                "context":{
                    "project":lease.project_name,
                    "repository":lease.canonical_repository,
                    "execution_environment":lease.runtime.execution_target(),
                    "execution_label":lease.runtime.execution_target().display_name(),
                    "client":Value::Null
                },
                "last_activity":lease.activity.started_at,
                "ending":Value::Null
            }));
        }
    }
    sessions.sort_by_key(|session| session["started_at"].as_u64().unwrap_or(0));
    let mut prior_host_sessions = std::collections::HashMap::<String, String>::new();
    for session in &mut sessions {
        if let Some(host) = session
            .pointer("/context/client/host_session_hash")
            .and_then(Value::as_str)
            .map(str::to_owned)
            && let Some(previous) = prior_host_sessions.insert(
                host,
                session["session_id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            )
        {
            session["resumed_from"] = Value::String(previous);
        }
    }
    sessions.sort_by_key(|session| std::cmp::Reverse(session["started_at"].as_u64().unwrap_or(0)));
    let selected = selected.map(str::to_owned).or(current.clone()).or_else(|| {
        sessions
            .first()
            .and_then(|session| session["session_id"].as_str())
            .map(str::to_owned)
    });
    let mut spans = Vec::new();
    let mut checkpoints = Vec::new();
    let mut ending = None;
    let mut transport = Vec::new();
    let mut operations = Vec::new();
    if let Some(id) = &selected {
        if !sessions
            .iter()
            .any(|s| s["session_id"].as_str() == Some(id))
        {
            bail!("Activity session is not present in this repository");
        }
        let path = file(&directory, id)?;
        if path.exists() {
            match read(&path) {
                Ok((_, _, values, progress_updates, end, boundaries, deferred)) => {
                    transport = boundaries;
                    operations = deferred;
                    spans = values;
                    checkpoints = progress_updates;
                    ending = end;
                }
                Err(_) => degraded = true,
            }
        }
    }
    let is_live = selected
        .as_ref()
        .is_some_and(|session| live_session_ids.contains(session));
    if !is_live {
        for span in &mut spans {
            if span.status == Status::Running {
                span.status = Status::Unknown;
                span.detail =
                    Some("This session is no longer live; completion was not recorded.".into());
            }
        }
    }
    let jobs = if is_live {
        crate::host_job::statuses(config, repository).map(|values| values.into_iter().filter_map(|s| match s {crate::host_job::Status::Running{job}=>Some(json!({"job_id":job.job_id,"started_at":job.started_at,"state":"running"})),_=>None}).collect::<Vec<_>>()).unwrap_or_else(|_| {degraded=true;Vec::new()})
    } else {
        Vec::new()
    };
    let enabled = load_settings(config)?.enabled;
    let mut value = json!({"repository":repository,"sessions":sessions,"selected":selected,"current":current,"spans":spans,"checkpoints":checkpoints,"operations":operations,"live":is_live,"degraded":degraded,"enabled":enabled,"ending":ending,"jobs":jobs,"transport":transport});
    value["revision"] = json!(hash(&serde_json::to_vec(&value)?));
    Ok(value)
}
pub(crate) async fn observe(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    selected: Option<&str>,
    after: Option<&str>,
    cancellation: &CancellationToken,
) -> Result<Value> {
    loop {
        let directory = root(config, repository)?;
        let mut ancestor = directory.as_path();
        while !ancestor.is_dir() {
            ancestor = ancestor.parent().context("Missing Activity ancestor")?;
        }
        // Watch BEFORE snapshot. Notify also exposes fail-open degradation when disk cannot write.
        let events = DirectoryEvents::new(ancestor)?;
        let live = leases.get_by_repository(repository);
        let job_events = if live.is_some() {
            crate::host_job::statuses(config, repository)?
                .into_iter()
                .filter_map(|s| match s {
                    crate::host_job::Status::Running { job } => Some(
                        crate::host_job::JobEvents::new(config, repository, &job.job_id, job.pid),
                    ),
                    _ => None,
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            Vec::new()
        };
        let changed = async {
            match &live {
                Some(lease) => lease.activity.changed.notified().await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(changed);
        // Poll once to register Notify before the read, closing notify/read races.
        use std::future::Future;
        let _ = std::future::poll_fn(|cx| {
            let _ = changed.as_mut().poll(cx);
            std::task::Poll::Ready(())
        })
        .await;
        let value = snapshot(config, repository, leases, selected)?;
        if after != value["revision"].as_str() {
            return Ok(value);
        }
        tokio::select! {
            result=events.changed()=>result?,
            _=&mut changed=>{},
            result=any_job_changed(&job_events)=>result?,
            _=cancellation.cancelled()=>bail!("Activity observation cancelled"),
        }
    }
}
async fn any_job_changed(events: &[crate::host_job::JobEvents]) -> Result<()> {
    use std::future::Future;
    let mut changes = events
        .iter()
        .map(|event| Box::pin(event.changed()))
        .collect::<Vec<_>>();
    std::future::poll_fn(|cx| {
        for change in &mut changes {
            if let std::task::Poll::Ready(result) = change.as_mut().poll(cx) {
                return std::task::Poll::Ready(result);
            }
        }
        std::task::Poll::Pending
    })
    .await
}
pub(crate) fn delete(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    session: &str,
) -> Result<()> {
    let live = leases.get_by_repository(repository);
    let guard = live
        .as_ref()
        .filter(|l| l.activity.id == session)
        .map(|l| l.activity.state());
    if guard.as_ref().is_some_and(|s| s.running > 0) {
        bail!("A running Activity session cannot be deleted");
    }
    // The current live session retains its identity; a later invocation can start a new journal.
    let path = file(&root(config, repository)?, session)?;
    read(&path)?;
    transport::delete_payloads(config, repository, session)?;
    fs::remove_file(path)?;
    if let Some(lease) = &live {
        lease.activity.changed.notify_waiters();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let path = std::env::temp_dir().join(format!("developer-activity-test-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    fn register_repository(config_dir: &Path, repository: &Path) {
        fs::create_dir_all(repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let mut config =
            crate::core::runtime_config::RuntimeConfig::load_or_default(config_dir).unwrap();
        config.projects.insert(
            format!("activity-test-{}", Uuid::new_v4().simple()),
            crate::core::runtime_config::ProjectConfig {
                repository: repository.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                execution_target: None,
            },
        );
        config.save(config_dir).unwrap();
    }
    fn span(session: &Session, tool: &str, sequence: u64) -> Span {
        Span {
            span_id: Uuid::new_v4().to_string(),
            session_id: session.id.clone(),
            trace_id: session.id.clone(),
            request_id: None,
            parent_span_id: None,
            sequence,
            repository: "/fixture/repo".into(),
            runner: "fixture".into(),
            lease: hash(b"secret bearer lease"),
            task_id: None,
            tool: tool.into(),
            action: None,
            summary: summary(tool),
            started_at: now(),
            ended_at: None,
            status: Status::Running,
            detail: None,
            plan_progress: None,
        }
    }

    fn checkpoint(session: &Session, sequence: u64, created_at: u64, text: &str) -> Checkpoint {
        Checkpoint {
            checkpoint_id: Uuid::new_v4().to_string(),
            session_id: session.id.clone(),
            sequence,
            repository: "/fixture/repo".into(),
            runner: "fixture".into(),
            lease: hash(b"private lease"),
            task_id: None,
            text: text.into(),
            kind: JournalKind::Milestone,
            created_at,
            covers_through: None,
            source_revisions: None,
        }
    }

    fn append_raw(path: &Path, bytes: &[u8]) {
        let mut file = OpenOptions::new().append(true).open(path).unwrap();
        std::io::Write::write_all(&mut file, bytes).unwrap();
    }

    fn write_checkpoint_journal(directory: &Path, session: &Session, text: &str) -> PathBuf {
        let path = file(directory, &session.id).unwrap();
        append(
            &path,
            &Record::Checkpoint {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: 1,
                checkpoint: checkpoint(session, 1, session.started_at, text),
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: None,
            }),
        )
        .unwrap();
        path
    }

    fn quarantine_paths(directory: &Path, session: &str) -> Vec<PathBuf> {
        let prefix = format!("{session}.jsonl.tail-");
        let mut paths = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".quarantine"))
            })
            .collect::<Vec<_>>();
        paths.sort();
        paths
    }

    #[test]
    fn journal_recovery_truncated_final_json_is_quarantined_and_recovered() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = write_checkpoint_journal(&directory, &session, "committed");
        let committed = fs::read(&path).unwrap();
        let tail = br#"{"kind":"checkpoint""#;
        append_raw(&path, tail);

        let (_, _, _, checkpoints, _, _, _) = read(&path).unwrap();
        assert_eq!(checkpoints.len(), 1);
        assert_eq!(fs::read(&path).unwrap(), committed);
        let quarantines = quarantine_paths(&directory, &session.id);
        assert_eq!(quarantines.len(), 1);
        assert_eq!(fs::read(&quarantines[0]).unwrap(), tail);

        read(&path).unwrap();
        assert_eq!(quarantine_paths(&directory, &session.id), quarantines);
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn journal_recovery_all_nul_trailing_extent_is_quarantined_and_recovered() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = write_checkpoint_journal(&directory, &session, "before nul tail");
        let committed = fs::read(&path).unwrap();
        let tail = vec![0_u8; 5_136];
        append_raw(&path, &tail);

        read(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), committed);
        let quarantines = quarantine_paths(&directory, &session.id);
        assert_eq!(quarantines.len(), 1);
        assert_eq!(fs::read(&quarantines[0]).unwrap(), tail);
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn journal_recovery_complete_unterminated_record_is_treated_as_interrupted() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = write_checkpoint_journal(&directory, &session, "before interrupted end");
        let committed = fs::read(&path).unwrap();
        let tail = serde_json::to_vec(&Record::End {
            outcome: "completed_open".into(),
            ended_at: 42,
        })
        .unwrap();
        append_raw(&path, &tail);

        let (_, _, _, _, ending, _, _) = read(&path).unwrap();
        assert!(ending.is_none());
        assert_eq!(fs::read(&path).unwrap(), committed);
        let quarantines = quarantine_paths(&directory, &session.id);
        assert_eq!(quarantines.len(), 1);
        assert_eq!(fs::read(&quarantines[0]).unwrap(), tail);
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn journal_recovery_bad_session_does_not_block_valid_multi_session_history() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let damaged = Session::new();
        let healthy = Session::new();
        let damaged_path = write_checkpoint_journal(&directory, &damaged, "damaged session");
        write_checkpoint_journal(&directory, &healthy, "healthy session");
        append_raw(&damaged_path, b"{\"kind\":");

        let journals = continuity_journals(&config, &repository).unwrap();
        let ids = journals
            .iter()
            .map(|(session_id, _, _, _, _)| session_id.as_str())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(journals.len(), 2);
        assert!(ids.contains(damaged.id.as_str()));
        assert!(ids.contains(healthy.id.as_str()));
        assert_eq!(quarantine_paths(&directory, &damaged.id).len(), 1);
        assert!(quarantine_paths(&directory, &healthy.id).is_empty());
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn journal_recovery_wholly_uncommitted_session_is_quarantined_without_blocking_history() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let healthy = Session::new();
        write_checkpoint_journal(&directory, &healthy, "healthy session");

        let abandoned = Session::new();
        let abandoned_path = file(&directory, &abandoned.id).unwrap();
        fs::write(&abandoned_path, b"{\"kind\":\"session\"").unwrap();

        let journals = continuity_journals(&config, &repository).unwrap();
        assert_eq!(journals.len(), 1);
        assert_eq!(journals[0].0, healthy.id);
        assert!(!abandoned_path.exists());
        let quarantines = quarantine_paths(&directory, &abandoned.id);
        assert_eq!(quarantines.len(), 1);
        assert_eq!(fs::read(&quarantines[0]).unwrap(), b"{\"kind\":\"session\"");
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn journal_recovery_interior_committed_corruption_remains_detectable() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = write_checkpoint_journal(&directory, &session, "before corruption");
        append_raw(&path, b"{not-json}\n");
        append(
            &path,
            &Record::End {
                outcome: "completed_open".into(),
                ended_at: 42,
            },
            None,
        )
        .unwrap();
        let corrupted = fs::read(&path).unwrap();

        assert!(read(&path).is_err());
        assert!(continuity_journals(&config, &repository).is_err());
        assert_eq!(fs::read(&path).unwrap(), corrupted);
        assert!(quarantine_paths(&directory, &session.id).is_empty());
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn journal_recovery_is_scoped_to_the_selected_workspace() {
        let config = fixture();
        let repository_a = config.join("repository-a");
        let repository_b = config.join("repository-b");
        register_repository(&config, &repository_a);
        register_repository(&config, &repository_b);
        private_directory(&config.join("activity")).unwrap();
        let directory_a = root(&config, &repository_a).unwrap();
        let directory_b = root(&config, &repository_b).unwrap();
        private_directory(&directory_a).unwrap();
        private_directory(&directory_b).unwrap();

        let session_a = Session::new();
        let session_b = Session::new();
        let path_a = write_checkpoint_journal(&directory_a, &session_a, "workspace a");
        let path_b = write_checkpoint_journal(&directory_b, &session_b, "workspace b");
        let untouched_b = fs::read(&path_b).unwrap();
        append_raw(&path_a, b"{\"kind\":");

        assert_eq!(
            continuity_journals(&config, &repository_a).unwrap().len(),
            1
        );
        assert_eq!(fs::read(&path_b).unwrap(), untouched_b);
        assert!(quarantine_paths(&directory_b, &session_b.id).is_empty());
        assert_eq!(
            continuity_journals(&config, &repository_b).unwrap().len(),
            1
        );
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn terminal_operation_events_replay_from_activity_cursor_without_duplicates() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = file(&directory, &session.id).unwrap();
        let header = Record::Session {
            session_id: session.id.clone(),
            started_at: session.started_at,
            title: Some("Event replay".into()),
            context: None,
        };
        let operation = |event_id: &str, event_sequence: u64, updated_at: u64, status: Status| {
            Record::Operation {
                event_id: Some(event_id.into()),
                event_sequence: Some(event_sequence),
                operation: Operation {
                    operation_ref: format!("call:{}:{}", session.id, Uuid::new_v4()),
                    session_id: session.id.clone(),
                    tool: "fixture__deferred".into(),
                    started_at: 1,
                    updated_at,
                    status,
                    result: None,
                },
            }
        };
        append(
            &path,
            &operation("event-success-1", 1, 10, Status::Success),
            Some(&header),
        )
        .unwrap();
        append(
            &path,
            &operation("event-failed-1", 2, 20, Status::Failed),
            None,
        )
        .unwrap();

        let completed =
            operation_events(&config, &repository, None, "operation.completed", None).unwrap();
        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].event_id, "event-success-1");
        let cursor = completed[0].cursor.clone();

        append(
            &path,
            &operation("event-success-2", 3, 30, Status::Success),
            None,
        )
        .unwrap();
        let resumed = operation_events(
            &config,
            &repository,
            Some(&cursor),
            "operation.completed",
            None,
        )
        .unwrap();
        assert_eq!(resumed.len(), 1);
        assert_eq!(resumed[0].event_id, "event-success-2");
        assert_eq!(resumed[0].event_sequence, 3);
        assert!(
            operation_events(
                &config,
                &repository,
                Some(&resumed[0].cursor),
                "operation.completed",
                None,
            )
            .unwrap()
            .is_empty()
        );
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn checkpoint_freshness_is_only_a_revision_and_coverage_hint() {
        let session = Session::new();
        let mut value = checkpoint(&session, 4, 100, "checkpoint");
        assert_eq!(classify_checkpoint(None, "plan-a"), "missing");
        assert_eq!(classify_checkpoint(Some((&value, 4)), "plan-a"), "stale");

        value.covers_through = Some(4);
        value.source_revisions = Some(json!({"plan":"plan-old"}));
        assert_eq!(classify_checkpoint(Some((&value, 4)), "plan-a"), "stale");

        value.source_revisions = Some(json!({"plan":"plan-a"}));
        assert_eq!(classify_checkpoint(Some((&value, 5)), "plan-a"), "stale");
        assert_eq!(classify_checkpoint(Some((&value, 4)), "plan-a"), "fresh");
    }

    #[test]
    fn bootstrap_suppression_requires_a_known_host_session_hash() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = file(&directory, &session.id).unwrap();
        append(
            &path,
            &Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: Some("Host continuity".into()),
                context: Some(json!({"client":{"host_session_hash":"known-host"}})),
            },
            None,
        )
        .unwrap();

        assert!(should_suppress_bootstrap(&config, &repository, Some("known-host")).unwrap());
        assert!(!should_suppress_bootstrap(&config, &repository, Some("different-host")).unwrap());
        assert!(!should_suppress_bootstrap(&config, &repository, None).unwrap());
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn revision_pinned_continuity_pages_ignore_new_appends_without_gaps_or_duplicates() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = file(&directory, &session.id).unwrap();
        let header = Record::Session {
            session_id: session.id.clone(),
            started_at: session.started_at,
            title: Some("Pagination fixture".into()),
            context: None,
        };
        let mut ids = Vec::new();
        for sequence in 1..=6_u64 {
            let item = checkpoint(
                &session,
                sequence,
                100 + sequence,
                &format!("milestone {sequence}"),
            );
            ids.push(item.checkpoint_id.clone());
            append(
                &path,
                &Record::Checkpoint {
                    event_id: Uuid::new_v4().to_string(),
                    event_sequence: sequence,
                    checkpoint: item,
                },
                Some(&header),
            )
            .unwrap();
        }

        let material = ContinuityMaterial {
            history_revision: "history".into(),
            checkpoint_state: "stale",
            checkpoint_preview: Vec::new(),
            checkpoint_total: 6,
            operations: Vec::new(),
            bounds: vec![ContinuityBound {
                session_id: session.id.clone(),
                max_sequence: 6,
            }],
        };
        let revision = "a".repeat(64);
        let cursor = continuity_cursor(&config, &repository, &revision, &material, 0)
            .unwrap()
            .unwrap();
        let first = continuity_page(&config, &repository, &cursor, 2).unwrap();
        assert_eq!(first["items"].as_array().unwrap().len(), 2);
        assert_eq!(first["complete"], false);

        let appended = checkpoint(&session, 7, 1_000, "new after cursor");
        append(
            &path,
            &Record::Checkpoint {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: 7,
                checkpoint: appended.clone(),
            },
            None,
        )
        .unwrap();

        let mut seen = first["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["checkpoint_id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        let mut next = first["next_cursor"].as_str().unwrap().to_owned();
        loop {
            let page = continuity_page(&config, &repository, &next, 2).unwrap();
            seen.extend(
                page["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| item["checkpoint_id"].as_str().unwrap().to_owned()),
            );
            if page["complete"] == true {
                break;
            }
            next = page["next_cursor"].as_str().unwrap().to_owned();
        }

        seen.sort();
        ids.sort();
        assert_eq!(seen, ids);
        assert!(!seen.contains(&appended.checkpoint_id));
        assert_eq!(
            seen.iter().collect::<std::collections::HashSet<_>>().len(),
            seen.len()
        );

        let other = config.join("other-repository");
        register_repository(&config, &other);
        let error = continuity_page(&config, &other, &cursor, 2).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("continuity cursor belongs to another workspace"),
            "{error}"
        );

        fs::remove_dir_all(config).unwrap();
    }
    #[test]
    fn standalone_checkpoint_replays_without_execution_span() {
        let root = fixture();
        let session = Session::new();
        let path = file(&root, &session.id).unwrap();
        append(
            &path,
            &Record::Checkpoint {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: 1,
                checkpoint: Checkpoint {
                    checkpoint_id: Uuid::new_v4().to_string(),
                    session_id: session.id.clone(),
                    sequence: 1,
                    repository: "/fixture/repo".into(),
                    runner: "fixture".into(),
                    lease: hash(b"private lease"),
                    task_id: None,
                    text: "A requested milestone is now complete.".into(),
                    kind: JournalKind::Milestone,
                    created_at: 42,
                    covers_through: None,
                    source_revisions: None,
                },
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: None,
            }),
        )
        .unwrap();
        let (_, _, spans, checkpoints, ending, _, _) = read(&path).unwrap();
        assert!(spans.is_empty());
        assert_eq!(checkpoints.len(), 1);
        assert_eq!(
            checkpoints[0].text,
            "A requested milestone is now complete."
        );
        assert!(ending.is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn private_replay_terminal_and_redaction() {
        let root = fixture();
        let session = Arc::new(Session::new());
        let path = file(&root, &session.id).unwrap();
        let input:InvokeInput=serde_json::from_value(json!({"lease":"secret bearer lease","tool":"manage_execution","work_state":{"mode":"continue_current"},"arguments":{
            "action":"run","command":"PASSWORD_SECRET", "Authorization":"BEARER_SECRET", "access_token":"ACCESS_SECRET", "refresh_token":"REFRESH_SECRET",
            "api_key":"API_SECRET","password":"PASSWORD_SECRET","cookie":"COOKIE_SECRET","session_secret":"SESSION_SECRET","code":"OAUTH_SECRET","credentials":"CREDENTIAL_SECRET"}})).unwrap();
        assert_eq!(action(&input), Some("run".into()));
        let value = projected_span(
            &session,
            Path::new("/fixture/repo"),
            "fixture",
            "secret bearer lease",
            None,
            &input,
            true,
            1,
        );
        append(
            &path,
            &Record::Span {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: 1,
                span: value.clone(),
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: None,
            }),
        )
        .unwrap();
        session.state().running = 1;
        Observation {
            session: Arc::clone(&session),
            path: path.clone(),
            span: Some(value),
            cancellation: CancellationToken::new(),
        }
        .finish(Status::Failed);
        let bytes = fs::read_to_string(&path).unwrap();
        for secret in [
            "secret bearer lease",
            "PASSWORD_SECRET",
            "BEARER_SECRET",
            "ACCESS_SECRET",
            "REFRESH_SECRET",
            "API_SECRET",
            "COOKIE_SECRET",
            "SESSION_SECRET",
            "OAUTH_SECRET",
            "CREDENTIAL_SECRET",
        ] {
            assert!(!bytes.contains(secret));
        }
        #[cfg(unix)]
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let (_, _, spans, _, _, _, _) = read(&path).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].status, Status::Failed);
        assert_eq!(spans[0].sequence, 1);
        assert!(spans[0].ended_at.is_some());
        assert_eq!(session.state().running, 0);
        append(
            &path,
            &Record::End {
                outcome: "completed_open".into(),
                ended_at: 42,
            },
            None,
        )
        .unwrap();
        let (_, _, ended_spans, _, ending, _, _) = read(&path).unwrap();
        assert_eq!(ended_spans.len(), 1);
        assert_eq!(ended_spans[0].status, Status::Failed);
        assert_eq!(
            ending.unwrap(),
            json!({"outcome":"completed_open","ended_at":42})
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn history_scope_unknown_export_delete_and_fail_open() {
        let config = fixture();
        let repository = config.join("repository");
        let other = config.join("other-repository");
        register_repository(&config, &repository);
        register_repository(&config, &other);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();
        let session = Arc::new(Session::new());
        let path = file(&directory, &session.id).unwrap();
        let value = span(&session, "execute", 1);
        append(
            &path,
            &Record::Span {
                event_id: Uuid::new_v4().to_string(),
                event_sequence: 1,
                span: value.clone(),
            },
            Some(&Record::Session {
                session_id: session.id.clone(),
                started_at: session.started_at,
                title: session.title.clone(),
                context: None,
            }),
        )
        .unwrap();
        let leases = LeaseMap::default();
        let data = snapshot(&config, &repository, &leases, None).unwrap();
        assert_eq!(data["spans"][0]["status"], "unknown");
        assert!(data["spans"][0]["ended_at"].is_null());
        assert_eq!(data["live"], false);
        assert_eq!(
            snapshot(&config, &other, &leases, None).unwrap()["spans"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        assert!(snapshot(&config, &other, &leases, Some(&session.id)).is_err());
        // Failure while recording a terminal result changes only observation health.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        session.state().running = 1;
        Observation {
            session: Arc::clone(&session),
            path: path.clone(),
            span: Some(value),
            cancellation: CancellationToken::new(),
        }
        .finish(Status::Success);
        assert!(session.state().degraded);
        assert_eq!(session.state().running, 0);
        assert!(delete(&config, &repository, &leases, "../../outside").is_err());
        fs::remove_dir_all(config).unwrap();
    }
    #[tokio::test]
    async fn managed_observation_notices_second_job_without_first_job_activity() {
        let repository = std::fs::canonicalize(fixture()).unwrap();
        let first = crate::host_job::test_running_job(&repository, &repository).unwrap();
        let second = crate::host_job::test_running_job(&repository, &repository).unwrap();
        let events = [first.job_id(), second.job_id()]
            .into_iter()
            .map(|id| {
                crate::host_job::status(&repository, &repository, id)
                    .unwrap()
                    .unwrap()
            })
            .filter_map(|status| match status {
                crate::host_job::Status::Running { job } => Some(
                    crate::host_job::JobEvents::new(&repository, &repository, &job.job_id, job.pid)
                        .unwrap(),
                ),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(events.len(), 2);
        // Only the second helper receives a cancellation publication;
        // the first helper remains running and emits no event.
        crate::host_job::request_stop(&repository, &repository, second.job_id()).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), any_job_changed(&events))
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            crate::host_job::status(&repository, &repository, first.job_id()).unwrap(),
            Some(crate::host_job::Status::Running { .. })
        ));
        drop(first);
        drop(second);
        fs::remove_dir_all(repository).unwrap();
    }
    #[tokio::test]
    async fn directory_observation_replays_without_polling() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();
        let leases = LeaseMap::default();
        let before = snapshot(&config, &repository, &leases, None).unwrap();
        let cancel = CancellationToken::new();
        let observed = observe(
            &config,
            &repository,
            &leases,
            None,
            before["revision"].as_str(),
            &cancel,
        );
        let session = Session::new();
        let path = file(&directory, &session.id).unwrap();
        let write = async {
            tokio::task::yield_now().await;
            append(
                &path,
                &Record::Span {
                    event_id: Uuid::new_v4().to_string(),
                    event_sequence: 1,
                    span: span(&session, "execute", 1),
                },
                Some(&Record::Session {
                    session_id: session.id.clone(),
                    started_at: session.started_at,
                    title: session.title.clone(),
                    context: None,
                }),
            )
            .unwrap();
        };
        let (after, _) = tokio::join!(observed, write);
        assert_eq!(after.unwrap()["spans"].as_array().unwrap().len(), 1);
        cancel.cancel();
        assert!(
            observe(
                &config,
                &repository,
                &leases,
                None,
                snapshot(&config, &repository, &leases, None).unwrap()["revision"].as_str(),
                &cancel
            )
            .await
            .is_err()
        );
        fs::remove_dir_all(config).unwrap();
    }
    #[test]
    fn running_child_operation_without_active_future_becomes_unknown_not_replayed() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let path = file(&directory, &session.id).unwrap();
        append(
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

        let operation_ref = new_operation_ref(&session);
        append(
            &path,
            &Record::Operation {
                event_id: None,
                event_sequence: None,
                operation: Operation {
                    operation_ref: operation_ref.clone(),
                    session_id: session.id.clone(),
                    tool: "fixture__slow".into(),
                    started_at: 10,
                    updated_at: 10,
                    status: Status::Running,
                    result: None,
                },
            },
            None,
        )
        .unwrap();

        let reconciled = mark_operation_unknown(&config, &repository, &operation_ref)
            .unwrap()
            .unwrap();
        assert_eq!(reconciled.status, Status::Unknown);
        assert!(reconciled.result.is_none());

        let persisted = operation(&config, &repository, &operation_ref)
            .unwrap()
            .unwrap();
        assert_eq!(persisted.status, Status::Unknown);
        assert_eq!(persisted.started_at, 10);
        assert!(
            operation_result(&config, &repository, &persisted)
                .unwrap()
                .is_none()
        );

        fs::remove_dir_all(config).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn arbitrary_action_and_journal_symlink_are_rejected() {
        let config = fixture();
        let path = config.join("journal");
        let target = config.join("owner");
        fs::write(&target, b"untouched").unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let session = Session::new();
        assert!(
            append(
                &path,
                &Record::Span {
                    event_id: Uuid::new_v4().to_string(),
                    event_sequence: 1,
                    span: span(&session, "execute", 1)
                },
                None
            )
            .is_err()
        );
        assert_eq!(fs::read(&target).unwrap(), b"untouched");
        let input: InvokeInput = serde_json::from_value(
            json!({"lease":"x","tool":"manage_execution","work_state":{"mode":"continue_current"},"arguments":{"action":"secret"}}),
        )
        .unwrap();
        assert_eq!(action(&input), None);
        fs::remove_dir_all(config).unwrap();
    }
}

#[cfg(test)]
mod correlation_tests {
    use super::*;
    #[tokio::test]
    async fn mcp_request_ids_are_isolated_and_old_journals_remain_readable() {
        let session = Session::new();
        let input: InvokeInput = serde_json::from_value(json!({
            "lease": "fixture", "tool": "fixture", "work_state": {"mode":"continue_current"}, "arguments": {}
        }))
        .unwrap();
        let project = || {
            projected_span(
                &session,
                Path::new("/fixture"),
                "fixture",
                "fixture",
                None,
                &input,
                false,
                1,
            )
        };
        let capture = |id: &'static str| async move {
            REQUEST_ID
                .scope(rmcp::model::RequestId::String(id.into()), async {
                    tokio::task::yield_now().await;
                    project()
                })
                .await
        };
        let (left, right) = tokio::join!(capture("request-left"), capture("request-right"));
        assert_eq!(
            left.request_id,
            Some(rmcp::model::RequestId::String("request-left".into()))
        );
        assert_eq!(
            right.request_id,
            Some(rmcp::model::RequestId::String("request-right".into()))
        );
        assert!(project().request_id.is_none());
        let mut legacy = serde_json::to_value(&left).unwrap();
        assert_eq!(legacy["request_id"], "request-left");
        legacy.as_object_mut().unwrap().remove("request_id");
        let decoded: Span = serde_json::from_value(legacy).unwrap();
        assert!(decoded.request_id.is_none());
    }
    #[test]
    fn activity_setting_defaults_enabled_and_persists() {
        let config =
            std::env::temp_dir().join(format!("developer-activity-settings-{}", Uuid::new_v4()));
        assert!(load_settings(&config).unwrap().enabled);
        save_settings(&config, Settings { enabled: false }).unwrap();
        assert!(!load_settings(&config).unwrap().enabled);
        #[cfg(unix)]
        {
            let mode = fs::metadata(config.join(SETTINGS_FILE))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
        fs::remove_dir_all(config).unwrap();
    }

    #[test]
    fn standalone_checkpoint_text_is_trimmed_and_redacted() {
        assert_eq!(
            safe_checkpoint("  The requested behavior is now verified.  "),
            Some("The requested behavior is now verified.".into())
        );
        for unsafe_report in [
            "",
            "   ",
            "Authorization: Bearer owner-secret",
            "https://provider.test?token=owner-secret",
            "`curl secret`",
            "access_token owner-secret",
            "-----BEGIN PRIVATE KEY-----",
            "Password: owner-secret",
            "API key: owner-secret",
            "Token: owner-secret",
        ] {
            assert!(safe_checkpoint(unsafe_report).is_none());
        }
    }
    #[test]
    fn captured_task_and_unknown_tool_cannot_inherit_payload_secrets() {
        let session = Session::new();
        let task = Uuid::new_v4().to_string();
        let input:InvokeInput=serde_json::from_value(json!({"lease":"bearer","tool":"SECRET_UNKNOWN_TOOL","work_state":{"mode":"continue_current"},"arguments":{"action":"SECRET_ACTION"}})).unwrap();
        let span = projected_span(
            &session,
            Path::new("/fixture"),
            "fixture",
            "bearer",
            Some(task.clone()),
            &input,
            false,
            1,
        );
        session.state().task = Some(Uuid::new_v4().to_string());
        assert_eq!(span.task_id, Some(task));
        assert_eq!(span.tool, "unknown_tool");
        assert!(span.action.is_none());
        let output = serde_json::to_string(&span).unwrap();
        assert!(!output.contains("SECRET"));
        assert!(!output.contains("bearer"));
    }
}
