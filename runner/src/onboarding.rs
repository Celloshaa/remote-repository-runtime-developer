//! Resumable first-run presentation state plus prerequisite projection.
//!
//! Durable settings remain owned by their existing authorities (network settings, Remote Access,
//! GitHub Vault, repository root and component receipts). Onboarding stores only navigation state;
//! every response recomputes readiness from those authorities so stale UI flags cannot unlock work.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

const STATE_FILE: &str = "onboarding.json";
const STEPS: &[&str] = &[
    "network",
    "cloudflare",
    "github",
    "workspace",
    "components",
    "review",
    "ready",
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OnboardingRequirements {
    pub network_ready: bool,
    pub cloudflare_credential_ready: bool,
    pub remote_configured: bool,
    pub github_credential_ready: bool,
    pub workspace_ready: bool,
    pub components_ready: bool,
}

impl OnboardingRequirements {
    fn local_setup_ready(&self) -> bool {
        self.network_ready
            && self.cloudflare_credential_ready
            && self.remote_configured
            && self.github_credential_ready
            && self.workspace_ready
            && self.components_ready
    }

    fn can_enter(&self, step: &str) -> bool {
        match step {
            "network" => true,
            "cloudflare" => self.network_ready,
            "github" => {
                self.network_ready && self.cloudflare_credential_ready && self.remote_configured
            }
            "workspace" => {
                self.network_ready && self.remote_configured && self.github_credential_ready
            }
            "components" => {
                self.network_ready
                    && self.remote_configured
                    && self.github_credential_ready
                    && self.workspace_ready
            }
            "review" | "ready" => self.local_setup_ready(),
            _ => false,
        }
    }

    fn step_ready(&self, step: &str) -> bool {
        match step {
            "network" => self.network_ready,
            "cloudflare" => self.cloudflare_credential_ready && self.remote_configured,
            "github" => self.github_credential_ready,
            "workspace" => self.workspace_ready,
            "components" => self.components_ready,
            "review" | "ready" => self.local_setup_ready(),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OnboardingState {
    pub schema: u32,
    pub completed: bool,
    pub step: String,
    pub completed_steps: BTreeSet<String>,
    pub updated_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_path: Option<String>,
    #[serde(default)]
    pub requirements: OnboardingRequirements,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OnboardingMutation {
    #[serde(default)]
    pub step: Option<String>,
    #[serde(default)]
    pub complete_step: Option<String>,
    #[serde(default)]
    pub completed: Option<bool>,
}

fn state_path(config_dir: &Path) -> PathBuf {
    config_dir.join(STATE_FILE)
}

fn valid_step(value: &str) -> bool {
    STEPS.contains(&value)
}

fn now_millis() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}

fn current_install_path(config_dir: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        crate::resource_resolver::Resolver::new(config_dir)
            .startup("core.runner")
            .ok()?
            .path
            .parent()
            .map(|parent| parent.to_string_lossy().into_owned())
    }
    #[cfg(not(windows))]
    {
        let _ = config_dir;
        std::env::current_exe().ok().and_then(|path| {
            path.parent()
                .map(|parent| parent.to_string_lossy().into_owned())
        })
    }
}

#[cfg(windows)]
fn requirements(config_dir: &Path) -> OnboardingRequirements {
    OnboardingRequirements {
        network_ready: crate::execution_target::InstanceSettings::load(config_dir).is_ok(),
        cloudflare_credential_ready: crate::remote_access::owner_api_credential_configured(
            config_dir,
        ),
        remote_configured: crate::remote_access::remote_configured(config_dir),
        github_credential_ready: crate::core::github_credential_configured(config_dir),
        workspace_ready: crate::core::repository_root(config_dir)
            .ok()
            .flatten()
            .is_some(),
        components_ready: crate::components::required_ready(config_dir),
    }
}

#[cfg(not(windows))]
fn requirements(config_dir: &Path) -> OnboardingRequirements {
    // Headless presentation does not remove the underlying runtime prerequisites.
    let host_files_configured = crate::core::runtime_config::RuntimeConfig::load(config_dir)
        .ok()
        .and_then(|config| config.servers.get("octofs").cloned())
        .is_some_and(|server| {
            server.enabled
                && server
                    .command
                    .as_deref()
                    .is_some_and(|command| Path::new(command).is_file())
        });
    OnboardingRequirements {
        network_ready: crate::execution_target::InstanceSettings::load(config_dir).is_ok(),
        cloudflare_credential_ready: crate::vault::contains(
            config_dir,
            crate::core::CLOUDFLARE_CREDENTIAL_ID,
        )
        .unwrap_or(false),
        remote_configured: crate::observability::install(config_dir).is_ok()
            && crate::observability::machine_channel_configured(config_dir),
        github_credential_ready: crate::core::github_credential_configured(config_dir),
        workspace_ready: crate::core::repository_root(config_dir)
            .ok()
            .flatten()
            .is_some(),
        components_ready: host_files_configured,
    }
}

fn initial_state(config_dir: &Path) -> OnboardingState {
    OnboardingState {
        schema: 1,
        completed: false,
        step: "network".into(),
        completed_steps: BTreeSet::new(),
        updated_at: now_millis(),
        install_path: current_install_path(config_dir),
        requirements: requirements(config_dir),
    }
}

fn step_index(step: &str) -> usize {
    STEPS
        .iter()
        .position(|candidate| *candidate == step)
        .unwrap_or(0)
}

fn derived_completed_steps(
    requirements: &OnboardingRequirements,
    completed: bool,
) -> BTreeSet<String> {
    let mut result = BTreeSet::new();
    let mut cumulative = true;
    for step in ["network", "cloudflare", "github", "workspace", "components"] {
        cumulative &= requirements.step_ready(step);
        if cumulative {
            result.insert(step.to_string());
        }
    }
    if cumulative && completed {
        result.insert("review".into());
        result.insert("ready".into());
    }
    result
}

fn first_unmet(requirements: &OnboardingRequirements) -> &'static str {
    for step in ["network", "cloudflare", "github", "workspace", "components"] {
        if !requirements.step_ready(step) {
            return step;
        }
    }
    "review"
}

fn reconcile(mut state: OnboardingState, config_dir: &Path) -> OnboardingState {
    state.requirements = requirements(config_dir);
    if state.completed && !state.requirements.local_setup_ready() {
        state.completed = false;
    }
    state.completed_steps = derived_completed_steps(&state.requirements, state.completed);
    if state.completed {
        state.step = "ready".into();
    } else {
        let barrier = first_unmet(&state.requirements);
        if state.step == "ready" || step_index(&state.step) > step_index(barrier) {
            state.step = barrier.into();
        }
    }
    state
}

pub(crate) fn read(config_dir: &Path) -> Result<OnboardingState> {
    let path = state_path(config_dir);
    let state = match fs::read(&path) {
        Ok(bytes) => {
            // Schema 1 existed before the network step/requirements projection. Old state remains
            // readable; missing requirements default empty and is immediately recomputed below.
            let mut value: serde_json::Value = serde_json::from_slice(&bytes)
                .with_context(|| format!("{} is invalid", path.display()))?;
            if value.get("requirements").is_none() {
                value["requirements"] = serde_json::to_value(OnboardingRequirements::default())?;
            }
            serde_json::from_value(value)
                .with_context(|| format!("{} is invalid", path.display()))?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            #[cfg(windows)]
            {
                initial_state(config_dir)
            }
            #[cfg(not(windows))]
            {
                OnboardingState {
                    schema: 1,
                    completed: true,
                    step: "ready".into(),
                    completed_steps: STEPS.iter().map(|step| (*step).to_owned()).collect(),
                    updated_at: now_millis(),
                    install_path: current_install_path(config_dir),
                    requirements: requirements(config_dir),
                }
            }
        }
        Err(error) => return Err(error).context("cannot read onboarding state"),
    };
    let mut state = state;
    // Migrate the former first step to the new prerequisite sequence without inventing readiness.
    if !valid_step(&state.step) {
        state.step = "network".into();
    }
    state.install_path = current_install_path(config_dir);
    validate(&state)?;
    Ok(reconcile(state, config_dir))
}

fn validate(state: &OnboardingState) -> Result<()> {
    if state.schema != 1 {
        bail!("onboarding state schema is unsupported");
    }
    if !valid_step(&state.step) {
        bail!("onboarding state contains an unknown step");
    }
    if state.completed && state.step != "ready" {
        bail!("completed onboarding must end at ready");
    }
    if state.completed_steps.iter().any(|step| !valid_step(step)) {
        bail!("onboarding state contains an unknown completed step");
    }
    Ok(())
}

fn write(config_dir: &Path, state: &OnboardingState) -> Result<()> {
    validate(state)?;
    fs::create_dir_all(config_dir)?;
    let path = state_path(config_dir);
    let temporary = config_dir.join(format!(".onboarding-{}.tmp", uuid::Uuid::new_v4().simple()));
    let mut bytes = serde_json::to_vec_pretty(state)?;
    bytes.push(b'\n');
    fs::write(&temporary, bytes)
        .with_context(|| format!("cannot write {}", temporary.display()))?;
    crate::platform::replace_file(&temporary, &path)
        .with_context(|| format!("cannot replace {}", path.display()))
}

fn prerequisite_message(step: &str, requirements: &OnboardingRequirements) -> &'static str {
    match step {
        "cloudflare" if !requirements.network_ready => {
            "Configure valid network settings before Cloudflare setup"
        }
        "github" if !requirements.cloudflare_credential_ready => {
            "Validate and save the Cloudflare owner credential before GitHub setup"
        }
        "github" if !requirements.remote_configured => {
            "Finish Cloudflare remote-access provisioning before GitHub setup"
        }
        "workspace" if !requirements.github_credential_ready => {
            "Validate and save the GitHub owner credential before workspace setup"
        }
        "components" if !requirements.workspace_ready => {
            "Choose a writable repository root before component setup"
        }
        "review" | "ready" if !requirements.components_ready => {
            "Install or repair required Developer components before connection verification"
        }
        _ => "Complete the required earlier setup step first",
    }
}

fn apply_with_requirements(
    mut state: OnboardingState,
    mutation: OnboardingMutation,
    requirements: OnboardingRequirements,
) -> Result<OnboardingState> {
    state.requirements = requirements;
    if let Some(step) = mutation.complete_step {
        if !valid_step(&step) {
            bail!("onboarding mutation contains an unknown completed step");
        }
        if step != "review" && !state.requirements.step_ready(&step) {
            bail!("{}", prerequisite_message(&step, &state.requirements));
        }
        if step == "review" && !state.requirements.local_setup_ready() {
            bail!("{}", prerequisite_message("review", &state.requirements));
        }
    }
    if let Some(step) = mutation.step {
        if !valid_step(&step) {
            bail!("onboarding mutation contains an unknown step");
        }
        if !state.requirements.can_enter(&step) {
            bail!("{}", prerequisite_message(&step, &state.requirements));
        }
        state.step = step;
    }
    if let Some(completed) = mutation.completed {
        if completed && !state.requirements.local_setup_ready() {
            bail!("{}", prerequisite_message("ready", &state.requirements));
        }
        state.completed = completed;
        if completed {
            state.step = "ready".into();
        }
    }
    state.completed_steps = derived_completed_steps(&state.requirements, state.completed);
    state.updated_at = now_millis();
    Ok(state)
}

pub(crate) fn apply(config_dir: &Path, mutation: OnboardingMutation) -> Result<OnboardingState> {
    let state = read(config_dir)?;
    let next = apply_with_requirements(state, mutation, requirements(config_dir))?;
    write(config_dir, &next)?;
    read(config_dir)
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_installation_cannot_claim_missing_runtime_prerequisites() {
        let config =
            std::env::temp_dir().join(format!("developer-onboarding-{}", uuid::Uuid::new_v4()));
        let requirements = super::requirements(&config);
        assert!(!requirements.remote_configured);
        assert!(!requirements.github_credential_ready);
        assert!(!requirements.components_ready);
        assert!(!requirements.local_setup_ready());
    }
    use super::*;

    fn state(step: &str) -> OnboardingState {
        OnboardingState {
            schema: 1,
            completed: false,
            step: step.into(),
            completed_steps: BTreeSet::new(),
            updated_at: 1,
            install_path: None,
            requirements: OnboardingRequirements::default(),
        }
    }

    fn ready() -> OnboardingRequirements {
        OnboardingRequirements {
            network_ready: true,
            cloudflare_credential_ready: true,
            remote_configured: true,
            github_credential_ready: true,
            workspace_ready: true,
            components_ready: true,
        }
    }

    #[test]
    fn prerequisites_block_skipping_and_stale_completed_flags() {
        let requirements = OnboardingRequirements {
            network_ready: true,
            ..Default::default()
        };
        let error = apply_with_requirements(
            state("network"),
            OnboardingMutation {
                step: Some("github".into()),
                complete_step: None,
                completed: None,
            },
            requirements,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("Cloudflare"));
    }

    #[test]
    fn stale_remote_configuration_cannot_bypass_missing_cloudflare_credential() {
        let requirements = OnboardingRequirements {
            network_ready: true,
            cloudflare_credential_ready: false,
            remote_configured: true,
            github_credential_ready: true,
            workspace_ready: true,
            components_ready: true,
        };
        assert!(!requirements.local_setup_ready());
        assert!(!requirements.can_enter("github"));
        assert!(!requirements.step_ready("cloudflare"));
        let error = apply_with_requirements(
            state("cloudflare"),
            OnboardingMutation {
                step: Some("github".into()),
                complete_step: None,
                completed: None,
            },
            requirements,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("Cloudflare owner credential"));
    }

    #[test]
    fn full_authority_readiness_allows_ordered_completion() {
        let result = apply_with_requirements(
            state("review"),
            OnboardingMutation {
                step: None,
                complete_step: Some("review".into()),
                completed: Some(true),
            },
            ready(),
        )
        .unwrap();
        assert!(result.completed);
        assert_eq!(result.step, "ready");
        assert_eq!(result.completed_steps.len(), STEPS.len());
        let serialized = serde_json::to_string(&result).unwrap();
        assert!(!serialized.contains("token"));
        assert!(!serialized.contains("password"));
    }

    #[test]
    fn unknown_steps_remain_rejected() {
        assert!(
            apply_with_requirements(
                state("network"),
                OnboardingMutation {
                    step: Some("unknown".into()),
                    complete_step: None,
                    completed: None,
                },
                ready(),
            )
            .is_err()
        );
    }
}
