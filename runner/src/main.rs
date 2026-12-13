//! The Runner executable: one explicit instance-scoped `serve` process plus the Git credential helper.
//!
//! The Runner has no process-global active installation and no deployment defaults. Both commands
//! requires `--config-dir`; all concrete identity/listener/credential values are read from the
//! one `install.json` and secret files in that directory.

#![allow(dead_code)]

mod activity;
mod agent_lifecycle;
mod artifacts;
mod colab_offload;
mod components;
mod contract;
mod core;
mod digest;
mod engineering;
mod git_rules;
mod events;
mod execution_environment;
mod execution_target;
#[cfg(windows)]
mod generation_host;
mod host_job;
mod turn_resources;
mod lease;
#[cfg(target_os = "linux")]
mod linux_browser;
#[cfg(target_os = "linux")]
mod linux_browser_targets;
#[cfg(target_os = "linux")]
mod linux_components;
#[cfg(target_os = "linux")]
mod linux_server;
mod mcp;
mod mcp_lifecycle;
mod mcp_server;
mod native;
mod network;
mod observability;
mod onboarding;
mod owner_credentials;
mod plan;
mod platform;
mod push;
#[cfg(target_os = "linux")]
mod browser_projection;
#[cfg(target_os = "linux")]
mod preview;
mod readiness;
#[cfg(any(windows, test))]
mod remote_access;
mod repository_history;
mod resource_resolver;
mod retrieval;
mod runner_memory;
mod server;
mod skills;
mod task_bridge;
mod usage;
mod vault;
#[cfg(windows)]
mod windows_console;
#[cfg(windows)]
mod windows_release;
mod repository_policy;
mod workspace;

use std::io::Read as _;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

const SERVE: &str = "serve";
const GIT_CREDENTIAL: &str = "git-credential";
const PURGE_HISTORY: &str = "purge-history";
const CONFIG_DIR: &str = "--config-dir";
const USAGE: &str = "usage: repository-runner serve --config-dir <instance-config-dir> | repository-runner git-credential --config-dir <instance-config-dir> <get|store|erase> | repository-runner purge-history --config-dir <instance-config-dir> --repository <path> [--protect-session <id>]... [--reset-handoff]";

fn main() {
    if let Err(error) = run() {
        eprintln!("runner failed: {error:#}");
        std::process::exit(1);
    }
}

fn arguments_from<I>(arguments: I) -> Result<(String, PathBuf)>
where
    I: IntoIterator<Item = String>,
{
    let mut arguments = arguments.into_iter();
    let command = arguments.next().context(USAGE)?;
    if command != SERVE {
        bail!("unknown command {command:?}. {USAGE}");
    }
    if arguments.next().as_deref() != Some(CONFIG_DIR) {
        bail!("{USAGE}");
    }
    let config_dir = arguments.next().map(PathBuf::from).context(USAGE)?;
    if arguments.next().is_some() {
        bail!("{USAGE}");
    }
    Ok((command, config_dir))
}

fn run() -> Result<()> {
    let mut raw = std::env::args();
    let _program = raw.next();
    let mut arguments = raw.collect::<Vec<_>>();
    #[cfg(target_os = "linux")]
    if linux_server::command(&arguments)? {
        return Ok(());
    }

    if arguments.first().map(String::as_str) == Some("git-rules") {
        return git_rules::command(&arguments);
    }

    if arguments.first().map(String::as_str) == Some(PURGE_HISTORY) {
        arguments.remove(0);
        let mut config_dir: Option<PathBuf> = None;
        let mut repository: Option<PathBuf> = None;
        let mut protected = std::collections::HashSet::<String>::new();
        let mut reset_handoff = false;
        let mut index = 0usize;
        while index < arguments.len() {
            let flag = arguments[index].as_str();
            index += 1;
            if flag == "--reset-handoff" {
                reset_handoff = true;
                continue;
            }
            let value = arguments.get(index).context(USAGE)?;
            match flag {
                CONFIG_DIR => config_dir = Some(PathBuf::from(value)),
                "--repository" => repository = Some(PathBuf::from(value)),
                "--protect-session" => {
                    protected.insert(value.to_owned());
                }
                _ => bail!(USAGE),
            }
            index += 1;
        }
        let config_dir = config_dir.context(USAGE)?;
        let repository = std::fs::canonicalize(repository.context(USAGE)?)
            .context("purge-history repository is unavailable")?;
        let leases = crate::lease::LeaseMap::default();
        let sessions = crate::activity::history_export(&config_dir, &repository)?;
        let total = sessions.len();
        let mut deleted = 0usize;
        let mut protected_existing = 0usize;
        for session in sessions {
            if protected.contains(&session.session_id) {
                protected_existing += 1;
                continue;
            }
            crate::activity::delete(&config_dir, &repository, &leases, &session.session_id)?;
            deleted += 1;
        }

        let semantic_history =
            crate::repository_history::RepositoryHistory::open(&config_dir, &repository)?;
        let mut protected_semantic = Vec::<(String, Option<String>)>::new();
        for session_id in &protected {
            if let Some(conversation) = semantic_history.conversation(session_id)? {
                protected_semantic
                    .push((conversation.conversation_id, conversation.current_turn_id));
            }
        }
        let (semantic_deleted_turns, semantic_deleted_conversations) = semantic_history
            .purge_repository_except_live(&protected_semantic, crate::activity::now())?;
        let handoff_reset = if reset_handoff {
            semantic_history.reset_handoff()?
        } else {
            false
        };

        println!(
            "{}",
            serde_json::json!({
                "repository": repository,
                "legacy_deleted": deleted,
                "legacy_protected": protected_existing,
                "legacy_total": total,
                "semantic_deleted_turns": semantic_deleted_turns,
                "semantic_deleted_conversations": semantic_deleted_conversations,
                "semantic_protected_conversation_id": protected_semantic
                    .first()
                    .map(|(conversation_id, _)| conversation_id),
                "semantic_protected_turn_id": protected_semantic
                    .first()
                    .and_then(|(_, turn_id)| turn_id.as_deref()),
                "handoff_reset": handoff_reset,
            })
        );
        return Ok(());
    }

    if arguments.first().map(String::as_str) == Some("contract-readiness") {
        if arguments.len() != 3 || arguments[1] != "--config-dir" {
            bail!("usage: repository-runner contract-readiness --config-dir <dir>");
        }
        rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))?;
        tokio::runtime::Runtime::new()?.block_on(observability::verify_contract_generation(
            PathBuf::from(&arguments[2]).as_path(),
            contract::RELEASE_VERSION,
            contract::CONTRACT_SHA256,
            contract::MCP_REVISION,
        ))?;
        println!(
            "{}",
            serde_json::json!({"release_version":contract::RELEASE_VERSION,
            "contract_sha256":contract::CONTRACT_SHA256,"mcp_revision":contract::MCP_REVISION})
        );
        return Ok(());
    }
    #[cfg(windows)]
    if generation_host::is_cli(&arguments) {
        return generation_host::run_cli(arguments);
    }
    #[cfg(windows)]
    if agent_lifecycle::is_cli(&arguments) {
        return agent_lifecycle::run_cli(arguments);
    }
    #[cfg(windows)]
    if arguments
        .first()
        .is_some_and(|value| value == platform::WINDOWS_SHELL_HELPER)
    {
        arguments.remove(0);
        return platform::run_shell_helper(arguments);
    }
    #[cfg(windows)]
    if arguments
        .first()
        .is_some_and(|value| value == windows_console::HELPER_COMMAND)
    {
        arguments.remove(0);
        return windows_console::run_helper(arguments);
    }
    if arguments
        .first()
        .is_some_and(|value| value == host_job::HELPER_COMMAND)
    {
        arguments.remove(0);
        rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))?;
        let helper = host_job::helper_arguments(arguments)?;
        let runtime = tokio::runtime::Runtime::new()?;
        return runtime.block_on(host_job::run_helper(helper));
    }

    if arguments
        .first()
        .is_some_and(|value| value == GIT_CREDENTIAL)
    {
        arguments.remove(0);
        if arguments.first().map(String::as_str) != Some(CONFIG_DIR) || arguments.len() != 3 {
            bail!(USAGE);
        }
        let config_dir = PathBuf::from(&arguments[1]);
        let operation = arguments[2].as_str();
        if !matches!(operation, "get" | "store" | "erase") {
            bail!(USAGE);
        }
        if operation != "get" {
            return Ok(());
        }
        let mut request = String::new();
        std::io::stdin().read_to_string(&mut request)?;
        rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))?;
        let runtime = tokio::runtime::Runtime::new()?;
        let response =
            runtime.block_on(observability::github_git_credential(&config_dir, &request))?;
        print!("{response}");
        return Ok(());
    }

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("Rustls crypto provider is already installed"))?;
    let (command, config_dir) = arguments_from(arguments)?;
    #[cfg(windows)]
    crate::resource_resolver::Resolver::new(&config_dir).validate_runner_startup()?;
    let runtime = tokio::runtime::Runtime::new()?;
    match command.as_str() {
        SERVE => runtime.block_on(server::serve(config_dir)),
        _ => unreachable!("arguments validated command"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_requires_one_explicit_config_dir() {
        let parsed = arguments_from([
            "serve".to_string(),
            "--config-dir".to_string(),
            "/tmp/instance".to_string(),
        ])
        .unwrap();
        assert_eq!(
            parsed,
            ("serve".to_string(), PathBuf::from("/tmp/instance"))
        );
        assert!(arguments_from(["serve".to_string()]).is_err());
        assert!(
            arguments_from([
                "serve".to_string(),
                "--config-dir".to_string(),
                "/tmp/a".to_string(),
                "extra".to_string(),
            ])
            .is_err()
        );
    }
}
