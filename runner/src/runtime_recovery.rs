use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::runtime_config::{
    FILE_NAME, ProjectConfig, RuntimeConfig, ServerConfig, json_bytes, validate_name,
};

fn runtime_path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE_NAME)
}

fn read_runtime(config_dir: &Path) -> Result<Option<Vec<u8>>> {
    let path = runtime_path(config_dir);
    match fs::read(&path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

fn has_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\xEF\xBB\xBF")
}

fn skill_available(config_dir: &Path, name: &str) -> bool {
    if name == "engineering-workflow" {
        return true;
    }
    if config_dir
        .join("skills")
        .join(name)
        .join("SKILL.md")
        .is_file()
    {
        return true;
    }
    #[cfg(windows)]
    {
        if crate::windows_release::packaged_skill_path(config_dir, name).is_some() {
            return true;
        }
    }
    false
}

fn configured_skill_issues(config_dir: &Path, config: &RuntimeConfig) -> Vec<String> {
    let mut issues = Vec::new();
    for skill in &config.enabled_skills {
        if !skill_available(config_dir, skill) {
            issues.push(format!("enabled global skill {skill:?} is unavailable"));
        }
    }
    issues
}

fn target_issues(config_dir: &Path) -> Vec<String> {
    let mut issues = Vec::new();
    let _settings = match crate::execution_target::InstanceSettings::load(config_dir) {
        Ok(settings) => settings,
        Err(error) => {
            issues.push(format!(
                "instance execution settings are invalid: {error:#}"
            ));
            return issues;
        }
    };
    #[cfg(windows)]
    if let Some(crate::execution_target::ExecutionTargetConfig::Wsl { distribution }) =
        _settings.default_execution_target
    {
        match crate::platform::wsl_executable().and_then(|wsl| {
            std::process::Command::new(wsl)
                .args([
                    "--distribution",
                    &distribution,
                    "--",
                    "/bin/sh",
                    "-lc",
                    "id -un >/dev/null && pwd >/dev/null",
                ])
                .output()
                .context("cannot probe selected WSL distribution")
        }) {
            Ok(output) if output.status.success() => {}
            Ok(output) => issues.push(format!(
                "selected WSL distribution {distribution:?} is not execution-ready: {}",
                crate::execution_target::decode_windows_console(&output.stderr).trim()
            )),
            Err(error) => issues.push(format!(
                "selected WSL distribution {distribution:?} cannot be probed: {error:#}"
            )),
        }
    }
    issues
}

fn report(
    config_dir: &Path,
    changed: bool,
    backup: Option<&Path>,
    extra_issues: impl IntoIterator<Item = String>,
) -> Result<Value> {
    let bytes = read_runtime(config_dir)?;
    let runtime_exists = bytes.is_some();
    let bom = bytes.as_deref().is_some_and(has_bom);
    let mut issues = extra_issues.into_iter().collect::<Vec<_>>();
    let mut json_valid = true;
    let mut config_valid = true;
    let mut host_files_configured = false;

    match bytes.as_deref() {
        None => {}
        Some(bytes) => {
            let value: Value = match serde_json::from_slice(json_bytes(bytes)) {
                Ok(value) => value,
                Err(error) => {
                    json_valid = false;
                    config_valid = false;
                    issues.push(format!("runtime.json JSON is invalid: {error}"));
                    Value::Null
                }
            };
            if json_valid {
                match serde_json::from_value::<RuntimeConfig>(value) {
                    Ok(config) => {
                        if let Err(error) = config.validate() {
                            config_valid = false;
                            issues.push(format!("runtime configuration is invalid: {error:#}"));
                        }
                        host_files_configured = config
                            .servers
                            .get("octofs")
                            .is_some_and(|server| server.enabled && server.command.is_some());
                        if !host_files_configured {
                            issues.push(
                                "required Host file tools (Octofs) are not configured".into(),
                            );
                        }
                        issues.extend(configured_skill_issues(config_dir, &config));
                    }
                    Err(error) => {
                        config_valid = false;
                        issues.push(format!("runtime configuration shape is invalid: {error}"));
                    }
                }
            }
        }
    }

    issues.extend(target_issues(config_dir));
    issues.sort();
    issues.dedup();

    let components_ready = crate::components::required_ready(config_dir);
    if !components_ready {
        issues.push("required Developer baseline components are not ready".into());
        issues.sort();
        issues.dedup();
    }
    let model_work_ready =
        runtime_exists && json_valid && config_valid && host_files_configured && components_ready;
    let mut value = json!({
        "kind": "recovery_report",
        "runtime_exists": runtime_exists,
        "bom": bom,
        "json_valid": json_valid,
        "config_valid": config_valid,
        "host_files_configured": host_files_configured,
        "components_ready": components_ready,
        "model_work_ready": model_work_ready,
        "issues": issues,
        "changed": changed
    });
    if let Some(path) = backup {
        value["backup"] = json!(path.to_string_lossy());
    }
    Ok(value)
}

pub fn doctor(config_dir: &Path) -> Result<Value> {
    report(config_dir, false, None, std::iter::empty())
}

fn backup_runtime(config_dir: &Path, bytes: &[u8]) -> Result<PathBuf> {
    fs::create_dir_all(config_dir)?;
    let path = config_dir.join(format!(
        "runtime.json.recovery-{}.bak",
        uuid::Uuid::new_v4()
    ));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    let mut file = options
        .open(&path)
        .with_context(|| format!("cannot create recovery backup {}", path.display()))?;
    use std::io::Write as _;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(path)
}

fn clean_string_array(value: &mut Value, keep: impl Fn(&str) -> bool, changed: &mut bool) {
    let Some(items) = value.as_array_mut() else {
        *value = Value::Array(Vec::new());
        *changed = true;
        return;
    };
    let before = items.len();
    items.retain(|item| item.as_str().is_some_and(&keep));
    *changed |= items.len() != before;
}

fn clean_project(project_name: &str, value: &Value, changed: &mut bool) -> Result<Value> {
    let mut project: ProjectConfig = serde_json::from_value(value.clone()).with_context(|| {
        format!("project {project_name:?} cannot be auto-repaired; use reset_runtime")
    })?;

    if project
        .execution_target
        .as_ref()
        .is_some_and(|target| target.validate().is_err())
    {
        project.execution_target = None;
        *changed = true;
    }

    Ok(serde_json::to_value(project)?)
}

pub fn repair(config_dir: &Path) -> Result<Value> {
    let Some(bytes) = read_runtime(config_dir)? else {
        return report(config_dir, false, None, std::iter::empty());
    };
    let bom = has_bom(&bytes);
    let mut root: Value = serde_json::from_slice(json_bytes(&bytes))
        .context("runtime.json JSON is invalid; use reset_runtime for emergency recovery")?;
    let object = root
        .as_object_mut()
        .context("runtime.json root must be an object; use reset_runtime")?;
    let mut changed = bom;

    const ALLOWED: &[&str] = &[
        "servers",
        "enabled_skills",
        "removed_skills",
        "projects",
        "ephemeral_workspaces",
    ];
    let before_keys = object.len();
    object.retain(|key, _| ALLOWED.contains(&key.as_str()));
    changed |= object.len() != before_keys;

    if !object.get("servers").is_some_and(Value::is_object) {
        object.insert("servers".into(), json!({}));
        changed = true;
    }
    if !object.get("projects").is_some_and(Value::is_object) {
        object.insert("projects".into(), json!({}));
        changed = true;
    }
    if !object
        .get("ephemeral_workspaces")
        .is_some_and(Value::is_object)
    {
        object.insert("ephemeral_workspaces".into(), json!({}));
        changed = true;
    }
    object.entry("enabled_skills").or_insert_with(|| json!([]));
    object.entry("removed_skills").or_insert_with(|| json!([]));

    let servers = object
        .get_mut("servers")
        .and_then(Value::as_object_mut)
        .expect("servers normalized above");
    let server_entries = std::mem::take(servers);
    for (name, value) in server_entries {
        let valid_name = validate_name("server", &name).is_ok();
        let valid_server = serde_json::from_value::<ServerConfig>(value.clone())
            .ok()
            .is_some_and(|server| {
                let mut isolated = RuntimeConfig::default();
                isolated.servers.insert(name.clone(), server);
                isolated.validate().is_ok()
            });
        if valid_name && valid_server {
            servers.insert(name, value);
        } else {
            changed = true;
        }
    }
    clean_string_array(
        object
            .get_mut("enabled_skills")
            .expect("enabled_skills inserted above"),
        |name| validate_name("skill", name).is_ok() && skill_available(config_dir, name),
        &mut changed,
    );
    let enabled = object
        .get("enabled_skills")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect::<std::collections::BTreeSet<_>>();
    clean_string_array(
        object
            .get_mut("removed_skills")
            .expect("removed_skills inserted above"),
        |name| validate_name("skill", name).is_ok() && !enabled.contains(name),
        &mut changed,
    );

    let projects = object
        .get_mut("projects")
        .and_then(Value::as_object_mut)
        .expect("projects normalized above");
    let original_projects = std::mem::take(projects);
    for (name, value) in original_projects {
        if validate_name("project", &name).is_err() {
            bail!("project name {name:?} cannot be auto-repaired; use reset_runtime");
        }
        let cleaned = clean_project(&name, &value, &mut changed)?;
        projects.insert(name, cleaned);
    }

    let candidate: RuntimeConfig =
        serde_json::from_value(root).context("repaired runtime configuration shape is invalid")?;
    candidate
        .validate()
        .context("repaired runtime configuration is still invalid; use reset_runtime")?;

    if !changed {
        return report(config_dir, false, None, std::iter::empty());
    }
    let backup = backup_runtime(config_dir, &bytes)?;
    candidate.save(config_dir)?;
    report(config_dir, true, Some(&backup), std::iter::empty())
}

pub fn reset_minimal(config_dir: &Path) -> Result<Value> {
    let bytes = read_runtime(config_dir)?;
    let backup = bytes
        .as_deref()
        .map(|bytes| backup_runtime(config_dir, bytes))
        .transpose()?;

    let mut projects = BTreeMap::new();
    let mut dropped = Vec::new();
    if let Some(bytes) = bytes.as_deref()
        && let Ok(Value::Object(root)) = serde_json::from_slice::<Value>(json_bytes(bytes))
        && let Some(Value::Object(raw_projects)) = root.get("projects")
    {
        for (name, value) in raw_projects {
            if validate_name("project", name).is_err() {
                dropped.push(format!("reset skipped invalid project name {name:?}"));
                continue;
            }
            let mut value = value.clone();
            if let Some(project) = value.as_object_mut() {
                project.remove("servers");
            }
            match serde_json::from_value::<ProjectConfig>(value) {
                Ok(mut project) if !project.repository.trim().is_empty() => {
                    if project
                        .execution_target
                        .as_ref()
                        .is_some_and(|target| target.validate().is_err())
                    {
                        project.execution_target = None;
                    }
                    projects.insert(name.clone(), project);
                }
                _ => dropped.push(format!(
                    "reset could not preserve malformed project {name:?}"
                )),
            }
        }
    }

    let config = RuntimeConfig {
        servers: BTreeMap::new(),
        enabled_skills: Vec::new(),
        removed_skills: Vec::new(),
        projects,
        ephemeral_workspaces: BTreeMap::new(),
        task_policy: Default::default(),
    };
    config.validate()?;
    config.save(config_dir)?;
    report(config_dir, true, backup.as_deref(), dropped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        std::env::temp_dir().join(format!("developer-recovery-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn repair_removes_missing_global_skill_and_preserves_project_registration_with_backup() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(FILE_NAME),
            br#"{
              "servers": {},
              "enabled_skills": ["missing-skill"],
              "removed_skills": [],
              "projects": {
                "p": {
                  "repository": "C:\\repo",
                  "visible": true,
                  "instructions": ""
                }
              }
            }"#,
        )
        .unwrap();

        let result = repair(&root).unwrap();
        assert_eq!(result["changed"], true);
        assert!(result["backup"].as_str().is_some());
        let config = RuntimeConfig::load(&root).unwrap();
        assert!(config.enabled_skills.is_empty());
        assert!(config.removed_skills.is_empty());
        assert_eq!(config.projects["p"].repository, "C:\\repo");
        assert!(
            serde_json::to_value(&config.projects["p"])
                .unwrap()
                .get("skills")
                .is_none()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reset_preserves_parseable_project_registration() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(FILE_NAME),
            br#"{
              "servers": {"bad": {
                "lifecycle":"owner",
                "execution_binding":"repository",
                "command":""
              }},
              "enabled_skills": [],
              "removed_skills": [],
              "projects": {
                "p": {
                  "repository": "C:\\repo",
                  "visible": true,
                  "instructions": "keep"
                }
              }
            }"#,
        )
        .unwrap();
        let result = reset_minimal(&root).unwrap();
        assert_eq!(result["changed"], true);
        let config = RuntimeConfig::load(&root).unwrap();
        assert_eq!(config.projects["p"].instructions, "keep");
        assert!(
            serde_json::to_value(&config.projects["p"])
                .unwrap()
                .get("servers")
                .is_none()
        );
        fs::remove_dir_all(root).unwrap();
    }
}
