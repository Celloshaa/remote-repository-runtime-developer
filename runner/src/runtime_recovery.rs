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
    for skill in &config.default_skills {
        if !skill_available(config_dir, skill) {
            issues.push(format!("default skill {skill:?} is unavailable"));
        }
    }
    for (project_name, project) in &config.projects {
        for skill in &project.skills {
            if !skill_available(config_dir, skill) {
                issues.push(format!(
                    "project {project_name:?} references unavailable skill {skill:?}"
                ));
            }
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

    match bytes.as_deref() {
        None => {}
        Some(bytes) => {
            let mut value: Value = match serde_json::from_slice(json_bytes(bytes)) {
                Ok(value) => value,
                Err(error) => {
                    json_valid = false;
                    config_valid = false;
                    issues.push(format!("runtime.json JSON is invalid: {error}"));
                    Value::Null
                }
            };
            if json_valid {
                if let Err(error) = super::runtime_config::migrate_provider_membership(&mut value) {
                    issues.push(error.to_string());
                    config_valid = false;
                }
                match serde_json::from_value::<RuntimeConfig>(value) {
                    Ok(config) => {
                        if let Err(error) = config.validate() {
                            config_valid = false;
                            issues.push(format!("runtime configuration is invalid: {error:#}"));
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

    let mut value = json!({
        "kind": "recovery_report",
        "runtime_exists": runtime_exists,
        "bom": bom,
        "json_valid": json_valid,
        "config_valid": config_valid,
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

fn clean_project(
    config_dir: &Path,
    project_name: &str,
    value: &Value,
    changed: &mut bool,
) -> Result<Value> {
    let mut project: ProjectConfig = serde_json::from_value(value.clone()).with_context(|| {
        format!("project {project_name:?} cannot be auto-repaired; use reset_runtime")
    })?;

    let before_skills = project.skills.len();
    project
        .skills
        .retain(|name| validate_name("skill", name).is_ok() && skill_available(config_dir, name));
    *changed |= project.skills.len() != before_skills;

    let before_disabled = project.disabled_skills.len();
    project
        .disabled_skills
        .retain(|name| validate_name("skill", name).is_ok() && !project.skills.contains(name));
    *changed |= project.disabled_skills.len() != before_disabled;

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
    let migrated = super::runtime_config::migrate_provider_membership(&mut root)?;
    let object = root
        .as_object_mut()
        .context("runtime.json root must be an object; use reset_runtime")?;
    let mut changed = bom || migrated;

    const ALLOWED: &[&str] = &["servers", "default_skills", "projects"];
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
    object.entry("default_skills").or_insert_with(|| json!([]));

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
        object.get_mut("default_skills").expect("inserted above"),
        |name| validate_name("skill", name).is_ok() && skill_available(config_dir, name),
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
        let cleaned = clean_project(config_dir, &name, &value, &mut changed)?;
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
                    project.skills.clear();
                    project.disabled_skills.clear();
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
        default_skills: Vec::new(),
        projects,
        ephemeral_workspaces: BTreeMap::new(),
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
    fn repair_removes_dangling_server_and_missing_skill_with_backup() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(FILE_NAME),
            br#"{
              "servers": {},
              "default_servers": ["missing"],
              "default_skills": ["missing-skill"],
              "projects": {
                "p": {
                  "repository": "C:\\repo",
                  "visible": true,
                  "instructions": "",
                  "servers": ["missing"],
                  "skills": ["missing-skill"]
                }
              }
            }"#,
        )
        .unwrap();

        let result = repair(&root).unwrap();
        assert_eq!(result["changed"], true);
        assert!(result["backup"].as_str().is_some());
        let config = RuntimeConfig::load(&root).unwrap();
        assert!(
            serde_json::to_value(&config)
                .unwrap()
                .get("default_servers")
                .is_none()
        );
        assert!(config.default_skills.is_empty());
        assert!(
            serde_json::to_value(&config.projects["p"])
                .unwrap()
                .get("servers")
                .is_none()
        );
        assert!(config.projects["p"].skills.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reset_preserves_parseable_project_registration() {
        let root = root();
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join(FILE_NAME),
            br#"{
              "servers": {"bad": {"command": ""}},
              "default_servers": ["bad"],
              "default_skills": [],
              "projects": {
                "p": {
                  "repository": "C:\\repo",
                  "visible": true,
                  "instructions": "keep",
                  "servers": ["bad"],
                  "skills": []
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
