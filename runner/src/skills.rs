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
const SYSTEM_OVERRIDES_DIR: &str = "system-skill-overrides";
const SYSTEM: &[&str] = &["efficient-continuous-delivery"];
const CORE: &[&str] = &["chrome-devtools", "developer-workflow"];

fn system_source_root(alias: &str) -> Option<PathBuf> {
    if !SYSTEM.contains(&alias) {
        return None;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("skills")
        .join(alias);
    path.join("SKILL.md").is_file().then_some(path)
}

pub(crate) fn system_names() -> &'static [&'static str] {
    SYSTEM
}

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

fn managed_pointer_package(
    config_dir: &Path,
    alias: &str,
    current: &Path,
) -> Result<Option<PathBuf>> {
    let metadata = match fs::symlink_metadata(current) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    if metadata.file_type().is_symlink() {
        let package =
            fs::canonicalize(current).context("installed imported Skill alias is unavailable")?;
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

fn managed_alias_package(config_dir: &Path, alias: &str) -> Result<Option<PathBuf>> {
    let current = config_dir.join(SKILLS_DIR).join(alias);
    managed_pointer_package(config_dir, alias, &current)
}

fn managed_system_override(config_dir: &Path, alias: &str) -> Result<Option<PathBuf>> {
    if !SYSTEM.contains(&alias) {
        return Ok(None);
    }
    let current = config_dir.join(SYSTEM_OVERRIDES_DIR).join(alias);
    managed_pointer_package(config_dir, alias, &current)
}

pub(crate) fn active_root(config_dir: &Path, alias: &str) -> Result<PathBuf> {
    name(alias)?;
    if let Some(package) = managed_system_override(config_dir, alias)? {
        return Ok(package);
    }
    #[cfg(windows)]
    if let Some(path) = crate::windows_release::packaged_skill_path(config_dir, alias) {
        return fs::canonicalize(path).context("packaged capability is unavailable");
    }
    if let Some(path) = system_source_root(alias) {
        return fs::canonicalize(path).context("system Skill source package is unavailable");
    }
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
    let mut selected = enabled.to_vec();
    for system in SYSTEM {
        if !selected.iter().any(|name| name.as_str() == *system) {
            selected.push((*system).to_string());
        }
    }
    let snapshot: BTreeMap<String, PathBuf> = selected
        .iter()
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
) -> Result<&'static str> {
    if SYSTEM.contains(&alias) {
        return Ok("system");
    }
    if CORE.contains(&alias) {
        return Ok("core");
    }
    let developer_managed =
        managed_alias_package(config_dir, alias)?.is_some_and(|path| path.join(ORIGIN).is_file());
    if developer_managed {
        Ok("imported")
    } else {
        bail!(
            "Skill {alias:?} has no declared package provenance; install it through the Runner Skill manager"
        )
    }
}

fn provenance(class: &str, package: Option<&PathBuf>) -> Result<Value> {
    if class == "system" {
        if let Some(path) = package {
            if path.join(ORIGIN).is_file() {
                let origin: Value = serde_json::from_slice(&fs::read(path.join(ORIGIN))?)?;
                return Ok(json!({
                    "kind":"managed-system-override",
                    "source_url":origin["source_url"],
                    "version":origin["version"],
                    "package_sha256":origin["sha256"],
                    "fallback":"release"
                }));
            }
        }
        return Ok(json!({"kind":"release"}));
    }
    Ok(match class {
        "core" => json!({"kind":"release"}),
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
        _ => bail!("unsupported Skill lifecycle class {class:?}"),
    })
}

pub(crate) fn lease_identity(config_dir: &Path, alias: &str, package: &PathBuf) -> Result<Value> {
    let class = lifecycle_class(config_dir, alias, Some(package))?;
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

pub fn inventory(config_dir: &Path) -> Result<Value> {
    let config = RuntimeConfig::load(config_dir)?;
    let installed = snapshot_paths(config_dir)?;
    let mut aliases = installed.keys().cloned().collect::<BTreeSet<_>>();
    aliases.extend(CORE.iter().map(|name| (*name).to_string()));
    aliases.extend(SYSTEM.iter().map(|name| (*name).to_string()));
    aliases.extend(config.removed_skills.iter().cloned());

    let enabled = config
        .enabled_skills
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut items = Vec::new();
    for alias in aliases {
        let package = installed.get(&alias);
        let class = lifecycle_class(config_dir, &alias, package)?;
        let removed = class != "system" && config.removed_skills.contains(&alias);
        let installed_now = !removed && (package.is_some() || class == "system");
        let enabled_now = installed_now && (class == "system" || enabled.contains(&alias));

        let dependency = package
            .map(|path| {
                dependencies(path, &installed).and_then(|deps| {
                    if enabled_now
                        && deps.values().any(|name| {
                            !enabled.contains(name) || config.removed_skills.contains(name)
                        })
                    {
                        bail!("required sibling Skill is unavailable or disabled globally");
                    }
                    Ok(deps)
                })
            })
            .transpose();
        let (dependency_complete, remediation) = match dependency {
            Ok(_) => (true, None),
            Err(error) => (false, Some(error.to_string())),
        };

        let dependents = dependent_names(config.enabled_skills.iter(), &installed, &alias)?;
        let mut allowed_actions = Vec::<&str>::new();
        let mut blocked_actions = Vec::<Value>::new();

        if class == "system" {
            if package.is_some_and(|path| path.join(ORIGIN).is_file()) {
                allowed_actions.push("update");
            } else {
                allowed_actions.push("install");
            }
            for action in ["disable", "remove", "reinstall"] {
                blocked_actions.push(blocked(
                    action,
                    "mandatory system Skill is always active; its managed content override changes only on an explicit owner request",
                ));
            }
        } else if removed {
            allowed_actions.push("reinstall");
        } else {
            if enabled_now {
                if dependents.is_empty() {
                    allowed_actions.push("disable");
                } else {
                    blocked_actions.push(blocked(
                        "disable",
                        format!("required by enabled Skill(s): {}", dependents.join(", ")),
                    ));
                }
            } else {
                allowed_actions.push("enable");
            }

            if dependents.is_empty() {
                allowed_actions.push("remove");
            } else {
                blocked_actions.push(blocked(
                    "remove",
                    format!("required by enabled Skill(s): {}", dependents.join(", ")),
                ));
            }

            if class == "imported" {
                allowed_actions.extend(["update", "reinstall"]);
            } else if class == "core" {
                allowed_actions.push("reinstall");
            }
        }

        let origin = if let Some(path) = package {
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
            "installed":installed_now,
            "enabled":enabled_now,
            "removed":removed,
            "lifecycle_class":class,
            "dependency_complete":dependency_complete,
            "origin":origin,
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
    Ok(
        json!({"skills":items,"membership_effect":"Runner-global; changes apply to new leases only"}),
    )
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
        if let Some(path) = crate::windows_release::packaged_skill_path(config_dir, alias) {
            installed.insert((*alias).to_string(), fs::canonicalize(path)?);
        }
    }
    for alias in SYSTEM {
        if let Ok(path) = active_root(config_dir, alias) {
            installed.insert((*alias).to_string(), path);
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
    let system_override = SYSTEM.contains(&alias);
    let current = if system_override {
        config_dir.join(SYSTEM_OVERRIDES_DIR).join(alias)
    } else {
        config_dir.join(SKILLS_DIR).join(alias)
    };
    let current_metadata = fs::symlink_metadata(&current).ok();
    let current_package = if system_override {
        managed_system_override(config_dir, alias)?
    } else {
        managed_alias_package(config_dir, alias)?
    };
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

fn removed_stash(config_dir: &Path, alias: &str) -> PathBuf {
    config_dir.join("removed-skills").join(alias)
}

fn set_enabled(config_dir: &Path, alias: &str, enabled: bool) -> Result<Value> {
    name(alias)?;
    if SYSTEM.contains(&alias) {
        if enabled {
            return Ok(
                json!({"changed":false,"membership_effect":"mandatory system Skill is always active for every new lease"}),
            );
        }
        bail!("mandatory system Skill cannot be disabled");
    }
    let installed = snapshot_paths(config_dir)?;
    let mut config = RuntimeConfig::load(config_dir)?;
    if config.removed_skills.contains(&alias.to_string()) {
        bail!("skill is removed; reinstall it before enabling");
    }
    if !installed.contains_key(alias) && !SYSTEM.contains(&alias) {
        bail!("skill is not installed");
    }

    let before = config.enabled_skills.clone();
    if enabled {
        for selected in closure(config_dir, &[alias.to_string()])? {
            if config.removed_skills.contains(&selected) {
                bail!("required Skill {selected:?} is removed; reinstall it first");
            }
            if !config.enabled_skills.contains(&selected) {
                config.enabled_skills.push(selected);
            }
        }
    } else {
        let dependents = dependent_names(config.enabled_skills.iter(), &installed, alias)?;
        if !dependents.is_empty() {
            bail!(
                "cannot disable a required dependency of enabled Skill(s): {}",
                dependents.join(", ")
            );
        }
        config.enabled_skills.retain(|skill| skill != alias);
    }
    let changed = config.enabled_skills != before;
    if changed {
        config.save(config_dir)?;
    }
    Ok(
        json!({"changed":changed,"membership_effect":"new leases use the Runner-global enabled Skill set; existing leases are unchanged"}),
    )
}

fn remove_skill(config_dir: &Path, alias: &str) -> Result<Value> {
    name(alias)?;
    if SYSTEM.contains(&alias) {
        bail!("mandatory system Skill cannot be removed");
    }
    let installed = snapshot_paths(config_dir)?;
    let mut config = RuntimeConfig::load(config_dir)?;
    if config.removed_skills.contains(&alias.to_string()) {
        return Ok(json!({"changed":false}));
    }
    let dependents = dependent_names(config.enabled_skills.iter(), &installed, alias)?;
    if !dependents.is_empty() {
        bail!(
            "cannot remove a required dependency of enabled Skill(s): {}",
            dependents.join(", ")
        );
    }

    config.enabled_skills.retain(|skill| skill != alias);
    if !config.removed_skills.contains(&alias.to_string()) {
        config.removed_skills.push(alias.to_string());
    }

    let current = config_dir.join(SKILLS_DIR).join(alias);
    let stash = removed_stash(config_dir, alias);
    let moved = current.exists();
    if moved {
        if let Some(parent) = stash.parent() {
            fs::create_dir_all(parent)?;
        }
        if stash.exists() {
            if stash.is_dir() {
                fs::remove_dir_all(&stash)?;
            } else {
                fs::remove_file(&stash)?;
            }
        }
        fs::rename(&current, &stash)?;
    }
    if let Err(error) = config.save(config_dir) {
        if moved {
            let _ = fs::rename(&stash, &current);
        }
        return Err(error);
    }
    Ok(
        json!({"changed":true,"membership_effect":"Skill removed from the Runner for future leases; immutable package history and existing leases are unchanged"}),
    )
}

fn reinstall_skill(config_dir: &Path, alias: &str) -> Result<Value> {
    name(alias)?;
    if SYSTEM.contains(&alias) {
        bail!("mandatory system Skill is release-owned and cannot be reinstalled independently");
    }
    let mut config = RuntimeConfig::load(config_dir)?;
    let stash = removed_stash(config_dir, alias);
    let current = config_dir.join(SKILLS_DIR).join(alias);
    let was_removed = config.removed_skills.contains(&alias.to_string());

    if stash.exists() {
        if current.exists() {
            bail!("cannot reinstall Skill because an active alias already exists");
        }
        fs::create_dir_all(current.parent().expect("skills alias has a parent"))?;
        fs::rename(&stash, &current)?;
    } else if !snapshot_paths(config_dir)?.contains_key(alias)
        && !CORE.contains(&alias)
        && !SYSTEM.contains(&alias)
    {
        bail!("removed Skill package is unavailable; install it again from its source");
    }

    config.removed_skills.retain(|skill| skill != alias);
    if !config.enabled_skills.contains(&alias.to_string()) {
        config.enabled_skills.push(alias.to_string());
    }
    config.save(config_dir)?;
    Ok(
        json!({"changed":was_removed,"membership_effect":"Skill restored and enabled globally for new leases"}),
    )
}

pub fn manage(config_dir: &Path, args: &Map<String, Value>) -> Result<Value> {
    let action = required(args, "action")?;
    let allowed: &[&str] = match action {
        "list" => &["action"],
        "install" | "update" => &["action", "name", "source_path", "source_url", "version"],
        "enable" | "disable" | "remove" | "reinstall" => &["action", "name"],
        "baseline" => &["action", "names"],
        _ => bail!("invalid manage_skills action"),
    };
    if args.keys().any(|key| !allowed.contains(&key.as_str())) {
        bail!("unexpected manage_skills argument");
    }

    match action {
        "list" => inventory(config_dir),
        "install" => {
            let alias = required(args, "name")?;
            let result = install(
                config_dir,
                alias,
                Path::new(required(args, "source_path")?),
                required(args, "source_url")?,
                required(args, "version")?,
            )?;
            let _ = set_enabled(config_dir, alias, true)?;
            Ok(result)
        }
        "update" => update(
            config_dir,
            required(args, "name")?,
            Path::new(required(args, "source_path")?),
            required(args, "source_url")?,
            required(args, "version")?,
        ),
        "remove" => remove_skill(config_dir, required(args, "name")?),
        "reinstall" => reinstall_skill(config_dir, required(args, "name")?),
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
            let mut changed = false;
            for alias in closure(config_dir, &aliases)? {
                let result = set_enabled(config_dir, &alias, true)?;
                changed |= result["changed"].as_bool().unwrap_or(false);
            }
            Ok(
                json!({"changed":changed,"membership_effect":"approved Skills are enabled globally for new leases"}),
            )
        }
        "enable" => set_enabled(config_dir, required(args, "name")?, true),
        "disable" => set_enabled(config_dir, required(args, "name")?, false),
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(root: &Path, alias: &str, body: &str) -> PathBuf {
        let path = root.join(alias);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("SKILL.md"),
            format!("---\nname: {alias}\ndescription: fixture\n---\n{body}"),
        )
        .unwrap();
        path
    }

    fn initialize(config_dir: &Path) {
        fs::create_dir_all(config_dir).unwrap();
        RuntimeConfig::default().save(config_dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn enabled_packaged_skill_uses_startup_authority_for_new_leases() {
        let root =
            std::env::temp_dir().join(format!("developer-packaged-skill-{}", uuid::Uuid::new_v4()));
        let config = root.join("instance");
        initialize(&config);
        let package = source(&root, "developer-workflow", "Packaged workflow");
        fs::write(
            config.join("startup.json"),
            serde_json::to_vec(&json!({
                "schema": 1,
                "release": crate::contract::RELEASE_VERSION,
                "resources": {
                    "skill.developer-workflow": {
                        "management": "developer", "kind": "directory", "path": package,
                        "version": crate::contract::RELEASE_VERSION
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();
        set_enabled(&config, "developer-workflow", true).unwrap();
        let enabled = RuntimeConfig::load(&config).unwrap().enabled_skills;
        let lease = snapshot(&config, &enabled).unwrap();
        let expected = fs::canonicalize(&package).unwrap();
        assert_eq!(lease["developer-workflow"], expected);
        assert_eq!(
            snapshot_paths(&config).unwrap()["developer-workflow"],
            expected
        );
        assert!(
            read(&lease["developer-workflow"], "SKILL.md")
                .unwrap()
                .contains("Packaged workflow")
        );
        assert!(!config.join(SKILLS_DIR).join("developer-workflow").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn inventory_reports_runner_global_state_without_project_membership() {
        let root =
            std::env::temp_dir().join(format!("skill-inventory-global-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        RuntimeConfig::default().save(&root).unwrap();

        let inventory = inventory(&root).unwrap();
        assert_eq!(
            inventory["membership_effect"],
            "Runner-global; changes apply to new leases only"
        );
        let encoded = serde_json::to_string(&inventory).unwrap();
        assert!(!encoded.contains("configured_for_project"));
        assert!(!encoded.contains("default_for_new_projects"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn install_disable_remove_and_reinstall_are_runner_global() {
        let root =
            std::env::temp_dir().join(format!("skill-global-lifecycle-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("instance");
        let source = source(&root, "example", "hello");
        initialize(&config_dir);

        let install_args = json!({
            "action":"install",
            "name":"example",
            "source_path":source,
            "source_url":"https://example.test/example",
            "version":"v1"
        });
        manage(&config_dir, install_args.as_object().unwrap()).unwrap();

        let after_install = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(after_install.enabled_skills, ["example"]);
        assert!(after_install.removed_skills.is_empty());
        let lease = snapshot(&config_dir, &after_install.enabled_skills).unwrap();
        assert!(lease.contains_key("example"));

        manage(
            &config_dir,
            json!({"action":"disable","name":"example"})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        let disabled = RuntimeConfig::load(&config_dir).unwrap();
        assert!(disabled.enabled_skills.is_empty());
        let disabled_snapshot = snapshot(&config_dir, &disabled.enabled_skills).unwrap();
        assert_eq!(disabled_snapshot.len(), 1);
        assert!(disabled_snapshot.contains_key("efficient-continuous-delivery"));

        manage(
            &config_dir,
            json!({"action":"remove","name":"example"})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        let removed = RuntimeConfig::load(&config_dir).unwrap();
        assert!(removed.removed_skills.contains(&"example".into()));
        assert!(!config_dir.join(SKILLS_DIR).join("example").exists());
        assert!(lease.contains_key("example"));

        manage(
            &config_dir,
            json!({"action":"reinstall","name":"example"})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        let restored = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(restored.enabled_skills, ["example"]);
        assert!(restored.removed_skills.is_empty());
        assert!(config_dir.join(SKILLS_DIR).join("example").exists());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dependency_safety_blocks_disabling_or_removing_required_global_skill() {
        let root = std::env::temp_dir().join(format!("skill-global-deps-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("instance");
        let child = source(&root, "child", "child");
        initialize(&config_dir);
        let parent = source(&root, "parent", "Use ../child/SKILL.md");

        for (alias, path) in [("child", child), ("parent", parent)] {
            manage(
                &config_dir,
                json!({
                    "action":"install",
                    "name":alias,
                    "source_path":path,
                    "source_url":"https://example.test/dependency-set",
                    "version":"v1"
                })
                .as_object()
                .unwrap(),
            )
            .unwrap();
        }

        assert!(
            manage(
                &config_dir,
                json!({"action":"disable","name":"child"})
                    .as_object()
                    .unwrap()
            )
            .is_err()
        );
        assert!(
            manage(
                &config_dir,
                json!({"action":"remove","name":"child"})
                    .as_object()
                    .unwrap()
            )
            .is_err()
        );

        manage(
            &config_dir,
            json!({"action":"disable","name":"parent"})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        manage(
            &config_dir,
            json!({"action":"disable","name":"child"})
                .as_object()
                .unwrap(),
        )
        .unwrap();
        assert!(
            RuntimeConfig::load(&config_dir)
                .unwrap()
                .enabled_skills
                .is_empty()
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn update_preserves_existing_lease_snapshot_and_new_lease_gets_new_package() {
        let root =
            std::env::temp_dir().join(format!("skill-global-update-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("instance");
        let source = source(&root, "example", "old body");
        initialize(&config_dir);

        manage(
            &config_dir,
            json!({
                "action":"install",
                "name":"example",
                "source_path":source,
                "source_url":"https://example.test/example",
                "version":"v1"
            })
            .as_object()
            .unwrap(),
        )
        .unwrap();
        let enabled = RuntimeConfig::load(&config_dir).unwrap().enabled_skills;
        let old_lease = snapshot(&config_dir, &enabled).unwrap();
        assert!(
            read(&old_lease["example"], "SKILL.md")
                .unwrap()
                .contains("old body")
        );

        fs::write(
            root.join("example").join("SKILL.md"),
            "---\nname: example\ndescription: fixture\n---\nnew body",
        )
        .unwrap();
        manage(
            &config_dir,
            json!({
                "action":"update",
                "name":"example",
                "source_path":root.join("example"),
                "source_url":"https://example.test/example",
                "version":"v2"
            })
            .as_object()
            .unwrap(),
        )
        .unwrap();

        assert!(
            read(&old_lease["example"], "SKILL.md")
                .unwrap()
                .contains("old body")
        );
        let current = RuntimeConfig::load(&config_dir).unwrap();
        let new_lease = snapshot(&config_dir, &current.enabled_skills).unwrap();
        assert!(
            read(&new_lease["example"], "SKILL.md")
                .unwrap()
                .contains("new body")
        );
        assert!(read(&new_lease["example"], "../escape").is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn delivery_guidance_system_skill_is_mandatory_and_runtime_overrideable() {
        let root =
            std::env::temp_dir().join(format!("developer-system-skill-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("instance");
        initialize(&config_dir);
        let alias = "efficient-continuous-delivery";

        let release_lease = snapshot(&config_dir, &[]).unwrap();
        assert!(release_lease.contains_key(alias));
        let listed = inventory(&config_dir).unwrap();
        let skill = listed["skills"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == alias)
            .unwrap();
        assert_eq!(skill["enabled"], true);
        assert_eq!(skill["lifecycle_class"], "system");
        assert!(skill["allowed_actions"].as_array().unwrap().contains(&json!("install")));

        let source = source(&root, alias, "owner policy v1");
        install(
            &config_dir,
            alias,
            &source,
            "https://example.test/efficient-continuous-delivery",
            "owner-1",
        )
        .unwrap();
        let managed_lease = snapshot(&config_dir, &[]).unwrap();
        assert!(read(&managed_lease[alias], "SKILL.md").unwrap().contains("owner policy v1"));

        fs::write(
            source.join("SKILL.md"),
            format!("---\nname: {alias}\ndescription: fixture\n---\nowner policy v2"),
        )
        .unwrap();
        update(
            &config_dir,
            alias,
            &source,
            "https://example.test/efficient-continuous-delivery",
            "owner-2",
        )
        .unwrap();
        let updated_lease = snapshot(&config_dir, &[]).unwrap();
        assert!(read(&updated_lease[alias], "SKILL.md").unwrap().contains("owner policy v2"));
        let listed = inventory(&config_dir).unwrap();
        let skill = listed["skills"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == alias)
            .unwrap();
        assert!(skill["allowed_actions"].as_array().unwrap().contains(&json!("update")));
        assert_eq!(skill["provenance"]["kind"], "managed-system-override");
        assert!(set_enabled(&config_dir, alias, false).is_err());
        assert!(remove_skill(&config_dir, alias).is_err());

        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn release_skill_catalog_is_tool_only() {
        assert_eq!(SYSTEM, ["efficient-continuous-delivery"]);
        assert_eq!(CORE, ["chrome-devtools", "developer-workflow"]);
    }
}
