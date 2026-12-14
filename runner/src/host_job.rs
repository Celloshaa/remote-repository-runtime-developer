//! VM-host managed execution boundary.
//!
//! The lease and Runner process are control-plane only. Each independent shell job is
//! represented by owner-only host files plus an independent helper process. A
//! later Runner process can rediscover the same PID/nonce record without replaying the command.

use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

use crate::contract::{JsonObject, ToolErrorContentCode};
use crate::mcp;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub(crate) use crate::platform::DirectoryEvents;

pub const HELPER_COMMAND: &str = "__host-job";
const NONCE_ENV: &str = "REPOSITORY_RUNTIME_HOST_JOB_NONCE";
const VERSION: u32 = 1;
const STATE_FILE: &str = "state.json";
const RESULT_FILE: &str = "result.json";
const CANCEL_FILE: &str = "cancel";
const LOCK_FILE: &str = "lock";
const LOG_FILE: &str = "host.log";
pub(crate) const STATIC_VIEW_COMMAND_PREFIX: &str = "__developer_static_view__\n";

const AWARENESS_PENDING_FILE: &str = "awareness.pending";
const EXECUTOR_FILE: &str = "executor";
const ACTIVE_DIR: &str = ".active";
const ACTIVE_INDEX_LOCK_FILE: &str = ".active.lock";
const PENDING_DIR: &str = ".pending";
const PENDING_INDEX_LOCK_FILE: &str = ".pending.lock";
const HISTORY_INDEX_FILE: &str = ".history-v1";
const HISTORY_INDEX_LOCK_FILE: &str = ".history-v1.lock";
const HISTORY_READ_CHUNK: usize = 8 * 1024;
const HISTORY_LINE_LIMIT: usize = 4 * 1024;

pub struct JobEvents {
    directory: DirectoryEvents,
    process: crate::platform::ProcessEvents,
}

impl JobEvents {
    pub fn new(config_dir: &Path, repository: &Path, job_id: &str, pid: u32) -> Result<Self> {
        let directory = DirectoryEvents::new(&state_dir(config_dir, repository, job_id)?)?;
        let process = crate::platform::ProcessEvents::new(pid, job_id)?;
        Ok(Self { directory, process })
    }

    pub async fn changed(&self) -> Result<()> {
        if self.process.was_missing_at_registration() {
            return Ok(());
        }
        tokio::select! {
            result = self.directory.changed() => result,
            result = self.process.exited() => result,
        }
    }

    pub async fn process_exited(&self) -> Result<()> {
        self.process.exited().await
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub job_id: String,
    pub command: String,
    pub state: String,
    pub pid: u32,
    pub started_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    pub stdout_tail: String,
    pub stderr_tail: String,
}

#[derive(Debug)]
pub enum Status {
    Idle,
    Running { job: Job },
    Complete { job: Job, result: JsonObject },
}

#[derive(Debug)]
pub enum Start {
    Started { job: Job },
    Existing { status: Status },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ToolCorrelation {
    pub(crate) session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) turn_id: Option<String>,
    pub(crate) linked_event_id: String,
    #[serde(default)]
    pub(crate) turn_scoped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct State {
    version: u32,
    repository: String,
    nonce: String,
    pid: u32,
    state: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    started_at: u64,
    #[serde(default)]
    completed_at: Option<u64>,
    #[serde(default)]
    exit_code: Option<i32>,
    #[serde(default)]
    terminal_state: Option<String>,
    #[serde(default)]
    result_sha256: Option<String>,
    #[serde(default)]
    execution: crate::execution_target::ExecutionTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_fingerprint: Option<String>,
}

pub struct HelperArguments {
    pub config_dir: PathBuf,
    pub repository: PathBuf,
    pub state_dir: PathBuf,
    pub timeout_secs: u64,
    pub colab_offload_enabled: bool,
}

type HostLock = crate::platform::ExclusiveFileLock;

fn repository_text(repository: &Path) -> String {
    repository.to_string_lossy().into_owned()
}

fn host_root(config_dir: &Path) -> Result<PathBuf> {
    Ok(crate::resource_resolver::Resolver::new(config_dir)
        .jobs_state()?
        .path)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut encoded = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}").expect("writing SHA-256 hex to String cannot fail");
    }
    encoded
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn result_exit_code(result: &JsonObject) -> Option<i32> {
    result
        .get("structuredContent")
        .and_then(Value::as_object)
        .and_then(|structured| structured.get("exit_code"))
        .and_then(Value::as_i64)
        .and_then(|code| i32::try_from(code).ok())
}

fn result_terminal_state(result: &JsonObject) -> &'static str {
    let cancelled = result
        .get("structuredContent")
        .and_then(Value::as_object)
        .and_then(|structured| structured.get("cancelled"))
        .and_then(Value::as_bool)
        == Some(true);
    if cancelled {
        "cancelled"
    } else if result
        .get("structuredContent")
        .and_then(|structured| structured.get("timed_out"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        "timed_out"
    } else if result.get("isError").and_then(Value::as_bool) == Some(true)
        || result_exit_code(result).is_some_and(|code| code != 0)
    {
        "failed"
    } else {
        "completed"
    }
}

fn job_from_state(_directory: &Path, state: &State, result: Option<&JsonObject>) -> Job {
    let terminal = state.terminal_state.clone().unwrap_or_else(|| {
        if state.state == "running" {
            "running".to_string()
        } else {
            result
                .map(result_terminal_state)
                .unwrap_or("unknown")
                .to_string()
        }
    });
    Job {
        job_id: state.nonce.clone(),
        command: state.command.clone(),
        state: terminal,
        pid: state.pid,
        started_at: state.started_at,
        completed_at: state.completed_at,
        exit_code: state
            .exit_code
            .or_else(|| result.and_then(result_exit_code)),
        stdout_tail: String::new(),
        stderr_tail: String::new(),
    }
}

fn repository_state_dir(config_dir: &Path, repository: &Path) -> Result<PathBuf> {
    let canonical = fs::canonicalize(repository).with_context(|| {
        format!(
            "managed execution repository {} is unavailable",
            repository.display()
        )
    })?;
    if canonical != repository {
        bail!("managed execution repository path is not canonical");
    }
    let digest = crate::workspace::state_key(config_dir, &canonical)?;
    Ok(host_root(config_dir)?.join(digest))
}

fn valid_job_id(job_id: &str) -> bool {
    !job_id.is_empty()
        && job_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn state_dir(config_dir: &Path, repository: &Path, job_id: &str) -> Result<PathBuf> {
    if !valid_job_id(job_id) {
        bail!("managed execution job_id is invalid");
    }
    Ok(repository_state_dir(config_dir, repository)?.join(job_id))
}

fn ensure_private_directory(path: &Path) -> Result<()> {
    if path.exists() {
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            bail!("managed execution state path is not a real directory");
        }
    } else {
        fs::create_dir_all(path)?;
    }
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn open_private(path: &Path, truncate: bool) -> Result<File> {
    let mut options = OpenOptions::new();
    options
        .create(true)
        .read(true)
        .write(true)
        .truncate(truncate);
    #[cfg(unix)]
    options.mode(0o600);
    let file = options.open(path)?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

fn lock(directory: &Path) -> Result<HostLock> {
    ensure_private_directory(directory)?;
    let file = open_private(&directory.join(LOCK_FILE), false)?;
    crate::platform::ExclusiveFileLock::new(file, "cannot lock managed execution state")
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("managed execution file has no parent")?;
    ensure_private_directory(parent)?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("state"),
        uuid::Uuid::new_v4()
    ));
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}
fn navigation_marker_for(directory: &Path, index_dir: &str) -> Result<PathBuf> {
    let root = directory
        .parent()
        .context("managed execution job directory has no repository state root")?;
    let job_id = directory
        .file_name()
        .and_then(|value| value.to_str())
        .context("managed execution job directory has no valid identity")?;
    if !valid_job_id(job_id) {
        bail!("managed execution job directory identity is invalid");
    }
    Ok(root.join(index_dir).join(job_id))
}

fn mark_navigation(directory: &Path, index_dir: &str, label: &[u8]) -> Result<()> {
    atomic_write(&navigation_marker_for(directory, index_dir)?, label)
}

fn remove_navigation_marker(directory: &Path, index_dir: &str) -> Result<()> {
    let marker = navigation_marker_for(directory, index_dir)?;
    match fs::remove_file(marker) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn mark_active(directory: &Path) -> Result<()> {
    mark_navigation(directory, ACTIVE_DIR, b"active\n")
}

fn remove_active_marker(directory: &Path) -> Result<()> {
    remove_navigation_marker(directory, ACTIVE_DIR)
}

fn mark_pending(directory: &Path) -> Result<()> {
    mark_navigation(directory, PENDING_DIR, b"pending\n")
}

fn remove_pending_marker(directory: &Path) -> Result<()> {
    remove_navigation_marker(directory, PENDING_DIR)
}

/// Rebuildable navigation metadata only. state.json remains the durable authority.
fn ensure_marker_index<F>(
    config_dir: &Path,
    repository: &Path,
    index_dir: &str,
    lock_name: &str,
    marker_label: &[u8],
    mut include: F,
) -> Result<PathBuf>
where
    F: FnMut(&Path) -> Result<bool>,
{
    let root = repository_state_dir(config_dir, repository)?;
    ensure_private_directory(&root)?;
    let index = root.join(index_dir);
    if index.exists() {
        ensure_private_directory(&index)?;
        return Ok(index);
    }

    let index_lock = open_private(&root.join(lock_name), false)?;
    let _index_lock = crate::platform::ExclusiveFileLock::new(
        index_lock,
        "cannot lock managed execution navigation index",
    )?;
    if index.exists() {
        ensure_private_directory(&index)?;
        return Ok(index);
    }

    let temporary = root.join(format!("{index_dir}-{}.tmp", uuid::Uuid::new_v4()));
    ensure_private_directory(&temporary)?;
    let rebuild = (|| {
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let Some(job_id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !valid_job_id(&job_id) {
                continue;
            }
            let directory = entry.path();
            if include(&directory)? {
                atomic_write(&temporary.join(job_id), marker_label)?;
            }
        }
        fs::rename(&temporary, &index)?;
        Ok::<_, anyhow::Error>(())
    })();
    if rebuild.is_err() {
        let _ = fs::remove_dir_all(&temporary);
    }
    rebuild?;
    Ok(index)
}

fn ensure_active_index(config_dir: &Path, repository: &Path) -> Result<PathBuf> {
    ensure_marker_index(
        config_dir,
        repository,
        ACTIVE_DIR,
        ACTIVE_INDEX_LOCK_FILE,
        b"active\n",
        |directory| {
            let Some(state) = read_state(directory)? else {
                return Ok(false);
            };
            validate_state(&state, repository)?;
            Ok(state.state == "running" && owned_process(state.pid, &state.nonce))
        },
    )
}

fn ensure_pending_index(config_dir: &Path, repository: &Path) -> Result<PathBuf> {
    ensure_marker_index(
        config_dir,
        repository,
        PENDING_DIR,
        PENDING_INDEX_LOCK_FILE,
        b"pending\n",
        |directory| Ok(directory.join(AWARENESS_PENDING_FILE).is_file()),
    )
}
/// Rebuildable chronological navigation for managed-execution history.
/// The index never supplies job state; every returned id is resolved through state.json.
fn rebuild_history_index(root: &Path, repository: &Path, index: &Path) -> Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Some(job_id) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !valid_job_id(&job_id) {
            continue;
        }
        let Some(state) = read_state(&entry.path())? else {
            continue;
        };
        validate_state(&state, repository)?;
        entries.push((state.started_at, state.nonce));
    }
    entries.sort();
    let mut bytes = Vec::new();
    for (started_at, job_id) in entries {
        writeln!(&mut bytes, "{started_at}\t{job_id}")?;
    }
    atomic_write(index, &bytes)
}

fn ensure_history_index(config_dir: &Path, repository: &Path) -> Result<PathBuf> {
    let root = repository_state_dir(config_dir, repository)?;
    ensure_private_directory(&root)?;
    let index = root.join(HISTORY_INDEX_FILE);
    if index.is_file() {
        return Ok(index);
    }
    let lock_file = open_private(&root.join(HISTORY_INDEX_LOCK_FILE), false)?;
    let _lock = crate::platform::ExclusiveFileLock::new(
        lock_file,
        "cannot lock managed execution history index",
    )?;
    if !index.is_file() {
        rebuild_history_index(&root, repository, &index)?;
    }
    Ok(index)
}

fn append_history_record(index: &Path, started_at: u64, job_id: &str) -> Result<()> {
    let root = index
        .parent()
        .context("managed execution history index has no parent")?;
    let lock_file = open_private(&root.join(HISTORY_INDEX_LOCK_FILE), false)?;
    let _lock = crate::platform::ExclusiveFileLock::new(
        lock_file,
        "cannot lock managed execution history index",
    )?;
    let existing = fs::read(index).unwrap_or_default();
    let duplicate = existing.split(|byte| *byte == b'\n').any(|line| {
        std::str::from_utf8(line)
            .ok()
            .and_then(|line| line.split_once('\t'))
            .is_some_and(|(_, id)| id == job_id)
    });
    if duplicate {
        return Ok(());
    }
    let mut options = OpenOptions::new();
    options.append(true).read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut file = options.open(index)?;
    writeln!(file, "{started_at}\t{job_id}")?;
    Ok(())
}

fn parse_history_line(line: &[u8]) -> Result<String> {
    if line.len() > HISTORY_LINE_LIMIT {
        bail!("managed execution history index record is too large");
    }
    let line = std::str::from_utf8(line).context("managed execution history index is not UTF-8")?;
    let (started_at, job_id) = line
        .split_once('\t')
        .context("managed execution history index record is malformed")?;
    started_at
        .parse::<u64>()
        .context("managed execution history timestamp is malformed")?;
    if !valid_job_id(job_id) {
        bail!("managed execution history job identity is malformed");
    }
    Ok(job_id.to_owned())
}

/// Read only the requested newest history window from the tail of the derived index.
fn history_page_ids(index: &Path, offset: usize, limit: usize) -> Result<Vec<String>> {
    let mut file = File::open(index)?;
    let mut position = file.metadata()?.len();
    let mut carry = Vec::<u8>::new();
    let mut seen = HashSet::new();
    let mut skipped = 0usize;
    let mut ids = Vec::with_capacity(limit);

    while position > 0 && ids.len() < limit {
        let start = position.saturating_sub(HISTORY_READ_CHUNK as u64);
        let length = usize::try_from(position - start).unwrap_or(HISTORY_READ_CHUNK);
        file.seek(SeekFrom::Start(start))?;
        let mut chunk = vec![0u8; length];
        file.read_exact(&mut chunk)?;
        chunk.extend_from_slice(&carry);

        let parts = chunk.split(|byte| *byte == b'\n').collect::<Vec<_>>();
        let first_complete = usize::from(start != 0);
        for line in parts[first_complete..].iter().rev() {
            if line.is_empty() {
                continue;
            }
            let job_id = parse_history_line(line)?;
            if !seen.insert(job_id.clone()) {
                continue;
            }
            if skipped < offset {
                skipped += 1;
                continue;
            }
            ids.push(job_id);
            if ids.len() == limit {
                break;
            }
        }
        carry = if start == 0 {
            Vec::new()
        } else {
            parts.first().copied().unwrap_or_default().to_vec()
        };
        if carry.len() > HISTORY_LINE_LIMIT {
            bail!("managed execution history index record is too large");
        }
        position = start;
    }
    Ok(ids)
}

fn write_state(directory: &Path, state: &State) -> Result<()> {
    atomic_write(
        &directory.join(STATE_FILE),
        &serde_json::to_vec(state).context("cannot encode managed execution state")?,
    )
}

fn read_state(directory: &Path) -> Result<Option<State>> {
    let path = directory.join(STATE_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path)?;
    let state: State =
        serde_json::from_slice(&bytes).context("managed execution state is malformed")?;
    Ok(Some(state))
}

fn validate_state(state: &State, repository: &Path) -> Result<()> {
    if state.version != VERSION
        || state.repository != repository_text(repository)
        || state.nonce.is_empty()
        || state.pid == 0
    {
        bail!("managed execution state identity is invalid");
    }
    if state.state != "running" && state.state != "complete" {
        bail!("managed execution state discriminator is invalid");
    }
    Ok(())
}

fn owned_process(pid: u32, nonce: &str) -> bool {
    crate::platform::managed_process_matches(pid, NONCE_ENV, nonce)
}

fn result_bytes(directory: &Path) -> Result<Vec<u8>> {
    fs::read(directory.join(RESULT_FILE)).context("managed execution result is unavailable")
}

fn decode_result(directory: &Path, expected_sha256: &str) -> Result<JsonObject> {
    let bytes = result_bytes(directory)?;
    let digest = sha256_hex(&bytes);
    if digest != expected_sha256 {
        bail!("managed execution result SHA-256 is invalid");
    }
    serde_json::from_slice(&bytes).context("managed execution result is malformed")
}

fn cleanup_terminal_executor(directory: &Path) -> Result<bool> {
    match fs::remove_file(directory.join(EXECUTOR_FILE)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn complete_state(
    directory: &Path,
    mut state: State,
    result: &JsonObject,
    terminal_state: &str,
) -> Result<()> {
    let bytes = serde_json::to_vec(result).context("cannot encode managed execution result")?;
    let digest = sha256_hex(&bytes);
    atomic_write(&directory.join(RESULT_FILE), &bytes)?;
    state.state = "complete".to_string();
    state.completed_at = Some(now_millis());
    state.exit_code = result_exit_code(result);
    state.terminal_state = Some(terminal_state.to_string());
    state.result_sha256 = Some(digest);
    write_state(directory, &state)?;
    // The executor is launch-only. Durable state/result/log remain authoritative after completion.
    // Windows may still have the executable open while the helper publishes completion, so cleanup
    // is best-effort here and retried by terminal status/reconciliation paths.
    let _ = cleanup_terminal_executor(directory);
    // Active markers are derived navigation only; durable completion must not depend on cleanup.
    let _ = remove_active_marker(directory);
    Ok(())
}

fn stale_result(message: &str) -> JsonObject {
    mcp::tool_error_result(
        ToolErrorContentCode::InternalError,
        message,
        Some(serde_json::from_value(json!({"source":"runner.host_job"})).unwrap_or_default()),
    )
}

fn stable_status(directory: &Path, repository: &Path) -> Result<Option<Status>> {
    let Some(state) = read_state(directory)? else {
        return Ok(Some(Status::Idle));
    };
    validate_state(&state, repository)?;
    if state.state == "complete" {
        let digest = state
            .result_sha256
            .as_deref()
            .context("managed execution complete state has no result SHA-256")?;
        let result = decode_result(directory, digest)?;
        let _ = cleanup_terminal_executor(directory);
        return Ok(Some(Status::Complete {
            job: job_from_state(directory, &state, Some(&result)),
            result,
        }));
    }
    if owned_process(state.pid, &state.nonce) {
        return Ok(Some(Status::Running {
            job: job_from_state(directory, &state, None),
        }));
    }
    Ok(None)
}

fn status_unlocked(directory: &Path, repository: &Path) -> Result<Status> {
    if let Some(status) = stable_status(directory, repository)? {
        return Ok(status);
    }
    let mut state =
        read_state(directory)?.context("managed execution running state disappeared")?;
    validate_state(&state, repository)?;

    // The helper writes result bytes before the complete state. If the Runner observes the
    // narrow exit race, promote those verified bytes instead of fabricating a duplicate run.
    let result_path = directory.join(RESULT_FILE);
    if result_path.is_file() {
        let bytes = result_bytes(directory)?;
        let digest = sha256_hex(&bytes);
        let result: JsonObject = serde_json::from_slice(&bytes)
            .context("managed execution terminal result is malformed")?;
        state.state = "complete".to_string();
        state.completed_at.get_or_insert_with(now_millis);
        state.exit_code = result_exit_code(&result);
        state
            .terminal_state
            .get_or_insert_with(|| result_terminal_state(&result).to_string());
        state.result_sha256 = Some(digest);
        write_state(directory, &state)?;
        let _ = cleanup_terminal_executor(directory);
        return Ok(Status::Complete {
            job: job_from_state(directory, &state, Some(&result)),
            result,
        });
    }

    // Dead PID + no terminal result is a failed host job, never permission to replay it.
    let result = stale_result(
        "managed execution host process disappeared before publishing a terminal result",
    );
    complete_state(directory, state.clone(), &result, "interrupted")?;
    let completed =
        read_state(directory)?.context("managed execution interrupted state disappeared")?;
    Ok(Status::Complete {
        job: job_from_state(directory, &completed, Some(&result)),
        result,
    })
}

pub(crate) fn reconcile_stale(config_dir: &Path) -> Result<usize> {
    let root = host_root(config_dir)?;
    if !root.exists() {
        return Ok(0);
    }
    ensure_private_directory(&root)?;

    let mut reconciled = 0usize;
    for workspace_entry in fs::read_dir(&root)? {
        let workspace_entry = workspace_entry?;
        if !workspace_entry.file_type()?.is_dir() {
            continue;
        }
        for entry in fs::read_dir(workspace_entry.path())? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let Some(job_id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !valid_job_id(&job_id) {
                continue;
            }

            let directory = entry.path();
            let _lock = lock(&directory)?;
            let Some(state) = read_state(&directory)? else {
                continue;
            };
            if state.state != "running" {
                if state.state == "complete" {
                    let _ = cleanup_terminal_executor(&directory);
                }
                continue;
            }

            let repository = PathBuf::from(&state.repository);
            if matches!(
                status_unlocked(&directory, &repository)?,
                Status::Complete { .. }
            ) {
                reconciled = reconciled.saturating_add(1);
            }
        }
    }
    Ok(reconciled)
}

#[derive(Debug, Clone, Serialize)]
pub struct LogChunk {
    pub job_id: String,
    pub offset: u64,
    pub next_offset: u64,
    pub data: String,
    pub at_end: bool,
}

pub fn read_log_with_limit(
    config_dir: &Path,
    repository: &Path,
    job_id: &str,
    offset: u64,
    max_bytes: usize,
) -> Result<Option<LogChunk>> {
    if max_bytes == 0 {
        bail!("managed execution output max_bytes must be positive");
    }
    read_log_inner(config_dir, repository, job_id, offset, Some(max_bytes))
}

fn read_log_inner(
    config_dir: &Path,
    repository: &Path,
    job_id: &str,
    offset: u64,
    max_bytes: Option<usize>,
) -> Result<Option<LogChunk>> {
    let directory = state_dir(config_dir, repository, job_id)?;
    if !directory.is_dir() {
        return Ok(None);
    }
    let _lock = lock(&directory)?;
    let Some(state) = read_state(&directory)? else {
        return Ok(None);
    };
    validate_state(&state, repository)?;
    if state.nonce != job_id {
        return Ok(None);
    }
    let path = directory.join(LOG_FILE);
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Some(LogChunk {
                job_id: job_id.to_string(),
                offset: 0,
                next_offset: 0,
                data: String::new(),
                at_end: true,
            }));
        }
        Err(error) => return Err(error.into()),
    };
    let length = file.metadata()?.len();
    let start = offset.min(length);
    file.seek(SeekFrom::Start(start))?;
    let remaining = length.saturating_sub(start);
    let take = max_bytes
        .map(|limit| remaining.min(limit as u64))
        .unwrap_or(remaining);
    let take = usize::try_from(take).unwrap_or(usize::MAX);
    let mut bytes = vec![0u8; take];
    file.read_exact(&mut bytes)?;
    let next_offset = start + bytes.len() as u64;
    Ok(Some(LogChunk {
        job_id: job_id.to_string(),
        offset: start,
        next_offset,
        data: String::from_utf8_lossy(&bytes).into_owned(),
        at_end: next_offset >= length,
    }))
}

pub fn status(config_dir: &Path, repository: &Path, job_id: &str) -> Result<Option<Status>> {
    let directory = state_dir(config_dir, repository, job_id)?;
    if !directory.is_dir() {
        return Ok(None);
    }
    if let Some(status) = stable_status(&directory, repository)? {
        return Ok(Some(status));
    }
    let _lock = lock(&directory)?;
    Ok(Some(status_unlocked(&directory, repository)?))
}

pub(crate) fn correlation(
    config_dir: &Path,
    repository: &Path,
    job_id: &str,
) -> Result<Option<ToolCorrelation>> {
    let directory = state_dir(config_dir, repository, job_id)?;
    if !directory.is_dir() {
        return Ok(None);
    }
    let _lock = lock(&directory)?;
    let Some(state) = read_state(&directory)? else {
        return Ok(None);
    };
    validate_state(&state, repository)?;
    let path = directory.join("tool-correlation.json");
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    Ok(Some(
        serde_json::from_slice(&bytes).context("managed execution correlation is invalid")?,
    ))
}
fn job_summary_unlocked(directory: &Path, repository: &Path) -> Result<Option<Job>> {
    let Some(state) = read_state(directory)? else {
        return Ok(None);
    };
    validate_state(&state, repository)?;
    if state.state == "complete" {
        return Ok(Some(job_from_state(directory, &state, None)));
    }
    if owned_process(state.pid, &state.nonce) {
        return Ok(Some(job_from_state(directory, &state, None)));
    }
    Ok(match status_unlocked(directory, repository)? {
        Status::Idle => None,
        Status::Running { job } | Status::Complete { job, .. } => Some(job),
    })
}

fn invalidate_history_index(index: &Path) -> Result<()> {
    let root = index
        .parent()
        .context("managed execution history index has no parent")?;
    let lock_file = open_private(&root.join(HISTORY_INDEX_LOCK_FILE), false)?;
    let _lock = crate::platform::ExclusiveFileLock::new(
        lock_file,
        "cannot lock managed execution history index",
    )?;
    match fs::remove_file(index) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Newest-first, server-side bounded history page. The derived index chooses candidate ids;
/// state.json remains authoritative for every item returned to a caller.
pub fn jobs_page(
    config_dir: &Path,
    repository: &Path,
    offset: usize,
    limit: usize,
) -> Result<(Vec<Job>, bool)> {
    if limit == 0 {
        return Ok((Vec::new(), false));
    }
    let root = repository_state_dir(config_dir, repository)?;
    if !root.is_dir() {
        return Ok((Vec::new(), false));
    }

    let mut repaired = false;
    loop {
        let index = ensure_history_index(config_dir, repository)?;
        let requested = limit.saturating_add(1);
        let ids = match history_page_ids(&index, offset, requested) {
            Ok(ids) => ids,
            Err(error) if !repaired => {
                invalidate_history_index(&index)?;
                repaired = true;
                let _ = error;
                continue;
            }
            Err(error) => return Err(error),
        };
        let has_more = ids.len() > limit;
        let mut jobs = Vec::with_capacity(limit);
        let mut stale = false;
        for job_id in ids.into_iter().take(limit) {
            let directory = root.join(job_id);
            if !directory.is_dir() {
                stale = true;
                continue;
            }
            let _lock = lock(&directory)?;
            match job_summary_unlocked(&directory, repository)? {
                Some(job) => jobs.push(job),
                None => stale = true,
            }
        }
        if stale && !repaired {
            invalidate_history_index(&index)?;
            repaired = true;
            continue;
        }
        return Ok((jobs, has_more));
    }
}

pub fn statuses(config_dir: &Path, repository: &Path) -> Result<Vec<Status>> {
    let root = repository_state_dir(config_dir, repository)?;
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut statuses = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Some(job_id) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !valid_job_id(&job_id) {
            continue;
        }
        let directory = entry.path();
        let _lock = lock(&directory)?;
        let status = status_unlocked(&directory, repository)?;
        if !matches!(status, Status::Idle) {
            statuses.push(status);
        }
    }
    statuses.sort_by_key(|status| match status {
        Status::Idle => 0,
        Status::Running { job } | Status::Complete { job, .. } => job.started_at,
    });
    Ok(statuses)
}

/// Lightweight projection for observers that care only about live work.
/// A rebuildable marker directory bounds steady-state work to active/stale candidates; each
/// candidate is still reconciled against authoritative state.json under the normal job lock.
pub fn running_jobs(config_dir: &Path, repository: &Path) -> Result<Vec<Job>> {
    let root = repository_state_dir(config_dir, repository)?;
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let active = ensure_active_index(config_dir, repository)?;
    let mut jobs = Vec::new();
    for entry in fs::read_dir(active)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let Some(job_id) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !valid_job_id(&job_id) {
            continue;
        }
        let directory = root.join(&job_id);
        let _lock = lock(&directory)?;
        match status_unlocked(&directory, repository)? {
            Status::Running { job } => jobs.push(job),
            Status::Idle | Status::Complete { .. } => {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    jobs.sort_by_key(|job| job.started_at);
    Ok(jobs)
}

/// Only explicitly Turn-scoped jobs are eligible. Legacy/unclassified jobs survive.
pub(crate) fn cleanup_ended_turns(config: &Path, repository: &Path) -> Result<()> {
    let history = crate::repository_history::RepositoryHistory::open(config, repository)?;
    for job in running_jobs(config, repository)? {
        let Some(owner) = correlation(config, repository, &job.job_id)? else { continue; };
        if !owner.turn_scoped { continue; }
        let Some(turn_id) = owner.turn_id.as_deref() else { continue; };
        if history.turn(&owner.session_id, turn_id)?.is_none_or(|turn| turn.status != "active") {
            // request_stop validates the persisted job nonce/process identity under its lock.
            request_stop(config, repository, &job.job_id)?;
        }
    }
    Ok(())
}

pub fn pending_terminal_jobs(config_dir: &Path, repository: &Path) -> Result<Vec<Job>> {
    let root = repository_state_dir(config_dir, repository)?;
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let index = ensure_pending_index(config_dir, repository)?;
    let mut pending = Vec::new();
    for entry in fs::read_dir(index)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let Some(job_id) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !valid_job_id(&job_id) {
            continue;
        }
        let directory = root.join(job_id);
        if !directory.is_dir() {
            let _ = fs::remove_file(entry.path());
            continue;
        }
        let _lock = lock(&directory)?;
        match status_unlocked(&directory, repository)? {
            Status::Complete { job, .. } => pending.push(job),
            Status::Running { .. } => {}
            Status::Idle => {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    pending.sort_by_key(|job| job.started_at);
    Ok(pending)
}

pub fn mark_terminal_delivered(config_dir: &Path, repository: &Path, job_id: &str) -> Result<bool> {
    let directory = state_dir(config_dir, repository, job_id)?;
    if !directory.is_dir() {
        return Ok(false);
    }
    let _lock = lock(&directory)?;
    if !matches!(
        status_unlocked(&directory, repository)?,
        Status::Complete { .. }
    ) {
        return Ok(false);
    }
    let pending = directory.join(AWARENESS_PENDING_FILE);
    let removed = match fs::remove_file(pending) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    let _ = remove_pending_marker(&directory);
    Ok(removed)
}

pub fn has_running(config_dir: &Path, repository: &Path) -> Result<bool> {
    Ok(!running_jobs(config_dir, repository)?.is_empty())
}

fn prepare_executor(directory: &Path) -> Result<PathBuf> {
    let source = std::env::current_exe().context("cannot resolve repository-runner executable")?;
    #[cfg(test)]
    let source = {
        let mut source = source;
        let binary_name = if cfg!(windows) {
            "repository-runner.exe"
        } else {
            "repository-runner"
        };
        if let Some(debug_root) = source.parent().and_then(Path::parent) {
            let candidate = debug_root.join(binary_name);
            if candidate.is_file() {
                source = candidate;
            }
        }
        source
    };
    let executor = directory.join(EXECUTOR_FILE);
    if executor.exists() {
        fs::remove_file(&executor)?;
    }
    if fs::hard_link(&source, &executor).is_err() {
        fs::copy(&source, &executor)?;
    }
    #[cfg(unix)]
    fs::set_permissions(&executor, fs::Permissions::from_mode(0o700))?;
    Ok(executor)
}

fn request_job_id(config_dir: &Path, repository: &Path, key: Option<&str>) -> Result<String> {
    if key.is_some_and(str::is_empty) {
        bail!("managed execution idempotency_key must be non-empty");
    }
    let workspace = crate::workspace::state_key(config_dir, repository)?;
    Ok(key
        .map(|key| sha256_hex(format!("managed-execution:{workspace}:{key}").as_bytes()))
        .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()))
}

pub(crate) fn request_exists(
    config_dir: &Path,
    repository: &Path,
    idempotency_key: &str,
) -> Result<bool> {
    let job_id = request_job_id(config_dir, repository, Some(idempotency_key))?;
    Ok(state_dir(config_dir, repository, &job_id)?.is_dir())
}

pub fn start(
    config_dir: &Path,
    repository: &Path,
    execution: &crate::execution_target::ExecutionTarget,
    command: &str,
    timeout_secs: u64,
    colab_offload_enabled: bool,
    idempotency_key: Option<&str>,
) -> Result<Start> {
    start_with_correlation(
        config_dir,
        repository,
        execution,
        command,
        timeout_secs,
        colab_offload_enabled,
        idempotency_key,
        None,
    )
}

// Keep execution parameters explicit here so idempotency and correlation stay auditable.
#[allow(clippy::too_many_arguments)]
pub(crate) fn start_with_correlation(
    config_dir: &Path,
    repository: &Path,
    execution: &crate::execution_target::ExecutionTarget,
    command: &str,
    timeout_secs: u64,
    colab_offload_enabled: bool,
    idempotency_key: Option<&str>,
    correlation: Option<ToolCorrelation>,
) -> Result<Start> {
    if command.is_empty() {
        bail!("managed execution command must be non-empty");
    }
    let nonce = request_job_id(config_dir, repository, idempotency_key)?;
    let directory = state_dir(config_dir, repository, &nonce)?;
    let _lock = lock(&directory)?;
    let _active = ensure_active_index(config_dir, repository)?;
    let _pending = ensure_pending_index(config_dir, repository)?;
    let history = ensure_history_index(config_dir, repository)?;
    let request_fingerprint = idempotency_key
        .map(|_| {
            serde_json::to_vec(&(execution, command, timeout_secs, colab_offload_enabled))
                .map(|bytes| sha256_hex(&bytes))
        })
        .transpose()?;
    if let Some(state) = read_state(&directory)? {
        validate_state(&state, repository)?;
        if state.request_fingerprint != request_fingerprint {
            bail!(
                "managed execution idempotency_key is already bound to different command parameters"
            );
        }
        let stored_owner: Option<ToolCorrelation> = fs::read(directory.join("tool-correlation.json"))
            .ok().map(|bytes| serde_json::from_slice(&bytes)).transpose()?;
        if stored_owner.as_ref().is_some_and(|owner| owner.turn_scoped)
            != correlation.as_ref().is_some_and(|owner| owner.turn_scoped) {
            bail!("managed execution idempotency_key has a different resource lifetime");
        }
        return Ok(Start::Existing {
            status: status_unlocked(&directory, repository)?,
        });
    }
    let started_at = now_millis();
    // Record navigation before process creation. Failed starts can leave only a harmless derived
    // row, which jobs_page detects and rebuilds away; successful jobs can never be omitted.
    append_history_record(&history, started_at, &nonce)?;
    atomic_write(&directory.join(AWARENESS_PENDING_FILE), b"pending\n")?;
    mark_pending(&directory)?;
    // Mark before process creation. If a later start step fails, exact reconciliation removes
    // the harmless stale marker; a successfully started process is never absent from navigation.
    mark_active(&directory)?;
    let executor = prepare_executor(&directory)?;
    let log = open_private(&directory.join(LOG_FILE), true)?;
    let log_stderr = log.try_clone()?;
    let managed_process = crate::platform::prepare_managed_process(&nonce)?;
    let mut child = Command::new(&executor);
    child
        .arg(HELPER_COMMAND)
        .arg("--config-dir")
        .arg(config_dir)
        .arg("--repository")
        .arg(repository)
        .arg("--state-dir")
        .arg(&directory)
        .arg("--timeout-secs")
        .arg(timeout_secs.to_string())
        .arg("--colab-offload-enabled")
        .arg(colab_offload_enabled.to_string())
        .env(NONCE_ENV, &nonce)
        .envs({
            let mut environment = BTreeMap::new();
            crate::components::augment_tool_environment(config_dir, &mut environment)?;
            environment
        })
        .stdin(Stdio::piped())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_stderr));
    crate::platform::configure_std_process_group(&mut child);
    let mut child = child
        .spawn()
        .context("cannot launch managed execution host process")?;
    let pid = child.id();
    let mut stdin = child
        .stdin
        .take()
        .context("managed execution host process has no stdin")?;
    // Dropping std::process::Child does not reap it. Keep the existing worker
    // independent of the call, while collecting its exit on every terminal path.
    let _reaper = reap_worker(child)?;
    managed_process.assign(pid)?;
    let state = State {
        version: VERSION,
        repository: repository_text(repository),
        nonce,
        pid,
        state: "running".to_string(),
        command: command.to_string(),
        started_at,
        completed_at: None,
        exit_code: None,
        terminal_state: None,
        result_sha256: None,
        execution: execution.clone(),
        request_fingerprint,
    };
    write_state(&directory, &state)?;
    if let Some(correlation) = correlation {
        atomic_write(
            &directory.join("tool-correlation.json"),
            &serde_json::to_vec(&correlation)?,
        )?;
    }
    let job = job_from_state(&directory, &state, None);
    stdin.write_all(command.as_bytes())?;
    drop(stdin);
    Ok(Start::Started { job })
}

fn reap_worker(mut child: std::process::Child) -> Result<std::thread::JoinHandle<std::io::Result<std::process::ExitStatus>>> {
    std::thread::Builder::new().name("managed-job-exit".into())
        .spawn(move || child.wait()).context("cannot collect managed execution worker exit")
}

#[cfg(test)]
pub(crate) struct TestRunningJob {
    child: std::process::Child,
    directory: PathBuf,
    job_id: String,
    _managed_process: crate::platform::ManagedProcessLaunch,
}

#[cfg(test)]
impl TestRunningJob {
    pub(crate) fn job_id(&self) -> &str {
        &self.job_id
    }

    pub(crate) fn complete_success(&mut self) -> Result<()> {
        let _lock = lock(&self.directory)?;
        let state = read_state(&self.directory)?.context("test managed job state is missing")?;
        let result = mcp::structured_result(json!({"exit_code": 0}));
        complete_state(&self.directory, state, &result, "completed")
    }

    pub(crate) fn reap_after_stop(&mut self) -> Result<()> {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            if self.child.try_wait()?.is_some() {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                bail!("test managed job did not exit after stop request");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
impl Drop for TestRunningJob {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[cfg(test)]
fn ensure_test_workspace_registration(config_dir: &Path, repository: &Path) -> Result<()> {
    if crate::workspace::id_for_root(config_dir, repository).is_ok() {
        return Ok(());
    }
    let repository = fs::canonicalize(repository)?;
    let mut config = crate::core::runtime_config::RuntimeConfig::load_or_default(config_dir)?;
    config.projects.insert(
        format!("host-job-test-{}", uuid::Uuid::new_v4().simple()),
        crate::core::runtime_config::ProjectConfig {
            repository: repository.to_string_lossy().into_owned(),
            workspace_id: None,
            visible: true,
            instructions: String::new(),
            execution_target: None,
        },
    );
    config.save(config_dir)
}

#[cfg(test)]
pub(crate) fn test_running_job(config_dir: &Path, repository: &Path) -> Result<TestRunningJob> {
    ensure_test_workspace_registration(config_dir, repository)?;
    let nonce = uuid::Uuid::new_v4().simple().to_string();
    let directory = state_dir(config_dir, repository, &nonce)?;
    let _lock = lock(&directory)?;
    let cancel_file = directory.join(CANCEL_FILE);
    fs::write(
        directory.join(LOG_FILE),
        concat!(
            r#"DEVELOPER_PROGRESS {"stage":3,"stages":5,"label":"x86_64 Runner release build","next":"x86 setup → package → verify"}"#,
            "\nCompiling repository-runner v20.5.1\n",
        ),
    )?;
    #[cfg(unix)]
    let mut child = {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            r#"while [ ! -f "$REPOSITORY_RUNTIME_TEST_CANCEL_FILE" ]; do sleep 0.05; done"#,
        ]);
        command
    };
    #[cfg(windows)]
    let mut child = {
        let mut command = Command::new("powershell.exe");
        command.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "while (-not (Test-Path -LiteralPath $env:REPOSITORY_RUNTIME_TEST_CANCEL_FILE)) { Start-Sleep -Milliseconds 50 }",
        ]);
        command
    };
    child
        .env(NONCE_ENV, &nonce)
        .env("REPOSITORY_RUNTIME_TEST_CANCEL_FILE", &cancel_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::platform::configure_std_process_group(&mut child);
    let managed_process = crate::platform::prepare_managed_process(&nonce)?;
    let child = child
        .spawn()
        .context("cannot launch managed execution test host process")?;
    let pid = child.id();
    managed_process.assign_for_test(pid)?;
    atomic_write(&directory.join(AWARENESS_PENDING_FILE), b"pending\n")?;
    write_state(
        &directory,
        &State {
            version: VERSION,
            repository: repository_text(repository),
            nonce: nonce.clone(),
            pid,
            state: "running".to_string(),
            command: "test-running-job".to_string(),
            started_at: now_millis(),
            completed_at: None,
            exit_code: None,
            terminal_state: None,
            result_sha256: None,
            execution: crate::execution_target::ExecutionTarget::Native,
            request_fingerprint: None,
        },
    )?;

    while !owned_process(pid, &nonce) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(TestRunningJob {
        child,
        directory,
        job_id: nonce,
        _managed_process: managed_process,
    })
}
#[cfg(test)]
pub(crate) fn test_running_job_for_request(
    config_dir: &Path,
    repository: &Path,
    command: &str,
    timeout_secs: u64,
    colab_offload_enabled: bool,
    idempotency_key: &str,
) -> Result<TestRunningJob> {
    ensure_test_workspace_registration(config_dir, repository)?;
    let execution = crate::execution_target::ExecutionTarget::Native;
    let nonce = request_job_id(config_dir, repository, Some(idempotency_key))?;
    let directory = state_dir(config_dir, repository, &nonce)?;
    let _lock = lock(&directory)?;
    let cancel_file = directory.join(CANCEL_FILE);
    fs::write(directory.join(LOG_FILE), b"test durable managed job\n")?;

    #[cfg(unix)]
    let mut child = {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            r#"while [ ! -f "$REPOSITORY_RUNTIME_TEST_CANCEL_FILE" ]; do sleep 0.05; done"#,
        ]);
        command
    };
    #[cfg(windows)]
    let mut child = {
        let mut command = Command::new("powershell.exe");
        command.args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "while (-not (Test-Path -LiteralPath $env:REPOSITORY_RUNTIME_TEST_CANCEL_FILE)) { Start-Sleep -Milliseconds 50 }",
        ]);
        command
    };
    child
        .env(NONCE_ENV, &nonce)
        .env("REPOSITORY_RUNTIME_TEST_CANCEL_FILE", &cancel_file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::platform::configure_std_process_group(&mut child);
    let managed_process = crate::platform::prepare_managed_process(&nonce)?;
    let child = child
        .spawn()
        .context("cannot launch durable managed execution request fixture")?;
    let pid = child.id();
    managed_process.assign_for_test(pid)?;
    atomic_write(&directory.join(AWARENESS_PENDING_FILE), b"pending\n")?;
    let request_fingerprint = sha256_hex(&serde_json::to_vec(&(
        &execution,
        command,
        timeout_secs,
        colab_offload_enabled,
    ))?);
    write_state(
        &directory,
        &State {
            version: VERSION,
            repository: repository_text(repository),
            nonce: nonce.clone(),
            pid,
            state: "running".to_string(),
            command: command.to_string(),
            started_at: now_millis(),
            completed_at: None,
            exit_code: None,
            terminal_state: None,
            result_sha256: None,
            execution,
            request_fingerprint: Some(request_fingerprint),
        },
    )?;
    while !owned_process(pid, &nonce) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(TestRunningJob {
        child,
        directory,
        job_id: nonce,
        _managed_process: managed_process,
    })
}

pub fn request_stop(config_dir: &Path, repository: &Path, job_id: &str) -> Result<Option<Status>> {
    let directory = state_dir(config_dir, repository, job_id)?;
    if !directory.is_dir() {
        return Ok(None);
    }
    let _lock = lock(&directory)?;
    let status = status_unlocked(&directory, repository)?;
    if matches!(status, Status::Running { .. }) {
        atomic_write(&directory.join(CANCEL_FILE), b"cancel\n")?;
    }
    Ok(Some(status))
}

fn parse_flag(arguments: &mut impl Iterator<Item = String>, expected: &str) -> Result<String> {
    if arguments.next().as_deref() != Some(expected) {
        bail!("invalid managed execution helper arguments");
    }
    arguments
        .next()
        .context("managed execution helper argument value is missing")
}

pub fn helper_arguments<I>(arguments: I) -> Result<HelperArguments>
where
    I: IntoIterator<Item = String>,
{
    let mut arguments = arguments.into_iter();
    let config_dir = PathBuf::from(parse_flag(&mut arguments, "--config-dir")?);
    let repository = PathBuf::from(parse_flag(&mut arguments, "--repository")?);
    let state_dir = PathBuf::from(parse_flag(&mut arguments, "--state-dir")?);
    let timeout_secs = parse_flag(&mut arguments, "--timeout-secs")?
        .parse::<u64>()
        .context("managed execution helper timeout is invalid")?;
    let colab_offload_enabled = parse_flag(&mut arguments, "--colab-offload-enabled")?
        .parse::<bool>()
        .context("managed execution helper Colab policy is invalid")?;
    if arguments.next().is_some() {
        bail!("invalid managed execution helper arguments");
    }
    Ok(HelperArguments {
        config_dir,
        repository,
        state_dir,
        timeout_secs,
        colab_offload_enabled,
    })
}

async fn finish_stopped_child(child: &mut crate::platform::ShellChild) {
    let termination = child.termination();
    #[cfg(unix)]
    let _ = termination.terminate_and_wait().await;
    #[cfg(windows)]
    let _ = termination.terminate();
    let _ = child.wait().await;
}

async fn execute_local(
    arguments: &HelperArguments,
    execution: &crate::execution_target::ExecutionTarget,
    command: &str,
    cancellation: &CancellationToken,
) -> Result<rmcp::model::CallToolResult> {
    let mut child = execution
        .spawn_inherited_shell(command, &arguments.repository)
        .await?;

    let timeout = async {
        if arguments.timeout_secs == 0 {
            std::future::pending::<()>().await;
        } else {
            tokio::time::sleep(Duration::from_secs(arguments.timeout_secs)).await;
        }
    };
    tokio::pin!(timeout);

    tokio::select! {
        status = child.wait() => {
            let status = status.context("managed execution command wait failed")?;
            let exit_code = status.code();
            let payload = json!({"exit_code": exit_code});
            if status.success() {
                Ok(rmcp::model::CallToolResult::structured(payload))
            } else {
                Ok(rmcp::model::CallToolResult::structured_error(payload))
            }
        }
        _ = cancellation.cancelled() => {
            finish_stopped_child(&mut child).await;
            Ok(rmcp::model::CallToolResult::structured_error(
                json!({"exit_code": null, "cancelled": true})
            ))
        }
        _ = &mut timeout => {
            finish_stopped_child(&mut child).await;
            Ok(rmcp::model::CallToolResult::structured_error(
                json!({"exit_code": null, "timed_out": true})
            ))
        }
    }
}

async fn execute_colab(
    arguments: &HelperArguments,
    command: &str,
    cancellation: &CancellationToken,
) -> Result<rmcp::model::CallToolResult> {
    let mut tool_arguments = JsonObject::new();
    tool_arguments.insert("command".into(), Value::String(command.to_string()));
    if arguments.timeout_secs > 0 {
        tool_arguments.insert("timeout_secs".into(), json!(arguments.timeout_secs));
    }
    let result = crate::colab_offload::execute(
        arguments.repository.clone(),
        "shell",
        &tool_arguments,
        cancellation,
    )
    .await?;
    let encoded = serde_json::to_value(&result).context("cannot encode Colab result")?;
    if let Some(content) = encoded.get("content").and_then(Value::as_array) {
        let mut stdout = std::io::stdout().lock();
        for item in content {
            if let Some(text) = item.get("text").and_then(Value::as_str) {
                let _ = writeln!(stdout, "{text}");
            }
        }
        let _ = stdout.flush();
    }
    let payload = json!({
        "exit_code": encoded
            .get("structuredContent")
            .and_then(|value| value.get("exit_code"))
            .cloned()
            .unwrap_or(Value::Null),
        "compute": "colab"
    });
    if encoded.get("isError").and_then(Value::as_bool) == Some(true) {
        Ok(rmcp::model::CallToolResult::structured_error(payload))
    } else {
        Ok(rmcp::model::CallToolResult::structured(payload))
    }
}

async fn execute_helper(
    arguments: &HelperArguments,
    execution: &crate::execution_target::ExecutionTarget,
    command: String,
) -> Result<JsonObject> {
    let cancellation = CancellationToken::new();
    let cancel_file = arguments.state_dir.join(CANCEL_FILE);
    // Register first, then check the durable file, including a stop written before launch.
    let events = DirectoryEvents::new(&arguments.state_dir)?;
    let watch = async {
        loop {
            if cancel_file.is_file() {
                cancellation.cancel();
                return Ok::<_, anyhow::Error>(());
            }
            events.changed().await?;
        }
    };
    let execute = async {
        if let Some(payload) = command.strip_prefix(STATIC_VIEW_COMMAND_PREFIX) {
            let spec: crate::preview::StaticViewSpec =
                serde_json::from_str(payload).context("invalid internal static-view job")?;
            crate::preview::run_static_view(&spec, &cancellation).await
        } else if arguments.colab_offload_enabled {
            execute_colab(arguments, &command, &cancellation).await
        } else {
            execute_local(arguments, execution, &command, &cancellation).await
        }
    };
    tokio::pin!(watch, execute);
    let result = tokio::select! {
        result = &mut execute => result,
        result = &mut watch => {
            if let Err(error) = result {
                cancellation.cancel();
                let _ = execute.await;
                return Err(error);
            }
            execute.await
        }
    };
    let result = result?;
    match serde_json::to_value(result).context("cannot encode managed execution result")? {
        Value::Object(object) => Ok(object),
        _ => bail!("managed execution result did not encode as an object"),
    }
}

pub async fn run_helper(arguments: HelperArguments) -> Result<()> {
    let repository = fs::canonicalize(&arguments.repository)?;
    let nonce = std::env::var(NONCE_ENV).context("managed execution helper nonce is absent")?;
    if nonce.is_empty() {
        bail!("managed execution helper nonce is empty");
    }
    if repository != arguments.repository
        || state_dir(&arguments.config_dir, &repository, &nonce)? != arguments.state_dir
    {
        bail!("managed execution helper state identity does not match repository/job");
    }
    let _managed_process = crate::platform::adopt_managed_process(&nonce)?;

    let mut command = String::new();
    std::io::stdin().read_to_string(&mut command)?;
    let owned_state =
        read_state(&arguments.state_dir)?.context("managed execution helper state disappeared")?;
    validate_state(&owned_state, &repository)?;
    if owned_state.nonce != nonce
        || owned_state.pid != std::process::id()
        || owned_state.state != "running"
    {
        bail!("managed execution helper does not own this job state");
    }
    let result = if command.is_empty() {
        stale_result("managed execution host received an empty command")
    } else {
        match execute_helper(&arguments, &owned_state.execution, command).await {
            Ok(result) => result,
            Err(error) => mcp::internal_tool_error(&error),
        }
    };
    let _lock = lock(&arguments.state_dir)?;
    let current =
        read_state(&arguments.state_dir)?.context("managed execution helper state disappeared")?;
    if current.nonce != nonce || current.pid != std::process::id() || current.state != "running" {
        bail!("managed execution helper ownership changed before completion");
    }
    let terminal_state = result_terminal_state(&result);
    complete_state(&arguments.state_dir, current, &result, terminal_state)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn turn_resources_reaps_finished_worker_without_leaving_zombie() {
        let child = Command::new("/bin/sh").args(["-c", "exit 0"]).spawn().unwrap();
        let pid = child.id();
        assert!(reap_worker(child).unwrap().join().unwrap().unwrap().success());
        assert!(!Path::new("/proc").join(pid.to_string()).exists());
    }

    #[test]
    fn artifact_preview_execution_turn_cleanup_preserves_durable_service_until_stop() {
        let root = std::env::temp_dir().join(format!("developer-resource-cleanup-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let temporary = test_running_job(&root, &root).unwrap();
        let service = test_running_job(&root, &root).unwrap();
        let legacy = test_running_job(&root, &root).unwrap();
        let history = crate::repository_history::RepositoryHistory::open(&root, &root).unwrap();
        history.ensure_conversation("chat", 1, "fixture").unwrap();
        let (turn, _) = history.ensure_turn("chat", Some("one"), Some(b"work"), 2, None).unwrap();
        for (job, turn_scoped) in [(&temporary, true), (&service, false)] {
            let owner = ToolCorrelation {session_id:"chat".into(), turn_id:Some(turn.turn_id.clone()), linked_event_id:"event".into(), turn_scoped};
            atomic_write(&job.directory.join("tool-correlation.json"), &serde_json::to_vec(&owner).unwrap()).unwrap();
        }
        cleanup_ended_turns(&root, &root).unwrap();
        assert!(!temporary.directory.join(CANCEL_FILE).exists());
        history.finalize_turn_with_state("chat", &turn.turn_id, 3, "completed", None).unwrap();
        cleanup_ended_turns(&root, &root).unwrap();
        cleanup_ended_turns(&root, &root).unwrap();
        assert!(temporary.directory.join(CANCEL_FILE).exists());
        assert!(!service.directory.join(CANCEL_FILE).exists());
        assert!(!legacy.directory.join(CANCEL_FILE).exists());
        request_stop(&root, &root, service.job_id()).unwrap();
        assert!(service.directory.join(CANCEL_FILE).exists(), "durable managed service stops only on explicit stop/terminal/timeout");
        drop((temporary, service, legacy));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn idempotent_job_identity_cannot_alias_another_workspace_task() {
        let root =
            std::env::temp_dir().join(format!("developer-key-scope-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        crate::core::runtime_config::RuntimeConfig::default()
            .save(&root)
            .unwrap();
        let first = crate::workspace::create_ephemeral(&root, Some("first")).unwrap();
        let second = crate::workspace::create_ephemeral(&root, Some("second")).unwrap();
        let first_id = request_job_id(&root, &first.root, Some("required-build")).unwrap();
        let retry_id = request_job_id(&root, &first.root, Some("required-build")).unwrap();
        let other_id = request_job_id(&root, &second.root, Some("required-build")).unwrap();
        assert_eq!(first_id, retry_id);
        assert_ne!(
            first_id, other_id,
            "Runner-scoped MCP task IDs must never select another workspace's job"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn idempotent_retry_recovers_persisted_result_without_replaying_or_rebinding() {
        let root =
            std::env::temp_dir().join(format!("developer-idempotency-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let running = test_running_job(&root, &root).unwrap();
        let key = "required-build";
        let command = "echo exactly-once";
        let execution = crate::execution_target::ExecutionTarget::Native;
        let nonce = request_job_id(&root, &root, Some(key)).unwrap();
        let directory = state_dir(&root, &root, &nonce).unwrap();
        let mut state = read_state(&running.directory).unwrap().unwrap();
        state.nonce = nonce.clone();
        state.command = command.into();
        state.request_fingerprint = Some(sha256_hex(
            &serde_json::to_vec(&(&execution, command, 0_u64, false)).unwrap(),
        ));
        let result = mcp::structured_result(json!({"exit_code": 0}));
        let guard = lock(&directory).unwrap();
        fs::write(directory.join(EXECUTOR_FILE), b"executor").unwrap();
        complete_state(&directory, state, &result, "completed").unwrap();
        drop(guard);
        assert!(!directory.join(EXECUTOR_FILE).exists());
        let bytes = fs::read(directory.join(RESULT_FILE)).unwrap();
        for _ in 0..2 {
            match start(&root, &root, &execution, command, 0, false, Some(key)).unwrap() {
                Start::Existing {
                    status:
                        Status::Complete {
                            job,
                            result: recovered,
                        },
                } => {
                    assert_eq!(job.job_id, nonce);
                    assert_eq!(job.state, "completed");
                    assert_eq!(recovered, result);
                }
                other => panic!("retry must recover exact persisted job: {other:?}"),
            }
        }
        assert_eq!(fs::read(directory.join(RESULT_FILE)).unwrap(), bytes);
        assert!(
            start(
                &root,
                &root,
                &execution,
                "different command",
                0,
                false,
                Some(key)
            )
            .is_err()
        );
        assert!(start(&root, &root, &execution, command, 1, false, Some(key)).is_err());
        assert!(start(&root, &root, &execution, command, 0, true, Some(key)).is_err());
        assert!(start(&root, &root, &execution, command, 0, false, Some("")).is_err());
        drop(running);
        fs::remove_dir_all(root).unwrap();
    }


    #[test]
    fn running_job_reconciliation_keeps_executor() {
        let root = std::env::temp_dir().join(format!(
            "developer-running-executor-retention-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let running = test_running_job(&root, &root).unwrap();
        fs::write(running.directory.join(EXECUTOR_FILE), b"executor").unwrap();

        assert_eq!(reconcile_stale(&root).unwrap(), 0);
        assert!(running.directory.join(EXECUTOR_FILE).is_file());

        drop(running);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_terminal_reconciliation_compacts_executor_and_preserves_durable_truth() {
        let root = std::env::temp_dir().join(format!(
            "developer-terminal-executor-compaction-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        ensure_test_workspace_registration(&root, &root).unwrap();
        let job_id = "legacy-terminal-executor";
        let directory = state_dir(&root, &root, job_id).unwrap();
        ensure_private_directory(&directory).unwrap();
        fs::write(directory.join(LOG_FILE), b"durable log\n").unwrap();
        atomic_write(&directory.join(AWARENESS_PENDING_FILE), b"pending\n").unwrap();
        mark_pending(&directory).unwrap();
        let result = mcp::structured_result(json!({"exit_code": 0}));
        complete_state(
            &directory,
            State {
                version: VERSION,
                repository: repository_text(&root),
                nonce: job_id.into(),
                pid: u32::MAX,
                state: "running".into(),
                command: "legacy terminal".into(),
                started_at: now_millis(),
                completed_at: None,
                exit_code: None,
                terminal_state: None,
                result_sha256: None,
                execution: crate::execution_target::ExecutionTarget::Native,
                request_fingerprint: None,
            },
            &result,
            "completed",
        )
        .unwrap();
        fs::write(directory.join(EXECUTOR_FILE), b"legacy executor").unwrap();

        assert_eq!(reconcile_stale(&root).unwrap(), 0);
        assert!(!directory.join(EXECUTOR_FILE).exists());
        assert_eq!(fs::read(directory.join(LOG_FILE)).unwrap(), b"durable log\n");
        assert!(pending_terminal_jobs(&root, &root)
            .unwrap()
            .iter()
            .any(|job| job.job_id == job_id));
        match status(&root, &root, job_id).unwrap().unwrap() {
            Status::Complete { job, result: recovered } => {
                assert_eq!(job.state, "completed");
                assert_eq!(recovered, result);
            }
            other => panic!("terminal compaction must preserve durable status: {other:?}"),
        }

        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn job_history_pages_are_newest_first_and_do_not_load_terminal_payloads() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-job-page-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        ensure_test_workspace_registration(&repository, &repository).unwrap();
        let state_root = repository_state_dir(&repository, &repository).unwrap();
        ensure_private_directory(&state_root).unwrap();

        for sequence in 0u64..100 {
            let job_id = format!("job{sequence:03}");
            let directory = state_root.join(&job_id);
            ensure_private_directory(&directory).unwrap();
            write_state(
                &directory,
                &State {
                    version: VERSION,
                    repository: repository_text(&repository),
                    nonce: job_id,
                    pid: 1,
                    state: "complete".into(),
                    command: format!("command-{sequence}"),
                    started_at: sequence,
                    completed_at: Some(sequence + 1),
                    exit_code: Some(0),
                    terminal_state: Some("completed".into()),
                    // Deliberately invalid and with no result.json: history lists must not load payloads.
                    result_sha256: Some("not-a-real-digest".into()),
                    execution: crate::execution_target::ExecutionTarget::Native,
                    request_fingerprint: None,
                },
            )
            .unwrap();
        }

        let index = ensure_history_index(&repository, &repository).unwrap();
        assert!(index.is_file());
        fs::remove_file(index).unwrap();
        let (rebuilt, _) = jobs_page(&repository, &repository, 0, 3).unwrap();
        assert_eq!(
            rebuilt
                .iter()
                .map(|job| job.job_id.as_str())
                .collect::<Vec<_>>(),
            vec!["job099", "job098", "job097"]
        );

        // Once navigation exists, historical pages must not rescan unrelated state files.
        // Corrupt 80 older states; the newest two pages must remain fully readable.
        for sequence in 0u64..80 {
            let directory = state_root.join(format!("job{sequence:03}"));
            atomic_write(&directory.join(STATE_FILE), b"deliberately malformed").unwrap();
        }

        let (first, first_more) = jobs_page(&repository, &repository, 0, 10).unwrap();
        assert!(first_more);
        assert_eq!(first.len(), 10);
        assert_eq!(first[0].job_id, "job099");
        assert_eq!(first[9].job_id, "job090");

        let (second, second_more) = jobs_page(&repository, &repository, 10, 10).unwrap();
        assert!(second_more);
        assert_eq!(second.len(), 10);
        assert_eq!(second[0].job_id, "job089");
        assert_eq!(second[9].job_id, "job080");
        fs::remove_dir_all(repository).unwrap();
    }
    #[test]
    fn timeout_and_cancellation_have_distinct_terminal_states() {
        let timeout = serde_json::json!({"isError":true,"structuredContent":{"timed_out":true,"exit_code":null}});
        assert_eq!(
            result_terminal_state(timeout.as_object().unwrap()),
            "timed_out"
        );
        let cancelled = serde_json::json!({"isError":true,"structuredContent":{"cancelled":true,"exit_code":null}});
        assert_eq!(
            result_terminal_state(cancelled.as_object().unwrap()),
            "cancelled"
        );
    }

    #[test]
    fn explicit_cancellation_is_cancelled_not_failed() {
        let cancelled = serde_json::json!({
            "isError": true,
            "structuredContent": {
                "cancelled": true,
                "exit_code": null
            }
        })
        .as_object()
        .unwrap()
        .clone();
        assert_eq!(result_terminal_state(&cancelled), "cancelled");

        let failed = serde_json::json!({
            "isError": true,
            "structuredContent": {
                "cancelled": false,
                "exit_code": 1
            }
        })
        .as_object()
        .unwrap()
        .clone();
        assert_eq!(result_terminal_state(&failed), "failed");
    }
    #[test]
    fn managed_state_snapshots_execution_target_and_legacy_state_defaults_native() {
        let state = State {
            version: VERSION,
            repository: r"C:\repo".into(),
            nonce: "phase4".into(),
            pid: 42,
            state: "running".into(),
            command: "pwd".into(),
            started_at: 1,
            completed_at: None,
            exit_code: None,
            terminal_state: None,
            result_sha256: None,
            execution: crate::execution_target::ExecutionTarget::Wsl {
                distribution: "DeveloperWSL".into(),
                repository: "/mnt/c/repo".into(),
            },
            request_fingerprint: None,
        };
        let encoded = serde_json::to_value(&state).unwrap();
        assert_eq!(encoded["execution"]["kind"], "wsl");
        assert_eq!(encoded["execution"]["distribution"], "DeveloperWSL");
        assert_eq!(encoded["execution"]["repository"], "/mnt/c/repo");

        let mut legacy = encoded;
        legacy.as_object_mut().unwrap().remove("execution");
        let restored: State = serde_json::from_value(legacy).unwrap();
        assert_eq!(
            restored.execution,
            crate::execution_target::ExecutionTarget::Native
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn managed_local_execution_uses_captured_wsl_target_when_explicitly_requested() {
        let Some(distribution) = std::env::var_os("DEVELOPER_TEST_WSL_DISTRIBUTION")
            .map(|value| value.to_string_lossy().into_owned())
        else {
            return;
        };
        let root = std::env::temp_dir().join(format!(
            "developer-managed-wsl-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let resolved = crate::execution_target::resolve(
            &root,
            &root,
            Some(&crate::execution_target::ExecutionTargetConfig::Wsl { distribution }),
        )
        .await
        .unwrap();
        let linux_repository = resolved.target.repository_path(&root);
        let arguments = HelperArguments {
            config_dir: root.clone(),
            repository: root.clone(),
            state_dir: root.clone(),
            timeout_secs: 5,
            colab_offload_enabled: false,
        };
        let result = execute_local(
            &arguments,
            &resolved.target,
            r#"printf '%s' "$(pwd)" > managed-wsl-path.txt"#,
            &CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_ne!(
            serde_json::to_value(result).unwrap()["isError"].as_bool(),
            Some(true)
        );
        assert_eq!(
            fs::read_to_string(root.join("managed-wsl-path.txt"))
                .unwrap()
                .trim(),
            linux_repository
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn directory_events_observe_atomic_publication_without_a_timer() {
        let directory = std::env::temp_dir().join(format!(
            "developer-directory-events-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&directory).unwrap();
        let events = DirectoryEvents::new(&directory).unwrap();
        atomic_write(&directory.join(CANCEL_FILE), b"cancel\n").unwrap();
        tokio::time::timeout(Duration::from_secs(2), events.changed())
            .await
            .unwrap()
            .unwrap();
        assert!(directory.join(CANCEL_FILE).is_file());
        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn job_events_observe_helper_death_without_a_state_write() {
        let repository =
            std::env::temp_dir().join(format!("developer-process-events-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let mut running = test_running_job(&repository, &repository).unwrap();
        let events = JobEvents::new(
            &repository,
            &repository,
            running.job_id(),
            running.child.id(),
        )
        .unwrap();
        running.child.kill().unwrap();
        running.child.wait().unwrap();
        tokio::time::timeout(Duration::from_secs(2), events.changed())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            status(&repository, &repository, running.job_id()).unwrap(),
            Some(Status::Complete { .. })
        ));
        drop(running);
        fs::remove_dir_all(repository).unwrap();
    }

    #[tokio::test]
    async fn process_exit_observer_can_be_bounded_without_stopping_job() {
        let repository = std::env::temp_dir().join(format!(
            "developer-process-timeout-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let mut running = test_running_job(&repository, &repository).unwrap();
        let events = JobEvents::new(
            &repository,
            &repository,
            running.job_id(),
            running.child.id(),
        )
        .unwrap();

        let observed =
            tokio::time::timeout(Duration::from_millis(100), events.process_exited()).await;
        assert!(observed.is_err());
        assert!(matches!(
            status(&repository, &repository, running.job_id()).unwrap(),
            Some(Status::Running { .. })
        ));

        running.child.kill().unwrap();
        running.child.wait().unwrap();
        tokio::time::timeout(Duration::from_secs(2), events.process_exited())
            .await
            .unwrap()
            .unwrap();
        drop(running);
        fs::remove_dir_all(repository).unwrap();
    }

    #[tokio::test]
    async fn helper_honors_cancel_written_before_observer_registration() {
        let directory =
            std::env::temp_dir().join(format!("developer-early-cancel-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&directory).unwrap();
        atomic_write(&directory.join(CANCEL_FILE), b"cancel\n").unwrap();
        let arguments = HelperArguments {
            config_dir: directory.clone(),
            repository: directory.clone(),
            state_dir: directory.clone(),
            timeout_secs: 0,
            colab_offload_enabled: false,
        };
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            execute_helper(
                &arguments,
                &crate::execution_target::ExecutionTarget::Native,
                "command-must-not-run".to_string(),
            ),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(result.get("isError").and_then(Value::as_bool), Some(true));
        assert_eq!(
            result
                .get("structuredContent")
                .and_then(|content| content.get("cancelled"))
                .and_then(Value::as_bool),
            Some(true)
        );
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn helper_arguments_carry_the_runtime_colab_policy() {
        let arguments = helper_arguments([
            "--config-dir".to_string(),
            "/tmp/config".to_string(),
            "--repository".to_string(),
            "/tmp/repository".to_string(),
            "--state-dir".to_string(),
            "/tmp/state".to_string(),
            "--timeout-secs".to_string(),
            "0".to_string(),
            "--colab-offload-enabled".to_string(),
            "true".to_string(),
        ])
        .unwrap();
        assert_eq!(
            arguments.timeout_secs, 0,
            "zero is the internal no-deadline sentinel"
        );
        assert!(arguments.colab_offload_enabled);
    }

    #[test]
    fn running_status_keeps_log_authority_separate() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-host-job-live-log-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let running = test_running_job(&repository, &repository).unwrap();
        let job_id = running.job_id().to_string();
        let directory = state_dir(&repository, &repository, &job_id).unwrap();
        fs::write(
            directory.join(LOG_FILE),
            "Compiling repository-runner v20.5.1\nrustc: release + LTO\n",
        )
        .unwrap();

        match status(&repository, &repository, &job_id).unwrap().unwrap() {
            Status::Running { job } => {
                assert!(job.stdout_tail.is_empty());
                assert!(job.stderr_tail.is_empty());
            }
            _ => panic!("live job must remain running"),
        }
        let log = read_log_with_limit(&repository, &repository, &job_id, 0, 65_536)
            .unwrap()
            .unwrap();
        assert!(log.data.contains("Compiling repository-runner"));

        drop(running);
        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn live_log_reads_are_job_scoped_and_incremental_by_byte_offset() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-host-job-log-offset-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let running = test_running_job(&repository, &repository).unwrap();
        let job_id = running.job_id().to_string();

        let first = read_log_with_limit(&repository, &repository, &job_id, 0, 65_536)
            .unwrap()
            .expect("current job log must exist");
        assert!(first.data.contains("Compiling repository-runner"));
        assert!(first.next_offset > first.offset);

        let none_yet =
            read_log_with_limit(&repository, &repository, &job_id, first.next_offset, 65_536)
                .unwrap()
                .expect("current job log identity must remain valid");
        assert!(none_yet.data.is_empty());
        assert_eq!(none_yet.offset, first.next_offset);
        assert_eq!(none_yet.next_offset, first.next_offset);
        assert!(
            read_log_with_limit(&repository, &repository, "wrong-job-id", 0, 65_536)
                .unwrap()
                .is_none()
        );

        let directory = state_dir(&repository, &repository, &job_id).unwrap();
        let mut log = OpenOptions::new()
            .append(true)
            .open(directory.join(LOG_FILE))
            .unwrap();
        writeln!(log, "next-live-chunk").unwrap();
        log.flush().unwrap();
        let second =
            read_log_with_limit(&repository, &repository, &job_id, first.next_offset, 65_536)
                .unwrap()
                .expect("current job log must still exist");
        assert_eq!(second.data, "next-live-chunk\n");
        assert_eq!(second.offset, first.next_offset);
        assert!(second.next_offset > second.offset);

        drop(running);
        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn multiple_running_jobs_share_no_repository_slot() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-host-job-concurrency-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let first = test_running_job(&repository, &repository).unwrap();
        let second = test_running_job(&repository, &repository).unwrap();
        assert_ne!(first.job_id(), second.job_id());

        let running = statuses(&repository, &repository).unwrap();
        assert_eq!(
            running
                .iter()
                .filter(|status| matches!(status, Status::Running { .. }))
                .count(),
            2
        );
        assert!(matches!(
            status(&repository, &repository, first.job_id()).unwrap(),
            Some(Status::Running { .. })
        ));
        assert!(matches!(
            status(&repository, &repository, second.job_id()).unwrap(),
            Some(Status::Running { .. })
        ));

        drop(first);
        drop(second);
        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn running_jobs_skips_terminal_result_payloads() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-running-job-projection-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        let mut completed = test_running_job(&repository, &repository).unwrap();
        completed.complete_success().unwrap();
        fs::write(
            completed.directory.join(RESULT_FILE),
            b"corrupt-terminal-payload",
        )
        .unwrap();
        let active = test_running_job(&repository, &repository).unwrap();

        let jobs = running_jobs(&repository, &repository).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].job_id, active.job_id());

        drop(active);
        drop(completed);
        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn ephemeral_workspace_job_state_is_isolated_by_workspace_identity() {
        let root = std::env::temp_dir().join(format!(
            "developer-workspace-job-isolation-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        fs::create_dir_all(&config_dir).unwrap();
        crate::core::runtime_config::RuntimeConfig::default()
            .save(&config_dir)
            .unwrap();

        let first = crate::workspace::create_ephemeral(&config_dir, Some("X")).unwrap();
        let second = crate::workspace::create_ephemeral(&config_dir, Some("Y")).unwrap();
        let first_state = state_dir(&config_dir, &first.root, "same-job").unwrap();
        let second_state = state_dir(&config_dir, &second.root, "same-job").unwrap();

        assert_ne!(first_state, second_state);
        assert!(
            first_state.starts_with(
                crate::resource_resolver::Resolver::new(&config_dir)
                    .jobs_state()
                    .unwrap()
                    .path
            )
        );
        assert!(
            second_state.starts_with(
                crate::resource_resolver::Resolver::new(&config_dir)
                    .jobs_state()
                    .unwrap()
                    .path
            )
        );

        fs::create_dir_all(&first_state).unwrap();
        fs::create_dir_all(&second_state).unwrap();
        fs::write(first_state.join(LOG_FILE), b"first").unwrap();
        fs::write(second_state.join(LOG_FILE), b"second").unwrap();
        assert_eq!(fs::read(first_state.join(LOG_FILE)).unwrap(), b"first");
        assert_eq!(fs::read(second_state.join(LOG_FILE)).unwrap(), b"second");

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn state_directory_is_workspace_and_job_keyed_and_stale_record_fails_closed() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-host-job-test-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        ensure_test_workspace_registration(&repository, &repository).unwrap();
        let job_id = "definitely-not-a-live-process";
        let directory = state_dir(&repository, &repository, job_id).unwrap();
        let _lock = lock(&directory).unwrap();
        write_state(
            &directory,
            &State {
                version: VERSION,
                repository: repository_text(&repository),
                nonce: job_id.to_string(),
                pid: u32::MAX,
                state: "running".to_string(),
                command: "stale-test".to_string(),
                started_at: now_millis(),
                completed_at: None,
                exit_code: None,
                terminal_state: None,
                result_sha256: None,
                execution: crate::execution_target::ExecutionTarget::Native,
                request_fingerprint: None,
            },
        )
        .unwrap();
        let status = status_unlocked(&directory, &repository).unwrap();
        match status {
            Status::Complete { job, result } => {
                assert_eq!(job.state, "interrupted");
                assert_eq!(result.get("isError").and_then(Value::as_bool), Some(true));
            }
            _ => panic!("stale running state must become a terminal error"),
        }
        fs::remove_dir_all(repository).unwrap();
    }

    #[test]
    fn runner_load_reconciles_stale_durable_jobs_once_without_replay() {
        let repository = std::env::temp_dir().join(format!(
            "repository-runtime-host-job-reconcile-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir(&repository).unwrap();
        let repository = fs::canonicalize(repository).unwrap();
        ensure_test_workspace_registration(&repository, &repository).unwrap();
        fs::write(
            repository.join("install.json"),
            br#"{"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"}"#,
        )
        .unwrap();

        let live = test_running_job(&repository, &repository).unwrap();
        let mut completed = test_running_job(&repository, &repository).unwrap();
        completed.complete_success().unwrap();
        let mut stale = test_running_job(&repository, &repository).unwrap();
        let stale_id = stale.job_id().to_string();
        let stale_pid = stale.child.id();
        let stale_directory = stale.directory.clone();
        fs::write(
            stale_directory.join(LOG_FILE),
            b"stale durable log must survive reconciliation\n",
        )
        .unwrap();
        stale.child.kill().unwrap();
        stale.child.wait().unwrap();
        assert!(!owned_process(stale_pid, &stale_id));

        let _runner = crate::server::Runner::load(repository.clone()).unwrap();

        let first_state = read_state(&stale_directory).unwrap().unwrap();
        assert_eq!(first_state.state, "complete");
        assert_eq!(first_state.terminal_state.as_deref(), Some("interrupted"));
        assert_eq!(first_state.pid, stale_pid);
        assert!(!owned_process(first_state.pid, &first_state.nonce));
        assert_eq!(
            fs::read(stale_directory.join(LOG_FILE)).unwrap(),
            b"stale durable log must survive reconciliation\n"
        );
        let first_result = fs::read(stale_directory.join(RESULT_FILE)).unwrap();
        let first_completed_at = first_state.completed_at;
        let first_result_sha256 = first_state.result_sha256.clone();
        assert!(
            pending_terminal_jobs(&repository, &repository)
                .unwrap()
                .iter()
                .any(|job| job.job_id == stale_id)
        );

        assert_eq!(reconcile_stale(&repository).unwrap(), 0);
        let second_state = read_state(&stale_directory).unwrap().unwrap();
        assert_eq!(second_state.completed_at, first_completed_at);
        assert_eq!(second_state.result_sha256, first_result_sha256);
        assert_eq!(
            fs::read(stale_directory.join(RESULT_FILE)).unwrap(),
            first_result
        );

        assert!(matches!(
            status(&repository, &repository, live.job_id()).unwrap(),
            Some(Status::Running { .. })
        ));
        match status(&repository, &repository, completed.job_id())
            .unwrap()
            .unwrap()
        {
            Status::Complete { job, .. } => assert_eq!(job.state, "completed"),
            _ => panic!("completed job must remain terminal and unchanged"),
        }

        drop(_runner);
        drop(live);
        drop(completed);
        drop(stale);
        fs::remove_dir_all(repository).unwrap();
    }
}

#[cfg(test)]
mod awareness_tests {
    use super::*;

    #[test]
    fn terminal_awareness_is_separate_from_durable_job_truth() {
        let root =
            std::env::temp_dir().join(format!("developer-awareness-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let repository = fs::canonicalize(&root).unwrap();
        ensure_test_workspace_registration(&repository, &repository).unwrap();
        let job_id = "awareness-terminal";
        let directory = state_dir(&repository, &repository, job_id).unwrap();
        let _lock = lock(&directory).unwrap();
        let state = State {
            version: VERSION,
            repository: repository_text(&repository),
            nonce: job_id.to_string(),
            pid: u32::MAX,
            state: "running".to_string(),
            command: "fixture".to_string(),
            started_at: now_millis(),
            completed_at: None,
            exit_code: None,
            terminal_state: None,
            result_sha256: None,
            execution: crate::execution_target::ExecutionTarget::Native,
            request_fingerprint: None,
        };
        write_state(&directory, &state).unwrap();
        atomic_write(&directory.join(AWARENESS_PENDING_FILE), b"pending\n").unwrap();
        let result = serde_json::from_value(json!({
            "content":[{"type":"text","text":"done"}],
            "isError":false
        }))
        .unwrap();
        complete_state(&directory, state, &result, "completed").unwrap();
        drop(_lock);

        let pending = pending_terminal_jobs(&repository, &repository).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].job_id, job_id);
        let before = status(&repository, &repository, job_id).unwrap().unwrap();

        assert!(mark_terminal_delivered(&repository, &repository, job_id).unwrap());
        assert!(
            pending_terminal_jobs(&repository, &repository)
                .unwrap()
                .is_empty()
        );
        assert!(!mark_terminal_delivered(&repository, &repository, job_id).unwrap());

        let after = status(&repository, &repository, job_id).unwrap().unwrap();
        match (before, after) {
            (
                Status::Complete {
                    job: before,
                    result: before_result,
                },
                Status::Complete {
                    job: after,
                    result: after_result,
                },
            ) => {
                assert_eq!(before.job_id, after.job_id);
                assert_eq!(before.state, after.state);
                assert_eq!(before_result, after_result);
            }
            _ => panic!("terminal job truth must remain complete"),
        }
        fs::remove_dir_all(root).unwrap();
    }
}
