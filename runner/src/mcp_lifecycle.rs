//! Owner-managed MCP server lifecycle over the existing runtime.json authority.
//!
//! This module never creates a second capability registry. Definitions are Runner-scoped in
//! runtime.json, enablement is Runner-global, contextual instances retain captured definitions,
//! live leases remain immutable, and live testing is an observation rather than persisted health.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use semver::Version;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use crate::core::runtime_config::{
    RuntimeConfig, ServerConfig, ServerExecutionBinding, ServerLifecycle, ServerProvisioning,
    validate_name,
};

const ACTIONS: &[&str] = &[
    "add-mcp",
    "install-mcp",
    "edit-mcp",
    "test-mcp",
    "enable-mcp",
    "disable-mcp",
    "remove-mcp",
    "repair-mcp",
    "reinstall-mcp",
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

fn third_party_mcp_root(config_dir: &Path) -> PathBuf {
    config_dir.join("third-party").join("mcp")
}

fn provisioned_dir(config_dir: &Path, name: &str) -> PathBuf {
    third_party_mcp_root(config_dir).join(name)
}

fn validate_npm_package(package: &str) -> Result<()> {
    if package.is_empty()
        || package.trim() != package
        || package.chars().any(char::is_control)
        || package.bytes().any(|byte| byte == 92)
        || package.contains("..")
    {
        bail!("package must be an exact npm package name without traversal or control characters");
    }
    let valid_segment = |value: &str| {
        !value.is_empty()
            && value.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'-' | b'_' | b'.')
            })
    };
    if let Some(rest) = package.strip_prefix('@') {
        let (scope, name) = rest
            .split_once('/')
            .context("scoped npm package must be @scope/name")?;
        if name.contains('/') || !valid_segment(scope) || !valid_segment(name) {
            bail!("scoped npm package must be @scope/name using lowercase npm-safe characters");
        }
    } else if package.contains('/') || !valid_segment(package) {
        bail!("npm package must use lowercase npm-safe characters");
    }
    Ok(())
}

fn validate_entry(entry: &str) -> Result<()> {
    let path = Path::new(entry);
    if entry.is_empty()
        || entry.trim() != entry
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        bail!("entry must be a non-empty relative file path without traversal");
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let digest = Sha256::digest(bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn node_runtime(config_dir: &Path) -> Result<PathBuf> {
    crate::resource_resolver::Resolver::new(config_dir)
        .component("component.node-runtime.node", "node-runtime", None, "node")
        .map(|resource| resource.path)
        .context("the signed Developer Node runtime is not installed")
}

fn npm_cli(node: &Path) -> Result<PathBuf> {
    let root = node.parent().context("Node runtime path has no parent")?;
    let cli = root
        .join("node_modules")
        .join("npm")
        .join("bin")
        .join("npm-cli.js");
    if !cli.is_file() {
        bail!("the signed Developer Node runtime does not contain npm-cli.js");
    }
    Ok(cli)
}

fn npm_package_dir(root: &Path, package: &str) -> PathBuf {
    package
        .split('/')
        .fold(root.join("node_modules"), |path, segment| {
            path.join(segment)
        })
}

fn process_failure(label: &str, output: &std::process::Output) -> anyhow::Error {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let tail = |value: &str| {
        let mut chars = value.chars().rev().take(4000).collect::<Vec<_>>();
        chars.reverse();
        chars.into_iter().collect::<String>()
    };
    anyhow::anyhow!(
        "{label} failed with status {}: stdout={} stderr={}",
        output.status,
        tail(&stdout),
        tail(&stderr)
    )
}

pub fn inventory(config_dir: &Path) -> Result<Vec<Value>> {
    let config = RuntimeConfig::load(config_dir)?;
    Ok(config
        .servers
        .iter()
        .map(|(name, server)| safe_inventory(name, Some(server)))
        .collect())
}

pub async fn install_npm(
    config_dir: &Path,
    operation: &Map<String, Value>,
    cancellation: &CancellationToken,
) -> Result<OperationResult> {
    let name = required_string(operation, "name")?;
    validate_name("server", &name)?;
    let package = required_string(operation, "package")?;
    validate_npm_package(&package)?;
    let version = required_string(operation, "version")?;
    let parsed = Version::parse(&version).context("version must be an exact semantic version")?;
    if parsed.to_string() != version {
        bail!("version must use one exact canonical semantic version, not a range or tag");
    }
    let entry = required_string(operation, "entry")?;
    validate_entry(&entry)?;
    let install_scripts = match operation.get("install_scripts") {
        None => false,
        Some(value) => value
            .as_bool()
            .context("install_scripts must be a boolean")?,
    };
    if let Some(binding) = optional_string(operation, "binding")?
        && binding != "host"
    {
        bail!("npm-provisioned MCPs currently require explicit host binding");
    }

    let config = RuntimeConfig::load(config_dir)?;
    if config.servers.contains_key(&name) {
        bail!("MCP server {name:?} already exists");
    }

    let root = third_party_mcp_root(config_dir);
    let final_dir = provisioned_dir(config_dir, &name);
    if final_dir.exists() {
        bail!(
            "third-party MCP artifact {} already exists without a matching registry entry",
            final_dir.display()
        );
    }
    std::fs::create_dir_all(&root).with_context(|| format!("cannot create {}", root.display()))?;
    let staging = root.join(format!(".install-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&staging)
        .with_context(|| format!("cannot create {}", staging.display()))?;

    let install_result: Result<(ServerProvisioning, ServerConfig)> = async {
        let package_json = json!({
            "name": "developer-third-party-mcp",
            "version": "0.0.0",
            "private": true
        });
        std::fs::write(
            staging.join("package.json"),
            serde_json::to_vec_pretty(&package_json)?,
        )?;

        let node = node_runtime(config_dir)?;
        let npm = npm_cli(&node)?;
        let mut command = Command::new(&node);
        command
            .arg(&npm)
            .arg("install")
            .arg(format!("{package}@{version}"))
            .arg("--save-exact")
            .arg("--package-lock=true")
            .arg("--omit=dev")
            .arg("--no-audit")
            .arg("--no-fund")
            .current_dir(&staging)
            .kill_on_drop(true);
        if !install_scripts {
            command.arg("--ignore-scripts");
        }
        let output = tokio::select! {
            _ = cancellation.cancelled() => bail!("third-party MCP installation was cancelled"),
            result = command.output() => result.context("cannot start npm installer")?,
        };
        if !output.status.success() {
            return Err(process_failure("npm install", &output));
        }

        let lock_path = staging.join("package-lock.json");
        let lock: Value = serde_json::from_slice(
            &std::fs::read(&lock_path).context("npm did not produce package-lock.json")?,
        )
        .context("npm package-lock.json is invalid")?;
        let package_key = format!("node_modules/{package}");
        let receipt = lock
            .pointer(&format!(
                "/packages/{}",
                package_key.replace('~', "~0").replace('/', "~1")
            ))
            .with_context(|| format!("package-lock.json is missing {package_key}"))?;
        if receipt.get("version").and_then(Value::as_str) != Some(version.as_str()) {
            bail!("npm resolved a version different from the requested exact version");
        }
        let integrity = receipt
            .get("integrity")
            .and_then(Value::as_str)
            .context("npm lock receipt is missing integrity")?
            .to_string();

        let staged_package = npm_package_dir(&staging, &package);
        let staged_entry = staged_package.join(&entry);
        if !staged_entry.is_file() {
            bail!(
                "requested MCP entry {} is not a file in the installed package",
                entry
            );
        }

        let lockfile_sha256 = sha256_file(&lock_path)?;
        let final_entry = npm_package_dir(&final_dir, &package).join(&entry);
        let mut args = vec![final_entry.to_string_lossy().into_owned()];
        args.extend(string_list(operation, "args")?.unwrap_or_default());
        let mut definition = Map::new();
        definition.insert("transport".into(), json!("stdio"));
        definition.insert("binding".into(), json!("host"));
        definition.insert("command".into(), json!(node.to_string_lossy().into_owned()));
        definition.insert("args".into(), json!(args));
        if let Some(value) = operation.get("env") {
            definition.insert("env".into(), value.clone());
        }
        if let Some(value) = operation.get("env_credentials") {
            definition.insert("env_credentials".into(), value.clone());
        }
        if let Some(value) = operation.get("tools") {
            definition.insert("tools".into(), value.clone());
        }
        let server = owner_definition(&definition)?;
        Ok((
            ServerProvisioning {
                source: "npm".into(),
                package,
                version,
                integrity,
                entry,
                lockfile_sha256,
                install_scripts,
            },
            server,
        ))
    }
    .await;

    let (provisioning, mut server) = match install_result {
        Ok(value) => value,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(error);
        }
    };

    std::fs::rename(&staging, &final_dir).with_context(|| {
        format!(
            "cannot activate third-party MCP artifact {}",
            final_dir.display()
        )
    })?;
    server.provisioning = Some(provisioning);
    let mut config = RuntimeConfig::load(config_dir)?;
    if config.servers.contains_key(&name) {
        let _ = std::fs::remove_dir_all(&final_dir);
        bail!("MCP server {name:?} was created concurrently");
    }
    config.servers.insert(name.clone(), server);
    if let Err(error) = config.save(config_dir) {
        let _ = std::fs::remove_dir_all(&final_dir);
        return Err(error);
    }
    Ok(OperationResult {
        changed: true,
        test: None,
    })
}

async fn reinstall_npm_artifact(
    config_dir: &Path,
    name: &str,
    server: &ServerConfig,
    cancellation: &CancellationToken,
) -> Result<()> {
    let receipt = server
        .provisioning
        .as_ref()
        .context("MCP has no managed provisioning receipt")?;
    if receipt.source != "npm" {
        bail!(
            "unsupported managed MCP provisioning source {:?}",
            receipt.source
        );
    }

    let root = third_party_mcp_root(config_dir);
    let final_dir = provisioned_dir(config_dir, name);
    let staging = root.join(format!(".repair-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&staging)
        .with_context(|| format!("cannot create {}", staging.display()))?;

    let provision_result: Result<()> = async {
        std::fs::write(
            staging.join("package.json"),
            serde_json::to_vec_pretty(&json!({
                "name":"developer-third-party-mcp",
                "version":"0.0.0",
                "private":true
            }))?,
        )?;

        let node = node_runtime(config_dir)?;
        let npm = npm_cli(&node)?;
        let mut command = Command::new(&node);
        command
            .arg(&npm)
            .arg("install")
            .arg(format!("{}@{}", receipt.package, receipt.version))
            .arg("--save-exact")
            .arg("--package-lock=true")
            .arg("--omit=dev")
            .arg("--no-audit")
            .arg("--no-fund")
            .current_dir(&staging)
            .kill_on_drop(true);
        if !receipt.install_scripts {
            command.arg("--ignore-scripts");
        }
        let output = tokio::select! {
            _ = cancellation.cancelled() => bail!("third-party MCP repair was cancelled"),
            result = command.output() => result.context("cannot start npm installer")?,
        };
        if !output.status.success() {
            return Err(process_failure("npm install", &output));
        }

        let lock_path = staging.join("package-lock.json");
        let lock: Value = serde_json::from_slice(
            &std::fs::read(&lock_path).context("npm did not produce package-lock.json")?,
        )
        .context("npm package-lock.json is invalid")?;
        let package_key = format!("node_modules/{}", receipt.package);
        let installed = lock
            .pointer(&format!(
                "/packages/{}",
                package_key.replace('~', "~0").replace('/', "~1")
            ))
            .with_context(|| format!("package-lock.json is missing {package_key}"))?;
        if installed.get("version").and_then(Value::as_str) != Some(receipt.version.as_str()) {
            bail!("npm repair resolved a different package version");
        }
        if installed.get("integrity").and_then(Value::as_str) != Some(receipt.integrity.as_str()) {
            bail!("npm repair resolved package integrity different from the recorded receipt");
        }
        let entry = npm_package_dir(&staging, &receipt.package).join(&receipt.entry);
        if !entry.is_file() {
            bail!("npm repair package is missing the recorded MCP entry");
        }
        let lockfile_sha256 = sha256_file(&lock_path)?;
        if lockfile_sha256 != receipt.lockfile_sha256 {
            bail!("npm repair lockfile differs from the recorded immutable receipt");
        }
        Ok(())
    }
    .await;

    if let Err(error) = provision_result {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }

    let backup = root.join(format!(".previous-{name}-{}", uuid::Uuid::new_v4()));
    let had_previous = final_dir.exists();
    if had_previous {
        std::fs::rename(&final_dir, &backup).with_context(|| {
            format!(
                "cannot deactivate existing MCP artifact {}",
                final_dir.display()
            )
        })?;
    }
    if let Err(error) = std::fs::rename(&staging, &final_dir) {
        if had_previous {
            let _ = std::fs::rename(&backup, &final_dir);
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error).with_context(|| {
            format!(
                "cannot activate repaired MCP artifact {}",
                final_dir.display()
            )
        });
    }
    if had_previous {
        std::fs::remove_dir_all(&backup).with_context(|| {
            format!(
                "repaired MCP activated but previous artifact cleanup failed at {}",
                backup.display()
            )
        })?;
    }
    Ok(())
}

pub async fn repair_or_reinstall(
    config_dir: &Path,
    name: &str,
    force_reinstall: bool,
    active_providers: &BTreeSet<String>,
    cancellation: &CancellationToken,
) -> Result<OperationResult> {
    validate_name("server", name)?;
    let config = RuntimeConfig::load(config_dir)?;
    let server = config
        .servers
        .get(name)
        .with_context(|| format!("MCP server {name:?} is unavailable"))?
        .clone();

    match server.lifecycle {
        ServerLifecycle::Release => {
            let component_id = crate::components::provider_component_id(config_dir, name)?
                .with_context(|| {
                    format!("release MCP {name:?} has no owning component in the signed catalog")
                })?;
            crate::components::mutate(
                config_dir,
                crate::components::MutationRequest {
                    action: "repair".into(),
                    id: Some(component_id),
                },
                active_providers,
                None,
            )
            .await?;
            #[cfg(windows)]
            crate::windows_release::reconcile(config_dir)?;
            Ok(OperationResult {
                changed: true,
                test: None,
            })
        }
        ServerLifecycle::Owner => {
            if server.provisioning.is_some() {
                reinstall_npm_artifact(config_dir, name, &server, cancellation).await?;
                Ok(OperationResult {
                    changed: true,
                    test: None,
                })
            } else if force_reinstall {
                bail!(
                    "manual owner-managed MCPs have no managed package to reinstall; edit or repair the definition instead"
                )
            } else {
                Ok(OperationResult {
                    changed: false,
                    test: Some(json!({
                        "state":"valid",
                        "message":"Definition is structurally valid. Use Test with a repository context for live initialization."
                    })),
                })
            }
        }
    }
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
        provisioning: None,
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
    if existing.provisioning.is_some() {
        for immutable in ["transport", "command", "url"] {
            if operation.contains_key(immutable) {
                bail!(
                    "provisioned MCP launch identity is immutable; reinstall it to change {immutable}"
                );
            }
        }
        if let Some(binding) = requested_binding(operation)?
            && binding != ServerExecutionBinding::Host
        {
            bail!("npm-provisioned MCPs require host execution binding");
        }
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
        if existing.provisioning.is_some() {
            let launcher_entry = existing
                .args
                .first()
                .cloned()
                .context("provisioned MCP is missing its managed entry argument")?;
            next.args = std::iter::once(launcher_entry).chain(args).collect();
        } else {
            next.args = args;
        }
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
                "command":null,
                "url":null,
                "args":[],
                "env":[],
                "env_credentials":[],
                "http_headers":[],
                "http_header_credentials":[],
                "tools":null
            },
            "provisioning":null
        });
    };

    let lifecycle = match config.lifecycle {
        ServerLifecycle::Release => "release",
        ServerLifecycle::Owner => "owner",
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
        allowed.extend(["edit", "repair", "remove"]);
        if config.provisioning.is_some() {
            allowed.push("reinstall");
        } else {
            blocked.push(json!({
                "action":"reinstall",
                "reason":"This owner-managed MCP has no managed provisioning receipt. Repair validates/tests it; reinstall requires a managed package source."
            }));
        }
    } else if config.lifecycle == ServerLifecycle::Release {
        allowed.extend(["edit", "repair", "reinstall"]);
        blocked.push(json!({
            "action":"remove",
            "reason":"This MCP belongs to a non-removable Developer component. Disable it or repair/reinstall the owning component."
        }));
    } else {
        let reason = "This legacy unmanaged MCP must be converted to an owner-managed definition by the 8.0.4 schema migration.";
        blocked.push(json!({"action":"edit","reason":reason}));
        blocked.push(json!({"action":"repair","reason":reason}));
        blocked.push(json!({"action":"reinstall","reason":reason}));
        blocked.push(json!({"action":"remove","reason":reason}));
    }

    let environment = config
        .env
        .iter()
        .map(|(name, value)| json!({"name":name,"value":value}))
        .collect::<Vec<_>>();
    let environment_credential_refs = config
        .env_credentials
        .iter()
        .map(|(name, credential)| json!({"name":name,"credential":credential}))
        .collect::<Vec<_>>();
    let http_headers = config
        .http_headers
        .iter()
        .map(|(name, value)| json!({"name":name,"value":value}))
        .collect::<Vec<_>>();
    let http_header_credential_refs = config
        .http_header_credentials
        .iter()
        .map(|(name, credential)| json!({"name":name,"credential":credential}))
        .collect::<Vec<_>>();
    let provisioning = config.provisioning.as_ref().map(|value| {
        json!({
            "source": value.source,
            "package": value.package,
            "version": value.version,
            "integrity": value.integrity,
            "entry": value.entry,
            "lockfile_sha256": value.lockfile_sha256,
            "install_scripts": value.install_scripts
        })
    });
    let arguments = if config.provisioning.is_some() {
        config.args.iter().skip(1).cloned().collect::<Vec<_>>()
    } else {
        config.args.clone()
    };

    json!({
        "lifecycle_class":lifecycle,
        "transport":transport,
        "execution_binding":execution_binding,
        "binding_explicit":binding_explicit,
        "enabled":config.enabled,
        "allowed_actions":allowed,
        "blocked_actions":blocked,
        "provisioning":provisioning,
        "configuration":{
            "command":config.command,
            "url":safe_remote_url(config.url.as_deref()),
            "args":arguments,
            "env":environment,
            "env_credentials":environment_credential_refs,
            "http_headers":http_headers,
            "http_header_credentials":http_header_credential_refs,
            "tools":config.tools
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
            let tested =
                crate::core::test_mcp_server(config_dir, &repository, &execution, &name, &server)
                    .await?;
            let binding = safe_inventory(&name, Some(&server))["execution_binding"].clone();
            Ok(OperationResult {
                changed: false,
                test: Some(json!({
                    "state":"ready",
                    "tool_count":tested.tools.len(),
                    "tools":tested.tools,
                    "execution_binding":binding,
                    "repository_execution_target":repository_execution_target,
                    "startup_timing_ms":{
                        "prepare":tested.startup_timing.prepare_ms,
                        "transport":tested.startup_timing.transport_ms,
                        "initialize":tested.startup_timing.initialize_ms,
                        "tools_list":tested.startup_timing.tools_list_ms,
                        "total":tested.startup_timing.total_ms
                    }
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
                .with_context(|| format!("MCP server {name:?} is unavailable"))?
                .clone();
            if server.lifecycle != ServerLifecycle::Owner {
                bail!("only owner-managed MCP definitions can be removed");
            }
            let managed_artifact = server
                .provisioning
                .as_ref()
                .map(|_| provisioned_dir(config_dir, &name));
            let tombstone = managed_artifact.as_ref().and_then(|artifact| {
                if !artifact.exists() {
                    return None;
                }
                Some(
                    third_party_mcp_root(config_dir)
                        .join(format!(".remove-{name}-{}", uuid::Uuid::new_v4())),
                )
            });
            if let (Some(artifact), Some(tombstone)) = (&managed_artifact, &tombstone) {
                std::fs::rename(artifact, tombstone).with_context(|| {
                    format!(
                        "cannot deactivate third-party MCP artifact {}",
                        artifact.display()
                    )
                })?;
            }
            config.servers.remove(&name);
            if let Err(error) = config.save(config_dir) {
                if let (Some(artifact), Some(tombstone)) = (&managed_artifact, &tombstone) {
                    let _ = std::fs::rename(tombstone, artifact);
                }
                return Err(error);
            }
            if let Some(tombstone) = tombstone {
                std::fs::remove_dir_all(&tombstone).with_context(|| {
                    format!(
                        "MCP registry was removed but artifact cleanup failed at {}",
                        tombstone.display()
                    )
                })?;
            }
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

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn owner_remote_inventory_strips_query_and_fragment() {
        let server: ServerConfig = serde_json::from_value(json!({
            "lifecycle":"owner",
            "execution_binding":"remote",
            "url":"https://example.test/mcp?token=old#fragment"
        }))
        .unwrap();
        let inventory = safe_inventory("remote", Some(&server));
        let url = inventory["configuration"]["url"].as_str().unwrap();
        assert_eq!(url, "https://example.test/mcp");
        assert!(!url.contains("token=old"));
        assert!(!url.contains("fragment"));
    }

    #[test]
    fn safe_inventory_exposes_non_secret_literals_and_only_credential_references() {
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
        assert!(encoded.contains("literal-value"));
        assert!(encoded.contains("X-Mode"));
        assert!(encoded.contains("vault-ref"));
        assert!(!encoded.contains("Authorization: vault-ref"));
    }
}
