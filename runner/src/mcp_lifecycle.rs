//! Owner-managed MCP server lifecycle over the existing runtime.json authority.
//!
//! This module never creates a second capability registry. Definitions are Runner-scoped in
//! runtime.json, enablement is Runner-global, contextual instances retain captured definitions,
//! live leases remain immutable, and live testing is an observation rather than persisted health.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::core::runtime_config::{
    RuntimeConfig, ServerConfig, ServerExecutionBinding, ServerLifecycle, validate_name,
};

const ACTIONS: &[&str] = &[
    "add-mcp",
    "edit-mcp",
    "test-mcp",
    "enable-mcp",
    "disable-mcp",
    "remove-mcp",
];

#[derive(Debug)]
pub struct OperationResult {
    pub changed: bool,
    pub test: Option<Value>,
}

pub fn is_action(action: &str) -> bool {
    ACTIONS.contains(&action)
}

fn required_string(operation: &Map<String, Value>, field: &str) -> Result<String> {
    let value = operation
        .get(field)
        .and_then(Value::as_str)
        .with_context(|| format!("{field} is required"))?;
    if value.trim().is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        bail!("{field} must be a non-empty exact string without control characters");
    }
    Ok(value.to_string())
}

fn optional_string(operation: &Map<String, Value>, field: &str) -> Result<Option<String>> {
    let Some(value) = operation.get(field) else {
        return Ok(None);
    };
    let value = value
        .as_str()
        .with_context(|| format!("{field} must be a string"))?;
    if value.trim().is_empty() || value.trim() != value || value.chars().any(char::is_control) {
        bail!("{field} must be a non-empty exact string without control characters");
    }
    Ok(Some(value.to_string()))
}

fn string_list(operation: &Map<String, Value>, field: &str) -> Result<Option<Vec<String>>> {
    let Some(value) = operation.get(field) else {
        return Ok(None);
    };
    let array = value
        .as_array()
        .with_context(|| format!("{field} must be an array"))?;
    array
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .with_context(|| format!("{field} entries must be strings"))
        })
        .collect::<Result<Vec<_>>>()
        .map(Some)
}

fn entries_map(
    operation: &Map<String, Value>,
    field: &str,
    value_field: &str,
) -> Result<Option<BTreeMap<String, String>>> {
    let Some(value) = operation.get(field) else {
        return Ok(None);
    };
    let entries = value
        .as_array()
        .with_context(|| format!("{field} must be an array"))?;
    let mut output = BTreeMap::new();
    for entry in entries {
        let entry = entry
            .as_object()
            .with_context(|| format!("{field} entries must be objects"))?;
        let name = required_string(entry, "name")?;
        let value = required_string(entry, value_field)?;
        if output.insert(name.clone(), value).is_some() {
            bail!("{field} contains duplicate name {name:?}");
        }
    }
    Ok(Some(output))
}

fn binding(value: &str) -> Result<ServerExecutionBinding> {
    match value {
        "repository" => Ok(ServerExecutionBinding::Repository),
        "host" => Ok(ServerExecutionBinding::Host),
        "remote" => Ok(ServerExecutionBinding::Remote),
        _ => bail!("unsupported MCP execution binding {value:?}"),
    }
}

fn requested_binding(operation: &Map<String, Value>) -> Result<Option<ServerExecutionBinding>> {
    optional_string(operation, "binding")?
        .map(|value| binding(&value))
        .transpose()
}

fn owner_definition(operation: &Map<String, Value>) -> Result<ServerConfig> {
    let transport = required_string(operation, "transport")?;
    let binding = requested_binding(operation)?.context("binding is required")?;
    let command = optional_string(operation, "command")?;
    let url = optional_string(operation, "url")?;
    let args = string_list(operation, "args")?.unwrap_or_default();
    let env = entries_map(operation, "env", "value")?.unwrap_or_default();
    let env_credentials =
        entries_map(operation, "env_credentials", "credential")?.unwrap_or_default();
    let http_headers = entries_map(operation, "http_headers", "value")?.unwrap_or_default();
    let http_header_credentials =
        entries_map(operation, "http_header_credentials", "credential")?.unwrap_or_default();
    let tools = string_list(operation, "tools")?;

    match transport.as_str() {
        "stdio" => {
            if command.is_none() || url.is_some() {
                bail!("stdio MCP definition requires command and cannot define url");
            }
            if !matches!(
                binding,
                ServerExecutionBinding::Repository | ServerExecutionBinding::Host
            ) {
                bail!("stdio MCP definition must bind to repository or host execution");
            }
        }
        "http" => {
            if url.is_none() || command.is_some() {
                bail!("HTTP MCP definition requires url and cannot define command");
            }
            if binding != ServerExecutionBinding::Remote {
                bail!("HTTP MCP definition must use remote execution binding");
            }
        }
        _ => bail!("unsupported MCP transport {transport:?}"),
    }

    Ok(ServerConfig {
        enabled: true,
        lifecycle: ServerLifecycle::Owner,
        execution_binding: Some(binding),
        command,
        args,
        env,
        url,
        http_headers,
        http_header_credentials,
        env_credentials,
        tools,
    })
}

fn patch_owner_definition(
    existing: &ServerConfig,
    operation: &Map<String, Value>,
) -> Result<ServerConfig> {
    if existing.lifecycle != ServerLifecycle::Owner {
        bail!("only owner-managed MCP definitions can be edited");
    }
    let mut next = existing.clone();

    if let Some(transport) = optional_string(operation, "transport")? {
        match transport.as_str() {
            "stdio" => {
                let command = optional_string(operation, "command")?
                    .or_else(|| existing.command.clone())
                    .context("switching to stdio requires command")?;
                let binding = requested_binding(operation)?
                    .or(existing.execution_binding)
                    .unwrap_or(ServerExecutionBinding::Repository);
                if !matches!(
                    binding,
                    ServerExecutionBinding::Repository | ServerExecutionBinding::Host
                ) {
                    bail!("stdio MCP definition must bind to repository or host execution");
                }
                next.command = Some(command);
                next.url = None;
                next.execution_binding = Some(binding);
                if existing.url.is_some() {
                    next.args.clear();
                    next.env.clear();
                    next.env_credentials.clear();
                }
                next.http_headers.clear();
                next.http_header_credentials.clear();
            }
            "http" => {
                let url = optional_string(operation, "url")?
                    .or_else(|| existing.url.clone())
                    .context("switching to HTTP requires url")?;
                next.command = None;
                next.url = Some(url);
                next.execution_binding = Some(ServerExecutionBinding::Remote);
                next.args.clear();
                next.env.clear();
                next.env_credentials.clear();
                if existing.command.is_some() {
                    next.http_headers.clear();
                    next.http_header_credentials.clear();
                }
            }
            _ => bail!("unsupported MCP transport {transport:?}"),
        }
    } else {
        if let Some(command) = optional_string(operation, "command")? {
            if next.command.is_none() {
                bail!("command can only update a stdio MCP definition unless transport is changed");
            }
            next.command = Some(command);
        }
        if let Some(url) = optional_string(operation, "url")? {
            if next.url.is_none() {
                bail!("url can only update an HTTP MCP definition unless transport is changed");
            }
            next.url = Some(url);
        }
        if let Some(binding) = requested_binding(operation)? {
            next.execution_binding = Some(binding);
        }
    }

    if let Some(args) = string_list(operation, "args")? {
        next.args = args;
    }
    if let Some(env) = entries_map(operation, "env", "value")? {
        next.env = env;
    }
    if let Some(env_credentials) = entries_map(operation, "env_credentials", "credential")? {
        next.env_credentials = env_credentials;
    }
    if let Some(headers) = entries_map(operation, "http_headers", "value")? {
        next.http_headers = headers;
    }
    if let Some(header_credentials) =
        entries_map(operation, "http_header_credentials", "credential")?
    {
        next.http_header_credentials = header_credentials;
    }
    if operation.get("clear_tools").and_then(Value::as_bool) == Some(true) {
        next.tools = None;
    } else if let Some(tools) = string_list(operation, "tools")? {
        next.tools = Some(tools);
    }
    next.lifecycle = ServerLifecycle::Owner;
    Ok(next)
}

fn patch_release_configuration(
    name: &str,
    existing: &ServerConfig,
    operation: &Map<String, Value>,
) -> Result<ServerConfig> {
    if existing.lifecycle != ServerLifecycle::Release {
        bail!("only release-managed MCP definitions use release configuration");
    }
    for immutable in ["transport", "command", "url", "binding"] {
        if operation.contains_key(immutable) {
            bail!(
                "release-managed MCP {name:?} keeps {immutable} under the signed component catalog; configure arguments, environment, credentials, or tool exposure instead"
            );
        }
    }
    let mut next = existing.clone();
    if next.command.is_some() {
        if let Some(mut args) = string_list(operation, "args")? {
            if name == "gitnexus" && args.first().map(String::as_str) != Some("mcp") {
                args.insert(0, "mcp".into());
            }
            next.args = args;
        }
        if let Some(env) = entries_map(operation, "env", "value")? {
            next.env = env;
        }
        if let Some(env_credentials) = entries_map(operation, "env_credentials", "credential")? {
            next.env_credentials = env_credentials;
        }
        if operation.contains_key("http_headers")
            || operation.contains_key("http_header_credentials")
        {
            bail!("stdio release-managed MCPs cannot define HTTP headers");
        }
    } else {
        if operation.contains_key("args")
            || operation.contains_key("env")
            || operation.contains_key("env_credentials")
        {
            bail!("remote release-managed MCPs do not use stdio arguments or environment");
        }
        if let Some(headers) = entries_map(operation, "http_headers", "value")? {
            next.http_headers = headers;
        }
        if let Some(header_credentials) =
            entries_map(operation, "http_header_credentials", "credential")?
        {
            next.http_header_credentials = header_credentials;
        }
    }
    if operation.get("clear_tools").and_then(Value::as_bool) == Some(true)
        || operation.contains_key("tools")
    {
        if matches!(name, "octofs" | "terminal") {
            bail!(
                "{name} tool exposure is release-owned because it preserves the single file/command authority boundary"
            );
        }
        next.tools = if operation.get("clear_tools").and_then(Value::as_bool) == Some(true) {
            None
        } else {
            string_list(operation, "tools")?
        };
    }
    Ok(next)
}

fn safe_remote_url(value: Option<&str>) -> Option<String> {
    let value = value?;
    let mut url = reqwest::Url::parse(value).ok()?;
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string())
}

pub fn safe_inventory(name: &str, config: Option<&ServerConfig>) -> Value {
    let Some(config) = config else {
        return json!({
            "name":name,
            "lifecycle_class":"missing",
            "transport":"unknown",
            "execution_binding":"unknown",
            "binding_explicit":false,
            "enabled":false,
            "allowed_actions":[],
            "blocked_actions":[],
            "configuration": {
                "argument_count":0,
                "environment_names":[],
                "environment_credential_refs":[],
                "http_header_names":[],
                "http_header_credential_refs":[],
                "tool_filter":[]
            }
        });
    };

    let lifecycle = match config.lifecycle {
        ServerLifecycle::Release => "release",
        ServerLifecycle::Owner => "owner",
        ServerLifecycle::Unmanaged => "unmanaged",
    };
    let transport = if config.command.is_some() {
        "stdio"
    } else {
        "http"
    };
    let execution_binding = match config.execution_binding {
        Some(ServerExecutionBinding::Repository) => "repository",
        Some(ServerExecutionBinding::Host) => "host",
        Some(ServerExecutionBinding::Remote) => "remote",
        None if config.command.is_some() => "repository",
        None => "remote",
    };
    let binding_explicit = config.execution_binding.is_some();

    let mut allowed = vec!["test", "enable", "disable"];
    let mut blocked = Vec::new();
    if config.lifecycle == ServerLifecycle::Owner {
        allowed.extend(["edit", "remove"]);
    } else if config.lifecycle == ServerLifecycle::Release {
        allowed.push("edit");
        blocked.push(json!({
            "action":"remove",
            "reason":"This MCP definition is component-managed. Remove its component from Marketplace instead of deleting runtime.json state."
        }));
    } else {
        let reason = "This MCP definition predates owner lifecycle metadata. Developer will not take ownership implicitly; recreate it as an owner-managed MCP to edit or remove it.";
        blocked.push(json!({"action":"edit","reason":reason}));
        blocked.push(json!({"action":"remove","reason":reason}));
    }

    let environment_names = config.env.keys().cloned().collect::<Vec<_>>();
    let environment_credential_refs = config
        .env_credentials
        .iter()
        .map(|(name, credential)| json!({"name":name,"credential":credential}))
        .collect::<Vec<_>>();
    let http_header_names = config.http_headers.keys().cloned().collect::<Vec<_>>();
    let http_header_credential_refs = config
        .http_header_credentials
        .iter()
        .map(|(name, credential)| json!({"name":name,"credential":credential}))
        .collect::<Vec<_>>();

    json!({
        "lifecycle_class":lifecycle,
        "transport":transport,
        "execution_binding":execution_binding,
        "binding_explicit":binding_explicit,
        "enabled":config.enabled,
        "allowed_actions":allowed,
        "blocked_actions":blocked,
        "configuration":{
            "command":config.command,
            "url":safe_remote_url(config.url.as_deref()),
            "argument_count":config.args.len(),
            "environment_names":environment_names,
            "environment_credential_refs":environment_credential_refs,
            "http_header_names":http_header_names,
            "http_header_credential_refs":http_header_credential_refs,
            "tool_filter":config.tools.clone().unwrap_or_default()
        },
        "name":name
    })
}

pub async fn manage(
    config_dir: &Path,
    project: &str,
    operation: &Map<String, Value>,
) -> Result<OperationResult> {
    let action = required_string(operation, "action")?;
    if !is_action(&action) {
        bail!("unsupported MCP lifecycle action {action:?}");
    }
    let name = required_string(operation, "name")?;
    validate_name("server", &name)?;

    let mut config = RuntimeConfig::load(config_dir)?;
    match action.as_str() {
        "add-mcp" => {
            if config.servers.contains_key(&name) {
                bail!("MCP server {name:?} already exists");
            }
            let server = owner_definition(operation)?;
            config.servers.insert(name.clone(), server);
            config.save(config_dir)?;
            Ok(OperationResult {
                changed: true,
                test: None,
            })
        }
        "edit-mcp" => {
            let existing = config
                .servers
                .get(&name)
                .with_context(|| format!("MCP server {name:?} is unavailable"))?
                .clone();
            let next = match existing.lifecycle {
                ServerLifecycle::Owner => patch_owner_definition(&existing, operation)?,
                ServerLifecycle::Release => {
                    patch_release_configuration(&name, &existing, operation)?
                }
                ServerLifecycle::Unmanaged => {
                    bail!("legacy unmanaged MCP definitions cannot be edited in place")
                }
            };
            let changed = serde_json::to_value(&existing)? != serde_json::to_value(&next)?;
            if changed {
                config.servers.insert(name.clone(), next);
                config.save(config_dir)?;
            }
            Ok(OperationResult {
                changed,
                test: None,
            })
        }
        "test-mcp" => {
            let project_config = config.projects.get(project).with_context(
                || "Select a repository to test this provider in its execution environment",
            )?;
            let server = config
                .servers
                .get(&name)
                .with_context(|| format!("MCP server {name:?} is unavailable"))?
                .clone();
            let repository =
                std::fs::canonicalize(&project_config.repository).with_context(|| {
                    format!("repository {:?} is unavailable", project_config.repository)
                })?;
            let (execution, repository_execution_target) = match server.execution_binding {
                Some(ServerExecutionBinding::Host) => (
                    crate::execution_target::ExecutionTarget::Native,
                    "Windows native host".to_string(),
                ),
                Some(ServerExecutionBinding::Remote) => (
                    crate::execution_target::ExecutionTarget::Native,
                    "Not applicable (remote)".to_string(),
                ),
                Some(ServerExecutionBinding::Repository) | None => {
                    let resolved = crate::execution_target::resolve(
                        config_dir,
                        &repository,
                        project_config.execution_target.as_ref(),
                    )
                    .await?;
                    let display = resolved.target.display_name();
                    (resolved.target, display)
                }
            };
            let tools =
                crate::core::test_mcp_server(config_dir, &repository, &execution, &name, &server)
                    .await?;
            let binding = safe_inventory(&name, Some(&server))["execution_binding"].clone();
            Ok(OperationResult {
                changed: false,
                test: Some(json!({
                    "state":"ready",
                    "tool_count":tools.len(),
                    "tools":tools,
                    "execution_binding":binding,
                    "repository_execution_target":repository_execution_target
                })),
            })
        }
        "enable-mcp" | "disable-mcp" => {
            let server = config
                .servers
                .get_mut(&name)
                .with_context(|| format!("MCP server {name:?} is unavailable"))?;
            let enabled = action == "enable-mcp";
            let changed = server.enabled != enabled;
            server.enabled = enabled;
            if changed {
                config.save(config_dir)?;
            }
            Ok(OperationResult {
                changed,
                test: None,
            })
        }
        "remove-mcp" => {
            let server = config
                .servers
                .get(&name)
                .with_context(|| format!("MCP server {name:?} is unavailable"))?;
            if server.lifecycle != ServerLifecycle::Owner {
                bail!("only owner-managed MCP definitions can be removed");
            }
            config.servers.remove(&name);
            config.save(config_dir)?;
            Ok(OperationResult {
                changed: true,
                test: None,
            })
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::runtime_config::ProjectConfig;

    fn project(repository: &Path) -> ProjectConfig {
        ProjectConfig {
            repository: repository.to_string_lossy().into_owned(),
            workspace_id: None,
            visible: true,
            instructions: String::new(),
            skills: Vec::new(),
            disabled_skills: Vec::new(),
            execution_target: None,
        }
    }

    #[tokio::test]
    async fn owner_lifecycle_add_edit_membership_default_and_remove_share_runtime_authority() {
        let root =
            std::env::temp_dir().join(format!("developer-mcp-lifecycle-{}", uuid::Uuid::new_v4()));
        let config_dir = root.join("config");
        let repository = root.join("repo");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        let mut config = RuntimeConfig::default();
        config.projects.insert("repo".into(), project(&repository));
        config.save(&config_dir).unwrap();

        let add = json!({
            "action":"add-mcp",
            "name":"custom",
            "transport":"stdio",
            "binding":"repository",
            "command":"custom-mcp",
            "args":["--stdio"],
            "env_credentials":[{"name":"TOKEN","credential":"custom-token"}],
            "tools":["read"]
        });
        let result = manage(&config_dir, "", add.as_object().unwrap())
            .await
            .unwrap();
        assert!(result.changed);
        let config = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(config.servers["custom"].lifecycle, ServerLifecycle::Owner);
        assert_eq!(
            config.servers["custom"].execution_binding,
            Some(ServerExecutionBinding::Repository)
        );
        assert!(config.servers["custom"].enabled);
        assert!(
            serde_json::to_value(&config.projects["repo"])
                .unwrap()
                .get("servers")
                .is_none()
        );

        let edit = json!({
            "action":"edit-mcp",
            "name":"custom",
            "command":"custom-mcp-v2",
            "args":[],
            "clear_tools":true
        });
        assert!(
            manage(&config_dir, "repo", edit.as_object().unwrap())
                .await
                .unwrap()
                .changed
        );
        let config = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(
            config.servers["custom"].command.as_deref(),
            Some("custom-mcp-v2")
        );
        assert!(config.servers["custom"].args.is_empty());
        assert!(config.servers["custom"].tools.is_none());
        assert_eq!(
            config.servers["custom"]
                .env_credentials
                .get("TOKEN")
                .map(String::as_str),
            Some("custom-token")
        );

        let disable = json!({"action":"disable-mcp","name":"custom"});
        assert!(
            manage(&config_dir, "repo", disable.as_object().unwrap())
                .await
                .unwrap()
                .changed
        );
        let config = RuntimeConfig::load(&config_dir).unwrap();
        assert!(!config.servers["custom"].enabled);
        let enable = json!({"action":"enable-mcp","name":"custom"});
        assert!(
            manage(&config_dir, "", enable.as_object().unwrap())
                .await
                .unwrap()
                .changed
        );
        assert!(RuntimeConfig::load(&config_dir).unwrap().servers["custom"].enabled);

        let remove = json!({"action":"remove-mcp","name":"custom"});
        assert!(
            manage(&config_dir, "repo", remove.as_object().unwrap())
                .await
                .unwrap()
                .changed
        );
        let config = RuntimeConfig::load(&config_dir).unwrap();
        assert!(!config.servers.contains_key("custom"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn release_configuration_is_editable_but_identity_and_removal_stay_catalog_owned() {
        let root = std::env::temp_dir().join(format!(
            "developer-mcp-lifecycle-protection-{}",
            uuid::Uuid::new_v4()
        ));
        let config_dir = root.join("config");
        let repository = root.join("repo");
        std::fs::create_dir_all(&config_dir).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        let mut config = RuntimeConfig::default();
        config.projects.insert("repo".into(), project(&repository));
        config.servers.insert(
            "gitnexus".into(),
            serde_json::from_value(json!({
                "lifecycle":"release",
                "execution_binding":"repository",
                "command":"developer-component:gitnexus:fixture",
                "args":["mcp"]
            }))
            .unwrap(),
        );
        config.servers.insert(
            "legacy".into(),
            serde_json::from_value(json!({"command":"legacy-mcp"})).unwrap(),
        );
        config.save(&config_dir).unwrap();

        let configure = json!({
            "action":"edit-mcp",
            "name":"gitnexus",
            "args":["--verbose"],
            "env":[{"name":"GITNEXUS_LOG_LEVEL","value":"debug"}]
        });
        assert!(
            manage(&config_dir, "repo", configure.as_object().unwrap())
                .await
                .unwrap()
                .changed
        );
        let config = RuntimeConfig::load(&config_dir).unwrap();
        assert_eq!(config.servers["gitnexus"].args, vec!["mcp", "--verbose"]);
        assert_eq!(
            config.servers["gitnexus"]
                .env
                .get("GITNEXUS_LOG_LEVEL")
                .map(String::as_str),
            Some("debug")
        );

        let replace_identity =
            json!({"action":"edit-mcp","name":"gitnexus","command":"replacement"});
        assert!(
            manage(&config_dir, "repo", replace_identity.as_object().unwrap())
                .await
                .is_err()
        );
        let remove_release = json!({"action":"remove-mcp","name":"gitnexus"});
        assert!(
            manage(&config_dir, "repo", remove_release.as_object().unwrap())
                .await
                .is_err()
        );

        let edit_legacy = json!({"action":"edit-mcp","name":"legacy","command":"replacement"});
        assert!(
            manage(&config_dir, "repo", edit_legacy.as_object().unwrap())
                .await
                .is_err()
        );
        let remove_legacy = json!({"action":"remove-mcp","name":"legacy"});
        assert!(
            manage(&config_dir, "repo", remove_legacy.as_object().unwrap())
                .await
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_remote_inventory_strips_url_credentials_query_and_fragment() {
        let server: ServerConfig = serde_json::from_value(json!({
            "url":"https://legacy:secret@example.test/mcp?token=old#fragment"
        }))
        .unwrap();
        let inventory = safe_inventory("legacy", Some(&server));
        let url = inventory["configuration"]["url"].as_str().unwrap();
        assert_eq!(url, "https://example.test/mcp");
        for secret in ["legacy:", "secret", "token=old", "fragment"] {
            assert!(!url.contains(secret));
        }
    }

    #[test]
    fn safe_inventory_never_exposes_literal_env_or_header_values() {
        let server: ServerConfig = serde_json::from_value(json!({
            "lifecycle":"owner",
            "execution_binding":"remote",
            "url":"https://example.test/mcp",
            "http_headers":{"X-Mode":"literal-value"},
            "http_header_credentials":{"Authorization":"vault-ref"}
        }))
        .unwrap();
        let safe = safe_inventory("remote", Some(&server));
        let encoded = serde_json::to_string(&safe).unwrap();
        assert!(!encoded.contains("literal-value"));
        assert!(encoded.contains("X-Mode"));
        assert!(encoded.contains("vault-ref"));
        assert!(!encoded.contains("Authorization: vault-ref"));
    }
}
