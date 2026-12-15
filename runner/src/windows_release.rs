#![cfg(windows)]

//! Release-owned engineering runtime for packaged Windows installations.
//!
//! Mutable runtime.json stores logical Developer release identities, never WindowsApps paths.
//! Packaged component-backed capabilities execute only signed Windows runtimes. WSL can still be
//! selected for provider-native shell/process execution, but this Windows release does not package
//! or execute Linux copies of Developer-managed component runtimes.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::json;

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
        let mut resources = BTreeMap::from([("mcpls".to_owned(), mcpls)]);
        let pyright = current_resource(config_dir, "lsp-python", "pyright");
        let typescript_language_server =
            current_resource(config_dir, "lsp-typescript", "typescript_language_server");
        let typescript_tsserver =
            current_resource(config_dir, "lsp-typescript", "typescript_tsserver");
        if typescript_language_server.is_some() != typescript_tsserver.is_some() {
            return Ok(None);
        }
        if pyright.is_some() || typescript_language_server.is_some() {
            let Some(node) = current_resource(config_dir, "node-runtime", "node") else {
                return Ok(None);
            };
            resources.insert("node".into(), node);
        }
        if let Some(pyright) = pyright {
            resources.insert("pyright".into(), pyright);
        }
        if let (Some(server), Some(tsserver)) = (typescript_language_server, typescript_tsserver) {
            resources.insert("typescript_language_server".into(), server);
            resources.insert("typescript_tsserver".into(), tsserver);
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
            ("entry", "gitnexus", "entry"),
            ("git", "git", "git"),
        ],
        "shrimp" => &[
            ("node", "node-runtime", "node"),
            ("entry", "shrimp", "entry"),
        ],
        "browser" => &[
            ("node", "node-runtime", "node"),
            ("entry", "browser", "entry"),
        ],
        "octofs" => &[("exe", "octofs", "exe")],
        "terminal" => &[
            ("node", "node-runtime", "node"),
            ("entry", "terminal", "entry"),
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
                "TEMPLATES_USE": "en",
                "ENABLE_GUI": "false"
            },
            "tools": [
                "list_tasks",
                "query_task",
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

fn d8_upgrade_target(config_dir: &Path) -> Result<bool> {
    let release = crate::observability::install(config_dir)?.release;
    Ok(release.split('.').next().is_some_and(|major| major == "8"))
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
                execution_target: None,
            },
        );
        imported += 1;
    }
    Ok(imported)
}

fn import_d7_projects(config_dir: &Path, config: &mut RuntimeConfig) -> Result<usize> {
    if !d8_upgrade_target(config_dir)? {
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
    if !d8_upgrade_target(config_dir)? {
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
fn import_d7_cloudflare_accounts(config_dir: &Path) -> Result<bool> {
    let install = crate::observability::install(config_dir)?;
    if install
        .release
        .split('.')
        .next()
        .is_none_or(|major| major != "8")
    {
        return Ok(false);
    }
    let Some(source) = d7_config_dir() else {
        return Ok(false);
    };
    if source == config_dir {
        return Ok(false);
    }
    let cloudflare = crate::retrieval::sync_legacy_accounts_exact(config_dir, &source)?;
    let github = crate::owner_credentials::sync_legacy_github_exact(&source, config_dir)?;
    Ok(cloudflare || github)
}

fn migrate_runtime_schema_v804(config_dir: &Path) -> Result<()> {
    let path = config_dir.join(crate::core::runtime_config::FILE_NAME);
    if !path.is_file() {
        return Ok(());
    }
    let bytes = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut value: serde_json::Value =
        serde_json::from_slice(crate::core::runtime_config::json_bytes(&bytes))
            .with_context(|| format!("{} is invalid", path.display()))?;
    let object = value
        .as_object_mut()
        .context("runtime.json root must be an object")?;

    let legacy = object.contains_key("default_skills")
        || object.contains_key("default_servers")
        || object
            .get("projects")
            .and_then(serde_json::Value::as_object)
            .is_some_and(|projects| {
                projects.values().any(|project| {
                    project.get("skills").is_some()
                        || project.get("disabled_skills").is_some()
                        || project.get("servers").is_some()
                })
            })
        || object
            .get("ephemeral_workspaces")
            .and_then(serde_json::Value::as_object)
            .is_some_and(|workspaces| {
                workspaces
                    .values()
                    .any(|workspace| workspace.get("skills").is_some())
            });
    if !legacy && object.contains_key("enabled_skills") && object.contains_key("removed_skills") {
        return Ok(());
    }

    let mut enabled_skills = std::collections::BTreeSet::<String>::new();
    let mut enabled_servers = std::collections::BTreeSet::<String>::new();
    let collect = |entry: Option<&serde_json::Value>,
                   target: &mut std::collections::BTreeSet<String>|
     -> Result<()> {
        if let Some(values) = entry {
            for value in values
                .as_array()
                .context("legacy membership must be an array")?
            {
                target.insert(
                    value
                        .as_str()
                        .context("legacy membership values must be strings")?
                        .to_string(),
                );
            }
        }
        Ok(())
    };

    collect(object.get("default_skills"), &mut enabled_skills)?;
    collect(object.get("default_servers"), &mut enabled_servers)?;

    if let Some(projects) = object
        .get_mut("projects")
        .and_then(serde_json::Value::as_object_mut)
    {
        for project in projects.values_mut() {
            if let Some(project) = project.as_object_mut() {
                collect(project.get("skills"), &mut enabled_skills)?;
                collect(project.get("servers"), &mut enabled_servers)?;
                project.remove("skills");
                project.remove("disabled_skills");
                project.remove("servers");
            }
        }
    }
    if let Some(workspaces) = object
        .get_mut("ephemeral_workspaces")
        .and_then(serde_json::Value::as_object_mut)
    {
        for workspace in workspaces.values_mut() {
            if let Some(workspace) = workspace.as_object_mut() {
                collect(workspace.get("skills"), &mut enabled_skills)?;
                workspace.remove("skills");
            }
        }
    }
    if let Some(servers) = object
        .get_mut("servers")
        .and_then(serde_json::Value::as_object_mut)
    {
        for (name, server) in servers {
            if let Some(server) = server.as_object_mut() {
                server.insert(
                    "enabled".into(),
                    serde_json::Value::Bool(
                        enabled_servers.is_empty() || enabled_servers.contains(name),
                    ),
                );
                let legacy_lifecycle = server
                    .get("lifecycle")
                    .and_then(serde_json::Value::as_str)
                    .is_none_or(|value| value == "unmanaged");
                if legacy_lifecycle {
                    server.insert(
                        "lifecycle".into(),
                        serde_json::Value::String("owner".into()),
                    );
                }
                if !server.contains_key("execution_binding") {
                    let binding = if server
                        .get("url")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|value| !value.trim().is_empty())
                    {
                        "remote"
                    } else {
                        "repository"
                    };
                    server.insert(
                        "execution_binding".into(),
                        serde_json::Value::String(binding.into()),
                    );
                }
            }
        }
    }

    object.remove("default_skills");
    object.remove("default_servers");
    object.insert(
        "enabled_skills".into(),
        serde_json::Value::Array(
            enabled_skills
                .into_iter()
                .map(serde_json::Value::String)
                .collect(),
        ),
    );
    object.insert("removed_skills".into(), serde_json::json!([]));

    let temporary = path.with_extension(format!("v804-{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&temporary, serde_json::to_vec_pretty(&value)?)?;
    crate::platform::replace_file(&temporary, &path)?;
    Ok(())
}

pub(crate) fn reconcile(config_dir: &Path) -> Result<()> {
    reconcile_with_startup(config_dir, false)
}

pub(crate) fn reconcile_registered_release(config_dir: &Path) -> Result<()> {
    reconcile_with_startup(config_dir, true)
}

fn reconcile_with_startup(config_dir: &Path, registered_release: bool) -> Result<()> {
    let resolver = crate::resource_resolver::Resolver::new(config_dir);
    if registered_release {
        resolver.startup_registered_release("core.runner")?;
        resolver.startup_registered_release("core.channel")?;
        resolver.startup_registered_release("core.component-catalog")?;
    } else {
        resolver.startup("core.runner")?;
        resolver.startup("core.channel")?;
        resolver.startup("core.component-catalog")?;
    }

    migrate_runtime_schema_v804(config_dir)?;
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

    if let Err(error) = import_d7_projects(config_dir, &mut config) {
        eprintln!("Developer D7 project import skipped: {error:#}");
    }
    if let Err(error) = import_d7_repository_root(config_dir) {
        eprintln!("Developer D7 repository-root import skipped: {error:#}");
    }

    if let Err(error) = import_d7_cloudflare_accounts(config_dir) {
        eprintln!("Developer D7 Cloudflare account import skipped: {error:#}");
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
    for runtime in ["ucrt64", "mingw64", "clangarm64", "mingw32"] {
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

fn native_windows_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\")
        && rest.as_bytes().get(1) == Some(&b':')
    {
        return rest.to_owned();
    }
    text.into_owned()
}

fn ensure_native_lsp_config(
    config_dir: &Path,
    repository: &Path,
    activation: &crate::components::Activation,
) -> Result<PathBuf> {
    let root = serde_json::to_string(&native_windows_path(repository))?;
    let mut text = format!("[workspace]\nroots = [{root}]\n");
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
    if let (Some(node), Some(server), Some(_tsserver)) = (
        activation.resources.get("node"),
        activation.resources.get("typescript_language_server"),
        activation.resources.get("typescript_tsserver"),
    ) {
        let node = serde_json::to_string(node)?;
        let server = serde_json::to_string(server)?;
        text.push_str(&format!(
            "\n[[lsp_servers]]\nlanguage_id = \"typescript\"\ncommand = {node}\nargs = [{server}, \"--stdio\"]\nfile_patterns = [\"**/*.ts\"]\n"
        ));
        text.push_str(&format!(
            "\n[[lsp_servers]]\nlanguage_id = \"typescriptreact\"\ncommand = {node}\nargs = [{server}, \"--stdio\"]\nfile_patterns = [\"**/*.tsx\"]\n"
        ));
    }
    write_derived_config(config_dir, "mcpls-windows.toml", &text)
}

const BROWSER_STARTUP_LOCK: &str = "browser-startup.lock";
const BROWSER_DEVTOOLS_ACTIVE_PORT: &str = "DevToolsActivePort";
const BROWSER_DEVTOOLS_START_TIMEOUT: Duration = Duration::from_secs(10);
const BROWSER_DEVTOOLS_PORT: u16 = 32_990;
const BROWSER_DEVTOOLS_RESPONSE_LIMIT: usize = 64 * 1024;

pub(crate) fn chrome_stable_path(config_dir: &Path) -> Result<PathBuf> {
    if let Ok(resource) =
        crate::resource_resolver::Resolver::new(config_dir).startup("browser.chrome")
        && resource.path.is_file()
    {
        return Ok(resource.path);
    }

    let suffix = Path::new("Google")
        .join("Chrome")
        .join("Application")
        .join("chrome.exe");
    for root in ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
    {
        let candidate = PathBuf::from(root).join(&suffix);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    anyhow::bail!(
        "BROWSER_START_FAILED: Google Chrome Stable is unavailable from Developer startup authority or standard Windows installation roots"
    )
}

fn browser_startup_lock(profile: &Path) -> Result<crate::platform::ExclusiveFileLock> {
    let root = profile
        .parent()
        .context("Developer Browser profile has no parent directory")?;
    std::fs::create_dir_all(root).context("cannot create Developer Browser state")?;
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(root.join(BROWSER_STARTUP_LOCK))
        .context("cannot open Developer Browser startup lock")?;
    crate::platform::ExclusiveFileLock::new(
        file,
        "BROWSER_PROFILE_LOCKED: cannot lock Developer Browser startup",
    )
}

fn browser_chrome_arguments(
    profile: &Path,
    proxy: Option<&crate::network::BrowserProxyPolicy>,
) -> Result<Vec<String>> {
    let state_path = profile.join("Local State");
    let state: serde_json::Value = match fs::read(&state_path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .context("BROWSER_PROFILE_INVALID: invalid Chrome Local State")?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(error) => {
            return Err(error)
                .context("BROWSER_PROFILE_UNAVAILABLE: cannot read Chrome Local State");
        }
    };
    let directory = state
        .pointer("/profile/last_used")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Default");
    if directory.is_empty()
        || directory == "."
        || directory == ".."
        || directory
            .chars()
            .any(|value| value.is_control() || matches!(value, '/' | '\\' | ':'))
    {
        anyhow::bail!(
            "BROWSER_PROFILE_INVALID: Chrome selected profile is not a profile directory name"
        );
    }
    let mut arguments = vec![
        format!("--user-data-dir={}", profile.display()),
        format!("--profile-directory={directory}"),
        format!("--remote-debugging-port={BROWSER_DEVTOOLS_PORT}"),
        "--remote-debugging-address=127.0.0.1".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
    ];
    match proxy {
        Some(proxy) => {
            arguments.push(format!("--proxy-server={}", proxy.server));
            arguments.push(format!("--proxy-bypass-list={}", proxy.bypass));
        }
        None => arguments.push("--no-proxy-server".into()),
    }
    Ok(arguments)
}

/// Check the existing process, rather than assuming a healthy CDP socket uses our profile/proxy.
pub(crate) fn verify_browser_configuration(config_dir: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let profile = crate::resource_resolver::Resolver::new(config_dir)
        .browser_profile()?
        .path;
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?;
    let proxy = if settings.network.mode == crate::network::NetworkMode::Manual {
        Some(crate::network::browser_proxy_policy(config_dir)?)
    } else {
        None
    };
    let expected = browser_chrome_arguments(&profile, proxy.as_ref())?;
    let output = StdCommand::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", r#"
$ErrorActionPreference='Stop'
$expected = $env:DEVELOPER_BROWSER_ARGUMENTS | ConvertFrom-Json
function HasArgument($line, $argument) {
    $plain = $line.Replace('"','')
    return $plain -match ('(?:^|\s)' + [regex]::Escape($argument) + '(?=\s+--|$)')
}
$owned = @(Get-CimInstance Win32_Process -Filter "Name='chrome.exe'" | Where-Object {
    $_.CommandLine -and (HasArgument $_.CommandLine $expected[0]) -and $_.CommandLine -notmatch '(?:^|\s)--type='
})
$matchingBrowsers = @($owned | Where-Object {
    $line=$_.CommandLine
    @($expected | Where-Object { -not (HasArgument $line $_) }).Count -eq 0
})
@{owned=($owned.Count -gt 0); matches=($matchingBrowsers.Count -gt 0)} | ConvertTo-Json -Compress
"#])
        .env("DEVELOPER_BROWSER_ARGUMENTS", serde_json::to_string(&expected)?)
        .creation_flags(0x0800_0000)
        .output().context("BROWSER_CONFIGURATION_UNKNOWN: cannot inspect managed Chrome")?;
    if !output.status.success() {
        anyhow::bail!("BROWSER_CONFIGURATION_UNKNOWN: managed Chrome process inspection failed");
    }
    let result: serde_json::Value = serde_json::from_slice(&output.stdout)
        .context("BROWSER_CONFIGURATION_UNKNOWN: invalid managed Chrome inspection")?;
    if result["owned"] != true {
        anyhow::bail!(
            "BROWSER_CDP_COLLISION: active Chrome does not use the Developer-owned profile"
        );
    }
    if result["matches"] != true {
        anyhow::bail!(
            "BROWSER_RESTART_REQUIRED: restart the Developer-managed Browser to apply the selected persistent profile and Runner network configuration; no direct fallback was used"
        );
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum BrowserDevtoolsProbe {
    Healthy(String),
    Unavailable,
    Invalid(String),
}

fn validate_browser_devtools_version(
    body: &[u8],
    address: SocketAddr,
) -> std::result::Result<(), String> {
    let value: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| "json/version returned invalid JSON".to_owned())?;
    let browser = value
        .get("Browser")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "json/version is missing a Browser identity".to_owned())?;
    if !browser.contains("Chrome") {
        return Err("json/version does not identify Chrome".to_owned());
    }

    let websocket = value
        .get("webSocketDebuggerUrl")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "json/version is missing webSocketDebuggerUrl".to_owned())?;
    let websocket = reqwest::Url::parse(websocket)
        .map_err(|_| "webSocketDebuggerUrl is not a valid URL".to_owned())?;
    if websocket.scheme() != "ws"
        || websocket.host_str() != Some("127.0.0.1")
        || websocket.port() != Some(address.port())
        || !websocket.username().is_empty()
        || websocket.password().is_some()
        || websocket.query().is_some()
        || websocket.fragment().is_some()
    {
        return Err(
            "webSocketDebuggerUrl does not match the fixed loopback Browser endpoint".to_owned(),
        );
    }
    let Some(id) = websocket.path().strip_prefix("/devtools/browser/") else {
        return Err("webSocketDebuggerUrl is not a browser-level DevTools endpoint".to_owned());
    };
    if id.is_empty() || id.contains('/') {
        return Err("webSocketDebuggerUrl has an invalid browser target id".to_owned());
    }
    Ok(())
}

fn browser_http_response_len(response: &[u8]) -> std::result::Result<Option<usize>, String> {
    let Some(header_end) = response.windows(4).position(|window| window == b"\r\n\r\n") else {
        return Ok(None);
    };
    let header = std::str::from_utf8(&response[..header_end])
        .map_err(|_| "the fixed Browser listener returned non-UTF-8 HTTP headers".to_owned())?;
    let mut content_length = None;
    for line in header.lines().skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            return Err("the fixed Browser listener returned malformed HTTP headers".to_owned());
        };
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err(
                    "the fixed Browser listener returned duplicate Content-Length headers"
                        .to_owned(),
                );
            }
            content_length = Some(value.trim().parse::<usize>().map_err(|_| {
                "the fixed Browser listener returned an invalid Content-Length".to_owned()
            })?);
        } else if name.eq_ignore_ascii_case("transfer-encoding")
            && !value.trim().eq_ignore_ascii_case("identity")
        {
            return Err(
                "the fixed Browser listener returned unsupported transfer encoding".to_owned(),
            );
        }
    }
    let Some(content_length) = content_length else {
        return Ok(None);
    };
    let total = header_end
        .checked_add(4)
        .and_then(|value| value.checked_add(content_length))
        .ok_or_else(|| {
            "the fixed Browser listener returned an oversized health response".to_owned()
        })?;
    if total > BROWSER_DEVTOOLS_RESPONSE_LIMIT {
        return Err("the fixed Browser listener returned an oversized health response".to_owned());
    }
    Ok(Some(total))
}

fn probe_browser_devtools(address: SocketAddr) -> BrowserDevtoolsProbe {
    let mut stream = match TcpStream::connect_timeout(&address, Duration::from_millis(250)) {
        Ok(stream) => stream,
        Err(_) => return BrowserDevtoolsProbe::Unavailable,
    };
    if stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .is_err()
        || stream
            .set_write_timeout(Some(Duration::from_millis(500)))
            .is_err()
    {
        return BrowserDevtoolsProbe::Invalid(
            "the fixed Browser listener could not be configured for a bounded health probe"
                .to_owned(),
        );
    }

    let request =
        format!("GET /json/version HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return BrowserDevtoolsProbe::Invalid(
            "the fixed Browser listener rejected the CDP health probe".to_owned(),
        );
    }

    let mut response = Vec::new();
    let mut buffer = [0_u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                if response.len() + read > BROWSER_DEVTOOLS_RESPONSE_LIMIT {
                    return BrowserDevtoolsProbe::Invalid(
                        "the fixed Browser listener returned an oversized health response"
                            .to_owned(),
                    );
                }
                response.extend_from_slice(&buffer[..read]);
                match browser_http_response_len(&response) {
                    Ok(Some(total)) if response.len() >= total => {
                        response.truncate(total);
                        break;
                    }
                    Ok(_) => {}
                    Err(reason) => return BrowserDevtoolsProbe::Invalid(reason),
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return BrowserDevtoolsProbe::Invalid(
                    "the fixed Browser listener did not complete the CDP health response"
                        .to_owned(),
                );
            }
            Err(_) => {
                return BrowserDevtoolsProbe::Invalid(
                    "the fixed Browser listener failed the CDP health probe".to_owned(),
                );
            }
        }
    }

    let Some(header_end) = response.windows(4).position(|window| window == b"\r\n\r\n") else {
        return BrowserDevtoolsProbe::Invalid(
            "the fixed Browser listener returned a malformed HTTP response".to_owned(),
        );
    };
    let header = &response[..header_end];
    let body = &response[header_end + 4..];
    let Ok(header) = std::str::from_utf8(header) else {
        return BrowserDevtoolsProbe::Invalid(
            "the fixed Browser listener returned non-UTF-8 HTTP headers".to_owned(),
        );
    };
    let status = header
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1));
    if status != Some("200") {
        return BrowserDevtoolsProbe::Invalid(
            "the fixed Browser listener did not return HTTP 200 for json/version".to_owned(),
        );
    }

    if let Err(reason) = validate_browser_devtools_version(body, address) {
        return BrowserDevtoolsProbe::Invalid(reason);
    }
    BrowserDevtoolsProbe::Healthy(format!("http://{address}"))
}

fn browser_devtools_url() -> BrowserDevtoolsProbe {
    probe_browser_devtools(SocketAddr::from(([127, 0, 0, 1], BROWSER_DEVTOOLS_PORT)))
}

pub(crate) fn browser_devtools_endpoint() -> Result<String> {
    match browser_devtools_url() {
        BrowserDevtoolsProbe::Healthy(url) => Ok(url),
        BrowserDevtoolsProbe::Unavailable => {
            anyhow::bail!("BROWSER_CDP_UNHEALTHY: Developer Browser endpoint is unavailable")
        }
        BrowserDevtoolsProbe::Invalid(_) => {
            anyhow::bail!("BROWSER_CDP_UNHEALTHY: Developer Browser endpoint is invalid")
        }
    }
}

fn browser_startup_timeout_message(
    launcher_exited: bool,
    deadline_reached: bool,
) -> Option<String> {
    if !deadline_reached {
        return None;
    }
    if launcher_exited {
        return Some(
            "BROWSER_CDP_UNHEALTHY: Chrome launcher exited and the fixed loopback Browser CDP endpoint did not become healthy before the startup deadline".to_owned(),
        );
    }
    Some(
        "BROWSER_CDP_UNHEALTHY: the fixed loopback Browser CDP endpoint did not become healthy; another local process may own the Browser endpoint".to_owned(),
    )
}
fn launch_browser(config_dir: &Path, profile: &Path) -> Result<String> {
    fs::create_dir_all(profile).context("cannot create Developer Browser profile")?;
    let _lock = browser_startup_lock(profile)?;

    match browser_devtools_url() {
        BrowserDevtoolsProbe::Healthy(url) => {
            verify_browser_configuration(config_dir)?;
            return Ok(url);
        }
        BrowserDevtoolsProbe::Unavailable => {}
        BrowserDevtoolsProbe::Invalid(reason) => {
            anyhow::bail!(
                "BROWSER_CDP_COLLISION: the fixed Developer Browser endpoint is occupied but failed CDP validation: {reason}"
            );
        }
    }

    // Chrome may leave DevToolsActivePort behind from an older launch mode. It is only a
    // stale-artifact hint for this fixed-port architecture and is never Browser health authority.
    let active_port = profile.join(BROWSER_DEVTOOLS_ACTIVE_PORT);
    if active_port.exists() {
        let _ = fs::remove_file(&active_port);
    }

    let chrome = chrome_stable_path(config_dir)?;
    let settings = crate::execution_target::InstanceSettings::load(config_dir)?;
    let proxy = if settings.network.mode == crate::network::NetworkMode::Manual {
        Some(crate::network::browser_proxy_policy(config_dir)?)
    } else {
        None
    };
    let mut child = StdCommand::new(&chrome)
        .args(browser_chrome_arguments(profile, proxy.as_ref())?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("BROWSER_START_FAILED: cannot start canonical Google Chrome Stable")?;

    let deadline = Instant::now() + BROWSER_DEVTOOLS_START_TIMEOUT;
    let mut launcher_exited = false;
    loop {
        match browser_devtools_url() {
            BrowserDevtoolsProbe::Healthy(url) => return Ok(url),
            BrowserDevtoolsProbe::Unavailable => {}
            BrowserDevtoolsProbe::Invalid(reason) => {
                anyhow::bail!(
                    "BROWSER_CDP_COLLISION: the fixed Developer Browser endpoint is occupied but failed CDP validation: {reason}"
                );
            }
        }
        if !launcher_exited && child.try_wait()?.is_some() {
            // Chrome may hand the launch to an already-running process for this exact
            // persistent profile. Keep the startup lock and wait for the fixed CDP endpoint
            // instead of treating the short-lived launcher as Browser failure.
            launcher_exited = true;
        }
        if let Some(message) =
            browser_startup_timeout_message(launcher_exited, Instant::now() >= deadline)
        {
            anyhow::bail!("{message}");
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn browser_mcp_arguments(
    entry: &Path,
    browser_url: &str,
    repository: &Path,
    configured: &[String],
) -> Vec<String> {
    let mut resolved = vec![
        entry.to_string_lossy().into_owned(),
        format!("--browser-url={browser_url}"),
        format!("--workspace={}", repository.display()),
        "--no-usage-statistics".into(),
    ];
    resolved.extend_from_slice(configured);
    resolved
}

pub(crate) fn native_stdio(
    config_dir: &Path,
    repository: &Path,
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
        let config = ensure_native_lsp_config(config_dir, repository, &activation)?;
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
        let browser_url = launch_browser(config_dir, &profile)?;
        return Ok((
            node.to_string_lossy().into_owned(),
            browser_mcp_arguments(&entry, &browser_url, repository, args),
        ));
    }
    let mut resolved = vec![entry.to_string_lossy().into_owned()];
    resolved.extend_from_slice(args);
    Ok((node.to_string_lossy().into_owned(), resolved))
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
        "chrome-devtools" | "developer-workflow" | "efficient-continuous-delivery"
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
    fn d7_upgrade_target_uses_release_major_not_runner_slug() {
        let root = std::env::temp_dir().join(format!(
            "developer-d8-upgrade-target-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let install = |release: &str| {
            std::fs::write(
                root.join("install.json"),
                serde_json::to_vec(&serde_json::json!({
                    "slug": "arsha",
                    "lease_owner": "arsha",
                    "listen": "127.0.0.1:58724",
                    "release": release
                }))
                .unwrap(),
            )
            .unwrap();
        };

        install("8.0.5");
        assert!(d8_upgrade_target(&root).unwrap());
        install("7.0.0");
        assert!(!d8_upgrade_target(&root).unwrap());

        std::fs::remove_dir_all(root).unwrap();
    }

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
    fn packaged_git_runtime_supports_current_mingit_ucrt64_openssl_layout() {
        let root = std::env::temp_dir().join(format!(
            "developer-git-runtime-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let git = root.join("cmd").join("git.exe");
        let bin = root.join("ucrt64").join("bin");
        std::fs::create_dir_all(git.parent().unwrap()).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(&git, b"git").unwrap();
        std::fs::write(bin.join("libcrypto-3-x64.dll"), b"crypto").unwrap();
        std::fs::write(bin.join("libssl-3-x64.dll"), b"ssl").unwrap();

        assert_eq!(git_runtime_bin(&git).unwrap(), bin);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn native_lsp_config_uses_the_real_repository_root() {
        let root = std::env::temp_dir().join(format!(
            "developer-lsp-config-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let config = root.join("config");
        let repository = root.join("repository");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::create_dir_all(&repository).unwrap();
        let activation = crate::components::Activation {
            schema: 1,
            server: "lsp".into(),
            resources: BTreeMap::from([
                ("node".into(), r"C:\Developer\node.exe".into()),
                (
                    "pyright".into(),
                    r"C:\Developer\pyright\langserver.index.js".into(),
                ),
                (
                    "rust_analyzer".into(),
                    r"C:\Developer\rust-analyzer.exe".into(),
                ),
                (
                    "typescript_language_server".into(),
                    r"C:\Developer\typescript-language-server\lib\cli.mjs".into(),
                ),
                (
                    "typescript_tsserver".into(),
                    r"C:\Developer\typescript\lib\tsserver.js".into(),
                ),
            ]),
        };

        let path = ensure_native_lsp_config(&config, &repository, &activation).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        let encoded_root = serde_json::to_string(&native_windows_path(&repository)).unwrap();
        assert!(
            text.contains(&format!("roots = [{encoded_root}]")),
            "{text}"
        );
        assert!(!text.contains("roots = []"), "{text}");
        for expected in [
            "language_id = \"rust\"",
            "file_patterns = [\"**/*.rs\"]",
            "language_id = \"python\"",
            "file_patterns = [\"**/*.py\", \"**/*.pyi\"]",
            "language_id = \"typescript\"",
            "file_patterns = [\"**/*.ts\"]",
            "language_id = \"typescriptreact\"",
            "file_patterns = [\"**/*.tsx\"]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in {text}");
        }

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
            enabled_skills: vec!["chrome-devtools".into()],
            ..RuntimeConfig::default()
        };
        config.projects.insert(
            "already-registered".into(),
            crate::core::runtime_config::ProjectConfig {
                repository: existing_repo.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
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
        assert_eq!(config.enabled_skills, ["chrome-devtools"]);
        assert!(!config.projects.contains_key("p3b-v7"));
        assert_eq!(
            std::fs::read(source.join("runtime.json")).unwrap(),
            source_bytes
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn browser_chrome_path_prefers_startup_resource_authority() {
        let root = std::env::temp_dir().join(format!(
            "developer-browser-chrome-resource-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let chrome = root.join("managed-chrome.exe");
        std::fs::write(&chrome, b"fixture").unwrap();
        let startup = serde_json::json!({
            "schema": 1,
            "release": crate::contract::RELEASE_VERSION,
            "resources": {
                "browser.chrome": {
                    "management": "system",
                    "kind": "file",
                    "path": chrome.to_string_lossy()
                }
            }
        });
        std::fs::write(
            root.join("startup.json"),
            serde_json::to_vec_pretty(&startup).unwrap(),
        )
        .unwrap();

        assert_eq!(chrome_stable_path(&root).unwrap(), chrome);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn serve_browser_probe_response(
        body: impl FnOnce(SocketAddr) -> String,
    ) -> (SocketAddr, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let body = body(address);
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut request).unwrap();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            std::io::Write::write_all(&mut stream, response.as_bytes()).unwrap();
            std::io::Write::flush(&mut stream).unwrap();
        });
        (address, handle)
    }

    #[test]
    fn browser_accepts_complete_keep_alive_cdp_response_without_waiting_for_eof() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let body = serde_json::json!({
            "Browser": "Chrome/157.0.0.0",
            "Protocol-Version": "1.3",
            "webSocketDebuggerUrl": format!(
                "ws://127.0.0.1:{}/devtools/browser/keep-alive",
                address.port()
            )
        })
        .to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut request).unwrap();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{}",
                body.len(),
                body
            );
            std::io::Write::write_all(&mut stream, response.as_bytes()).unwrap();
            std::io::Write::flush(&mut stream).unwrap();
            std::thread::sleep(Duration::from_millis(750));
        });

        let probe = probe_browser_devtools(address);
        server.join().unwrap();
        assert_eq!(
            probe,
            BrowserDevtoolsProbe::Healthy(format!("http://{address}"))
        );
    }

    #[test]
    fn browser_accepts_healthy_fixed_cdp_without_devtools_active_port() {
        let (address, server) = serve_browser_probe_response(|address| {
            serde_json::json!({
                "Browser": "Chrome/157.0.0.0",
                "Protocol-Version": "1.3",
                "webSocketDebuggerUrl": format!(
                    "ws://127.0.0.1:{}/devtools/browser/fixture",
                    address.port()
                )
            })
            .to_string()
        });
        let probe = probe_browser_devtools(address);
        server.join().unwrap();
        assert_eq!(
            probe,
            BrowserDevtoolsProbe::Healthy(format!("http://{address}"))
        );
    }

    #[test]
    fn browser_rejects_invalid_non_cdp_listener() {
        let (address, server) = serve_browser_probe_response(|_| "this is not CDP JSON".to_owned());
        let probe = probe_browser_devtools(address);
        server.join().unwrap();
        assert!(
            matches!(probe, BrowserDevtoolsProbe::Invalid(reason) if reason.contains("invalid JSON"))
        );
    }

    #[test]
    fn browser_rejects_wrong_websocket_host_or_port() {
        let (wrong_host_address, wrong_host_server) = serve_browser_probe_response(|address| {
            serde_json::json!({
                "Browser": "Chrome/157.0.0.0",
                "webSocketDebuggerUrl": format!(
                    "ws://localhost:{}/devtools/browser/fixture",
                    address.port()
                )
            })
            .to_string()
        });
        let wrong_host = probe_browser_devtools(wrong_host_address);
        wrong_host_server.join().unwrap();
        assert!(matches!(
            wrong_host,
            BrowserDevtoolsProbe::Invalid(reason)
                if reason.contains("does not match the fixed loopback Browser endpoint")
        ));

        let (wrong_port_address, wrong_port_server) = serve_browser_probe_response(|address| {
            serde_json::json!({
                "Browser": "Chrome/157.0.0.0",
                "webSocketDebuggerUrl": format!(
                    "ws://127.0.0.1:{}/devtools/browser/fixture",
                    if address.port() == u16::MAX {
                        address.port() - 1
                    } else {
                        address.port() + 1
                    }
                )
            })
            .to_string()
        });
        let wrong_port = probe_browser_devtools(wrong_port_address);
        wrong_port_server.join().unwrap();
        assert!(matches!(
            wrong_port,
            BrowserDevtoolsProbe::Invalid(reason)
                if reason.contains("does not match the fixed loopback Browser endpoint")
        ));
    }

    #[test]
    fn browser_launcher_exit_waits_for_fixed_endpoint_until_deadline() {
        assert!(
            browser_startup_timeout_message(true, false).is_none(),
            "Chrome handoff/launcher exit must not fail before the endpoint deadline"
        );
        let exited = browser_startup_timeout_message(true, true).unwrap();
        assert!(exited.contains("Chrome launcher exited"));
        let running = browser_startup_timeout_message(false, true).unwrap();
        assert!(running.contains("another local process may own the Browser endpoint"));
        assert!(!exited.contains("32990"));
        assert!(!running.contains("32990"));
    }
    #[test]
    fn browser_uses_selected_profile_and_configured_proxy_without_exposing_credentials() {
        let profile = std::env::temp_dir().join(format!(
            "developer-browser-profile-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&profile).unwrap();
        fs::write(
            profile.join("Local State"),
            br#"{"profile":{"last_used":"Profile 2"}}"#,
        )
        .unwrap();
        let proxy = crate::network::BrowserProxyPolicy {
            server: "http://127.0.0.1:10809".into(),
            bypass: "localhost,127.0.0.1,::1".into(),
            username: Some("private-user".into()),
            password: Some("private-password".into()),
        };
        let arguments = browser_chrome_arguments(&profile, Some(&proxy)).unwrap();
        assert!(
            arguments
                .iter()
                .any(|arg| arg == "--profile-directory=Profile 2")
        );
        assert!(
            arguments
                .iter()
                .any(|arg| arg == "--proxy-server=http://127.0.0.1:10809")
        );
        assert!(!arguments.iter().any(|arg| arg == "--no-proxy-server"));
        assert!(!arguments.join(" ").contains("private-"));
        fs::write(
            profile.join("Local State"),
            br#"{"profile":{"last_used":"../other-profile"}}"#,
        )
        .unwrap();
        assert!(browser_chrome_arguments(&profile, Some(&proxy)).is_err());
        fs::remove_dir_all(profile).unwrap();
    }

    #[test]
    fn browser_uses_persistent_profile_with_loopback_devtools_endpoint() {
        let profile = Path::new(r"C:\Developer\browser\chrome-profile");
        let chrome_args = browser_chrome_arguments(profile, None).unwrap();
        assert!(
            chrome_args
                .iter()
                .any(|arg| arg == &format!("--user-data-dir={}", profile.display()))
        );
        assert!(
            chrome_args
                .iter()
                .any(|arg| arg == "--remote-debugging-port=32990")
        );
        assert!(
            chrome_args
                .iter()
                .any(|arg| arg == "--remote-debugging-address=127.0.0.1")
        );
        assert!(
            chrome_args.iter().any(|arg| arg == "--no-proxy-server"),
            "Developer Browser must be DIRECT-by-default even when Windows has a user proxy"
        );
        for forbidden in ["--enable-automation", "--disable-sync"] {
            assert!(
                chrome_args.iter().all(|arg| !arg.starts_with(forbidden)),
                "Developer Browser must keep normal Google Chrome sign-in behavior: {forbidden}"
            );
        }

        let args = browser_mcp_arguments(
            Path::new(r"C:\component\chrome-devtools-mcp.js"),
            "http://127.0.0.1:54321",
            Path::new(r"D:\Developer\Repositories\fixture"),
            &[],
        );
        assert!(
            args.iter()
                .any(|arg| arg == "--browser-url=http://127.0.0.1:54321")
        );
        assert!(args.iter().any(|arg| arg == "--no-usage-statistics"));
        assert!(
            args.iter()
                .any(|arg| arg == r"--workspace=D:\Developer\Repositories\fixture")
        );
        for forbidden in ["--autoConnect", "--userDataDir", "--executablePath"] {
            assert!(
                args.iter().all(|arg| !arg.starts_with(forbidden)),
                "chrome-devtools-mcp must attach to Developer's explicit loopback endpoint: {forbidden}"
            );
        }
    }
}
