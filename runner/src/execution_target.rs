//! Immutable repository execution-target projection for Windows/WSL.
//!
//! Host registration, credentials, durable job state and Cloudflare stay owned by the native
//! Runner. Only repository-bound execution crosses into WSL, and only after a target is resolved
//! when the immutable lease runtime is built.

use std::collections::BTreeMap;
#[cfg(any(windows, test))]
use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use tokio::process::Command as TokioCommand;

pub const INSTANCE_SETTINGS_FILE: &str = "instance-settings.json";

fn validate_repository_root_text(raw: &str) -> Result<()> {
    if raw.trim() != raw || raw.chars().any(char::is_control) {
        bail!("repository root must not contain surrounding whitespace or control characters");
    }
    if raw.is_empty() {
        bail!("repository root must be non-empty");
    }
    Ok(())
}

pub fn validate_windows_repository_root(raw: &str) -> Result<()> {
    validate_repository_root_text(raw)?;
    let bytes = raw.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || !matches!(bytes[2], b'\\' | b'/')
    {
        bail!(
            "repository root must be an absolute local Windows drive path such as C:\\DeveloperRepositories"
        );
    }
    if raw.starts_with("\\\\") || raw.starts_with("//") {
        bail!("repository root must be a local Windows drive path, not UNC");
    }
    if raw[3..]
        .split(['\\', '/'])
        .any(|segment| segment == "." || segment == "..")
    {
        bail!("repository root must not contain dot or parent traversal components");
    }
    Ok(())
}

pub fn validate_host_repository_root(raw: &str) -> Result<()> {
    validate_repository_root_text(raw)?;
    #[cfg(windows)]
    {
        validate_windows_repository_root(raw)
    }
    #[cfg(not(windows))]
    {
        let path = Path::new(raw);
        if !path.is_absolute() {
            bail!("repository root must be an absolute host-native path");
        }
        if path.components().any(|component| {
            matches!(
                component,
                std::path::Component::CurDir | std::path::Component::ParentDir
            )
        }) {
            bail!("repository root must not contain dot or parent traversal components");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExecutionTargetConfig {
    #[serde(alias = "windows")]
    Native,
    Wsl {
        distribution: String,
    },
}

impl ExecutionTargetConfig {
    pub fn validate(&self) -> Result<()> {
        if let Self::Wsl { distribution } = self
            && (distribution.is_empty()
                || distribution.trim() != distribution
                || distribution.chars().any(char::is_control))
        {
            bail!(
                "WSL distribution name must be a non-empty exact name without control characters"
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstanceSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_execution_target: Option<ExecutionTargetConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository_root: Option<String>,
    #[serde(default)]
    pub network: crate::network::NetworkSettings,
}

impl InstanceSettings {
    pub fn load(config_dir: &Path) -> Result<Self> {
        let path = config_dir.join(INSTANCE_SETTINGS_FILE);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", path.display()));
            }
        };
        let settings: Self = serde_json::from_slice(&bytes)
            .with_context(|| format!("{} is invalid", path.display()))?;
        if let Some(target) = &settings.default_execution_target {
            target.validate()?;
        }
        if let Some(root) = &settings.repository_root {
            validate_host_repository_root(root)?;
        }
        settings.network.validate()?;
        Ok(settings)
    }

    pub fn save(&self, config_dir: &Path) -> Result<()> {
        if let Some(target) = &self.default_execution_target {
            target.validate()?;
        }
        if let Some(root) = &self.repository_root {
            validate_host_repository_root(root)?;
        }
        self.network.validate()?;
        fs::create_dir_all(config_dir)?;
        let path = config_dir.join(INSTANCE_SETTINGS_FILE);
        let temporary = config_dir.join(format!(".instance-settings-{}.tmp", uuid::Uuid::new_v4()));
        let bytes =
            serde_json::to_vec_pretty(self).context("cannot encode instance-settings.json")?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options
            .open(&temporary)
            .context("cannot create instance-settings.json temporary file")?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        crate::platform::replace_file(&temporary, &path)
            .with_context(|| format!("cannot replace {}", path.display()))?;
        Ok(())
    }
}

pub fn effective_config(
    settings: &InstanceSettings,
    project_override: Option<&ExecutionTargetConfig>,
) -> ExecutionTargetConfig {
    project_override
        .cloned()
        .or_else(|| settings.default_execution_target.clone())
        .unwrap_or(ExecutionTargetConfig::Native)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageWarning {
    WslToolsOnWindowsFilesystem,
    WindowsToolsOnWslFilesystem,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExecutionTarget {
    /// Native host semantics: Unix shell on Unix; PowerShell/Win32 on Windows.
    #[default]
    Native,
    Wsl {
        distribution: String,
        repository: String,
    },
}

impl ExecutionTarget {
    pub fn display_name(&self) -> String {
        match self {
            Self::Native => {
                if cfg!(windows) {
                    "Windows".to_string()
                } else {
                    "Native host".to_string()
                }
            }
            Self::Wsl { distribution, .. } => format!("WSL 2 · {distribution}"),
        }
    }

    pub fn repository_path(&self, host_repository: &Path) -> String {
        match self {
            Self::Native => host_repository.to_string_lossy().into_owned(),
            Self::Wsl { repository, .. } => repository.clone(),
        }
    }

    pub async fn spawn_captured_shell(
        &self,
        script: &str,
        host_repository: &Path,
    ) -> Result<crate::platform::ShellChild> {
        match self {
            Self::Native => crate::platform::spawn_captured_shell(script, host_repository).await,
            Self::Wsl {
                distribution,
                repository,
            } => spawn_wsl_shell(script, host_repository, distribution, repository, true).await,
        }
    }

    pub async fn spawn_captured_shell_with_environment(
        &self,
        script: &str,
        host_repository: &Path,
        environment: &std::collections::BTreeMap<String, String>,
    ) -> Result<crate::platform::ShellChild> {
        match self {
            Self::Native => {
                crate::platform::spawn_captured_shell_with_environment(
                    script,
                    host_repository,
                    environment,
                )
                .await
            }
            Self::Wsl {
                distribution,
                repository,
            } => spawn_wsl_shell(script, host_repository, distribution, repository, true).await,
        }
    }

    pub async fn spawn_inherited_shell(
        &self,
        script: &str,
        host_repository: &Path,
    ) -> Result<crate::platform::ShellChild> {
        match self {
            Self::Native => crate::platform::spawn_inherited_shell(script, host_repository).await,
            Self::Wsl {
                distribution,
                repository,
            } => spawn_wsl_shell(script, host_repository, distribution, repository, false).await,
        }
    }

    pub fn local_stdio_command(
        &self,
        command_name: &str,
        args: &[String],
        host_repository: &Path,
        environment: &BTreeMap<String, String>,
    ) -> Result<TokioCommand> {
        match self {
            Self::Native => {
                #[cfg(windows)]
                if is_wsl_unc(host_repository) {
                    let argv = std::iter::once(command_name.to_string())
                        .chain(args.iter().cloned())
                        .collect::<Vec<_>>();
                    let argv = serde_json::to_string(&argv)
                        .context("cannot encode Windows repository command arguments")?;
                    let script = concat!(
                        "$ErrorActionPreference='Stop'; ",
                        "Set-Location -LiteralPath $env:DEVELOPER_REPOSITORY_CWD; ",
                        "$a=ConvertFrom-Json -InputObject $env:DEVELOPER_REPOSITORY_ARGV; ",
                        "$c=[string]$a[0]; $r=@(); ",
                        "if($a.Count -gt 1){$r=@($a[1..($a.Count-1)])}; ",
                        "& $c @r; exit $LASTEXITCODE"
                    );
                    let mut command = TokioCommand::new("powershell.exe");
                    command.args([
                        "-NoLogo",
                        "-NoProfile",
                        "-NonInteractive",
                        "-Command",
                        script,
                    ]);
                    command.env("DEVELOPER_REPOSITORY_CWD", host_repository);
                    command.env("DEVELOPER_REPOSITORY_ARGV", argv);
                    command.envs(environment);
                    return Ok(command);
                }
                let mut command = TokioCommand::new(command_name);
                command.args(args).current_dir(host_repository);
                command.envs(environment);
                Ok(command)
            }
            Self::Wsl {
                distribution,
                repository,
            } => wsl_stdio_command(distribution, repository, command_name, args, environment),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedExecutionTarget {
    pub target: ExecutionTarget,
    pub storage_warning: Option<StorageWarning>,
}

impl ResolvedExecutionTarget {
    pub fn instruction(&self, host_repository: &Path) -> String {
        let mut text = format!(
            "Execution environment: {} · repository path {}",
            self.target.display_name(),
            self.target.repository_path(host_repository)
        );
        if let Some(warning) = self.storage_warning {
            let warning = match warning {
                StorageWarning::WslToolsOnWindowsFilesystem => {
                    "repository is on the Windows filesystem while Linux tools run in WSL; cross-filesystem I/O may be slower"
                }
                StorageWarning::WindowsToolsOnWslFilesystem => {
                    "repository is on a WSL Linux filesystem while Windows tools run natively; cross-filesystem I/O may be slower"
                }
            };
            text.push_str(". Storage note: ");
            text.push_str(warning);
        }
        text
    }
}

pub async fn resolve(
    config_dir: &Path,
    host_repository: &Path,
    project_override: Option<&ExecutionTargetConfig>,
) -> Result<ResolvedExecutionTarget> {
    let settings = InstanceSettings::load(config_dir)?;
    let configured = effective_config(&settings, project_override);
    configured.validate()?;
    #[cfg(not(windows))]
    let _ = host_repository;

    #[cfg(not(windows))]
    match configured {
        ExecutionTargetConfig::Native => Ok(ResolvedExecutionTarget {
            target: ExecutionTarget::Native,
            storage_warning: None,
        }),
        ExecutionTargetConfig::Wsl { .. } => {
            bail!("WSL execution requires a native Windows Runner")
        }
    }

    #[cfg(windows)]
    match configured {
        ExecutionTargetConfig::Native => Ok(ResolvedExecutionTarget {
            target: ExecutionTarget::Native,
            storage_warning: is_wsl_unc(host_repository)
                .then_some(StorageWarning::WindowsToolsOnWslFilesystem),
        }),
        ExecutionTargetConfig::Wsl { distribution } => {
            let repository = resolve_wsl_repository(&distribution, host_repository).await?;
            Ok(ResolvedExecutionTarget {
                target: ExecutionTarget::Wsl {
                    distribution,
                    repository,
                },
                storage_warning: (!is_wsl_unc(host_repository))
                    .then_some(StorageWarning::WslToolsOnWindowsFilesystem),
            })
        }
    }
}

#[cfg(any(windows, test))]
pub(crate) fn decode_windows_console(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.iter().skip(1).step_by(2).any(|byte| *byte == 0) {
        let offset = usize::from(bytes.starts_with(&[0xff, 0xfe])) * 2;
        let words = bytes[offset..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>();
        String::from_utf16_lossy(&words)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg(any(windows, test))]
pub(crate) struct WslDistribution {
    pub(crate) name: String,
    pub(crate) state: String,
    pub(crate) version: u8,
}

#[cfg(any(windows, test))]
pub(crate) fn parse_wsl_verbose(text: &str) -> Vec<WslDistribution> {
    text.lines()
        .filter_map(|raw| {
            let line = raw.trim().trim_start_matches('*').trim();
            if line.is_empty() || line.to_ascii_lowercase().starts_with("name ") {
                return None;
            }
            let mut parts = line.split_whitespace().collect::<Vec<_>>();
            if parts.len() < 3 {
                return None;
            }
            let version = parts.pop()?.parse::<u8>().ok()?;
            let state = parts.pop()?.to_string();
            let name = parts.join(" ");
            (!name.is_empty()).then_some(WslDistribution {
                name,
                state,
                version,
            })
        })
        .collect()
}

#[cfg(windows)]
async fn installed_wsl_distributions() -> Result<Vec<WslDistribution>> {
    let output = TokioCommand::new(crate::platform::wsl_executable()?)
        .args(["--list", "--verbose"])
        .output()
        .await
        .context("cannot query installed WSL distributions")?;
    if !output.status.success() {
        let detail = decode_windows_console(&output.stderr);
        bail!(
            "cannot query installed WSL distributions: {}",
            detail.trim()
        );
    }
    Ok(parse_wsl_verbose(&decode_windows_console(&output.stdout)))
}

#[cfg(windows)]
pub(crate) async fn run_wsl_output<I, S>(
    distribution: &str,
    args: I,
) -> Result<std::process::Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut command = TokioCommand::new(crate::platform::wsl_executable()?);
    command.arg("--distribution").arg(distribution).arg("--");
    command.args(args);
    command
        .output()
        .await
        .with_context(|| format!("cannot execute selected WSL distribution {distribution:?}"))
}

fn normalized_windows_path_text(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

#[cfg(any(windows, test))]
fn wslpath_input(host_repository: &Path) -> std::ffi::OsString {
    let text = normalized_windows_path_text(&host_repository.to_string_lossy());
    let bytes = text.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/')
    {
        std::ffi::OsString::from(text.replace('\\', "/"))
    } else {
        std::ffi::OsString::from(text)
    }
}

#[cfg(windows)]
pub(crate) async fn resolve_wsl_repository(
    distribution: &str,
    host_repository: &Path,
) -> Result<String> {
    let distributions = installed_wsl_distributions().await?;
    let selected = distributions
        .iter()
        .find(|candidate| candidate.name == distribution)
        .with_context(|| format!("selected WSL distribution {distribution:?} is not installed"))?;
    if selected.version != 2 {
        bail!(
            "selected WSL distribution {distribution:?} is WSL {}, not WSL 2",
            selected.version
        );
    }

    let translated = run_wsl_output(
        distribution,
        [
            std::ffi::OsString::from("wslpath"),
            std::ffi::OsString::from("-u"),
            wslpath_input(host_repository),
        ],
    )
    .await?;
    let mut linux_path = if translated.status.success() {
        String::from_utf8_lossy(&translated.stdout)
            .trim()
            .to_string()
    } else {
        wsl_unc_linux_path(&host_repository.to_string_lossy(), distribution).with_context(|| {
            format!(
                "repository {} cannot be translated into selected WSL distribution {distribution:?}: {}",
                host_repository.display(),
                String::from_utf8_lossy(&translated.stderr).trim()
            )
        })?
    };
    if linux_path.is_empty() || !linux_path.starts_with('/') {
        bail!("WSL repository path translation did not return an absolute Linux path");
    }

    let accessible = run_wsl_output(
        distribution,
        [
            std::ffi::OsString::from("test"),
            std::ffi::OsString::from("-d"),
            std::ffi::OsString::from(&linux_path),
        ],
    )
    .await?;
    if !accessible.status.success() {
        bail!(
            "selected WSL distribution {distribution:?} cannot access repository {}",
            host_repository.display()
        );
    }
    while linux_path.len() > 1 && linux_path.ends_with('/') {
        linux_path.pop();
    }

    let git = run_wsl_output(
        distribution,
        ["/bin/sh", "-c", "command -v git >/dev/null 2>&1"],
    )
    .await?;
    if !git.status.success() {
        bail!("selected WSL distribution {distribution:?} does not provide git");
    }
    Ok(linux_path)
}

#[cfg(windows)]
async fn spawn_wsl_shell(
    script: &str,
    host_repository: &Path,
    distribution: &str,
    repository: &str,
    capture_output: bool,
) -> Result<crate::platform::ShellChild> {
    if capture_output {
        crate::platform::spawn_captured_wsl_shell(script, host_repository, distribution, repository)
            .await
    } else {
        crate::platform::spawn_inherited_wsl_shell(
            script,
            host_repository,
            distribution,
            repository,
        )
        .await
    }
}

#[cfg(not(windows))]
async fn spawn_wsl_shell(
    _script: &str,
    _host_repository: &Path,
    _distribution: &str,
    _repository: &str,
    _capture_output: bool,
) -> Result<crate::platform::ShellChild> {
    bail!("WSL execution requires a native Windows Runner")
}

#[cfg(any(windows, test))]
fn valid_environment_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(first) if first == '_' || first.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

#[cfg(any(windows, test))]
fn merged_wslenv(base: Option<&str>, names: impl IntoIterator<Item = String>) -> String {
    let mut entries = base
        .unwrap_or_default()
        .split(':')
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut known = entries
        .iter()
        .filter_map(|entry| entry.split('/').next())
        .map(str::to_string)
        .collect::<BTreeSet<_>>();
    for name in names {
        if known.insert(name.clone()) {
            entries.push(name);
        }
    }
    entries.join(":")
}

#[cfg(windows)]
pub(crate) fn wsl_stdio_command(
    distribution: &str,
    repository: &str,
    command_name: &str,
    args: &[String],
    environment: &BTreeMap<String, String>,
) -> Result<TokioCommand> {
    if command_name.is_empty() {
        bail!("local stdio MCP command is empty");
    }
    for name in environment.keys().filter(|name| name.as_str() != "WSLENV") {
        if !valid_environment_name(name) {
            bail!("WSL local MCP environment name {name:?} is not a portable Linux variable name");
        }
    }
    let mut command = TokioCommand::new(crate::platform::wsl_executable()?);
    command
        .arg("--distribution")
        .arg(distribution)
        .arg("--cd")
        .arg(repository)
        .arg("--exec")
        .arg(command_name)
        .args(args);

    for (name, value) in environment {
        if name != "WSLENV" {
            command.env(name, value);
        }
    }
    // Avoid borrowing a temporary from std::env::var by materializing the inherited value.
    let inherited = std::env::var("WSLENV").ok();
    let base = environment
        .get("WSLENV")
        .map(String::as_str)
        .or(inherited.as_deref());
    let shared = merged_wslenv(
        base,
        environment
            .keys()
            .filter(|name| name.as_str() != "WSLENV")
            .cloned(),
    );
    command.env("WSLENV", shared);
    Ok(command)
}

#[cfg(not(windows))]
fn wsl_stdio_command(
    _distribution: &str,
    _repository: &str,
    _command_name: &str,
    _args: &[String],
    _environment: &BTreeMap<String, String>,
) -> Result<TokioCommand> {
    bail!("WSL local stdio MCP execution requires a native Windows Runner")
}

pub(crate) fn storage_warning_for(
    target: &ExecutionTargetConfig,
    repository: &Path,
) -> Option<StorageWarning> {
    let wsl_filesystem = is_wsl_unc(repository);
    match target {
        ExecutionTargetConfig::Native if wsl_filesystem => {
            Some(StorageWarning::WindowsToolsOnWslFilesystem)
        }
        ExecutionTargetConfig::Wsl { .. } if !wsl_filesystem => {
            Some(StorageWarning::WslToolsOnWindowsFilesystem)
        }
        _ => None,
    }
}

fn is_wsl_unc(path: &Path) -> bool {
    let text = normalized_windows_path_text(&path.to_string_lossy()).replace('/', "\\");
    let lower = text.to_ascii_lowercase();
    lower.starts_with("\\\\wsl.localhost\\") || lower.starts_with("\\\\wsl$\\")
}

#[cfg(any(windows, test))]
fn wsl_unc_linux_path(raw: &str, distribution: &str) -> Option<String> {
    let normalized = normalized_windows_path_text(raw).replace('/', "\\");
    let lower = normalized.to_ascii_lowercase();
    for prefix in ["\\\\wsl.localhost\\", "\\\\wsl$\\"] {
        if !lower.starts_with(prefix) {
            continue;
        }
        let rest = &normalized[prefix.len()..];
        let (share, relative) = rest.split_once('\\').unwrap_or((rest, ""));
        if !share.eq_ignore_ascii_case(distribution) {
            return None;
        }
        let segments = relative
            .split('\\')
            .filter(|segment| !segment.is_empty())
            .collect::<Vec<_>>();
        return Some(if segments.is_empty() {
            "/".to_string()
        } else {
            format!("/{}", segments.join("/"))
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_target_is_override_then_machine_default_then_native() {
        let empty = InstanceSettings::default();
        assert_eq!(
            effective_config(&empty, None),
            ExecutionTargetConfig::Native
        );
        let settings = InstanceSettings {
            default_execution_target: Some(ExecutionTargetConfig::Wsl {
                distribution: "Ubuntu".into(),
            }),
            ..Default::default()
        };
        assert_eq!(
            effective_config(&settings, None),
            ExecutionTargetConfig::Wsl {
                distribution: "Ubuntu".into()
            }
        );
        assert_eq!(
            effective_config(&settings, Some(&ExecutionTargetConfig::Native)),
            ExecutionTargetConfig::Native
        );
    }

    #[test]
    fn legacy_windows_target_deserializes_as_native_and_reserializes_canonically() {
        let legacy: ExecutionTargetConfig =
            serde_json::from_value(serde_json::json!({"kind":"windows"})).unwrap();
        assert_eq!(legacy, ExecutionTargetConfig::Native);
        assert_eq!(
            serde_json::to_value(legacy).unwrap(),
            serde_json::json!({"kind":"native"})
        );
    }

    #[test]
    fn repository_root_validation_accepts_local_windows_drives_only() {
        for root in [r"C:\DeveloperRepositories", r"D:\code", r"Z:/repos"] {
            assert!(validate_windows_repository_root(root).is_ok(), "{root}");
        }
        for root in [
            r"\\server\share\repos",
            r"\\wsl.localhost\DeveloperWSL\home\user\repos",
            r"relative\repos",
            r"C:\repos\..\other",
            " C:\\repos",
        ] {
            assert!(validate_windows_repository_root(root).is_err(), "{root}");
        }
    }

    #[cfg(not(windows))]
    #[tokio::test]
    async fn non_windows_explicit_native_is_supported_without_wsl_semantics() {
        let root = std::env::temp_dir().join(format!(
            "developer-native-target-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        assert!(validate_host_repository_root(root.to_str().unwrap()).is_ok());
        let resolved = resolve(&root, &root, Some(&ExecutionTargetConfig::Native))
            .await
            .unwrap();
        assert_eq!(resolved.target, ExecutionTarget::Native);
        assert_eq!(resolved.storage_warning, None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn instance_settings_round_trip_without_secret_or_duplicate_authority() {
        let root = std::env::temp_dir().join(format!(
            "developer-instance-settings-{}",
            uuid::Uuid::new_v4()
        ));
        #[cfg(windows)]
        let repository_root = r"D:\DeveloperRepositories".to_string();
        #[cfg(not(windows))]
        let repository_root = root.join("repositories").to_string_lossy().into_owned();
        let settings = InstanceSettings {
            default_execution_target: Some(ExecutionTargetConfig::Wsl {
                distribution: "DeveloperWSL".into(),
            }),
            repository_root: Some(repository_root),
            ..Default::default()
        };
        settings.save(&root).unwrap();
        assert_eq!(InstanceSettings::load(&root).unwrap(), settings);
        let text = fs::read_to_string(root.join(INSTANCE_SETTINGS_FILE)).unwrap();
        assert!(text.contains("DeveloperWSL"));
        assert!(!text.to_ascii_lowercase().contains("token"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn verbose_wsl_inventory_parses_state_and_version() {
        let parsed = parse_wsl_verbose(
            "  NAME            STATE           VERSION\r\n* DeveloperWSL    Running         2\r\n  Legacy          Stopped         1\r\n",
        );
        assert_eq!(
            parsed,
            vec![
                WslDistribution {
                    name: "DeveloperWSL".into(),
                    state: "Running".into(),
                    version: 2
                },
                WslDistribution {
                    name: "Legacy".into(),
                    state: "Stopped".into(),
                    version: 1
                },
            ]
        );
    }

    #[test]
    fn console_decoder_handles_utf16le_without_bom() {
        let bytes = "* DeveloperWSL  Running  2\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(decode_windows_console(&bytes).contains("DeveloperWSL"));
    }

    #[test]
    fn local_windows_paths_are_normalized_for_wslpath_without_changing_unc() {
        assert_eq!(
            wslpath_input(Path::new(r"C:\Users\owner\repo")),
            std::ffi::OsString::from("C:/Users/owner/repo")
        );
        assert_eq!(
            wslpath_input(Path::new(r"\\?\C:\Users\owner\repo")),
            std::ffi::OsString::from("C:/Users/owner/repo")
        );
        assert_eq!(
            wslpath_input(Path::new(r"\\wsl.localhost\DeveloperWSL\home\owner\repo")),
            std::ffi::OsString::from(r"\\wsl.localhost\DeveloperWSL\home\owner\repo")
        );
    }

    #[test]
    fn wsl_unc_conversion_is_distribution_exact() {
        assert_eq!(
            wsl_unc_linux_path(
                r"\\wsl.localhost\DeveloperWSL\home\user\repo",
                "DeveloperWSL"
            ),
            Some("/home/user/repo".into())
        );
        assert_eq!(
            wsl_unc_linux_path(r"\\wsl$\DeveloperWSL\root\repo", "DeveloperWSL"),
            Some("/root/repo".into())
        );
        assert_eq!(
            wsl_unc_linux_path(r"\\wsl.localhost\Other\home\repo", "DeveloperWSL"),
            None
        );
    }

    #[test]
    fn wslenv_merge_shares_names_without_secret_values() {
        let merged = merged_wslenv(
            Some("EXISTING/p:SECRET"),
            ["SECRET".to_string(), "API_TOKEN".to_string()],
        );
        assert_eq!(merged, "EXISTING/p:SECRET:API_TOKEN");
        assert!(!merged.contains("secret-value"));
        assert!(valid_environment_name("API_TOKEN"));
        assert!(!valid_environment_name("BAD-NAME"));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn windows_repository_resolves_to_same_wsl_mnt_path_without_mirror() {
        let Some(distribution) = std::env::var_os("DEVELOPER_TEST_WSL_DISTRIBUTION")
            .map(|value| value.to_string_lossy().into_owned())
        else {
            return;
        };
        let root = std::env::temp_dir().join(format!(
            "developer-wsl-repository-path-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();

        let resolved = resolve(
            &root,
            &root,
            Some(&ExecutionTargetConfig::Wsl {
                distribution: distribution.clone(),
            }),
        )
        .await
        .unwrap();
        let ExecutionTarget::Wsl {
            distribution: selected,
            repository,
        } = resolved.target
        else {
            panic!("explicit WSL target did not resolve to WSL");
        };
        assert_eq!(selected, distribution);
        assert!(repository.starts_with("/mnt/"), "{repository}");
        assert!(
            repository.ends_with(
                &root
                    .to_string_lossy()
                    .replace('\\', "/")
                    .split_once(":/")
                    .unwrap()
                    .1
                    .to_string()
            ),
            "{repository}"
        );
        assert_eq!(
            resolved.storage_warning,
            Some(StorageWarning::WslToolsOnWindowsFilesystem)
        );
        assert!(
            root.exists(),
            "canonical Windows repository must remain in place"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn selected_wsl_routes_shell_stdio_and_process_tree_when_explicitly_requested() {
        let Some(distribution) = std::env::var_os("DEVELOPER_TEST_WSL_DISTRIBUTION")
            .map(|value| value.to_string_lossy().into_owned())
        else {
            return;
        };
        let root = std::env::temp_dir().join(format!(
            "developer-wsl-target-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();

        let native = resolve(&root, &root, Some(&ExecutionTargetConfig::Native))
            .await
            .unwrap();
        assert_eq!(native.target, ExecutionTarget::Native);
        assert_eq!(native.storage_warning, None);

        let resolved = resolve(
            &root,
            &root,
            Some(&ExecutionTargetConfig::Wsl {
                distribution: distribution.clone(),
            }),
        )
        .await
        .unwrap();
        let ExecutionTarget::Wsl {
            distribution: selected,
            repository,
        } = &resolved.target
        else {
            panic!("explicit WSL target did not resolve to WSL");
        };
        assert_eq!(selected, &distribution);
        assert!(repository.starts_with('/'));
        assert_eq!(
            resolved.storage_warning,
            Some(StorageWarning::WslToolsOnWindowsFilesystem)
        );

        let shell = resolved
            .target
            .spawn_captured_shell(
                "printf 'phase4-shell:'; pwd; printf 'kernel:'; uname -s",
                &root,
            )
            .await
            .unwrap();
        let output = shell.wait_with_output().await.unwrap();
        assert!(output.status.success(), "{:?}", output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("phase4-shell:"));
        assert!(stdout.contains(repository));
        assert!(stdout.contains("kernel:Linux"));

        let mut environment = BTreeMap::new();
        environment.insert(
            "DEVELOPER_PHASE4_SENTINEL".into(),
            "phase4-secret-value".into(),
        );
        let stdio_args = vec![
            "-c".to_string(),
            r#"printf 'stdio:%s:' "$DEVELOPER_PHASE4_SENTINEL"; pwd"#.to_string(),
        ];
        let mut stdio = resolved
            .target
            .local_stdio_command("/bin/sh", &stdio_args, &root, &environment)
            .unwrap();
        let output = stdio.output().await.unwrap();
        assert!(output.status.success(), "{:?}", output);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("stdio:phase4-secret-value:"));
        assert!(stdout.contains(repository));

        let pid_file = root.join("wsl-child.pid");
        let child = resolved
            .target
            .spawn_captured_shell(
                r#"sleep 30 & child=$!; printf '%s' "$child" > wsl-child.pid; wait"#,
                &root,
            )
            .await
            .unwrap();
        let termination = child.termination();
        let pid = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if let Ok(text) = fs::read_to_string(&pid_file)
                    && let Ok(pid) = text.trim().parse::<u32>()
                {
                    break pid;
                }
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
        })
        .await
        .unwrap();
        termination.terminate().unwrap();
        let output = child.wait_with_output().await.unwrap();
        assert!(!output.status.success());

        // Pass the validated numeric PID in the script: WSL's Windows argv
        // translation does not preserve this probe's sh positional arguments.
        let probe_script = format!(
            "if test -d /proc/{pid}; then cat /proc/{pid}/stat; ps -o pid,ppid,pgid,sid,stat,args -p {pid}; exit 1; fi"
        );
        let probe = run_wsl_output(&distribution, ["/bin/sh", "-c", &probe_script])
            .await
            .unwrap();
        assert!(
            probe.status.success(),
            "WSL descendant {pid} survived Windows Job Object termination; stdout={}; stderr={}",
            String::from_utf8_lossy(&probe.stdout),
            String::from_utf8_lossy(&probe.stderr)
        );

        fs::remove_dir_all(root).unwrap();
    }
}
