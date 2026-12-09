//! First-class Workspace identity and durable ephemeral workspace registry.
//!
//! Project registration and Workspace identity are deliberately separate authorities. Repository
//! workspaces inherit a stable identity from the Project unless an explicit identity was preserved
//! by promotion. Ephemeral workspaces are durable non-Git roots registered directly in runtime.json.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::core::runtime_config::{EphemeralWorkspaceConfig, ProjectConfig, RuntimeConfig};
use crate::execution_target::ExecutionTargetConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WorkspaceKind {
    Repository,
    Ephemeral,
}

#[derive(Clone, Debug)]
pub(crate) struct Workspace {
    pub id: String,
    pub kind: WorkspaceKind,
    pub root: PathBuf,
    pub branch: Option<String>,
    pub project_repository: Option<PathBuf>,
    pub project: Option<String>,
    pub source_identity: Option<String>,
    pub title: String,
    pub instructions: String,
    pub execution_target: Option<ExecutionTargetConfig>,
}

impl Workspace {
    pub(crate) fn verify_branch(&self) -> Result<()> {
        if let Some(expected) = &self.branch {
            let actual = git(&self.root, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
            if &actual != expected {
                bail!("branch workspace is bound to {expected:?}, but is on {actual:?}; restore the assigned branch or reopen before further mutation");
            }
        }
        Ok(())
    }

    pub(crate) fn is_repository(&self) -> bool {
        self.kind == WorkspaceKind::Repository
    }

    pub(crate) fn project(&self) -> Option<&str> {
        self.project.as_deref()
    }

    pub(crate) fn source_identity(&self) -> Option<&str> {
        self.source_identity.as_deref()
    }

    pub(crate) fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            self.project.as_deref().unwrap_or("Ephemeral workspace")
        } else {
            &self.title
        }
    }
}

fn sha256_hex(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn repository_workspace_id(project: &str, config: &ProjectConfig) -> Result<String> {
    if let Some(id) = config.workspace_id.as_deref() {
        validate_id(id)?;
        return Ok(id.to_string());
    }
    Ok(format!(
        "repository-{}",
        sha256_hex(format!("developer-project:{project}").as_bytes())
    ))
}

pub(crate) fn validate_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 96
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        bail!("workspace identity is invalid");
    }
    Ok(())
}

pub(crate) fn repository(config_dir: &Path, project: &str, root: &Path) -> Result<Workspace> {
    let config = RuntimeConfig::load(config_dir)?;
    let project_config = config
        .projects
        .get(project)
        .with_context(|| format!("project {project:?} is unavailable"))?;
    let canonical = fs::canonicalize(root)
        .with_context(|| format!("workspace root {} is unavailable", root.display()))?;
    let registered = fs::canonicalize(&project_config.repository)
        .with_context(|| format!("project {project:?} repository is unavailable"))?;
    if canonical != registered {
        bail!("repository workspace root does not match its Project registration");
    }
    Ok(Workspace {
        id: repository_workspace_id(project, project_config)?,
        kind: WorkspaceKind::Repository,
        root: canonical.clone(),
        branch: None,
        project_repository: Some(canonical),
        project: Some(project.to_string()),
        source_identity: Some(project.to_string()),
        title: project.to_string(),
        instructions: project_config.instructions.clone(),
        execution_target: project_config.execution_target.clone(),
    })
}

fn managed_ephemeral_root(config_dir: &Path, id: &str) -> Result<PathBuf> {
    validate_id(id)?;
    Ok(crate::resource_resolver::Resolver::new(config_dir)
        .workspaces_state()?
        .path
        .join(id)
        .join("root"))
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git").current_dir(root).args(args).output()?;
    if !output.status.success() {
        bail!("Git workspace operation failed: {}", String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn common_directory(root: &Path) -> Result<PathBuf> {
    Ok(fs::canonicalize(git(root, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?)?)
}

pub(crate) fn branch_workspace_id(project_id: &str, branch: &str) -> String {
    format!("repository-branch-{}", sha256_hex(format!("{project_id}\0{branch}").as_bytes()))
}

pub(crate) fn requested_id(workspace: &Workspace, branch: Option<&str>) -> String {
    match branch {
        Some(branch) if git(&workspace.root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok().as_deref() != Some(branch) => branch_workspace_id(&workspace.id, branch),
        _ => workspace.id.clone(),
    }
}

fn worktrees(root: &Path) -> Result<Vec<(PathBuf, Option<String>)>> {
    let output = git(root, &["worktree", "list", "--porcelain", "-z"])?;
    let mut result = Vec::new();
    for field in output.split('\0') {
        if let Some(path) = field.strip_prefix("worktree ") {
            result.push((PathBuf::from(path), None));
        } else if let Some(branch) = field.strip_prefix("branch refs/heads/") {
            if let Some(entry) = result.last_mut() {
                entry.1 = Some(branch.to_owned());
            }
        }
    }
    Ok(result)
}

fn validate_branch_root(project: &Path, root: &Path, branch: &str) -> Result<()> {
    if fs::canonicalize(root)? != root || common_directory(root)? != common_directory(project)? {
        bail!("managed branch worktree does not match the registered Project Git repository");
    }
    if git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])? != branch {
        bail!("managed worktree is not on its assigned branch {branch:?}; no automatic repair was performed");
    }
    Ok(())
}

/// Native linked worktrees preserve dirty state and remain registered after lease close.
pub(crate) fn repository_branch(config_dir: &Path, project: &str, root: &Path, branch: Option<&str>, base_ref: Option<&str>) -> Result<Workspace> {
    let mut workspace = repository(config_dir, project, root)?;
    let Some(branch) = branch else {
        if base_ref.is_some() { bail!("base_ref requires an explicit branch"); }
        return Ok(workspace);
    };
    if git(root, &["check-ref-format", "--branch", branch])? != branch {
        bail!("branch must be an exact local branch name");
    }
    let reference = format!("refs/heads/{branch}");
    let exists = Command::new("git").current_dir(root).args(["show-ref", "--verify", "--quiet", &reference]).status()?.success();
    if exists && base_ref.is_some() { bail!("base_ref is only valid when creating a missing local branch"); }
    if !exists && base_ref.is_none() { bail!("missing local branch {branch:?} requires an explicit base_ref"); }
    crate::git_rules::load(root)?.check_branch(root, branch, if exists { None } else { base_ref })?;
    workspace.branch = Some(branch.to_owned());
    if git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok().as_deref() == Some(branch) {
        return Ok(workspace);
    }
    workspace.id = branch_workspace_id(&workspace.id, branch);
    let managed = managed_ephemeral_root(config_dir, &workspace.id)?;
    for (path, checked_out) in worktrees(root)? {
        if checked_out.as_deref() == Some(branch) && fs::canonicalize(&path).ok().as_ref() != Some(&managed) {
            bail!("branch {branch:?} is already checked out in another Git worktree; it will not be taken over");
        }
    }
    if managed.exists() {
        validate_branch_root(root, &managed, branch)?;
    } else {
        fs::create_dir_all(managed.parent().context("managed workspace parent missing")?)?;
        let destination = managed.to_str().context("managed worktree path is not UTF-8")?;
        if exists {
            git(root, &["worktree", "add", destination, branch])?;
        } else {
            let base = base_ref.expect("missing branch base checked above");
            let remote_refs = git(root, &["for-each-ref", "--format=%(refname)", "refs/remotes"])?;
            let matches: Vec<_> = remote_refs.lines().filter(|name| name.ends_with(&format!("/{branch}"))).collect();
            if !matches.is_empty() && !matches.iter().any(|name| *name == base || name.strip_prefix("refs/remotes/") == Some(base)) {
                bail!("remote-tracking branch {branch:?} exists; supply that remote-tracking ref explicitly as base_ref");
            }
            let commit = git(root, &["rev-parse", "--verify", "--end-of-options", &format!("{base}^{{commit}}")])?;
            git(root, &["worktree", "add", "-b", branch, destination, &commit])?;
        }
        validate_branch_root(root, &managed, branch)?;
    }
    workspace.root = managed;
    Ok(workspace)
}

/// Owner views enumerate existing validated Workspaces; model history remains lease-scoped.
pub(crate) fn project_roots(config_dir: &Path, project: &str, root: &Path) -> Result<Vec<(PathBuf, Option<String>)>> {
    let canonical = repository(config_dir, project, root)?;
    let mut roots = vec![(canonical.root.clone(), git(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]).ok())];
    if !root.join(".git").exists() { return Ok(roots); }
    let state = crate::resource_resolver::Resolver::new(config_dir).workspaces_state()?.path;
    for (path, branch) in worktrees(root)? {
        let Some(branch) = branch else { continue; };
        let id = branch_workspace_id(&canonical.id, &branch);
        if path != state.join(&id).join("root") { continue; }
        validate_branch_root(root, &path, &branch)?;
        roots.push((path, Some(branch)));
    }
    Ok(roots)
}

pub(crate) fn has_managed_branches(config_dir: &Path, root: &Path) -> Result<bool> {
    if !root.join(".git").exists() { return Ok(false); }
    let state = crate::resource_resolver::Resolver::new(config_dir).workspaces_state()?.path;
    Ok(worktrees(root)?.into_iter().any(|(path, _)| {
        path.file_name().is_some_and(|name| name == "root")
            && path.parent().is_some_and(|parent| parent.parent() == Some(state.as_path())
                && parent.file_name().and_then(|id| id.to_str()).is_some_and(|id| id.starts_with("repository-branch-") && validate_id(id).is_ok()))
    }))
}

const EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES: u64 = 1024 * 1024 * 1024;

fn bounded_tree_size(root: &Path, max_bytes: u64) -> Result<Option<u64>> {
    let mut total = 0u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                pending.push(entry.path());
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            total = total.saturating_add(entry.metadata()?.len());
            if total > max_bytes {
                return Ok(None);
            }
        }
    }
    Ok(Some(total))
}

fn preflight_ephemeral_storage_with_available(root: &Path, available_bytes: u64) -> Result<()> {
    if available_bytes < EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES {
        bail!(
            "Ephemeral Workspace storage preflight requires at least {} bytes free; only {available_bytes} bytes are available",
            EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES
        );
    }
    let current_budget =
        available_bytes.saturating_sub(EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES);
    if bounded_tree_size(root, current_budget)?.is_none() {
        bail!(
            "Ephemeral Workspace storage preflight requires free space for the current workspace plus a {} byte safety reserve",
            EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES
        );
    }
    Ok(())
}

pub(crate) fn preflight_ephemeral_mutation(workspace: &Workspace) -> Result<()> {
    if workspace.kind != WorkspaceKind::Ephemeral {
        return Ok(());
    }
    let available = crate::platform::available_space(&workspace.root)?;
    preflight_ephemeral_storage_with_available(&workspace.root, available)
}

fn preflight_new_ephemeral_root(base: &Path) -> Result<()> {
    let available = crate::platform::available_space(base)?;
    if available < EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES {
        bail!(
            "Ephemeral Workspace storage preflight requires at least {} bytes free; only {available} bytes are available",
            EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES
        );
    }
    Ok(())
}

fn resolve_ephemeral_root(
    config_dir: &Path,
    id: &str,
    entry: &EphemeralWorkspaceConfig,
) -> Result<PathBuf> {
    let managed = managed_ephemeral_root(config_dir, id)?;
    let candidate = if managed.is_dir() {
        managed
    } else {
        PathBuf::from(&entry.root)
    };
    let root = fs::canonicalize(&candidate).with_context(|| {
        format!(
            "ephemeral workspace root {} is unavailable",
            candidate.display()
        )
    })?;
    if !root.is_dir() {
        bail!("ephemeral workspace root is not a directory");
    }
    Ok(root)
}

pub(crate) fn ephemeral(config_dir: &Path, id: &str) -> Result<Workspace> {
    let (workspace, archived) = ephemeral_any(config_dir, id)?;
    if archived {
        bail!("ephemeral workspace is archived");
    }
    Ok(workspace)
}

pub(crate) fn ephemeral_any(config_dir: &Path, id: &str) -> Result<(Workspace, bool)> {
    validate_id(id)?;
    let mut config = RuntimeConfig::load(config_dir)?;
    let entry = config
        .ephemeral_workspaces
        .get(id)
        .cloned()
        .context("ephemeral workspace is not registered")?;
    let workspace = ephemeral_from_entry(config_dir, id, &entry)?;
    let resolved = workspace.root.to_string_lossy().into_owned();
    if resolved != entry.root {
        config
            .ephemeral_workspaces
            .get_mut(id)
            .expect("workspace entry was loaded above")
            .root = resolved;
        config.save(config_dir)?;
    }
    Ok((workspace, entry.archived))
}

fn ephemeral_from_entry(
    config_dir: &Path,
    id: &str,
    entry: &EphemeralWorkspaceConfig,
) -> Result<Workspace> {
    let root = resolve_ephemeral_root(config_dir, id, entry)?;
    Ok(Workspace {
        id: id.to_string(),
        kind: WorkspaceKind::Ephemeral,
        root,
        branch: None,
        project_repository: None,
        project: None,
        source_identity: None,
        title: entry.title.clone(),
        instructions: entry.instructions.clone(),
        execution_target: entry.execution_target.clone(),
    })
}

pub(crate) fn create_ephemeral(config_dir: &Path, title: Option<&str>) -> Result<Workspace> {
    let mut config = RuntimeConfig::load_or_default(config_dir)?;
    let id = uuid::Uuid::new_v4().to_string();
    validate_id(&id)?;
    let base = crate::resource_resolver::Resolver::new(config_dir)
        .workspaces_state()?
        .path;
    fs::create_dir_all(&base)?;
    preflight_new_ephemeral_root(&base)?;
    let root = base.join(&id).join("root");
    fs::create_dir_all(&root)?;
    let canonical = fs::canonicalize(&root)?;

    let title = title.unwrap_or("").trim();
    if title.chars().any(char::is_control) {
        let _ = fs::remove_dir_all(base.join(&id));
        bail!("workspace title contains control characters");
    }

    let entry = EphemeralWorkspaceConfig {
        root: canonical.to_string_lossy().into_owned(),
        archived: false,
        title: title.to_string(),
        instructions: String::new(),
        execution_target: None,
    };
    config
        .ephemeral_workspaces
        .insert(id.clone(), entry.clone());
    if let Err(error) = config.save(config_dir) {
        let _ = fs::remove_dir_all(base.join(&id));
        return Err(error);
    }
    ephemeral_from_entry(config_dir, &id, &entry)
}

pub(crate) fn list(config_dir: &Path) -> Result<Vec<serde_json::Value>> {
    let mut config = RuntimeConfig::load_or_default(config_dir)?;
    let mut workspaces = Vec::new();
    for (project, entry) in &config.projects {
        let id = repository_workspace_id(project, entry)?;
        workspaces.push(serde_json::json!({
            "workspace": id,
            "kind": "repository",
            "project": project,
            "root": entry.repository,
            "archived": false,
        }));
    }
    let ids = config
        .ephemeral_workspaces
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let mut changed = false;
    for id in ids {
        let entry = config
            .ephemeral_workspaces
            .get(&id)
            .cloned()
            .expect("workspace id came from this map");
        let root = resolve_ephemeral_root(config_dir, &id, &entry)?;
        let resolved = root.to_string_lossy().into_owned();
        if resolved != entry.root {
            config
                .ephemeral_workspaces
                .get_mut(&id)
                .expect("workspace entry was loaded above")
                .root = resolved.clone();
            changed = true;
        }
        workspaces.push(serde_json::json!({
            "workspace": id,
            "kind": "ephemeral",
            "title": entry.title,
            "root": resolved,
            "archived": entry.archived,
        }));
    }
    if changed {
        config.save(config_dir)?;
    }
    workspaces.sort_by(|left, right| {
        left["workspace"]
            .as_str()
            .unwrap_or_default()
            .cmp(right["workspace"].as_str().unwrap_or_default())
    });
    Ok(workspaces)
}

pub(crate) fn archive(config_dir: &Path, id: &str) -> Result<()> {
    validate_id(id)?;
    let mut config = RuntimeConfig::load(config_dir)?;
    let entry = config
        .ephemeral_workspaces
        .get_mut(id)
        .context("ephemeral workspace is not registered")?;
    entry.archived = true;
    config.save(config_dir)
}

pub(crate) fn delete(config_dir: &Path, id: &str) -> Result<()> {
    validate_id(id)?;
    let mut config = RuntimeConfig::load(config_dir)?;
    let entry = config
        .ephemeral_workspaces
        .get(id)
        .cloned()
        .context("ephemeral workspace is not registered")?;
    let root = resolve_ephemeral_root(config_dir, id, &entry)?;
    config.ephemeral_workspaces.remove(id);
    config.save(config_dir)?;

    let key = sha256_hex(id.as_bytes());
    if let Some(parent) = root.parent() {
        if parent.file_name().and_then(|name| name.to_str()) == Some(id) {
            let _ = fs::remove_dir_all(parent);
        } else {
            let _ = fs::remove_dir_all(&root);
        }
    }
    let _ = fs::remove_dir_all(config_dir.join("activity").join(&key));
    let jobs_root = crate::resource_resolver::Resolver::new(config_dir)
        .jobs_state()?
        .path;
    let _ = fs::remove_dir_all(jobs_root.join(&key));
    Ok(())
}

pub(crate) fn id_for_root(config_dir: &Path, root: &Path) -> Result<String> {
    let canonical = fs::canonicalize(root)
        .with_context(|| format!("workspace root {} is unavailable", root.display()))?;
    let config = RuntimeConfig::load(config_dir)?;

    for (id, entry) in &config.ephemeral_workspaces {
        if fs::canonicalize(&entry.root).ok().as_ref() == Some(&canonical) {
            validate_id(id)?;
            return Ok(id.clone());
        }
    }
    let mut matched = None;
    for (project, entry) in &config.projects {
        if fs::canonicalize(&entry.repository).ok().as_ref() == Some(&canonical) {
            if matched.is_some() {
                bail!("workspace root is registered by multiple Projects");
            }
            matched = Some(repository_workspace_id(project, entry)?);
        }
    }
    if let Some(id) = matched { return Ok(id); }
    let state = crate::resource_resolver::Resolver::new(config_dir).workspaces_state()?.path;
    if canonical.file_name().is_some_and(|name| name == "root") {
        if let Some(parent) = canonical.parent().filter(|parent| parent.parent() == Some(state.as_path())) {
            if let Some(id) = parent.file_name().and_then(|id| id.to_str()).filter(|id| id.starts_with("repository-branch-")) {
                validate_id(id)?;
                let branch = git(&canonical, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
                for (project, entry) in &config.projects {
                    if branch_workspace_id(&repository_workspace_id(project, entry)?, &branch) == id {
                        let project_root = fs::canonicalize(&entry.repository)?;
                        validate_branch_root(&project_root, &canonical, &branch)?;
                        return Ok(id.to_owned());
                    }
                }
            }
        }
    }
    bail!("workspace root is not registered")
}

pub(crate) fn state_key(config_dir: &Path, root: &Path) -> Result<String> {
    Ok(state_key_for_id(&id_for_root(config_dir, root)?))
}

pub(crate) fn state_key_for_id(id: &str) -> String {
    sha256_hex(id.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::runtime_config::RuntimeConfig;

    fn fixture() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "developer-workspace-fixture-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn branch_workspace_worktrees_validate_identity_refs_and_preserved_state() {
        let root = fixture();
        let config_dir = root.join("config");
        let project_root = root.join("project");
        fs::create_dir_all(&project_root).unwrap();
        let run = |root: &Path, args: &[&str]| {
            let output = Command::new("git").current_dir(root)
                .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@localhost"])
                .args(args).output().unwrap();
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        run(&project_root, &["init", "--quiet", "--initial-branch=main"]);
        run(&project_root, &["commit", "--quiet", "--allow-empty", "-m", "Fixture"]);
        let mut config = RuntimeConfig::default();
        config.projects.insert("Project".into(), ProjectConfig {
            repository: project_root.to_string_lossy().into_owned(), workspace_id: None,
            visible: true, instructions: String::new(), execution_target: None,
        });
        config.save(&config_dir).unwrap();
        let legacy = repository(&config_dir, "Project", &project_root).unwrap();
        let canonical = repository_branch(&config_dir, "Project", &project_root, Some("main"), None).unwrap();
        assert_eq!(legacy.id, canonical.id);
        assert_eq!(legacy.root, canonical.root);
        for (branch, base) in [("missing", None), ("missing", Some("not-a-ref")), ("../escape", Some("main")), ("main", Some("main")), ("@{-1}", Some("main"))] {
            assert!(repository_branch(&config_dir, "Project", &project_root, Some(branch), base).is_err(), "{branch:?} {base:?}");
        }
        assert!(repository_branch(&config_dir, "Project", &project_root, None, Some("main")).is_err());
        fs::write(project_root.join("inherited.txt"), "canonical dirty").unwrap();
        let a = repository_branch(&config_dir, "Project", &project_root, Some("feature/a"), Some("main")).unwrap();
        assert!(!a.root.join("inherited.txt").exists());
        assert_ne!(a.id, legacy.id);
        assert!(!a.root.to_string_lossy().contains("feature/a"));
        assert_eq!(id_for_root(&config_dir, &a.root).unwrap(), a.id);
        assert_eq!(id_for_root(&config_dir, &legacy.root).unwrap(), legacy.id);
        fs::write(a.root.join("dirty.txt"), "preserved").unwrap();
        let reopened = repository_branch(&config_dir, "Project", &project_root, Some("feature/a"), None).unwrap();
        assert_eq!(reopened.id, a.id);
        assert_eq!(reopened.root, a.root);
        assert_eq!(fs::read_to_string(reopened.root.join("dirty.txt")).unwrap(), "preserved");
        assert_eq!(common_directory(&a.root).unwrap(), common_directory(&project_root).unwrap());
        assert!(has_managed_branches(&config_dir, &project_root).unwrap());
        // Existing local branches and externally checked-out branches are not reinterpreted.
        assert!(repository_branch(&config_dir, "Project", &project_root, Some("feature/a"), Some("main")).is_err());
        let external = root.join("external");
        run(&project_root, &["worktree", "add", "-b", "external", external.to_str().unwrap(), "main"]);
        assert!(repository_branch(&config_dir, "Project", &project_root, Some("external"), None).is_err());
        run(&project_root, &["update-ref", "refs/remotes/origin/remote-only", "HEAD"]);
        assert!(repository_branch(&config_dir, "Project", &project_root, Some("remote-only"), Some("main")).is_err());
        repository_branch(&config_dir, "Project", &project_root, Some("remote-only"), Some("origin/remote-only")).unwrap();
        // A preserved deterministic root on the wrong branch is never silently repaired.
        run(&a.root, &["checkout", "-b", "drift"]);
        assert!(a.verify_branch().is_err());
        assert!(repository_branch(&config_dir, "Project", &project_root, Some("feature/a"), None).is_err());
        assert!(id_for_root(&config_dir, &a.root).is_err());
        run(&a.root, &["checkout", "feature/a"]);
        // Even a matching branch name cannot substitute a different Git common directory.
        let wrong_id = branch_workspace_id(&legacy.id, "wrong-common");
        let wrong = managed_ephemeral_root(&config_dir, &wrong_id).unwrap();
        fs::create_dir_all(&wrong).unwrap();
        run(&wrong, &["init", "--quiet", "--initial-branch=wrong-common"]);
        run(&wrong, &["commit", "--quiet", "--allow-empty", "-m", "Other repository"]);
        assert!(repository_branch(&config_dir, "Project", &project_root, Some("wrong-common"), Some("main")).is_err());
        assert!(id_for_root(&config_dir, &wrong).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repository_identity_does_not_depend_on_physical_path() {
        let config = ProjectConfig {
            repository: "D:/first".into(),
            workspace_id: None,
            visible: true,
            instructions: String::new(),
            execution_target: None,
        };
        let first = repository_workspace_id("Alpha", &config).unwrap();
        let mut relocated = config.clone();
        relocated.repository = "E:/relocated".into();
        assert_eq!(first, repository_workspace_id("Alpha", &relocated).unwrap());
    }

    #[test]
    fn repository_workspaces_are_isolated_by_stable_identity() {
        let root = fixture();
        let config_dir = root.join("config");
        let repository_a = root.join("repo-a");
        let repository_b = root.join("repo-b");
        fs::create_dir_all(&repository_a).unwrap();
        fs::create_dir_all(&repository_b).unwrap();

        let mut config = RuntimeConfig::default();
        for (name, repository) in [("A", &repository_a), ("B", &repository_b)] {
            config.projects.insert(
                name.into(),
                ProjectConfig {
                    repository: fs::canonicalize(repository)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    workspace_id: None,
                    visible: true,
                    instructions: String::new(),
                    execution_target: None,
                },
            );
        }
        config.save(&config_dir).unwrap();

        let a = repository(&config_dir, "A", &repository_a).unwrap();
        let b = repository(&config_dir, "B", &repository_b).unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(
            state_key(&config_dir, &a.root).unwrap(),
            state_key(&config_dir, &b.root).unwrap()
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ephemeral_workspaces_are_durable_and_isolated() {
        let root = fixture();
        let config_dir = root.join("config");
        RuntimeConfig::default().save(&config_dir).unwrap();

        let first = create_ephemeral(&config_dir, Some("X")).unwrap();
        let second = create_ephemeral(&config_dir, Some("Y")).unwrap();
        assert_ne!(first.id, second.id);
        assert_ne!(first.root, second.root);
        fs::write(first.root.join("resume-marker.txt"), b"durable").unwrap();
        drop(RuntimeConfig::load(&config_dir).unwrap());
        let resumed = ephemeral(&config_dir, &first.id).unwrap();
        assert_eq!(resumed.root, first.root);
        assert_eq!(
            fs::read(resumed.root.join("resume-marker.txt")).unwrap(),
            b"durable"
        );
        assert!(resumed.project.is_none());
        assert_eq!(
            ephemeral(&config_dir, &second.id).unwrap().root,
            second.root
        );
        assert_ne!(
            state_key(&config_dir, &first.root).unwrap(),
            state_key(&config_dir, &second.root).unwrap()
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ephemeral_storage_preflight_requires_current_size_plus_reserve() {
        let root = fixture();
        let workspace = root.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        fs::write(workspace.join("payload.bin"), vec![0u8; 4096]).unwrap();

        assert!(
            preflight_ephemeral_storage_with_available(
                &workspace,
                EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES + 4095,
            )
            .is_err()
        );
        preflight_ephemeral_storage_with_available(
            &workspace,
            EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES + 4096,
        )
        .unwrap();

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ephemeral_storage_preflight_rejects_low_free_space_before_workspace_growth() {
        let root = fixture();
        fs::create_dir_all(&root).unwrap();

        let failure = preflight_ephemeral_storage_with_available(
            &root,
            EPHEMERAL_WORKSPACE_FREE_SPACE_RESERVE_BYTES - 1,
        )
        .unwrap_err();
        assert!(failure.to_string().contains("requires at least"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ephemeral_workspace_resumes_after_managed_root_relocation() {
        let root = fixture();
        let config_dir = root.join("config");
        RuntimeConfig::default().save(&config_dir).unwrap();
        let original = create_ephemeral(&config_dir, Some("relocated")).unwrap();
        fs::write(original.root.join("resume-marker.txt"), b"survives-move").unwrap();

        let old_workspace_base = crate::resource_resolver::Resolver::new(&config_dir)
            .workspaces_state()
            .unwrap()
            .path;
        let relocated_base = root.join("relocated-workspaces-root");
        fs::create_dir_all(&relocated_base).unwrap();
        fs::rename(
            old_workspace_base.join(&original.id),
            relocated_base.join(&original.id),
        )
        .unwrap();

        let startup = serde_json::json!({
            "schema": 1,
            "release": crate::contract::RELEASE_VERSION,
            "resources": {
                "state.workspaces": {
                    "management": "developer",
                    "kind": "state-directory",
                    "path": relocated_base,
                }
            }
        });
        fs::write(
            config_dir.join("startup.json"),
            serde_json::to_vec_pretty(&startup).unwrap(),
        )
        .unwrap();

        let resumed = ephemeral(&config_dir, &original.id).unwrap();
        preflight_ephemeral_mutation(&resumed).unwrap();
        assert_eq!(
            fs::read(resumed.root.join("resume-marker.txt")).unwrap(),
            b"survives-move"
        );
        assert!(
            resumed
                .root
                .starts_with(fs::canonicalize(&relocated_base).unwrap())
        );
        let persisted = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(
            PathBuf::from(&persisted.ephemeral_workspaces[&original.id].root),
            resumed.root
        );
        let listed = list(&config_dir).unwrap();
        assert_eq!(
            listed
                .iter()
                .find(|item| item["workspace"] == original.id)
                .and_then(|item| item["root"].as_str()),
            Some(resumed.root.to_string_lossy().as_ref())
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn ephemeral_creation_never_falls_back_to_a_registered_repository() {
        let root = fixture();
        let config_dir = root.join("config");
        let repository = root.join("last-repository");
        fs::create_dir_all(&repository).unwrap();
        let mut config = RuntimeConfig::default();
        config.projects.insert(
            "last".into(),
            ProjectConfig {
                repository: repository.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                execution_target: None,
            },
        );
        config.save(&config_dir).unwrap();

        let ephemeral = create_ephemeral(&config_dir, Some("no repository")).unwrap();
        assert!(ephemeral.project.is_none());
        assert_ne!(ephemeral.root, fs::canonicalize(repository).unwrap());
        let workspaces_root = fs::canonicalize(
            crate::resource_resolver::Resolver::new(&config_dir)
                .workspaces_state()
                .unwrap()
                .path,
        )
        .unwrap();
        assert!(ephemeral.root.starts_with(workspaces_root));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn archive_changes_only_the_selected_ephemeral_workspace() {
        let root = fixture();
        let config_dir = root.join("config");
        RuntimeConfig::default().save(&config_dir).unwrap();
        let first = create_ephemeral(&config_dir, Some("X")).unwrap();
        let second = create_ephemeral(&config_dir, Some("Y")).unwrap();

        archive(&config_dir, &first.id).unwrap();
        assert!(ephemeral(&config_dir, &first.id).is_err());
        assert!(ephemeral(&config_dir, &second.id).is_ok());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn delete_removes_only_the_selected_workspace_scope() {
        let root = fixture();
        let config_dir = root.join("config");
        RuntimeConfig::default().save(&config_dir).unwrap();
        let first = create_ephemeral(&config_dir, Some("X")).unwrap();
        let second = create_ephemeral(&config_dir, Some("Y")).unwrap();

        let first_activity = config_dir
            .join("activity")
            .join(state_key_for_id(&first.id));
        let second_activity = config_dir
            .join("activity")
            .join(state_key_for_id(&second.id));
        fs::create_dir_all(&first_activity).unwrap();
        fs::create_dir_all(&second_activity).unwrap();
        fs::write(first_activity.join("marker"), b"first").unwrap();
        fs::write(second_activity.join("marker"), b"second").unwrap();
        let second_root_marker = second.root.join("marker");
        fs::write(&second_root_marker, b"second-root").unwrap();

        delete(&config_dir, &first.id).unwrap();

        let config = RuntimeConfig::load(&config_dir).unwrap();
        assert!(!config.ephemeral_workspaces.contains_key(&first.id));
        assert!(config.ephemeral_workspaces.contains_key(&second.id));
        assert!(!first.root.exists());
        assert!(second.root.exists());
        assert_eq!(fs::read(&second_root_marker).unwrap(), b"second-root");
        assert!(!first_activity.exists());
        assert_eq!(fs::read(second_activity.join("marker")).unwrap(), b"second");

        fs::remove_dir_all(root).unwrap();
    }
}
