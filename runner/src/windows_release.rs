#![cfg(windows)]

//! Release-owned engineering runtime for packaged Windows installations.
//!
//! Mutable runtime.json stores logical Developer release identities, never WindowsApps paths.
//! Native repositories execute the signed Windows runtime; WSL repositories execute the signed
//! Linux runtime from the same package through the selected distribution. Package-root conversion
//! is delegated to provider-native wslpath at process start, so package updates cannot leave stale
//! translated paths in persistent state.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};

use anyhow::{Context, Result};
use serde_json::json;
use tokio::process::Command as TokioCommand;

use crate::core::runtime_config::{RuntimeConfig, ServerConfig, ServerLifecycle};

const RELEASE_PREFIX: &str = "developer-component:";

pub(crate) fn logical_command(server: &str, activation: &str) -> String {
    format!("{RELEASE_PREFIX}{server}:{activation}")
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
            ("git", "git", "git"),
        ],
        "shrimp" => &[
            ("node", "node-runtime", "node"),
            ("wsl_node", "node-runtime", "wsl_node"),
            ("entry", "shrimp", "entry"),
        ],
        "browser" => &[
            ("node", "node-runtime", "node"),
            ("entry", "browser", "entry"),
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
fn registry_string(key: &str, value_name: &str) -> Option<String> {
    let output = StdCommand::new("reg.exe")
        .args(["query", key, "/v", value_name])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        if fields.next() != Some(value_name) || fields.next() != Some("REG_SZ") {
            continue;
        }
        let value = fields.collect::<Vec<_>>().join(" ");
        if !value.is_empty() {
            return Some(value);
        }
    }
    None
}

fn d7_config_dir() -> Option<PathBuf> {
    if let Some(path) = registry_string(
        r"HKCU\Software\OpenAI\Developer\Installations\Developer.V7",
        "ConfigDirectory",
    )
    .map(PathBuf::from)
    .filter(|path| path.join("runtime.json").is_file())
    {
        return Some(path);
    }

    if let Some(path) = registry_string(
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Developer.V7_is1",
        "InstallLocation",
    )
    .map(PathBuf::from)
    .map(|root| root.join("State").join("instance"))
    .filter(|path| path.join("runtime.json").is_file())
    {
        return Some(path);
    }

    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|root| root.join("DeveloperV7").join("instance"))
        .filter(|path| path.join("runtime.json").is_file())
}

fn same_repository(left: &str, right: &str) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => left.eq_ignore_ascii_case(right),
    }
}

fn merge_legacy_projects_from(
    source_config_dir: &Path,
    config: &mut RuntimeConfig,
) -> Result<usize> {
    let path = source_config_dir.join("runtime.json");
    if !path.is_file() {
        return Ok(0);
    }
    let value: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
    )
    .with_context(|| format!("{} is not valid legacy runtime JSON", path.display()))?;
    let Some(projects) = value.get("projects").and_then(serde_json::Value::as_object) else {
        return Ok(0);
    };

    let mut imported = 0;
    for (name, legacy) in projects {
        if config.projects.contains_key(name) {
            continue;
        }
        let Some(repository) = legacy.get("repository").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if repository.trim().is_empty()
            || config
                .projects
                .values()
                .any(|project| same_repository(&project.repository, repository))
        {
            continue;
        }
        let default_skills = config.default_skills.clone();
        config.projects.insert(
            name.clone(),
            crate::core::runtime_config::ProjectConfig {
                repository: repository.to_string(),
                workspace_id: None,
                visible: legacy
                    .get("visible")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(true),
                instructions: legacy
                    .get("instructions")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                skills: default_skills,
                disabled_skills: Vec::new(),
                execution_target: None,
            },
        );
        imported += 1;
    }
    Ok(imported)
}

fn import_d7_projects(config_dir: &Path, config: &mut RuntimeConfig) -> Result<usize> {
    if crate::observability::install(config_dir)?.slug != "d8" {
        return Ok(0);
    }
    let Some(source) = d7_config_dir() else {
        return Ok(0);
    };
    if source == config_dir {
        return Ok(0);
    }
    merge_legacy_projects_from(&source, config)
}
fn import_d7_repository_root(config_dir: &Path) -> Result<bool> {
    if crate::observability::install(config_dir)?.slug != "d8" {
        return Ok(false);
    }
    if crate::execution_target::InstanceSettings::load(config_dir)?
        .repository_root
        .is_some()
    {
        return Ok(false);
    }
    let Some(source) = d7_config_dir() else {
        return Ok(false);
    };
    let path = source.join(crate::execution_target::INSTANCE_SETTINGS_FILE);
    if !path.is_file() {
        return Ok(false);
    }
    let value: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?,
    )
    .with_context(|| {
        format!(
            "{} is not valid legacy instance settings JSON",
            path.display()
        )
    })?;
    let Some(root) = value
        .get("repository_root")
        .and_then(serde_json::Value::as_str)
        .filter(|root| !root.trim().is_empty())
    else {
        return Ok(false);
    };
    crate::core::set_repository_root(config_dir, root)
        .map_err(|failure| anyhow::anyhow!("cannot import D7 repository root: {failure:?}"))?;
    Ok(true)
}
pub(crate) fn reconcile(config_dir: &Path) -> Result<()> {
    let resolver = crate::resource_resolver::Resolver::new(config_dir);
    resolver.startup("core.runner")?;
    resolver.startup("core.channel")?;
    resolver.startup("core.component-catalog")?;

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

    if let Err(error) = import_d7_projects(config_dir, &mut config) {
        eprintln!("Developer D7 project import skipped: {error:#}");
    }
    if let Err(error) = import_d7_repository_root(config_dir) {
        eprintln!("Developer D7 repository-root import skipped: {error:#}");
    }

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

fn git_runtime_bin(git: &Path) -> Result<PathBuf> {
    let root = git
        .parent()
        .and_then(Path::parent)
        .context("packaged Git resource is not inside the expected component root")?;
    for runtime in ["mingw64", "clangarm64", "mingw32"] {
        let bin = root.join(runtime).join("bin");
        let Ok(entries) = std::fs::read_dir(&bin) else {
            continue;
        };
        let mut crypto = false;
        let mut ssl = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            crypto |= name.starts_with("libcrypto-3-") && name.ends_with(".dll");
            ssl |= name.starts_with("libssl-3-") && name.ends_with(".dll");
        }
        if crypto && ssl {
            return Ok(bin);
        }
    }
    anyhow::bail!("packaged Git runtime is missing the OpenSSL 3 DLL pair required by GitNexus")
}

pub(crate) fn augment_native_environment(
    config_dir: &Path,
    server: &str,
    activation_digest: &str,
    environment: &mut BTreeMap<String, String>,
) -> Result<()> {
    if server != "gitnexus" {
        return Ok(());
    }
    let activation = crate::components::read_activation(config_dir, activation_digest)?;
    if activation.server != server {
        anyhow::bail!(
            "component activation {:?} belongs to {:?}, not {server:?}",
            activation_digest,
            activation.server
        );
    }
    let git = activation_resource(&activation, "git")?;
    let runtime = git_runtime_bin(&git)?;
    let mut paths = vec![runtime];
    if let Some(existing) = environment
        .get("PATH")
        .cloned()
        .or_else(|| std::env::var("PATH").ok())
    {
        paths.extend(std::env::split_paths(&existing));
    }
    let joined = std::env::join_paths(paths)
        .map_err(|error| anyhow::anyhow!("cannot construct GitNexus DLL search PATH: {error}"))?;
    environment.insert("PATH".into(), joined.to_string_lossy().into_owned());
    Ok(())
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

const BROWSER_STARTUP_LOCK: &str = "browser-startup.lock";

pub(crate) fn chrome_stable_path() -> Result<PathBuf> {
    let mut candidates = Vec::new();
    for variable in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"] {
        if let Some(root) = std::env::var_os(variable) {
            candidates.push(
                PathBuf::from(root)
                    .join("Google")
                    .join("Chrome")
                    .join("Application")
                    .join("chrome.exe"),
            );
        }
    }
    candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .context(
            "Google Chrome Stable is not installed in a supported Windows location; install Chrome Stable, then retry Developer Browser",
        )
}

fn browser_startup_lock(profile: &Path) -> Result<crate::platform::ExclusiveFileLock> {
    let root = profile
        .parent()
        .context("Developer Browser profile has no parent directory")?;
    std::fs::create_dir_all(root)
        .with_context(|| format!("cannot create Developer Browser state {}", root.display()))?;
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(root.join(BROWSER_STARTUP_LOCK))
        .context("cannot open Developer Browser startup lock")?;
    crate::platform::ExclusiveFileLock::new(file, "cannot lock Developer Browser startup")
}

fn launch_browser(profile: &Path) -> Result<()> {
    std::fs::create_dir_all(profile).with_context(|| {
        format!(
            "cannot create Developer Browser profile {}",
            profile.display()
        )
    })?;
    let _lock = browser_startup_lock(profile)?;
    let chrome = chrome_stable_path()?;
    StdCommand::new(&chrome)
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("cannot start Google Chrome Stable {}", chrome.display()))?;
    Ok(())
}

fn browser_mcp_arguments(entry: &Path, profile: &Path, configured: &[String]) -> Vec<String> {
    let mut resolved = vec![
        entry.to_string_lossy().into_owned(),
        "--autoConnect".into(),
        format!("--userDataDir={}", profile.display()),
        "--no-usage-statistics".into(),
    ];
    resolved.extend_from_slice(configured);
    resolved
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
    if server == "browser" {
        let profile = crate::resource_resolver::Resolver::new(config_dir)
            .browser_profile()?
            .path;
        launch_browser(&profile)?;
        return Ok((
            node.to_string_lossy().into_owned(),
            browser_mcp_arguments(&entry, &profile, args),
        ));
    }
    let mut resolved = vec![entry.to_string_lossy().into_owned()];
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

pub(crate) fn packaged_skill_path(config_dir: &Path, alias: &str) -> Option<PathBuf> {
    if !matches!(
        alias,
        "architecture-governance" | "rust-engineering" | "chrome-devtools"
    ) {
        return None;
    }
    let path = crate::resource_resolver::Resolver::new(config_dir)
        .startup(&format!("skill.{alias}"))
        .ok()?
        .path;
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
    fn packaged_git_runtime_supplies_openssl_dll_search_directory() {
        let root = std::env::temp_dir().join(format!(
            "developer-git-runtime-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let git = root.join("cmd").join("git.exe");
        let bin = root.join("mingw64").join("bin");
        std::fs::create_dir_all(git.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(&git, b"git").unwrap();
        std::fs::write(bin.join("libcrypto-3-x64.dll"), b"crypto").unwrap();
        std::fs::write(bin.join("libssl-3-x64.dll"), b"ssl").unwrap();

        assert_eq!(git_runtime_bin(&git).unwrap(), bin);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn legacy_d7_project_merge_is_read_only_and_duplicate_safe() {
        let root = std::env::temp_dir().join(format!(
            "developer-d7-project-import-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let source = root.join("d7");
        let existing_repo = root.join("existing");
        let imported_repo = root.join("imported");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&existing_repo).unwrap();
        std::fs::create_dir_all(&imported_repo).unwrap();

        let source_bytes = serde_json::to_vec_pretty(&serde_json::json!({
            "projects": {
                "p3b-v7": {
                    "repository": existing_repo,
                    "visible": true
                },
                "imported-project": {
                    "repository": imported_repo,
                    "visible": false,
                    "instructions": "legacy instructions must remain useful"
                }
            }
        }))
        .unwrap();
        std::fs::write(source.join("runtime.json"), &source_bytes).unwrap();

        let mut config = RuntimeConfig {
            default_skills: vec!["engineering-workflow".into()],
            ..RuntimeConfig::default()
        };
        config.projects.insert(
            "already-registered".into(),
            crate::core::runtime_config::ProjectConfig {
                repository: existing_repo.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: config.default_skills.clone(),
                disabled_skills: Vec::new(),
                execution_target: None,
            },
        );

        assert_eq!(merge_legacy_projects_from(&source, &mut config).unwrap(), 1);
        let imported = config.projects.get("imported-project").unwrap();
        assert_eq!(imported.repository, imported_repo.to_string_lossy());
        assert!(!imported.visible);
        assert_eq!(
            imported.instructions,
            "legacy instructions must remain useful"
        );
        assert_eq!(imported.skills, ["engineering-workflow"]);
        assert!(!config.projects.contains_key("p3b-v7"));
        assert_eq!(
            std::fs::read(source.join("runtime.json")).unwrap(),
            source_bytes
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn browser_mcp_auto_connects_to_normal_persistent_chrome_profile() {
        let profile = Path::new(r"C:\Developer\browser\chrome-profile");
        let args = browser_mcp_arguments(
            Path::new(r"C:\component\chrome-devtools-mcp.js"),
            profile,
            &[],
        );
        assert!(args.iter().any(|arg| arg == "--autoConnect"));
        assert!(
            args.iter()
                .any(|arg| { arg == &format!("--userDataDir={}", profile.display()) })
        );
        assert!(args.iter().any(|arg| arg == "--no-usage-statistics"));
        for forbidden in [
            "--browser-url",
            "--browserUrl",
            "--executablePath",
            "--enable-automation",
            "--disable-sync",
            "--remote-debugging-port",
            "--remote-debugging-address",
        ] {
            assert!(
                args.iter().all(|arg| !arg.starts_with(forbidden)),
                "Developer Browser must attach to normal Chrome without debug-launch flags: {forbidden}"
            );
        }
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
