//! Intact official-package imports into the existing capability directory. No marketplace.
use crate::core::runtime_config::{RuntimeConfig, SKILLS_DIR};
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

const ORIGIN: &str = ".developer-origin.json";
const CURRENT: &str = ".developer-current.json";
const SYSTEM: &[&str] = &["engineering-workflow"];
const CORE: &[&str] = &[
    "engineering-workflow",
    "architecture-governance",
    "rust-engineering",
    "chrome-devtools",
];

fn name(value: &str) -> Result<()> {
    if value.is_empty()
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        bail!("invalid capability name");
    }
    Ok(())
}

fn managed_alias_package(config_dir: &Path, alias: &str) -> Result<Option<PathBuf>> {
    let current = config_dir.join(SKILLS_DIR).join(alias);
    let metadata = match fs::symlink_metadata(&current) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if metadata.file_type().is_symlink() {
        let package =
            fs::canonicalize(&current).context("installed imported Skill alias is unavailable")?;
        return Ok(package.join(ORIGIN).is_file().then_some(package));
    }
    if !metadata.is_dir() {
        return Ok(None);
    }
    let pointer = current.join(CURRENT);
    if !pointer.is_file() {
        return Ok(None);
    }
    let value: Value = serde_json::from_slice(&fs::read(&pointer)?)
        .context("Developer Skill activation pointer is invalid")?;
    let digest = value
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|value| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .context("Developer Skill activation pointer has an invalid package digest")?;
    let package_parent = config_dir.join("skill-packages").join(alias);
    let package = package_parent.join(digest);
    let canonical =
        fs::canonicalize(&package).context("Developer Skill activation package is unavailable")?;
    let canonical_parent = fs::canonicalize(&package_parent)
        .context("Developer Skill package authority is unavailable")?;
    if !canonical.starts_with(&canonical_parent) || !canonical.join(ORIGIN).is_file() {
        bail!(
            "Developer Skill activation pointer does not resolve to an imported immutable package"
        );
    }
    Ok(Some(canonical))
}

pub(crate) fn active_root(config_dir: &Path, alias: &str) -> Result<PathBuf> {
    name(alias)?;
    if let Some(package) = managed_alias_package(config_dir, alias)? {
        return Ok(package);
    }
    fs::canonicalize(config_dir.join(SKILLS_DIR).join(alias))
        .context("configured capability is unavailable")
}
fn required<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("manage_skills requires nonempty {key}"))
}

fn files(
    root: &Path,
    path: &Path,
    found: &mut BTreeMap<PathBuf, Vec<u8>>,
    ancestors: &mut BTreeSet<PathBuf>,
) -> Result<()> {
    let canonical = fs::canonicalize(path)?;
    if !canonical.starts_with(root) {
        bail!("capability resource escapes its package");
    }
    if path.is_dir() {
        if !ancestors.insert(canonical.clone()) {
            bail!("capability contains a directory link cycle");
        }
        for entry in fs::read_dir(path)? {
            files(root, &entry?.path(), found, ancestors)?;
        }
        ancestors.remove(&canonical);
    } else if path.is_file() {
        found.insert(path.strip_prefix(root)?.to_path_buf(), fs::read(path)?);
    } else {
        bail!("capability contains unsupported filesystem entry");
    }
    Ok(())
}

pub fn snapshot(config_dir: &Path, enabled: &[String]) -> Result<BTreeMap<String, PathBuf>> {
    let snapshot: BTreeMap<String, PathBuf> = enabled
        .iter()
        .filter(|name| name.as_str() != "engineering-workflow")
        .map(|name| Ok((name.clone(), active_root(config_dir, name)?)))
        .collect::<Result<_>>()?;
    for root in snapshot.values() {
        dependencies(root, &snapshot)?;
    }
    Ok(snapshot)
}

/// Resolve upstream sibling references against the immutable lease, never mutable aliases.
pub fn dependencies(
    root: &Path,
    packages: &BTreeMap<String, PathBuf>,
) -> Result<BTreeMap<String, String>> {
    let content = fs::read_to_string(root.join("SKILL.md"))?;
    let parent = if root.join(ORIGIN).is_file() {
        Some(serde_json::from_slice::<Value>(&fs::read(
            root.join(ORIGIN),
        )?)?)
    } else {
        None
    };
    let mut resolved = BTreeMap::new();
    for suffix in content.split("../").skip(1) {
        let Some((sibling, _)) = suffix.split_once("/SKILL.md") else {
            continue;
        };
        if name(sibling).is_err() {
            continue;
        }
        let candidates = packages
            .iter()
            .filter(|(_, path)| {
                fs::read_to_string(path.join("SKILL.md"))
                    .ok()
                    .is_some_and(|body| {
                        body.lines()
                            .find_map(|line| line.strip_prefix("name:"))
                            .is_some_and(|value| {
                                value.trim().trim_matches(['\'', '"']).rsplit("::").next()
                                    == Some(sibling)
                            })
                    })
            })
            .filter(|(_, path)| {
                parent.as_ref().is_none_or(|parent| {
                    fs::read(path.join(ORIGIN))
                        .ok()
                        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                        .is_some_and(|child| {
                            parent["source_url"] == child["source_url"]
                                && parent["version"] == child["version"]
                        })
                })
            })
            .collect::<Vec<_>>();
        if candidates.len() != 1 {
            bail!(
                "required sibling Skill {sibling:?} is unavailable or ambiguous; enable its official package before opening a new lease"
            );
        }
        let (alias, _) = candidates[0];
        resolved.insert(sibling.into(), alias.clone());
    }
    Ok(resolved)
}

fn closure(config_dir: &Path, aliases: &[String]) -> Result<Vec<String>> {
    let installed = snapshot_paths(config_dir)?;
    let mut selected = aliases.to_vec();
    let mut position = 0;
    while position < selected.len() {
        let root = installed
            .get(&selected[position])
            .context("approved Skill is not installed")?;
        for dependency in dependencies(root, &installed)?.into_values() {
            if !selected.contains(&dependency) {
                selected.push(dependency);
            }
        }
        position += 1;
    }
    Ok(selected)
}

pub(crate) fn lifecycle_class(
    config_dir: &Path,
    alias: &str,
    _package: Option<&PathBuf>,
) -> &'static str {
    if SYSTEM.contains(&alias) {
        return "system";
    }
    if CORE.contains(&alias) {
        return "core";
    }
    let developer_managed = managed_alias_package(config_dir, alias)
        .ok()
        .flatten()
        .is_some_and(|path| path.join(ORIGIN).is_file());
    if developer_managed {
        "imported"
    } else {
        "unmanaged"
    }
}

fn provenance(class: &str, package: Option<&PathBuf>) -> Result<Value> {
    Ok(match class {
        "system" | "core" => json!({"kind":"release"}),
        "imported" => {
            let path = package.context("imported Skill package is unavailable")?;
            let origin: Value = serde_json::from_slice(&fs::read(path.join(ORIGIN))?)?;
            json!({
                "kind":"declared",
                "source_url":origin["source_url"],
                "version":origin["version"],
                "package_sha256":origin["sha256"]
            })
        }
        _ => json!({"kind":"unmanaged"}),
    })
}

pub(crate) fn lease_identity(config_dir: &Path, alias: &str, package: &PathBuf) -> Result<Value> {
    let class = lifecycle_class(config_dir, alias, Some(package));
    Ok(json!({
        "lifecycle_class": class,
        "provenance": provenance(class, Some(package))?
    }))
}

fn dependent_names<'a>(
    candidates: impl IntoIterator<Item = &'a String>,
    installed: &BTreeMap<String, PathBuf>,
    alias: &str,
) -> Result<Vec<String>> {
    let mut found = Vec::new();
    for candidate in candidates {
        if candidate == alias {
            continue;
        }
        let Some(root) = installed.get(candidate) else {
            continue;
        };
        if dependencies(root, installed)?
            .into_values()
            .any(|dependency| dependency == alias)
        {
            found.push(candidate.clone());
        }
    }
    Ok(found)
}

fn blocked(action: &str, reason: impl Into<String>) -> Value {
    json!({"action":action,"reason":reason.into()})
}

pub fn inventory(config_dir: &Path, project: &str) -> Result<Value> {
    let config = RuntimeConfig::load(config_dir)?;
    let project_config = config
        .projects
        .get(project)
        .context("project is unavailable")?;
    let installed = snapshot_paths(config_dir)?;
    let mut aliases = installed.keys().cloned().collect::<BTreeSet<_>>();
    aliases.extend(SYSTEM.iter().map(|name| (*name).to_string()));

    let globally_enabled = config
        .default_skills
        .iter()
        .chain(
            config
                .projects
                .values()
                .flat_map(|project| project.skills.iter()),
        )
        .cloned()
        .collect::<BTreeSet<_>>();

    let mut items = Vec::new();
    for alias in aliases {
        let package = installed.get(&alias);
        let class = lifecycle_class(config_dir, &alias, package);
        let configured_for_project = class == "system" || project_config.skills.contains(&alias);
        let default_for_new_projects = config.default_skills.contains(&alias);
        let dependency = package
            .map(|path| {
                dependencies(path, &installed).and_then(|deps| {
                    if deps
                        .values()
                        .any(|name| !project_config.skills.contains(name))
                    {
                        bail!(
                            "required sibling Skill is disabled for this project; enable the parent to reconcile its closure"
                        );
                    }
                    Ok(deps)
                })
            })
            .transpose();
        let (dependency_complete, remediation) = match dependency {
            Ok(_) => (true, None),
            Err(error) => (false, Some(error.to_string())),
        };

        let project_dependents = dependent_names(project_config.skills.iter(), &installed, &alias)?;
        let global_dependents = dependent_names(globally_enabled.iter(), &installed, &alias)?;
        let default_dependents = dependent_names(config.default_skills.iter(), &installed, &alias)?;

        let mut allowed_actions = Vec::<&str>::new();
        let mut blocked_actions = Vec::<Value>::new();
        if class == "system" {
            blocked_actions.push(blocked(
                "disable",
                "system Skill is universally available and is not controlled by project membership",
            ));
            blocked_actions.push(blocked(
                "set-default",
                "system Skill is universally available and does not need default membership",
            ));
            blocked_actions.push(blocked("update", "system Skill is release-managed"));
            blocked_actions.push(blocked("uninstall", "system Skill is release-managed"));
        } else {
            if configured_for_project {
                if project_dependents.is_empty() {
                    allowed_actions.push("disable");
                } else {
                    blocked_actions.push(blocked(
                        "disable",
                        format!(
                            "required by enabled Skill(s): {}",
                            project_dependents.join(", ")
                        ),
                    ));
                }
            } else {
                allowed_actions.push("enable");
            }

            if default_for_new_projects && !default_dependents.is_empty() {
                blocked_actions.push(blocked(
                    "set-default",
                    format!(
                        "required by default Skill(s): {}",
                        default_dependents.join(", ")
                    ),
                ));
            } else {
                allowed_actions.push("set-default");
            }

            match class {
                "imported" => {
                    allowed_actions.push("update");
                    if global_dependents.is_empty() {
                        allowed_actions.push("uninstall");
                    } else {
                        blocked_actions.push(blocked(
                            "uninstall",
                            format!(
                                "required by enabled/default Skill(s): {}",
                                global_dependents.join(", ")
                            ),
                        ));
                    }
                }
                "core" => {
                    blocked_actions.push(blocked("update", "core Skill is release-managed"));
                    blocked_actions.push(blocked("uninstall", "core Skill is release-managed"));
                }
                _ => {
                    blocked_actions.push(blocked(
                        "update",
                        "unmanaged Skill is not owned by Developer",
                    ));
                    blocked_actions.push(blocked(
                        "uninstall",
                        "unmanaged Skill is preserved by Developer",
                    ));
                }
            }
        }

        let legacy_origin = if let Some(path) = package {
            if path.join(ORIGIN).is_file() {
                serde_json::from_slice::<Value>(&fs::read(path.join(ORIGIN))?)?
            } else {
                json!({"source":"release-owned or existing unmanaged skill"})
            }
        } else {
            json!({"source":"release-embedded system skill"})
        };
        let mut item = json!({
            "name":alias,
            "installed":package.is_some() || class == "system",
            "enabled":configured_for_project,
            "baseline":default_for_new_projects,
            "configured_for_project":configured_for_project,
            "default_for_new_projects":default_for_new_projects,
            "lifecycle_class":class,
            "dependency_complete":dependency_complete,
            "origin":legacy_origin,
            "provenance":provenance(class, package)?,
            "allowed_actions":allowed_actions,
            "blocked_actions":blocked_actions
        });
        if let Some(path) = package {
            item["package_path"] = json!(path);
        }
        if let Some(remediation) = remediation {
            item["remediation"] = json!(remediation);
        }
        items.push(item);
    }
    Ok(json!({"skills":items,"membership_effect":"new leases only"}))
}

fn snapshot_paths(config_dir: &Path) -> Result<BTreeMap<String, PathBuf>> {
    let mut installed = BTreeMap::new();
    let entries = match fs::read_dir(config_dir.join(SKILLS_DIR)) {
        Ok(entries) => Some(entries),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    if let Some(entries) = entries {
        for entry in entries {
            let path = entry?.path();
            let alias = path.file_name().unwrap().to_string_lossy().into_owned();
            if let Some(package) = managed_alias_package(config_dir, &alias)? {
                installed.insert(alias, package);
            } else if path.join("SKILL.md").is_file() {
                installed.insert(alias, fs::canonicalize(path)?);
            }
        }
    }
    #[cfg(windows)]
    for alias in CORE {
        if *alias == "engineering-workflow" {
            continue;
        }
        if let Some(path) = crate::windows_release::packaged_skill_path(config_dir, alias) {
            installed.insert((*alias).to_string(), fs::canonicalize(path)?);
        }
    }
    Ok(installed)
}

pub fn read(root: &Path, requested: &str) -> Result<String> {
    let relative = Path::new(requested);
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
        || requested.is_empty()
    {
        bail!("skill resource path is invalid");
    }
    let path = fs::canonicalize(root.join(relative)).context("skill resource is unavailable")?;
    if !path.starts_with(root) {
        bail!("skill resource escapes its package");
    }
    fs::read_to_string(path).context(
        "skill resource is not readable UTF-8 text; use its package path for binary assets",
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ImportMode {
    Legacy,
    Install,
    Update,
}

fn import_with_mode(
    config_dir: &Path,
    alias: &str,
    source: &Path,
    source_url: &str,
    version: &str,
    mode: ImportMode,
) -> Result<Value> {
    name(alias)?;
    if CORE.contains(&alias) {
        bail!("release-owned core skills cannot be replaced by imports");
    }
    let url =
        reqwest::Url::parse(source_url).context("source_url must identify the upstream package")?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        bail!("source_url must be a credential-free canonical HTTPS source");
    }
    if version.trim().is_empty() {
        bail!("upstream version or commit is required");
    }
    let source = fs::canonicalize(source).context("capability source is unavailable")?;
    let mut contents = BTreeMap::new();
    files(&source, &source, &mut contents, &mut BTreeSet::new())?;
    let skill = contents
        .get(Path::new("SKILL.md"))
        .context("package must contain SKILL.md")?;
    let markdown = std::str::from_utf8(skill).context("SKILL.md must be UTF-8")?;
    if !markdown.starts_with("---\n")
        || !markdown.lines().any(|line| line.starts_with("name:"))
        || !markdown
            .lines()
            .any(|line| line.starts_with("description:"))
    {
        bail!("SKILL.md must declare Agent Skills name and description frontmatter");
    }
    if contents.contains_key(Path::new(ORIGIN)) {
        bail!("package conflicts with Developer provenance metadata");
    }
    let mut digest = Sha256::new();
    digest.update(source_url.as_bytes());
    digest.update([0]);
    digest.update(version.as_bytes());
    digest.update([0]);
    for (path, bytes) in &contents {
        digest.update(path.to_string_lossy().as_bytes());
        digest.update([0]);
        digest.update((bytes.len() as u64).to_le_bytes());
        digest.update(bytes);
    }
    let hash = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let destination = config_dir.join("skill-packages").join(alias).join(&hash);
    let current = config_dir.join(SKILLS_DIR).join(alias);
    let current_metadata = fs::symlink_metadata(&current).ok();
    let current_package = managed_alias_package(config_dir, alias)?;
    if current_metadata.is_some() && current_package.is_none() {
        bail!("existing unmanaged capability is preserved; install under a new name");
    }
    match mode {
        ImportMode::Install if current_package.is_some() => {
            bail!("skill is already installed; use update")
        }
        ImportMode::Update if current_package.is_none() => {
            bail!("skill is not installed; use install")
        }
        _ => {}
    }
    if let Some(previous_package) = current_package.as_ref() {
        let previous: Value = serde_json::from_slice(&fs::read(previous_package.join(ORIGIN))?)?;
        if previous.get("source_url").and_then(Value::as_str) != Some(source_url) {
            bail!(
                "update source_url must match the installed declared source; uninstall then install to change source identity"
            );
        }
    }
    let origin = json!({"name":alias,"source_url":source_url,"version":version,"sha256":hash});
    if !destination.exists() {
        let temporary = destination.with_file_name(format!(".import-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&temporary)?;
        for (path, bytes) in &contents {
            let target = temporary.join(path);
            fs::create_dir_all(target.parent().unwrap())?;
            fs::write(&target, bytes)?;
            fs::set_permissions(&target, fs::metadata(source.join(path))?.permissions())?;
        }
        fs::write(temporary.join(ORIGIN), serde_json::to_vec_pretty(&origin)?)?;
        fs::rename(&temporary, &destination)?;
    } else {
        let previous: Value = serde_json::from_slice(&fs::read(destination.join(ORIGIN))?)?;
        if previous["source_url"] != origin["source_url"] {
            bail!("identical package is registered to another upstream source");
        }
    }
    fs::create_dir_all(current.parent().unwrap())?;
    #[cfg(unix)]
    {
        let link = current.with_file_name(format!(".skill-{}", uuid::Uuid::new_v4()));
        std::os::unix::fs::symlink(&destination, &link)?;
        fs::rename(link, current)?;
        Ok(origin)
    }
    #[cfg(windows)]
    {
        if current_metadata
            .as_ref()
            .is_some_and(|metadata| metadata.file_type().is_symlink())
        {
            fs::remove_file(&current)?;
        }
        fs::create_dir_all(&current)?;
        let pointer = current.join(CURRENT);
        let temporary = current.join(format!(".current-{}.tmp", uuid::Uuid::new_v4()));
        fs::write(
            &temporary,
            serde_json::to_vec_pretty(&json!({"sha256": hash}))?,
        )?;
        crate::platform::replace_file(&temporary, &pointer)?;
        Ok(origin)
    }
    #[cfg(all(not(unix), not(windows)))]
    {
        let _ = current;
        bail!("capability imports are unsupported on this platform")
    }
}

pub fn import(
    config_dir: &Path,
    alias: &str,
    source: &Path,
    source_url: &str,
    version: &str,
) -> Result<Value> {
    import_with_mode(
        config_dir,
        alias,
        source,
        source_url,
        version,
        ImportMode::Legacy,
    )
}

pub fn install(
    config_dir: &Path,
    alias: &str,
    source: &Path,
    source_url: &str,
    version: &str,
) -> Result<Value> {
    import_with_mode(
        config_dir,
        alias,
        source,
        source_url,
        version,
        ImportMode::Install,
    )
}

pub fn update(
    config_dir: &Path,
    alias: &str,
    source: &Path,
    source_url: &str,
    version: &str,
) -> Result<Value> {
    import_with_mode(
        config_dir,
        alias,
        source,
        source_url,
        version,
        ImportMode::Update,
    )
}

fn set_default(config_dir: &Path, alias: &str, enabled: bool) -> Result<Value> {
    name(alias)?;
    if SYSTEM.contains(&alias) {
        bail!("system Skill is universally available and does not use default membership");
    }
    let mut config = RuntimeConfig::load(config_dir)?;
    let installed = snapshot_paths(config_dir)?;
    let changed = if enabled {
        let selected = closure(config_dir, &[alias.to_string()])?;
        let mut changed = false;
        for selected in selected {
            if !config.default_skills.contains(&selected) {
                config.default_skills.push(selected);
                changed = true;
            }
        }
        changed
    } else {
        let dependents = dependent_names(config.default_skills.iter(), &installed, alias)?;
        if !dependents.is_empty() {
            bail!(
                "cannot remove default Skill required by default Skill(s): {}",
                dependents.join(", ")
            );
        }
        let before = config.default_skills.len();
        config.default_skills.retain(|skill| skill != alias);
        before != config.default_skills.len()
    };
    if changed {
        config.save(config_dir)?;
    }
    Ok(json!({
        "changed": changed,
        "membership_effect": "default membership applies to newly registered projects only; existing project membership and current leases are unchanged"
    }))
}

fn uninstall(config_dir: &Path, alias: &str) -> Result<Value> {
    name(alias)?;
    if CORE.contains(&alias) {
        bail!("release-owned core skills cannot be uninstalled");
    }
    let current = config_dir.join(SKILLS_DIR).join(alias);
    let package = managed_alias_package(config_dir, alias)?
        .context("existing unmanaged capability is preserved; only Developer-imported skills can be uninstalled")?;
    if !package.join(ORIGIN).is_file() {
        bail!(
            "existing unmanaged capability is preserved; only Developer-imported skills can be uninstalled"
        );
    }
    let installed = snapshot_paths(config_dir)?;

    let config = RuntimeConfig::load(config_dir)?;
    let enabled = config
        .default_skills
        .iter()
        .chain(
            config
                .projects
                .values()
                .flat_map(|project| project.skills.iter()),
        )
        .filter(|candidate| candidate.as_str() != alias)
        .cloned()
        .collect::<BTreeSet<_>>();
    for candidate in enabled {
        let Some(root) = installed.get(&candidate) else {
            continue;
        };
        if dependencies(root, &installed)?
            .into_values()
            .any(|dependency| dependency == alias)
        {
            bail!(
                "cannot uninstall a required dependency of enabled Skill {candidate:?}; disable or uninstall the parent first"
            );
        }
    }

    let mut updated = config.clone();
    updated.default_skills.retain(|skill| skill != alias);
    for project in updated.projects.values_mut() {
        project.skills.retain(|skill| skill != alias);
        project.disabled_skills.retain(|skill| skill != alias);
    }

    // Stage outside SKILLS_DIR so a post-commit cleanup failure can never
    // reappear as an installed alias during inventory/snapshot enumeration.
    let staged = config_dir.join(format!(".skill-uninstall-{}", uuid::Uuid::new_v4()));
    fs::rename(&current, &staged)?;
    if let Err(error) = updated.save(config_dir) {
        if let Err(rollback) = fs::rename(&staged, &current) {
            bail!(
                "uninstall configuration commit failed ({error}); alias rollback also failed ({rollback})"
            );
        }
        return Err(error);
    }
    // Configuration + alias removal are now durably committed. Cleanup is
    // best-effort and must not turn a committed uninstall into a false failure.
    if let Ok(metadata) = fs::symlink_metadata(&staged) {
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            let _ = fs::remove_dir_all(&staged);
        } else {
            let _ = fs::remove_file(&staged);
        }
    }
    Ok(json!({
        "changed": true,
        "membership_effect": "Skill uninstalled from Runner membership for future leases; immutable package history is retained and existing leases are unchanged"
    }))
}

pub fn manage(config_dir: &Path, project: &str, args: &Map<String, Value>) -> Result<Value> {
    let action = required(args, "action")?;
    let allowed: &[&str] = match action {
        "list" => &["action"],
        "import" | "install" | "update" => {
            &["action", "name", "source_path", "source_url", "version"]
        }
        "enable" | "disable" | "uninstall" => &["action", "name"],
        "set-default" => &["action", "name", "enabled"],
        "baseline" => &["action", "names"],
        _ => bail!("invalid manage_skills action"),
    };
    if args.keys().any(|key| !allowed.contains(&key.as_str())) {
        bail!("unexpected manage_skills argument");
    }
    match action {
        "list" => inventory(config_dir, project),
        "import" => import(
            config_dir,
            required(args, "name")?,
            Path::new(required(args, "source_path")?),
            required(args, "source_url")?,
            required(args, "version")?,
        ),
        "install" => install(
            config_dir,
            required(args, "name")?,
            Path::new(required(args, "source_path")?),
            required(args, "source_url")?,
            required(args, "version")?,
        ),
        "update" => update(
            config_dir,
            required(args, "name")?,
            Path::new(required(args, "source_path")?),
            required(args, "source_url")?,
            required(args, "version")?,
        ),
        "set-default" => {
            let alias = required(args, "name")?;
            let enabled = args
                .get("enabled")
                .and_then(Value::as_bool)
                .context("set-default requires boolean enabled")?;
            set_default(config_dir, alias, enabled)
        }
        "uninstall" => uninstall(config_dir, required(args, "name")?),
        "baseline" => {
            let aliases = args
                .get("names")
                .and_then(Value::as_array)
                .context("baseline requires names")?
                .iter()
                .map(|value| {
                    value
                        .as_str()
                        .context("baseline names must be strings")
                        .map(str::to_string)
                })
                .collect::<Result<Vec<_>>>()?;
            if aliases.is_empty() {
                bail!("baseline requires at least one approved Skill");
            }
            for alias in &aliases {
                name(alias)?;
            }
            let selected = closure(config_dir, &aliases)?;
            let mut config = RuntimeConfig::load(config_dir)?;
            for alias in selected {
                if !config.default_skills.contains(&alias) {
                    config.default_skills.push(alias.clone());
                }
                let required = closure(config_dir, std::slice::from_ref(&alias))?;
                for project in config.projects.values_mut() {
                    let blocked = required
                        .iter()
                        .any(|dependency| project.disabled_skills.contains(dependency));
                    if blocked && project.skills.contains(&alias) {
                        bail!(
                            "enabled Skill {alias:?} conflicts with a required dependency opt-out; explicitly enable its closure or disable the parent first"
                        );
                    }
                    if !blocked && !project.skills.contains(&alias) {
                        project.skills.push(alias.clone());
                    }
                }
            }
            config.save(config_dir)?;
            Ok(
                json!({"changed":true,"membership_effect":"approved defaults and existing Projects reconciled additively; explicit opt-outs and current leases preserved"}),
            )
        }
        "enable" | "disable" => {
            let alias = required(args, "name")?;
            name(alias)?;
            if SYSTEM.contains(&alias) {
                bail!(
                    "system Skill is universally available and is not controlled by project membership"
                );
            }
            let mut config = RuntimeConfig::load(config_dir)?;
            let selected = if action == "enable" {
                closure(config_dir, &[alias.to_string()])?
            } else {
                vec![alias.to_string()]
            };
            let project = config
                .projects
                .get_mut(project)
                .context("project is unavailable")?;
            let before_skills = project.skills.clone();
            let before_disabled = project.disabled_skills.clone();
            if args["action"] == "enable" {
                if !snapshot_paths(config_dir)?.contains_key(alias) {
                    bail!("skill is not installed");
                }
                for alias in selected {
                    project.disabled_skills.retain(|s| s != &alias);
                    if !project.skills.contains(&alias) {
                        project.skills.push(alias);
                    }
                }
            } else {
                let mut remaining = project.skills.clone();
                remaining.retain(|s| s != alias);
                snapshot(config_dir, &remaining).context("cannot disable a required dependency of an enabled Skill; disable the parent first")?;
                project.skills.retain(|s| s != alias);
                if !project.disabled_skills.contains(&alias.to_string()) {
                    project.disabled_skills.push(alias.to_string());
                }
            }
            let changed =
                project.skills != before_skills || project.disabled_skills != before_disabled;
            if changed {
                config.save(config_dir)?;
            }
            Ok(
                json!({"changed":changed,"membership_effect":"close/reopen repository when configured membership differs from the current lease; existing lease is unchanged"}),
            )
        }
        _ => bail!(
            "manage_skills action must be list, import, install, update, enable, disable, set-default, uninstall or baseline"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_keeps_repository_without_optional_skill_directory_available() {
        let root = std::env::temp_dir().join(format!("no-skills-{}", uuid::Uuid::new_v4()));
        let mut config = RuntimeConfig::default();
        config.projects.insert(
            "project".into(),
            crate::core::runtime_config::ProjectConfig {
                execution_target: None,
                repository: root.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: vec![],
                disabled_skills: vec![],
            },
        );
        config.save(&root).unwrap();
        let inventory = inventory(&root, "project").unwrap();
        let skills = inventory["skills"].as_array().unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0]["name"], "engineering-workflow");
        assert_eq!(skills[0]["lifecycle_class"], "system");
        assert_eq!(skills[0]["configured_for_project"], true);
        assert_eq!(skills[0]["provenance"]["kind"], "release");
        assert!(
            !skills[0]["allowed_actions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|action| action.as_str() == Some("disable"))
        );
        assert!(snapshot(&root, &[]).unwrap().is_empty());
        assert!(!crate::engineering::bootstrap_instructions("").is_empty());
        assert!(crate::engineering::resource("engineering-workflow").is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn approved_baseline_preserves_projects_optouts_and_resolves_official_siblings() {
        let root = std::env::temp_dir().join(format!("baseline-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("config");
        for (alias, upstream, body) in [
            ("official-parent", "parent", "Use ../child/SKILL.md"),
            ("official-child", "child", "Original child"),
        ] {
            let source = root.join(alias);
            fs::create_dir_all(&source).unwrap();
            fs::write(
                source.join("SKILL.md"),
                format!("---\nname: {upstream}\ndescription: official test\n---\n{body}"),
            )
            .unwrap();
            import(
                &config_dir,
                alias,
                &source,
                "https://example.test/official",
                "same-release",
            )
            .unwrap();
        }
        let mut config = RuntimeConfig::default();
        for name in ["first", "owner-critical", "optout"] {
            config.projects.insert(
                name.into(),
                crate::core::runtime_config::ProjectConfig {
                    execution_target: None,
                    repository: format!("/owner/{name}"),
                    workspace_id: None,
                    visible: true,
                    instructions: "owner instructions".into(),
                    skills: vec!["unknown-owner-skill".into()],
                    disabled_skills: if name == "optout" {
                        vec!["official-parent".into()]
                    } else {
                        vec![]
                    },
                },
            );
        }
        config
            .projects
            .get_mut("owner-critical")
            .unwrap()
            .disabled_skills
            .push("official-child".into());
        config.save(&config_dir).unwrap();
        let call = |args: Value| manage(&config_dir, "first", args.as_object().unwrap());
        call(json!({"action":"baseline","names":["official-parent"]})).unwrap();
        let after = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(after.projects.len(), 3);
        assert_eq!(after.default_skills, ["official-parent", "official-child"]);
        for (name, project) in &after.projects {
            assert_eq!(project.repository, format!("/owner/{name}"));
            assert_eq!(project.instructions, "owner instructions");
            assert!(project.skills.contains(&"unknown-owner-skill".into()));
        }
        assert!(
            !after.projects["optout"]
                .skills
                .contains(&"official-parent".into())
        );
        assert!(
            !after.projects["owner-critical"]
                .skills
                .contains(&"official-parent".into())
        );
        assert!(
            !after.projects["owner-critical"]
                .skills
                .contains(&"official-child".into())
        );
        let lease = snapshot(&config_dir, &after.default_skills).unwrap();
        assert_eq!(
            dependencies(&lease["official-parent"], &lease).unwrap()["child"],
            "official-child"
        );
        assert!(snapshot(&config_dir, &["official-parent".into()]).is_err());
        let repository = root.join("new-project");
        fs::create_dir_all(&repository).unwrap();
        assert!(
            std::process::Command::new("git")
                .args(["init", "--quiet"])
                .arg(&repository)
                .output()
                .unwrap()
                .status
                .success(),
            "repository registration fixture must satisfy the existing Git-root contract"
        );
        let create: crate::contract::ManageProjectsInput = serde_json::from_value(
            json!({"action":"create","project":"newly-registered","working_dirs":[repository]}),
        )
        .unwrap();
        let crate::contract::ManageProjectsInput::Create(create) = create else {
            panic!("expected create input");
        };
        let canonical_repository = fs::canonicalize(&repository).unwrap();
        crate::core::projects::register_ready_repository(
            &config_dir,
            create,
            &canonical_repository,
            &crate::lease::LeaseMap::default(),
        )
        .unwrap();
        let registered = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(
            registered.projects["newly-registered"].skills,
            vec!["official-parent".to_string(), "official-child".to_string()]
        );
        assert_eq!(registered.projects.len(), 4);
        let runtime =
            crate::core::component_fixture_runtime(&config_dir, &repository, "newly-registered")
                .await
                .unwrap();
        let loaded = crate::core::execute(
            &runtime,
            "load_skill",
            json!({"name":"official-parent/../child/SKILL.md"})
                .as_object()
                .unwrap(),
            &tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(
            serde_json::to_string(&loaded)
                .unwrap()
                .contains("Original child")
        );
        runtime.close().await;
        // Disabling a dependency must not silently break an enabled workflow.
        let mut valid = RuntimeConfig::load(&config_dir).unwrap();
        valid.projects.get_mut("first").unwrap().skills = after.default_skills.clone();
        valid.save(&config_dir).unwrap();
        assert!(call(json!({"action":"disable","name":"official-child"})).is_err());
        call(json!({"action":"disable","name":"official-parent"})).unwrap();
        call(json!({"action":"baseline","names":["official-parent"]})).unwrap();
        assert!(
            !RuntimeConfig::load(&config_dir).unwrap().projects["first"]
                .skills
                .contains(&"official-parent".into())
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn set_default_changes_future_defaults_without_rewriting_existing_projects() {
        let root = std::env::temp_dir().join(format!("skill-default-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("instance");
        let source = root.join("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("SKILL.md"),
            "---\nname: future-default\ndescription: fixture\n---\n",
        )
        .unwrap();
        install(
            &config_dir,
            "future-default",
            &source,
            "https://example.test/future-default",
            "commit-one",
        )
        .unwrap();
        let mut config = RuntimeConfig::default();
        config.projects.insert(
            "existing".into(),
            crate::core::runtime_config::ProjectConfig {
                execution_target: None,
                repository: "/owner/existing".into(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: vec![],
                disabled_skills: vec![],
            },
        );
        config.save(&config_dir).unwrap();

        assert_eq!(
            set_default(&config_dir, "future-default", true).unwrap()["changed"],
            true
        );
        let after = RuntimeConfig::load(&config_dir).unwrap();
        assert!(after.default_skills.contains(&"future-default".into()));
        assert!(
            !after.projects["existing"]
                .skills
                .contains(&"future-default".into())
        );

        assert_eq!(
            set_default(&config_dir, "future-default", false).unwrap()["changed"],
            true
        );
        let after = RuntimeConfig::load(&config_dir).unwrap();
        assert!(!after.default_skills.contains(&"future-default".into()));
        assert!(after.projects["existing"].skills.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn intact_import_update_and_membership_preserve_lease_resources() {
        let root = std::env::temp_dir().join(format!("developer-skills-{}", uuid::Uuid::new_v4()));
        let source = root.join("upstream");
        let config_dir = root.join("instance");
        fs::create_dir_all(source.join("references")).unwrap();
        fs::write(
            source.join("SKILL.md"),
            "---\nname: example\ndescription: verified fixture\n---\nSee references/details.md",
        )
        .unwrap();
        fs::write(
            source.join("references/details.md"),
            "original nested reference",
        )
        .unwrap();
        let mut config = RuntimeConfig::default();
        config.projects.insert(
            "project".into(),
            crate::core::runtime_config::ProjectConfig {
                execution_target: None,
                disabled_skills: Vec::new(),
                repository: root.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: vec![],
            },
        );
        config.save(&config_dir).unwrap();
        install(
            &config_dir,
            "example",
            &source,
            "https://example.test/official",
            "commit-one",
        )
        .unwrap();
        assert!(
            install(
                &config_dir,
                "example",
                &source,
                "https://example.test/official",
                "duplicate-install",
            )
            .is_err()
        );
        let call = |args: Value| manage(&config_dir, "project", args.as_object().unwrap());
        call(json!({"action":"enable","name":"example"})).unwrap();
        let before = RuntimeConfig::load(&config_dir).unwrap();
        let lease = snapshot(&config_dir, &before.projects["project"].skills).unwrap();
        assert_eq!(
            read(&lease["example"], "references/details.md").unwrap(),
            "original nested reference"
        );
        fs::write(source.join("references/details.md"), "updated reference").unwrap();
        assert!(
            update(
                &config_dir,
                "example",
                &source,
                "https://other.example.test/official",
                "wrong-source",
            )
            .is_err()
        );
        update(
            &config_dir,
            "example",
            &source,
            "https://example.test/official",
            "commit-two",
        )
        .unwrap();
        call(json!({"action":"disable","name":"example"})).unwrap();
        assert_eq!(
            read(&lease["example"], "references/details.md").unwrap(),
            "original nested reference"
        );
        assert!(
            snapshot(
                &config_dir,
                &RuntimeConfig::load(&config_dir).unwrap().projects["project"].skills
            )
            .unwrap()
            .is_empty()
        );
        call(json!({"action":"enable","name":"example"})).unwrap();
        let reopened = snapshot(
            &config_dir,
            &RuntimeConfig::load(&config_dir).unwrap().projects["project"].skills,
        )
        .unwrap();
        assert_eq!(
            read(&reopened["example"], "references/details.md").unwrap(),
            "updated reference"
        );
        assert!(read(&lease["example"], "../escape").is_err());
        assert!(
            import(
                &config_dir,
                "engineering-workflow",
                &source,
                "https://example.test/official",
                "bad"
            )
            .is_err()
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&source, source.join("loop")).unwrap();
            assert!(
                import(
                    &config_dir,
                    "cycle",
                    &source,
                    "https://example.test/official",
                    "bad"
                )
                .is_err()
            );
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn uninstall_protects_dependencies_and_reconciles_only_imported_aliases() {
        let root = std::env::temp_dir().join(format!("skill-uninstall-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("instance");
        let solo_source = root.join("solo");
        let child_source = root.join("child");
        let parent_source = root.join("parent");
        let unmanaged = config_dir.join(SKILLS_DIR).join("manual");
        for source in [&solo_source, &child_source, &parent_source] {
            fs::create_dir_all(source).unwrap();
        }
        fs::write(
            solo_source.join("SKILL.md"),
            "---\nname: solo\ndescription: removable\n---\nsolo",
        )
        .unwrap();
        fs::write(
            child_source.join("SKILL.md"),
            "---\nname: child\ndescription: dependency\n---\nchild",
        )
        .unwrap();
        fs::write(
            parent_source.join("SKILL.md"),
            "---\nname: parent\ndescription: parent\n---\nUse ../child/SKILL.md",
        )
        .unwrap();
        let solo_origin = import(
            &config_dir,
            "solo",
            &solo_source,
            "https://example.test/solo",
            "v1",
        )
        .unwrap();
        for (alias, source) in [("child", &child_source), ("parent", &parent_source)] {
            import(
                &config_dir,
                alias,
                source,
                "https://example.test/dependency-set",
                "v1",
            )
            .unwrap();
        }
        fs::create_dir_all(&unmanaged).unwrap();
        fs::write(
            unmanaged.join("SKILL.md"),
            "---\nname: manual\ndescription: unmanaged\n---\nmanual",
        )
        .unwrap();

        let mut config = RuntimeConfig {
            default_skills: vec!["solo".into()],
            ..RuntimeConfig::default()
        };
        config.projects.insert(
            "project".into(),
            crate::core::runtime_config::ProjectConfig {
                execution_target: None,
                repository: "/repo".into(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: vec!["solo".into(), "parent".into(), "child".into()],
                disabled_skills: vec![],
            },
        );
        config.projects.insert(
            "disabled".into(),
            crate::core::runtime_config::ProjectConfig {
                execution_target: None,
                repository: "/disabled".into(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: vec![],
                disabled_skills: vec!["solo".into()],
            },
        );
        config.save(&config_dir).unwrap();

        let call = |args: Value| manage(&config_dir, "project", args.as_object().unwrap());
        assert!(call(json!({"action":"uninstall","name":"engineering-workflow"})).is_err());
        assert!(call(json!({"action":"uninstall","name":"manual"})).is_err());
        assert!(call(json!({"action":"uninstall","name":"child"})).is_err());

        let old_lease = snapshot(&config_dir, &["solo".into()]).unwrap();
        let old_package = old_lease["solo"].clone();
        let result = call(json!({"action":"uninstall","name":"solo"})).unwrap();
        assert_eq!(result["changed"], true);
        assert!(!config_dir.join(SKILLS_DIR).join("solo").exists());
        assert!(old_package.exists());
        assert_eq!(
            old_package,
            fs::canonicalize(
                config_dir
                    .join("skill-packages")
                    .join("solo")
                    .join(solo_origin["sha256"].as_str().unwrap())
            )
            .unwrap()
        );
        assert!(
            read(&old_lease["solo"], "SKILL.md")
                .unwrap()
                .contains("removable")
        );

        let after = RuntimeConfig::load(&config_dir).unwrap();
        assert!(!after.default_skills.contains(&"solo".into()));
        assert!(!after.projects["project"].skills.contains(&"solo".into()));
        assert!(
            !after.projects["disabled"]
                .disabled_skills
                .contains(&"solo".into())
        );
        assert!(after.projects["project"].skills.contains(&"parent".into()));
        assert!(after.projects["project"].skills.contains(&"child".into()));

        fs::remove_dir_all(root).unwrap();
    }
}
