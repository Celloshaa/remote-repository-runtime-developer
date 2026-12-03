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
    pub enabled_skills: Vec<String>,
    #[serde(default)]
    pub removed_skills: Vec<String>,
    #[serde(default)]
    pub projects: BTreeMap<String, ProjectConfig>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ephemeral_workspaces: BTreeMap<String, EphemeralWorkspaceConfig>,
    #[serde(default)]
    pub task_policy: TaskPolicyConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskPolicyConfig {
    #[serde(default = "default_task_liveness_secs")]
    pub liveness_secs: u64,
    #[serde(default = "default_non_tasks_wait_timeout_secs")]
    pub non_tasks_wait_timeout_secs: u64,
    #[serde(default = "default_child_call_timeout_secs")]
    pub child_call_timeout_secs: u64,
}

impl Default for TaskPolicyConfig {
    fn default() -> Self {
        Self {
            liveness_secs: default_task_liveness_secs(),
            non_tasks_wait_timeout_secs: default_non_tasks_wait_timeout_secs(),
            child_call_timeout_secs: default_child_call_timeout_secs(),
        }
    }
}

fn default_task_liveness_secs() -> u64 {
    30
}

fn default_non_tasks_wait_timeout_secs() -> u64 {
    1_800
}

fn default_child_call_timeout_secs() -> u64 {
    30
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerLifecycle {
    Release,
    Owner,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_target: Option<ExecutionTargetConfig>,
}

fn default_server_enabled() -> bool {
    true
}

impl RuntimeConfig {
    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = config_dir.join(FILE_NAME);
        let bytes = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let mut value: serde_json::Value = serde_json::from_slice(json_bytes(&bytes))
            .with_context(|| format!("{} is invalid", path.display()))?;
        // Retired automatic-publication configuration has no runtime semantics.
        if let Some(object) = value.as_object_mut() {
            object.remove("development_branches");
        }
        let config: Self = serde_json::from_value(value)
            .with_context(|| format!("{} is invalid", path.display()))?;
        config.validate()?;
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
                    if server.execution_binding.is_none() {
                        bail!(
                            "stdio server {name:?} must declare repository or host execution binding"
                        );
                    }
                }
                (None, Some(url)) => {
                    if server.execution_binding.is_some()
                        && server.execution_binding != Some(ServerExecutionBinding::Remote)
                    {
                        bail!("remote HTTP server {name:?} must use remote execution binding");
                    }
                    if server.execution_binding != Some(ServerExecutionBinding::Remote) {
                        bail!("remote HTTP server {name:?} must declare remote execution binding");
                    }
                    let parsed = reqwest::Url::parse(url)
                        .with_context(|| format!("remote MCP server {name:?} has invalid URL"))?;
                    if !matches!(parsed.scheme(), "http" | "https") {
                        bail!("remote MCP server {name:?} URL must use HTTP(S)");
                    }
                    if !parsed.username().is_empty()
                        || parsed.password().is_some()
                        || parsed.query().is_some()
                        || parsed.fragment().is_some()
                    {
                        bail!(
                            "remote MCP server {name:?} URL must not embed credentials, query, or fragment"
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

            for variable in server.env.keys() {
                if crate::vault::credential_environment(variable) {
                    bail!(
                        "server {name:?} must use env_credentials for credential-bearing environment variable {variable:?}"
                    );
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
        for skill in &self.enabled_skills {
            validate_name("skill", skill)?;
        }
        for skill in &self.removed_skills {
            validate_name("skill", skill)?;
            if self.enabled_skills.contains(skill) {
                bail!("skill {skill:?} cannot be both enabled and removed");
            }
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
        }
        if self.task_policy.liveness_secs == 0 {
            bail!("task_policy.liveness_secs must be positive");
        }
        if self.task_policy.non_tasks_wait_timeout_secs == 0 {
            bail!("task_policy.non_tasks_wait_timeout_secs must be positive");
        }
        if self.task_policy.child_call_timeout_secs == 0 {
            bail!("task_policy.child_call_timeout_secs must be positive");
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
    let path = skill_file(config_dir, name)?;
    let content = fs::read_to_string(&path)
        .with_context(|| format!("cannot read configured skill {}", path.display()))?;
    Ok(description_from_markdown(&content))
}

pub fn read_skill_resource(config_dir: &Path, requested: &str) -> Result<String> {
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
    fn repository_policy_retired_publication_config_is_not_an_authority() {
        let root = std::env::temp_dir().join(format!("retired-publication-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(FILE_NAME), br#"{"projects":{},"development_branches":{"old":"dev"}}"#).unwrap();
        let config = RuntimeConfig::load(&root).unwrap();
        let serialized = serde_json::to_value(&config).unwrap();
        assert!(serialized.get("development_branches").is_none());
        config.save(&root).unwrap();
        assert!(!std::fs::read_to_string(root.join(FILE_NAME)).unwrap().contains("development_branches"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn runtime_config_accepts_utf8_bom() {
        let root =
            std::env::temp_dir().join(format!("developer-runtime-bom-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut bytes = UTF8_BOM.to_vec();
        bytes.extend_from_slice(
            br#"{"servers":{},"enabled_skills":[],"removed_skills":[],"projects":{}}"#,
        );
        std::fs::write(root.join(FILE_NAME), bytes).unwrap();
        let loaded = RuntimeConfig::load(&root).unwrap();
        assert!(loaded.projects.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn global_provider_configuration_round_trips_without_project_membership() {
        let root = std::env::temp_dir().join(format!(
            "developer-global-provider-config-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let config = serde_json::json!({
            "servers": {
                "first":{
                    "lifecycle":"owner",
                    "execution_binding":"repository",
                    "command":"provider-one",
                    "args":["--stdio"],
                    "env_credentials":{"TOKEN":"vault-reference"}
                },
                "second":{
                    "lifecycle":"owner",
                    "execution_binding":"remote",
                    "url":"https://example.test/mcp",
                    "http_headers":{"X-Client":"fixture"}
                }
            },
            "enabled_skills":["chrome-devtools"],
            "removed_skills":[],
            "projects":{
                "A":{"repository":"/repo-a","instructions":"retain me"},
                "B":{"repository":"/repo-b","execution_target":{"kind":"wsl","distribution":"Ubuntu-24.04"}}
            }
        });
        std::fs::write(root.join(FILE_NAME), serde_json::to_vec(&config).unwrap()).unwrap();

        let loaded = RuntimeConfig::load(&root).unwrap();
        assert!(loaded.servers["first"].enabled);
        assert!(loaded.servers["second"].enabled);
        assert_eq!(
            loaded.servers["first"].env_credentials["TOKEN"],
            "vault-reference"
        );
        assert_eq!(loaded.servers["first"].args, ["--stdio"]);
        assert_eq!(loaded.servers["second"].http_headers["X-Client"], "fixture");
        assert_eq!(loaded.enabled_skills, ["chrome-devtools"]);
        assert_eq!(loaded.projects["A"].instructions, "retain me");
        assert!(loaded.projects["B"].execution_target.is_some());
        let saved = serde_json::to_value(&loaded).unwrap();
        assert!(saved.get("default_servers").is_none());
        assert!(saved["projects"]["A"].get("servers").is_none());
        assert!(saved["projects"]["A"].get("skills").is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn server_tool_filter_is_opt_in() {
        let unfiltered: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"repository",
            "command":"server"
        }))
        .unwrap();
        assert_eq!(unfiltered.tools, None);

        let filtered: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"repository",
            "command":"server",
            "tools":["list_tasks","get_task_detail"]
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
            "lifecycle":"owner",
            "execution_binding":"remote",
            "url":"https://example.test/mcp",
            "http_headers":{"X-Client-Name":"developer"}
        }))
        .unwrap();
        let mut config = RuntimeConfig::default();
        config.servers.insert("remote".into(), server);
        config.validate().unwrap();
    }

    #[test]
    fn server_lifecycle_and_execution_binding_are_required() {
        assert!(
            serde_json::from_value::<ServerConfig>(serde_json::json!({
                "execution_binding":"repository",
                "command":"server"
            }))
            .is_err()
        );

        for server in [
            serde_json::from_value::<ServerConfig>(serde_json::json!({
                "lifecycle":"owner",
                "command":"server"
            }))
            .unwrap(),
            serde_json::from_value::<ServerConfig>(serde_json::json!({
                "lifecycle":"release",
                "url":"https://example.test/mcp"
            }))
            .unwrap(),
        ] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("managed".into(), server);
            assert!(config.validate().is_err());
        }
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

        let mut rejected = RuntimeConfig::default();
        rejected.servers.insert("managed".into(), literal);
        assert!(rejected.validate().is_err());

        let mut accepted = RuntimeConfig::default();
        accepted.servers.insert("managed".into(), reference);
        accepted.validate().unwrap();
        assert!(!crate::vault::credential_environment("MONKEY"));
        assert!(crate::vault::credential_environment("GitHubToken"));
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
            "lifecycle":"owner",
            "execution_binding":"repository",
            "command":"server",
            "url":"https://example.test/mcp"
        }))
        .unwrap();
        let neither: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"repository"
        }))
        .unwrap();

        for server in [both, neither] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("invalid".into(), server);
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn transport_specific_fields_do_not_cross_boundaries() {
        let stdio_with_headers: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"repository",
            "command":"server",
            "http_headers":{"X-Test":"value"}
        }))
        .unwrap();
        let remote_with_process_fields: ServerConfig = serde_json::from_value(serde_json::json!({
            "lifecycle":"owner",
            "execution_binding":"remote",
            "url":"https://example.test/mcp",
            "args":["--bad"]
        }))
        .unwrap();

        for server in [stdio_with_headers, remote_with_process_fields] {
            let mut config = RuntimeConfig::default();
            config.servers.insert("invalid".into(), server);
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn non_tool_engineering_workflow_is_not_a_built_in_skill() {
        assert!(
            skill_description(
                Path::new("definitely-missing-developer-config"),
                "engineering-workflow",
            )
            .is_err()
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
