use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};
use rmcp::model::{DetailedTask, Task, TaskPayload, TaskStatus};
use serde::{Deserialize, Serialize};
use serde_json::json;

const VERSION: u32 = 1;
const STATE_PREFIX: &str = "state-";
const STATE_SUFFIX: &str = ".json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct BridgeRecord {
    version: u32,
    pub bridge_id: String,
    pub provider: String,
    pub downstream_task_id: String,
    owner_pid: u32,
    #[serde(default)]
    owner_instance: String,
    revision: u64,
    pub task: DetailedTask,
    pub awareness_pending: bool,
}

fn process_instance_id() -> &'static str {
    static PROCESS_INSTANCE_ID: OnceLock<String> = OnceLock::new();
    PROCESS_INSTANCE_ID
        .get_or_init(|| uuid::Uuid::new_v4().to_string())
        .as_str()
}

fn timestamp() -> String {
    let millis = crate::activity::now();
    i64::try_from(millis)
        .ok()
        .and_then(chrono::DateTime::<chrono::Utc>::from_timestamp_millis)
        .map(|value| value.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_else(|| "1970-01-01T00:00:00.000Z".to_string())
}

fn valid_bridge_id(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .map(|id| id.to_string() == value)
        .unwrap_or(false)
}

fn root(config_dir: &Path, repository: &Path) -> Result<PathBuf> {
    Ok(config_dir
        .join("task-bridge")
        .join(crate::workspace::id_for_root(config_dir, repository)?))
}

fn record_dir(config_dir: &Path, repository: &Path, bridge_id: &str) -> Result<PathBuf> {
    if !valid_bridge_id(bridge_id) {
        bail!("task bridge id is invalid");
    }
    Ok(root(config_dir, repository)?.join(bridge_id))
}

fn ensure_private_directory(path: &Path) -> Result<()> {
    if path.exists() {
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            bail!("task bridge state path is not a real directory");
        }
    } else {
        fs::create_dir_all(path)?;
    }
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn state_path(directory: &Path, revision: u64) -> PathBuf {
    directory.join(format!("{STATE_PREFIX}{revision:020}{STATE_SUFFIX}"))
}

fn write_new_state(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .context("task bridge state target has no parent")?;
    ensure_private_directory(parent)?;
    if path.exists() {
        bail!("task bridge state revision already exists");
    }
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
    drop(file);
    fs::rename(&temporary, path)?;
    #[cfg(unix)]
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

fn revision_from_name(name: &str) -> Option<u64> {
    let raw = name
        .strip_prefix(STATE_PREFIX)?
        .strip_suffix(STATE_SUFFIX)?;
    (raw.len() == 20 && raw.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| raw.parse::<u64>().ok())
        .flatten()
}

fn write_record(config_dir: &Path, repository: &Path, record: &BridgeRecord) -> Result<()> {
    let directory = record_dir(config_dir, repository, &record.bridge_id)?;
    ensure_private_directory(&directory)?;
    write_new_state(
        &state_path(&directory, record.revision),
        &serde_json::to_vec(record).context("cannot encode task bridge state")?,
    )?;

    let mut revisions = fs::read_dir(&directory)?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            revision_from_name(name).map(|revision| (revision, entry.path()))
        })
        .collect::<Vec<_>>();
    revisions.sort_by_key(|(revision, _)| *revision);
    if revisions.len() > 2 {
        let remove_count = revisions.len() - 2;
        for (_, path) in revisions.into_iter().take(remove_count) {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}

fn read_record_from(directory: &Path) -> Result<Option<BridgeRecord>> {
    if !directory.is_dir() {
        return Ok(None);
    }
    let latest = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            revision_from_name(name).map(|revision| (revision, entry.path()))
        })
        .max_by_key(|(revision, _)| *revision);
    let Some((revision, path)) = latest else {
        return Ok(None);
    };
    let record: BridgeRecord =
        serde_json::from_slice(&fs::read(path)?).context("task bridge state is invalid")?;
    if record.version != VERSION
        || !valid_bridge_id(&record.bridge_id)
        || record.revision != revision
    {
        bail!("task bridge state has an unsupported identity, version, or revision");
    }
    Ok(Some(record))
}

pub(crate) fn create(
    config_dir: &Path,
    repository: &Path,
    provider: &str,
    downstream_task: &Task,
) -> Result<BridgeRecord> {
    let bridge_id = uuid::Uuid::new_v4().to_string();
    let mut task = downstream_task.clone();
    task.task_id = downstream_task.task_id.clone();
    let record = BridgeRecord {
        version: VERSION,
        bridge_id,
        provider: provider.to_string(),
        downstream_task_id: downstream_task.task_id.clone(),
        owner_pid: std::process::id(),
        owner_instance: process_instance_id().to_string(),
        revision: 0,
        task: DetailedTask::new(task, TaskPayload::Working),
        awareness_pending: false,
    };
    write_record(config_dir, repository, &record)?;
    Ok(record)
}

pub(crate) fn get(
    config_dir: &Path,
    repository: &Path,
    bridge_id: &str,
) -> Result<Option<BridgeRecord>> {
    let directory = record_dir(config_dir, repository, bridge_id)?;
    read_record_from(&directory)
}

pub(crate) fn update(
    config_dir: &Path,
    repository: &Path,
    bridge_id: &str,
    mut task: DetailedTask,
) -> Result<BridgeRecord> {
    let mut record =
        get(config_dir, repository, bridge_id)?.context("task bridge state is missing")?;
    if task.task.task_id != record.downstream_task_id {
        bail!("downstream task identity changed while bridged");
    }
    if task == record.task {
        return Ok(record);
    }
    record.revision = record.revision.saturating_add(1);
    record.owner_pid = std::process::id();
    record.owner_instance = process_instance_id().to_string();
    task.task.last_updated_at = timestamp();
    record.awareness_pending =
        task.status().is_terminal() || task.status() == TaskStatus::InputRequired;
    record.task = task;
    write_record(config_dir, repository, &record)?;
    Ok(record)
}

pub(crate) fn fail(
    config_dir: &Path,
    repository: &Path,
    bridge_id: &str,
    message: impl Into<String>,
) -> Result<BridgeRecord> {
    let record = get(config_dir, repository, bridge_id)?.context("task bridge state is missing")?;
    let mut task = record.task.task.clone();
    task.last_updated_at = timestamp();
    task.status_message =
        Some("Developer lost the downstream task lifecycle; the work was not replayed.".into());
    let message = message.into();
    update(
        config_dir,
        repository,
        bridge_id,
        DetailedTask::new(
            task,
            TaskPayload::Failed {
                error: json!({"code": -32603, "message": message})
                    .as_object()
                    .expect("task bridge error is an object")
                    .clone(),
            },
        ),
    )
}

pub(crate) fn mark_delivered(config_dir: &Path, repository: &Path, bridge_id: &str) -> Result<()> {
    let Some(mut record) = get(config_dir, repository, bridge_id)? else {
        return Ok(());
    };
    if record.awareness_pending {
        record.awareness_pending = false;
        record.revision = record.revision.saturating_add(1);
        write_record(config_dir, repository, &record)?;
    }
    Ok(())
}

pub(crate) fn pending_awareness(config_dir: &Path, repository: &Path) -> Result<Vec<BridgeRecord>> {
    let directory = root(config_dir, repository)?;
    if !directory.exists() {
        return Ok(Vec::new());
    }
    ensure_private_directory(&directory)?;
    let mut records = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(record) = read_record_from(&entry.path())?
            && record.awareness_pending
        {
            records.push(record);
        }
    }
    records.sort_by(|left, right| {
        right
            .task
            .task
            .last_updated_at
            .cmp(&left.task.task.last_updated_at)
    });
    Ok(records)
}

pub(crate) fn reconcile_stale(config_dir: &Path, repository: &Path) -> Result<()> {
    let directory = root(config_dir, repository)?;
    if !directory.exists() {
        return Ok(());
    }
    ensure_private_directory(&directory)?;
    let current_pid = std::process::id();
    let current_instance = process_instance_id();
    let mut stale = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(record) = read_record_from(&entry.path())?
            && (record.owner_pid != current_pid || record.owner_instance != current_instance)
            && !record.task.status().is_terminal()
        {
            stale.push(record.bridge_id);
        }
    }
    for bridge_id in stale {
        let _ = fail(
            config_dir,
            repository,
            &bridge_id,
            "Downstream MCP task was interrupted by Runner restart; it was not replayed",
        )?;
    }
    Ok(())
}

pub(crate) fn outer_task(record: &BridgeRecord, runner_slug: &str) -> DetailedTask {
    let mut detailed = record.task.clone();
    detailed.task.task_id = format!("runner:{runner_slug}:bridge:{}", record.bridge_id);
    detailed
}

pub(crate) fn operation_ref(record: &BridgeRecord) -> String {
    format!("bridge:{}", record.bridge_id)
}

pub(crate) fn bridge_id(operation_ref: &str) -> Option<&str> {
    operation_ref
        .strip_prefix("bridge:")
        .filter(|value| valid_bridge_id(value))
}

pub(crate) async fn wait_change(
    config_dir: &Path,
    repository: &Path,
    bridge_id: &str,
) -> Result<()> {
    let before = get(config_dir, repository, bridge_id)?
        .context("task bridge state is missing")?
        .revision;
    let directory = record_dir(config_dir, repository, bridge_id)?;
    let events = crate::host_job::DirectoryEvents::new(&directory)?;
    if get(config_dir, repository, bridge_id)?.is_some_and(|record| record.revision != before) {
        return Ok(());
    }
    events.changed().await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, PathBuf) {
        let config =
            std::env::temp_dir().join(format!("developer-task-bridge-{}", uuid::Uuid::new_v4()));
        let repository = config.join("repository");
        fs::create_dir_all(&repository).unwrap();
        let mut runtime = crate::core::runtime_config::RuntimeConfig::default();
        runtime.projects.insert(
            "fixture".into(),
            crate::core::runtime_config::ProjectConfig {
                repository: repository.to_string_lossy().into_owned(),
                visible: true,
                workspace_id: None,
                instructions: String::new(),
                execution_target: None,
            },
        );
        runtime.save(&config).unwrap();
        (config, fs::canonicalize(repository).unwrap())
    }

    #[test]
    fn terminal_awareness_is_durable_until_acknowledged() {
        let (config, repository) = fixture();
        let task = Task::new(
            "downstream-1",
            TaskStatus::Working,
            timestamp(),
            timestamp(),
        );
        let record = create(&config, &repository, "fixture", &task).unwrap();
        let completed = DetailedTask::new(
            task,
            TaskPayload::Completed {
                result: json!({"resultType":"complete","isError":false})
                    .as_object()
                    .unwrap()
                    .clone(),
            },
        );
        update(&config, &repository, &record.bridge_id, completed).unwrap();
        assert_eq!(pending_awareness(&config, &repository).unwrap().len(), 1);
        mark_delivered(&config, &repository, &record.bridge_id).unwrap();
        assert!(pending_awareness(&config, &repository).unwrap().is_empty());
        fs::remove_dir_all(config).unwrap();
    }
}
