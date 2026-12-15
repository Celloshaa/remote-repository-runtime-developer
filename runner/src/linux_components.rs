//! Linux bundle verification and registration in the existing component/runtime authorities.
use crate::core::runtime_config::{RuntimeConfig, ServerConfig};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

const BUNDLE_ID: &str = "linux-runtime";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    purpose: String,
    version: String,
    source_commit: String,
    resources: BTreeMap<String, String>,
    files: BTreeMap<String, String>,
    symlinks: BTreeMap<String, String>,
    system_dependencies: BTreeMap<String, String>,
}

fn file_digest(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn member(root: &Path, relative: &str) -> Result<PathBuf> {
    let relative = Path::new(relative);
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        bail!("Linux component manifest contains an unsafe member")
    }
    let path = root.join(relative);
    if !fs::canonicalize(&path)?.starts_with(root) {
        bail!("Linux component member escapes its immutable bundle")
    }
    Ok(path)
}

fn definitions(
    resources: &BTreeMap<String, String>,
    require_complete: bool,
) -> Result<BTreeMap<String, ServerConfig>> {
    let get = |key: &str| -> Result<Option<String>> {
        match resources.get(key) {
            Some(value) => Ok(Some(value.clone())),
            None if require_complete => bail!("Linux bundle is missing {key}"),
            None => Ok(None),
        }
    };
    let node = get("node")?;
    let mut servers = BTreeMap::new();
    for (name, resource, binding, extra) in [
        ("chrome-devtools", "browser", "host", vec![]),
        ("gitnexus", "gitnexus", "repository", vec!["mcp"]),
        ("shrimp", "shrimp", "repository", vec![]),
        ("terminal", "terminal", "repository", vec![]),
    ] {
        let (Some(node), Some(resource)) = (node.clone(), get(resource)?) else {
            continue;
        };
        let mut args = vec![resource];
        args.extend(extra.into_iter().map(str::to_owned));
        let mut definition = json!({"lifecycle":"release","execution_binding":binding,"command":node,"args":args,"env":{}});
        if name == "shrimp" {
            definition["env"] = json!({"DATA_DIR":".developer/planner","TEMPLATES_USE":"en","ENABLE_GUI":"false"});
        }
        if name == "terminal" {
            definition["tools"] = json!(crate::core::runtime_config::PTY_TOOLS);
        }
        servers.insert(name.into(), serde_json::from_value(definition)?);
    }
    if let Some(github) = get("github")? {
        servers.insert(
            "github".into(),
            serde_json::from_value(json!({
                "lifecycle":"release",
                "execution_binding":"host",
                "command":github,
                "args":["stdio","--toolsets=all"],
                "tools":GITHUB_SERVICE_TOOLS,
                "env":{},
                "env_credentials":{"GITHUB_PERSONAL_ACCESS_TOKEN":crate::core::GITHUB_CREDENTIAL_ID}
            }))?,
        );
    }
    if let Some(octofs) = get("octofs")? {
        servers.insert("octofs".into(),serde_json::from_value(json!({"lifecycle":"release","execution_binding":"host","command":octofs,"args":["mcp"],"env":{},"tools":crate::core::runtime_config::HOST_FILE_TOOLS}))?);
    }
    if let Some(mcpls) = get("mcpls")? {
        servers.insert("lsp".into(),serde_json::from_value(json!({"lifecycle":"release","execution_binding":"repository","command":mcpls,"args":[],"env":{}}))?);
    }
    Ok(servers)
}

fn matches_previous_bundle(
    name: &str,
    previous: Option<&ServerConfig>,
    existing: &ServerConfig,
    version: Option<&str>,
) -> Result<bool> {
    let Some(mut expected) = previous.cloned() else { return Ok(false); };

    // 2.5.29 makes the already-off Shrimp GUI intent explicit. Accept only the
    // exact legacy release-owned definition without this newly additive field.
    if name == "shrimp"
        && version.and_then(|value| semver::Version::parse(value).ok())
            .is_some_and(|value| value < semver::Version::new(2, 5, 29))
    {
        expected.env.remove("ENABLE_GUI");
    }
    // 2.5.19 replaces the bundle's former unfiltered GitHub catalog. The
    // receipt owns the old paths; every other configuration field must match.
    if name == "github" && existing.tools.is_none()
        && version.and_then(|v| semver::Version::parse(v).ok())
            .is_some_and(|v| v < semver::Version::new(2, 5, 19))
    { expected.tools = None; }
    Ok(serde_json::to_value(expected)? == serde_json::to_value(existing)?)
}

fn preserve_supported_owner_override(
    name: &str,
    previous: Option<&ServerConfig>,
    existing: &ServerConfig,
    next: &mut ServerConfig,
) -> Result<bool> {
    if name != "shrimp" {
        return Ok(false);
    }
    let (Some(previous), Some(data_dir)) = (previous, existing.env.get("DATA_DIR").cloned()) else {
        return Ok(false);
    };
    if !previous.env.contains_key("DATA_DIR") || !next.env.contains_key("DATA_DIR") {
        return Ok(false);
    }
    let mut expected = previous.clone();
    expected.env.insert("DATA_DIR".into(), data_dir.clone());
    if serde_json::to_value(&expected)? != serde_json::to_value(existing)? {
        return Ok(false);
    }
    next.env.insert("DATA_DIR".into(), data_dir);
    Ok(true)
}

pub(crate) fn configure(
    config: &Path,
    bundle: &Path,
    expected_manifest: &str,
    artifact_digest: &str,
) -> Result<usize> {
    crate::observability::install(config)?;
    if !bundle.is_absolute() {
        bail!("--bundle must be absolute")
    }
    let root = fs::canonicalize(bundle)?;
    let manifest_path = root.join("linux-components.json");
    if file_digest(&manifest_path)? != expected_manifest {
        bail!("Linux component manifest integrity mismatch")
    }
    if artifact_digest.len() != 64 || !artifact_digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        bail!("invalid verified component archive digest")
    }
    let manifest: Manifest = serde_json::from_slice(&fs::read(&manifest_path)?)?;
    if manifest.schema != 1
        || manifest.purpose != "linux-components"
        || manifest.source_commit.len() != 40
        || !manifest
            .source_commit
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        bail!("unsupported Linux component provenance")
    }
    semver::Version::parse(&manifest.version)?;
    for (relative, expected) in &manifest.files {
        let path = member(&root, relative)?;
        if !fs::symlink_metadata(&path)?.is_file() || file_digest(&path)? != *expected {
            bail!("Linux component file integrity mismatch: {relative}")
        }
    }
    for (relative, target) in &manifest.symlinks {
        let path = member(&root, relative)?;
        if fs::read_link(path)?.as_os_str() != std::ffi::OsStr::new(target) {
            bail!("Linux component symlink integrity mismatch")
        }
    }
    for (name, path) in &manifest.system_dependencies {
        if !Path::new(path).is_file() {
            bail!("required Linux system dependency is missing: {name}")
        }
    }
    let mut resources = BTreeMap::new();
    for (name, relative) in manifest.resources {
        if !manifest.files.contains_key(&relative) {
            bail!("unverified Linux resource {name}")
        }
        resources.insert(
            name,
            member(&root, &relative)?.to_string_lossy().into_owned(),
        );
    }
    resources.insert(
        "manifest".into(),
        manifest_path.to_string_lossy().into_owned(),
    );
    let mut next = definitions(&resources, true)?;
    let previous_receipt = crate::components::active_receipt(config, BUNDLE_ID);
    let previous = previous_receipt.as_ref()
        .map(|receipt| definitions(&receipt.resources, false))
        .transpose()?
        .unwrap_or_default();
    let mut runtime = RuntimeConfig::load(config)?;
    for (name, server) in &mut next {
        if let Some(existing) = runtime.servers.get(name) {
            let actual = serde_json::to_value(existing)?;
            if actual != serde_json::to_value(&*server)?
                && !matches_previous_bundle(name, previous.get(name), existing,
                    previous_receipt.as_ref().map(|receipt| receipt.version.as_str()))?
                && !preserve_supported_owner_override(
                    name,
                    previous.get(name),
                    existing,
                    server,
                )?
            {
                bail!(
                    "provider {name} differs from the owned bundle; refusing to overwrite owner configuration"
                )
            }
        }
    }
    let count = next.len();
    runtime.servers.extend(next);
    // Save through the same validated, atomic application-owned path as other runtime changes.
    runtime.save(config)?;
    crate::components::record_linux_bundle(
        config,
        crate::components::Receipt {
            id: BUNDLE_ID.into(),
            version: format!("{}+{}", manifest.version, &expected_manifest[..12]),
            management: "developer".into(),
            catalog_version: format!("github:{}", manifest.source_commit),
            artifact_sha256: Some(artifact_digest.into()),
            installed_at: crate::activity::now(),
            resources,
            path_resources: vec!["node".into(), "octofs".into(), "mcpls".into()],
        },
    )?;
    Ok(count)
}

pub(crate) fn lsp_arguments(config: &Path, repository: &Path) -> Result<Vec<String>> {
    let receipt = crate::components::active_receipt(config, BUNDLE_ID)
        .context("Linux runtime bundle is not registered")?;
    let resource = |name: &str| {
        receipt
            .resources
            .get(name)
            .with_context(|| format!("Linux LSP bundle is missing {name}"))
    };
    let node = serde_json::to_string(resource("node")?)?;
    let root = serde_json::to_string(&repository.to_string_lossy())?;
    let mut text = format!("[workspace]\nroots = [{root}]\n");
    for (language, entry, patterns) in [
        ("python", "pyright", vec!["**/*.py", "**/*.pyi"]),
        ("typescript", "typescript_language_server", vec!["**/*.ts"]),
        (
            "typescriptreact",
            "typescript_language_server",
            vec!["**/*.tsx"],
        ),
    ] {
        text.push_str(&format!("\n[[lsp_servers]]\nlanguage_id = {}\ncommand = {node}\nargs = [{}, \"--stdio\"]\nfile_patterns = {}\n",serde_json::to_string(language)?,serde_json::to_string(resource(entry)?)?,serde_json::to_string(&patterns)?));
    }
    let path = config.join("lsp").join(format!(
        "{}.toml",
        crate::digest::sha256_hex(text.as_bytes())
    ));
    fs::create_dir_all(path.parent().context("LSP configuration has no parent")?)?;
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(mut file) => {
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if fs::read(&path)? != text.as_bytes() {
                bail!("derived Linux LSP configuration was modified")
            }
        }
        Err(error) => return Err(error.into()),
    }
    Ok(vec!["--config".into(), path.to_string_lossy().into_owned()])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_members_cannot_escape_bundle() {
        let root = std::env::temp_dir();
        for path in ["../outside", "/etc/passwd", "", "."] {
            assert!(member(&root, path).is_err());
        }
    }
    #[test]
    fn bundle_provider_bindings_keep_files_on_host_and_terminal_in_repository_git_rules() {
        let resources = [
            "node", "browser", "gitnexus", "shrimp", "terminal", "github", "octofs", "mcpls",
        ]
        .into_iter()
        .map(|name| (name.into(), format!("/immutable/{name}")))
        .collect();
        let definitions = definitions(&resources, true).unwrap();
        assert!(matches!(
            definitions["octofs"].execution_binding,
            Some(crate::core::runtime_config::ServerExecutionBinding::Host)
        ));
        assert!(matches!(
            definitions["terminal"].execution_binding,
            Some(crate::core::runtime_config::ServerExecutionBinding::Repository)
        ));
        assert_eq!(
            definitions["terminal"].tools.as_deref().unwrap(),
            crate::core::runtime_config::PTY_TOOLS
        );
        assert_eq!(definitions["chrome-devtools"].args, ["/immutable/browser"]);
        assert!(matches!(
            definitions["github"].execution_binding,
            Some(crate::core::runtime_config::ServerExecutionBinding::Host)
        ));
        assert_eq!(
            definitions["github"].args,
            ["stdio", "--toolsets=all"]
        );
        let allowed = definitions["github"].tools.as_ref().unwrap();
        let shipped = &definitions["github"];
        let mut old = shipped.clone(); old.tools = None;
        assert!(matches_previous_bundle("github", Some(shipped), &old, Some("2.5.18+fixture")).unwrap());
        assert!(!matches_previous_bundle("github", Some(shipped), &old, Some("2.5.19+fixture")).unwrap());
        assert!(matches_previous_bundle("github", Some(shipped), shipped, Some("2.5.19+fixture")).unwrap());
        old.args.push("--owner-customization".into());
        assert!(!matches_previous_bundle("github", Some(shipped), &old, Some("2.5.18+fixture")).unwrap());
        old.args.pop(); old.tools = Some(vec!["push_files".into()]);
        assert!(!matches_previous_bundle("github", Some(shipped), &old, Some("2.5.18+fixture")).unwrap());
        for tool in ["actions_get", "actions_list", "actions_run_trigger", "get_job_logs", "list_releases", "get_release_by_tag", "issue_write", "pull_request_read", "pull_request_review_write", "get_repository_tree", "get_file_contents", "list_branches", "list_commits"] {
            assert!(allowed.iter().any(|name| name == tool), "required GitHub service {tool}");
        }
        for tool in ["push_files", "create_or_update_file", "delete_file", "create_branch", "merge_pull_request", "update_pull_request_branch", "create_repository_ruleset", "assign_copilot_to_issue"] {
            assert!(!allowed.iter().any(|name| name == tool), "Git source bypass {tool}");
        }
        assert_eq!(
            definitions["github"].env_credentials["GITHUB_PERSONAL_ACCESS_TOKEN"],
            crate::core::GITHUB_CREDENTIAL_ID
        );
    }

    #[test]
    fn previous_bundle_can_precede_a_new_provider() {
        let resources = [
            "node", "browser", "gitnexus", "shrimp", "terminal", "octofs", "mcpls",
        ]
        .into_iter()
        .map(|name| (name.into(), format!("/immutable/{name}")))
        .collect();
        let previous_definitions = definitions(&resources, false).unwrap();
        assert!(!previous_definitions.contains_key("github"));
        assert!(previous_definitions.contains_key("terminal"));
        assert!(previous_definitions.contains_key("octofs"));
        assert!(definitions(&resources, true).is_err());
    }

    #[test]
    fn shrimp_data_dir_owner_override_survives_release_upgrade() {
        let old_resources = [
            "node", "browser", "gitnexus", "shrimp", "terminal", "github", "octofs", "mcpls",
        ]
        .into_iter()
        .map(|name| (name.into(), format!("/old/{name}")))
        .collect();
        let new_resources = [
            "node", "browser", "gitnexus", "shrimp", "terminal", "github", "octofs", "mcpls",
        ]
        .into_iter()
        .map(|name| (name.into(), format!("/new/{name}")))
        .collect();
        let previous = definitions(&old_resources, true)
            .unwrap()
            .remove("shrimp")
            .unwrap();
        let mut existing = previous.clone();
        existing.env.insert(
            "DATA_DIR".into(),
            "/var/lib/developer/instance/planner".into(),
        );
        let mut next = definitions(&new_resources, true)
            .unwrap()
            .remove("shrimp")
            .unwrap();

        assert!(preserve_supported_owner_override(
            "shrimp",
            Some(&previous),
            &existing,
            &mut next,
        )
        .unwrap());
        assert_eq!(
            next.env["DATA_DIR"],
            "/var/lib/developer/instance/planner"
        );
        assert_eq!(next.command.as_deref(), Some("/new/node"));
        assert_eq!(next.args, ["/new/shrimp"]);
    }

    #[test]
    fn shrimp_override_rejects_any_additional_owner_change() {
        let resources = [
            "node", "browser", "gitnexus", "shrimp", "terminal", "github", "octofs", "mcpls",
        ]
        .into_iter()
        .map(|name| (name.into(), format!("/immutable/{name}")))
        .collect();
        let previous = definitions(&resources, true)
            .unwrap()
            .remove("shrimp")
            .unwrap();
        let mut existing = previous.clone();
        existing.env.insert("DATA_DIR".into(), "/custom/planner".into());
        existing
            .env
            .insert("TEMPLATES_USE".into(), "custom".into());
        let mut next = previous.clone();

        assert!(!preserve_supported_owner_override(
            "shrimp",
            Some(&previous),
            &existing,
            &mut next,
        )
        .unwrap());
        assert_eq!(next.env["DATA_DIR"], ".developer/planner");
    }
}
// Exact shipped service/collaboration catalog. Repository source/ref writes use
// native Git and the shared GitRules evaluator, never a GitHub API source path.
pub(crate) const GITHUB_SERVICE_TOOLS: &[&str] = &[
    "actions_get",
    "actions_list",
    "actions_run_trigger",
    "add_comment_to_pending_review",
    "add_issue_comment",
    "add_reply_to_pull_request_comment",
    "create_pull_request",
    "custom_properties_read",
    "custom_properties_write",
    "discussion_comment_write",
    "dismiss_notification",
    "get_code_quality_finding",
    "get_code_scanning_alert",
    "get_commit",
    "get_dependabot_alert",
    "get_discussion",
    "get_discussion_comments",
    "get_file_contents",
    "get_gist",
    "get_global_security_advisory",
    "get_job_logs",
    "get_label",
    "get_latest_release",
    "get_me",
    "get_notification_details",
    "get_release_by_tag",
    "get_repository_tree",
    "get_secret_scanning_alert",
    "get_tag",
    "get_team_members",
    "get_teams",
    "issue_read",
    "issue_write",
    "label_write",
    "list_branches",
    "list_code_scanning_alerts",
    "list_commits",
    "list_dependabot_alerts",
    "list_discussion_categories",
    "list_discussions",
    "list_gists",
    "list_global_security_advisories",
    "list_issue_fields",
    "list_issue_types",
    "list_issues",
    "list_label",
    "list_notifications",
    "list_org_repository_security_advisories",
    "list_pull_requests",
    "list_releases",
    "list_repository_collaborators",
    "list_repository_security_advisories",
    "list_secret_scanning_alerts",
    "list_starred_repositories",
    "list_tags",
    "manage_notification_subscription",
    "manage_repository_notification_subscription",
    "mark_all_notifications_read",
    "projects_get",
    "projects_list",
    "projects_write",
    "pull_request_read",
    "pull_request_review_write",
    "repository_ruleset_read",
    "request_copilot_review",
    "search_code",
    "search_commits",
    "search_issues",
    "search_orgs",
    "search_pull_requests",
    "search_repositories",
    "search_users",
    "star_repository",
    "sub_issue_write",
    "unstar_repository",
    "update_code_scanning_alert",
    "update_dependabot_alert",
    "update_issue_comment",
    "update_pull_request",
    "update_secret_scanning_alert",
];
