//! Windows Desktop bootstrap: materialize one explicit instance and the startup resource registry.
//!
//! This is provisioning code, not runtime discovery. The installer supplies exact absolute roots.
//! Developer.exe and the internal Runner subsequently read only the persisted config/startup authority.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const MOVEFILE_REPLACE_EXISTING: u32 = 0x0000_0001;
const MOVEFILE_WRITE_THROUGH: u32 = 0x0000_0008;

#[link(name = "Kernel32")]
unsafe extern "system" {
    fn MoveFileExW(existing_file_name: *const u16, new_file_name: *const u16, flags: u32) -> i32;
}

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const STARTUP_SCHEMA: u32 = 1;
const STATE_VERSION: u32 = 2;
const STARTUP_FILE: &str = "startup.json";

const ACTIVITY_DERIVED_FILES: [&str; 4] = [
    ".checkpoints-v2",
    ".operations-v2",
    ".continuity-summary-v2.json",
    ".sessions-v1",
];

fn required_string(
    object: &serde_json::Map<String, Value>,
    field: &str,
    label: &str,
) -> Result<String> {
    object
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .with_context(|| format!("{label} is missing valid {field}"))
}

fn required_u64(object: &serde_json::Map<String, Value>, field: &str, label: &str) -> Result<u64> {
    object
        .get(field)
        .and_then(Value::as_u64)
        .with_context(|| format!("{label} is missing valid {field}"))
}

fn migrate_legacy_checkpoint_record(record: Value) -> Result<(Value, bool)> {
    if record.get("kind").and_then(Value::as_str) != Some("checkpoint") {
        return Ok((record, false));
    }

    let root = record
        .as_object()
        .context("legacy Activity record must be a JSON object")?;
    let event_id = required_string(root, "event_id", "legacy Activity checkpoint record")?;
    let event_sequence = required_u64(root, "event_sequence", "legacy Activity checkpoint record")?;
    let checkpoint = root
        .get("checkpoint")
        .and_then(Value::as_object)
        .context("legacy Activity checkpoint record is missing checkpoint")?;

    let checkpoint_id = required_string(checkpoint, "checkpoint_id", "legacy Activity checkpoint")?;
    uuid::Uuid::parse_str(&checkpoint_id)
        .context("legacy Activity checkpoint_id must be a UUID")?;
    let session_id = required_string(checkpoint, "session_id", "legacy Activity checkpoint")?;
    let sequence = required_u64(checkpoint, "sequence", "legacy Activity checkpoint")?;
    if event_sequence != sequence {
        bail!("legacy Activity checkpoint event_sequence does not match sequence");
    }
    if checkpoint
        .get("covers_through")
        .filter(|value| !value.is_null())
        .is_some_and(|covers_through| covers_through.as_u64() != Some(sequence))
    {
        bail!("legacy Activity checkpoint covers_through does not match sequence");
    }

    let repository = required_string(checkpoint, "repository", "legacy Activity checkpoint")?;
    let runner = required_string(checkpoint, "runner", "legacy Activity checkpoint")?;
    let lease = required_string(checkpoint, "lease", "legacy Activity checkpoint")?;
    let text = required_string(checkpoint, "text", "legacy Activity checkpoint")?;
    let created_at = required_u64(checkpoint, "created_at", "legacy Activity checkpoint")?;
    let journal_kind = checkpoint
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("milestone");
    if !matches!(
        journal_kind,
        "continuation"
            | "finding"
            | "decision"
            | "milestone"
            | "verification"
            | "blocker"
            | "handoff"
    ) {
        bail!("legacy Activity checkpoint has unsupported kind");
    }

    let mut handoff = serde_json::Map::new();
    handoff.insert(
        "handoff_id".to_string(),
        Value::String(checkpoint_id.clone()),
    );
    handoff.insert("session_id".to_string(), Value::String(session_id));
    handoff.insert("sequence".to_string(), Value::from(sequence));
    handoff.insert("repository".to_string(), Value::String(repository));
    handoff.insert("runner".to_string(), Value::String(runner));
    handoff.insert("lease".to_string(), Value::String(lease));
    handoff.insert("linked_event_id".to_string(), Value::String(event_id));
    handoff.insert("tool".to_string(), Value::String("activity".to_string()));
    handoff.insert("kind".to_string(), Value::String(journal_kind.to_string()));
    handoff.insert("text".to_string(), Value::String(text));
    handoff.insert("created_at".to_string(), Value::from(created_at));

    for field in ["turn_id", "task_id"] {
        if let Some(value) = checkpoint.get(field).filter(|value| !value.is_null()) {
            if !value.is_string() {
                bail!("legacy Activity checkpoint has invalid {field}");
            }
            handoff.insert(field.to_string(), value.clone());
        }
    }
    if let Some(value) = checkpoint
        .get("source_revisions")
        .filter(|value| !value.is_null())
    {
        handoff.insert("source_revisions".to_string(), value.clone());
    }
    if journal_kind == "finding" {
        handoff.insert(
            "finding_state".to_string(),
            Value::String("active".to_string()),
        );
    }

    Ok((
        json!({
            "kind": "handoff",
            "event_id": format!("handoff:{checkpoint_id}"),
            "event_sequence": event_sequence,
            "handoff": Value::Object(handoff),
        }),
        true,
    ))
}

fn invalidate_activity_navigation(directory: &Path) -> Result<()> {
    for name in ACTIVITY_DERIVED_FILES {
        let path = directory.join(name);
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| format!("cannot remove {}", path.display()));
            }
        }
    }
    let unresolved = directory.join(".unresolved-operations-v2");
    match fs::remove_dir_all(&unresolved) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(error).with_context(|| format!("cannot remove {}", unresolved.display()));
        }
    }
    Ok(())
}

fn migrate_legacy_activity(config_dir: &Path) -> Result<usize> {
    let activity_root = config_dir.join("activity");
    if !activity_root.is_dir() {
        return Ok(0);
    }

    let mut migrated_total = 0usize;
    for entry in fs::read_dir(&activity_root)
        .with_context(|| format!("cannot read {}", activity_root.display()))?
    {
        let directory = entry?.path();
        if !directory.is_dir() {
            continue;
        }

        let mut directory_changed = false;
        for entry in fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?
        {
            let path = entry?.path();
            if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("jsonl")
            {
                continue;
            }

            let bytes =
                fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
            let text = std::str::from_utf8(&bytes)
                .with_context(|| format!("{} is not UTF-8", path.display()))?;
            let mut output = String::with_capacity(text.len());
            let mut file_changed = false;
            let mut file_migrated = 0usize;

            for line in text.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                let record: Value = serde_json::from_str(line).with_context(|| {
                    format!("{} contains invalid Activity JSON", path.display())
                })?;
                let (record, changed) = migrate_legacy_checkpoint_record(record)?;
                if changed {
                    output.push_str(&serde_json::to_string(&record)?);
                    file_changed = true;
                    file_migrated += 1;
                } else {
                    output.push_str(line);
                }
                output.push('\n');
            }

            if !file_changed {
                continue;
            }

            let temporary = directory.join(format!(
                ".{}.{}.migrating",
                path.file_name()
                    .and_then(|value| value.to_str())
                    .context("Activity journal filename is not UTF-8")?,
                uuid::Uuid::new_v4()
            ));
            fs::write(&temporary, output.as_bytes())
                .with_context(|| format!("cannot write {}", temporary.display()))?;

            let validated = fs::read_to_string(&temporary)
                .with_context(|| format!("cannot read {}", temporary.display()))?;
            for line in validated.lines().filter(|line| !line.trim().is_empty()) {
                let record: Value = serde_json::from_str(line).with_context(|| {
                    format!(
                        "{} contains invalid migrated Activity JSON",
                        temporary.display()
                    )
                })?;
                if record.get("kind").and_then(Value::as_str) == Some("checkpoint") {
                    bail!("migrated Activity journal still contains legacy checkpoint records");
                }
            }

            fs::rename(&temporary, &path).with_context(|| {
                format!(
                    "cannot atomically activate migrated Activity journal {}",
                    path.display()
                )
            })?;
            migrated_total += file_migrated;
            directory_changed = true;
        }

        if directory_changed {
            invalidate_activity_navigation(&directory)?;
        }
    }

    Ok(migrated_total)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RelocationRoots {
    pub(crate) jobs: Option<PathBuf>,
    pub(crate) temp: Option<PathBuf>,
    pub(crate) workspaces: Option<PathBuf>,
    pub(crate) browser_profile: Option<PathBuf>,
    pub(crate) webview_profile: Option<PathBuf>,
}
#[derive(Debug, Deserialize)]
struct Channel {
    preferred_port: u16,
}

#[derive(Debug, Serialize)]
struct StartupRegistry {
    schema: u32,
    release: String,
    resources: BTreeMap<String, StartupResource>,
}

#[derive(Debug, Serialize)]
struct StartupResource {
    management: &'static str,
    kind: &'static str,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
}

fn require_absolute(path: &Path, label: &str) -> Result<PathBuf> {
    if !path.is_absolute() {
        bail!("{label} must be an absolute path");
    }
    Ok(path.to_path_buf())
}

fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("atomic state target has no parent")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".{}-{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("developer-state"),
        uuid::Uuid::new_v4().simple()
    ));
    fs::write(&temporary, bytes)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    let source = wide(temporary.as_os_str());
    let destination = wide(path.as_os_str());
    if unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        let error = io::Error::last_os_error();
        let _ = fs::remove_file(&temporary);
        return Err(error).with_context(|| format!("cannot atomically replace {}", path.display()));
    }
    Ok(())
}

fn file_resource(path: PathBuf, release: &str) -> Result<StartupResource> {
    if !path.is_file() {
        bail!("Developer startup resource is missing: {}", path.display());
    }
    let bytes = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    Ok(StartupResource {
        management: "developer",
        kind: "file",
        path: path.to_string_lossy().into_owned(),
        version: Some(release.to_string()),
        sha256: Some(crate::embedded::hex(Sha256::digest(&bytes).as_slice())),
    })
}

fn directory_resource(path: PathBuf, release: Option<&str>) -> Result<StartupResource> {
    if !path.is_dir() {
        bail!("Developer startup directory is missing: {}", path.display());
    }
    Ok(StartupResource {
        management: "developer",
        kind: "directory",
        path: path.to_string_lossy().into_owned(),
        version: release.map(str::to_owned),
        sha256: None,
    })
}

fn state_directory_resource(path: PathBuf) -> Result<StartupResource> {
    fs::create_dir_all(&path).with_context(|| format!("cannot create {}", path.display()))?;
    Ok(StartupResource {
        management: "developer",
        kind: "state-directory",
        path: path.to_string_lossy().into_owned(),
        version: None,
        sha256: None,
    })
}

fn choose_listener(preferred: u16) -> Result<String> {
    if preferred == 0 {
        bail!("Developer release channel listener port is invalid");
    }
    if TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, preferred))).is_ok() {
        return Ok(format!("127.0.0.1:{preferred}"));
    }
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .context("cannot allocate a loopback listener for the local Developer instance")?;
    let port = listener.local_addr()?.port();
    Ok(format!("127.0.0.1:{port}"))
}

fn valid_loopback_listener(value: &str) -> bool {
    value.parse::<SocketAddr>().is_ok_and(
        |address| matches!(address, SocketAddr::V4(v4) if *v4.ip() == Ipv4Addr::LOCALHOST && v4.port() != 0),
    )
}

fn current_lease_owner() -> Result<String> {
    let value = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .context("Windows user identity is unavailable for Developer lease ownership")?;
    let value = value.trim();
    if !crate::plan::valid_lease_owner(value) {
        bail!(
            "Windows user name cannot be used as the exact Developer Machine/Runner identity: supported names are 1-64 ASCII characters, must start/end alphanumeric, and may contain only letters, digits, '.', '_' or '-'; Developer will not normalize, alias, hash or suffix the OS username"
        );
    }
    Ok(value.to_string())
}

fn read_channel(install_root: &Path) -> Result<Channel> {
    let channel_path = install_root.join("channel.json");
    let channel: Channel = serde_json::from_slice(
        &fs::read(&channel_path)
            .with_context(|| format!("cannot read {}", channel_path.display()))?,
    )
    .with_context(|| format!("{} is invalid", channel_path.display()))?;
    if channel.preferred_port == 0 {
        bail!("Developer release channel bootstrap listener is invalid");
    }
    Ok(channel)
}

fn validate_existing_install(config_dir: &Path) -> Result<()> {
    let path = config_dir.join("install.json");
    if !path.is_file() {
        return Ok(());
    }
    let root: Value = serde_json::from_slice(
        &fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
    )
    .with_context(|| format!("{} is not valid installation metadata", path.display()))?;
    let object = root
        .as_object()
        .context("Developer installation metadata must be a JSON object")?;
    let listen = object
        .get("listen")
        .and_then(Value::as_str)
        .context("Developer installation metadata is missing listen")?;
    if !valid_loopback_listener(listen) {
        bail!("Developer installation metadata contains an invalid loopback listener");
    }
    Ok(())
}

fn validate_legacy_activity(config_dir: &Path) -> Result<()> {
    let activity_root = config_dir.join("activity");
    if !activity_root.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(&activity_root)
        .with_context(|| format!("cannot read {}", activity_root.display()))?
    {
        let directory = entry?.path();
        if !directory.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&directory)
            .with_context(|| format!("cannot read {}", directory.display()))?
        {
            let path = entry?.path();
            if !path.is_file() || path.extension().and_then(|value| value.to_str()) != Some("jsonl")
            {
                continue;
            }
            let text = fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            for line in text.lines().filter(|line| !line.trim().is_empty()) {
                let record: Value = serde_json::from_str(line).with_context(|| {
                    format!("{} contains invalid Activity JSON", path.display())
                })?;
                let _ = migrate_legacy_checkpoint_record(record)?;
            }
        }
    }
    Ok(())
}

fn validate_release_payload(install_root: &Path) -> Result<()> {
    let release = crate::embedded::RELEASE;
    for relative in [
        "Developer.exe",
        "repository-runner.exe",
        "repository-setup.exe",
        "channel.json",
        "component-catalog.json",
        "MicrosoftEdgeWebview2Setup.exe",
    ] {
        file_resource(install_root.join(relative), release)?;
    }
    directory_resource(install_root.join("wwwroot"), Some(release))?;
    directory_resource(
        install_root.join("skills").join("chrome-devtools"),
        Some(release),
    )?;
    directory_resource(
        install_root.join("skills").join("developer-workflow"),
        Some(release),
    )?;
    directory_resource(
        install_root
            .join("skills")
            .join("efficient-continuous-delivery"),
        Some(release),
    )?;
    let managed_chrome = install_root.join("browser").join("chrome.exe");
    if managed_chrome.is_file() {
        file_resource(managed_chrome, release)?;
    }
    Ok(())
}

pub(crate) fn readiness(
    config_dir: &Path,
    install_root: &Path,
    media_root: Option<&Path>,
    relocation: &RelocationRoots,
) -> Result<()> {
    let config_dir = require_absolute(config_dir, "Developer config directory")?;
    let install_root = require_absolute(install_root, "Developer install root")?;
    if !install_root.is_dir() {
        bail!(
            "Developer install root is unavailable: {}",
            install_root.display()
        );
    }

    let _ = read_channel(&install_root)?;
    let _ = current_lease_owner()?;
    validate_release_payload(&install_root)?;
    validate_existing_install(&config_dir)?;
    validate_legacy_activity(&config_dir)?;

    if let Some(media_root) = media_root {
        let media_root = require_absolute(media_root, "Developer artifact media root")?;
        if !media_root.is_dir() {
            bail!(
                "Developer artifact media root is unavailable: {}",
                media_root.display()
            );
        }
    }

    for (configured, default, label) in [
        (
            relocation.jobs.as_ref(),
            config_dir.join("jobs"),
            "Developer jobs root",
        ),
        (
            relocation.temp.as_ref(),
            config_dir.join("temp"),
            "Developer temp root",
        ),
        (
            relocation.workspaces.as_ref(),
            config_dir.join("workspaces"),
            "Developer workspaces root",
        ),
        (
            relocation.browser_profile.as_ref(),
            config_dir.join("browser").join("chrome-profile"),
            "Developer automation browser profile root",
        ),
        (
            relocation.webview_profile.as_ref(),
            config_dir.join("desktop").join("webview2"),
            "Developer WebView2 profile root",
        ),
    ] {
        let _ = state_root(configured, default, label)?;
    }

    Ok(())
}

fn read_or_create_install(config_dir: &Path, channel: &Channel) -> Result<()> {
    let machine_name = current_lease_owner()?;
    let path = config_dir.join("install.json");
    let existing = path.is_file();
    let mut root = if existing {
        serde_json::from_slice::<Value>(
            &fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
        )
        .with_context(|| format!("{} is not valid installation metadata", path.display()))?
    } else {
        json!({
            "state_version": STATE_VERSION,
            "instance": machine_name.clone(),
            "slug": machine_name.clone(),
            "lease_owner": machine_name.clone(),
            "listen": choose_listener(channel.preferred_port)?,
            "release": crate::embedded::RELEASE,
        })
    };

    let object = root
        .as_object_mut()
        .context("Developer installation metadata must be a JSON object")?;
    object.insert("instance".to_string(), Value::String(machine_name.clone()));
    object.insert("slug".to_string(), Value::String(machine_name.clone()));
    object.insert("lease_owner".to_string(), Value::String(machine_name));
    let listen = object
        .get("listen")
        .and_then(Value::as_str)
        .context("Developer installation metadata is missing listen")?;
    if !valid_loopback_listener(listen) {
        bail!("Developer installation metadata contains an invalid loopback listener");
    }
    object
        .entry("state_version".to_string())
        .or_insert(Value::from(STATE_VERSION));

    let mut text = serde_json::to_string_pretty(&root)?;
    text.push('\n');
    atomic_write(&path, text.as_bytes())
}

fn state_root(configured: Option<&PathBuf>, default: PathBuf, label: &str) -> Result<PathBuf> {
    match configured {
        Some(path) => require_absolute(path, label),
        None => Ok(default),
    }
}

fn persist_media_root(config_dir: &Path, media_root: Option<&Path>) -> Result<()> {
    let Some(media_root) = media_root else {
        return Ok(());
    };
    let media_root = require_absolute(media_root, "Developer artifact media root")?;
    if !media_root.is_dir() {
        bail!(
            "Developer artifact media root is unavailable: {}",
            media_root.display()
        );
    }
    let artifacts = config_dir.join("artifacts");
    fs::create_dir_all(&artifacts)?;
    let path = artifacts.join("media-root.json");
    let mut text = serde_json::to_string_pretty(&json!({
        "schema": 1,
        "root": media_root,
        "provenance": "installer-selected"
    }))?;
    text.push('\n');
    atomic_write(&path, text.as_bytes())
}

fn resource_map(
    config_dir: &Path,
    install_root: &Path,
    relocation: &RelocationRoots,
) -> Result<BTreeMap<String, StartupResource>> {
    let release = crate::embedded::RELEASE;
    let mut resources = BTreeMap::new();
    for (id, relative) in [
        ("core.desktop", "Developer.exe"),
        ("core.runner", "repository-runner.exe"),
        ("core.setup", "repository-setup.exe"),
        ("core.channel", "channel.json"),
        ("core.component-catalog", "component-catalog.json"),
        (
            "desktop.webview2-bootstrapper",
            "MicrosoftEdgeWebview2Setup.exe",
        ),
    ] {
        resources.insert(
            id.to_string(),
            file_resource(install_root.join(relative), release)?,
        );
    }
    let managed_chrome = install_root.join("browser").join("chrome.exe");
    if managed_chrome.is_file() {
        resources.insert(
            "browser.chrome".to_string(),
            file_resource(managed_chrome, release)?,
        );
    }
    resources.insert(
        "desktop.static".to_string(),
        directory_resource(install_root.join("wwwroot"), Some(release))?,
    );
    resources.insert(
        "skill.developer-workflow".to_string(),
        directory_resource(
            install_root.join("skills").join("developer-workflow"),
            Some(release),
        )?,
    );
    resources.insert(
        "skill.efficient-continuous-delivery".to_string(),
        directory_resource(
            install_root
                .join("skills")
                .join("efficient-continuous-delivery"),
            Some(release),
        )?,
    );
    resources.insert(
        "skill.chrome-devtools".to_string(),
        directory_resource(
            install_root.join("skills").join("chrome-devtools"),
            Some(release),
        )?,
    );
    for (id, path) in [
        (
            "state.jobs",
            state_root(
                relocation.jobs.as_ref(),
                config_dir.join("jobs"),
                "Developer jobs root",
            )?,
        ),
        (
            "state.temp",
            state_root(
                relocation.temp.as_ref(),
                config_dir.join("temp"),
                "Developer temp root",
            )?,
        ),
        (
            "state.workspaces",
            state_root(
                relocation.workspaces.as_ref(),
                config_dir.join("workspaces"),
                "Developer workspaces root",
            )?,
        ),
        (
            "browser.profile",
            state_root(
                relocation.browser_profile.as_ref(),
                config_dir.join("browser").join("chrome-profile"),
                "Developer automation browser profile root",
            )?,
        ),
        (
            "desktop.webview-profile",
            state_root(
                relocation.webview_profile.as_ref(),
                config_dir.join("desktop").join("webview2"),
                "Developer WebView2 profile root",
            )?,
        ),
    ] {
        resources.insert(id.to_string(), state_directory_resource(path)?);
    }
    Ok(resources)
}

pub(crate) fn run(
    config_dir: &Path,
    install_root: &Path,
    media_root: Option<&Path>,
    relocation: &RelocationRoots,
) -> Result<()> {
    readiness(config_dir, install_root, media_root, relocation)?;

    let config_dir = require_absolute(config_dir, "Developer config directory")?;
    let install_root = require_absolute(install_root, "Developer install root")?;
    let channel = read_channel(&install_root)?;

    fs::create_dir_all(&config_dir)
        .with_context(|| format!("cannot create {}", config_dir.display()))?;
    migrate_legacy_activity(&config_dir)?;
    read_or_create_install(&config_dir, &channel)?;
    persist_media_root(&config_dir, media_root)?;

    let registry = StartupRegistry {
        schema: STARTUP_SCHEMA,
        release: crate::embedded::RELEASE.to_string(),
        resources: resource_map(&config_dir, &install_root, relocation)?,
    };
    let path = config_dir.join(STARTUP_FILE);
    let mut text = serde_json::to_string_pretty(&registry)?;
    text.push('\n');
    atomic_write(&path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "developer-desktop-bootstrap-{}",
            uuid::Uuid::new_v4()
        ));
        let install = root.join("install");
        let config = root.join("state").join("instance");
        fs::create_dir_all(install.join("wwwroot")).unwrap();
        fs::create_dir_all(install.join("skills").join("chrome-devtools")).unwrap();
        fs::create_dir_all(install.join("skills").join("developer-workflow")).unwrap();
        fs::create_dir_all(install.join("skills").join("efficient-continuous-delivery")).unwrap();
        for file in [
            "Developer.exe",
            "repository-runner.exe",
            "repository-setup.exe",
            "component-catalog.json",
            "MicrosoftEdgeWebview2Setup.exe",
        ] {
            fs::write(install.join(file), file.as_bytes()).unwrap();
        }
        fs::write(
            install.join("channel.json"),
            br#"{"state_root":"ignored-at-runtime","preferred_port":59999,"display_name":"Developer Test"}"#,
        )
        .unwrap();
        (install, config)
    }

    #[test]
    fn bootstrap_persists_absolute_resource_authority_and_instance_state() {
        let (install, config) = fixture();
        run(&config, &install, None, &RelocationRoots::default()).unwrap();

        let startup: Value =
            serde_json::from_slice(&fs::read(config.join("startup.json")).unwrap()).unwrap();
        assert_eq!(startup["schema"], 1);
        assert_eq!(startup["release"], crate::embedded::RELEASE);
        assert_eq!(
            startup["resources"]["core.runner"]["path"],
            install
                .join("repository-runner.exe")
                .to_string_lossy()
                .as_ref()
        );
        assert_eq!(
            startup["resources"]["browser.profile"]["path"],
            config
                .join("browser")
                .join("chrome-profile")
                .to_string_lossy()
                .as_ref()
        );
        assert_eq!(
            startup["resources"]["desktop.webview-profile"]["path"],
            config
                .join("desktop")
                .join("webview2")
                .to_string_lossy()
                .as_ref()
        );
        assert!(
            startup["resources"]["core.runner"]["sha256"]
                .as_str()
                .is_some_and(|value| value.len() == 64)
        );

        let install_json: Value =
            serde_json::from_slice(&fs::read(config.join("install.json")).unwrap()).unwrap();
        let machine_name = current_lease_owner().unwrap();
        assert_eq!(install_json["instance"], machine_name);
        assert_eq!(install_json["slug"], machine_name);
        assert_eq!(install_json["lease_owner"], machine_name);
        assert!(valid_loopback_listener(
            install_json["listen"].as_str().unwrap()
        ));
        assert_eq!(install_json["release"], crate::embedded::RELEASE);

        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }
    #[test]
    fn bootstrap_registers_optional_install_relative_managed_browser() {
        let (install, config) = fixture();
        let chrome = install.join("browser").join("chrome.exe");
        fs::create_dir_all(chrome.parent().unwrap()).unwrap();
        fs::write(&chrome, b"managed chrome fixture").unwrap();

        run(&config, &install, None, &RelocationRoots::default()).unwrap();
        let startup: Value =
            serde_json::from_slice(&fs::read(config.join("startup.json")).unwrap()).unwrap();
        assert_eq!(
            startup["resources"]["browser.chrome"]["path"],
            chrome.to_string_lossy().as_ref()
        );
        assert_eq!(
            startup["resources"]["browser.chrome"]["management"],
            "developer"
        );
        assert_eq!(startup["resources"]["browser.chrome"]["kind"], "file");

        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }

    #[test]
    fn bootstrap_persists_selected_artifact_media_root() {
        let (install, config) = fixture();
        let media = install.parent().unwrap().join("media");
        fs::create_dir_all(&media).unwrap();

        run(&config, &install, Some(&media), &RelocationRoots::default()).unwrap();

        let value: Value = serde_json::from_slice(
            &fs::read(config.join("artifacts").join("media-root.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(value["schema"], 1);
        assert_eq!(value["root"], media.to_string_lossy().as_ref());
        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }

    #[test]
    fn bootstrap_migrates_legacy_alias_identity_to_exact_os_username() {
        let (install, config) = fixture();
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("install.json"),
            br#"{"state_version":2,"instance":"custom","slug":"custom-runner","listen":"127.0.0.1:48888","account_id":"keep","release":"old"}"#,
        )
        .unwrap();

        run(&config, &install, None, &RelocationRoots::default()).unwrap();

        let value: Value =
            serde_json::from_slice(&fs::read(config.join("install.json")).unwrap()).unwrap();
        let machine_name = current_lease_owner().unwrap();
        assert_eq!(value["instance"], machine_name);
        assert_eq!(value["slug"], machine_name);
        assert_eq!(value["lease_owner"], machine_name);
        assert_eq!(value["account_id"], "keep");
        assert_eq!(value["release"], "old");

        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }
    #[test]
    fn readiness_validates_candidate_without_creating_owner_state() {
        let (install, config) = fixture();
        assert!(!config.exists());

        readiness(&config, &install, None, &RelocationRoots::default()).unwrap();

        assert!(!config.exists());
        fs::remove_dir_all(install.parent().unwrap()).unwrap();
    }

    #[test]
    fn bootstrap_records_independently_relocated_state_resources() {
        let (install, config) = fixture();
        let root = install.parent().unwrap();
        let jobs = root.join("relocated-jobs");
        let temp = root.join("relocated-temp");
        let workspaces = root.join("relocated-workspaces");
        let browser = root.join("relocated-browser-profile");
        let webview = root.join("relocated-webview-profile");
        run(
            &config,
            &install,
            None,
            &RelocationRoots {
                jobs: Some(jobs.clone()),
                temp: Some(temp.clone()),
                workspaces: Some(workspaces.clone()),
                browser_profile: Some(browser.clone()),
                webview_profile: Some(webview.clone()),
            },
        )
        .unwrap();
        let startup: Value =
            serde_json::from_slice(&fs::read(config.join("startup.json")).unwrap()).unwrap();
        for (id, expected) in [
            ("state.jobs", jobs),
            ("state.temp", temp),
            ("state.workspaces", workspaces),
            ("browser.profile", browser),
            ("desktop.webview-profile", webview),
        ] {
            assert_eq!(
                startup["resources"][id]["path"],
                expected.to_string_lossy().as_ref()
            );
            assert_eq!(startup["resources"][id]["kind"], "state-directory");
            assert!(expected.is_dir());
        }
        fs::remove_dir_all(root).unwrap();
    }

    fn legacy_checkpoint_record(covers_through: u64) -> Value {
        json!({
            "kind": "checkpoint",
            "event_id": "checkpoint-event-1",
            "event_sequence": 7,
            "checkpoint": {
                "checkpoint_id": "11111111-1111-4111-8111-111111111111",
                "session_id": "22222222-2222-4222-8222-222222222222",
                "turn_id": "33333333-3333-4333-8333-333333333333",
                "sequence": 7,
                "repository": "D:\\Developer\\Repositories\\fixture",
                "runner": "fixture-runner",
                "lease": "lease-hash",
                "task_id": "task-1",
                "kind": "finding",
                "text": "legacy finding",
                "created_at": 42,
                "covers_through": covers_through,
                "source_revisions": {"plan": "fixture"}
            }
        })
    }

    fn activity_fixture(config: &Path, checkpoint: Value) -> (PathBuf, PathBuf, PathBuf) {
        let directory = config.join("activity").join("fixture-project");
        fs::create_dir_all(&directory).unwrap();
        let journal = directory.join("22222222-2222-4222-8222-222222222222.jsonl");
        let session = json!({
            "kind": "session",
            "session_id": "22222222-2222-4222-8222-222222222222",
            "started_at": 1
        });
        fs::write(
            &journal,
            format!(
                "{}\n{}\n",
                serde_json::to_string(&session).unwrap(),
                serde_json::to_string(&checkpoint).unwrap()
            ),
        )
        .unwrap();
        for name in ACTIVITY_DERIVED_FILES {
            fs::write(directory.join(name), b"derived").unwrap();
        }
        let unresolved = directory.join(".unresolved-operations-v2");
        fs::create_dir_all(&unresolved).unwrap();
        fs::write(unresolved.join("operation.json"), b"derived").unwrap();

        let preserved = config.join("credentials").join("preserved.txt");
        fs::create_dir_all(preserved.parent().unwrap()).unwrap();
        fs::write(&preserved, b"keep").unwrap();
        (directory, journal, preserved)
    }

    #[test]
    fn bootstrap_migrates_legacy_activity_once_and_preserves_other_state() {
        let (install, config) = fixture();
        let root = install.parent().unwrap().to_path_buf();
        let (activity, journal, preserved) = activity_fixture(&config, legacy_checkpoint_record(7));

        run(&config, &install, None, &RelocationRoots::default()).unwrap();

        let first = fs::read(&journal).unwrap();
        let records = String::from_utf8(first.clone())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(records.len(), 2);
        assert_eq!(records[1]["kind"], "handoff");
        assert_eq!(
            records[1]["event_id"],
            "handoff:11111111-1111-4111-8111-111111111111"
        );
        assert_eq!(records[1]["event_sequence"], 7);
        assert_eq!(
            records[1]["handoff"]["handoff_id"],
            "11111111-1111-4111-8111-111111111111"
        );
        assert_eq!(
            records[1]["handoff"]["linked_event_id"],
            "checkpoint-event-1"
        );
        assert_eq!(records[1]["handoff"]["tool"], "activity");
        assert_eq!(records[1]["handoff"]["finding_state"], "active");
        assert_eq!(records[1]["handoff"]["source_revisions"]["plan"], "fixture");

        for name in ACTIVITY_DERIVED_FILES {
            assert!(!activity.join(name).exists());
        }
        assert!(!activity.join(".unresolved-operations-v2").exists());
        assert_eq!(fs::read(&preserved).unwrap(), b"keep");

        run(&config, &install, None, &RelocationRoots::default()).unwrap();
        assert_eq!(fs::read(&journal).unwrap(), first);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bootstrap_fails_closed_before_startup_authority_on_lossy_activity_migration() {
        let (install, config) = fixture();
        let root = install.parent().unwrap().to_path_buf();
        let (_, journal, _) = activity_fixture(&config, legacy_checkpoint_record(8));

        let error = run(&config, &install, None, &RelocationRoots::default())
            .unwrap_err()
            .to_string();
        assert!(error.contains("covers_through does not match sequence"));
        let record: Value = serde_json::from_str(
            fs::read_to_string(&journal)
                .unwrap()
                .lines()
                .nth(1)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(record["kind"], "checkpoint");
        assert!(!config.join("startup.json").exists());
        assert!(!config.join("install.json").exists());

        fs::remove_dir_all(root).unwrap();
    }
}
