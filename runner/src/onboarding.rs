//! Resumable, non-secret first-run state shared by Desktop and Online UI.
//!
//! This file is deliberately small: product authorities (projects, execution, components,
//! Cloudflare profiles) own their actual settings. Onboarding records only which presentation
//! step the owner reached and which steps they explicitly completed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

const STATE_FILE: &str = "onboarding.json";
const STEPS: &[&str] = &[
    "workspace",
    "github",
    "components",
    "cloudflare",
    "review",
    "ready",
];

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

fn current_install_path() -> Option<String> {
    std::env::current_exe().ok().and_then(|path| {
        path.parent()
            .map(|parent| parent.to_string_lossy().into_owned())
    })
}

fn initial_state() -> OnboardingState {
    OnboardingState {
        schema: 1,
        completed: false,
        step: "workspace".into(),
        completed_steps: BTreeSet::new(),
        updated_at: now_millis(),
        install_path: current_install_path(),
    }
}

pub(crate) fn read(config_dir: &Path) -> Result<OnboardingState> {
    let path = state_path(config_dir);
    let state = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .with_context(|| format!("{} is invalid", path.display()))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            #[cfg(windows)]
            {
                initial_state()
            }
            #[cfg(not(windows))]
            {
                OnboardingState {
                    schema: 1,
                    completed: true,
                    step: "ready".into(),
                    completed_steps: STEPS.iter().map(|step| (*step).to_owned()).collect(),
                    updated_at: now_millis(),
                    install_path: current_install_path(),
                }
            }
        }
        Err(error) => return Err(error).context("cannot read onboarding state"),
    };
    let mut state = state;
    state.install_path = current_install_path();
    validate(&state)?;
    Ok(state)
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

pub(crate) fn apply(config_dir: &Path, mutation: OnboardingMutation) -> Result<OnboardingState> {
    let mut state = read(config_dir)?;
    if let Some(step) = mutation.complete_step {
        if !valid_step(&step) {
            bail!("onboarding mutation contains an unknown completed step");
        }
        state.completed_steps.insert(step);
    }
    if let Some(step) = mutation.step {
        if !valid_step(&step) {
            bail!("onboarding mutation contains an unknown step");
        }
        state.step = step;
    }
    if let Some(completed) = mutation.completed {
        state.completed = completed;
        if completed {
            state.step = "ready".into();
            state
                .completed_steps
                .extend(STEPS.iter().map(|step| (*step).to_owned()));
        }
    }
    state.updated_at = now_millis();
    write(config_dir, &state)?;
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_resumes_exact_step_and_never_accepts_unknown_steps() {
        let root = std::env::temp_dir().join(format!(
            "developer-onboarding-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        let first = OnboardingState {
            schema: 1,
            completed: false,
            step: "github".into(),
            completed_steps: BTreeSet::from(["workspace".into()]),
            updated_at: 1,
            install_path: None,
        };
        write(&root, &first).unwrap();
        assert_eq!(read(&root).unwrap().step, "github");
        assert!(
            apply(
                &root,
                OnboardingMutation {
                    step: Some("unknown".into()),
                    complete_step: None,
                    completed: None,
                },
            )
            .is_err()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn completing_marks_ready_and_all_steps_without_secret_fields() {
        let root = std::env::temp_dir().join(format!(
            "developer-onboarding-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        write(&root, &initial_state()).unwrap();
        let ready = apply(
            &root,
            OnboardingMutation {
                step: None,
                complete_step: None,
                completed: Some(true),
            },
        )
        .unwrap();
        assert!(ready.completed);
        assert_eq!(ready.step, "ready");
        assert_eq!(ready.completed_steps.len(), STEPS.len());
        let serialized = serde_json::to_string(&ready).unwrap();
        assert!(!serialized.contains("token"));
        assert!(!serialized.contains("password"));
        fs::remove_dir_all(root).unwrap();
    }
}
