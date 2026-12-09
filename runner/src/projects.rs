use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::Value;

use crate::contract::{
    LiteralTrue, ManageProjectsInput, ManageProjectsInputCloneRepository,
    ManageProjectsInputCreate, ManageProjectsInputFetchRepository,
    ManageProjectsInputInitializeRepository, ManageProjectsInputInspectRepository,
    ManageProjectsInputInspectRepositoryAction, ManageProjectsInputListRemoteRepositories,
    ManageProjectsInputPullRepository, ManageProjectsInputPushRepository, ManageProjectsOutput,
    ManageProjectsOutputMutation, ManageProjectsOutputMutationKind,
    ManageProjectsOutputProjectList, ManageProjectsOutputProjectListBrowser,
    ManageProjectsOutputProjectListKind, ManageProjectsOutputProjectListProjectsItem,
    ManageProjectsOutputRemoteRepositoryList, ManageProjectsOutputRemoteRepositoryListKind,
    ManageProjectsOutputRemoteRepositoryListRepositoriesItem,
    ManageProjectsOutputRepositoryInspection, ManageProjectsOutputRepositoryInspectionKind,
    ManageProjectsOutputRepositoryOperation, ManageProjectsOutputRepositoryOperationKind,
    ManageProjectsOutputRepositoryOperationOperation,
};
use crate::core::runtime_config::{ProjectConfig, RuntimeConfig};
use crate::lease::LeaseMap;
use anyhow::{Context, Result};

#[derive(Debug)]
pub enum ProjectFailure {
    ProjectNotFound,
    AmbiguousWorkingDir,
    RepositoryNotFound,
    ProjectInUse,
    InvalidConfig(String),
    ConfigurationBusy,
    Internal(anyhow::Error),
}

impl From<anyhow::Error> for ProjectFailure {
    fn from(error: anyhow::Error) -> Self {
        Self::Internal(error)
    }
}

#[derive(Debug)]
pub struct RepositorySnapshot {
    pub canonical_repository: PathBuf,
    pub project_name: String,
    pub project_source_identity: String,
    pub instructions: String,
}

fn invalid(message: impl Into<String>) -> ProjectFailure {
    ProjectFailure::InvalidConfig(message.into())
}

fn configuration_write<'a>(
    transition: &'a tokio::sync::RwLock<()>,
) -> Result<tokio::sync::RwLockWriteGuard<'a, ()>, ProjectFailure> {
    transition
        .try_write()
        .map_err(|_| ProjectFailure::ConfigurationBusy)
}

fn validate_automatic_repository_name(project: &str) -> Result<(), ProjectFailure> {
    let mut chars = project.chars();
    let Some(first) = chars.next() else {
        return Err(invalid("project must not be empty"));
    };
    let last = project.chars().last().unwrap_or(first);
    if !first.is_ascii_alphanumeric()
        || !last.is_ascii_alphanumeric()
        || !project
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
    {
        return Err(invalid(
            "project must use a safe repository name: start and end with a letter or digit and use only letters, digits, '.', '_' or '-' when working_dirs is omitted",
        ));
    }
    Ok(())
}

fn automatic_repository_destination(
    config_dir: &Path,
    project: &str,
) -> Result<PathBuf, ProjectFailure> {
    validate_automatic_repository_name(project)?;
    let root = repository_root(config_dir)?
        .map(PathBuf::from)
        .ok_or_else(|| invalid("canonical host repository root is not configured"))?;
    let metadata = std::fs::metadata(&root)
        .map_err(|_| invalid("canonical host repository root is unavailable"))?;
    if !metadata.is_dir() {
        return Err(invalid("canonical host repository root is not a directory"));
    }
    let destination = root.join(project);
    if destination.exists() {
        return Err(invalid(
            "repository destination already exists; pass working_dirs with that existing folder to onboard it",
        ));
    }
    Ok(destination)
}
const BROWSER_SERVER: &str = "chrome-devtools";
const BROWSER_SKILL: &str = "chrome-devtools";
pub const CLOUDFLARE_CREDENTIAL_ID: &str = "cloudflare.owner";
pub const GITHUB_CREDENTIAL_ID: &str = "github.owner";
const GITHUB_CREDENTIAL_PROVIDER: &str = "github";
const GITHUB_CREDENTIAL_LABEL: &str = "Developer GitHub token";

pub fn repository_root(config_dir: &Path) -> Result<Option<String>, ProjectFailure> {
    Ok(crate::execution_target::InstanceSettings::load(config_dir)?.repository_root)
}

pub fn set_repository_root(config_dir: &Path, raw: &str) -> Result<String, ProjectFailure> {
    crate::execution_target::validate_host_repository_root(raw)
        .map_err(|error| invalid(error.to_string()))?;

    let path = PathBuf::from(raw);
    let metadata =
        std::fs::metadata(&path).map_err(|_| invalid("repository root must already exist"))?;
    if !metadata.is_dir() {
        return Err(invalid("repository root must be a directory"));
    }
    let probe = path.join(format!(".developer-write-probe-{}", uuid::Uuid::new_v4()));
    std::fs::write(&probe, b"developer")
        .map_err(|_| invalid("repository root must be writable"))?;
    std::fs::remove_file(&probe)
        .map_err(|_| invalid("repository root write probe could not be removed"))?;

    #[cfg(windows)]
    let normalized = {
        let normalized = raw.trim_end_matches(['\\', '/']).to_string();
        if normalized.len() == 2 {
            format!("{normalized}\\")
        } else {
            normalized
        }
    };
    #[cfg(not(windows))]
    let normalized = if raw == "/" {
        "/".to_string()
    } else {
        raw.trim_end_matches('/').to_string()
    };
    let mut settings = crate::execution_target::InstanceSettings::load(config_dir)?;
    settings.repository_root = Some(normalized.clone());
    settings.save(config_dir)?;
    Ok(normalized)
}

pub fn github_credential_configured(config_dir: &Path) -> bool {
    crate::vault::contains(config_dir, GITHUB_CREDENTIAL_ID).unwrap_or(false)
}

pub async fn set_github_credential(config_dir: &Path, token: &str) -> Result<(), ProjectFailure> {
    let token = token.trim();
    if token.is_empty() || token.chars().any(char::is_control) {
        return Err(invalid(
            "GitHub token must be non-empty and contain no control characters",
        ));
    }
    validate_github_token(config_dir, token).await?;
    if let Some(entry) = crate::vault::list(config_dir)?
        .into_iter()
        .find(|entry| entry.id == GITHUB_CREDENTIAL_ID)
    {
        if entry.provider != GITHUB_CREDENTIAL_PROVIDER {
            return Err(invalid(
                "GitHub credential identity has a conflicting provider",
            ));
        }
        crate::vault::replace_owner_value(config_dir, GITHUB_CREDENTIAL_ID, token.as_bytes())?;
    } else {
        crate::vault::set_owner_value(
            config_dir,
            GITHUB_CREDENTIAL_ID,
            GITHUB_CREDENTIAL_PROVIDER,
            GITHUB_CREDENTIAL_LABEL,
            token.as_bytes(),
        )?;
    }
    Ok(())
}

async fn validate_github_token(config_dir: &Path, token: &str) -> Result<(), ProjectFailure> {
    let response = crate::network::client_builder(config_dir)?
        .build()
        .map_err(anyhow::Error::from)?
        .get("https://api.github.com/user/repos")
        .query(&[("per_page", "1"), ("page", "1")])
        .header(reqwest::header::USER_AGENT, "Developer")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .bearer_auth(token)
        .send()
        .await
        .map_err(anyhow::Error::from)?;
    if !response.status().is_success() {
        return Err(invalid(format!(
            "GitHub rejected the credential (HTTP {})",
            response.status().as_u16()
        )));
    }
    Ok(())
}

fn browser_supported(config_dir: &Path, config: &RuntimeConfig) -> bool {
    let local_skill = config_dir
        .join("skills")
        .join(BROWSER_SKILL)
        .join("SKILL.md")
        .is_file();
    #[cfg(windows)]
    let skill_available = {
        let browser_available = config
            .servers
            .get(BROWSER_SERVER)
            .and_then(|server| server.command.as_deref())
            .and_then(crate::windows_release::parse_logical_command)
            .filter(|(server, _)| *server == "browser")
            .and_then(|(_, activation)| {
                crate::components::read_activation(config_dir, activation).ok()
            })
            .and_then(|activation| activation.resources.get("entry").cloned())
            .is_some_and(|path| Path::new(&path).is_file())
            && crate::windows_release::chrome_stable_path(config_dir).is_ok();
        (local_skill
            || crate::windows_release::packaged_skill_path(config_dir, BROWSER_SKILL).is_some())
            && browser_available
    };
    #[cfg(not(windows))]
    let skill_available = local_skill;
    config.servers.contains_key(BROWSER_SERVER) && skill_available
}

fn browser_enabled(config: &RuntimeConfig) -> bool {
    config
        .servers
        .get(BROWSER_SERVER)
        .is_some_and(|server| server.enabled)
}

fn canonical_existing_dir(path: &str) -> Result<PathBuf, ProjectFailure> {
    let canonical = std::fs::canonicalize(path).map_err(|_| ProjectFailure::RepositoryNotFound)?;
    if !canonical.is_dir() {
        return Err(ProjectFailure::RepositoryNotFound);
    }
    Ok(canonical)
}

fn one_repository(config_dir: &Path, paths: &[String]) -> Result<PathBuf, ProjectFailure> {
    if paths.len() != 1 {
        return Err(invalid("a Developer project owns exactly one repository"));
    }
    let repository = canonical_existing_dir(&paths[0])?;
    let top = product_git_output(
        config_dir,
        &repository,
        &["rev-parse", "--show-toplevel"],
        "Git worktree validation",
    )
    .map_err(|_| invalid("repository must be an existing Git worktree root"))?;
    let canonical_top =
        canonical_existing_dir(&top).map_err(|_| invalid("Git worktree root is unavailable"))?;
    if canonical_top != repository {
        return Err(invalid("repository must be the exact Git worktree root"));
    }
    Ok(repository)
}

fn local_project_base(repository: &Path) -> String {
    let raw = repository
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("repository");
    let mut value = String::with_capacity(raw.len());
    let mut last_was_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            value.push(ch);
            last_was_dash = false;
        } else if !last_was_dash {
            value.push('-');
            last_was_dash = true;
        }
    }
    let trimmed = value.trim_matches(['-', '_']);
    if trimmed.is_empty() {
        "repository".to_string()
    } else {
        trimmed.to_string()
    }
}

fn suggested_local_project(config: &RuntimeConfig, repository: &Path) -> String {
    for (name, project) in &config.projects {
        if std::fs::canonicalize(&project.repository)
            .map(|candidate| candidate == repository)
            .unwrap_or(false)
        {
            return name.clone();
        }
    }

    let base = local_project_base(repository);
    if !config.projects.contains_key(&base) {
        return base;
    }
    for suffix in 2..=10_000 {
        let candidate = format!("{base}-{suffix}");
        if !config.projects.contains_key(&candidate) {
            return candidate;
        }
    }
    format!("{base}-local")
}

pub fn inspect_repository(
    config_dir: &Path,
    input: ManageProjectsInputInspectRepository,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let selected = canonical_existing_dir(&input.repository)?;
    let top = product_git_output(
        config_dir,
        &selected,
        &["rev-parse", "--show-toplevel"],
        "Git worktree inspection",
    )
    .map_err(|_| invalid("selected folder is not inside a Git worktree"))?;
    let repository =
        canonical_existing_dir(&top).map_err(|_| invalid("Git worktree root is unavailable"))?;
    let config = RuntimeConfig::load_or_default(config_dir)?;
    let suggested_project = suggested_local_project(&config, &repository);
    let origin = product_git_output(
        config_dir,
        &repository,
        &["config", "--get", "remote.origin.url"],
        "Git origin inspection",
    )
    .ok()
    .filter(|value| !value.is_empty());
    let branch = product_git_output(
        config_dir,
        &repository,
        &["branch", "--show-current"],
        "Git branch inspection",
    )
    .ok()
    .filter(|value| !value.is_empty());

    Ok(ManageProjectsOutput::RepositoryInspection(
        ManageProjectsOutputRepositoryInspection {
            branch,
            kind: ManageProjectsOutputRepositoryInspectionKind::RepositoryInspection,
            origin,
            repository: repository.to_string_lossy().into_owned(),
            suggested_project,
        },
    ))
}

/// Canonical GitHub identity only; never expose credential-bearing remotes.
fn sync_github_origin(remote: &str) -> Option<String> {
    let path = remote
        .trim()
        .strip_prefix("https://github.com/")
        .or_else(|| remote.trim().strip_prefix("git@github.com:"))
        .or_else(|| remote.trim().strip_prefix("ssh://git@github.com/"))?;
    canonical_github_remote(path.trim_end_matches(".git"))
        .ok()
        .map(|s| s.to_ascii_lowercase())
}

fn sync_disposition(
    canonical: bool,
    branch: bool,
    upstream: bool,
    dirty: bool,
    ahead: Option<u64>,
    behind: Option<u64>,
    active: bool,
) -> (&'static str, &'static str) {
    if active {
        return (
            "blocked",
            "Finish active operations or other sessions before handoff.",
        );
    }
    if !canonical {
        return (
            "blocked",
            "No canonical GitHub origin; automatic cross-machine continuity is unavailable.",
        );
    }
    if dirty {
        return (
            "blocked",
            "Local changes or conflicts exist; preserve them and resolve Git state explicitly before handoff.",
        );
    }
    if !branch {
        return (
            "blocked",
            "Detached or unborn branch; select a tracked branch explicitly.",
        );
    }
    if !upstream {
        return (
            "blocked",
            "No origin upstream; configure the branch upstream explicitly.",
        );
    }
    match (ahead, behind) {
        (Some(0), Some(0)) => (
            "ready",
            "Git branch is clean and synchronized with its observed origin upstream.",
        ),
        (Some(0), Some(_)) => (
            "behind",
            "Clean branch is behind origin; target may use fast-forward-only pull.",
        ),
        (Some(_), Some(0)) => (
            "ready",
            "Clean branch is committed ahead of origin and eligible for safe non-force publication.",
        ),
        (Some(_), Some(_)) => (
            "blocked",
            "Branch diverged from origin; resolve it explicitly before handoff.",
        ),
        _ => (
            "blocked",
            "Upstream comparison unavailable; Git safety cannot be verified.",
        ),
    }
}

pub fn repository_sync_status(
    config_dir: &Path,
    input: crate::contract::ManageProjectsInputRepositorySyncStatus,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    if input.project.is_some() == input.github_repository.is_some() {
        return Err(invalid(
            "provide exactly one of project or github_repository",
        ));
    }
    let mut value = serde_json::json!({
        "kind":"repository_sync_status", "state":"missing", "reason":"No matching target clone; cloning is allowed.",
        "canonical_origin":null, "project":null, "repository":null, "branch":null, "upstream":null,
        "dirty":false, "ahead":null, "behind":null, "active_operations":false, "lease_held":false
    });
    let (project, repository) = if let Some(project) = input.project {
        let repository = project_repository_for_git(config_dir, &project)?;
        (Some(project), Some(repository))
    } else {
        let expected = canonical_github_remote(input.github_repository.as_deref().unwrap())?
            .to_ascii_lowercase();
        value["canonical_origin"] = serde_json::json!(expected);
        let config = RuntimeConfig::load_or_default(config_dir)?;
        let mut found = None;
        for (name, project) in &config.projects {
            let Ok(repository) = canonical_existing_dir(&project.repository) else {
                continue;
            };
            let remote = product_git_output(
                config_dir,
                &repository,
                &["config", "--get", "remote.origin.url"],
                "handoff origin inspection",
            )
            .ok();
            if remote.as_deref().and_then(sync_github_origin).as_deref() == Some(&expected) {
                if !project.visible {
                    value["state"] = serde_json::json!("blocked");
                    value["reason"] = serde_json::json!(
                        "Matching target registration is not visible; owner must review it explicitly."
                    );
                    return Ok(serde_json::from_value(value).map_err(anyhow::Error::from)?);
                }
                if found.is_some() {
                    value["state"] = serde_json::json!("blocked");
                    value["reason"] = serde_json::json!(
                        "Multiple matching target clones; choose the intended registration explicitly."
                    );
                    return Ok(serde_json::from_value(value).map_err(anyhow::Error::from)?);
                }
                found = Some((Some(name.clone()), Some(repository)));
            }
        }
        if let Some(found) = found {
            found
        } else {
            // clone_repository may reuse the conventional unregistered destination. Inspect it
            // before that mutating primitive; never assume a same-named directory is this repo.
            if let Some(root) = repository_root(config_dir)? {
                let name = input
                    .github_repository
                    .as_deref()
                    .unwrap()
                    .split('/')
                    .nth(1)
                    .unwrap();
                let candidate = PathBuf::from(root).join(name);
                if matching_unregistered_clone(config_dir, &candidate, &expected).is_some() {
                    value["state"] = serde_json::json!("blocked");
                    value["reason"] = serde_json::json!(
                        "A matching unregistered target clone exists; register it explicitly before handoff."
                    );
                    return Ok(serde_json::from_value(value).map_err(anyhow::Error::from)?);
                }
            }
            return Ok(serde_json::from_value(value).map_err(anyhow::Error::from)?);
        }
    };
    let repository = repository.expect("resolved repository");
    let origin = product_git_output(
        config_dir,
        &repository,
        &["config", "--get", "remote.origin.url"],
        "handoff origin inspection",
    )
    .ok()
    .as_deref()
    .and_then(sync_github_origin);
    let branch = product_git_output(
        config_dir,
        &repository,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
        "handoff branch inspection",
    )
    .ok();
    let upstream = product_git_output(
        config_dir,
        &repository,
        &["rev-parse", "--symbolic-full-name", "@{upstream}"],
        "handoff upstream inspection",
    )
    .ok()
    .filter(|s| s.starts_with("refs/remotes/origin/"));
    let dirty = !product_git_output(
        config_dir,
        &repository,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
        ],
        "handoff worktree inspection",
    )?
    .is_empty();
    let counts = if upstream.is_some() {
        product_git_output(
            config_dir,
            &repository,
            &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
            "handoff ahead/behind inspection",
        )
        .ok()
        .and_then(|s| {
            let mut parts = s.split_whitespace();
            Some((
                parts.next()?.parse::<u64>().ok()?,
                parts.next()?.parse::<u64>().ok()?,
            ))
        })
    } else {
        None
    };
    let live_leases = leases.leases_by_repository(&repository);
    let active = owner_repository_busy(config_dir, &repository, leases)?;
    let (ahead, behind) = counts
        .map(|(a, b)| (Some(a), Some(b)))
        .unwrap_or((None, None));
    let (state, reason) = sync_disposition(
        origin.is_some(),
        branch.is_some(),
        upstream.is_some(),
        dirty,
        ahead,
        behind,
        active,
    );
    value = serde_json::json!({"kind":"repository_sync_status", "state":state,"reason":reason,
        "canonical_origin":origin,"project":project,"repository":repository.to_string_lossy(),"branch":branch,"upstream":upstream,
        "dirty":dirty,"ahead":ahead,"behind":behind,"active_operations":active,"lease_held":!live_leases.is_empty()});
    Ok(serde_json::from_value(value).map_err(anyhow::Error::from)?)
}

fn owner_repository_busy(
    config_dir: &Path,
    repository: &Path,
    leases: &LeaseMap,
) -> Result<bool, ProjectFailure> {
    if crate::host_job::has_running(config_dir, repository)? || leases.repository_has_active_work(repository) {
        return Ok(true);
    }
    for lease in leases.live_leases().into_iter().filter(|lease| lease.project_repository() == repository || lease.canonical_repository.as_path() == repository) {
        if leases.repository_has_active_work(&lease.canonical_repository)
            || crate::host_job::has_running(config_dir, &lease.canonical_repository)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn compact_git_context(
    config_dir: &Path,
    repository: &Path,
) -> Result<serde_json::Value, ProjectFailure> {
    const MAX_CHANGED_FILES: usize = 50;
    const MAX_DIFF_STAT_CHARS: usize = 2_000;

    let head =
        product_git_output_optional(config_dir, repository, &["rev-parse", "--short=12", "HEAD"])?
            .filter(|value| !value.is_empty());
    let branch = product_git_output_optional(
        config_dir,
        repository,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    )?
    .filter(|value| !value.is_empty());
    let status = product_git_output(
        config_dir,
        repository,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
        ],
        "compact model Git status",
    )?;
    let all_changes = status
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>();
    let changed_file_count = all_changes.len();
    let changed_files = all_changes
        .iter()
        .take(MAX_CHANGED_FILES)
        .map(|line| line.get(3..).unwrap_or(line).trim().to_owned())
        .collect::<Vec<_>>();
    let diff_stat = product_git_output_optional(
        config_dir,
        repository,
        &["diff", "--stat", "--compact-summary", "HEAD", "--"],
    )?
    .filter(|value| !value.is_empty())
    .map(|value| {
        let mut bounded = value.chars().take(MAX_DIFF_STAT_CHARS).collect::<String>();
        if value.chars().count() > MAX_DIFF_STAT_CHARS {
            bounded.push('…');
        }
        bounded
    });

    Ok(serde_json::json!({
        "head": head,
        "branch": branch,
        "dirty": changed_file_count > 0,
        "changed_file_count": changed_file_count,
        "changed_files": changed_files,
        "changed_files_has_more": changed_file_count > MAX_CHANGED_FILES,
        "diff_stat": diff_stat
    }))
}
fn owner_repository_status(
    config_dir: &Path,
    project: &str,
    leases: &LeaseMap,
) -> Result<serde_json::Value, ProjectFailure> {
    let repository = project_repository_for_git(config_dir, project)?;
    let status = product_git_output(
        config_dir,
        &repository,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "--branch",
            "--untracked-files=normal",
        ],
        "owner repository status",
    )?;
    let branch = product_git_output_optional(
        config_dir,
        &repository,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    )?;
    let upstream = product_git_output_optional(
        config_dir,
        &repository,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )?;
    let origin = product_git_output_optional(
        config_dir,
        &repository,
        &["config", "--get", "remote.origin.url"],
    )?;
    let (ahead, behind) = if upstream.is_some() {
        ahead_behind(config_dir, &repository)
            .map(|(ahead, behind)| (Some(ahead), Some(behind)))
            .unwrap_or((None, None))
    } else {
        (None, None)
    };

    let branch_rows = product_git_output(
        config_dir,
        &repository,
        &[
            "for-each-ref",
            "--format=%(refname:short)%09%(upstream:short)%09%(HEAD)",
            "refs/heads",
        ],
        "owner local branch listing",
    )?;
    let branches = branch_rows
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next()?.trim();
            if name.is_empty() {
                return None;
            }
            Some(serde_json::json!({
                "name": name,
                "upstream": fields.next().map(str::trim).filter(|value| !value.is_empty()),
                "current": fields.next().is_some_and(|value| value.trim() == "*"),
            }))
        })
        .collect::<Vec<_>>();

    let changes = status
        .lines()
        .filter(|line| !line.starts_with("##"))
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();

    Ok(serde_json::json!({
        "project": project,
        "repository": repository.to_string_lossy(),
        "branch": branch,
        "upstream": upstream,
        "origin": origin,
        "dirty": !changes.is_empty(),
        "changes": changes,
        "ahead": ahead,
        "behind": behind,
        "busy": owner_repository_busy(config_dir, &repository, leases)?,
        "branches": branches,
    }))
}

fn owner_backup_root(repository: &Path) -> Result<PathBuf, ProjectFailure> {
    let parent = repository
        .parent()
        .ok_or_else(|| invalid("repository has no parent directory"))?;
    let root = parent.join("DeveloperBackups");
    std::fs::create_dir_all(&root).map_err(anyhow::Error::from)?;
    Ok(root)
}

fn owner_backup_path(repository: &Path, extension: &str) -> Result<PathBuf, ProjectFailure> {
    let name = repository
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("repository")
        .replace(
            |character: char| {
                !character.is_ascii_alphanumeric() && character != '-' && character != '_'
            },
            "-",
        );
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    Ok(owner_backup_root(repository)?.join(format!("{name}-{stamp}.{extension}")))
}

pub(crate) fn owner_repository_management(
    config_dir: &Path,
    project: &str,
    action: &str,
    branch: Option<&str>,
    leases: &LeaseMap,
) -> Result<serde_json::Value, ProjectFailure> {
    let repository = project_repository_for_git(config_dir, project)?;
    match action {
        "repository_status" => owner_repository_status(config_dir, project, leases),
        "switch_branch" => {
            let branch = branch
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| invalid("branch is required"))?;
            if branch.chars().any(char::is_control) {
                return Err(invalid("branch contains invalid characters"));
            }
            product_git_run(
                config_dir,
                &repository,
                &["check-ref-format", "--branch", branch],
                "branch validation",
            )?;
            let dirty = !product_git_output(
                config_dir,
                &repository,
                &[
                    "--no-optional-locks",
                    "status",
                    "--porcelain=v1",
                    "--untracked-files=normal",
                ],
                "branch switch worktree inspection",
            )?
            .is_empty();
            if dirty {
                return Err(invalid("branch switching requires a clean worktree"));
            }
            if owner_repository_busy(config_dir, &repository, leases)? {
                return Err(invalid(
                    "branch switching requires active repository work and managed executions to finish",
                ));
            }
            product_git_run(
                config_dir,
                &repository,
                &["switch", branch],
                "owner branch switch",
            )?;
            owner_repository_status(config_dir, project, leases)
        }
        "create_zip" => {
            let destination = owner_backup_path(&repository, "zip")?;
            #[cfg(windows)]
            let output = crate::platform::native_windows_directory(&destination);
            #[cfg(not(windows))]
            let output = destination.to_string_lossy().into_owned();
            product_git_run(
                config_dir,
                &repository,
                &["archive", "--format=zip", "--output", &output, "HEAD"],
                "repository source archive",
            )?;
            Ok(serde_json::json!({
                "kind": "repository_archive",
                "format": "zip",
                "path": destination.to_string_lossy(),
                "scope": "committed HEAD source snapshot",
            }))
        }
        "create_backup" => {
            let destination = owner_backup_path(&repository, "bundle")?;
            #[cfg(windows)]
            let output = crate::platform::native_windows_directory(&destination);
            #[cfg(not(windows))]
            let output = destination.to_string_lossy().into_owned();
            product_git_run(
                config_dir,
                &repository,
                &["bundle", "create", &output, "--all"],
                "repository Git backup",
            )?;
            Ok(serde_json::json!({
                "kind": "repository_backup",
                "format": "git-bundle",
                "path": destination.to_string_lossy(),
                "scope": "all committed refs and history",
            }))
        }
        _ => Err(invalid("unsupported owner repository management action")),
    }
}
pub fn initialize_repository(
    config_dir: &Path,
    input: ManageProjectsInputInitializeRepository,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let repository = canonical_existing_dir(&input.repository)?;
    let existing_root = product_git_output(
        config_dir,
        &repository,
        &["rev-parse", "--show-toplevel"],
        "Git worktree inspection",
    )
    .ok();
    if existing_root.is_none() {
        product_git_run(
            config_dir,
            &repository,
            &["init", "--quiet"],
            "explicit Git initialization",
        )?;
    }
    inspect_repository(
        config_dir,
        ManageProjectsInputInspectRepository {
            action: ManageProjectsInputInspectRepositoryAction::InspectRepository,
            repository: repository.to_string_lossy().into_owned(),
            runner: input.runner,
        },
    )
}

fn mutation() -> ManageProjectsOutput {
    ManageProjectsOutput::Mutation(ManageProjectsOutputMutation {
        kind: ManageProjectsOutputMutationKind::Mutation,
        changed: LiteralTrue,
    })
}

fn ensure_unique_registration(
    config: &RuntimeConfig,
    project_name: &str,
    repository: &Path,
) -> Result<(), ProjectFailure> {
    for (name, project) in &config.projects {
        if name == project_name {
            continue;
        }
        if std::fs::canonicalize(&project.repository)
            .map(|candidate| candidate == repository)
            .unwrap_or(false)
        {
            return Err(invalid(format!(
                "repository {} is already registered by project {name}",
                repository.display()
            )));
        }
    }
    Ok(())
}

fn list_with_hidden(
    config_dir: &Path,
    leases: &LeaseMap,
    include_hidden: bool,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let config = RuntimeConfig::load_or_default(config_dir)?;
    let supported = browser_supported(config_dir, &config);
    let browser = ManageProjectsOutputProjectListBrowser {
        supported,
        enabled: browser_enabled(&config),
        launcher: supported.then(|| {
            #[cfg(windows)]
            {
                "Developer Browser (Google Chrome Stable)".to_string()
            }
            #[cfg(not(windows))]
            {
                config_dir
                    .file_name()
                    .and_then(|instance| instance.to_str())
                    .map(|instance| format!("/usr/local/bin/developer-browser-{instance}"))
                    .unwrap_or_else(|| "Developer Browser".to_string())
            }
        }),
    };
    let visible_repositories = config
        .projects
        .values()
        .filter(|project| project.visible)
        .filter_map(|project| std::fs::canonicalize(&project.repository).ok())
        .collect::<Vec<_>>();
    let mut projects = config
        .projects
        .into_iter()
        .filter(|(_, project)| include_hidden || project.visible)
        .map(
            |(name, project)| ManageProjectsOutputProjectListProjectsItem {
                name,
                visible: project.visible,
                working_dirs: vec![project.repository],
            },
        )
        .collect::<Vec<_>>();
    projects.sort_by(|left, right| left.name.cmp(&right.name));
    let active_repository = leases
        .single_repository()
        .filter(|path| include_hidden || visible_repositories.iter().any(|visible| visible == path))
        .map(|path| path.to_string_lossy().into_owned());
    Ok(ManageProjectsOutput::ProjectList(
        ManageProjectsOutputProjectList {
            kind: ManageProjectsOutputProjectListKind::ProjectList,
            active_repository,
            browser: Some(browser),
            github_credential_configured: github_credential_configured(config_dir),
            repository_root: repository_root(config_dir)?,
            projects,
        },
    ))
}

pub fn list(config_dir: &Path, leases: &LeaseMap) -> Result<ManageProjectsOutput, ProjectFailure> {
    list_with_hidden(config_dir, leases, false)
}

pub fn owner_list(
    config_dir: &Path,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    list_with_hidden(config_dir, leases, true)
}

pub fn set_visibility(
    config_dir: &Path,
    project: &str,
    visible: bool,
) -> Result<(), ProjectFailure> {
    let mut config = RuntimeConfig::load_or_default(config_dir)?;
    let entry = config
        .projects
        .get_mut(project)
        .ok_or(ProjectFailure::ProjectNotFound)?;
    entry.visible = visible;
    config.save(config_dir)?;
    Ok(())
}

fn require_model_visible(config_dir: &Path, project: &str) -> Result<(), ProjectFailure> {
    let config = RuntimeConfig::load_or_default(config_dir)?;
    match config.projects.get(project) {
        Some(entry) if entry.visible => Ok(()),
        _ => Err(ProjectFailure::ProjectNotFound),
    }
}

pub(crate) fn register_ready_repository(
    config_dir: &Path,
    input: ManageProjectsInputCreate,
    repository: &Path,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    if leases.live_leases().iter().any(|lease| lease.project_repository() == repository || lease.canonical_repository.as_path() == repository)
        || crate::workspace::has_managed_branches(config_dir, repository)? {
        return Err(ProjectFailure::ProjectInUse);
    }
    let mut config = RuntimeConfig::load_or_default(config_dir)?;
    if config.projects.contains_key(&input.project) {
        return Err(invalid(format!(
            "project {:?} already exists",
            input.project
        )));
    }
    ensure_unique_registration(&config, &input.project, repository)?;
    crate::git_rules::onboard(repository)?;
    config.projects.insert(
        input.project,
        ProjectConfig {
            repository: repository.to_string_lossy().into_owned(),
            workspace_id: None,
            visible: true,
            instructions: String::new(),
            execution_target: None,
        },
    );
    config.save(config_dir)?;
    Ok(mutation())
}

pub fn manage(
    config_dir: &Path,
    input: ManageProjectsInput,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    input.validate().map_err(ProjectFailure::InvalidConfig)?;
    match input {
        ManageProjectsInput::GetGitRuleset(input) => {
            let root = project_repository_for_git(config_dir, &input.project)?;
            let ruleset = crate::git_rules::load(&root)?;
            Ok(serde_json::from_value(serde_json::json!({"kind":"git_ruleset","project":input.project,"ruleset":ruleset})).map_err(anyhow::Error::from)?)
        }
        ManageProjectsInput::SetGitRuleset(input) => {
            let root = project_repository_for_git(config_dir, &input.project)?;
            let rules = serde_json::from_value(serde_json::to_value(input.ruleset).map_err(anyhow::Error::from)?).map_err(anyhow::Error::from)?;
            let ruleset = crate::git_rules::set(&root, rules)?;
            Ok(serde_json::from_value(serde_json::json!({"kind":"git_ruleset","project":input.project,"ruleset":ruleset})).map_err(anyhow::Error::from)?)
        }
        ManageProjectsInput::List(_) => list(config_dir, leases),
        ManageProjectsInput::Doctor(_) => Ok(serde_json::from_value(
            super::runtime_recovery::doctor(config_dir)?,
        )
        .map_err(anyhow::Error::from)?),
        ManageProjectsInput::Repair(_) => Ok(serde_json::from_value(
            super::runtime_recovery::repair(config_dir)?,
        )
        .map_err(anyhow::Error::from)?),
        ManageProjectsInput::ResetRuntimeResetMinimal(_) => {
            let reset = super::runtime_recovery::reset_minimal(config_dir)?;
            #[cfg(windows)]
            crate::windows_release::reconcile(config_dir).context(
                "cannot restore required Developer baseline runtime after reset_runtime",
            )?;
            let mut report = super::runtime_recovery::doctor(config_dir)?;
            report["changed"] = reset["changed"].clone();
            if let Some(backup) = reset.get("backup") {
                report["backup"] = backup.clone();
            }
            if let Some(reset_issues) = reset.get("issues").and_then(Value::as_array) {
                let issues = report["issues"]
                    .as_array_mut()
                    .expect("recovery report issues array");
                issues.extend(reset_issues.iter().cloned());
                issues.sort_by_key(|value| value.as_str().unwrap_or_default().to_owned());
                issues.dedup();
            }
            report["restart_required"] = Value::Bool(false);
            Ok(serde_json::from_value(report).map_err(anyhow::Error::from)?)
        }
        ManageProjectsInput::Plan(input) => {
            require_model_visible(config_dir, &input.project)?;
            let snapshot =
                crate::plan::snapshot(config_dir, &input.project, input.plan.as_deref())?;
            Ok(serde_json::from_value(snapshot).map_err(anyhow::Error::from)?)
        }
        ManageProjectsInput::CreateZip(input) => Ok(serde_json::from_value(
            owner_repository_management(config_dir, &input.project, "create_zip", None, leases)?,
        )
        .map_err(anyhow::Error::from)?),
        ManageProjectsInput::Create(_) => Err(invalid(
            "create requires the asynchronous project dispatcher",
        )),
        ManageProjectsInput::InspectRepository(input) => inspect_repository(config_dir, input),
        ManageProjectsInput::RepositorySyncStatus(input) => {
            repository_sync_status(config_dir, input, leases)
        }
        ManageProjectsInput::InitializeRepository(input) => {
            initialize_repository(config_dir, input)
        }
        ManageProjectsInput::SetWorkingDirs(input) => {
            require_model_visible(config_dir, &input.project)?;
            let repository = one_repository(config_dir, &input.working_dirs)?;
            let mut config = RuntimeConfig::load_or_default(config_dir)?;
            let current = config
                .projects
                .get(&input.project)
                .cloned()
                .ok_or(ProjectFailure::ProjectNotFound)?;
            let current_repository = std::fs::canonicalize(&current.repository)
                .map_err(|_| ProjectFailure::RepositoryNotFound)?;
            if current_repository != repository
                && (leases.holds_project(&input.project)
                    || leases.holds_repository(&current_repository)
                    || leases.holds_repository(&repository)
                    || crate::workspace::has_managed_branches(config_dir, &current_repository)?
                    || crate::workspace::has_managed_branches(config_dir, &repository)?)
            {
                return Err(ProjectFailure::ProjectInUse);
            }
            ensure_unique_registration(&config, &input.project, &repository)?;
            config
                .projects
                .get_mut(&input.project)
                .expect("project exists")
                .repository = repository.to_string_lossy().into_owned();
            config.save(config_dir)?;
            Ok(mutation())
        }
        ManageProjectsInput::Materialize(_) => Err(invalid(
            "materialize requires the asynchronous project dispatcher",
        )),
        ManageProjectsInput::ListRemoteRepositories(_)
        | ManageProjectsInput::CloneRepository(_)
        | ManageProjectsInput::FetchRepository(_)
        | ManageProjectsInput::PullRepository(_)
        | ManageProjectsInput::PushRepository(_) => Err(invalid(
            "repository operation requires the asynchronous project dispatcher",
        )),
        ManageProjectsInput::Delete(input) => {
            require_model_visible(config_dir, &input.project)?;
            let mut config = RuntimeConfig::load_or_default(config_dir)?;
            let current = config
                .projects
                .get(&input.project)
                .cloned()
                .ok_or(ProjectFailure::ProjectNotFound)?;
            let repository = std::fs::canonicalize(&current.repository)
                .map_err(|_| ProjectFailure::RepositoryNotFound)?;
            if leases.holds_repository(&repository) || leases.holds_project(&input.project)
                || crate::workspace::has_managed_branches(config_dir, &repository)? {
                return Err(ProjectFailure::ProjectInUse);
            }
            config.projects.remove(&input.project);
            config.save(config_dir)?;
            Ok(mutation())
        }
    }
}

pub fn promote_ephemeral_workspace(
    config_dir: &Path,
    workspace_id: &str,
    project_name: &str,
) -> Result<RepositorySnapshot, ProjectFailure> {
    crate::workspace::validate_id(workspace_id)?;
    let resolved_workspace = crate::workspace::ephemeral(config_dir, workspace_id)
        .map_err(|error| invalid(error.to_string()))?;
    let mut config = RuntimeConfig::load(config_dir)?;
    if config.projects.contains_key(project_name) {
        return Err(invalid(format!("project {project_name:?} already exists")));
    }
    let ephemeral = config
        .ephemeral_workspaces
        .get(workspace_id)
        .cloned()
        .ok_or_else(|| invalid("ephemeral workspace is not registered"))?;
    let repository = one_repository(
        config_dir,
        &[resolved_workspace.root.to_string_lossy().into_owned()],
    )?;
    ensure_unique_registration(&config, project_name, &repository)?;

    config.projects.insert(
        project_name.to_string(),
        ProjectConfig {
            repository: repository.to_string_lossy().into_owned(),
            workspace_id: Some(workspace_id.to_string()),
            visible: true,
            instructions: ephemeral.instructions,
            execution_target: ephemeral.execution_target,
        },
    );
    config.ephemeral_workspaces.remove(workspace_id);
    config.save(config_dir)?;

    Ok(RepositorySnapshot {
        canonical_repository: repository,
        project_name: project_name.to_string(),
        project_source_identity: project_name.to_string(),
        instructions: config.projects[project_name].instructions.clone(),
    })
}

pub fn resolve_repository(
    config_dir: &Path,
    repository: &str,
) -> Result<RepositorySnapshot, ProjectFailure> {
    let config = RuntimeConfig::load(config_dir)?;
    let (canonical_repository, project_name, project) =
        if let Some((name, project)) = config.projects.get_key_value(repository) {
            if !project.visible {
                return Err(ProjectFailure::ProjectNotFound);
            }
            (canonical_existing_dir(&project.repository)?, name, project)
        } else {
            let canonical_repository = canonical_existing_dir(repository)?;
            let mut matches = config
                .projects
                .iter()
                .filter(|(_, project)| project.visible)
                .filter_map(|(name, project)| {
                    std::fs::canonicalize(&project.repository)
                        .ok()
                        .filter(|candidate| candidate == &canonical_repository)
                        .map(|_| (name, project))
                })
                .collect::<Vec<_>>();
            let (project_name, project) = match matches.len() {
                0 => return Err(ProjectFailure::RepositoryNotFound),
                1 => matches.remove(0),
                _ => return Err(ProjectFailure::AmbiguousWorkingDir),
            };
            (canonical_repository, project_name, project)
        };
    crate::git_rules::initialize_if_git(&canonical_repository)?;
    Ok(RepositorySnapshot {
        canonical_repository,
        project_name: project_name.clone(),
        project_source_identity: project_name.clone(),
        instructions: project.instructions.clone(),
    })
}

const MATERIALIZE_ROOT: &str = "/content";

fn safe_content_path(path: &Path) -> bool {
    let Some(raw) = path.to_str() else {
        return false;
    };
    let Some(relative) = raw.strip_prefix("/content/") else {
        return false;
    };
    !relative.is_empty()
        && !raw.contains('\\')
        && relative
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn materialize_destination(raw: &str) -> Result<PathBuf, ProjectFailure> {
    let path = PathBuf::from(raw);
    if !safe_content_path(&path) {
        return Err(invalid(
            "repository must be an absolute traversal-free child of /content",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| invalid("repository parent is unavailable"))?;
    let root = std::fs::canonicalize(MATERIALIZE_ROOT)
        .map_err(|_| invalid("/content materialization root is unavailable"))?;
    let canonical_parent = std::fs::canonicalize(parent)
        .map_err(|_| invalid("repository parent must already exist"))?;
    if !canonical_parent.starts_with(&root) {
        return Err(invalid("repository parent resolves outside /content"));
    }
    Ok(path)
}

fn canonical_github_remote(repository: &str) -> Result<String, ProjectFailure> {
    let mut parts = repository.split('/');
    let owner = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || owner.is_empty()
        || name.is_empty()
        || name.ends_with(".git")
        || [owner, name].iter().any(|segment| {
            *segment == "."
                || *segment == ".."
                || !segment
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        })
    {
        return Err(invalid(
            "github_repository must be canonical owner/repository without credentials",
        ));
    }
    Ok(format!("https://github.com/{owner}/{name}.git"))
}

fn remote_matches(actual: &str, expected: &str) -> bool {
    actual.trim_end_matches(".git") == expected.trim_end_matches(".git")
}

#[derive(Debug, Deserialize)]
struct GitHubRepositoryRecord {
    full_name: String,
    name: String,
    private: bool,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    default_branch: String,
    #[serde(default)]
    updated_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubUserRecord {
    login: String,
}

#[derive(Debug, Deserialize)]
struct GitHubCreatedRepository {
    full_name: String,
    clone_url: String,
    private: bool,
}

pub async fn list_remote_repositories(
    config_dir: &Path,
    input: ManageProjectsInputListRemoteRepositories,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let page = input.page.unwrap_or(1);
    let per_page = input.per_page.unwrap_or(50);
    if !(1..=10_000).contains(&page) {
        return Err(invalid("page must be between 1 and 10000"));
    }
    if !(1..=100).contains(&per_page) {
        return Err(invalid("per_page must be between 1 and 100"));
    }
    if input
        .filter
        .as_ref()
        .is_some_and(|value| value.chars().count() > 200)
    {
        return Err(invalid("filter must be at most 200 characters"));
    }
    let filter = input
        .filter
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase);

    let token = crate::vault::read(config_dir, GITHUB_CREDENTIAL_ID)
        .map_err(|_| invalid("GitHub credential is not configured in the local Runner Vault"))?;
    let response = crate::network::client_builder(config_dir)?
        .build()
        .map_err(anyhow::Error::from)?
        .get("https://api.github.com/user/repos")
        .query(&[
            ("visibility", "all".to_string()),
            (
                "affiliation",
                "owner,collaborator,organization_member".to_string(),
            ),
            ("sort", "updated".to_string()),
            ("direction", "desc".to_string()),
            ("page", page.to_string()),
            ("per_page", per_page.to_string()),
        ])
        .header(reqwest::header::USER_AGENT, "Developer")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(anyhow::Error::from)?;
    if !response.status().is_success() {
        return Err(invalid(format!(
            "GitHub repository catalog request failed (HTTP {})",
            response.status().as_u16()
        )));
    }
    let has_more = response
        .headers()
        .get(reqwest::header::LINK)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.contains("rel=\"next\""));
    let records = response
        .json::<Vec<GitHubRepositoryRecord>>()
        .await
        .map_err(anyhow::Error::from)?;
    let repositories = records
        .into_iter()
        .filter(|record| {
            filter.as_ref().is_none_or(|needle| {
                record.full_name.to_ascii_lowercase().contains(needle)
                    || record.name.to_ascii_lowercase().contains(needle)
            })
        })
        .map(
            |record| ManageProjectsOutputRemoteRepositoryListRepositoriesItem {
                archived: record.archived,
                default_branch: record.default_branch,
                full_name: record.full_name,
                name: record.name,
                private: record.private,
                updated_at: record.updated_at.unwrap_or_default(),
            },
        )
        .collect();

    Ok(ManageProjectsOutput::RemoteRepositoryList(
        ManageProjectsOutputRemoteRepositoryList {
            has_more,
            kind: ManageProjectsOutputRemoteRepositoryListKind::RemoteRepositoryList,
            page,
            per_page,
            repositories,
        },
    ))
}

fn git_credential_helper(config_dir: &Path) -> Result<String, ProjectFailure> {
    let executable =
        std::env::current_exe().map_err(|error| ProjectFailure::Internal(error.into()))?;
    Ok(format!(
        "!\"{}\" git-credential --config-dir \"{}\"",
        executable.display(),
        config_dir.display()
    ))
}

pub(crate) fn product_git_command(config_dir: &Path, repository: &Path) -> Result<Command, ProjectFailure> {
    let mut command = Command::new(crate::platform::git_program(Some(config_dir)));
    command
        .arg("-C")
        .arg(repository)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "credential.helper")
        .env("GIT_CONFIG_VALUE_0", "")
        .env("GIT_CONFIG_KEY_1", "credential.https://github.com.helper")
        .env("GIT_CONFIG_VALUE_1", git_credential_helper(config_dir)?);
    Ok(command)
}

fn product_git_run(
    config_dir: &Path,
    repository: &Path,
    args: &[&str],
    stage: &str,
) -> Result<(), ProjectFailure> {
    let status = product_git_command(config_dir, repository)?
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| ProjectFailure::Internal(error.into()))?;
    if !status.success() {
        return Err(invalid(format!(
            "Git repository operation failed during {stage}"
        )));
    }
    Ok(())
}

fn product_git_output(
    config_dir: &Path,
    repository: &Path,
    args: &[&str],
    stage: &str,
) -> Result<String, ProjectFailure> {
    let output = product_git_command(config_dir, repository)?
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| ProjectFailure::Internal(error.into()))?;
    if !output.status.success() {
        return Err(invalid(format!(
            "Git repository operation failed during {stage}"
        )));
    }
    String::from_utf8(output.stdout)
        .map(|text| text.trim().to_string())
        .map_err(|error| ProjectFailure::Internal(error.into()))
}

fn product_git_output_optional(
    config_dir: &Path,
    repository: &Path,
    args: &[&str],
) -> Result<Option<String>, ProjectFailure> {
    let output = product_git_command(config_dir, repository)?
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| ProjectFailure::Internal(error.into()))?;
    if !output.status.success() {
        return Ok(None);
    }
    String::from_utf8(output.stdout)
        .map(|text| Some(text.trim().to_string()))
        .map_err(|error| ProjectFailure::Internal(error.into()))
}

fn product_git_succeeds(
    config_dir: &Path,
    repository: &Path,
    args: &[&str],
) -> Result<bool, ProjectFailure> {
    Ok(product_git_command(config_dir, repository)?
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| ProjectFailure::Internal(error.into()))?
        .success())
}

fn sensitive_publish_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/").to_ascii_lowercase();
    let name = normalized.rsplit('/').next().unwrap_or(&normalized);
    name == ".env"
        || name.starts_with(".env.")
        || matches!(
            name,
            "id_rsa"
                | "id_ed25519"
                | "credentials.json"
                | "service-account.json"
                | "service_account.json"
        )
        || [".pem", ".key", ".p12", ".pfx", ".kdbx"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
        || normalized.ends_with("/.aws/credentials")
        || normalized.ends_with("/.config/gcloud/application_default_credentials.json")
}

fn verify_publish_safety(config_dir: &Path, repository: &Path) -> Result<(), ProjectFailure> {
    let current = product_git_output(
        config_dir,
        repository,
        &[
            "-c",
            "core.quotepath=false",
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        "publish candidate inventory",
    )?;
    let historical = product_git_output_optional(
        config_dir,
        repository,
        &["log", "--all", "--format=", "--name-only"],
    )?
    .unwrap_or_default();
    let candidates = current
        .split('\0')
        .chain(historical.lines())
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .collect::<std::collections::BTreeSet<_>>();
    for path in &candidates {
        if sensitive_publish_path(path) {
            return Err(invalid(format!(
                "publication blocked because sensitive path {path:?} would be included or exists in Git history"
            )));
        }
    }
    for path in &candidates {
        let candidate = repository.join(path);
        let Ok(metadata) = std::fs::metadata(&candidate) else {
            continue;
        };
        if !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
            continue;
        }
        let Ok(bytes) = std::fs::read(&candidate) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        if text.contains("-----BEGIN PRIVATE KEY-----")
            || text.contains("-----BEGIN RSA PRIVATE KEY-----")
            || text.contains("-----BEGIN OPENSSH PRIVATE KEY-----")
        {
            return Err(invalid(format!(
                "publication blocked because private-key material was detected in {path:?}"
            )));
        }
    }
    Ok(())
}

async fn available_private_github_remote(
    config_dir: &Path,
    repository_name: &str,
) -> Result<(String, String, String), ProjectFailure> {
    let token = crate::vault::read(config_dir, GITHUB_CREDENTIAL_ID)
        .map_err(|_| invalid("GitHub credential is not configured in the local Runner Vault"))?;
    let client = crate::network::client_builder(config_dir)?
        .build()
        .map_err(anyhow::Error::from)?;
    let user_response = client
        .get("https://api.github.com/user")
        .header(reqwest::header::USER_AGENT, "Developer")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(anyhow::Error::from)?;
    if !user_response.status().is_success() {
        return Err(invalid(format!(
            "GitHub identity request failed (HTTP {})",
            user_response.status().as_u16()
        )));
    }
    let user = user_response
        .json::<GitHubUserRecord>()
        .await
        .map_err(anyhow::Error::from)?;
    let full_name = format!("{}/{}", user.login, repository_name);
    let expected_remote = canonical_github_remote(&full_name)?;
    let collision = client
        .get(format!("https://api.github.com/repos/{full_name}"))
        .header(reqwest::header::USER_AGENT, "Developer")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .bearer_auth(token.trim())
        .send()
        .await
        .map_err(anyhow::Error::from)?;
    if collision.status().is_success() {
        return Err(invalid(format!(
            "GitHub repository {full_name} already exists; automatic publication refuses ambiguous collisions"
        )));
    }
    if collision.status() != reqwest::StatusCode::NOT_FOUND {
        return Err(invalid(format!(
            "GitHub repository collision check failed (HTTP {})",
            collision.status().as_u16()
        )));
    }
    Ok((user.login, full_name, expected_remote))
}

async fn create_private_github_remote(
    config_dir: &Path,
    repository_name: &str,
    expected_full_name: &str,
    expected_remote: &str,
) -> Result<String, ProjectFailure> {
    let token = crate::vault::read(config_dir, GITHUB_CREDENTIAL_ID)
        .map_err(|_| invalid("GitHub credential is not configured in the local Runner Vault"))?;
    let response = crate::network::client_builder(config_dir)?
        .build()
        .map_err(anyhow::Error::from)?
        .post("https://api.github.com/user/repos")
        .header(reqwest::header::USER_AGENT, "Developer")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .bearer_auth(token.trim())
        .json(&serde_json::json!({
            "name": repository_name,
            "private": true,
            "auto_init": false
        }))
        .send()
        .await
        .map_err(anyhow::Error::from)?;
    if !response.status().is_success() {
        return Err(invalid(format!(
            "GitHub private repository creation failed (HTTP {})",
            response.status().as_u16()
        )));
    }
    let created = response
        .json::<GitHubCreatedRepository>()
        .await
        .map_err(anyhow::Error::from)?;
    if !created.private
        || created.full_name != expected_full_name
        || !remote_matches(&created.clone_url, expected_remote)
    {
        return Err(invalid(
            "GitHub created repository identity did not match the requested private repository",
        ));
    }
    Ok(created.clone_url)
}

fn current_branch(config_dir: &Path, repository: &Path) -> Result<String, ProjectFailure> {
    product_git_output_optional(
        config_dir,
        repository,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    )?
    .filter(|branch| !branch.is_empty())
    .ok_or_else(|| invalid("repository is detached or has no current branch"))
}

fn ahead_behind(config_dir: &Path, repository: &Path) -> Result<(u64, u64), ProjectFailure> {
    let counts = product_git_output(
        config_dir,
        repository,
        &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
        "ahead/behind inspection",
    )?;
    let mut parts = counts.split_whitespace();
    let ahead = parts
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| invalid("Git ahead/behind output is invalid"))?;
    let behind = parts
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| invalid("Git ahead/behind output is invalid"))?;
    if parts.next().is_some() {
        return Err(invalid("Git ahead/behind output is invalid"));
    }
    Ok((ahead, behind))
}

pub async fn create_ready_repository(
    config_dir: &Path,
    input: ManageProjectsInputCreate,
    leases: &LeaseMap,
    transition: &tokio::sync::RwLock<()>,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    {
        let config = RuntimeConfig::load_or_default(config_dir)?;
        if config.projects.contains_key(&input.project) {
            return Err(invalid(format!(
                "project {:?} already exists",
                input.project
            )));
        }
    }

    let mut planned_remote: Option<(String, String, String, String)> = None;
    let repository = match input.working_dirs.as_deref() {
        Some(working_dirs) => {
            if working_dirs.len() != 1 {
                return Err(invalid("a Developer project owns exactly one repository"));
            }
            canonical_existing_dir(&working_dirs[0])?
        }
        None => {
            if !github_credential_configured(config_dir) {
                return Err(invalid(
                    "GitHub credential is not configured in the local Runner Vault",
                ));
            }
            let destination = automatic_repository_destination(config_dir, &input.project)?;
            let (login, full_name, expected_remote) =
                available_private_github_remote(config_dir, &input.project).await?;
            std::fs::create_dir(&destination)
                .map_err(|error| ProjectFailure::Internal(error.into()))?;
            let repository = canonical_existing_dir(&destination.to_string_lossy())?;
            planned_remote = Some((input.project.clone(), login, full_name, expected_remote));
            repository
        }
    };
    if leases.live_leases().iter().any(|lease| lease.project_repository() == repository || lease.canonical_repository.as_path() == repository)
        || crate::workspace::has_managed_branches(config_dir, &repository)? {
        return Err(ProjectFailure::ProjectInUse);
    }
    {
        let config = RuntimeConfig::load_or_default(config_dir)?;
        ensure_unique_registration(&config, &input.project, &repository)?;
    }

    let discovered_root =
        product_git_output_optional(config_dir, &repository, &["rev-parse", "--show-toplevel"])?;
    let mut initialized_now = false;
    if let Some(root) = discovered_root {
        let canonical_root = canonical_existing_dir(&root)
            .map_err(|_| invalid("Git worktree root is unavailable"))?;
        if canonical_root != repository {
            return Err(invalid("repository must be the exact Git worktree root"));
        }
    } else {
        if repository.join(".git").exists() {
            return Err(invalid(
                "selected folder contains Git metadata but is not a valid Git worktree",
            ));
        }
        if !github_credential_configured(config_dir) {
            return Err(invalid(
                "GitHub credential is not configured in the local Runner Vault",
            ));
        }
        if planned_remote.is_none() {
            let repository_name = local_project_base(&repository);
            let (login, full_name, expected_remote) =
                available_private_github_remote(config_dir, &repository_name).await?;
            planned_remote = Some((repository_name, login, full_name, expected_remote));
        }
        product_git_run(
            config_dir,
            &repository,
            &["init", "--quiet", "--initial-branch=main"],
            "automatic Git initialization",
        )?;
        initialized_now = true;
    }

    let origin = product_git_output_optional(
        config_dir,
        &repository,
        &["config", "--get", "remote.origin.url"],
    )?
    .filter(|value| !value.is_empty());

    if let Some(origin) = origin {
        if github_repository_from_remote(&origin).is_none() {
            return Err(invalid(
                "repository origin must be a canonical GitHub HTTPS remote for automatic lifecycle",
            ));
        }
        if !github_credential_configured(config_dir) {
            return Err(invalid(
                "GitHub credential is not configured in the local Runner Vault",
            ));
        }
        if !product_git_succeeds(config_dir, &repository, &["rev-parse", "--verify", "HEAD"])? {
            return Err(invalid(
                "existing Git repository has no commit; Developer will not auto-commit arbitrary existing work",
            ));
        }
        let branch = current_branch(config_dir, &repository)?;
        product_git_run(
            config_dir,
            &repository,
            &["fetch", "--prune", "origin"],
            "automatic authenticated fetch",
        )?;
        let mut upstream = product_git_output_optional(
            config_dir,
            &repository,
            &["rev-parse", "--symbolic-full-name", "@{upstream}"],
        )?;
        if let Some(value) = upstream.as_deref()
            && !value.starts_with("refs/remotes/origin/")
        {
            return Err(invalid(
                "current branch upstream is not the canonical origin remote",
            ));
        }
        if upstream.is_none() {
            let remote_ref = format!("refs/remotes/origin/{branch}");
            let upstream_name = format!("origin/{branch}");
            if product_git_succeeds(
                config_dir,
                &repository,
                &["show-ref", "--verify", "--quiet", &remote_ref],
            )? {
                product_git_run(
                    config_dir,
                    &repository,
                    &["branch", "--set-upstream-to", &upstream_name, &branch],
                    "automatic upstream configuration",
                )?;
            } else {
                let refspec = format!("HEAD:{branch}");
                product_git_run(
                    config_dir,
                    &repository,
                    &["push", "--set-upstream", "origin", &refspec],
                    "automatic safe initial branch push",
                )?;
            }
            upstream = product_git_output_optional(
                config_dir,
                &repository,
                &["rev-parse", "--symbolic-full-name", "@{upstream}"],
            )?;
        }
        if upstream.is_none() {
            return Err(invalid("repository upstream could not be established"));
        }

        let (ahead, behind) = ahead_behind(config_dir, &repository)?;
        if ahead > 0 && behind > 0 {
            return Err(invalid(
                "repository has diverged from origin; automatic lifecycle refuses history rewriting",
            ));
        }
        let dirty = !product_git_output(
            config_dir,
            &repository,
            &["status", "--porcelain=v1", "--untracked-files=normal"],
            "automatic worktree safety inspection",
        )?
        .is_empty();
        if behind > 0 {
            if dirty {
                return Err(invalid(
                    "repository is behind origin and has local changes; automatic lifecycle will not modify the worktree",
                ));
            }
            product_git_run(
                config_dir,
                &repository,
                &["pull", "--ff-only", "--no-rebase"],
                "automatic fast-forward synchronization",
            )?;
        } else if ahead > 0 {
            product_git_run(
                config_dir,
                &repository,
                &["push", "origin", "HEAD"],
                "automatic safe committed-ahead push",
            )?;
        }
    } else {
        if !github_credential_configured(config_dir) {
            return Err(invalid(
                "GitHub credential is not configured in the local Runner Vault",
            ));
        }
        let repository_name = local_project_base(&repository);
        let (repository_name, login, full_name, expected_remote) = match planned_remote {
            Some(planned) => planned,
            None => {
                let (login, full_name, expected_remote) =
                    available_private_github_remote(config_dir, &repository_name).await?;
                (repository_name, login, full_name, expected_remote)
            }
        };
        verify_publish_safety(config_dir, &repository)?;
        if initialized_now {
            product_git_run(
                config_dir,
                &repository,
                &["add", "-A"],
                "automatic initial staging",
            )?;
            let user_name = format!("user.name={login}");
            let user_email = format!("user.email={login}@users.noreply.github.com");
            product_git_run(
                config_dir,
                &repository,
                &[
                    "-c",
                    &user_name,
                    "-c",
                    &user_email,
                    "commit",
                    "--quiet",
                    "--allow-empty",
                    "-m",
                    "Initial commit",
                ],
                "automatic initial commit",
            )?;
        } else if !product_git_succeeds(
            config_dir,
            &repository,
            &["rev-parse", "--verify", "HEAD"],
        )? {
            return Err(invalid(
                "existing Git repository has no commit; Developer will not auto-commit arbitrary existing work",
            ));
        }
        let branch = current_branch(config_dir, &repository)?;
        let remote = create_private_github_remote(
            config_dir,
            &repository_name,
            &full_name,
            &expected_remote,
        )
        .await?;
        product_git_run(
            config_dir,
            &repository,
            &["remote", "add", "origin", &remote],
            "automatic canonical origin configuration",
        )?;
        let refspec = format!("HEAD:{branch}");
        product_git_run(
            config_dir,
            &repository,
            &["push", "--set-upstream", "origin", &refspec],
            "automatic private GitHub publication",
        )?;
    }

    let _configuration = configuration_write(transition)?;
    register_ready_repository(config_dir, input, &repository, leases)
}

fn github_repository_from_remote(remote: &str) -> Option<String> {
    let trimmed = remote.trim().trim_end_matches(".git");
    let path = trimmed.strip_prefix("https://github.com/")?;
    canonical_github_remote(path).ok()?;
    Some(path.to_string())
}

fn project_repository_for_git(config_dir: &Path, project: &str) -> Result<PathBuf, ProjectFailure> {
    require_model_visible(config_dir, project)?;
    let config = RuntimeConfig::load_or_default(config_dir)?;
    let entry = config
        .projects
        .get(project)
        .ok_or(ProjectFailure::ProjectNotFound)?;
    canonical_existing_dir(&entry.repository)
}

fn repository_operation_output(
    config_dir: &Path,
    operation: ManageProjectsOutputRepositoryOperationOperation,
    project: String,
    repository: PathBuf,
    reused: bool,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let remote = product_git_output(
        config_dir,
        &repository,
        &["config", "--get", "remote.origin.url"],
        "origin inspection",
    )?;
    let github_repository = github_repository_from_remote(&remote)
        .ok_or_else(|| invalid("repository origin is not a canonical GitHub HTTPS remote"))?;
    Ok(ManageProjectsOutput::RepositoryOperation(
        ManageProjectsOutputRepositoryOperation {
            github_repository,
            kind: ManageProjectsOutputRepositoryOperationKind::RepositoryOperation,
            operation,
            project,
            repository: repository.to_string_lossy().into_owned(),
            reused,
        },
    ))
}

fn matching_registered_clone(
    config_dir: &Path,
    expected_remote: &str,
) -> Result<Option<(String, PathBuf)>, ProjectFailure> {
    let config = RuntimeConfig::load_or_default(config_dir)?;
    for (name, project) in config.projects {
        let Ok(repository) = canonical_existing_dir(&project.repository) else {
            continue;
        };
        let Ok(remote) = product_git_output(
            config_dir,
            &repository,
            &["config", "--get", "remote.origin.url"],
            "origin inspection",
        ) else {
            continue;
        };
        if remote_matches(&remote, expected_remote) {
            return Ok(Some((name, repository)));
        }
    }
    Ok(None)
}

fn matching_unregistered_clone(
    config_dir: &Path,
    repository: &Path,
    expected_remote: &str,
) -> Option<PathBuf> {
    let canonical = canonical_existing_dir(&repository.to_string_lossy()).ok()?;
    let remote = product_git_output(
        config_dir,
        &canonical,
        &["config", "--get", "remote.origin.url"],
        "origin inspection",
    )
    .ok()?;
    remote_matches(&remote, expected_remote).then_some(canonical)
}

fn refresh_reused_clone(
    config_dir: &Path,
    repository: &Path,
    leases: &LeaseMap,
) -> Result<(), ProjectFailure> {
    product_git_run(
        config_dir,
        repository,
        &["fetch", "--prune", "origin"],
        "existing clone fetch",
    )?;
    if leases.live_leases().iter().any(|lease| lease.project_repository() == repository || lease.canonical_repository.as_path() == repository) {
        return Ok(());
    }
    let dirty = product_git_output(
        config_dir,
        repository,
        &["status", "--porcelain=v1", "--untracked-files=normal"],
        "existing clone clean-worktree validation",
    )?;
    if dirty.is_empty() {
        product_git_run(
            config_dir,
            repository,
            &["pull", "--ff-only", "--no-rebase"],
            "existing clone fast-forward pull",
        )?;
    }
    Ok(())
}

fn collision_safe_destination(root: &Path, owner: &str, name: &str) -> PathBuf {
    let primary = root.join(name);
    if !primary.exists() {
        return primary;
    }
    let owner_name = root.join(format!("{name}-{owner}"));
    if !owner_name.exists() {
        return owner_name;
    }
    for suffix in 2..=10_000 {
        let candidate = root.join(format!("{name}-{owner}-{suffix}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    root.join(format!("{name}-{owner}-{}", uuid::Uuid::new_v4()))
}

fn derived_project_name(config: &RuntimeConfig, owner: &str, name: &str) -> String {
    if !config.projects.contains_key(name) {
        return name.to_string();
    }
    let base = format!("{owner}-{name}");
    if !config.projects.contains_key(&base) {
        return base;
    }
    for suffix in 2..=10_000 {
        let candidate = format!("{base}-{suffix}");
        if !config.projects.contains_key(&candidate) {
            return candidate;
        }
    }
    format!("{base}-{}", uuid::Uuid::new_v4())
}

fn register_clone(
    config_dir: &Path,
    requested_project: Option<&str>,
    owner: &str,
    name: &str,
    repository: &Path,
    leases: &LeaseMap,
) -> Result<String, ProjectFailure> {
    let config = RuntimeConfig::load_or_default(config_dir)?;
    let project = requested_project
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| derived_project_name(&config, owner, name));
    if project.chars().any(char::is_control) {
        return Err(invalid("project name must not contain control characters"));
    }
    if let Some(existing) = config.projects.get(&project) {
        let existing = canonical_existing_dir(&existing.repository)?;
        if existing != repository {
            return Err(invalid(format!(
                "project {project:?} is already registered to a different repository"
            )));
        }
        crate::git_rules::onboard(repository)?;
        return Ok(project);
    }
    ensure_materialized_project(config_dir, &project, repository, leases)?;
    Ok(project)
}

pub fn clone_repository(
    config_dir: &Path,
    input: ManageProjectsInputCloneRepository,
    leases: &LeaseMap,
    transition: &tokio::sync::RwLock<()>,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let expected_remote = canonical_github_remote(&input.github_repository)?;
    let mut parts = input.github_repository.split('/');
    let owner = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();

    if !github_credential_configured(config_dir) {
        return Err(invalid(
            "GitHub credential is not configured in the local Runner Vault",
        ));
    }
    if let Some((project, repository)) = matching_registered_clone(config_dir, &expected_remote)? {
        refresh_reused_clone(config_dir, &repository, leases)?;
        return repository_operation_output(
            config_dir,
            ManageProjectsOutputRepositoryOperationOperation::Clone,
            project,
            repository,
            true,
        );
    }

    let root_text = repository_root(config_dir)?
        .ok_or_else(|| invalid("canonical host repository root is not configured"))?;
    let root = PathBuf::from(root_text);
    let metadata = std::fs::metadata(&root)
        .map_err(|_| invalid("canonical host repository root is unavailable"))?;
    if !metadata.is_dir() {
        return Err(invalid("canonical host repository root is not a directory"));
    }

    let primary = root.join(name);
    if let Some(repository) = matching_unregistered_clone(config_dir, &primary, &expected_remote) {
        refresh_reused_clone(config_dir, &repository, leases)?;
        let project = {
            let _configuration = configuration_write(transition)?;
            register_clone(
                config_dir,
                input.project.as_deref(),
                owner,
                name,
                &repository,
                leases,
            )?
        };
        return repository_operation_output(
            config_dir,
            ManageProjectsOutputRepositoryOperationOperation::Clone,
            project,
            repository,
            true,
        );
    }

    let destination = collision_safe_destination(&root, owner, name);
    let temporary = root.join(format!(".developer-clone-{}", uuid::Uuid::new_v4()));
    let created = (|| {
        let temporary_text = temporary.to_string_lossy().into_owned();
        product_git_run(
            config_dir,
            &root,
            &[
                "clone",
                "--origin",
                "origin",
                "--",
                &expected_remote,
                &temporary_text,
            ],
            "authenticated clone",
        )?;
        if destination.exists() {
            return Err(invalid("repository destination appeared during clone"));
        }
        std::fs::rename(&temporary, &destination)
            .map_err(|error| ProjectFailure::Internal(error.into()))?;
        let canonical = canonical_existing_dir(&destination.to_string_lossy())?;
        let remote = product_git_output(
            config_dir,
            &canonical,
            &["config", "--get", "remote.origin.url"],
            "origin verification",
        )?;
        if !remote_matches(&remote, &expected_remote) {
            return Err(invalid(
                "cloned repository origin does not match requested GitHub repository",
            ));
        }
        Ok(canonical)
    })();
    if created.is_err() {
        let _ = std::fs::remove_dir_all(&temporary);
    }
    let repository = created?;
    let project = {
        let _configuration = configuration_write(transition)?;
        register_clone(
            config_dir,
            input.project.as_deref(),
            owner,
            name,
            &repository,
            leases,
        )?
    };
    repository_operation_output(
        config_dir,
        ManageProjectsOutputRepositoryOperationOperation::Clone,
        project,
        repository,
        false,
    )
}

pub fn fetch_repository(
    config_dir: &Path,
    input: ManageProjectsInputFetchRepository,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let repository = project_repository_for_git(config_dir, &input.project)?;
    product_git_run(
        config_dir,
        &repository,
        &["fetch", "--prune", "origin"],
        "authenticated fetch",
    )?;
    repository_operation_output(
        config_dir,
        ManageProjectsOutputRepositoryOperationOperation::Fetch,
        input.project,
        repository,
        false,
    )
}

pub fn pull_repository(
    config_dir: &Path,
    input: ManageProjectsInputPullRepository,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let repository = project_repository_for_git(config_dir, &input.project)?;
    if leases.live_leases().iter().any(|lease| lease.project_repository() == repository || lease.canonical_repository.as_path() == repository) {
        return Err(ProjectFailure::ProjectInUse);
    }
    let dirty = product_git_output(
        config_dir,
        &repository,
        &["status", "--porcelain=v1", "--untracked-files=normal"],
        "clean-worktree validation",
    )?;
    if !dirty.is_empty() {
        return Err(invalid(
            "repository has local changes; pull requires a clean worktree",
        ));
    }
    product_git_run(
        config_dir,
        &repository,
        &["pull", "--ff-only", "--no-rebase"],
        "authenticated fast-forward pull",
    )?;
    repository_operation_output(
        config_dir,
        ManageProjectsOutputRepositoryOperationOperation::Pull,
        input.project,
        repository,
        false,
    )
}

pub fn push_repository(
    config_dir: &Path,
    input: ManageProjectsInputPushRepository,
    leases: &LeaseMap,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    let repository = project_repository_for_git(config_dir, &input.project)?;
    let remote = product_git_output(
        config_dir,
        &repository,
        &["config", "--get", "remote.origin.url"],
        "safe publication origin inspection",
    )?;
    if github_repository_from_remote(&remote).is_none() {
        return Err(invalid(
            "safe publication requires a canonical GitHub HTTPS origin",
        ));
    }
    let branch = current_branch(config_dir, &repository)?;
    let upstream = product_git_output_optional(
        config_dir,
        &repository,
        &["rev-parse", "--symbolic-full-name", "@{upstream}"],
    )?
    .filter(|value| value.starts_with("refs/remotes/origin/"))
    .ok_or_else(|| invalid("safe publication requires an origin upstream"))?;
    let expected_upstream = format!("refs/remotes/origin/{branch}");
    if upstream != expected_upstream {
        return Err(invalid(
            "safe publication requires the current branch to track the matching origin branch",
        ));
    }
    let dirty = !product_git_output(
        config_dir,
        &repository,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "--untracked-files=normal",
        ],
        "safe publication worktree inspection",
    )?
    .is_empty();
    if dirty {
        return Err(invalid(
            "safe publication requires a clean worktree and never auto-commits local changes",
        ));
    }
    let active = owner_repository_busy(config_dir, &repository, leases)?;
    if active {
        return Err(invalid(
            "safe publication requires active repository work and managed executions to finish",
        ));
    }

    product_git_run(
        config_dir,
        &repository,
        &["fetch", "--prune", "origin"],
        "safe publication authenticated fetch",
    )?;
    let (ahead, behind) = ahead_behind(config_dir, &repository)?;
    if behind > 0 {
        return Err(invalid(if ahead > 0 {
            "safe publication refuses a diverged branch"
        } else {
            "safe publication refuses a branch behind origin"
        }));
    }
    if ahead > 0 {
        product_git_run(
            config_dir,
            &repository,
            &["push", "origin", "HEAD"],
            "safe committed-ahead publication",
        )?;
        let (after_ahead, after_behind) = ahead_behind(config_dir, &repository)?;
        if after_ahead != 0 || after_behind != 0 {
            return Err(invalid(
                "safe publication completed without reaching synchronized upstream state",
            ));
        }
    }
    repository_operation_output(
        config_dir,
        ManageProjectsOutputRepositoryOperationOperation::Push,
        input.project,
        repository,
        ahead == 0,
    )
}

fn exact_sha(sha: &str) -> bool {
    sha.len() == 40
        && sha
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn git_command(repository: &Path) -> Command {
    let mut command = Command::new(crate::platform::git_program(None));
    command
        .arg("-C")
        .arg(repository)
        .env("GIT_TERMINAL_PROMPT", "0");
    command
}

fn git_run(repository: &Path, args: &[&str], stage: &str) -> Result<(), ProjectFailure> {
    let status = git_command(repository)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| ProjectFailure::Internal(error.into()))?;
    if !status.success() {
        return Err(invalid(format!(
            "Git repository materialization failed during {stage}"
        )));
    }
    Ok(())
}

fn git_output(repository: &Path, args: &[&str], stage: &str) -> Result<String, ProjectFailure> {
    let output = git_command(repository)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| ProjectFailure::Internal(error.into()))?;
    if !output.status.success() {
        return Err(invalid(format!(
            "Git repository materialization failed during {stage}"
        )));
    }
    String::from_utf8(output.stdout)
        .map(|text| text.trim().to_string())
        .map_err(|error| ProjectFailure::Internal(error.into()))
}

fn validate_git_ref(git_ref: &str) -> Result<(), ProjectFailure> {
    if git_ref.is_empty() || git_ref.starts_with('-') || git_ref.chars().any(char::is_whitespace) {
        return Err(invalid("git_ref is not a safe Git ref"));
    }
    let status = Command::new(crate::platform::git_program(None))
        .args(["check-ref-format", "--allow-onelevel", git_ref])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| ProjectFailure::Internal(error.into()))?;
    if !status.success() {
        return Err(invalid("git_ref is not a valid Git ref"));
    }
    Ok(())
}

fn verify_local_git_state(
    repository: &Path,
    expected_remote: &str,
) -> Result<PathBuf, ProjectFailure> {
    let metadata =
        std::fs::symlink_metadata(repository).map_err(|_| ProjectFailure::RepositoryNotFound)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(invalid(
            "repository must be a real directory, not a symlink",
        ));
    }
    let canonical =
        std::fs::canonicalize(repository).map_err(|_| ProjectFailure::RepositoryNotFound)?;
    if canonical != repository {
        return Err(invalid("repository path must already be canonical"));
    }
    let top = git_output(
        repository,
        &["rev-parse", "--show-toplevel"],
        "worktree validation",
    )?;
    let canonical_top =
        std::fs::canonicalize(top).map_err(|_| invalid("Git worktree root is unavailable"))?;
    if canonical_top != canonical {
        return Err(invalid("repository must be the exact Git worktree root"));
    }
    let actual_remote = git_output(
        repository,
        &["config", "--get", "remote.origin.url"],
        "origin validation",
    )?;
    if !remote_matches(&actual_remote, expected_remote) {
        return Err(invalid(
            "repository origin does not match github_repository",
        ));
    }
    let dirty = git_output(
        repository,
        &["status", "--porcelain=v1", "--untracked-files=normal"],
        "clean-worktree validation",
    )?;
    if !dirty.is_empty() {
        return Err(invalid(
            "repository has dirty or untracked work and cannot be materialized",
        ));
    }
    Ok(canonical)
}

fn fetch_exact_commit(
    repository: &Path,
    git_ref: &str,
    sha: &str,
    leases: &LeaseMap,
) -> Result<(), ProjectFailure> {
    git_run(
        repository,
        &["fetch", "--no-tags", "--force", "origin", git_ref],
        "authenticated fetch",
    )?;
    let fetched = git_output(
        repository,
        &["rev-parse", "FETCH_HEAD^{commit}"],
        "fetched ref verification",
    )?;
    if fetched != sha {
        return Err(invalid(
            "git_ref does not resolve to the requested exact sha",
        ));
    }
    let head = git_output(
        repository,
        &["rev-parse", "HEAD^{commit}"],
        "HEAD validation",
    )
    .unwrap_or_default();
    if head != sha {
        let canonical =
            std::fs::canonicalize(repository).map_err(|_| ProjectFailure::RepositoryNotFound)?;
        if leases.live_leases().iter().any(|lease| lease.project_repository() == canonical) {
            return Err(ProjectFailure::ProjectInUse);
        }
        git_run(
            repository,
            &["checkout", "--detach", sha],
            "exact detached checkout",
        )?;
    }
    Ok(())
}

fn ensure_materialized_project(
    config_dir: &Path,
    project_name: &str,
    repository: &Path,
    leases: &LeaseMap,
) -> Result<(), ProjectFailure> {
    let mut config = RuntimeConfig::load_or_default(config_dir)?;
    if !config.projects.contains_key(project_name) && crate::workspace::has_managed_branches(config_dir, repository)? {
        return Err(ProjectFailure::ProjectInUse);
    }
    ensure_unique_registration(&config, project_name, repository)?;
    match config.projects.get_mut(project_name) {
        Some(project) => {
            let current = std::fs::canonicalize(&project.repository).ok();
            if current.as_deref() == Some(repository) {
                return Ok(());
            }
            if current
                .as_ref()
                .is_some_and(|path| leases.live_leases().iter().any(|lease| lease.project_repository() == path || lease.canonical_repository.as_path() == path)
                    || crate::workspace::has_managed_branches(config_dir, path).unwrap_or(true))
            {
                return Err(ProjectFailure::ProjectInUse);
            }
            project.repository = repository.to_string_lossy().into_owned();
        }
        None => {
            config.projects.insert(
                project_name.to_string(),
                ProjectConfig {
                    repository: repository.to_string_lossy().into_owned(),
                    workspace_id: None,
                    visible: true,
                    instructions: String::new(),
                    execution_target: None,
                },
            );
        }
    }
    crate::git_rules::onboard(repository)?;
    config.save(config_dir)?;
    Ok(())
}

pub(crate) fn materialize_repository(
    config_dir: &Path,
    input: crate::contract::ManageProjectsInputMaterialize,
    leases: &LeaseMap,
    transition: &tokio::sync::RwLock<()>,
) -> Result<ManageProjectsOutput, ProjectFailure> {
    if !exact_sha(&input.sha) {
        return Err(invalid(
            "sha must be an exact lowercase 40-hex Git commit id",
        ));
    }
    validate_git_ref(&input.git_ref)?;
    let remote = canonical_github_remote(&input.github_repository)?;
    let destination = materialize_destination(&input.repository)?;

    let canonical = if destination.exists() {
        let canonical = verify_local_git_state(&destination, &remote)?;
        fetch_exact_commit(&canonical, &input.git_ref, &input.sha, leases)?;
        canonical
    } else {
        let parent = destination
            .parent()
            .ok_or_else(|| invalid("repository parent is unavailable"))?;
        let temporary = parent.join(format!(
            ".repository-runtime-materialize-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir(&temporary).map_err(|error| ProjectFailure::Internal(error.into()))?;
        let created = (|| {
            git_run(
                &temporary,
                &["init", "--quiet"],
                "temporary repository initialization",
            )?;
            git_run(
                &temporary,
                &["remote", "add", "origin", &remote],
                "canonical origin configuration",
            )?;
            let canonical_temporary = verify_local_git_state(&temporary, &remote)?;
            fetch_exact_commit(&canonical_temporary, &input.git_ref, &input.sha, leases)?;
            if destination.exists() {
                return Err(invalid(
                    "repository destination appeared during materialization",
                ));
            }
            std::fs::rename(&temporary, &destination)
                .map_err(|error| ProjectFailure::Internal(error.into()))?;
            std::fs::canonicalize(&destination).map_err(|_| ProjectFailure::RepositoryNotFound)
        })();
        if created.is_err() {
            let _ = std::fs::remove_dir_all(&temporary);
        }
        created?
    };

    let head = git_output(
        &canonical,
        &["rev-parse", "HEAD^{commit}"],
        "final sha verification",
    )?;
    if head != input.sha {
        return Err(invalid(
            "materialized repository HEAD does not equal requested sha",
        ));
    }
    verify_local_git_state(&canonical, &remote)?;
    let _configuration = configuration_write(transition)?;
    ensure_materialized_project(config_dir, &input.project, &canonical, leases)?;
    Ok(mutation())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_sync_disposition_refuses_every_unsafe_git_family() {
        assert_eq!(
            sync_disposition(true, true, true, false, Some(0), Some(0), false).0,
            "ready"
        );
        assert_eq!(
            sync_disposition(true, true, true, false, Some(0), Some(2), false).0,
            "behind"
        );
        assert_eq!(
            sync_disposition(true, true, true, false, Some(2), Some(0), false).0,
            "ready"
        );
        for (canonical, branch, upstream, dirty, ahead, behind, active) in [
            (false, true, true, false, Some(0), Some(0), false),
            (true, false, true, false, Some(0), Some(0), false),
            (true, true, false, false, Some(0), Some(0), false),
            (true, true, true, true, Some(0), Some(0), false),
            (true, true, true, false, Some(1), Some(1), false),
            (true, true, true, false, None, None, false),
            (true, true, true, false, Some(0), Some(0), true),
        ] {
            let (state, reason) =
                sync_disposition(canonical, branch, upstream, dirty, ahead, behind, active);
            assert_eq!(state, "blocked");
            assert!(!reason.is_empty());
        }
        for remote in [
            "https://github.com/Owner/Repo.git",
            "git@github.com:Owner/Repo.git",
            "ssh://git@github.com/Owner/Repo.git",
        ] {
            assert_eq!(
                sync_github_origin(remote).as_deref(),
                Some("https://github.com/owner/repo.git")
            );
        }
        assert!(sync_github_origin("https://token@github.com/owner/repo.git").is_none());
        assert!(sync_github_origin("/local/path").is_none());
    }

    #[test]
    fn create_inherits_runtime_defaults() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-defaults-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("repo");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        git_run(&repository, &["init", "--quiet"], "test repository setup").unwrap();
        let canonical = std::fs::canonicalize(&repository).unwrap();
        std::fs::write(
            config_dir.join("runtime.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "servers": {
                    "gitnexus": {"lifecycle":"owner","execution_binding":"repository","command":"gitnexus","args":["mcp"]},
                    "shrimp": {"lifecycle":"owner","execution_binding":"repository","command":"shrimp"},
                    "lsp": {"lifecycle":"owner","execution_binding":"repository","command":"mcpls"}
                },
                "enabled_skills": ["chrome-devtools"],
                "removed_skills": [],
                "projects": {}
            }))
            .unwrap(),
        )
        .unwrap();
        let input: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"create",
            "project":"sample",
            "working_dirs":[canonical]
        }))
        .unwrap();
        let ManageProjectsInput::Create(input) = input else {
            panic!("expected create input");
        };
        register_ready_repository(&config_dir, input, &canonical, &LeaseMap::default()).unwrap();
        let config = RuntimeConfig::load(&config_dir).unwrap();
        let project = config.projects.get("sample").unwrap();
        assert!(config.servers.values().all(|server| server.enabled));
        assert!(
            serde_json::to_value(project)
                .unwrap()
                .get("servers")
                .is_none()
        );
        assert_eq!(config.enabled_skills, vec!["chrome-devtools"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn automatic_create_targets_repository_root_and_fails_before_local_mutation_without_github()
     {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-auto-create-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repositories = root.join("repositories");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repositories).unwrap();
        set_repository_root(&config_dir, &repositories.to_string_lossy()).unwrap();

        let destination = automatic_repository_destination(&config_dir, "new-repository").unwrap();
        assert_eq!(destination, repositories.join("new-repository"));
        assert!(!destination.exists());
        assert!(automatic_repository_destination(&config_dir, "bad/name").is_err());

        let input: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"create",
            "project":"new-repository"
        }))
        .unwrap();
        let ManageProjectsInput::Create(input) = input else {
            panic!("expected create input");
        };
        let transition = tokio::sync::RwLock::new(());
        let failure =
            create_ready_repository(&config_dir, input, &LeaseMap::default(), &transition)
                .await
                .unwrap_err();
        assert!(matches!(
            failure,
            ProjectFailure::InvalidConfig(ref message)
                if message.contains("GitHub credential is not configured")
        ));
        assert!(
            !destination.exists(),
            "credential preflight must precede local creation"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn configuration_commit_is_fail_fast_when_busy() {
        let transition = tokio::sync::RwLock::new(());
        let _reader = transition.read().await;
        assert!(matches!(
            configuration_write(&transition),
            Err(ProjectFailure::ConfigurationBusy)
        ));
    }

    #[tokio::test]
    async fn safe_create_requires_github_before_initializing_non_git_folder() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-safe-create-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("new-repository");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();

        let input: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"create",
            "project":"new-repository",
            "working_dirs":[repository]
        }))
        .unwrap();
        let ManageProjectsInput::Create(input) = input else {
            panic!("expected create input");
        };
        let transition = tokio::sync::RwLock::new(());
        let failure =
            create_ready_repository(&config_dir, input, &LeaseMap::default(), &transition)
                .await
                .unwrap_err();
        match failure {
            ProjectFailure::InvalidConfig(message) => {
                assert!(message.contains("GitHub credential is not configured"));
            }
            other => panic!("unexpected failure: {other:?}"),
        }
        assert!(
            !repository.join(".git").exists(),
            "missing credentials must fail before Git initialization"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn safe_push_blocks_dirty_worktree_before_network_publication() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-safe-push-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("repo");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        git_run(
            &repository,
            &["init", "--quiet", "--initial-branch=main"],
            "test repository setup",
        )
        .unwrap();
        git_run(
            &repository,
            &["config", "user.name", "Developer Test"],
            "test git identity",
        )
        .unwrap();
        git_run(
            &repository,
            &["config", "user.email", "developer-test@example.invalid"],
            "test git identity",
        )
        .unwrap();
        std::fs::write(repository.join("tracked.txt"), "initial").unwrap();
        git_run(&repository, &["add", "tracked.txt"], "test staging").unwrap();
        git_run(
            &repository,
            &["commit", "--quiet", "-m", "initial"],
            "test commit",
        )
        .unwrap();
        git_run(
            &repository,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/example/repo.git",
            ],
            "test origin",
        )
        .unwrap();
        let head = git_output(&repository, &["rev-parse", "HEAD"], "test HEAD").unwrap();
        git_run(
            &repository,
            &["update-ref", "refs/remotes/origin/main", &head],
            "test remote ref",
        )
        .unwrap();
        git_run(
            &repository,
            &["branch", "--set-upstream-to", "origin/main", "main"],
            "test upstream",
        )
        .unwrap();
        let canonical = std::fs::canonicalize(&repository).unwrap();
        ensure_materialized_project(&config_dir, "repo", &canonical, &LeaseMap::default()).unwrap();
        std::fs::write(repository.join("tracked.txt"), "dirty").unwrap();

        let input: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"push_repository",
            "project":"repo"
        }))
        .unwrap();
        let ManageProjectsInput::PushRepository(input) = input else {
            panic!("expected push input");
        };
        let failure = push_repository(&config_dir, input, &LeaseMap::default()).unwrap_err();
        match failure {
            ProjectFailure::InvalidConfig(message) => {
                assert!(message.contains("clean worktree"));
            }
            other => panic!("unexpected failure: {other:?}"),
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn create_zip_uses_committed_head_and_excludes_worktree_only_files() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-source-archive-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("repo");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        git_run(
            &repository,
            &["init", "--quiet", "--initial-branch=main"],
            "test repository setup",
        )
        .unwrap();
        git_run(
            &repository,
            &["config", "user.name", "Developer Test"],
            "test git identity",
        )
        .unwrap();
        git_run(
            &repository,
            &["config", "user.email", "developer-test@example.invalid"],
            "test git identity",
        )
        .unwrap();

        std::fs::write(
            repository.join(".gitignore"),
            "target/\nnode_modules/\ndist/\nbuild/\n.venv/\n",
        )
        .unwrap();
        std::fs::write(repository.join("tracked.txt"), "committed").unwrap();
        git_run(
            &repository,
            &["add", ".gitignore", "tracked.txt"],
            "test staging",
        )
        .unwrap();
        git_run(
            &repository,
            &["commit", "--quiet", "-m", "committed source"],
            "test commit",
        )
        .unwrap();

        let canonical = std::fs::canonicalize(&repository).unwrap();
        ensure_materialized_project(&config_dir, "repo", &canonical, &LeaseMap::default()).unwrap();

        std::fs::write(repository.join("tracked.txt"), "dirty worktree").unwrap();
        std::fs::write(repository.join("untracked.txt"), "not committed").unwrap();
        for (directory, file) in [
            ("target", "generated.bin"),
            ("node_modules", "package.js"),
            ("dist", "bundle.js"),
            ("build", "artifact.bin"),
            (".venv", "python.exe"),
        ] {
            let path = repository.join(directory);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join(file), "generated").unwrap();
        }

        let input: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action": "create_zip",
            "project": "repo"
        }))
        .unwrap();
        let output = manage(&config_dir, input, &LeaseMap::default()).unwrap();
        let output = serde_json::to_value(output).unwrap();
        assert_eq!(output["kind"], "repository_archive");
        assert_eq!(output["format"], "zip");
        assert_eq!(output["scope"], "committed HEAD source snapshot");
        let archive = PathBuf::from(output["path"].as_str().unwrap());
        assert!(archive.exists());

        let listed = std::process::Command::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; $zip=[System.IO.Compression.ZipFile]::OpenRead($env:DEVELOPER_ARCHIVE_PATH); try { $zip.Entries | ForEach-Object { $_.FullName } } finally { $zip.Dispose() }",
            ])
            .env("DEVELOPER_ARCHIVE_PATH", &archive)
            .output()
            .unwrap();
        assert!(
            listed.status.success(),
            "{}",
            String::from_utf8_lossy(&listed.stderr)
        );
        let entries = String::from_utf8(listed.stdout).unwrap();
        let entries = entries.lines().map(str::trim).collect::<Vec<_>>();
        assert!(entries.contains(&".gitignore"));
        assert!(entries.contains(&"tracked.txt"));
        for absent in [
            "untracked.txt",
            "target/generated.bin",
            "node_modules/package.js",
            "dist/bundle.js",
            "build/artifact.bin",
            ".venv/python.exe",
        ] {
            assert!(!entries.contains(&absent), "{absent} must not be archived");
        }
        assert_eq!(
            std::fs::read_to_string(repository.join("tracked.txt")).unwrap(),
            "dirty worktree"
        );

        std::fs::remove_dir_all(root).unwrap();
    }
    fn publication_safety_recognizes_sensitive_paths_and_https_github_only() {
        assert!(sensitive_publish_path(".env"));
        assert!(sensitive_publish_path("secrets/id_ed25519"));
        assert!(sensitive_publish_path("certs/client.p12"));
        assert!(!sensitive_publish_path("src/environment.rs"));
        assert_eq!(
            github_repository_from_remote("https://github.com/example/repo.git").as_deref(),
            Some("example/repo")
        );
        assert!(github_repository_from_remote("http://github.com/example/repo.git").is_none());
    }

    #[test]
    fn inspect_repository_resolves_git_root_and_metadata() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-inspect-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("video-studio");
        let nested = repository.join("src");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&nested).unwrap();
        git_run(&repository, &["init", "--quiet"], "test repository setup").unwrap();
        git_run(
            &repository,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/example/video-studio.git",
            ],
            "test origin setup",
        )
        .unwrap();

        let input: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"inspect_repository",
            "repository":nested
        }))
        .unwrap();
        let output = manage(&config_dir, input, &LeaseMap::default()).unwrap();
        let ManageProjectsOutput::RepositoryInspection(inspection) = output else {
            panic!("expected repository inspection");
        };
        assert_eq!(
            PathBuf::from(&inspection.repository),
            std::fs::canonicalize(&repository).unwrap()
        );
        assert_eq!(inspection.suggested_project, "video-studio");
        assert_eq!(
            inspection.origin.as_deref(),
            Some("https://github.com/example/video-studio.git")
        );
        assert!(
            inspection
                .branch
                .as_deref()
                .is_some_and(|branch| !branch.is_empty())
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn initialize_repository_is_explicit_and_returns_git_root() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-initialize-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("new-project");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();

        let inspect: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"inspect_repository",
            "repository":repository
        }))
        .unwrap();
        let failure = manage(&config_dir, inspect, &LeaseMap::default()).unwrap_err();
        match failure {
            ProjectFailure::InvalidConfig(message) => {
                assert_eq!(message, "selected folder is not inside a Git worktree");
            }
            other => panic!("unexpected failure: {other:?}"),
        }
        assert!(!repository.join(".git").exists());

        let initialize: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action":"initialize_repository",
            "repository":repository
        }))
        .unwrap();
        let output = manage(&config_dir, initialize, &LeaseMap::default()).unwrap();
        let ManageProjectsOutput::RepositoryInspection(inspection) = output else {
            panic!("expected repository inspection after initialization");
        };
        assert!(repository.join(".git").is_dir());
        assert_eq!(
            PathBuf::from(&inspection.repository),
            std::fs::canonicalize(&repository).unwrap()
        );
        assert_eq!(inspection.suggested_project, "new-project");
        assert!(inspection.origin.is_none());
        assert!(
            RuntimeConfig::load_or_default(&config_dir)
                .unwrap()
                .projects
                .is_empty()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn resolve_repository_accepts_registered_project_name_or_path() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-alias-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("repo");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        std::fs::write(
            config_dir.join("runtime.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "servers": {}, "enabled_skills": [], "removed_skills": [],
                "projects": {"sample":{"repository":repository}}
            }))
            .unwrap(),
        )
        .unwrap();
        let by_name = resolve_repository(&config_dir, "sample").unwrap();
        let by_path = resolve_repository(&config_dir, repository.to_str().unwrap()).unwrap();
        assert_eq!(by_name.project_name, "sample");
        assert_eq!(by_name.canonical_repository, by_path.canonical_repository);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn hidden_projects_remain_owner_visible_but_are_model_invisible() {
        let root = std::env::temp_dir().join(format!(
            "repository-runtime-project-visibility-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let visible_repo = root.join("visible");
        let hidden_repo = root.join("hidden");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&visible_repo).unwrap();
        std::fs::create_dir_all(&hidden_repo).unwrap();
        std::fs::write(
            config_dir.join("runtime.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "servers": {},
                "enabled_skills": [],
                "removed_skills": [],
                "projects": {
                    "visible": {
                        "repository": visible_repo,
                        "visible": true
                    },
                    "hidden": {
                        "repository": hidden_repo,
                        "visible": false
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();

        assert!(resolve_repository(&config_dir, "visible").is_ok());
        assert!(matches!(
            resolve_repository(&config_dir, "hidden"),
            Err(ProjectFailure::ProjectNotFound)
        ));
        assert!(resolve_repository(&config_dir, hidden_repo.to_str().unwrap()).is_err());

        let model = serde_json::to_value(list(&config_dir, &LeaseMap::default()).unwrap()).unwrap();
        let owner =
            serde_json::to_value(owner_list(&config_dir, &LeaseMap::default()).unwrap()).unwrap();
        assert_eq!(model["projects"].as_array().unwrap().len(), 1);
        assert_eq!(model["projects"][0]["name"], "visible");
        assert_eq!(owner["projects"].as_array().unwrap().len(), 2);
        assert_eq!(
            owner["projects"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["name"] == "hidden")
                .unwrap()["visible"],
            false
        );

        set_visibility(&config_dir, "hidden", true).unwrap();
        assert!(resolve_repository(&config_dir, "hidden").is_ok());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn project_membership_commands_are_not_a_public_model_operation() {
        for enabled in [false, true] {
            assert!(
                serde_json::from_value::<ManageProjectsInput>(serde_json::json!({
                    "action":"set_server","project":"sample","server":"stitch","enabled":enabled
                }))
                .is_err()
            );
        }
    }

    #[test]
    fn browser_component_state_is_runner_global_without_project_membership() {
        let mut config = RuntimeConfig::default();
        config.servers.insert(
            BROWSER_SERVER.into(),
            serde_json::from_value(serde_json::json!({
                "lifecycle":"owner",
                "execution_binding":"host",
                "command":"fixture-browser",
                "enabled":true
            }))
            .unwrap(),
        );
        assert!(browser_enabled(&config));
        config.servers.get_mut(BROWSER_SERVER).unwrap().enabled = false;
        assert!(!browser_enabled(&config));
        config.servers.clear();
        assert!(!browser_enabled(&config));
    }

    #[test]
    fn repository_clone_selection_is_explicit_collision_safe_and_secret_free() {
        let root = std::env::temp_dir().join(format!(
            "developer-repository-collision-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(root.join("sample")).unwrap();
        assert_eq!(
            collision_safe_destination(&root, "owner", "sample"),
            root.join("sample-owner")
        );
        std::fs::create_dir_all(root.join("sample-owner")).unwrap();
        assert_eq!(
            collision_safe_destination(&root, "owner", "sample"),
            root.join("sample-owner-2")
        );

        let clone: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action": "clone_repository",
            "github_repository": "owner/sample"
        }))
        .unwrap();
        assert!(matches!(clone, ManageProjectsInput::CloneRepository(_)));
        let catalog: ManageProjectsInput = serde_json::from_value(serde_json::json!({
            "action": "list_remote_repositories",
            "page": 1,
            "per_page": 50
        }))
        .unwrap();
        assert!(matches!(
            catalog,
            ManageProjectsInput::ListRemoteRepositories(_)
        ));

        let sentinel = "github_pat_DO_NOT_LEAK";
        let command = product_git_command(&root, &root).unwrap();
        let envs = command.get_envs().collect::<Vec<_>>();
        let debug = format!("{:?} {:?}", command.get_args().collect::<Vec<_>>(), envs);
        assert!(!debug.contains(sentinel));
        assert_eq!(
            envs.iter()
                .find(|(key, _)| *key == "GIT_CONFIG_COUNT")
                .and_then(|(_, value)| *value)
                .and_then(|value| value.to_str()),
            Some("2")
        );
        assert_eq!(
            envs.iter()
                .find(|(key, _)| *key == "GIT_CONFIG_KEY_0")
                .and_then(|(_, value)| *value)
                .and_then(|value| value.to_str()),
            Some("credential.helper")
        );
        assert_eq!(
            envs.iter()
                .find(|(key, _)| *key == "GIT_CONFIG_VALUE_0")
                .and_then(|(_, value)| *value)
                .and_then(|value| value.to_str()),
            Some("")
        );
        assert_eq!(
            envs.iter()
                .find(|(key, _)| *key == "GIT_CONFIG_KEY_1")
                .and_then(|(_, value)| *value)
                .and_then(|value| value.to_str()),
            Some("credential.https://github.com.helper")
        );
        assert!(
            !canonical_github_remote("owner/sample")
                .unwrap()
                .contains(sentinel)
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn branch_workspace_preserved_roots_block_project_removal_and_reassignment() {
        let root = std::env::temp_dir().join(format!("developer-branch-project-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repo");
        let alternate = root.join("alternate");
        std::fs::create_dir_all(&repository).unwrap();
        std::fs::create_dir_all(&alternate).unwrap();
        git_run(&alternate, &["init", "--quiet", "--initial-branch=main"], "alternate fixture init").unwrap();
        git_run(&repository, &["init", "--quiet", "--initial-branch=main"], "fixture init").unwrap();
        git_run(&repository, &["-c", "user.name=Fixture", "-c", "user.email=fixture@localhost", "commit", "--quiet", "--allow-empty", "-m", "Fixture"], "fixture commit").unwrap();
        std::fs::write(root.join("runtime.json"), serde_json::to_vec(&serde_json::json!({
            "projects":{"Project":{"repository":repository}}
        })).unwrap()).unwrap();
        let branch = crate::workspace::repository_branch(&root, "Project", &repository, Some("feature/preserved"), Some("main")).unwrap();
        let leases = LeaseMap::default();
        assert!(leases.live_leases().is_empty());
        for args in [serde_json::json!({"action":"delete","project":"Project"}),
            serde_json::json!({"action":"set_working_dirs","project":"Project","working_dirs":[alternate]})] {
            let result = manage(&root, serde_json::from_value(args).unwrap(), &leases);
            assert!(matches!(result, Err(ProjectFailure::ProjectInUse)), "{result:?}");
        }
        assert!(matches!(ensure_materialized_project(&root, "Project", &alternate, &leases), Err(ProjectFailure::ProjectInUse)));
        assert!(matches!(ensure_materialized_project(&root, "Other", &branch.root, &leases), Err(ProjectFailure::ProjectInUse)));
        let create = serde_json::from_value::<ManageProjectsInput>(serde_json::json!({"action":"create","project":"Other","working_dirs":[branch.root]})).unwrap();
        let ManageProjectsInput::Create(create) = create else { unreachable!() };
        assert!(matches!(register_ready_repository(&root, create, &branch.root, &leases), Err(ProjectFailure::ProjectInUse)));
        assert!(branch.root.exists());
        assert_eq!(RuntimeConfig::load(&root).unwrap().projects["Project"].repository, repository.to_string_lossy());
        let mut config = RuntimeConfig::load(&root).unwrap();
        config.projects.insert("Unrelated".into(), ProjectConfig {
            repository: alternate.to_string_lossy().into_owned(), workspace_id: None,
            visible: true, instructions: String::new(), execution_target: None,
        });
        config.save(&root).unwrap();
        manage(&root, serde_json::from_value(serde_json::json!({"action":"delete","project":"Unrelated"})).unwrap(), &leases).unwrap();
        assert!(RuntimeConfig::load(&root).unwrap().projects.contains_key("Project"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ephemeral_promotion_requires_existing_git_and_preserves_workspace_identity() {
        let root = std::env::temp_dir().join(format!(
            "developer-workspace-promotion-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        RuntimeConfig::default().save(&config_dir).unwrap();

        let ephemeral =
            crate::workspace::create_ephemeral(&config_dir, Some("promotion fixture")).unwrap();
        let workspace_id = ephemeral.id.clone();
        let state_key_before = crate::workspace::state_key(&config_dir, &ephemeral.root).unwrap();

        let failure = promote_ephemeral_workspace(&config_dir, &workspace_id, "promoted-project")
            .unwrap_err();
        assert!(matches!(
            failure,
            ProjectFailure::InvalidConfig(_) | ProjectFailure::RepositoryNotFound
        ));
        let after_failure = RuntimeConfig::load(&config_dir).unwrap();
        assert!(
            after_failure
                .ephemeral_workspaces
                .contains_key(&workspace_id)
        );
        assert!(!after_failure.projects.contains_key("promoted-project"));

        git_run(
            &ephemeral.root,
            &["init", "--quiet"],
            "promotion fixture Git initialization",
        )
        .unwrap();
        let snapshot =
            promote_ephemeral_workspace(&config_dir, &workspace_id, "promoted-project").unwrap();
        assert_eq!(snapshot.project_name, "promoted-project");
        assert_eq!(snapshot.canonical_repository, ephemeral.root);

        let promoted = RuntimeConfig::load(&config_dir).unwrap();
        assert!(!promoted.ephemeral_workspaces.contains_key(&workspace_id));
        assert_eq!(
            promoted.projects["promoted-project"]
                .workspace_id
                .as_deref(),
            Some(workspace_id.as_str())
        );
        assert_eq!(
            crate::workspace::state_key(&config_dir, &snapshot.canonical_repository).unwrap(),
            state_key_before
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn materialize_grammar_is_canonical_and_traversal_free() {
        assert!(safe_content_path(Path::new("/content/repository")));
        assert!(safe_content_path(Path::new("/content/nested/repository")));
        assert!(!safe_content_path(Path::new("/content")));
        assert!(!safe_content_path(Path::new("/content/../tmp/repository")));
        assert!(!safe_content_path(Path::new("/tmp/repository")));
        assert_eq!(
            canonical_github_remote("Celloshaa/remote-repository-runtime-developer").unwrap(),
            "https://github.com/Celloshaa/remote-repository-runtime-developer.git"
        );
        assert!(canonical_github_remote("Celloshaa/repo.git").is_err());
        assert!(exact_sha("0123456789abcdef0123456789abcdef01234567"));
    }

    #[test]
    fn doctor_report_roundtrips_through_the_canonical_output_contract() {
        let root = std::env::temp_dir().join(format!(
            "developer-doctor-contract-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let report = super::super::runtime_recovery::doctor(&root).unwrap();
        let output: ManageProjectsOutput = serde_json::from_value(report.clone())
            .expect("Runner doctor output must match its generated public schema");
        assert_eq!(serde_json::to_value(output).unwrap(), report);
        for field in [
            "host_files_configured",
            "components_ready",
            "model_work_ready",
        ] {
            assert!(report[field].is_boolean());
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Active Workspace publication intentionally does not reuse the lifecycle-only
/// clean/Project-idle requirements of push_repository. Git pushes committed HEAD.
pub(crate) fn publish_current_branch(config_dir: &Path, repository: &Path, assigned: Option<&str>) -> anyhow::Result<Value> {
    fn error(error: ProjectFailure) -> anyhow::Error {
        match error { ProjectFailure::InvalidConfig(message) => anyhow::anyhow!(message), ProjectFailure::Internal(error) => error, _ => anyhow::anyhow!("Git publication configuration is unavailable") }
    }
    let branch = current_branch(config_dir, repository).map_err(error)?;
    if assigned.is_some_and(|assigned| assigned != branch) { anyhow::bail!("Workspace branch drift: reopen the assigned branch before publication"); }
    crate::git_rules::load(repository)?; // Verify the canonical hook; Git invokes the evaluator.
    let commit = product_git_output(config_dir, repository, &["rev-parse", "--verify", "HEAD^{commit}"], "committed HEAD inspection").map_err(error)?;
    // Reject remotes with embedded credentials without surfacing their contents.
    let remote = product_git_output(config_dir, repository, &["remote", "get-url", "origin"], "origin inspection").map_err(error)?;
    if let Ok(url) = reqwest::Url::parse(&remote) && matches!(url.scheme(), "http" | "https") && (!url.username().is_empty() || url.password().is_some()) { anyhow::bail!("origin must not contain embedded credentials"); }
    let push_remote = product_git_output(config_dir, repository, &["remote", "get-url", "--push", "origin"], "publication origin inspection").map_err(error)?;
    if push_remote != remote { anyhow::bail!("origin fetch/push destinations differ; reconcile them explicitly before publication"); }
    let tracking = format!("refs/remotes/origin/{branch}");
    let expected_upstream = format!("refs/heads/{branch}");
    if let Some(upstream) = product_git_output_optional(config_dir, repository, &["rev-parse", "--symbolic-full-name", "@{upstream}"]).map_err(error)?
        && upstream != tracking { anyhow::bail!("current branch has an incompatible upstream; correct it explicitly before publication"); }
    let advertised = product_git_output(config_dir, repository, &["ls-remote", "--heads", "origin", &expected_upstream], "origin branch discovery").map_err(error)?;
    if !advertised.is_empty() {
        let fetch_ref = format!("{expected_upstream}:{tracking}");
        product_git_run(config_dir, repository, &["fetch", "--no-tags", "origin", &fetch_ref], "same-branch remote inspection").map_err(error)?;
        let status = product_git_command(config_dir, repository).map_err(error)?
            .args(["merge-base", "--is-ancestor", &tracking, &commit]).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
        if !status.success() { anyhow::bail!("origin branch is ahead or diverged; inspect it before deciding how to continue"); }
    }
    let reference = format!("refs/heads/{branch}:refs/heads/{branch}");
    product_git_run(config_dir, repository, &["push", "--no-follow-tags", "--recurse-submodules=no", "--set-upstream", "origin", &reference], "same-branch publication (remote race or Git rules rejection; inspect before retrying)").map_err(error)?;
    let verified = product_git_output(config_dir, repository, &["ls-remote", "--heads", "origin", &expected_upstream], "publication verification").map_err(error)?;
    if verified.split_whitespace().next() != Some(&commit) { anyhow::bail!("origin changed during publication verification; inspect the remote state"); }
    if current_branch(config_dir, repository).map_err(error)? != branch { anyhow::bail!("Workspace branch changed during publication"); }
    Ok(serde_json::json!({"branch":branch,"commit":commit,"remote":"origin","published":true}))
}
