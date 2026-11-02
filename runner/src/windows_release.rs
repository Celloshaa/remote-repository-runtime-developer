#![cfg(windows)]

//! Release-owned engineering runtime for packaged Windows installations.
//!
//! Mutable runtime.json stores logical Developer release identities, never WindowsApps paths.
//! Native repositories execute the signed Windows runtime; WSL repositories execute the signed
//! Linux runtime from the same package through the selected distribution. Package-root conversion
//! is delegated to provider-native wslpath at process start, so package updates cannot leave stale
//! translated paths in persistent state.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::json;
use tokio::process::Command as TokioCommand;

use crate::core::runtime_config::{RuntimeConfig, ServerConfig, ServerLifecycle};

const RELEASE_PREFIX: &str = "developer-component:";

pub(crate) fn logical_command(server: &str, activation: &str) -> String {
    format!("{RELEASE_PREFIX}{server}:{activation}")
}

fn package_root() -> Result<PathBuf> {
    let executable = std::env::current_exe().context("cannot locate Developer Agent")?;
    executable
        .parent()
        .map(Path::to_path_buf)
        .context("Developer Agent executable has no package root")
}

fn release_server(value: serde_json::Value) -> Result<ServerConfig> {
    serde_json::from_value(value).context("packaged Developer release server definition is invalid")
}

fn octofs_release_server(activation: &str) -> Result<ServerConfig> {
    release_server(json!({
        "lifecycle": "release",
        "execution_binding": "host",
        "command": logical_command("octofs", activation),
        "args": ["mcp"],
        "env": {},
        "tools": crate::core::runtime_config::HOST_FILE_TOOLS
    }))
}

fn terminal_release_server(activation: &str) -> Result<ServerConfig> {
    release_server(json!({
        "lifecycle": "release",
        "execution_binding": "repository",
        "command": logical_command("terminal", activation),
        "args": [],
        "env": {
            "MCP_DISABLED_TOOLS": "shell_execute,process_get_execution,shell_set_default_workdir,list_execution_outputs,read_execution_output,delete_execution_outputs,get_cleanup_suggestions,perform_auto_cleanup,command_history_query"
        },
        "tools": crate::core::runtime_config::PTY_TOOLS
    }))
}

fn merge_unique(values: &mut Vec<String>, required: &str) {
    if !values.iter().any(|value| value == required) {
        values.push(required.to_string());
    }
}

fn packaged_runtime_present(package_root: &Path) -> bool {
    package_root.join("channel.json").is_file()
        && package_root.join("component-catalog.json").is_file()
        && package_root.join("repository-runner.exe").is_file()
}

fn current_resource(config_dir: &Path, component: &str, key: &str) -> Option<PathBuf> {
    crate::resource_resolver::Resolver::new(config_dir)
        .component(
            &format!("component.{component}.{key}"),
            component,
            None,
            key,
        )
        .map(|resource| resource.path)
}

fn component_activation(config_dir: &Path, server: &str) -> Result<Option<String>> {
    if server == "lsp" {
        let Some(mcpls) = current_resource(config_dir, "lsp-core", "mcpls") else {
            return Ok(None);
        };
        let Some(wsl_mcpls) = current_resource(config_dir, "lsp-core", "wsl_mcpls") else {
            return Ok(None);
        };
        let mut resources = BTreeMap::from([
            ("mcpls".to_owned(), mcpls),
            ("wsl_mcpls".to_owned(), wsl_mcpls),
        ]);
        if let Some(pyright) = current_resource(config_dir, "lsp-python", "pyright") {
            let Some(node) = current_resource(config_dir, "node-runtime", "node") else {
                return Ok(None);
            };
            let Some(wsl_node) = current_resource(config_dir, "node-runtime", "wsl_node") else {
                return Ok(None);
            };
            resources.insert("node".into(), node);
            resources.insert("wsl_node".into(), wsl_node);
            resources.insert("pyright".into(), pyright);
        }
        if let Some(rust_analyzer) = current_resource(config_dir, "lsp-rust", "rust_analyzer") {
            resources.insert("rust_analyzer".into(), rust_analyzer);
        }
        return Ok(Some(crate::components::write_activation(
            config_dir, server, resources,
        )?));
    }

    let requirements: &[(&str, &str, &str)] = match server {
        "gitnexus" => &[
            ("node", "node-runtime", "node"),
            ("wsl_node", "node-runtime", "wsl_node"),
            ("entry", "gitnexus", "entry"),
        ],
        "shrimp" => &[
            ("node", "node-runtime", "node"),
            ("wsl_node", "node-runtime", "wsl_node"),
            ("entry", "shrimp", "entry"),
        ],
        "browser" => &[
            ("node", "node-runtime", "node"),
            ("entry", "browser", "entry"),
            ("chrome", "browser", "chrome"),
        ],
        "octofs" => &[("exe", "octofs", "exe")],
        "terminal" => &[
            ("node", "node-runtime", "node"),
            ("wsl_node", "node-runtime", "wsl_node"),
            ("entry", "terminal", "entry"),
            ("wsl_entry", "terminal", "wsl_entry"),
        ],
        other => anyhow::bail!("unknown Developer component-backed capability {other:?}"),
    };
    let mut resources = BTreeMap::new();
    for (logical, component, key) in requirements {
        let Some(path) = current_resource(config_dir, component, key) else {
            return Ok(None);
        };
        resources.insert((*logical).to_owned(), path);
    }
    Ok(Some(crate::components::write_activation(
        config_dir, server, resources,
    )?))
}

fn release_definition(server: &str, activation: &str) -> Result<ServerConfig> {
    match server {
        "gitnexus" => release_server(json!({
            "lifecycle": "release",
            "execution_binding": "repository",
            "command": logical_command("gitnexus", activation),
            "args": ["mcp"],
            "env": {}
        })),
        "shrimp" => release_server(json!({
            "lifecycle": "release",
            "execution_binding": "repository",
            "command": logical_command("shrimp", activation),
            "args": [],
            "env": {
                "DATA_DIR": ".developer/planner",
                "TEMPLATES_USE": "en"
            },
            "tools": [
                "list_tasks",
                "get_task_detail",
                "split_tasks",
                "update_task",
                "execute_task",
                "verify_task",
                "delete_task"
            ]
        })),
        "lsp" => release_server(json!({
            "lifecycle": "release",
            "execution_binding": "repository",
            "command": logical_command("lsp", activation),
            "args": [],
            "env": {}
        })),
        "chrome-devtools" => release_server(json!({
            "lifecycle": "release",
            "execution_binding": "host",
            "command": logical_command("browser", activation),
            "args": [],
            "env": {}
        })),
        "octofs" => octofs_release_server(activation),
        "terminal" => terminal_release_server(activation),
        other => anyhow::bail!("unknown release capability {other:?}"),
    }
}

fn merge_release_configuration(
    name: &str,
    existing: Option<&ServerConfig>,
    next: &mut ServerConfig,
) {
    let Some(existing) = existing else {
        return;
    };
    next.enabled = existing.enabled;
    if matches!(name, "octofs" | "terminal") {
        return;
    }
    next.args = existing.args.clone();
    next.env = existing.env.clone();
    next.env_credentials = existing.env_credentials.clone();
    next.tools = existing.tools.clone();
}

fn release_owned(server: &ServerConfig) -> bool {
    server.lifecycle == ServerLifecycle::Release
        && server.command.as_deref().is_some_and(|command| {
            parse_logical_command(command).is_some()
                || command
                    .strip_prefix("developer-release:")
                    .is_some_and(|legacy| {
                        matches!(
                            legacy,
                            "gitnexus" | "shrimp" | "lsp" | "browser" | "octofs" | "terminal"
                        )
                    })
        })
}

pub(crate) fn reconcile(config_dir: &Path) -> Result<()> {
    let package_root = package_root()?;
    if !packaged_runtime_present(&package_root) {
        return Ok(());
    }

    let mut config = match RuntimeConfig::load_or_default(config_dir) {
        Ok(config) => config,
        Err(error) => {
            eprintln!(
                "Developer component reconciliation deferred until runtime recovery: {error:#}"
            );
            return Ok(());
        }
    };
    let before = serde_json::to_vec(&config)?;

    for (config_name, activation_name) in [
        ("gitnexus", "gitnexus"),
        ("shrimp", "shrimp"),
        ("lsp", "lsp"),
        ("chrome-devtools", "browser"),
        ("octofs", "octofs"),
        ("terminal", "terminal"),
    ] {
        let activation = component_activation(config_dir, activation_name)?;
        match activation {
            Some(activation) => {
                let replace = config.servers.get(config_name).is_none_or(release_owned);
                if replace {
                    let existing = config.servers.get(config_name).cloned();
                    let mut next = release_definition(config_name, &activation)?;
                    merge_release_configuration(config_name, existing.as_ref(), &mut next);
                    config.servers.insert(config_name.to_owned(), next);
                }
            }
            None => {
                // Keep the last release descriptor visible when files disappear. The component
                // repair/health path must report failure instead of silently dropping a family.
            }
        }
    }

    merge_unique(&mut config.default_skills, "engineering-workflow");

    if serde_json::to_vec(&config)? != before {
        config.save(config_dir)?;
    }
    Ok(())
}

fn write_derived_config(config_dir: &Path, name: &str, text: &str) -> Result<PathBuf> {
    let tools = config_dir.join("tools");
    std::fs::create_dir_all(&tools)
        .with_context(|| format!("cannot create {}", tools.display()))?;
    let path = tools.join(name);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        let temporary = tools.join(format!(".{name}-{}.tmp", uuid::Uuid::new_v4()));
        std::fs::write(&temporary, text.as_bytes())
            .with_context(|| format!("cannot write {}", temporary.display()))?;
        crate::platform::replace_file(&temporary, &path)
            .with_context(|| format!("cannot replace {}", path.display()))?;
    }
    Ok(path)
}

fn activation_resource(activation: &crate::components::Activation, key: &str) -> Result<PathBuf> {
    let path = PathBuf::from(
        activation
            .resources
            .get(key)
            .with_context(|| format!("component activation is missing resource {key:?}"))?,
    );
    if !path.is_file() {
        anyhow::bail!(
            "component activation resource is missing: {}",
            path.display()
        );
    }
    Ok(path)
}

fn ensure_native_lsp_config(
    config_dir: &Path,
    activation: &crate::components::Activation,
) -> Result<PathBuf> {
    let mut text = String::from("[workspace]\nroots = []\n");
    if let Some(rust_analyzer) = activation.resources.get("rust_analyzer") {
        let command = serde_json::to_string(rust_analyzer)?;
        text.push_str(&format!(
            "\n[[lsp_servers]]\nlanguage_id = \"rust\"\ncommand = {command}\nargs = []\nfile_patterns = [\"**/*.rs\"]\n"
        ));
    }
    if let (Some(node), Some(pyright)) = (
        activation.resources.get("node"),
        activation.resources.get("pyright"),
    ) {
        let node = serde_json::to_string(node)?;
        let pyright = serde_json::to_string(pyright)?;
        text.push_str(&format!(
            "\n[[lsp_servers]]\nlanguage_id = \"python\"\ncommand = {node}\nargs = [{pyright}, \"--stdio\"]\nfile_patterns = [\"**/*.py\", \"**/*.pyi\"]\n"
        ));
    }
    write_derived_config(config_dir, "mcpls-windows.toml", &text)
}

fn ensure_wsl_lsp_config(
    config_dir: &Path,
    activation: &crate::components::Activation,
) -> Result<PathBuf> {
    let mut text = String::from("[workspace]\nroots = []\n");
    if activation.resources.contains_key("wsl_node") && activation.resources.contains_key("pyright")
    {
        text.push_str(
            r#"
[[lsp_servers]]
language_id = "python"
command = "/bin/sh"
args = ["-c", "exec \"$DEVELOPER_RELEASE_NODE\" \"$DEVELOPER_RELEASE_PYRIGHT\" --stdio"]
file_patterns = ["**/*.py", "**/*.pyi"]
"#,
        );
    }
    write_derived_config(config_dir, "mcpls-wsl.toml", &text)
}

pub(crate) fn native_stdio(
    config_dir: &Path,
    server: &str,
    activation_digest: &str,
    args: &[String],
) -> Result<(String, Vec<String>)> {
    let activation = crate::components::read_activation(config_dir, activation_digest)?;
    if activation.server != server {
        anyhow::bail!(
            "component activation {:?} belongs to {:?}, not {server:?}",
            activation_digest,
            activation.server
        );
    }
    if server == "octofs" {
        let command = activation_resource(&activation, "exe")?;
        return Ok((command.to_string_lossy().into_owned(), args.to_vec()));
    }
    if server == "lsp" {
        let command = activation_resource(&activation, "mcpls")?;
        let config = ensure_native_lsp_config(config_dir, &activation)?;
        let mut resolved = vec!["--config".into(), config.to_string_lossy().into_owned()];
        resolved.extend_from_slice(args);
        return Ok((command.to_string_lossy().into_owned(), resolved));
    }

    let node = activation_resource(&activation, "node")?;
    let entry = activation_resource(&activation, "entry")?;
    let mut resolved = vec![entry.to_string_lossy().into_owned()];
    if server == "browser" {
        let browser = activation_resource(&activation, "chrome")?;
        let profile = config_dir.join("browser").join("chrome-profile");
        std::fs::create_dir_all(&profile).with_context(|| {
            format!(
                "cannot create Developer Browser profile {}",
                profile.display()
            )
        })?;
        resolved.extend([
            "--executablePath".into(),
            browser.to_string_lossy().into_owned(),
            "--userDataDir".into(),
            profile.to_string_lossy().into_owned(),
            "--no-usage-statistics".into(),
        ]);
    }
    resolved.extend_from_slice(args);
    Ok((node.to_string_lossy().into_owned(), resolved))
}

pub(crate) fn wsl_stdio(
    config_dir: &Path,
    distribution: &str,
    repository: &str,
    server: &str,
    activation_digest: &str,
    args: &[String],
    environment: &BTreeMap<String, String>,
) -> Result<TokioCommand> {
    if !matches!(server, "gitnexus" | "shrimp" | "lsp" | "terminal") {
        anyhow::bail!("unknown Developer WSL component capability {server:?}");
    }
    let activation = crate::components::read_activation(config_dir, activation_digest)?;
    if activation.server != server {
        anyhow::bail!(
            "component activation {:?} belongs to {:?}, not {server:?}",
            activation_digest,
            activation.server
        );
    }
    let config = ensure_wsl_lsp_config(config_dir, &activation)?;
    let (node, primary, secondary) = if server == "lsp" {
        let primary = activation_resource(&activation, "wsl_mcpls")?;
        let node = activation
            .resources
            .get("wsl_node")
            .map(PathBuf::from)
            .unwrap_or_else(|| primary.clone());
        let secondary = activation
            .resources
            .get("pyright")
            .map(PathBuf::from)
            .unwrap_or_else(|| primary.clone());
        (node, primary, secondary)
    } else if server == "terminal" {
        let node = activation_resource(&activation, "wsl_node")?;
        let entry = activation_resource(&activation, "wsl_entry")?;
        (node, entry.clone(), entry)
    } else {
        let node = activation_resource(&activation, "wsl_node")?;
        let entry = activation_resource(&activation, "entry")?;
        (node, entry.clone(), entry)
    };
    let script = r#"
set -eu
config=$(wslpath -u "$1")
server=$2
node=$(wslpath -u "$3")
primary=$(wslpath -u "$4")
secondary=$(wslpath -u "$5")
shift 5
case "$server" in
  gitnexus|shrimp|terminal)
    exec "$node" "$primary" "$@"
    ;;
  lsp)
    export DEVELOPER_RELEASE_NODE="$node"
    export DEVELOPER_RELEASE_PYRIGHT="$secondary"
    exec "$primary" --config "$config" "$@"
    ;;
  *)
    echo "unknown Developer component capability: $server" >&2
    exit 126
    ;;
esac
"#;
    let mut launcher_args = vec![
        "-c".to_string(),
        script.to_string(),
        "developer-component".to_string(),
        config.to_string_lossy().into_owned(),
        server.to_string(),
        node.to_string_lossy().into_owned(),
        primary.to_string_lossy().into_owned(),
        secondary.to_string_lossy().into_owned(),
    ];
    launcher_args.extend_from_slice(args);
    crate::execution_target::wsl_stdio_command(
        distribution,
        repository,
        "/bin/sh",
        &launcher_args,
        environment,
    )
}

pub(crate) fn parse_logical_command(command: &str) -> Option<(&str, &str)> {
    let value = command.strip_prefix(RELEASE_PREFIX)?;
    let (server, activation) = value.split_once(':')?;
    if server.is_empty()
        || activation.len() != 64
        || !activation.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return None;
    }
    Some((server, activation))
}

pub(crate) fn packaged_skill_path(alias: &str) -> Option<PathBuf> {
    if !matches!(
        alias,
        "architecture-governance" | "rust-engineering" | "chrome-devtools"
    ) {
        return None;
    }
    let path = package_root().ok()?.join("skills").join(alias);
    path.join("SKILL.md").is_file().then_some(path)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::runtime_config::ServerExecutionBinding;

    #[test]
    fn release_capability_filters_keep_execution_authority_out_of_octofs_and_terminal() {
        let activation = "0".repeat(64);
        let octofs = octofs_release_server(&activation).unwrap();
        assert_eq!(octofs.execution_binding, Some(ServerExecutionBinding::Host));
        let octofs_tools = octofs.tools.unwrap();
        assert_eq!(
            octofs_tools,
            ["view", "text_editor", "batch_edit", "extract_lines"]
        );
        assert!(
            !octofs_tools
                .iter()
                .any(|tool| tool == "shell" || tool == "workdir")
        );

        let terminal = terminal_release_server(&activation).unwrap();
        assert_eq!(
            terminal.execution_binding,
            Some(ServerExecutionBinding::Repository)
        );
        let terminal_tools = terminal.tools.unwrap();
        assert_eq!(
            terminal_tools,
            [
                "terminal_operate",
                "terminal_list",
                "terminal_get_info",
                "terminal_close"
            ]
        );
        assert!(!terminal_tools.iter().any(|tool| tool == "shell_execute"));
        let disabled = terminal.env["MCP_DISABLED_TOOLS"]
            .split(',')
            .collect::<Vec<_>>();
        assert!(disabled.contains(&"shell_execute"));
        assert!(disabled.contains(&"process_get_execution"));
        assert!(disabled.contains(&"shell_set_default_workdir"));
    }

    #[test]
    fn browser_is_not_a_wsl_release_capability() {
        let config = std::env::temp_dir().join(format!(
            "developer-browser-host-only-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&config).unwrap();
        let error = wsl_stdio(
            &config,
            "Ubuntu-24.04",
            "/mnt/c/repo",
            "browser",
            &"0".repeat(64),
            &[],
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unknown Developer WSL component capability")
        );
        std::fs::remove_dir_all(config).unwrap();
    }
}
