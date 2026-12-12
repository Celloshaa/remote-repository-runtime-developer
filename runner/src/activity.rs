//! Owner-only, fail-open Activity journal. Mechanical invocation evidence and sparse authored
//! task checkpoints are separate records. Existing directory events provide resume; there is no
//! polling, queue, database, or second observability authority. Full-fidelity transport payloads
//! live only in private Activity blobs and are referenced by digest from the journal.
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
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
const SESSION_INDEX_FILE: &str = ".sessions-v1";
const SESSION_INDEX_LOCK_FILE: &str = ".sessions-v1.lock";
pub(crate) const SESSION_PAGE_DEFAULT: usize = 20;
const SESSION_PAGE_MAX: usize = 100;
pub(crate) const HISTORY_PAGE_DEFAULT: usize = 120;
const HISTORY_PAGE_MAX: usize = 240;
const ACTIVITY_READ_CHUNK: usize = 32 * 1024;
const ACTIVITY_LINE_LIMIT: usize = 256 * 1024;
const SESSION_INDEX_LINE_LIMIT: usize = 4 * 1024;
const SESSION_SUMMARY_TAIL: usize = 64;
const OPERATION_EVENT_INDEX_FILE: &str = ".operation-events-v1";
const OPERATION_EVENT_INDEX_LOCK_FILE: &str = ".operation-events-v1.lock";
const OPERATION_EVENT_INDEX_LINE_LIMIT: usize = 16 * 1024;
const CHECKPOINT_INDEX_FILE: &str = ".checkpoints-v2";
const OPERATION_INDEX_FILE: &str = ".operations-v2";
const CONTINUITY_INDEX_LOCK_FILE: &str = ".continuity-v2.lock";
const CONTINUITY_SUMMARY_FILE: &str = ".continuity-summary-v2.json";
const UNRESOLVED_OPERATION_DIR: &str = ".unresolved-operations-v2";
const CONTINUITY_INDEX_LINE_LIMIT: usize = 16 * 1024;
const CONTINUITY_OPERATION_LIMIT: usize = 16;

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
pub(crate) fn hash(value: &[u8]) -> String {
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
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionIndexEntry {
    session_id: String,
    started_at: u64,
}

type SessionHeader = (String, u64, Option<String>, Option<Value>);
type ReverseLine = (u64, Vec<u8>);
type ReverseLinePage = (Vec<ReverseLine>, Option<u64>);
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckpointIndexEntry {
    created_at: u64,
    session_id: String,
    sequence: u64,
    checkpoint_id: String,
    journal_offset: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationIndexEntry {
    updated_at: u64,
    session_id: String,
    operation_ref: String,
    journal_offset: u64,
    status: Status,
    tool: String,
    result_available: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ContinuitySummary {
    generation: String,
    checkpoint_total: usize,
    checkpoint_bounds: BTreeMap<String, u64>,
}

fn activity_index_lock(root: &Path, name: &str) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    let file = options.open(root.join(name))?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || !owner_only(&metadata) {
        bail!("Activity navigation lock must be a private regular file");
    }
    file.lock()?;
    Ok(file)
}

fn session_header(path: &Path) -> Result<Option<SessionHeader>> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Invalid private Activity journal");
    }
    let mut reader = BufReader::new(File::open(path)?);
    let mut line = Vec::new();
    if reader.read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    if line.last() != Some(&b'\n') {
        return Ok(None);
    }
    line.pop();
    let record: Record =
        serde_json::from_slice(&line).context("Invalid Activity session header")?;
    match record {
        Record::Session {
            session_id,
            started_at,
            title,
            context,
        } => {
            let expected = file(
                path.parent().context("Activity journal has no parent")?,
                &session_id,
            )?;
            if expected != path {
                bail!("Activity journal path does not match its session identity");
            }
            Ok(Some((session_id, started_at, title, context)))
        }
        _ => bail!("Invalid Activity session header"),
    }
}

fn rebuild_session_index(root: &Path, index: &Path) -> Result<()> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.path().extension().and_then(|value| value.to_str()) != Some("jsonl") {
            continue;
        }
        let Some((session_id, started_at, _, _)) = session_header(&entry.path())? else {
            continue;
        };
        entries.push(SessionIndexEntry {
            session_id,
            started_at,
        });
    }
    entries.sort_by_key(|entry| (entry.started_at, entry.session_id.clone()));
    let temporary = root.join(format!(".sessions-v1-{}.tmp", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(&temporary)?;
    writeln!(output, "#{}", Uuid::new_v4())?;
    for entry in entries {
        serde_json::to_writer(&mut output, &entry)?;
        output.write_all(b"\n")?;
    }
    drop(output);
    fs::rename(&temporary, index)?;
    Ok(())
}

fn session_index_generation(index: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(index)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Activity session index must be a private regular file");
    }
    let mut reader = BufReader::new(File::open(index)?);
    let mut line = Vec::new();
    let read = reader.read_until(b'\n', &mut line)?;
    if read == 0 || read > SESSION_INDEX_LINE_LIMIT || line.last() != Some(&b'\n') {
        bail!("Activity session index header is invalid");
    }
    line.pop();
    let text = std::str::from_utf8(&line).context("Activity session index header is not UTF-8")?;
    let generation = text
        .strip_prefix('#')
        .context("Activity session index header is invalid")?;
    let id = Uuid::parse_str(generation).context("Activity session index generation is invalid")?;
    Ok(id.to_string())
}

fn ensure_session_index(root: &Path) -> Result<PathBuf> {
    private_directory(root)?;
    let index = root.join(SESSION_INDEX_FILE);
    if index.is_file() && session_index_generation(&index).is_ok() {
        return Ok(index);
    }
    let _lock = activity_index_lock(root, SESSION_INDEX_LOCK_FILE)?;
    if index.is_file() && session_index_generation(&index).is_err() {
        fs::remove_file(&index)?;
    }
    if !index.is_file() {
        rebuild_session_index(root, &index)?;
    }
    Ok(index)
}

fn append_session_index(root: &Path, session_id: &str, started_at: u64) -> Result<()> {
    let index = ensure_session_index(root)?;
    let _lock = activity_index_lock(root, SESSION_INDEX_LOCK_FILE)?;
    let mut options = OpenOptions::new();
    options.append(true).read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(index)?;
    serde_json::to_writer(
        &mut output,
        &SessionIndexEntry {
            session_id: session_id.to_owned(),
            started_at,
        },
    )?;
    output.write_all(b"\n")?;
    Ok(())
}

fn reverse_lines(
    path: &Path,
    before: Option<u64>,
    limit: usize,
    line_limit: usize,
) -> Result<ReverseLinePage> {
    if limit == 0 {
        return Ok((Vec::new(), before));
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Activity page source must be a private regular file");
    }
    let mut input = File::open(path)?;
    let length = input.metadata()?.len();
    let end = before.unwrap_or(length);
    if end > length {
        bail!("Activity page cursor is beyond the available history");
    }
    if end > 0 {
        input.seek(SeekFrom::Start(end - 1))?;
        let mut boundary = [0u8; 1];
        input.read_exact(&mut boundary)?;
        if boundary[0] != b'\n' {
            bail!("Activity page cursor is not on a committed record boundary");
        }
    }

    let mut position = end;
    let mut carry = Vec::<u8>::new();
    let mut lines = Vec::with_capacity(limit);
    let mut oldest = None;
    while position > 0 && lines.len() < limit {
        let start = position.saturating_sub(ACTIVITY_READ_CHUNK as u64);
        let chunk_len = usize::try_from(position - start).unwrap_or(ACTIVITY_READ_CHUNK);
        input.seek(SeekFrom::Start(start))?;
        let mut combined = vec![0u8; chunk_len];
        input.read_exact(&mut combined)?;
        combined.extend_from_slice(&carry);

        let mut segments = Vec::new();
        let mut segment_start = 0usize;
        for (index, byte) in combined.iter().enumerate() {
            if *byte == b'\n' {
                segments.push((segment_start, index));
                segment_start = index + 1;
            }
        }
        let first_is_partial = start != 0;
        for (ordinal, (line_start, line_end)) in segments.iter().enumerate().rev() {
            if first_is_partial && ordinal == 0 {
                continue;
            }
            if line_end == line_start {
                continue;
            }
            let record = &combined[*line_start..*line_end];
            if record.len() > line_limit {
                bail!("Activity record exceeds the bounded page line limit");
            }
            let absolute = start
                .checked_add(*line_start as u64)
                .context("Activity page position overflow")?;
            lines.push((absolute, record.to_vec()));
            oldest = Some(absolute);
            if lines.len() == limit {
                break;
            }
        }

        if first_is_partial {
            let first_newline = combined.iter().position(|byte| *byte == b'\n');
            carry = match first_newline {
                Some(index) => combined[..=index].to_vec(),
                None => combined,
            };
            if carry.len() > line_limit.saturating_add(1) {
                bail!("Activity record exceeds the bounded page line limit");
            }
        } else {
            carry.clear();
        }
        position = start;
    }
    let next = oldest.filter(|offset| *offset > 0);
    Ok((lines, next))
}

fn journal_page(
    path: &Path,
    before: Option<u64>,
    limit: usize,
) -> Result<(Vec<Record>, Option<u64>)> {
    if before.is_none() {
        let metadata = fs::metadata(path)?;
        if metadata.len() > 0 {
            let mut input = File::open(path)?;
            input.seek(SeekFrom::End(-1))?;
            let mut last = [0u8; 1];
            input.read_exact(&mut last)?;
            if last[0] != b'\n' {
                drop(input);
                let _ = journal_records(path)?;
            }
        }
    }
    let (lines, next) = reverse_lines(path, before, limit, ACTIVITY_LINE_LIMIT)?;
    let records = lines
        .into_iter()
        .map(|(_, line)| {
            serde_json::from_slice::<Record>(&line)
                .context("Invalid committed Activity journal record")
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((records, next))
}

fn record_time(record: &Record) -> u64 {
    match record {
        Record::Session { started_at, .. } => *started_at,
        Record::Turn { turn } => turn.started_at,
        Record::Transport { boundary } => boundary.observed_at,
        Record::Operation { operation, .. } => operation.updated_at,
        Record::Span { span, .. } => span.ended_at.unwrap_or(span.started_at),
        Record::Handoff { handoff, .. } => handoff.created_at,
        Record::End { ended_at, .. } => *ended_at,
    }
}

fn session_summary(path: &Path) -> Result<Option<Value>> {
    let Some((session_id, started_at, title, context)) = session_header(path)? else {
        return Ok(None);
    };
    let (latest, _) = journal_page(path, None, SESSION_SUMMARY_TAIL)?;
    let last_activity = latest.first().map(record_time).unwrap_or(started_at);
    let ending = latest.iter().find_map(|record| match record {
        Record::End { outcome, ended_at } => Some(json!({"outcome":outcome,"ended_at":ended_at})),
        _ => None,
    });
    Ok(Some(json!({
        "session_id":session_id,
        "started_at":started_at,
        "title":title,
        "context":context,
        "last_activity":last_activity,
        "ending":ending
    })))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionPageCursor {
    version: u8,
    generation: String,
    before: u64,
}

fn encode_session_cursor(cursor: &SessionPageCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

fn decode_session_cursor(value: &str) -> Result<SessionPageCursor> {
    if value.is_empty() || value.len() > 1024 || !value.len().is_multiple_of(2) {
        bail!("Invalid Activity session cursor");
    }
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for index in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[index..index + 2])
            .context("Invalid Activity session cursor")?;
        decoded.push(u8::from_str_radix(pair, 16).context("Invalid Activity session cursor")?);
    }
    let cursor: SessionPageCursor =
        serde_json::from_slice(&decoded).context("Invalid Activity session cursor")?;
    if cursor.version != 1 || Uuid::parse_str(&cursor.generation).is_err() {
        bail!("Invalid Activity session cursor");
    }
    Ok(cursor)
}

fn session_page(
    directory: &Path,
    cursor: Option<&str>,
    limit: usize,
) -> Result<(Vec<Value>, Option<String>)> {
    if !(1..=SESSION_PAGE_MAX).contains(&limit) {
        bail!("Activity session page limit must be between 1 and {SESSION_PAGE_MAX}");
    }
    let mut repaired = false;
    loop {
        let index = ensure_session_index(directory)?;
        let generation = session_index_generation(&index)?;
        let before = match cursor {
            Some(value) => {
                let decoded = decode_session_cursor(value)?;
                if decoded.generation != generation {
                    bail!("Activity session cursor is stale");
                }
                Some(decoded.before)
            }
            None => None,
        };
        let requested = limit.saturating_add(1);
        let (lines, _) = match reverse_lines(&index, before, requested, SESSION_INDEX_LINE_LIMIT) {
            Ok(value) => value,
            Err(error) if !repaired => {
                let _ = fs::remove_file(&index);
                repaired = true;
                let _ = error;
                continue;
            }
            Err(error) => return Err(error),
        };
        let mut seen = HashSet::new();
        let mut sessions = Vec::with_capacity(limit);
        let mut stale = false;
        let mut next_before = None;
        let mut candidates = 0usize;
        for (offset, line) in lines {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: SessionIndexEntry = match serde_json::from_slice(&line) {
                Ok(entry) => entry,
                Err(error) if !repaired => {
                    stale = true;
                    let _ = error;
                    break;
                }
                Err(error) => return Err(error.into()),
            };
            if !seen.insert(entry.session_id.clone()) {
                stale = true;
                continue;
            }
            candidates += 1;
            let path = file(directory, &entry.session_id)?;
            if !path.is_file() {
                stale = true;
                continue;
            }
            match session_summary(&path)? {
                Some(summary) if summary["started_at"].as_u64() == Some(entry.started_at) => {
                    if sessions.len() < limit {
                        sessions.push(summary);
                        next_before = Some(offset);
                    }
                }
                _ => stale = true,
            }
        }
        if (stale || candidates < sessions.len()) && !repaired {
            let _ = fs::remove_file(&index);
            repaired = true;
            continue;
        }
        let has_more = candidates > limit;
        let next_cursor = if has_more {
            next_before
                .map(|before| {
                    encode_session_cursor(&SessionPageCursor {
                        version: 1,
                        generation,
                        before,
                    })
                })
                .transpose()?
        } else {
            None
        };
        return Ok((sessions, next_cursor));
    }
}
pub(crate) fn session_history_page(
    config: &Path,
    repository: &Path,
    cursor: Option<&str>,
    limit: usize,
) -> Result<(Vec<Value>, Option<String>)> {
    let directory = root(config, repository)?;
    if !directory.is_dir() {
        return Ok((Vec::new(), None));
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    session_page(&directory, cursor, limit)
}

#[derive(Clone)]
pub(crate) struct HistoryExportSession {
    pub(crate) session_id: String,
    pub(crate) started_at: u64,
    pub(crate) source_sha256: String,
    pub(crate) turns: Vec<Turn>,
    pub(crate) events: Vec<Value>,
}

pub(crate) fn history_export(
    config: &Path,
    repository: &Path,
) -> Result<Vec<HistoryExportSession>> {
    let directory = root(config, repository)?;
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;

    let mut sessions = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("jsonl") {
            continue;
        }
        let Some((session_id, started_at, _, _)) = session_header(&path)? else {
            continue;
        };
        let Some(records) = journal_records(&path)? else {
            continue;
        };
        let source_sha256 = hash(&fs::read(&path)?);
        let (_, _, _, _, _, turns, events) = project_history_page(records, &session_id, None);
        sessions.push(HistoryExportSession {
            session_id,
            started_at,
            source_sha256,
            turns,
            events,
        });
    }
    sessions.sort_by(|left, right| {
        left.started_at
            .cmp(&right.started_at)
            .then_with(|| left.session_id.cmp(&right.session_id))
    });
    Ok(sessions)
}

#[derive(Default)]
struct State {
    sequence: u64,
    task: Option<String>,
    current_turn_id: Option<String>,
    current_objective: Option<String>,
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

    pub(crate) fn restored(
        id: String,
        started_at: u64,
        title: Option<String>,
        sequence: u64,
        authored_semantic: u64,
        current_turn_id: Option<String>,
        current_objective: Option<String>,
    ) -> Self {
        Self {
            id,
            started_at,
            title,
            state: Mutex::new(State {
                sequence,
                authored_semantic,
                current_turn_id,
                current_objective,
                ..State::default()
            }),
            changed: Notify::new(),
        }
    }

    pub fn is_running(&self) -> bool {
        self.state().running != 0
    }

    pub(crate) fn current_turn_id(&self) -> Option<String> {
        self.state().current_turn_id.clone()
    }

    pub(crate) fn current_objective(&self) -> Option<String> {
        self.state().current_objective.clone()
    }

    pub(crate) fn current_task_id(&self) -> Option<String> {
        self.state().task.clone()
    }

    pub(crate) fn mark_degraded(&self) {
        self.state().degraded = true;
        self.changed.notify_waiters();
    }

    pub(crate) fn resume_turn(&self, turn_id: String, objective: Option<String>) -> Result<()> {
        Uuid::parse_str(&turn_id).context("Invalid Activity turn")?;
        let mut state = self.state();
        state.current_turn_id = Some(turn_id);
        state.current_objective = objective;
        drop(state);
        self.changed.notify_waiters();
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Turn {
    pub turn_id: String,
    pub session_id: String,
    pub started_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
}
tokio::task_local! {
    pub(crate) static ACTIVE_SESSION: Arc<Session>;
}

pub(crate) fn current_session(lease: &Lease) -> Arc<Session> {
    ACTIVE_SESSION
        .try_with(Arc::clone)
        .unwrap_or_else(|_| Arc::clone(&lease.activity))
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum JournalKind {
    Continuation,
    Finding,
    Decision,
    #[default]
    Milestone,
    Verification,
    Blocker,
    Handoff,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FindingState {
    #[default]
    Active,
    Superseded,
    Resolved,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    linked_event_id: Option<String>,
    session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_id: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_id: Option<String>,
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

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct HandoffRecord {
    pub(crate) handoff_id: String,
    session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_id: Option<String>,
    sequence: u64,
    repository: String,
    runner: String,
    /// Opaque non-secret identity; never the bearer lease token.
    lease: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    task_id: Option<String>,
    linked_event_id: String,
    tool: String,
    kind: JournalKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) finding_state: Option<FindingState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) supersedes_handoff_id: Option<String>,
    text: String,
    created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_revisions: Option<Value>,
}

fn handoff_as_checkpoint(handoff: &HandoffRecord) -> Checkpoint {
    Checkpoint {
        checkpoint_id: handoff.handoff_id.clone(),
        session_id: handoff.session_id.clone(),
        turn_id: handoff.turn_id.clone(),
        sequence: handoff.sequence,
        repository: handoff.repository.clone(),
        runner: handoff.runner.clone(),
        lease: handoff.lease.clone(),
        task_id: handoff.task_id.clone(),
        kind: handoff.kind,
        text: handoff.text.clone(),
        created_at: handoff.created_at,
        covers_through: Some(handoff.sequence),
        source_revisions: handoff.source_revisions.clone(),
    }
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
    Turn {
        turn: Turn,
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
    Handoff {
        event_id: String,
        event_sequence: u64,
        handoff: HandoffRecord,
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

pub(crate) fn session_exists(config: &Path, repository: &Path, session_id: &str) -> Result<bool> {
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(false);
    }
    Ok(file(&directory, session_id)?.is_file())
}

pub(crate) fn begin_turn(
    config: &Path,
    lease: &Lease,
    session: &Session,
    title: Option<&str>,
    objective: Option<&str>,
) -> Result<Turn> {
    begin_turn_with_id(
        config,
        lease,
        session,
        Uuid::new_v4().to_string(),
        title,
        objective,
    )
}

pub(crate) fn begin_turn_with_id(
    config: &Path,
    lease: &Lease,
    session: &Session,
    turn_id: String,
    title: Option<&str>,
    objective: Option<&str>,
) -> Result<Turn> {
    let id = Uuid::parse_str(&turn_id).context("Invalid Activity turn")?;
    if id.to_string() != turn_id {
        bail!("Invalid Activity turn");
    }
    let turn = Turn {
        turn_id,
        session_id: session.id.clone(),
        started_at: now(),
        title: title.map(str::to_owned),
        objective: objective.map(str::to_owned),
    };
    let directory = root(config, &lease.canonical_repository)?;
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    append(
        &file(&directory, &session.id)?,
        &Record::Turn { turn: turn.clone() },
        Some(&Record::Session {
            session_id: session.id.clone(),
            started_at: session.started_at,
            title: session.title.clone(),
            context: Some(transport::session_context(lease)),
        }),
    )?;
    let mut state = session.state();
    state.current_turn_id = Some(turn.turn_id.clone());
    state.current_objective = turn.objective.clone();
    drop(state);
    session.changed.notify_waiters();
    Ok(turn)
}

// Extract only supported action enums; payloads, paths, URLs, commands, headers, results and
// provider error text NEVER enter the journal. Unknown actions are deliberately omitted.
fn action(input: &InvokeInput) -> Option<String> {
    let value = input.arguments.get("action")?.as_str()?;
    let supported: &[&str] = match input.tool.as_str() {
        "manage_execution" => &["run", "status", "wait", "stop", "output"],
        "runner_memory" => &["record-or-update", "forget", "list", "search", "get"],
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
        "runner_memory" => "حافظه عملیاتی رانر",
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
    let is_new = metadata.len() == 0;
    if is_new {
        let session = header.or_else(|| matches!(record, Record::Session { .. }).then_some(record));
        if let Some(Record::Session {
            session_id,
            started_at,
            ..
        }) = session
        {
            let directory = path.parent().context("Activity journal has no parent")?;
            // Navigation metadata must never become a write prerequisite for the journal.
            // If maintenance fails, invalidate it so the next bounded read rebuilds from JSONL.
            if append_session_index(directory, session_id, *started_at).is_err() {
                let _ = fs::remove_file(directory.join(SESSION_INDEX_FILE));
            }
        }
    }
    let mut bytes = Vec::new();
    if is_new && let Some(header) = header {
        serde_json::to_writer(&mut bytes, header)?;
        bytes.push(b'\n');
    }
    let record_offset = metadata
        .len()
        .checked_add(bytes.len() as u64)
        .context("Activity journal record offset overflow")?;
    serde_json::to_writer(&mut bytes, record)?;
    bytes.push(b'\n');
    file.write_all(&bytes)?;
    if let Some(directory) = path.parent()
        && update_operation_event_index_if_present(directory, record_offset, record).is_err()
    {
        let _ = fs::remove_file(directory.join(OPERATION_EVENT_INDEX_FILE));
    }
    if let Some(directory) = path.parent()
        && update_continuity_navigation_if_present(directory, record_offset, record).is_err()
    {
        invalidate_continuity_navigation(directory);
    }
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

fn visit_journal_records(
    path: &Path,
    mut visit: impl FnMut(u64, Record) -> Result<()>,
) -> Result<bool> {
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

    let mut committed_len = 0u64;
    let mut incomplete_tail = None;
    {
        let mut reader = BufReader::new(&mut file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let offset = committed_len;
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
            visit(
                offset,
                serde_json::from_slice::<Record>(record)
                    .context("Invalid committed Activity journal record")?,
            )?;
        }
    }

    if let Some(tail) = incomplete_tail {
        let committed =
            usize::try_from(committed_len).context("Activity journal is too large to recover")?;
        quarantine_tail(path, committed, &tail)?;
        if committed_len == 0 {
            drop(file);
            fs::remove_file(path)?;
            return Ok(false);
        }
        file.set_len(committed_len)?;
        file.sync_data()?;
    }

    Ok(true)
}

fn journal_records(path: &Path) -> Result<Option<Vec<Record>>> {
    let mut records = Vec::new();
    if !visit_journal_records(path, |_, record| {
        records.push(record);
        Ok(())
    })? {
        return Ok(None);
    }
    Ok(Some(records))
}
fn record_at(path: &Path, offset: u64) -> Result<Record> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Invalid private Activity journal");
    }
    let mut input = File::open(path)?;
    if offset >= input.metadata()?.len() {
        bail!("Activity journal record offset is unavailable");
    }
    input.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::new(input);
    let mut line = Vec::new();
    let read = reader.read_until(b'\n', &mut line)?;
    if read == 0 || read > ACTIVITY_LINE_LIMIT || line.last() != Some(&b'\n') {
        bail!("Activity journal record offset is not on a committed bounded record");
    }
    line.pop();
    serde_json::from_slice(&line).context("Invalid committed Activity journal record")
}
fn continuity_index_generation(index: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(index)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Activity continuity index must be a private regular file");
    }
    let mut reader = BufReader::new(File::open(index)?);
    let mut line = Vec::new();
    let read = reader.read_until(b'\n', &mut line)?;
    if read == 0 || read > CONTINUITY_INDEX_LINE_LIMIT || line.last() != Some(&b'\n') {
        bail!("Activity continuity index header is invalid");
    }
    line.pop();
    let text =
        std::str::from_utf8(&line).context("Activity continuity index header is not UTF-8")?;
    let generation = text
        .strip_prefix('#')
        .context("Activity continuity index header is invalid")?;
    Ok(Uuid::parse_str(generation)
        .context("Activity continuity index generation is invalid")?
        .to_string())
}

fn continuity_summary(path: &Path) -> Result<ContinuitySummary> {
    let bytes = fs::read(path)?;
    let summary: ContinuitySummary =
        serde_json::from_slice(&bytes).context("Activity continuity summary is invalid")?;
    Uuid::parse_str(&summary.generation)
        .context("Activity continuity summary generation is invalid")?;
    Ok(summary)
}

fn write_private_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("Activity derived file has no parent")?;
    private_directory(parent)?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("activity"),
        Uuid::new_v4()
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(&temporary)?;
    output.write_all(bytes)?;
    output.sync_all()?;
    drop(output);
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(temporary, path)?;
    Ok(())
}

fn operation_marker_path(root: &Path, operation_ref: &str) -> PathBuf {
    root.join(UNRESOLVED_OPERATION_DIR)
        .join(hash(operation_ref.as_bytes()))
}

fn invalidate_continuity_navigation(root: &Path) {
    let _ = fs::remove_file(root.join(CHECKPOINT_INDEX_FILE));
    let _ = fs::remove_file(root.join(OPERATION_INDEX_FILE));
    let _ = fs::remove_file(root.join(CONTINUITY_SUMMARY_FILE));
    let _ = fs::remove_dir_all(root.join(UNRESOLVED_OPERATION_DIR));
}

fn write_continuity_index<T: Serialize>(
    path: &Path,
    generation: &str,
    entries: &[T],
) -> Result<()> {
    let temporary = path
        .parent()
        .context("Activity continuity index has no parent")?
        .join(format!(
            ".{}.{}.tmp",
            path.file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("continuity"),
            Uuid::new_v4()
        ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(&temporary)?;
    writeln!(output, "#{generation}")?;
    for entry in entries {
        serde_json::to_writer(&mut output, entry)?;
        output.write_all(b"\n")?;
    }
    drop(output);
    fs::rename(temporary, path)?;
    Ok(())
}

fn rebuild_continuity_navigation(root: &Path) -> Result<()> {
    let mut checkpoints = Vec::new();
    let mut terminal_operations = Vec::new();
    let mut latest_operations = BTreeMap::<String, Operation>::new();
    let mut bounds = BTreeMap::<String, u64>::new();

    for journal in fs::read_dir(root)? {
        let journal = journal?;
        if journal.path().extension().and_then(|value| value.to_str()) != Some("jsonl") {
            continue;
        }
        visit_journal_records(&journal.path(), |offset, record| {
            match record {
                Record::Handoff { handoff, .. } => {
                    let checkpoint = handoff_as_checkpoint(&handoff);
                    bounds
                        .entry(checkpoint.session_id.clone())
                        .and_modify(|value| *value = (*value).max(checkpoint.sequence))
                        .or_insert(checkpoint.sequence);
                    checkpoints.push(CheckpointIndexEntry {
                        created_at: checkpoint.created_at,
                        session_id: checkpoint.session_id,
                        sequence: checkpoint.sequence,
                        checkpoint_id: checkpoint.checkpoint_id,
                        journal_offset: offset,
                    });
                }
                Record::Operation { operation, .. } => {
                    if operation.status != Status::Running {
                        terminal_operations.push(OperationIndexEntry {
                            updated_at: operation.updated_at,
                            session_id: operation.session_id.clone(),
                            operation_ref: operation.operation_ref.clone(),
                            journal_offset: offset,
                            status: operation.status,
                            tool: operation.tool.clone(),
                            result_available: operation.result.is_some(),
                        });
                    }
                    latest_operations.insert(operation.operation_ref.clone(), operation);
                }
                _ => {}
            }
            Ok(())
        })?;
    }

    checkpoints.sort_by(|left, right| {
        (
            left.created_at,
            left.session_id.as_str(),
            left.sequence,
            left.checkpoint_id.as_str(),
        )
            .cmp(&(
                right.created_at,
                right.session_id.as_str(),
                right.sequence,
                right.checkpoint_id.as_str(),
            ))
    });
    terminal_operations.sort_by(|left, right| {
        (
            left.updated_at,
            left.session_id.as_str(),
            left.operation_ref.as_str(),
            left.journal_offset,
        )
            .cmp(&(
                right.updated_at,
                right.session_id.as_str(),
                right.operation_ref.as_str(),
                right.journal_offset,
            ))
    });

    let generation = Uuid::new_v4().to_string();
    let checkpoint_index = root.join(CHECKPOINT_INDEX_FILE);
    let operation_index = root.join(OPERATION_INDEX_FILE);
    write_continuity_index(&checkpoint_index, &generation, &checkpoints)?;
    write_continuity_index(&operation_index, &generation, &terminal_operations)?;

    let summary = ContinuitySummary {
        generation: generation.clone(),
        checkpoint_total: checkpoints.len(),
        checkpoint_bounds: bounds,
    };
    write_private_atomic(
        &root.join(CONTINUITY_SUMMARY_FILE),
        &serde_json::to_vec(&summary)?,
    )?;

    let unresolved = root.join(UNRESOLVED_OPERATION_DIR);
    let temporary = root.join(format!(".unresolved-operations-v2-{}.tmp", Uuid::new_v4()));
    private_directory(&temporary)?;
    for operation in latest_operations.into_values() {
        if !matches!(operation.status, Status::Running | Status::Unknown) {
            continue;
        }
        let marker = temporary.join(hash(operation.operation_ref.as_bytes()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        let mut output = options.open(marker)?;
        output.write_all(operation.operation_ref.as_bytes())?;
    }
    if unresolved.exists() {
        fs::remove_dir_all(&unresolved)?;
    }
    fs::rename(temporary, unresolved)?;
    Ok(())
}

fn ensure_continuity_navigation(root: &Path) -> Result<(PathBuf, PathBuf, ContinuitySummary)> {
    private_directory(root)?;
    let checkpoint_index = root.join(CHECKPOINT_INDEX_FILE);
    let operation_index = root.join(OPERATION_INDEX_FILE);
    let summary_path = root.join(CONTINUITY_SUMMARY_FILE);
    let unresolved = root.join(UNRESOLVED_OPERATION_DIR);

    let current = (|| {
        let checkpoint_generation = continuity_index_generation(&checkpoint_index)?;
        let operation_generation = continuity_index_generation(&operation_index)?;
        let summary = continuity_summary(&summary_path)?;
        private_directory(&unresolved)?;
        if checkpoint_generation != operation_generation
            || checkpoint_generation != summary.generation
        {
            bail!("Activity continuity navigation generations disagree");
        }
        Ok::<_, anyhow::Error>(summary)
    })();
    if let Ok(summary) = current {
        return Ok((checkpoint_index, operation_index, summary));
    }

    let _lock = activity_index_lock(root, CONTINUITY_INDEX_LOCK_FILE)?;
    let current = (|| {
        let checkpoint_generation = continuity_index_generation(&checkpoint_index)?;
        let operation_generation = continuity_index_generation(&operation_index)?;
        let summary = continuity_summary(&summary_path)?;
        private_directory(&unresolved)?;
        if checkpoint_generation != operation_generation
            || checkpoint_generation != summary.generation
        {
            bail!("Activity continuity navigation generations disagree");
        }
        Ok::<_, anyhow::Error>(summary)
    })();
    if let Ok(summary) = current {
        return Ok((checkpoint_index, operation_index, summary));
    }

    invalidate_continuity_navigation(root);
    rebuild_continuity_navigation(root)?;
    let summary = continuity_summary(&summary_path)?;
    Ok((checkpoint_index, operation_index, summary))
}

fn latest_checkpoint_index_entry(index: &Path) -> Result<Option<CheckpointIndexEntry>> {
    let (lines, _) = reverse_lines(index, None, 2, CONTINUITY_INDEX_LINE_LIMIT)?;
    for (_, line) in lines {
        if line.first() == Some(&b'#') {
            continue;
        }
        return serde_json::from_slice(&line)
            .context("Invalid Activity checkpoint index entry")
            .map(Some);
    }
    Ok(None)
}

fn latest_operation_index_entry(index: &Path) -> Result<Option<OperationIndexEntry>> {
    let (lines, _) = reverse_lines(index, None, 2, CONTINUITY_INDEX_LINE_LIMIT)?;
    for (_, line) in lines {
        if line.first() == Some(&b'#') {
            continue;
        }
        return serde_json::from_slice(&line)
            .context("Invalid Activity operation index entry")
            .map(Some);
    }
    Ok(None)
}

fn append_checkpoint_index(index: &Path, entry: &CheckpointIndexEntry) -> Result<()> {
    if let Some(last) = latest_checkpoint_index_entry(index)? {
        let last_key = (
            last.created_at,
            last.session_id.as_str(),
            last.sequence,
            last.checkpoint_id.as_str(),
        );
        let next_key = (
            entry.created_at,
            entry.session_id.as_str(),
            entry.sequence,
            entry.checkpoint_id.as_str(),
        );
        if last_key > next_key {
            bail!("Activity checkpoint index append is out of order");
        }
        if last_key == next_key {
            return Ok(());
        }
    }
    let mut options = OpenOptions::new();
    options.append(true).read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(index)?;
    serde_json::to_writer(&mut output, entry)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn append_operation_index(index: &Path, entry: &OperationIndexEntry) -> Result<()> {
    if let Some(last) = latest_operation_index_entry(index)? {
        let last_key = (
            last.updated_at,
            last.session_id.as_str(),
            last.operation_ref.as_str(),
            last.journal_offset,
        );
        let next_key = (
            entry.updated_at,
            entry.session_id.as_str(),
            entry.operation_ref.as_str(),
            entry.journal_offset,
        );
        if last_key > next_key {
            bail!("Activity operation index append is out of order");
        }
        if last_key == next_key {
            return Ok(());
        }
    }
    let mut options = OpenOptions::new();
    options.append(true).read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(index)?;
    serde_json::to_writer(&mut output, entry)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn update_continuity_navigation_if_present(
    root: &Path,
    journal_offset: u64,
    record: &Record,
) -> Result<()> {
    let checkpoint_index = root.join(CHECKPOINT_INDEX_FILE);
    let operation_index = root.join(OPERATION_INDEX_FILE);
    let summary_path = root.join(CONTINUITY_SUMMARY_FILE);
    let unresolved = root.join(UNRESOLVED_OPERATION_DIR);
    if !checkpoint_index.is_file()
        || !operation_index.is_file()
        || !summary_path.is_file()
        || !unresolved.is_dir()
    {
        return Ok(());
    }

    let _lock = activity_index_lock(root, CONTINUITY_INDEX_LOCK_FILE)?;
    let checkpoint_generation = continuity_index_generation(&checkpoint_index)?;
    let operation_generation = continuity_index_generation(&operation_index)?;
    let mut summary = continuity_summary(&summary_path)?;
    if checkpoint_generation != operation_generation || checkpoint_generation != summary.generation
    {
        bail!("Activity continuity navigation generations disagree");
    }

    match record {
        Record::Handoff { handoff, .. } => {
            let checkpoint = handoff_as_checkpoint(handoff);
            let entry = CheckpointIndexEntry {
                created_at: checkpoint.created_at,
                session_id: checkpoint.session_id.clone(),
                sequence: checkpoint.sequence,
                checkpoint_id: checkpoint.checkpoint_id.clone(),
                journal_offset,
            };
            append_checkpoint_index(&checkpoint_index, &entry)?;
            summary.checkpoint_total = summary.checkpoint_total.saturating_add(1);
            summary
                .checkpoint_bounds
                .entry(checkpoint.session_id.clone())
                .and_modify(|value| *value = (*value).max(checkpoint.sequence))
                .or_insert(checkpoint.sequence);
            write_private_atomic(&summary_path, &serde_json::to_vec(&summary)?)?;
        }
        Record::Operation { operation, .. } => {
            let marker = operation_marker_path(root, &operation.operation_ref);
            if matches!(operation.status, Status::Running | Status::Unknown) {
                write_private_atomic(&marker, operation.operation_ref.as_bytes())?;
            } else {
                match fs::remove_file(&marker) {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
            }
            if operation.status != Status::Running {
                append_operation_index(
                    &operation_index,
                    &OperationIndexEntry {
                        updated_at: operation.updated_at,
                        session_id: operation.session_id.clone(),
                        operation_ref: operation.operation_ref.clone(),
                        journal_offset,
                        status: operation.status,
                        tool: operation.tool.clone(),
                        result_available: operation.result.is_some(),
                    },
                )?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn checkpoint_from_index(root: &Path, entry: &CheckpointIndexEntry) -> Result<Checkpoint> {
    let journal = file(root, &entry.session_id)?;
    let record = record_at(&journal, entry.journal_offset)?;
    let Record::Handoff { handoff, .. } = record else {
        bail!("Activity checkpoint index points to a non-handoff record");
    };
    let checkpoint = handoff_as_checkpoint(&handoff);
    if checkpoint.session_id != entry.session_id
        || checkpoint.sequence != entry.sequence
        || checkpoint.checkpoint_id != entry.checkpoint_id
        || checkpoint.created_at != entry.created_at
    {
        bail!("Activity checkpoint index does not match authoritative journal data");
    }
    Ok(checkpoint)
}

fn operation_from_index(root: &Path, entry: &OperationIndexEntry) -> Result<Operation> {
    let journal = file(root, &entry.session_id)?;
    let record = record_at(&journal, entry.journal_offset)?;
    let Record::Operation { operation, .. } = record else {
        bail!("Activity operation index points to a non-operation record");
    };
    if operation.session_id != entry.session_id
        || operation.operation_ref != entry.operation_ref
        || operation.updated_at != entry.updated_at
        || operation.status != entry.status
        || operation.tool != entry.tool
        || operation.result.is_some() != entry.result_available
    {
        bail!("Activity operation index does not match authoritative journal data");
    }
    Ok(operation)
}

fn checkpoint_index_page(
    index: &Path,
    mut before: Option<u64>,
    limit: usize,
    bounds: Option<&BTreeMap<String, u64>>,
) -> Result<(Vec<CheckpointIndexEntry>, Option<u64>)> {
    if limit == 0 {
        return Ok((Vec::new(), before));
    }
    let mut selected = Vec::with_capacity(limit);
    loop {
        let (lines, next) =
            reverse_lines(index, before, limit.max(16), CONTINUITY_INDEX_LINE_LIMIT)?;
        for (offset, line) in lines {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: CheckpointIndexEntry =
                serde_json::from_slice(&line).context("Invalid Activity checkpoint index entry")?;
            if bounds.is_some_and(|bounds| {
                bounds
                    .get(entry.session_id.as_str())
                    .is_none_or(|maximum| entry.sequence > *maximum)
            }) {
                continue;
            }
            selected.push(entry);
            if selected.len() == limit {
                return Ok((selected, (offset > 0).then_some(offset)));
            }
        }
        let Some(next) = next else {
            return Ok((selected, None));
        };
        before = Some(next);
    }
}

fn max_observed_sequence_from_tail(path: &Path) -> Result<u64> {
    let mut before = None;
    loop {
        let (records, next) = journal_page(path, before, 64)?;
        let mut observed = None;
        for record in records {
            let sequence = match record {
                Record::Span { span, .. } => Some(span.sequence),
                Record::Handoff { handoff, .. } => Some(handoff.sequence),
                _ => None,
            };
            if let Some(sequence) = sequence {
                observed = Some(observed.map_or(sequence, |value: u64| value.max(sequence)));
            }
        }
        if let Some(observed) = observed {
            return Ok(observed);
        }
        let Some(next) = next else {
            return Ok(0);
        };
        before = Some(next);
    }
}

fn recent_terminal_operations(root: &Path, index: &Path, limit: usize) -> Result<Vec<Operation>> {
    let mut before = None;
    let mut operations = Vec::with_capacity(limit);
    while operations.len() < limit {
        let (lines, next) =
            reverse_lines(index, before, limit.max(16), CONTINUITY_INDEX_LINE_LIMIT)?;
        for (_, line) in lines {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: OperationIndexEntry =
                serde_json::from_slice(&line).context("Invalid Activity operation index entry")?;
            if entry.status == Status::Unknown {
                continue;
            }
            operations.push(operation_from_index(root, &entry)?);
            if operations.len() == limit {
                break;
            }
        }
        if operations.len() == limit {
            break;
        }
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }
    Ok(operations)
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
    turn_id: Option<String>,
    linked_event_id: &str,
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
        linked_event_id: Some(linked_event_id.to_owned()),
        session_id: session.id.clone(),
        turn_id,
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
    linked_event_id: &str,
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
        state.current_turn_id.clone(),
        linked_event_id,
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

pub(crate) fn start_tool_event(
    config: &Path,
    runner: &str,
    lease: &Lease,
    linked_event_id: &str,
    tool: &str,
) -> Option<Observation> {
    let session = current_session(lease);
    let mut state = session.state();
    state.sequence += 1;
    let span = Span {
        span_id: Uuid::new_v4().to_string(),
        linked_event_id: Some(linked_event_id.to_owned()),
        session_id: session.id.clone(),
        turn_id: state.current_turn_id.clone(),
        trace_id: session.id.clone(),
        request_id: REQUEST_ID.try_with(Clone::clone).ok(),
        parent_span_id: None,
        sequence: state.sequence,
        repository: lease.canonical_repository.to_string_lossy().into_owned(),
        runner: runner.to_owned(),
        lease: hash(lease.token().as_bytes()),
        task_id: state.task.clone(),
        tool: tool.to_owned(),
        action: None,
        summary: summary(tool),
        started_at: now(),
        ended_at: None,
        status: Status::Running,
        detail: None,
        plan_progress: None,
    };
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
                cancellation: CancellationToken::new(),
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

// The handoff writer mirrors the persisted record fields at one narrow boundary.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_handoff(
    config: &Path,
    runner: &str,
    lease: &Lease,
    linked_event_id: &str,
    tool: &str,
    kind: JournalKind,
    finding_state: Option<FindingState>,
    supersedes_handoff_id: Option<&str>,
    text: &str,
) -> Result<HandoffRecord> {
    if text.chars().count() > 480 {
        bail!("handoff text must be at most 480 characters");
    }
    let text = safe_checkpoint(text).context(
        "handoff text must be non-empty owner-safe prose without URLs, credentials, secrets, raw commands, or code",
    )?;
    let session = current_session(lease);
    let directory = root(config, &lease.canonical_repository)?;
    let finding_state = match kind {
        JournalKind::Finding => Some(finding_state.unwrap_or_default()),
        _ if finding_state.is_some() || supersedes_handoff_id.is_some() => {
            bail!("finding lifecycle metadata is valid only when handoff kind is finding");
        }
        _ => None,
    };
    if matches!(
        finding_state,
        Some(FindingState::Superseded | FindingState::Resolved)
    ) && supersedes_handoff_id.is_none()
    {
        bail!("superseded or resolved findings require supersedes_handoff_id");
    }
    let supersedes_handoff_id = if let Some(candidate) = supersedes_handoff_id {
        let parsed =
            Uuid::parse_str(candidate).context("supersedes_handoff_id must be a canonical UUID")?;
        if parsed.to_string() != candidate {
            bail!("supersedes_handoff_id must be a canonical UUID");
        }
        let path = file(&directory, &session.id)?;
        let prior = if path.is_file() {
            journal_records(&path)?.unwrap_or_default()
        } else {
            Vec::new()
        };
        let found = prior.into_iter().any(|record| {
            matches!(
                record,
                Record::Handoff { handoff, .. }
                    if handoff.handoff_id == candidate
                        && handoff.session_id == session.id
                        && handoff.kind == JournalKind::Finding
            )
        });
        if !found {
            bail!("supersedes_handoff_id must reference a prior finding in the same Work Session");
        }
        Some(candidate.to_owned())
    } else {
        None
    };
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
    let handoff = HandoffRecord {
        handoff_id: Uuid::new_v4().to_string(),
        session_id: session.id.clone(),
        turn_id: state.current_turn_id.clone(),
        sequence: state.sequence,
        repository: lease.canonical_repository.to_string_lossy().into_owned(),
        runner: runner.to_owned(),
        lease: hash(lease.token().as_bytes()),
        task_id: state.task.clone(),
        linked_event_id: linked_event_id.to_owned(),
        tool: tool.to_owned(),
        kind,
        finding_state,
        supersedes_handoff_id,
        text,
        created_at: now(),
        source_revisions: Some(json!({
            "plan": plan_revision,
            "activity_sequence": state.sequence,
        })),
    };
    let result = (|| {
        private_directory(&config.join("activity"))?;
        private_directory(&directory)?;
        append(
            &file(&directory, &session.id)?,
            &Record::Handoff {
                event_id: format!("handoff:{}", handoff.handoff_id),
                event_sequence: state.sequence,
                handoff: handoff.clone(),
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
    result?;
    Ok(handoff)
}

#[cfg(test)]
pub(crate) fn test_semantic_record_inventory(
    config: &Path,
    repository: &Path,
    session_id: &str,
) -> Result<Value> {
    let directory = root(config, repository)?;
    let records = journal_records(&file(&directory, session_id)?)?.unwrap_or_default();
    let mut handoffs = Vec::new();
    for record in records {
        if let Record::Handoff { handoff, .. } = record {
            handoffs.push(json!({
                "handoff_id": handoff.handoff_id,
                "session_id": handoff.session_id,
                "turn_id": handoff.turn_id,
                "linked_event_id": handoff.linked_event_id,
                "tool": handoff.tool,
                "kind": handoff.kind,
                "finding_state": handoff.finding_state,
                "supersedes_handoff_id": handoff.supersedes_handoff_id,
                "text": handoff.text,
                "created_at": handoff.created_at,
            }));
        }
    }
    Ok(json!({
        "handoffs": handoffs,
    }))
}

pub(crate) fn finding_reports(
    config: &Path,
    repository: &Path,
    session_id: &str,
) -> Result<Vec<Value>> {
    finding_reports_scoped(config, repository, session_id, None)
}

pub(crate) fn finding_reports_scoped(
    config: &Path,
    repository: &Path,
    session_id: &str,
    turn_filter: Option<&str>,
) -> Result<Vec<Value>> {
    let directory = root(config, repository)?;
    let path = file(&directory, session_id)?;
    let records = if path.is_file() {
        journal_records(&path)?.unwrap_or_default()
    } else {
        Vec::new()
    };
    let findings = records
        .into_iter()
        .filter_map(|record| match record {
            Record::Handoff { handoff, .. }
                if handoff.kind == JournalKind::Finding
                    && matches_turn(turn_filter, handoff.turn_id.as_deref()) =>
            {
                Some(handoff)
            }
            _ => None,
        })
        .collect::<Vec<_>>();

    let mut final_states = BTreeMap::<String, FindingState>::new();
    for finding in &findings {
        let own_state = finding.finding_state.unwrap_or_default();
        if let Some(target) = finding.supersedes_handoff_id.as_deref() {
            let target_state = if own_state == FindingState::Resolved {
                FindingState::Resolved
            } else {
                FindingState::Superseded
            };
            final_states.insert(target.to_owned(), target_state);
        }
        final_states.insert(finding.handoff_id.clone(), own_state);
    }

    Ok(findings
        .into_iter()
        .map(|finding| {
            let state = final_states
                .get(&finding.handoff_id)
                .copied()
                .unwrap_or_default();
            let title = finding
                .text
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(96)
                .collect::<String>();
            json!({
                "report_id": finding.handoff_id,
                "session_id": finding.session_id,
                "turn_id": finding.turn_id,
                "linked_event_id": finding.linked_event_id,
                "created_at": finding.created_at,
                "title": title,
                "text": finding.text,
                "state": state,
                "supersedes_report_id": finding.supersedes_handoff_id,
                "references": {
                    "tool": finding.tool,
                    "task_id": finding.task_id,
                    "sequence": finding.sequence,
                }
            })
        })
        .collect())
}

pub(crate) fn handoff_summary(
    config: &Path,
    repository: &Path,
    session_id: &str,
) -> Result<Option<Value>> {
    handoff_summary_scoped(config, repository, session_id, None)
}

pub(crate) fn handoff_summary_scoped(
    config: &Path,
    repository: &Path,
    session_id: &str,
    turn_filter: Option<&str>,
) -> Result<Option<Value>> {
    let directory = root(config, repository)?;
    let path = file(&directory, session_id)?;
    let records = if path.is_file() {
        journal_records(&path)?.unwrap_or_default()
    } else {
        Vec::new()
    };
    let handoffs = records
        .into_iter()
        .filter_map(|record| match record {
            Record::Handoff { handoff, .. }
                if handoff.kind != JournalKind::Continuation
                    && matches_turn(turn_filter, handoff.turn_id.as_deref()) =>
            {
                Some(handoff)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let Some(latest) = handoffs.last() else {
        return Ok(None);
    };

    let mut decisions = None;
    let mut verified_state = None;
    let mut blockers = None;
    let mut changed_areas = None;
    let mut next_safe_action = None;
    for handoff in &handoffs {
        match handoff.kind {
            JournalKind::Decision => decisions = Some(handoff.text.clone()),
            JournalKind::Verification => verified_state = Some(handoff.text.clone()),
            JournalKind::Blocker => blockers = Some(handoff.text.clone()),
            JournalKind::Milestone => changed_areas = Some(handoff.text.clone()),
            JournalKind::Handoff => next_safe_action = Some(handoff.text.clone()),
            JournalKind::Continuation | JournalKind::Finding => {}
        }
    }

    let findings = finding_reports_scoped(config, repository, session_id, turn_filter)?
        .into_iter()
        .filter(|report| report["state"] == serde_json::json!("active"))
        .collect::<Vec<_>>();
    let references = handoffs
        .iter()
        .rev()
        .take(16)
        .map(|handoff| {
            json!({
                "handoff_id": handoff.handoff_id,
                "linked_event_id": handoff.linked_event_id,
                "tool": handoff.tool,
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>();

    Ok(Some(json!({
        "session_id": session_id,
        "turn_id": latest.turn_id,
        "updated_at": latest.created_at,
        "findings": findings,
        "decisions": decisions,
        "verified_state": verified_state,
        "blockers": blockers,
        "changed_areas": changed_areas,
        "next_safe_action": next_safe_action,
        "references": references,
    })))
}

pub(crate) fn reconcile_task(config: &Path, lease: &Lease, input: &InvokeInput) {
    if !matches!(input.tool.as_str(), "shrimp__execute_task" | "shrimp__get_task_detail" | "shrimp__update_task" | "shrimp__verify_task") {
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
            Record::Turn { .. } => {}
            Record::Transport { boundary } => boundaries.push(boundary),
            Record::Operation { operation, .. } => {
                operations.insert(operation.operation_ref.clone(), operation);
            }
            Record::Span { span, .. } => {
                spans.insert(span.span_id.clone(), span);
            }
            Record::Handoff { handoff, .. } => checkpoints.push(handoff_as_checkpoint(&handoff)),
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
        turn_id: session.state().current_turn_id.clone(),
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
    let turn_id = operation(config, &lease.canonical_repository, operation_ref)?
        .and_then(|operation| operation.turn_id);
    let operation = Operation {
        operation_ref: operation_ref.to_owned(),
        session_id,
        turn_id,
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
    let mut before = None;
    loop {
        let (records, next) = journal_page(&path, before, 64)?;
        for record in records {
            if let Record::Operation { operation, .. } = record
                && operation.operation_ref == operation_ref
            {
                return Ok(Some(operation));
            }
        }
        let Some(next) = next else {
            return Ok(None);
        };
        before = Some(next);
    }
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
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OperationEventIndexEntry {
    cursor: EventCursor,
    journal_offset: u64,
    name: String,
    operation_ref: String,
    tool: String,
    result_available: bool,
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
pub(crate) struct ActivityEventScan {
    pub event: Option<ActivityEvent>,
    pub high_water: Option<String>,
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

fn operation_event_index_entry(
    journal_offset: u64,
    record: &Record,
) -> Option<OperationEventIndexEntry> {
    let Record::Operation {
        event_id: Some(event_id),
        event_sequence: Some(event_sequence),
        operation,
    } = record
    else {
        return None;
    };
    let name = event_name(operation.status)?;
    Some(OperationEventIndexEntry {
        cursor: EventCursor {
            updated_at: operation.updated_at,
            session_id: operation.session_id.clone(),
            event_sequence: *event_sequence,
            event_id: event_id.clone(),
        },
        journal_offset,
        name: name.to_owned(),
        operation_ref: operation.operation_ref.clone(),
        tool: operation.tool.clone(),
        result_available: operation.result.is_some(),
    })
}

fn operation_event_index_generation(index: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(index)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || !owner_only(&metadata) {
        bail!("Activity operation-event index must be a private regular file");
    }
    let mut reader = BufReader::new(File::open(index)?);
    let mut line = Vec::new();
    let read = reader.read_until(b'\n', &mut line)?;
    if read == 0 || read > OPERATION_EVENT_INDEX_LINE_LIMIT || line.last() != Some(&b'\n') {
        bail!("Activity operation-event index header is invalid");
    }
    line.pop();
    let text =
        std::str::from_utf8(&line).context("Activity operation-event index header is not UTF-8")?;
    let generation = text
        .strip_prefix('#')
        .context("Activity operation-event index header is invalid")?;
    Ok(Uuid::parse_str(generation)
        .context("Activity operation-event index generation is invalid")?
        .to_string())
}

fn rebuild_operation_event_index(root: &Path, index: &Path) -> Result<()> {
    let mut entries = Vec::new();
    for journal in fs::read_dir(root)? {
        let journal = journal?;
        if journal.path().extension().and_then(|value| value.to_str()) != Some("jsonl") {
            continue;
        }
        visit_journal_records(&journal.path(), |offset, record| {
            if let Some(entry) = operation_event_index_entry(offset, &record) {
                entries.push(entry);
            }
            Ok(())
        })?;
    }
    entries.sort_by(|left, right| left.cursor.cmp(&right.cursor));

    let temporary = root.join(format!(".operation-events-v1-{}.tmp", Uuid::new_v4()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(&temporary)?;
    writeln!(output, "#{}", Uuid::new_v4())?;
    for entry in entries {
        serde_json::to_writer(&mut output, &entry)?;
        output.write_all(b"\n")?;
    }
    drop(output);
    fs::rename(&temporary, index)?;
    Ok(())
}

fn ensure_operation_event_index(root: &Path) -> Result<PathBuf> {
    private_directory(root)?;
    let index = root.join(OPERATION_EVENT_INDEX_FILE);
    if index.is_file() && operation_event_index_generation(&index).is_ok() {
        return Ok(index);
    }
    let _lock = activity_index_lock(root, OPERATION_EVENT_INDEX_LOCK_FILE)?;
    if index.is_file() && operation_event_index_generation(&index).is_err() {
        fs::remove_file(&index)?;
    }
    if !index.is_file() {
        rebuild_operation_event_index(root, &index)?;
    }
    Ok(index)
}

fn latest_operation_event_index_entry(index: &Path) -> Result<Option<OperationEventIndexEntry>> {
    let (lines, _) = reverse_lines(index, None, 2, OPERATION_EVENT_INDEX_LINE_LIMIT)?;
    for (_, line) in lines {
        if line.first() == Some(&b'#') {
            continue;
        }
        return serde_json::from_slice(&line)
            .context("Invalid Activity operation-event index entry")
            .map(Some);
    }
    Ok(None)
}

fn update_operation_event_index_if_present(
    root: &Path,
    journal_offset: u64,
    record: &Record,
) -> Result<()> {
    let Some(entry) = operation_event_index_entry(journal_offset, record) else {
        return Ok(());
    };
    let index = root.join(OPERATION_EVENT_INDEX_FILE);
    if !index.is_file() {
        return Ok(());
    }

    let _lock = activity_index_lock(root, OPERATION_EVENT_INDEX_LOCK_FILE)?;
    if operation_event_index_generation(&index).is_err() {
        let _ = fs::remove_file(&index);
        return Ok(());
    }
    if let Some(last) = latest_operation_event_index_entry(&index)? {
        if last.cursor > entry.cursor {
            // Concurrent completion timestamps can arrive out of key order. Invalidate rather
            // than silently making the navigation index disagree with EventCursor ordering.
            fs::remove_file(&index)?;
            return Ok(());
        }
        if last.cursor == entry.cursor {
            return Ok(());
        }
    }
    let mut options = OpenOptions::new();
    options.append(true).read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW);
    let mut output = options.open(&index)?;
    serde_json::to_writer(&mut output, &entry)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn operation_event_from_index(
    root: &Path,
    entry: &OperationEventIndexEntry,
) -> Result<ActivityEvent> {
    let journal = file(root, &entry.cursor.session_id)?;
    let record = record_at(&journal, entry.journal_offset)?;
    let Some(actual) = operation_event_index_entry(entry.journal_offset, &record) else {
        bail!("Activity operation-event index points to a non-event record");
    };
    if actual.cursor != entry.cursor
        || actual.name != entry.name
        || actual.operation_ref != entry.operation_ref
        || actual.tool != entry.tool
        || actual.result_available != entry.result_available
    {
        bail!("Activity operation-event index does not match authoritative journal data");
    }
    Ok(ActivityEvent {
        event_id: actual.cursor.event_id.clone(),
        name: event_name(match actual.name.as_str() {
            "operation.completed" => Status::Success,
            "operation.failed" => Status::Failed,
            _ => bail!("Activity operation-event index name is invalid"),
        })
        .expect("validated terminal event name"),
        timestamp_ms: actual.cursor.updated_at,
        cursor: encode_event_cursor(&actual.cursor)?,
        operation_ref: actual.operation_ref,
        session_id: actual.cursor.session_id,
        event_sequence: actual.cursor.event_sequence,
        tool: actual.tool,
        result_available: actual.result_available,
    })
}

pub(crate) fn validate_operation_event_cursor(value: &str) -> Result<()> {
    decode_event_cursor(value).map(|_| ())
}

pub(crate) fn next_operation_event(
    config: &Path,
    repository: &Path,
    cursor: Option<&str>,
    name: &str,
    operation_ref: Option<&str>,
) -> Result<ActivityEventScan> {
    let after = cursor.map(decode_event_cursor).transpose()?;
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(ActivityEventScan {
            event: None,
            high_water: None,
        });
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    let index = ensure_operation_event_index(&directory)?;

    let mut before = None;
    let mut candidate = None;
    let mut high_water = None;
    let mut reached_after = false;
    loop {
        let (lines, next) = reverse_lines(&index, before, 128, OPERATION_EVENT_INDEX_LINE_LIMIT)?;
        for (_, line) in lines {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: OperationEventIndexEntry = serde_json::from_slice(&line)
                .context("Invalid Activity operation-event index entry")?;
            if high_water.is_none() {
                high_water = Some(entry.cursor.clone());
            }
            if after.as_ref().is_some_and(|cursor| entry.cursor <= *cursor) {
                reached_after = true;
                break;
            }
            if entry.name == name
                && operation_ref.is_none_or(|expected| expected == entry.operation_ref)
            {
                // Reverse traversal means each replacement is older; the final candidate is the
                // first matching event after the caller's cursor.
                candidate = Some(entry);
            }
        }
        if reached_after {
            break;
        }
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }

    let event = candidate
        .as_ref()
        .map(|entry| operation_event_from_index(&directory, entry))
        .transpose()?;
    Ok(ActivityEventScan {
        event,
        high_water: high_water.as_ref().map(encode_event_cursor).transpose()?,
    })
}

#[cfg(test)]
fn operation_events(
    config: &Path,
    repository: &Path,
    cursor: Option<&str>,
    name: &str,
    operation_ref: Option<&str>,
) -> Result<Vec<ActivityEvent>> {
    let mut cursor = cursor.map(str::to_owned);
    let mut events = Vec::new();
    loop {
        let scan =
            next_operation_event(config, repository, cursor.as_deref(), name, operation_ref)?;
        let Some(event) = scan.event else {
            break;
        };
        cursor = Some(event.cursor.clone());
        events.push(event);
    }
    Ok(events)
}

pub(crate) fn latest_operation_event_cursor(
    config: &Path,
    repository: &Path,
    _name: &str,
    _operation_ref: Option<&str>,
) -> Result<Option<String>> {
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(None);
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    let index = ensure_operation_event_index(&directory)?;
    latest_operation_event_index_entry(&index)?
        .as_ref()
        .map(|entry| encode_event_cursor(&entry.cursor))
        .transpose()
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
    checkpoint_generation: String,
    bounds: Vec<ContinuityBound>,
    total: usize,
    offset: usize,
    before: Option<u64>,
}

pub(crate) struct ContinuityMaterial {
    pub history_revision: String,
    pub checkpoint_state: &'static str,
    pub checkpoint_preview: Vec<Value>,
    pub checkpoint_total: usize,
    pub operations: Vec<Value>,
    pub unresolved_operation_total: usize,
    checkpoint_generation: String,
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
    if let Some(turn_id) = &checkpoint.turn_id {
        value["turn_id"] = Value::String(turn_id.clone());
    }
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

fn resumable_session_state(path: &Path) -> Result<(u64, u64, Option<String>, Option<String>)> {
    let Some(records) = journal_records(path)? else {
        return Ok((0, 0, None, None));
    };
    let mut sequence = 0_u64;
    let mut authored_semantic = 0_u64;
    let mut current_turn_id = None;
    let mut current_objective = None;
    for record in records {
        match record {
            Record::Turn { turn } => {
                current_turn_id = Some(turn.turn_id);
                current_objective = turn.objective;
            }
            Record::Span { event_sequence, .. } => {
                sequence = sequence.max(event_sequence);
            }
            Record::Handoff { event_sequence, .. } => {
                sequence = sequence.max(event_sequence);
                authored_semantic = authored_semantic.saturating_add(1);
            }
            Record::Operation {
                event_sequence: Some(event_sequence),
                ..
            } => {
                sequence = sequence.max(event_sequence);
            }
            _ => {}
        }
    }
    Ok((
        sequence,
        authored_semantic,
        current_turn_id,
        current_objective,
    ))
}

/// Restore execution bookkeeping by the durable database identity, including closed leases.
pub(crate) fn restore_conversation(
    config: &Path,
    repository: &Path,
    id: &str,
    created_at: u64,
) -> Result<Session> {
    let directory = root(config, repository)?;
    let path = file(&directory, id)?;
    let (sequence, authored, turn, objective) = if path.is_file() {
        resumable_session_state(&path)?
    } else {
        (0, 0, None, None)
    };
    Ok(Session::restored(
        id.to_owned(),
        created_at,
        None,
        sequence,
        authored,
        turn,
        objective,
    ))
}

#[cfg(test)]
pub(crate) fn resumable_host_session(
    config: &Path,
    repository: &Path,
    host_session_hash: &str,
) -> Result<Option<Session>> {
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(None);
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;

    let index = ensure_session_index(&directory)?;
    let mut before = None;
    let mut seen = HashSet::new();
    let mut candidate: Option<Session> = None;
    loop {
        let (entries, next) =
            reverse_lines(&index, before, SESSION_PAGE_MAX, SESSION_INDEX_LINE_LIMIT)?;
        for (_, line) in entries {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: SessionIndexEntry =
                serde_json::from_slice(&line).context("Invalid Activity session index entry")?;
            if !seen.insert(entry.session_id.clone()) {
                continue;
            }
            let path = file(&directory, &entry.session_id)?;
            let Some((session_id, started_at, title, context)) = session_header(&path)? else {
                continue;
            };
            if session_id != entry.session_id {
                bail!("Activity journal path does not match its session identity");
            }
            let matches_host = context
                .as_ref()
                .and_then(|value| value.pointer("/client/host_session_hash"))
                .and_then(Value::as_str)
                == Some(host_session_hash);
            if !matches_host {
                continue;
            }
            let Some(summary) = session_summary(&path)? else {
                continue;
            };
            if !summary["ending"].is_null() {
                continue;
            }
            if candidate
                .as_ref()
                .is_none_or(|current| started_at < current.started_at)
            {
                let (sequence, authored_semantic, current_turn_id, current_objective) =
                    resumable_session_state(&path)?;
                candidate = Some(Session::restored(
                    session_id,
                    started_at,
                    title,
                    sequence,
                    authored_semantic,
                    current_turn_id,
                    current_objective,
                ));
            }
        }
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }
    Ok(candidate)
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

    // Session navigation is derived/rebuildable, but identity remains in each journal header.
    // Read only one header per session; never replay full history to answer bootstrap suppression.
    let index = ensure_session_index(&directory)?;
    let mut before = None;
    let mut seen = HashSet::new();
    loop {
        let (entries, next) =
            reverse_lines(&index, before, SESSION_PAGE_MAX, SESSION_INDEX_LINE_LIMIT)?;
        for (_, line) in entries {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: SessionIndexEntry =
                serde_json::from_slice(&line).context("Invalid Activity session index entry")?;
            if !seen.insert(entry.session_id.clone()) {
                continue;
            }
            let path = file(&directory, &entry.session_id)?;
            let Some((session_id, _, _, context)) = session_header(&path)? else {
                continue;
            };
            if session_id != entry.session_id {
                bail!("Activity journal path does not match its session identity");
            }
            if context
                .as_ref()
                .and_then(|value| value.pointer("/client/host_session_hash"))
                .and_then(Value::as_str)
                == Some(host_session_hash)
            {
                return Ok(true);
            }
        }
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }
    Ok(false)
}
pub(crate) fn predecessor_session_context(
    config: &Path,
    repository: &Path,
    session_id: &str,
) -> Result<Option<(String, Option<String>)>> {
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(None);
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;
    let current_path = file(&directory, session_id)?;
    let Some((current_id, current_started_at, _, current_context)) = session_header(&current_path)?
    else {
        return Ok(None);
    };
    if current_id != session_id {
        bail!("Activity journal path does not match its session identity");
    }
    let Some(host_session_hash) = current_context
        .as_ref()
        .and_then(|value| value.pointer("/client/host_session_hash"))
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };

    let index = ensure_session_index(&directory)?;
    let mut before = None;
    let mut seen = HashSet::new();
    let mut candidate: Option<(u64, String, Option<String>)> = None;
    loop {
        let (entries, next) =
            reverse_lines(&index, before, SESSION_PAGE_MAX, SESSION_INDEX_LINE_LIMIT)?;
        for (_, line) in entries {
            if line.first() == Some(&b'#') {
                continue;
            }
            let entry: SessionIndexEntry =
                serde_json::from_slice(&line).context("Invalid Activity session index entry")?;
            if !seen.insert(entry.session_id.clone()) || entry.session_id == session_id {
                continue;
            }
            let path = file(&directory, &entry.session_id)?;
            let Some((candidate_id, started_at, _, context)) = session_header(&path)? else {
                continue;
            };
            if candidate_id != entry.session_id {
                bail!("Activity journal path does not match its session identity");
            }
            if started_at >= current_started_at
                || context
                    .as_ref()
                    .and_then(|value| value.pointer("/client/host_session_hash"))
                    .and_then(Value::as_str)
                    != Some(host_session_hash)
            {
                continue;
            }
            if candidate
                .as_ref()
                .is_none_or(|(current_started, _, _)| started_at > *current_started)
            {
                let (_, _, turn_id, _) = resumable_session_state(&path)?;
                candidate = Some((started_at, candidate_id, turn_id));
            }
        }
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }
    Ok(
        candidate.map(|(_, predecessor_session_id, predecessor_turn_id)| {
            (predecessor_session_id, predecessor_turn_id)
        }),
    )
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
    let directory = root(config, &lease.canonical_repository)?;
    if !directory.exists() {
        return Ok(ContinuityMaterial {
            history_revision: hash(b"empty-continuity"),
            checkpoint_state: "missing",
            checkpoint_preview: Vec::new(),
            checkpoint_total: 0,
            operations: Vec::new(),
            unresolved_operation_total: 0,
            checkpoint_generation: String::new(),
            bounds: Vec::new(),
        });
    }
    private_directory(&config.join("activity"))?;
    private_directory(&directory)?;

    ensure_continuity_navigation(&directory)?;

    // Reconcile only the small unresolved-operation marker set. Durable JSONL remains authority.
    let unresolved_directory = directory.join(UNRESOLVED_OPERATION_DIR);
    let mut unresolved = Vec::<Operation>::new();
    for marker in fs::read_dir(&unresolved_directory)? {
        let marker = marker?;
        if !marker.file_type()?.is_file() {
            continue;
        }
        let operation_ref = fs::read_to_string(marker.path())?;
        let operation_ref = operation_ref.trim();
        if operation_ref.is_empty() {
            let _ = fs::remove_file(marker.path());
            continue;
        }
        let Some(mut operation) = operation(config, &lease.canonical_repository, operation_ref)?
        else {
            let _ = fs::remove_file(marker.path());
            continue;
        };
        if operation.status == Status::Running && lease.active_operation(operation_ref).is_none() {
            operation = mark_operation_unknown(config, &lease.canonical_repository, operation_ref)?
                .context("unresolved Activity operation disappeared during reconciliation")?;
        }
        if matches!(operation.status, Status::Running | Status::Unknown) {
            unresolved.push(operation);
        } else {
            let _ = fs::remove_file(marker.path());
        }
    }
    unresolved.sort_by_key(|operation| std::cmp::Reverse(operation.updated_at));
    let unresolved_operation_total = unresolved.len();
    unresolved.truncate(CONTINUITY_OPERATION_LIMIT);

    // mark_operation_unknown may have updated the derived operation index/summary generation state.
    let (checkpoint_index, operation_index, summary) = ensure_continuity_navigation(&directory)?;

    let preview_entries = checkpoint_index_page(
        &checkpoint_index,
        None,
        4.min(summary.checkpoint_total),
        None,
    )?
    .0;
    let mut checkpoint_preview = Vec::with_capacity(preview_entries.len());
    let mut latest_checkpoint = None;
    for entry in preview_entries {
        let checkpoint = checkpoint_from_index(&directory, &entry)?;
        if latest_checkpoint.is_none() {
            latest_checkpoint = Some(checkpoint.clone());
        }
        checkpoint_preview.push(checkpoint_value(&checkpoint));
    }

    let max_observed_sequence = latest_checkpoint
        .as_ref()
        .map(|checkpoint| {
            max_observed_sequence_from_tail(&file(&directory, &checkpoint.session_id)?)
        })
        .transpose()?
        .unwrap_or(0);
    let checkpoint_state = classify_checkpoint(
        latest_checkpoint
            .as_ref()
            .map(|checkpoint| (checkpoint, max_observed_sequence)),
        plan_revision,
    );

    let operation_value = |operation: &Operation| {
        json!({
            "operation_ref": operation.operation_ref,
            "tool": operation.tool,
            "status": operation.status,
            "started_at": operation.started_at,
            "updated_at": operation.updated_at,
            "result_available": operation.result.is_some(),
            "result_via": operation.result.as_ref().map(|_| "manage_execution output"),
        })
    };
    let mut operations = unresolved.iter().map(operation_value).collect::<Vec<_>>();
    let terminal_budget = CONTINUITY_OPERATION_LIMIT
        .saturating_sub(operations.len())
        .min(8);
    if terminal_budget > 0 {
        operations.extend(
            recent_terminal_operations(&directory, &operation_index, terminal_budget)?
                .iter()
                .map(operation_value),
        );
    }

    let bounds = summary
        .checkpoint_bounds
        .iter()
        .map(|(session_id, max_sequence)| ContinuityBound {
            session_id: session_id.clone(),
            max_sequence: *max_sequence,
        })
        .collect::<Vec<_>>();
    let history_revision = hash(&serde_json::to_vec(&json!({
        "generation": summary.generation,
        "checkpoint_bytes": fs::metadata(&checkpoint_index)?.len(),
        "operation_bytes": fs::metadata(&operation_index)?.len(),
        "checkpoint_total": summary.checkpoint_total,
        "bounds": bounds,
        "unresolved_operation_total": unresolved_operation_total,
        "operations": operations,
    }))?);

    Ok(ContinuityMaterial {
        history_revision,
        checkpoint_state,
        checkpoint_preview,
        checkpoint_total: summary.checkpoint_total,
        operations,
        unresolved_operation_total,
        checkpoint_generation: summary.generation,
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
    if cursor.version != 2
        || cursor.bootstrap_revision.len() != 64
        || !cursor
            .bootstrap_revision
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
        || Uuid::parse_str(&cursor.checkpoint_generation).is_err()
        || cursor.offset > cursor.total
    {
        return Err(continuity_input_error("Invalid continuity cursor"));
    }
    let mut sessions = HashSet::new();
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
    let directory = root(config, repository)?;
    if !directory.exists() {
        bail!("revision-pinned Activity continuity history is no longer available");
    }
    let (checkpoint_index, _, summary) = ensure_continuity_navigation(&directory)?;
    if summary.generation != material.checkpoint_generation {
        bail!("revision-pinned Activity continuity history is no longer available");
    }
    let bounds = material
        .bounds
        .iter()
        .map(|bound| (bound.session_id.clone(), bound.max_sequence))
        .collect::<BTreeMap<_, _>>();
    let before = if offset == 0 {
        None
    } else {
        let (seen, next) = checkpoint_index_page(&checkpoint_index, None, offset, Some(&bounds))?;
        if seen.len() != offset {
            bail!("revision-pinned Activity continuity history is no longer available");
        }
        next
    };
    if offset > 0 && offset < material.checkpoint_total && before.is_none() {
        bail!("revision-pinned Activity continuity history is no longer available");
    }

    encode_cursor(&ContinuityCursor {
        version: 2,
        workspace: crate::workspace::id_for_root(config, repository)?,
        bootstrap_revision: bootstrap_revision.to_owned(),
        checkpoint_generation: material.checkpoint_generation.clone(),
        bounds: material.bounds.clone(),
        total: material.checkpoint_total,
        offset,
        before,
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
    let directory = root(config, repository)?;
    if !directory.exists() {
        bail!("revision-pinned Activity continuity history is no longer available");
    }
    let (checkpoint_index, _, summary) = ensure_continuity_navigation(&directory)?;
    if summary.generation != cursor.checkpoint_generation {
        bail!("revision-pinned Activity continuity history is no longer available");
    }

    let bounds = cursor
        .bounds
        .iter()
        .map(|bound| (bound.session_id.clone(), bound.max_sequence))
        .collect::<BTreeMap<_, _>>();
    let remaining = cursor.total.saturating_sub(cursor.offset);
    let page_limit = limit.min(remaining);
    let (entries, next) =
        checkpoint_index_page(&checkpoint_index, cursor.before, page_limit, Some(&bounds))?;
    if entries.len() != page_limit {
        bail!("revision-pinned Activity continuity history is no longer available");
    }

    let items = entries
        .iter()
        .map(|entry| {
            checkpoint_from_index(&directory, entry).map(|checkpoint| checkpoint_value(&checkpoint))
        })
        .collect::<Result<Vec<_>>>()?;
    cursor.offset = cursor.offset.saturating_add(items.len());
    let complete = cursor.offset == cursor.total;
    cursor.before = next;
    if !complete && cursor.before.is_none() {
        bail!("revision-pinned Activity continuity history is no longer available");
    }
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

        let history = crate::repository_history::RepositoryHistory::open(config, &lease.canonical_repository).ok();
        let continuity = crate::plan::continuity(config, &lease.project_name).ok();
        let mut urgent: Option<(u8, u64, Value)> = None;
        let mut latest: Option<(u64, Option<Value>)> = None;

        for session in sessions {
            // A live lease/session is not proof of an unfinished Turn. Never
            // advertise finalized, superseded or unavailable history as active work.
            let Some(turn) = session.current_turn_id().and_then(|id| {
                history.as_ref()?.turn(&session.id, &id).ok().flatten()
            }).filter(|turn| turn.status == "active" && turn.completed_at.is_none()) else {
                continue;
            };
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
                    "title": turn.title.as_deref().or(session.title.as_deref()).unwrap_or(&lease.project_name),
                    "project": lease.project_name,
                    "repository": lease.project_repository().to_string_lossy(),
                    "workspace_id": lease.workspace.id,
                    "workspace_root": lease.canonical_repository.to_string_lossy(),
                    "branch": lease.workspace.branch,
                    "turn_id": session.current_turn_id(),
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
    let mut groups: Vec<Value> = Vec::new();
    for session in projected {
        let summary = json!({"session_id":session["session_id"],"turn_id":session["turn_id"],
            "branch":session["branch"],"workspace_id":session["workspace_id"],"state":session["state"],
            "title":session["title"],"last_activity":session["last_activity"]});
        if let Some(group) = groups.iter_mut().find(|group| group["repository"] == session["repository"]) {
            group["active_turns"].as_array_mut().unwrap().push(summary);
        } else {
            let mut group = session;
            group["active_turns"] = json!([summary]);
            groups.push(group);
        }
    }
    let projected = groups;
    projected
}

fn boot_revision() -> &'static str {
    static BOOT: OnceLock<String> = OnceLock::new();
    BOOT.get_or_init(|| Uuid::new_v4().to_string()).as_str()
}

fn activity_change_identity(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    requested: Option<&str>,
) -> Result<Value> {
    let directory = root(config, repository)?;
    let live = leases.leases_by_repository(repository);
    let mut current = None;
    let mut current_started_at = 0_u64;
    let mut live_meta = Vec::new();
    let mut degraded = false;
    let mut seen = HashSet::new();

    for lease in &live {
        let sessions = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .cloned()
            .collect::<Vec<_>>();
        for session in sessions
            .into_iter()
            .chain(std::iter::once(Arc::clone(&lease.activity)))
        {
            if session.id != lease.activity.id && session.started_at >= current_started_at {
                current_started_at = session.started_at;
                current = Some(session.id.clone());
            }
            if !seen.insert(session.id.clone()) {
                continue;
            }
            let state = session.state();
            degraded |= state.degraded;
            let journal_bytes = file(&directory, &session.id)
                .ok()
                .and_then(|path| fs::metadata(path).ok())
                .map(|metadata| metadata.len())
                .unwrap_or(0);
            live_meta.push(json!({
                "session_id":session.id,
                "started_at":session.started_at,
                "sequence":state.sequence,
                "running":state.running,
                "authored_semantic":state.authored_semantic,
                "degraded":state.degraded,
                "journal_bytes":journal_bytes
            }));
        }
    }
    if current.is_none() {
        current = live
            .iter()
            .map(|lease| Arc::clone(&lease.activity))
            .max_by_key(|session| session.started_at)
            .map(|session| session.id.clone());
    }
    live_meta.sort_by(|left, right| {
        left["session_id"]
            .as_str()
            .cmp(&right["session_id"].as_str())
    });

    let (session_generation, session_index_bytes, newest) = if directory.is_dir() {
        private_directory(&config.join("activity"))?;
        private_directory(&directory)?;
        let index = ensure_session_index(&directory)?;
        let generation = session_index_generation(&index)?;
        let bytes = fs::metadata(&index)?.len();
        let newest = if requested.is_none() && current.is_none() {
            session_page(&directory, None, 1)?
                .0
                .first()
                .and_then(|session| session["session_id"].as_str())
                .map(str::to_owned)
        } else {
            None
        };
        (Some(generation), bytes, newest)
    } else {
        (None, 0, None)
    };
    let selected = requested
        .map(str::to_owned)
        .or_else(|| current.clone())
        .or(newest);
    let selected_bytes = selected
        .as_deref()
        .and_then(|session| file(&directory, session).ok())
        .and_then(|path| fs::metadata(path).ok())
        .map(|metadata| metadata.len())
        .unwrap_or(0);
    let mut jobs = if !live.is_empty() {
        crate::host_job::running_jobs(config, repository).unwrap_or_default()
    } else {
        Vec::new()
    };
    jobs.sort_by_key(|job| (job.started_at, job.job_id.clone()));
    let jobs = jobs
        .into_iter()
        .map(|job| json!({"job_id":job.job_id,"started_at":job.started_at}))
        .collect::<Vec<_>>();
    let enabled = load_settings(config)?.enabled;
    let revision_material = json!({
        "boot":boot_revision(),
        "session_generation":session_generation,
        "session_index_bytes":session_index_bytes,
        "selected":selected,
        "selected_bytes":selected_bytes,
        "current":current,
        "live":live_meta,
        "jobs":jobs,
        "enabled":enabled,
        "degraded":degraded
    });
    let revision = hash(&serde_json::to_vec(&revision_material)?);
    Ok(json!({
        "revision":revision,
        "selected":selected,
        "current":current,
        "enabled":enabled,
        "degraded":degraded
    }))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryPageCursor {
    version: u8,
    session: String,
    before: u64,
}

fn encode_history_cursor(cursor: &HistoryPageCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

fn decode_history_cursor(value: &str) -> Result<HistoryPageCursor> {
    if value.is_empty() || value.len() > 1024 || !value.len().is_multiple_of(2) {
        bail!("Invalid Activity history cursor");
    }
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for index in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[index..index + 2])
            .context("Invalid Activity history cursor")?;
        decoded.push(u8::from_str_radix(pair, 16).context("Invalid Activity history cursor")?);
    }
    let cursor: HistoryPageCursor =
        serde_json::from_slice(&decoded).context("Invalid Activity history cursor")?;
    if cursor.version != 1 || Uuid::parse_str(&cursor.session).is_err() {
        bail!("Invalid Activity history cursor");
    }
    Ok(cursor)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TurnPageCursor {
    version: u8,
    session: String,
    before: u64,
}

fn encode_turn_cursor(cursor: &TurnPageCursor) -> Result<String> {
    let bytes = serde_json::to_vec(cursor)?;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}")?;
    }
    Ok(encoded)
}

fn decode_turn_cursor(value: &str) -> Result<TurnPageCursor> {
    if value.is_empty() || value.len() > 1024 || !value.len().is_multiple_of(2) {
        bail!("Invalid repository turn cursor");
    }
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for index in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[index..index + 2])
            .context("Invalid repository turn cursor")?;
        decoded.push(u8::from_str_radix(pair, 16).context("Invalid repository turn cursor")?);
    }
    let cursor: TurnPageCursor =
        serde_json::from_slice(&decoded).context("Invalid repository turn cursor")?;
    if cursor.version != 1 || Uuid::parse_str(&cursor.session).is_err() {
        bail!("Invalid repository turn cursor");
    }
    Ok(cursor)
}

pub(crate) fn turn_page(
    config: &Path,
    repository: &Path,
    session_id: &str,
    cursor: Option<&str>,
    limit: usize,
) -> Result<(Vec<Value>, Option<String>)> {
    if !(1..=HISTORY_PAGE_MAX).contains(&limit) {
        bail!("repository turn page limit must be between 1 and {HISTORY_PAGE_MAX}");
    }
    Uuid::parse_str(session_id).context("repository turn session is invalid")?;
    let directory = root(config, repository)?;
    let path = file(&directory, session_id)?;
    if !path.is_file() {
        bail!("Activity session is not present in this repository");
    }
    let Some((header_session, _, _, _)) = session_header(&path)? else {
        bail!("Activity session is not present in this repository");
    };
    if header_session != session_id {
        bail!("Activity journal path does not match its session identity");
    }

    let mut before = match cursor {
        Some(value) => {
            let decoded = decode_turn_cursor(value)?;
            if decoded.session != session_id {
                bail!("repository turn cursor belongs to another session");
            }
            Some(decoded.before)
        }
        None => None,
    };
    let chunk_limit = limit.saturating_mul(8).clamp(32, 512);
    let mut turns = Vec::with_capacity(limit);
    let mut last_included_offset = None;
    let mut has_more = false;

    'scan: loop {
        let (lines, next) = reverse_lines(&path, before, chunk_limit, ACTIVITY_LINE_LIMIT)?;
        if lines.is_empty() {
            break;
        }
        for (offset, line) in lines {
            let record: Record =
                serde_json::from_slice(&line).context("Invalid committed Activity turn record")?;
            let Record::Turn { turn } = record else {
                continue;
            };
            if turn.session_id != session_id {
                bail!("Activity turn belongs to another session");
            }
            if turns.len() == limit {
                has_more = true;
                break 'scan;
            }
            last_included_offset = Some(offset);
            turns.push(serde_json::to_value(turn)?);
        }
        let Some(next) = next else {
            break;
        };
        before = Some(next);
    }

    let next_cursor = if has_more {
        last_included_offset
            .map(|before| {
                encode_turn_cursor(&TurnPageCursor {
                    version: 1,
                    session: session_id.to_owned(),
                    before,
                })
            })
            .transpose()?
    } else {
        None
    };
    Ok((turns, next_cursor))
}

type HistoryProjection = (
    Vec<Span>,
    Vec<Checkpoint>,
    Option<Value>,
    Vec<transport::Boundary>,
    Vec<Operation>,
    Vec<Turn>,
    Vec<Value>,
);

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Running => "running",
        Status::Success => "success",
        Status::Failed => "failed",
        Status::Cancelled => "cancelled",
        Status::Unknown => "unknown",
    }
}

fn journal_kind_name(kind: JournalKind) -> &'static str {
    match kind {
        JournalKind::Finding => "finding",
        JournalKind::Continuation => "continuation",
        JournalKind::Decision => "decision",
        JournalKind::Milestone => "milestone",
        JournalKind::Verification => "verification",
        JournalKind::Blocker => "blocker",
        JournalKind::Handoff => "handoff",
    }
}

fn transport_phase_name(phase: &transport::Phase) -> &'static str {
    match phase {
        transport::Phase::EdgeReceived => "edge_received",
        transport::Phase::EdgeForwarded => "edge_forwarded",
        transport::Phase::RunnerReceived => "runner_received",
        transport::Phase::RunnerDispatch => "runner_dispatch",
        transport::Phase::ProviderRunning => "provider_running",
        transport::Phase::ProviderCompleted => "provider_completed",
        transport::Phase::ProviderFailed => "provider_failed",
        transport::Phase::Cancelled => "cancelled",
        transport::Phase::ResponseSerialized => "response_serialized",
        transport::Phase::ResponseUnconfirmed => "response_unconfirmed",
        transport::Phase::EdgeReturned => "edge_returned",
    }
}

fn matches_turn(filter: Option<&str>, turn_id: Option<&str>) -> bool {
    filter.is_none_or(|expected| turn_id == Some(expected))
}

fn project_history_page(
    records: Vec<Record>,
    session_id: &str,
    turn_filter: Option<&str>,
) -> HistoryProjection {
    let mut spans = Vec::new();
    let mut checkpoints = Vec::new();
    let mut ending = None;
    let mut boundaries = Vec::new();
    let mut operations = Vec::new();
    let mut turns = Vec::new();
    let mut events = Vec::new();
    let mut seen_spans = HashSet::new();
    let mut seen_operations = HashSet::new();

    for record in records {
        match record {
            Record::Session { .. } => {}
            Record::Turn { turn } => {
                if turn_filter.is_none_or(|expected| turn.turn_id == expected) {
                    turns.push(turn);
                }
            }
            Record::Transport { boundary } => {
                if turn_filter.is_some() {
                    continue;
                }
                let source = boundary
                    .provider
                    .clone()
                    .unwrap_or_else(|| "developer_transport".into());
                let phase = transport_phase_name(&boundary.phase);
                events.push(json!({
                    "event_id":boundary.event_id,
                    "session_id":session_id,
                    "turn_id":Value::Null,
                    "timestamp":boundary.observed_at,
                    "source":"transport",
                    "tool":source,
                    "verb":phase,
                    "text":format!("Transport {phase}"),
                    "references":{
                        "correlation_id":boundary.correlation_id,
                        "payload":boundary.payload
                    }
                }));
                boundaries.push(boundary);
            }
            Record::Operation { operation, .. } => {
                if !matches_turn(turn_filter, operation.turn_id.as_deref())
                    || !seen_operations.insert(operation.operation_ref.clone())
                {
                    continue;
                }
                let status = status_name(operation.status);
                events.push(json!({
                    "event_id":format!("operation:{}", operation.operation_ref),
                    "session_id":operation.session_id,
                    "turn_id":operation.turn_id,
                    "timestamp":operation.updated_at,
                    "source":"operation",
                    "tool":operation.tool,
                    "verb":status,
                    "text":format!("{} · {status}", operation.tool),
                    "status":status,
                    "references":{
                        "operation_ref":operation.operation_ref,
                        "result":operation.result
                    }
                }));
                operations.push(operation);
            }
            Record::Span { span, .. } => {
                if !matches_turn(turn_filter, span.turn_id.as_deref())
                    || !seen_spans.insert(span.span_id.clone())
                {
                    continue;
                }
                let status = status_name(span.status);
                events.push(json!({
                    "event_id":span.linked_event_id.clone().unwrap_or_else(|| format!("span:{}", span.span_id)),
                    "session_id":span.session_id,
                    "turn_id":span.turn_id,
                    "timestamp":span.started_at,
                    "source":"tool",
                    "tool":span.tool,
                    "verb":span.action.clone().unwrap_or_else(|| "called".into()),
                    "text":span.summary,
                    "status":status,
                    "task_id":span.task_id,
                    "references":{
                        "span_id":span.span_id,
                        "trace_id":span.trace_id,
                        "request_id":span.request_id,
                        "detail":span.detail,
                        "plan_progress":span.plan_progress
                    }
                }));
                spans.push(span);
            }
            Record::Handoff { handoff, .. } => {
                if !matches_turn(turn_filter, handoff.turn_id.as_deref()) {
                    continue;
                }
                let verb = journal_kind_name(handoff.kind);
                events.push(json!({
                    "event_id":format!("handoff:{}", handoff.handoff_id),
                    "session_id":handoff.session_id,
                    "turn_id":handoff.turn_id,
                    "timestamp":handoff.created_at,
                    "source":"journal",
                    "tool":handoff.tool,
                    "verb":verb,
                    "text":handoff.text,
                    "task_id":handoff.task_id,
                    "references":{
                        "handoff_id":handoff.handoff_id,
                        "linked_event_id":handoff.linked_event_id,
                        "finding_state":handoff.finding_state,
                        "supersedes_handoff_id":handoff.supersedes_handoff_id,
                        "sequence":handoff.sequence,
                        "source_revisions":handoff.source_revisions
                    }
                }));
                checkpoints.push(handoff_as_checkpoint(&handoff));
            }
            Record::End { outcome, ended_at } => {
                if ending.is_none() {
                    ending = Some(json!({"outcome":outcome,"ended_at":ended_at}));
                }
            }
        }
    }
    spans.sort_by_key(|span| span.sequence);
    checkpoints.sort_by_key(|checkpoint| checkpoint.sequence);
    boundaries.sort_by_key(|boundary| boundary.observed_at);
    operations.sort_by_key(|operation| operation.started_at);
    turns.sort_by_key(|turn| turn.started_at);
    events.sort_by(|left, right| {
        left["timestamp"]
            .as_u64()
            .cmp(&right["timestamp"].as_u64())
            .then_with(|| left["event_id"].as_str().cmp(&right["event_id"].as_str()))
    });
    (
        spans,
        checkpoints,
        ending,
        boundaries,
        operations,
        turns,
        events,
    )
}

fn resolve_turn_metadata(
    path: &Path,
    session_id: &str,
    page_turns: Vec<Turn>,
    events: &[Value],
    requested_turn: Option<&str>,
) -> Result<Vec<Turn>> {
    let mut wanted = events
        .iter()
        .filter_map(|event| event["turn_id"].as_str().map(str::to_owned))
        .collect::<HashSet<_>>();
    wanted.extend(page_turns.iter().map(|turn| turn.turn_id.clone()));
    if let Some(turn) = requested_turn {
        wanted.insert(turn.to_owned());
    }

    let mut resolved = page_turns
        .into_iter()
        .map(|turn| (turn.turn_id.clone(), turn))
        .collect::<BTreeMap<_, _>>();
    wanted.retain(|turn_id| !resolved.contains_key(turn_id));

    if !wanted.is_empty() {
        let mut reader = BufReader::new(File::open(path)?);
        let mut line = Vec::new();
        while !wanted.is_empty() {
            line.clear();
            let bytes = reader.read_until(b'\n', &mut line)?;
            if bytes == 0 {
                break;
            }
            if line.len() > ACTIVITY_LINE_LIMIT.saturating_add(1) {
                bail!("Activity metadata record exceeds the bounded line limit");
            }
            while matches!(line.last(), Some(b'\n' | b'\r')) {
                line.pop();
            }
            if line.is_empty() {
                continue;
            }
            let record: Record = serde_json::from_slice(&line)
                .context("Invalid committed Activity metadata record")?;
            if let Record::Turn { turn } = record
                && turn.session_id == session_id
                && wanted.remove(&turn.turn_id)
            {
                resolved.insert(turn.turn_id.clone(), turn);
            }
        }
    }

    if let Some(requested) = requested_turn
        && !resolved.contains_key(requested)
        && !events
            .iter()
            .any(|event| event["turn_id"].as_str() == Some(requested))
    {
        bail!("Activity turn is not present in the selected session");
    }

    for turn_id in wanted {
        let started_at = events
            .iter()
            .filter(|event| event["turn_id"].as_str() == Some(turn_id.as_str()))
            .filter_map(|event| event["timestamp"].as_u64())
            .min()
            .unwrap_or(0);
        resolved.insert(
            turn_id.clone(),
            Turn {
                turn_id,
                session_id: session_id.to_owned(),
                started_at,
                title: None,
                objective: None,
            },
        );
    }

    let mut turns = resolved.into_values().collect::<Vec<_>>();
    turns.sort_by_key(|turn| turn.started_at);
    Ok(turns)
}

#[allow(
    clippy::too_many_arguments,
    reason = "owner Activity paging keeps independent wire cursor and limit fields explicit"
)]
pub(crate) fn snapshot_page(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    requested: Option<&str>,
    requested_turn: Option<&str>,
    sessions_cursor: Option<&str>,
    history_cursor: Option<&str>,
    session_limit: usize,
    history_limit: usize,
) -> Result<Value> {
    if requested_turn.is_some() && requested.is_none() {
        bail!("Activity turn filter requires an explicit session");
    }
    if let Some(turn) = requested_turn {
        Uuid::parse_str(turn).context("Activity turn filter is invalid")?;
    }
    if !(1..=SESSION_PAGE_MAX).contains(&session_limit) {
        bail!("Activity session page limit must be between 1 and {SESSION_PAGE_MAX}");
    }
    if !(1..=HISTORY_PAGE_MAX).contains(&history_limit) {
        bail!("Activity history page limit must be between 1 and {HISTORY_PAGE_MAX}");
    }
    let live = leases.leases_by_repository(repository);
    let identity = activity_change_identity(config, repository, leases, requested)?;
    let mut degraded = identity["degraded"].as_bool().unwrap_or(false);
    let directory = root(config, repository)?;
    let (mut sessions, sessions_next) = if directory.is_dir() {
        session_page(&directory, sessions_cursor, session_limit)?
    } else {
        (Vec::new(), None)
    };
    let current = identity["current"].as_str().map(str::to_owned);
    let selected = identity["selected"].as_str().map(str::to_owned);
    let mut live_session_ids = HashSet::new();

    for lease in &live {
        let semantic_sessions = lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let mut active = semantic_sessions;
        if !active.iter().any(|session| session.id == lease.activity.id) {
            active.push(Arc::clone(&lease.activity));
        }
        for session in active {
            live_session_ids.insert(session.id.clone());
            if sessions
                .iter()
                .any(|candidate| candidate["session_id"].as_str() == Some(&session.id))
            {
                continue;
            }
            let path = file(&directory, &session.id)?;
            if path.is_file() {
                match session_summary(&path) {
                    Ok(Some(summary)) => {
                        sessions.push(summary);
                        continue;
                    }
                    Ok(None) => {}
                    Err(_) => degraded = true,
                }
            }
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

    if let Some(id) = &selected
        && !sessions
            .iter()
            .any(|session| session["session_id"].as_str() == Some(id))
    {
        let path = file(&directory, id)?;
        if path.is_file()
            && let Some(summary) = session_summary(&path)?
        {
            sessions.push(summary);
        }
    }
    if let Some(id) = &selected
        && !sessions
            .iter()
            .any(|session| session["session_id"].as_str() == Some(id))
    {
        bail!("Activity session is not present in this repository");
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

    let mut spans = Vec::new();
    let mut checkpoints = Vec::new();
    let mut transport = Vec::new();
    let mut operations = Vec::new();
    let mut turns = Vec::new();
    let mut events = Vec::new();
    let mut history_next = None;
    let mut ending = selected.as_ref().and_then(|id| {
        sessions
            .iter()
            .find(|session| session["session_id"].as_str() == Some(id))
            .and_then(|session| session.get("ending"))
            .filter(|value| !value.is_null())
            .cloned()
    });

    if let Some(id) = &selected {
        let before = match history_cursor {
            Some(cursor) => {
                let cursor = decode_history_cursor(cursor)?;
                if cursor.session != *id {
                    bail!("Activity history cursor belongs to another session");
                }
                Some(cursor.before)
            }
            None => None,
        };
        let path = file(&directory, id)?;
        if path.is_file() {
            match journal_page(&path, before, history_limit) {
                Ok((records, next_before)) => {
                    let (
                        page_spans,
                        page_checkpoints,
                        page_ending,
                        page_transport,
                        page_operations,
                        page_turns,
                        page_events,
                    ) = project_history_page(records, id, requested_turn);
                    spans = page_spans;
                    checkpoints = page_checkpoints;
                    transport = page_transport;
                    operations = page_operations;
                    events = page_events;
                    turns = resolve_turn_metadata(&path, id, page_turns, &events, requested_turn)?;
                    if ending.is_none() {
                        ending = page_ending;
                    }
                    history_next = next_before
                        .map(|before| {
                            encode_history_cursor(&HistoryPageCursor {
                                version: 1,
                                session: id.clone(),
                                before,
                            })
                        })
                        .transpose()?;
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
        for event in &mut events {
            if event["source"] == "tool" && event["status"] == "running" {
                event["status"] = Value::String("unknown".into());
            }
        }
    }
    let metadata_sessions = selected
        .as_ref()
        .and_then(|id| {
            sessions
                .iter()
                .find(|session| session["session_id"].as_str() == Some(id))
        })
        .cloned()
        .into_iter()
        .collect::<Vec<_>>();
    let jobs = if is_live {
        crate::host_job::running_jobs(config, repository)
            .map(|values| {
                values
                    .into_iter()
                    .map(|job| {
                        json!({
                            "job_id":job.job_id,
                            "started_at":job.started_at,
                            "state":"running"
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|_| {
                degraded = true;
                Vec::new()
            })
    } else {
        Vec::new()
    };
    Ok(json!({
        "repository":repository,
        "sessions":sessions,
        "selected":selected,
        "current":current,
        "events":events,
        "metadata":{
            "sessions":metadata_sessions,
            "turns":turns
        },
        "spans":spans,
        "checkpoints":checkpoints,
        "operations":operations,
        "turns":turns,
        "live":is_live,
        "degraded":degraded,
        "enabled":identity["enabled"],
        "ending":ending,
        "jobs":jobs,
        "transport":transport,
        "revision":identity["revision"],
        "pagination":{
            "sessions":{
                "limit":session_limit,
                "next_cursor":sessions_next,
                "has_more":sessions_next.is_some()
            },
            "history":{
                "limit":history_limit,
                "next_cursor":history_next,
                "has_more":history_next.is_some()
            }
        }
    }))
}

pub(crate) fn snapshot(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    selected: Option<&str>,
) -> Result<Value> {
    snapshot_page(
        config,
        repository,
        leases,
        selected,
        None,
        None,
        None,
        SESSION_PAGE_DEFAULT,
        HISTORY_PAGE_DEFAULT,
    )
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
        // Watch BEFORE the compact identity read. Notify also exposes fail-open degradation.
        let events = DirectoryEvents::new(ancestor)?;
        let live = leases.leases_by_repository(repository);
        let job_events = if !live.is_empty() {
            crate::host_job::running_jobs(config, repository)?
                .into_iter()
                .map(|job| {
                    crate::host_job::JobEvents::new(config, repository, &job.job_id, job.pid)
                })
                .collect::<Result<Vec<_>>>()?
        } else {
            Vec::new()
        };
        let changed = any_activity_changed(&live);
        tokio::pin!(changed);
        // Poll once to register Notify before the read, closing notify/read races.
        use std::future::Future;
        let _ = std::future::poll_fn(|cx| {
            let _ = changed.as_mut().poll(cx);
            std::task::Poll::Ready(())
        })
        .await;
        let identity = activity_change_identity(config, repository, leases, selected)?;
        if after != identity["revision"].as_str() {
            return Ok(identity);
        }
        tokio::select! {
            result=events.changed()=>result?,
            _=&mut changed=>{},
            result=any_job_changed(&job_events)=>result?,
            _=cancellation.cancelled()=>bail!("Activity observation cancelled"),
        }
    }
}

async fn any_activity_changed(leases: &[Arc<crate::lease::Lease>]) {
    if leases.is_empty() {
        std::future::pending::<()>().await;
        return;
    }
    use std::future::Future;
    let mut changes = leases
        .iter()
        .map(|lease| Box::pin(lease.activity.changed.notified()))
        .collect::<Vec<_>>();
    std::future::poll_fn(|cx| {
        for change in &mut changes {
            if change.as_mut().poll(cx).is_ready() {
                return std::task::Poll::Ready(());
            }
        }
        std::task::Poll::Pending
    })
    .await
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
fn live_session_ids(leases: &LeaseMap, repository: &Path) -> HashSet<String> {
    let mut ids = HashSet::new();
    for lease in leases.leases_by_repository(repository) {
        ids.extend(
            lease
                .sessions
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .keys()
                .cloned(),
        );
        ids.insert(lease.activity.id.clone());
    }
    ids
}

fn invalidate_activity_indexes(directory: &Path) {
    let _ = fs::remove_file(directory.join(SESSION_INDEX_FILE));
    let _ = fs::remove_file(directory.join(OPERATION_EVENT_INDEX_FILE));
    invalidate_continuity_navigation(directory);
}

pub(crate) fn delete(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    session: &str,
) -> Result<()> {
    let live = leases.get_by_repository(repository);
    if live_session_ids(leases, repository).contains(session) {
        bail!("A live Activity session cannot be deleted");
    }
    let directory = root(config, repository)?;
    let path = file(&directory, session)?;
    session_header(&path)?.context("Activity journal has no committed session header")?;
    transport::delete_payloads(config, repository, session)?;
    fs::remove_file(path)?;
    invalidate_activity_indexes(&directory);
    if let Some(lease) = &live {
        lease.activity.changed.notify_waiters();
    }
    Ok(())
}

pub(crate) fn purge(
    config: &Path,
    repository: &Path,
    leases: &LeaseMap,
    from: u64,
    to: u64,
) -> Result<usize> {
    if from >= to {
        bail!("Activity purge range must have from < to");
    }
    let directory = root(config, repository)?;
    if !directory.exists() {
        return Ok(0);
    }
    private_directory(&directory)?;
    let protected = live_session_ids(leases, repository);
    let mut deleted = 0usize;
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(session) = name.strip_suffix(".jsonl") else {
            continue;
        };
        if Uuid::parse_str(session).is_err() || protected.contains(session) {
            continue;
        }
        let Some(summary) = session_summary(&entry.path())? else {
            continue;
        };
        let observed_at = summary["last_activity"]
            .as_u64()
            .unwrap_or_else(|| summary["started_at"].as_u64().unwrap_or(0));
        if observed_at < from || observed_at >= to {
            continue;
        }
        transport::delete_payloads(config, repository, session)?;
        fs::remove_file(entry.path())?;
        deleted = deleted.saturating_add(1);
    }
    if deleted > 0 {
        invalidate_activity_indexes(&directory);
        for lease in leases.leases_by_repository(repository) {
            lease.activity.changed.notify_waiters();
        }
    }
    Ok(deleted)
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
            linked_event_id: None,
            session_id: session.id.clone(),
            turn_id: session.state().current_turn_id.clone(),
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
            turn_id: session.state().current_turn_id.clone(),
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
    fn handoff_record(
        checkpoint: Checkpoint,
        linked_event_id: impl Into<String>,
        event_sequence: u64,
    ) -> Record {
        let handoff_id = checkpoint.checkpoint_id;
        let finding_state =
            (checkpoint.kind == JournalKind::Finding).then_some(FindingState::Active);
        Record::Handoff {
            event_id: format!("handoff:{handoff_id}"),
            event_sequence,
            handoff: HandoffRecord {
                handoff_id,
                session_id: checkpoint.session_id,
                turn_id: checkpoint.turn_id,
                sequence: checkpoint.sequence,
                repository: checkpoint.repository,
                runner: checkpoint.runner,
                lease: checkpoint.lease,
                task_id: checkpoint.task_id,
                linked_event_id: linked_event_id.into(),
                tool: "activity".into(),
                kind: checkpoint.kind,
                finding_state,
                supersedes_handoff_id: None,
                text: checkpoint.text,
                created_at: checkpoint.created_at,
                source_revisions: checkpoint.source_revisions,
            },
        }
    }

    fn append_raw(path: &Path, bytes: &[u8]) {
        let mut file = OpenOptions::new().append(true).open(path).unwrap();
        std::io::Write::write_all(&mut file, bytes).unwrap();
    }

    fn write_handoff_journal(directory: &Path, session: &Session, text: &str) -> PathBuf {
        let path = file(directory, &session.id).unwrap();
        append(
            &path,
            &handoff_record(
                checkpoint(session, 1, session.started_at, text),
                "activity-test",
                1,
            ),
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

    #[test]
    fn history_export_projects_turns_and_events_from_jsonl() {
        let root_dir = fixture();
        let config = root_dir.join("config");
        let repository = root_dir.join("repository");
        fs::create_dir_all(&config).unwrap();
        register_repository(&config, &repository);
        let repository = fs::canonicalize(repository).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&config.join("activity")).unwrap();
        private_directory(&directory).unwrap();

        let session = Session::new();
        let turn = Turn {
            turn_id: Uuid::new_v4().to_string(),
            session_id: session.id.clone(),
            started_at: session.started_at + 1,
            title: Some("History turn".into()),
            objective: None,
        };
        let header = Record::Session {
            session_id: session.id.clone(),
            started_at: session.started_at,
            title: None,
            context: None,
        };
        let path = file(&directory, &session.id).unwrap();
        append(&path, &Record::Turn { turn: turn.clone() }, Some(&header)).unwrap();
        let mut checkpoint = checkpoint(&session, 1, turn.started_at + 1, "export event");
        checkpoint.turn_id = Some(turn.turn_id.clone());
        checkpoint.checkpoint_id = "activity-export-handoff".into();
        append(
            &path,
            &handoff_record(checkpoint, "activity-export-event", 1),
            Some(&header),
        )
        .unwrap();

        let exported = history_export(&config, &repository).unwrap();
        assert_eq!(exported.len(), 1);
        assert_eq!(exported[0].session_id, session.id);
        assert_eq!(exported[0].source_sha256.len(), 64);
        assert_eq!(exported[0].turns.len(), 1);
        assert_eq!(exported[0].turns[0].turn_id, turn.turn_id);
        assert!(exported[0].events.iter().any(|event| {
            event["event_id"] == "handoff:activity-export-handoff"
                && event["turn_id"] == turn.turn_id
        }));
        let _ = fs::remove_dir_all(root_dir);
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
    fn flat_history_projection_is_chronological_deduplicated_and_keeps_null_turns() {
        let session = Session::new();
        let mut tool_span = span(&session, "shell", 3);
        tool_span.started_at = 30;
        tool_span.ended_at = Some(31);
        tool_span.status = Status::Success;

        let operation = Operation {
            operation_ref: format!("call:{}:{}", session.id, Uuid::new_v4()),
            session_id: session.id.clone(),
            turn_id: None,
            tool: "manage_execution".into(),
            started_at: 19,
            updated_at: 20,
            status: Status::Success,
            result: None,
        };
        let semantic = checkpoint(&session, 1, 10, "semantic handoff");

        let (_, checkpoints, _, _, operations, _, events) = project_history_page(
            vec![
                Record::Span {
                    event_id: "span-newest".into(),
                    event_sequence: 3,
                    span: tool_span.clone(),
                },
                Record::Span {
                    event_id: "span-duplicate".into(),
                    event_sequence: 2,
                    span: tool_span,
                },
                Record::Operation {
                    event_id: Some("operation-newest".into()),
                    event_sequence: Some(2),
                    operation: operation.clone(),
                },
                Record::Operation {
                    event_id: Some("operation-duplicate".into()),
                    event_sequence: Some(1),
                    operation,
                },
                handoff_record(semantic, "activity-event", 1),
            ],
            &session.id,
            None,
        );

        assert_eq!(checkpoints.len(), 1);
        assert_eq!(operations.len(), 1);
        assert_eq!(events.len(), 3);
        assert_eq!(
            events
                .iter()
                .map(|event| event["timestamp"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            vec![10, 20, 30]
        );
        assert_eq!(events[0]["turn_id"], Value::Null);
        assert_eq!(
            events
                .iter()
                .map(|event| event["event_id"].as_str().unwrap())
                .collect::<HashSet<_>>()
                .len(),
            events.len()
        );
        assert!(
            events
                .iter()
                .any(|event| event["event_id"].as_str().unwrap().starts_with("span:"))
        );
        assert!(events.iter().any(|event| {
            event["event_id"]
                .as_str()
                .unwrap()
                .starts_with("operation:")
        }));
        assert!(
            events
                .iter()
                .any(|event| { event["event_id"].as_str().unwrap().starts_with("handoff:") })
        );
    }

    #[test]
    fn flat_history_turn_filter_returns_only_requested_turn() {
        let session = Session::new();
        let requested = Uuid::new_v4().to_string();
        let other = Uuid::new_v4().to_string();

        let mut requested_checkpoint = checkpoint(&session, 1, 10, "requested");
        requested_checkpoint.turn_id = Some(requested.clone());
        let mut other_checkpoint = checkpoint(&session, 2, 20, "other");
        other_checkpoint.turn_id = Some(other);
        let unscoped_checkpoint = checkpoint(&session, 3, 30, "unscoped");

        let (_, _, _, _, _, turns, events) = project_history_page(
            vec![
                Record::Turn {
                    turn: Turn {
                        turn_id: requested.clone(),
                        session_id: session.id.clone(),
                        started_at: 1,
                        title: Some("Requested turn".into()),
                        objective: None,
                    },
                },
                handoff_record(requested_checkpoint, "requested-event", 1),
                handoff_record(other_checkpoint, "other-event", 2),
                handoff_record(unscoped_checkpoint, "unscoped-event", 3),
            ],
            &session.id,
            Some(&requested),
        );

        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["turn_id"], requested);
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].turn_id, events[0]["turn_id"].as_str().unwrap());
    }

    #[test]
    fn flat_history_resolves_turn_metadata_outside_current_page() {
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

        let turn_id = Uuid::new_v4().to_string();
        append(
            &path,
            &Record::Turn {
                turn: Turn {
                    turn_id: turn_id.clone(),
                    session_id: session.id.clone(),
                    started_at: 5,
                    title: Some("Earlier page turn".into()),
                    objective: Some("Preserve metadata across pages".into()),
                },
            },
            None,
        )
        .unwrap();

        for sequence in 1..=4 {
            let mut value = checkpoint(
                &session,
                sequence,
                100 + sequence,
                &format!("event {sequence}"),
            );
            value.turn_id = Some(turn_id.clone());
            append(
                &path,
                &handoff_record(value, Uuid::new_v4().to_string(), sequence),
                None,
            )
            .unwrap();
        }

        let (records, _) = journal_page(&path, None, 2).unwrap();
        assert!(
            !records
                .iter()
                .any(|record| matches!(record, Record::Turn { .. }))
        );
        let (_, _, _, _, _, page_turns, events) = project_history_page(records, &session.id, None);
        assert!(page_turns.is_empty());
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|event| event["turn_id"] == turn_id));

        let metadata =
            resolve_turn_metadata(&path, &session.id, page_turns, &events, None).unwrap();
        assert_eq!(metadata.len(), 1);
        assert_eq!(metadata[0].turn_id, turn_id);
        assert_eq!(metadata[0].title.as_deref(), Some("Earlier page turn"));

        let snapshot = snapshot_page(
            &config,
            &repository,
            &LeaseMap::default(),
            Some(&session.id),
            Some(&turn_id),
            None,
            None,
            SESSION_PAGE_DEFAULT,
            2,
        )
        .unwrap();
        let projected = snapshot["events"].as_array().unwrap();
        assert_eq!(projected.len(), 2);
        assert!(projected.iter().all(|event| event["turn_id"] == turn_id));
        assert_eq!(snapshot["metadata"]["turns"][0]["turn_id"], turn_id);

        fs::remove_dir_all(config).unwrap();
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
        let path = write_handoff_journal(&directory, &session, "committed");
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
        let path = write_handoff_journal(&directory, &session, "before nul tail");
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
        let path = write_handoff_journal(&directory, &session, "before interrupted end");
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
        let damaged_path = write_handoff_journal(&directory, &damaged, "damaged session");
        write_handoff_journal(&directory, &healthy, "healthy session");
        append_raw(&damaged_path, b"{\"kind\":");

        let (index, _, summary) = ensure_continuity_navigation(&directory).unwrap();
        let (entries, _) = checkpoint_index_page(&index, None, 10, None).unwrap();
        let ids = entries
            .iter()
            .map(|entry| entry.session_id.as_str())
            .collect::<HashSet<_>>();
        assert_eq!(summary.checkpoint_total, 2);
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
        write_handoff_journal(&directory, &healthy, "healthy session");

        let abandoned = Session::new();
        let abandoned_path = file(&directory, &abandoned.id).unwrap();
        fs::write(&abandoned_path, b"{\"kind\":\"session\"").unwrap();
        #[cfg(unix)]
        fs::set_permissions(&abandoned_path, fs::Permissions::from_mode(0o600)).unwrap();

        let (index, _, summary) = ensure_continuity_navigation(&directory).unwrap();
        let (entries, _) = checkpoint_index_page(&index, None, 10, None).unwrap();
        assert_eq!(summary.checkpoint_total, 1);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].session_id, healthy.id);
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
        let path = write_handoff_journal(&directory, &session, "before corruption");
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
        assert!(ensure_continuity_navigation(&directory).is_err());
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
        let path_a = write_handoff_journal(&directory_a, &session_a, "workspace a");
        let path_b = write_handoff_journal(&directory_b, &session_b, "workspace b");
        let untouched_b = fs::read(&path_b).unwrap();
        append_raw(&path_a, b"{\"kind\":");

        let (_, _, summary_a) = ensure_continuity_navigation(&directory_a).unwrap();
        assert_eq!(summary_a.checkpoint_total, 1);
        assert_eq!(fs::read(&path_b).unwrap(), untouched_b);
        assert!(quarantine_paths(&directory_b, &session_b.id).is_empty());
        let (_, _, summary_b) = ensure_continuity_navigation(&directory_b).unwrap();
        assert_eq!(summary_b.checkpoint_total, 1);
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
                    turn_id: None,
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
    fn resumable_host_session_restores_sequence_and_checkpoint_state() {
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
                title: Some("Persisted chat".into()),
                context: Some(json!({"client":{"host_session_hash":"known-host"}})),
            },
            None,
        )
        .unwrap();
        let persisted_turn = Uuid::new_v4().to_string();
        append(
            &path,
            &Record::Turn {
                turn: Turn {
                    turn_id: persisted_turn.clone(),
                    session_id: session.id.clone(),
                    started_at: 99,
                    title: Some("Persisted turn".into()),
                    objective: Some("Persisted objective".into()),
                },
            },
            None,
        )
        .unwrap();
        append(
            &path,
            &handoff_record(
                checkpoint(&session, 7, 100, "Persisted milestone"),
                Uuid::new_v4().to_string(),
                7,
            ),
            None,
        )
        .unwrap();

        let restored = resumable_host_session(&config, &repository, "known-host")
            .unwrap()
            .expect("same host must restore its unended Work Session");
        assert_eq!(restored.id, session.id);
        let state = restored.state();
        assert_eq!(state.sequence, 7);
        assert_eq!(state.authored_semantic, 1);
        assert_eq!(
            state.current_objective.as_deref(),
            Some("Persisted objective")
        );
        assert_eq!(
            state.current_turn_id.as_deref(),
            Some(persisted_turn.as_str())
        );
        drop(state);

        fs::remove_dir_all(config).unwrap();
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
                &handoff_record(item, Uuid::new_v4().to_string(), sequence),
                Some(&header),
            )
            .unwrap();
        }
        let (_, _, summary) = ensure_continuity_navigation(&directory).unwrap();

        let material = ContinuityMaterial {
            history_revision: "history".into(),
            checkpoint_state: "stale",
            checkpoint_preview: Vec::new(),
            checkpoint_total: 6,
            operations: Vec::new(),
            unresolved_operation_total: 0,
            checkpoint_generation: summary.generation.clone(),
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
            &handoff_record(appended.clone(), Uuid::new_v4().to_string(), 7),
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
    fn standalone_handoff_replays_without_execution_span() {
        let root = fixture();
        let session = Session::new();
        let path = file(&root, &session.id).unwrap();
        append(
            &path,
            &handoff_record(
                Checkpoint {
                    checkpoint_id: Uuid::new_v4().to_string(),
                    session_id: session.id.clone(),
                    turn_id: None,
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
                Uuid::new_v4().to_string(),
                1,
            ),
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
        let input:InvokeInput=serde_json::from_value(json!({"turn_id":"00000000-0000-4000-8000-000000000000","lease":"secret bearer lease","tool":"manage_execution","next_action":"Check redaction.","handoff_delta":{"goal":"Exercise activity redaction fixture.","current_state":"Redaction projection is active.","completed":[],"next_actions":[],"blockers":[],"verification":[],"changed_areas":[],"relevant_artifacts":[]},"arguments":{
            "action":"run","command":"PASSWORD_SECRET", "Authorization":"BEARER_SECRET", "access_token":"ACCESS_SECRET", "refresh_token":"REFRESH_SECRET",
            "api_key":"API_SECRET","password":"PASSWORD_SECRET","cookie":"COOKIE_SECRET","session_secret":"SESSION_SECRET","code":"OAUTH_SECRET","credentials":"CREDENTIAL_SECRET"}})).unwrap();
        assert_eq!(action(&input), Some("run".into()));
        let value = projected_span(
            &session,
            Path::new("/fixture/repo"),
            "fixture",
            "secret bearer lease",
            None,
            None,
            "linked-redaction-event",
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
    fn purge_range_removes_only_matching_history_and_private_payloads() {
        let config = fixture();
        let repository = config.join("repository");
        register_repository(&config, &repository);
        private_directory(&config.join("activity")).unwrap();
        let directory = root(&config, &repository).unwrap();
        private_directory(&directory).unwrap();

        let old = Session::new();
        let recent = Session::new();
        let old_path = file(&directory, &old.id).unwrap();
        let recent_path = file(&directory, &recent.id).unwrap();
        append(
            &old_path,
            &Record::Session {
                session_id: old.id.clone(),
                started_at: 100,
                title: Some("old".into()),
                context: None,
            },
            None,
        )
        .unwrap();
        append(
            &recent_path,
            &Record::Session {
                session_id: recent.id.clone(),
                started_at: 200,
                title: Some("recent".into()),
                context: None,
            },
            None,
        )
        .unwrap();
        let payload = transport::store_value(
            &config,
            &repository,
            &old.id,
            &json!({"proof":"old-private-payload"}),
        )
        .unwrap();
        let digest = payload.sha256.clone().unwrap();
        assert!(
            transport::payload(&config, &repository, &old.id, &digest).is_ok(),
            "fixture payload must exist before purge"
        );

        let leases = LeaseMap::default();
        assert_eq!(purge(&config, &repository, &leases, 0, 150).unwrap(), 1);
        assert!(!old_path.exists());
        assert!(recent_path.exists());
        assert!(
            transport::payload(&config, &repository, &old.id, &digest).is_err(),
            "purge must remove private Activity payloads with the journal"
        );
        assert_eq!(purge(&config, &repository, &leases, 150, 250).unwrap(), 1);
        assert!(!recent_path.exists());

        fs::remove_dir_all(config).unwrap();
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
        let change = after.unwrap();
        assert!(change["revision"].as_str().is_some());
        assert!(change.get("spans").is_none());
        assert!(change.get("sessions").is_none());
        assert!(change.get("operations").is_none());
        let page = snapshot(&config, &repository, &leases, None).unwrap();
        assert_eq!(page["spans"].as_array().unwrap().len(), 1);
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
                    turn_id: Some("turn-a".into()),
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
        assert_eq!(reconciled.turn_id.as_deref(), Some("turn-a"));

        let persisted = operation(&config, &repository, &operation_ref)
            .unwrap()
            .unwrap();
        assert_eq!(persisted.status, Status::Unknown);
        assert_eq!(persisted.started_at, 10);
        assert_eq!(persisted.turn_id.as_deref(), Some("turn-a"));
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
            json!({"lease":"x","tool":"manage_execution","turn_id":"00000000-0000-4000-8000-000000000000","next_action":"Check activity action filtering.","handoff_delta":{"goal":"Exercise activity action allowlist fixture.","current_state":"Action filtering is active.","completed":[],"next_actions":[],"blockers":[],"verification":[],"changed_areas":[],"relevant_artifacts":[]},"arguments":{"action":"secret"}}),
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
            "lease": "fixture", "tool": "fixture", "turn_id":"00000000-0000-4000-8000-000000000000",
            "next_action":"Check isolation.", "handoff_delta": {"goal":"Exercise request-id isolation fixture.","current_state":"Concurrent request correlation is active.","completed":[],"next_actions":[],"blockers":[],"verification":[],"changed_areas":[],"relevant_artifacts":[]},
            "arguments": {}
        }))
        .unwrap();
        let project = || {
            projected_span(
                &session,
                Path::new("/fixture"),
                "fixture",
                "fixture",
                None,
                None,
                "linked-request-event",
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
        let input:InvokeInput=serde_json::from_value(json!({"turn_id":"00000000-0000-4000-8000-000000000000","lease":"bearer","tool":"SECRET_UNKNOWN_TOOL","next_action":"Check unknown-tool redaction.","handoff_delta":{"goal":"Exercise unknown-tool redaction fixture.","current_state":"Unknown-tool projection is active.","completed":[],"next_actions":[],"blockers":[],"verification":[],"changed_areas":[],"relevant_artifacts":[]},"arguments":{"action":"SECRET_ACTION"}})).unwrap();
        let span = projected_span(
            &session,
            Path::new("/fixture"),
            "fixture",
            "bearer",
            Some(task.clone()),
            None,
            "linked-unknown-event",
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
