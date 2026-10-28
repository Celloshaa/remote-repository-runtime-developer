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
    crate::components::resource(config_dir, component, None, key)
}

fn component_activation(config_dir: &Path, server: &str) -> Result<Option<String>> {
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
        "lsp" => &[
            ("node", "node-runtime", "node"),
            ("wsl_node", "node-runtime", "wsl_node"),
            ("mcpls", "lsp", "mcpls"),
            ("wsl_mcpls", "lsp", "wsl_mcpls"),
            ("pyright", "lsp", "pyright"),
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
    let enabled = config
        .servers
        .iter()
        .map(|(name, server)| (name.clone(), server.enabled))
        .collect::<BTreeMap<_, _>>();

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
                    config.servers.insert(
                        config_name.to_owned(),
                        release_definition(config_name, &activation)?,
                    );
                }
            }
            None => {
                // Keep the last release descriptor visible when files disappear. The component
                // repair/health path must report failure instead of silently dropping a family.
            }
        }
    }

    for (name, was_enabled) in enabled {
        if let Some(server) = config.servers.get_mut(&name) {
            server.enabled = was_enabled;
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
    let node = activation_resource(activation, "node")?;
    let pyright = activation_resource(activation, "pyright")?;
    let node = serde_json::to_string(&node.to_string_lossy())?;
    let pyright = serde_json::to_string(&pyright.to_string_lossy())?;
    let text = format!(
        "[workspace]\nroots = []\n\n[[lsp_servers]]\nlanguage_id = \"rust\"\ncommand = \"rust-analyzer\"\nargs = []\nfile_patterns = [\"**/*.rs\"]\n\n[[lsp_servers]]\nlanguage_id = \"python\"\ncommand = {node}\nargs = [{pyright}, \"--stdio\"]\nfile_patterns = [\"**/*.py\", \"**/*.pyi\"]\n"
    );
    write_derived_config(config_dir, "mcpls-windows.toml", &text)
}

fn ensure_wsl_lsp_config(config_dir: &Path) -> Result<PathBuf> {
    // DEVELOPER_RELEASE_NODE/PYRIGHT are exported by the signed WSL launcher immediately before
    // mcpls starts. This keeps the derived config independent of a versioned WindowsApps path.
    let text = r#"[workspace]
roots = []

[[lsp_servers]]
language_id = "rust"
command = "rust-analyzer"
args = []
file_patterns = ["**/*.rs"]

[[lsp_servers]]
language_id = "python"
command = "/bin/sh"
args = ["-c", "exec \"$DEVELOPER_RELEASE_NODE\" \"$DEVELOPER_RELEASE_PYRIGHT\" --stdio"]
file_patterns = ["**/*.py", "**/*.pyi"]
"#;
    write_derived_config(config_dir, "mcpls-wsl.toml", text)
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
        return Ok((
            command.to_string_lossy().into_owned(),
            vec!["--config".into(), config.to_string_lossy().into_owned()],
        ));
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
    let config = ensure_wsl_lsp_config(config_dir)?;
    let node = activation_resource(&activation, "wsl_node")?;
    let (primary, secondary) = if server == "lsp" {
        (
            activation_resource(&activation, "wsl_mcpls")?,
            activation_resource(&activation, "pyright")?,
        )
    } else if server == "terminal" {
        let entry = activation_resource(&activation, "wsl_entry")?;
        (entry.clone(), entry)
    } else {
        let entry = activation_resource(&activation, "entry")?;
        (entry.clone(), entry)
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
    exec "$primary" --config "$config"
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
