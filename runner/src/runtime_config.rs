use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::execution_target::ExecutionTargetConfig;

pub const FILE_NAME: &str = "runtime.json";
pub const SKILLS_DIR: &str = "skills";

pub const HOST_FILE_TOOLS: &[&str] = &["view", "text_editor", "batch_edit", "extract_lines"];
pub const PTY_TOOLS: &[&str] = &[
    "terminal_operate",
    "terminal_list",
    "terminal_get_info",
    "terminal_close",
];
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

pub(crate) fn json_bytes(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeConfig {
    #[serde(default)]
    pub servers: BTreeMap<String, ServerConfig>,
    #[serde(default)]
    pub default_skills: Vec<String>,
    #[serde(default)]
    pub projects: BTreeMap<String, ProjectConfig>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ephemeral_workspaces: BTreeMap<String, EphemeralWorkspaceConfig>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerLifecycle {
    Release,
    Owner,
    #[default]
    Unmanaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerExecutionBinding {
    Repository,
    Host,
    Remote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerProvisioning {
    pub source: String,
    pub package: String,
    pub version: String,
    pub integrity: String,
    pub entry: String,
    pub lockfile_sha256: String,
    #[serde(default)]
    pub install_scripts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    #[serde(default = "default_server_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub lifecycle: ServerLifecycle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisioning: Option<ServerProvisioning>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_binding: Option<ServerExecutionBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub http_headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub http_header_credentials: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env_credentials: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
}

fn default_project_visible() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(default = "default_project_visible")]
    pub visible: bool,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disabled_skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_target: Option<ExecutionTargetConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EphemeralWorkspaceConfig {
    pub root: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub skills: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_target: Option<ExecutionTargetConfig>,
}

fn default_server_enabled() -> bool {
    true
}

/// One-time migration from repository membership to the single Runner definition.
/// The union preserves any previously enabled capability; definitions and secrets stay intact.
pub(crate) fn migrate_provider_membership(root: &mut serde_json::Value) -> Result<bool> {
    let mut legacy = root.get("default_servers").is_some();
    let mut enabled = std::collections::BTreeSet::new();
    fn collect(
        value: &serde_json::Value,
        enabled: &mut std::collections::BTreeSet<String>,
    ) -> Result<()> {
        for value in value
            .as_array()
            .context("legacy MCP membership must be an array")?
        {
            enabled.insert(
                value
                    .as_str()
                    .context("legacy MCP membership must contain names")?
                    .to_owned(),
            );
        }
        Ok(())
    }
    if let Some(defaults) = root.get("default_servers") {
        collect(defaults, &mut enabled)?;
    }
    if let Some(projects) = root.get("projects").and_then(serde_json::Value::as_object) {
        for project in projects.values() {
            if let Some(servers) = project.get("servers") {
                legacy = true;
                collect(servers, &mut enabled)?;
            }
        }
    }
    if !legacy {
        return Ok(false);
    }
    if let Some(servers) = root
        .get_mut("servers")
        .and_then(serde_json::Value::as_object_mut)
    {
        for (name, server) in servers {
            if let Some(server) = server.as_object_mut() {
                server
                    .entry("enabled")
                    .or_insert_with(|| enabled.contains(name).into());
            }
        }
    }
    if let Some(root) = root.as_object_mut() {
        root.remove("default_servers");
    }
    if let Some(projects) = root
        .get_mut("projects")
        .and_then(serde_json::Value::as_object_mut)
    {
        for project in projects.values_mut() {
            if let Some(project) = project.as_object_mut() {
                project.remove("servers");
            }
        }
    }
    Ok(true)
}

impl RuntimeConfig {
    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = config_dir.join(FILE_NAME);
        let bytes = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let mut value: serde_json::Value = serde_json::from_slice(json_bytes(&bytes))
            .with_context(|| format!("{} is invalid", path.display()))?;
        let migrated = migrate_provider_membership(&mut value)?;
        let config: Self = serde_json::from_value(value)
            .with_context(|| format!("{} is invalid", path.display()))?;
        config.validate()?;
        if migrated {
            config.save(config_dir)?;
        }
        Ok(config)
    }

    pub fn load_or_default(config_dir: &Path) -> Result<Self> {
        let path = config_dir.join(FILE_NAME);
        if !path.exists() {
            return Ok(Self::default());
        }
        Self::load(config_dir)
    }

    pub fn save(&self, config_dir: &Path) -> Result<()> {
        self.validate()?;
        fs::create_dir_all(config_dir)
            .with_context(|| format!("cannot create {}", config_dir.display()))?;
        let path = config_dir.join(FILE_NAME);
        let temporary = config_dir.join(format!(".runtime-{}.tmp", uuid::Uuid::new_v4()));
        let bytes = serde_json::to_vec_pretty(self).context("cannot encode runtime.json")?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options
            .open(&temporary)
            .context("cannot create private runtime configuration")?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        crate::platform::replace_file(&temporary, &path)
            .with_context(|| format!("cannot replace {}", path.display()))?;
        Ok(())
    }

    pub(crate) fn validate(&self) -> Result<()> {
        for (name, server) in &self.servers {
            validate_name("server", name)?;
            let command = server
                .command
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            let url = server
                .url
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty());
            match (command, url) {
                (Some(_), None) => {
                    if !server.http_headers.is_empty() || !server.http_header_credentials.is_empty()
                    {
                        bail!("stdio server {name:?} cannot define HTTP headers");
                    }
                    if server.execution_binding == Some(ServerExecutionBinding::Remote) {
                        bail!("stdio server {name:?} cannot use remote execution binding");
                    }
                    if server.lifecycle != ServerLifecycle::Unmanaged
                        && server.execution_binding.is_none()
                    {
                        bail!(
                            "managed stdio server {name:?} must declare repository or host execution binding"
                        );
                    }
                }
                (None, Some(url)) => {
                    if server.execution_binding.is_some()
                        && server.execution_binding != Some(ServerExecutionBinding::Remote)
                    {
                        bail!("remote HTTP server {name:?} must use remote execution binding");
                    }
                    if server.lifecycle != ServerLifecycle::Unmanaged
                        && server.execution_binding != Some(ServerExecutionBinding::Remote)
                    {
                        bail!(
                            "managed remote HTTP server {name:?} must declare remote execution binding"
                        );
                    }
                    let parsed = reqwest::Url::parse(url)
                        .with_context(|| format!("remote MCP server {name:?} has invalid URL"))?;
                    if !matches!(parsed.scheme(), "http" | "https") {
                        bail!("remote MCP server {name:?} URL must use HTTP(S)");
                    }
                    if server.lifecycle != ServerLifecycle::Unmanaged
                        && (!parsed.username().is_empty()
                            || parsed.password().is_some()
                            || parsed.query().is_some()
                            || parsed.fragment().is_some())
                    {
                        bail!(
                            "managed remote MCP server {name:?} URL must not embed credentials, query, or fragment"
                        );
                    }
                    if !server.args.is_empty()
                        || !server.env.is_empty()
                        || !server.env_credentials.is_empty()
                    {
                        bail!("remote HTTP server {name:?} cannot define args or env");
                    }
                    for header in server.http_headers.keys() {
                        if crate::vault::credential_header(header) {
                            bail!(
                                "remote server {name:?} must use http_header_credentials for credential-bearing headers"
                            );
                        }
                    }
                }
                (Some(_), Some(_)) => {
                    bail!("server {name:?} must define exactly one of command or url");
                }
                (None, None) => {
                    bail!("server {name:?} must define exactly one non-empty command or url");
                }
            }

            if server.lifecycle != ServerLifecycle::Unmanaged {
                for variable in server.env.keys() {
                    if crate::vault::credential_environment(variable) {
                        bail!(
                            "managed server {name:?} must use env_credentials for credential-bearing environment variable {variable:?}"
                        );
                    }
                }
            }
            if server.http_header_credentials.keys().any(|key| {
                server
                    .http_headers
                    .keys()
                    .any(|literal| literal.eq_ignore_ascii_case(key))
            }) || server
                .env_credentials
                .keys()
                .any(|key| server.env.contains_key(key))
            {
                bail!("server {name:?} defines conflicting literal and credential reference");
            }
            if let Some(tools) = &server.tools {
                for tool in tools {
                    validate_name("tool", tool)?;
                }
            }
        }
        for skill in &self.default_skills {
            validate_name("skill", skill)?;
        }
        for (name, project) in &self.projects {
            validate_name("project", name)?;
            if project.repository.trim().is_empty() {
                bail!("project {name:?} has an empty repository");
            }
            if let Some(workspace_id) = &project.workspace_id {
                crate::workspace::validate_id(workspace_id).with_context(|| {
                    format!("project {name:?} has an invalid workspace identity")
                })?;
            }
            if let Some(target) = &project.execution_target {
                target
                    .validate()
                    .with_context(|| format!("project {name:?} has an invalid execution target"))?;
            }
            for skill in &project.skills {
                validate_name("skill", skill)?;
            }
            for skill in &project.disabled_skills {
                validate_name("skill", skill)?;
                if project.skills.contains(skill) {
                    bail!("project {name:?} both enables and opts out of skill {skill:?}");
                }
            }
        }
        for (id, workspace) in &self.ephemeral_workspaces {
            crate::workspace::validate_id(id)
                .with_context(|| format!("ephemeral workspace {id:?} has an invalid identity"))?;
            if workspace.root.trim().is_empty() {
                bail!("ephemeral workspace {id:?} has an empty root");
            }
            if workspace.title.chars().any(char::is_control) {
                bail!("ephemeral workspace {id:?} has an invalid title");
            }
            if let Some(target) = &workspace.execution_target {
                target.validate().with_context(|| {
                    format!("ephemeral workspace {id:?} has an invalid execution target")
                })?;
            }
            for skill in &workspace.skills {
                validate_name("skill", skill)?;
            }
        }
        Ok(())
    }
}

pub fn skill_file(config_dir: &Path, name: &str) -> Result<PathBuf> {
    validate_name("skill", name)?;
    Ok(crate::skills::active_root(config_dir, name)?.join("SKILL.md"))
}

pub fn skill_description(config_dir: &Path, name: &str) -> Result<String> {
    validate_name("skill", name)?;
    if let Some(content) = crate::engineering::resource(name) {
        return Ok(description_from_markdown(content));
    }
    let path = skill_file(config_dir, name)?;
    let content = fs::read_to_string(&path)
        .with_context(|| format!("cannot read configured skill {}", path.display()))?;
    Ok(description_from_markdown(&content))
}

pub fn read_skill_resource(config_dir: &Path, requested: &str) -> Result<String> {
    if let Some(content) = crate::engineering::resource(requested) {
        return Ok(content.to_string());
    }
    let mut parts = requested.split('/');
    let skill = parts.next().unwrap_or_default();
    validate_name("skill", skill)?;
    let mut path = crate::skills::active_root(config_dir, skill)?;
    let remainder = parts.collect::<Vec<_>>();
    if remainder.is_empty() {
        path.push("SKILL.md");
    } else {
        for component in remainder {
            if component.is_empty()
                || component == "."
                || component == ".."
                || !component
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
            {
                bail!("skill resource {requested:?} is invalid");
            }
            path.push(component);
        }
    }
    fs::read_to_string(&path)
        .with_context(|| format!("cannot read configured skill resource {}", path.display()))
}

fn description_from_markdown(content: &str) -> String {
    let mut in_frontmatter = false;
    let mut saw_frontmatter = false;
    let mut lines = content.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if trimmed == "---" {
            if !saw_frontmatter {
                saw_frontmatter = true;
                in_frontmatter = true;
                continue;
            }
            if in_frontmatter {
                in_frontmatter = false;
                continue;
            }
        }
        if in_frontmatter {
            if let Some(value) = trimmed.strip_prefix("description:") {
                let value = value.trim().trim_matches(['"', '\'']);
                if matches!(value, ">" | ">-" | ">+" | "|" | "|-" | "|+") {
                    let mut block = Vec::new();
                    while lines
                        .peek()
                        .is_some_and(|next| next.starts_with([' ', '\t']) || next.is_empty())
                    {
                        block.push(lines.next().unwrap().trim());
                    }
                    return block
                        .join(if value.starts_with('>') { " " } else { "\n" })
                        .trim()
                        .to_string();
                }
                if !value.is_empty() {
                    return value.to_string();
                }
            }
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        return trimmed.to_string();
    }
    String::new()
}

pub(crate) fn validate_name(kind: &str, name: &str) -> Result<()> {
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        bail!("{kind} name {name:?} is invalid");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_config_accepts_utf8_bom() {
        let root =
            std::env::temp_dir().join(format!("developer-runtime-bom-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut bytes = UTF8_BOM.to_vec();
        bytes.extend_from_slice(
            br#"{"servers":{},"default_servers":[],"default_skills":[],"projects":{}}"#,
        );
        std::fs::write(root.join(FILE_NAME), bytes).unwrap();
        let loaded = RuntimeConfig::load(&root).unwrap();
        assert!(loaded.projects.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn global_provider_migration_preserves_definitions_and_removes_membership() {
        let root = std::env::temp_dir().join(format!(
            "developer-global-provider-migration-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let original = serde_json::json!({
            "servers": {
                "first":{"command":"provider-one","args":["--stdio"],"env_credentials":{"TOKEN":"vault-reference"}},
                "second":{"url":"https://example.test/mcp","http_headers":{"X-Client":"fixture"}},
                "disabled":{"command":"provider-three"},
                "explicit":{"command":"provider-four","enabled":false}
            },
            "default_servers":["first","explicit"],
            "projects":{
                "A":{"repository":"/repo-a","servers":["second"],"instructions":"retain me"},
                "B":{"repository":"/repo-b","servers":[],"execution_target":{"kind":"wsl","distribution":"Ubuntu-24.04"}}
            }
        });
        std::fs::write(root.join(FILE_NAME), serde_json::to_vec(&original).unwrap()).unwrap();
        let config = RuntimeConfig::load(&root).unwrap();
        assert!(config.servers["first"].enabled);
        assert!(config.servers["second"].enabled);
        assert!(!config.servers["disabled"].enabled);
        assert!(!config.servers["explicit"].enabled);
        assert_eq!(
            config.servers["first"].env_credentials["TOKEN"],
            "vault-reference"
        );
        assert_eq!(config.servers["first"].args, ["--stdio"]);
        assert_eq!(config.servers["second"].http_headers["X-Client"], "fixture");
        assert_eq!(config.projects["A"].instructions, "retain me");
        assert!(config.projects["B"].execution_target.is_some());
        let bytes = std::fs::read(root.join(FILE_NAME)).unwrap();
        let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(saved.get("default_servers").is_none());
        for project in saved["projects"].as_object().unwrap().values() {
            assert!(project.get("servers").is_none());
        }
        RuntimeConfig::load(&root).unwrap();
        assert_eq!(
            std::fs::read(root.join(FILE_NAME)).unwrap(),
            bytes,
            "migration is idempotent and modern loads do not rewrite settings"
        );
        let invalid = serde_json::json!({"projects":{"A":{"repository":"/a","servers":"invalid"}}});
        std::fs::write(root.join(FILE_NAME), serde_json::to_vec(&invalid).unwrap()).unwrap();
        let invalid_bytes = std::fs::read(root.join(FILE_NAME)).unwrap();
        assert!(RuntimeConfig::load(&root).is_err());
        assert_eq!(
            std::fs::read(root.join(FILE_NAME)).unwrap(),
            invalid_bytes,
            "failed migration preserves original configuration"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn server_tool_filter_is_opt_in() {
        let unfiltered: ServerConfig = serde_json::from_value(serde_json::json!({
            "command": "server"
        }))
        .unwrap();
        assert_eq!(unfiltered.tools, None);

        let filtered: ServerConfig = serde_json::from_value(serde_json::json!({
            "command": "server",
            "tools": ["list_tasks", "get_task_detail"]
        }))
        .unwrap();
        assert_eq!(
            filtered.tools,
            Some(vec![
                "list_tasks".to_string(),
                "get_task_detail".to_string()
            ])
        );
    }

    #[test]
    fn server_config_accepts_remote_http_with_headers() {
        let server: ServerConfig = serde_json::from_value(serde_json::json!({
            "url": "https://example.test/mcp",
            "http_headers": {
                "X-Client-Name": "developer"
            }
        }))
        .unwrap();
        let mut config = RuntimeConfig::default();
        config.servers.insert("remote".into(), server);
        config.validate().unwrap();
    }

    #[test]
    fn managed_servers_require_explicit_execution_binding_but_legacy_remains_compatible() {
        let managed_stdio: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "command":"server"
        }))
        .unwrap();
        let managed_http: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"release",
            "url":"https://example.test/mcp"
        }))
        .unwrap();
        let legacy_stdio: ServerConfig =
            serde_json::from_value(serde_json::json!({"command":"server"})).unwrap();

        for server in [managed_stdio, managed_http] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("managed".into(), server);
            assert!(config.validate().is_err());
        }

        let mut legacy = RuntimeConfig::default();
        legacy.servers.insert("legacy".into(), legacy_stdio);
        legacy.validate().unwrap();
    }

    #[test]
    fn managed_stdio_rejects_literal_credential_environment_but_allows_reference() {
        let literal: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"host",
            "command":"server",
            "env":{"API_TOKEN":"literal-secret"}
        }))
        .unwrap();
        let reference: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"host",
            "command":"server",
            "env_credentials":{"API_TOKEN":"credential-id"}
        }))
        .unwrap();
        let legacy: ServerConfig = serde_json::from_value(serde_json::json!({
            "command":"server",
            "env":{"API_TOKEN":"legacy-literal"}
        }))
        .unwrap();

        let mut rejected = RuntimeConfig::default();
        rejected.servers.insert("managed".into(), literal);
        assert!(rejected.validate().is_err());

        let mut accepted = RuntimeConfig::default();
        accepted.servers.insert("managed".into(), reference);
        accepted.validate().unwrap();

        let mut compatible = RuntimeConfig::default();
        compatible.servers.insert("legacy".into(), legacy);
        compatible.validate().unwrap();
        assert!(!crate::vault::credential_environment("MONKEY"));
        assert!(crate::vault::credential_environment("GitHubToken"));
    }

    #[test]
    fn legacy_remote_url_with_query_remains_compatible() {
        let server: ServerConfig = serde_json::from_value(serde_json::json!({
            "url":"https://legacy:secret@example.test/mcp?token=old#fragment"
        }))
        .unwrap();
        let mut config = RuntimeConfig::default();
        config.servers.insert("legacy".into(), server);
        config.validate().unwrap();
    }

    #[test]
    fn remote_server_rejects_embedded_credentials_and_non_remote_binding() {
        for server in [
            serde_json::from_value::<ServerConfig>(serde_json::json!({
                "lifecycle":"owner",
                "execution_binding":"remote",
                "url":"https://user:secret@example.test/mcp"
            }))
            .unwrap(),
            serde_json::from_value::<ServerConfig>(serde_json::json!({
                "lifecycle":"owner",
                "execution_binding":"repository",
                "url":"https://example.test/mcp"
            }))
            .unwrap(),
        ] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("remote".into(), server);
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn server_config_requires_exactly_one_transport() {
        let both: ServerConfig = serde_json::from_value(serde_json::json!({
            "command": "server",
            "url": "https://example.test/mcp"
        }))
        .unwrap();
        let neither: ServerConfig = serde_json::from_value(serde_json::json!({})).unwrap();

        for server in [both, neither] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("invalid".into(), server);
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn transport_specific_fields_do_not_cross_boundaries() {
        let stdio_with_headers: ServerConfig = serde_json::from_value(serde_json::json!({
            "command": "server",
            "http_headers": {"X-Test": "value"}
        }))
        .unwrap();
        let remote_with_process_fields: ServerConfig = serde_json::from_value(serde_json::json!({
            "url": "https://example.test/mcp",
            "args": ["--bad"]
        }))
        .unwrap();

        for server in [stdio_with_headers, remote_with_process_fields] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("invalid".into(), server);
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn built_in_engineering_workflow_description_does_not_require_disk_skill() {
        let description = skill_description(
            Path::new("definitely-missing-developer-config"),
            "engineering-workflow",
        )
        .unwrap();
        assert_eq!(
            description,
            "Active Developer engineering loop: evidence first, minimal change, focused verification, and reusable learning."
        );
    }

    #[test]
    fn markdown_description_prefers_frontmatter() {
        assert_eq!(
            description_from_markdown("---\ndescription: compact workflow\n---\n# Title\nBody"),
            "compact workflow"
        );
        assert_eq!(
            description_from_markdown(
                "---\nname: stitch::generate-design\ndescription: >-\n  Generate screens\n  using the provider.\nallowed-tools:\n  - stitch\n---\nBody"
            ),
            "Generate screens using the provider."
        );
        assert_eq!(
            description_from_markdown(
                "---\r\ndescription: |-\r\n  First line\r\n  Second line\r\n---\r\nBody"
            ),
            "First line\nSecond line"
        );
    }
}
