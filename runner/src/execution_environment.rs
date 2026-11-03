//! Owner-only Windows/WSL execution-environment setup, readiness and switching projection.
//!
//! This module owns no new persistent runtime authority. It reads/writes the Phase-4 authorities
//! (`instance-settings.json` for the machine default and `runtime.json` for repository overrides),
//! observes immutable leases/jobs, and delegates WSL lifecycle operations to provider-native
//! `wsl.exe` commands. Long provider operations are launched visibly and are never mirrored into a
//! Developer queue or polling state machine.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::core::runtime_config::RuntimeConfig;
#[cfg(windows)]
use crate::execution_target::WslDistribution;
use crate::execution_target::{
    ExecutionTarget, ExecutionTargetConfig, InstanceSettings, StorageWarning,
};
use crate::lease::LeaseMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WslProviderState {
    Ready,
    NoDistribution,
    NotInstalled,
    RestartRequired,
    UpdateRequired,
    VirtualizationUnavailable,
    Unavailable,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetReadiness {
    Ready,
    Stopped,
    MissingDistribution,
    Wsl1,
    NotInstalled,
    RestartRequired,
    UpdateRequired,
    VirtualizationUnavailable,
    DependencyFailure,
    CannotStart,
    Unavailable,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WslDistributionView {
    pub name: String,
    pub state: String,
    pub version: u8,
    pub readiness: TargetReadiness,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WslProviderView {
    pub state: WslProviderState,
    pub distributions: Vec<WslDistributionView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub online_distributions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActiveExecutionTargetView {
    Native,
    Wsl {
        distribution: String,
        repository: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectExecutionView {
    pub project: String,
    pub repository: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_override: Option<ExecutionTargetConfig>,
    pub effective_target: ExecutionTargetConfig,
    pub readiness: TargetReadiness,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readiness_message: Option<String>,
    pub active_lease: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_target: Option<ActiveExecutionTargetView>,
    pub requires_reopen: bool,
    pub running_jobs: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_warning: Option<StorageWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionEnvironmentCapabilities {
    pub native: bool,
    pub wsl: bool,
    pub wsl_setup: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionEnvironmentSnapshot {
    pub platform: String,
    pub platform_supported: bool,
    pub capabilities: ExecutionEnvironmentCapabilities,
    pub machine_default: ExecutionTargetConfig,
    pub wsl: WslProviderView,
    pub projects: Vec<ProjectExecutionView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum SettingsMutation {
    SetDefault {
        target: ExecutionTargetConfig,
    },
    SetProject {
        project: String,
        #[serde(default)]
        target: Option<ExecutionTargetConfig>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProviderAction {
    StartDistribution { distribution: String },
    InstallWsl,
    InstallDistribution { distribution: String },
    UpdateWsl,
    ConvertDistribution { distribution: String },
    OpenDistribution { distribution: String },
    OpenWindowsFeatures,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderActionResponse {
    pub accepted: bool,
    pub action: String,
    pub message: String,
    pub refresh_required: bool,
    pub restart_may_be_required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<TargetReadiness>,
}

fn platform_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "other"
    }
}

#[cfg(windows)]
fn validate_distribution(distribution: &str) -> Result<()> {
    ExecutionTargetConfig::Wsl {
        distribution: distribution.to_string(),
    }
    .validate()
}

#[cfg(any(windows, test))]
fn start_failure_readiness(detail: &str) -> TargetReadiness {
    let (_, readiness) = classify_provider_error(detail);
    if readiness == TargetReadiness::Unavailable {
        TargetReadiness::CannotStart
    } else {
        readiness
    }
}

fn configured_matches_active(configured: &ExecutionTargetConfig, active: &ExecutionTarget) -> bool {
    match (configured, active) {
        (ExecutionTargetConfig::Native, ExecutionTarget::Native) => true,
        (
            ExecutionTargetConfig::Wsl {
                distribution: configured,
            },
            ExecutionTarget::Wsl {
                distribution: active,
                ..
            },
        ) => configured == active,
        _ => false,
    }
}

fn active_view(target: &ExecutionTarget) -> ActiveExecutionTargetView {
    match target {
        ExecutionTarget::Native => ActiveExecutionTargetView::Native,
        ExecutionTarget::Wsl {
            distribution,
            repository,
        } => ActiveExecutionTargetView::Wsl {
            distribution: distribution.clone(),
            repository: repository.clone(),
        },
    }
}

#[cfg(any(windows, test))]
fn classify_provider_error(detail: &str) -> (WslProviderState, TargetReadiness) {
    let lower = detail.to_ascii_lowercase();
    if lower.contains("0x80370102") || lower.contains("hcs_e_hyperv_not_installed") {
        return (
            WslProviderState::VirtualizationUnavailable,
            TargetReadiness::VirtualizationUnavailable,
        );
    }
    if lower.contains("0x800701bc")
        || lower.contains("error: 0x1bc")
        || lower.contains("kernel component") && lower.contains("update")
    {
        return (
            WslProviderState::UpdateRequired,
            TargetReadiness::UpdateRequired,
        );
    }
    if lower.contains("0x8007019e")
        || lower.contains("windows subsystem for linux optional component is not enabled")
    {
        return (
            WslProviderState::NotInstalled,
            TargetReadiness::NotInstalled,
        );
    }
    if lower.contains("restart") || lower.contains("reboot") {
        return (
            WslProviderState::RestartRequired,
            TargetReadiness::RestartRequired,
        );
    }
    (WslProviderState::Unavailable, TargetReadiness::Unavailable)
}

#[cfg(windows)]
fn concise_provider_message(detail: &str) -> Option<String> {
    let message = detail
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    (!message.is_empty()).then(|| message.chars().take(320).collect())
}

#[cfg(windows)]
async fn global_wsl_output(args: &[&str]) -> Result<std::process::Output> {
    tokio::process::Command::new(crate::platform::wsl_executable()?)
        .args(args)
        .output()
        .await
        .context("cannot query Windows Subsystem for Linux")
}

#[cfg(windows)]
async fn online_distributions() -> Vec<String> {
    let Ok(output) = global_wsl_output(&["--list", "--online", "--quiet"]).await else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    crate::execution_target::decode_windows_console(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(windows)]
async fn probe_distribution(distribution: &WslDistribution) -> WslDistributionView {
    if distribution.version != 2 {
        return WslDistributionView {
            name: distribution.name.clone(),
            state: distribution.state.clone(),
            version: distribution.version,
            readiness: TargetReadiness::Wsl1,
            message: Some(
                "This distribution must be converted to WSL 2 before Developer can use it.".into(),
            ),
        };
    }
    if !distribution.state.eq_ignore_ascii_case("running") {
        return WslDistributionView {
            name: distribution.name.clone(),
            state: distribution.state.clone(),
            version: distribution.version,
            readiness: TargetReadiness::Stopped,
            message: None,
        };
    }

    let output = crate::execution_target::run_wsl_output(
        &distribution.name,
        ["/bin/sh", "-c", "command -v git >/dev/null 2>&1"],
    )
    .await;
    match output {
        Ok(output) if output.status.success() => WslDistributionView {
            name: distribution.name.clone(),
            state: distribution.state.clone(),
            version: distribution.version,
            readiness: TargetReadiness::Ready,
            message: None,
        },
        Ok(output) => {
            let detail = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let (provider, target) = classify_provider_error(&detail);
            let readiness = if provider == WslProviderState::Unavailable {
                TargetReadiness::DependencyFailure
            } else {
                target
            };
            WslDistributionView {
                name: distribution.name.clone(),
                state: distribution.state.clone(),
                version: distribution.version,
                readiness,
                message: if readiness == TargetReadiness::DependencyFailure {
                    Some("Git is unavailable in this distribution. Open it and install Git before using it with Developer.".into())
                } else {
                    concise_provider_message(&detail)
                },
            }
        }
        Err(error) => WslDistributionView {
            name: distribution.name.clone(),
            state: distribution.state.clone(),
            version: distribution.version,
            readiness: TargetReadiness::Unavailable,
            message: Some(error.to_string()),
        },
    }
}

#[cfg(windows)]
async fn provider_view() -> WslProviderView {
    if crate::platform::wsl_executable().is_err() {
        return WslProviderView {
            state: WslProviderState::NotInstalled,
            distributions: Vec::new(),
            online_distributions: Vec::new(),
            message: Some("Windows Subsystem for Linux is not installed.".into()),
        };
    }

    let output = match global_wsl_output(&["--list", "--verbose"]).await {
        Ok(output) => output,
        Err(error) => {
            return WslProviderView {
                state: WslProviderState::Unavailable,
                distributions: Vec::new(),
                online_distributions: Vec::new(),
                message: Some(error.to_string()),
            };
        }
    };
    if !output.status.success() {
        let detail = format!(
            "{}\n{}",
            crate::execution_target::decode_windows_console(&output.stdout),
            crate::execution_target::decode_windows_console(&output.stderr)
        );
        let (state, _) = classify_provider_error(&detail);
        return WslProviderView {
            state,
            distributions: Vec::new(),
            online_distributions: if state == WslProviderState::NotInstalled {
                Vec::new()
            } else {
                online_distributions().await
            },
            message: concise_provider_message(&detail),
        };
    }

    let installed = crate::execution_target::parse_wsl_verbose(
        &crate::execution_target::decode_windows_console(&output.stdout),
    );
    if installed.is_empty() {
        return WslProviderView {
            state: WslProviderState::NoDistribution,
            distributions: Vec::new(),
            online_distributions: online_distributions().await,
            message: None,
        };
    }

    let mut distributions = Vec::with_capacity(installed.len());
    for distribution in &installed {
        distributions.push(probe_distribution(distribution).await);
    }
    WslProviderView {
        state: WslProviderState::Ready,
        distributions,
        online_distributions: Vec::new(),
        message: None,
    }
}

#[cfg(not(windows))]
async fn provider_view() -> WslProviderView {
    WslProviderView {
        state: WslProviderState::Unsupported,
        distributions: Vec::new(),
        online_distributions: Vec::new(),
        message: Some(
            "WSL is unavailable on this host; native execution remains available.".into(),
        ),
    }
}

fn project_readiness(
    target: &ExecutionTargetConfig,
    provider: &WslProviderView,
) -> (TargetReadiness, Option<String>) {
    match target {
        ExecutionTargetConfig::Native => (TargetReadiness::Ready, None),
        ExecutionTargetConfig::Wsl { distribution } => {
            if !cfg!(windows) {
                return (
                    TargetReadiness::Unsupported,
                    Some("WSL execution requires a native Windows Runner.".into()),
                );
            }
            match provider.state {
                WslProviderState::NotInstalled => {
                    return (TargetReadiness::NotInstalled, provider.message.clone());
                }
                WslProviderState::RestartRequired => {
                    return (TargetReadiness::RestartRequired, provider.message.clone());
                }
                WslProviderState::UpdateRequired => {
                    return (TargetReadiness::UpdateRequired, provider.message.clone());
                }
                WslProviderState::VirtualizationUnavailable => {
                    return (
                        TargetReadiness::VirtualizationUnavailable,
                        provider.message.clone(),
                    );
                }
                WslProviderState::Unavailable => {
                    return (TargetReadiness::Unavailable, provider.message.clone());
                }
                WslProviderState::Unsupported => {
                    return (TargetReadiness::Unsupported, provider.message.clone());
                }
                WslProviderState::Ready | WslProviderState::NoDistribution => {}
            }
            provider
                .distributions
                .iter()
                .find(|candidate| candidate.name == *distribution)
                .map(|candidate| (candidate.readiness, candidate.message.clone()))
                .unwrap_or((
                    TargetReadiness::MissingDistribution,
                    Some(format!(
                        "WSL distribution {distribution:?} is not installed."
                    )),
                ))
        }
    }
}

fn repository_path(path: &str) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path))
}

pub async fn snapshot(
    config_dir: &Path,
    leases: &LeaseMap,
) -> Result<ExecutionEnvironmentSnapshot> {
    let settings = InstanceSettings::load(config_dir)?;
    let config = RuntimeConfig::load_or_default(config_dir)?;
    let machine_default = settings
        .default_execution_target
        .clone()
        .unwrap_or(ExecutionTargetConfig::Native);
    let wsl = provider_view().await;
    let mut projects = Vec::with_capacity(config.projects.len());

    for (project_name, project) in config.projects {
        let effective_target =
            crate::execution_target::effective_config(&settings, project.execution_target.as_ref());
        let (readiness, readiness_message) = project_readiness(&effective_target, &wsl);
        let repository = repository_path(&project.repository);
        #[cfg(windows)]
        let (readiness, readiness_message) = if readiness == TargetReadiness::Ready
            && let ExecutionTargetConfig::Wsl { distribution } = &effective_target
        {
            match crate::execution_target::resolve_wsl_repository(distribution, &repository).await {
                Ok(_) => (readiness, readiness_message),
                Err(error) => (
                    TargetReadiness::DependencyFailure,
                    Some(format!(
                        "Repository preflight failed for {distribution}: {error}"
                    )),
                ),
            }
        } else {
            (readiness, readiness_message)
        };
        let active = leases.get_by_repository(&repository);
        let active_target = active
            .as_ref()
            .map(|lease| active_view(lease.runtime.execution_target()));
        let requires_reopen = active.as_ref().is_some_and(|lease| {
            !configured_matches_active(&effective_target, lease.runtime.execution_target())
        });
        let running_jobs = crate::host_job::statuses(config_dir, &repository)?
            .iter()
            .filter(|status| matches!(status, crate::host_job::Status::Running { .. }))
            .count();
        let storage_warning =
            crate::execution_target::storage_warning_for(&effective_target, &repository);

        projects.push(ProjectExecutionView {
            project: project_name,
            repository: project.repository,
            execution_override: project.execution_target,
            effective_target,
            readiness,
            readiness_message,
            active_lease: active.is_some(),
            active_target,
            requires_reopen,
            running_jobs,
            storage_warning,
        });
    }
    projects.sort_by(|left, right| left.project.cmp(&right.project));

    Ok(ExecutionEnvironmentSnapshot {
        platform: platform_name().into(),
        platform_supported: true,
        capabilities: ExecutionEnvironmentCapabilities {
            native: true,
            wsl: cfg!(windows),
            wsl_setup: cfg!(windows),
        },
        machine_default,
        wsl,
        projects,
    })
}

fn validate_host_target(target: &ExecutionTargetConfig) -> Result<()> {
    target.validate()?;
    if !cfg!(windows) && matches!(target, ExecutionTargetConfig::Wsl { .. }) {
        bail!("WSL execution requires a native Windows Runner");
    }
    Ok(())
}

pub fn mutate_settings(config_dir: &Path, mutation: SettingsMutation) -> Result<()> {
    match mutation {
        SettingsMutation::SetDefault { target } => {
            validate_host_target(&target)?;
            let mut settings = InstanceSettings::load(config_dir)?;
            settings.default_execution_target = Some(target);
            settings.save(config_dir)
        }
        SettingsMutation::SetProject { project, target } => {
            if project.trim().is_empty() || project.trim() != project {
                bail!("project must be an exact non-empty registered project name");
            }
            if let Some(target) = &target {
                validate_host_target(target)?;
            }
            let mut config = RuntimeConfig::load_or_default(config_dir)?;
            let entry = config
                .projects
                .get_mut(&project)
                .with_context(|| format!("project {project:?} is not registered"))?;
            entry.execution_target = target;
            config.save(config_dir)
        }
    }
}

#[cfg(windows)]
fn launch_visible_powershell(script: &str, distribution: Option<&str>) -> Result<()> {
    let mut command = std::process::Command::new("powershell.exe");
    command
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(distribution) = distribution {
        validate_distribution(distribution)?;
        command.env("DEVELOPER_WSL_DISTRIBUTION", distribution);
    }
    command
        .spawn()
        .context("cannot launch Windows WSL operation")?;
    Ok(())
}

#[cfg(windows)]
fn launch_provider_action(action: &ProviderAction) -> Result<ProviderActionResponse> {
    const WSL: &str = "$wsl = Join-Path $env:SystemRoot 'System32\\wsl.exe'; ";
    match action {
        ProviderAction::InstallWsl => {
            let script = format!(
                "{WSL}Start-Process -FilePath $wsl -ArgumentList @('--install','--no-distribution') -Verb RunAs"
            );
            launch_visible_powershell(&script, None)?;
            Ok(ProviderActionResponse {
                accepted: true,
                action: "install_wsl".into(),
                message: "WSL setup opened with administrator approval. Windows may require a restart before WSL becomes ready.".into(),
                refresh_required: true,
                restart_may_be_required: true,
                state: None,
            })
        }
        ProviderAction::InstallDistribution { distribution } => {
            validate_distribution(distribution)?;
            let script = format!(
                "{WSL}Start-Process -FilePath $wsl -ArgumentList @('--install','--distribution',$env:DEVELOPER_WSL_DISTRIBUTION,'--no-launch')"
            );
            launch_visible_powershell(&script, Some(distribution))?;
            Ok(ProviderActionResponse {
                accepted: true,
                action: "install_distribution".into(),
                message: format!(
                    "Installation of {distribution} opened. Refresh after it finishes, then open the distribution to complete Linux user setup."
                ),
                refresh_required: true,
                restart_may_be_required: false,
                state: None,
            })
        }
        ProviderAction::UpdateWsl => {
            let script = format!("{WSL}Start-Process -FilePath $wsl -ArgumentList @('--update')");
            launch_visible_powershell(&script, None)?;
            Ok(ProviderActionResponse {
                accepted: true,
                action: "update_wsl".into(),
                message:
                    "WSL update opened. Refresh execution environment status after it finishes."
                        .into(),
                refresh_required: true,
                restart_may_be_required: false,
                state: None,
            })
        }
        ProviderAction::ConvertDistribution { distribution } => {
            validate_distribution(distribution)?;
            let script = format!(
                "{WSL}Start-Process -FilePath $wsl -ArgumentList @('--set-version',$env:DEVELOPER_WSL_DISTRIBUTION,'2')"
            );
            launch_visible_powershell(&script, Some(distribution))?;
            Ok(ProviderActionResponse {
                accepted: true,
                action: "convert_distribution".into(),
                message: format!(
                    "WSL 2 conversion for {distribution} opened. Conversion can take time; refresh after it finishes."
                ),
                refresh_required: true,
                restart_may_be_required: false,
                state: None,
            })
        }
        ProviderAction::OpenDistribution { distribution } => {
            validate_distribution(distribution)?;
            let script = format!(
                "{WSL}Start-Process -FilePath $wsl -ArgumentList @('--distribution',$env:DEVELOPER_WSL_DISTRIBUTION)"
            );
            launch_visible_powershell(&script, Some(distribution))?;
            Ok(ProviderActionResponse {
                accepted: true,
                action: "open_distribution".into(),
                message: format!(
                    "Opened {distribution}. Complete any first-launch Linux user setup there, then return and refresh."
                ),
                refresh_required: true,
                restart_may_be_required: false,
                state: None,
            })
        }
        ProviderAction::OpenWindowsFeatures => {
            launch_visible_powershell("Start-Process -FilePath 'OptionalFeatures.exe'", None)?;
            Ok(ProviderActionResponse {
                accepted: true,
                action: "open_windows_features".into(),
                message: "Opened Windows Features. Virtual Machine Platform and Windows Subsystem for Linux may need to be enabled before WSL 2 can start.".into(),
                refresh_required: true,
                restart_may_be_required: true,
                state: Some(TargetReadiness::VirtualizationUnavailable),
            })
        }
        ProviderAction::StartDistribution { .. } => bail!("start_distribution is synchronous"),
    }
}

#[cfg(not(windows))]
fn launch_provider_action(_action: &ProviderAction) -> Result<ProviderActionResponse> {
    bail!("WSL setup actions require a native Windows Runner")
}

#[cfg(windows)]
async fn start_distribution(distribution: &str) -> ProviderActionResponse {
    if let Err(error) = validate_distribution(distribution) {
        return ProviderActionResponse {
            accepted: false,
            action: "start_distribution".into(),
            message: error.to_string(),
            refresh_required: false,
            restart_may_be_required: false,
            state: Some(TargetReadiness::Unavailable),
        };
    }

    let start =
        crate::execution_target::run_wsl_output(distribution, ["/bin/sh", "-c", "exit 0"]).await;
    match start {
        Ok(output) if output.status.success() => {}
        Ok(output) => {
            let detail = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let state = start_failure_readiness(&detail);
            return ProviderActionResponse {
                accepted: false,
                action: "start_distribution".into(),
                message: concise_provider_message(&detail)
                    .unwrap_or_else(|| format!("{distribution} could not start.")),
                refresh_required: true,
                restart_may_be_required: state == TargetReadiness::RestartRequired,
                state: Some(state),
            };
        }
        Err(error) => {
            return ProviderActionResponse {
                accepted: false,
                action: "start_distribution".into(),
                message: error.to_string(),
                refresh_required: true,
                restart_may_be_required: false,
                state: Some(TargetReadiness::CannotStart),
            };
        }
    }

    let git = crate::execution_target::run_wsl_output(
        distribution,
        ["/bin/sh", "-c", "command -v git >/dev/null 2>&1"],
    )
    .await;
    match git {
        Ok(output) if output.status.success() => ProviderActionResponse {
            accepted: true,
            action: "start_distribution".into(),
            message: format!("{distribution} is running and Developer dependencies are ready."),
            refresh_required: true,
            restart_may_be_required: false,
            state: Some(TargetReadiness::Ready),
        },
        Ok(_) => ProviderActionResponse {
            accepted: false,
            action: "start_distribution".into(),
            message: format!(
                "{distribution} started, but Git is unavailable. Open the distribution and install Git, then refresh."
            ),
            refresh_required: true,
            restart_may_be_required: false,
            state: Some(TargetReadiness::DependencyFailure),
        },
        Err(error) => ProviderActionResponse {
            accepted: false,
            action: "start_distribution".into(),
            message: error.to_string(),
            refresh_required: true,
            restart_may_be_required: false,
            state: Some(TargetReadiness::DependencyFailure),
        },
    }
}

#[cfg(not(windows))]
async fn start_distribution(_distribution: &str) -> ProviderActionResponse {
    ProviderActionResponse {
        accepted: false,
        action: "start_distribution".into(),
        message: "WSL setup actions require a native Windows Runner.".into(),
        refresh_required: false,
        restart_may_be_required: false,
        state: Some(TargetReadiness::Unsupported),
    }
}

pub async fn provider_action(action: ProviderAction) -> Result<ProviderActionResponse> {
    match &action {
        ProviderAction::StartDistribution { distribution } => {
            Ok(start_distribution(distribution).await)
        }
        _ => launch_provider_action(&action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_errors_map_to_product_recovery_states() {
        assert_eq!(
            classify_provider_error("Error: 0x80370102 The virtual machine could not be started").1,
            TargetReadiness::VirtualizationUnavailable
        );
        assert_eq!(
            classify_provider_error(
                "Error: 0x800701bc WSL 2 requires an update to its kernel component"
            )
            .1,
            TargetReadiness::UpdateRequired
        );
        assert_eq!(
            classify_provider_error("WslRegisterDistribution failed with error: 0x8007019e").1,
            TargetReadiness::NotInstalled
        );
        assert_eq!(
            classify_provider_error("A restart is required before this feature can be used").1,
            TargetReadiness::RestartRequired
        );
        assert_eq!(
            start_failure_readiness("The distribution could not be started"),
            TargetReadiness::CannotStart
        );
        assert_eq!(
            start_failure_readiness("Error: 0x80370102 The virtual machine could not be started"),
            TargetReadiness::VirtualizationUnavailable
        );
    }

    #[test]
    fn active_target_comparison_never_treats_wsl_as_windows() {
        let wsl = ExecutionTarget::Wsl {
            distribution: "DeveloperWSL".into(),
            repository: "/repo".into(),
        };
        assert!(!configured_matches_active(
            &ExecutionTargetConfig::Native,
            &wsl
        ));
        assert!(configured_matches_active(
            &ExecutionTargetConfig::Wsl {
                distribution: "DeveloperWSL".into()
            },
            &wsl
        ));
    }

    #[test]
    fn project_readiness_preserves_stopped_and_wsl1_states() {
        let provider = WslProviderView {
            state: WslProviderState::Ready,
            distributions: vec![
                WslDistributionView {
                    name: "Stopped".into(),
                    state: "Stopped".into(),
                    version: 2,
                    readiness: TargetReadiness::Stopped,
                    message: None,
                },
                WslDistributionView {
                    name: "Legacy".into(),
                    state: "Stopped".into(),
                    version: 1,
                    readiness: TargetReadiness::Wsl1,
                    message: Some("convert".into()),
                },
            ],
            online_distributions: Vec::new(),
            message: None,
        };
        assert_eq!(
            project_readiness(
                &ExecutionTargetConfig::Wsl {
                    distribution: "Stopped".into()
                },
                &provider
            )
            .0,
            if cfg!(windows) {
                TargetReadiness::Stopped
            } else {
                TargetReadiness::Unsupported
            }
        );
        assert_eq!(
            project_readiness(
                &ExecutionTargetConfig::Wsl {
                    distribution: "Legacy".into()
                },
                &provider
            )
            .0,
            if cfg!(windows) {
                TargetReadiness::Wsl1
            } else {
                TargetReadiness::Unsupported
            }
        );
    }

    #[cfg(windows)]
    #[test]
    fn native_settings_mutation_writes_only_phase4_authorities() {
        use crate::core::runtime_config::ProjectConfig;

        let root = std::env::temp_dir().join(format!(
            "developer-execution-settings-{}",
            uuid::Uuid::new_v4().simple()
        ));
        let repository = root.join("repo");
        std::fs::create_dir_all(&repository).unwrap();

        let mut config = RuntimeConfig::default();
        config.projects.insert(
            "project".into(),
            ProjectConfig {
                repository: repository.to_string_lossy().into_owned(),
                workspace_id: None,
                visible: true,
                instructions: String::new(),
                skills: Vec::new(),
                disabled_skills: Vec::new(),
                execution_target: None,
            },
        );
        config.save(&root).unwrap();

        mutate_settings(
            &root,
            SettingsMutation::SetDefault {
                target: ExecutionTargetConfig::Wsl {
                    distribution: "DeveloperWSL".into(),
                },
            },
        )
        .unwrap();
        assert_eq!(
            InstanceSettings::load(&root)
                .unwrap()
                .default_execution_target,
            Some(ExecutionTargetConfig::Wsl {
                distribution: "DeveloperWSL".into()
            })
        );
        mutate_settings(
            &root,
            SettingsMutation::SetDefault {
                target: ExecutionTargetConfig::Native,
            },
        )
        .unwrap();
        assert_eq!(
            InstanceSettings::load(&root)
                .unwrap()
                .default_execution_target,
            Some(ExecutionTargetConfig::Native)
        );
        mutate_settings(
            &root,
            SettingsMutation::SetDefault {
                target: ExecutionTargetConfig::Wsl {
                    distribution: "DeveloperWSL".into(),
                },
            },
        )
        .unwrap();
        assert_eq!(
            RuntimeConfig::load(&root)
                .unwrap()
                .projects
                .get("project")
                .unwrap()
                .execution_target,
            None
        );

        mutate_settings(
            &root,
            SettingsMutation::SetProject {
                project: "project".into(),
                target: Some(ExecutionTargetConfig::Native),
            },
        )
        .unwrap();
        assert_eq!(
            RuntimeConfig::load(&root)
                .unwrap()
                .projects
                .get("project")
                .unwrap()
                .execution_target,
            Some(ExecutionTargetConfig::Native)
        );
        assert_eq!(
            InstanceSettings::load(&root)
                .unwrap()
                .default_execution_target,
            Some(ExecutionTargetConfig::Wsl {
                distribution: "DeveloperWSL".into()
            })
        );

        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn native_provider_snapshot_observes_requested_wsl2_without_mutation() {
        let Some(distribution) = std::env::var_os("DEVELOPER_TEST_WSL_DISTRIBUTION")
            .map(|value| value.to_string_lossy().into_owned())
        else {
            return;
        };
        let provider = provider_view().await;
        assert!(
            matches!(
                provider.state,
                WslProviderState::Ready | WslProviderState::NoDistribution
            ),
            "unexpected WSL provider state: {:?} ({:?})",
            provider.state,
            provider.message
        );
        let selected = provider
            .distributions
            .iter()
            .find(|candidate| candidate.name == distribution)
            .unwrap_or_else(|| {
                panic!("requested WSL distribution was not observed: {distribution}")
            });
        assert_eq!(selected.version, 2);
        assert!(matches!(
            selected.readiness,
            TargetReadiness::Ready | TargetReadiness::Stopped | TargetReadiness::DependencyFailure
        ));
    }

    #[test]
    fn missing_distribution_has_explicit_recovery_state() {
        let provider = WslProviderView {
            state: WslProviderState::NoDistribution,
            distributions: Vec::new(),
            online_distributions: vec!["Ubuntu".into()],
            message: None,
        };
        assert_eq!(
            project_readiness(
                &ExecutionTargetConfig::Wsl {
                    distribution: "Ubuntu".into()
                },
                &provider
            )
            .0,
            if cfg!(windows) {
                TargetReadiness::MissingDistribution
            } else {
                TargetReadiness::Unsupported
            }
        );
    }
}
