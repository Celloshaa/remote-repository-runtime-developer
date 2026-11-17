use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use rmcp::model::{TaskPayload, TaskStatus};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::contract::{
    CloseRepositoryInput, CloseRepositoryOutput, InvokeInput, JsonObject, LiteralTrue,
    ManageExecutionInput, ManageMcpInput, ManageProjectsInput, ManageRunnersInput,
    ManageRunnersOutput, ManageRunnersOutputRunnerRestartRequested,
    ManageRunnersOutputRunnerRestartRequestedKind, ManageWorkspacesInput,
    OpenEphemeralWorkspaceInput, OpenRepositoryInput, OpenRepositoryOutput, QueryHistoryInput,
    QueryHistoryOutput, ReadLogItemInput, ReadLogItemOutput, ToolErrorContentCode,
};
use crate::lease::{self, InsertRefusal, Lease, RepositoryInsert};
use crate::mcp::{self, ToolCall};
use crate::server::Runner;
use crate::{core, core::CoreFailure};

const CAPABILITIES: &str = "capabilities";
const MANAGE_PROJECTS: &str = "manage_projects";
const MANAGE_RUNNERS: &str = "manage_runners";
const MANAGE_ARTIFACTS: &str = "manage_artifacts";
const MANAGE_MCP: &str = "manage_mcp";
const MANAGE_WORKSPACES: &str = "manage_workspaces";
const OPEN_REPOSITORY: &str = "open_repository";
const QUERY_HISTORY: &str = "query_history";
const READ_LOG_ITEM: &str = "read_log_item";
const OPEN_EPHEMERAL_WORKSPACE: &str = "open_ephemeral_workspace";
const RUNNER_MEMORY: &str = "runner_memory";

pub enum Outcome {
    Tool(JsonObject),
    /// Internal cancellation provenance; serialized public result is unchanged.
    Cancelled(JsonObject),
}

tokio::task_local! {
    pub(crate) static POST_TOOL_CORRELATION: Arc<Mutex<Option<Value>>>;
}

fn publish_post_tool_correlation(
    runner: &Runner,
    lease: &Lease,
    session: &crate::activity::Session,
    linked_event_id: &str,
    tool: &str,
) {
    let value = json!({
        "runner": runner.slug,
        "project": lease.project_name,
        "repository": lease.canonical_repository.to_string_lossy(),
        "session_id": session.id,
        "turn_id": session.current_turn_id(),
        "linked_event_id": linked_event_id,
        "tool": tool,
    });
    let _ = POST_TOOL_CORRELATION.try_with(|slot| {
        *slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(value);
    });
}

const INVOKE: &str = "invoke";
const CLOSE_REPOSITORY: &str = "close_repository";

enum InvocationPermit {
    None,
    Foreground(lease::ForegroundPermit),
}

impl InvocationPermit {
    fn keep_alive(&self) {
        match self {
            Self::None => {}
            Self::Foreground(permit) => {
                let _ = permit;
            }
        }
    }
}

fn execution_conflict(conflict: lease::ExecutionConflict, operation: &str) -> Outcome {
    match conflict {
        lease::ExecutionConflict::LeaseClosed => tool_error(
            ToolErrorContentCode::LeaseInvalid,
            "lease is closing or no longer accepts new execution",
        ),
        lease::ExecutionConflict::RepositoryTransition => tool_error(
            ToolErrorContentCode::ExecutionInProgress,
            &format!("repository has a conflicting state transition during {operation}"),
        ),
    }
}

fn routed_runner_mismatch(call: &ToolCall, runner_slug: Option<&str>) -> Option<Outcome> {
    let expected = runner_slug?;
    let Value::String(selected) = call.arguments.get("runner")? else {
        return None;
    };
    (selected != expected).then(|| {
        tool_error(
            ToolErrorContentCode::InvalidConfig,
            "runner routing identity does not match this Runner",
        )
    })
}

pub async fn dispatch_native(
    runner: &Runner,
    call: &ToolCall,
    runner_slug: Option<&str>,
    colab_offload_enabled: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    if let Some(mismatch) = routed_runner_mismatch(call, runner_slug) {
        return Ok(mismatch);
    }
    match call.name.as_str() {
        CAPABILITIES => capabilities(),
        MANAGE_PROJECTS => manage_projects(runner, call, cancellation).await,
        MANAGE_RUNNERS => manage_runners(runner, call),
        MANAGE_ARTIFACTS => manage_artifacts(runner, call).await,
        MANAGE_MCP => manage_mcp(runner, call, cancellation).await,
        MANAGE_WORKSPACES => manage_workspaces(runner, call).await,
        OPEN_REPOSITORY => open_repository(runner, call, runner_slug, cancellation).await,
        QUERY_HISTORY => query_history(runner, call),
        READ_LOG_ITEM => read_log_item(runner, call),
        OPEN_EPHEMERAL_WORKSPACE => {
            open_ephemeral_workspace(runner, call, runner_slug, cancellation).await
        }
        RUNNER_MEMORY => runner_memory(runner, call).await,
        INVOKE => invoke(runner, call, colab_offload_enabled, cancellation).await,
        CLOSE_REPOSITORY => close_repository(runner, call).await,
        _ => Ok(tool_error(
            ToolErrorContentCode::ToolNotFound,
            "public tool is not implemented by the native Runner",
        )),
    }
}

fn capabilities() -> Result<Outcome> {
    let capabilities: Value = serde_json::from_str(crate::contract::CAPABILITY_TAXONOMY_JSON)
        .context("generated Developer capability taxonomy is invalid")?;
    structured(json!({
        "kind":"developer_capabilities",
        "capabilities":capabilities
    }))
}

fn manage_runners(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let input: ManageRunnersInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let ManageRunnersInput::RestartRunner(request) = input else {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "list and diagnose_runner are Edge-owned manage_runners actions",
        ));
    };
    if request.runner != runner.slug {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "restart_runner routing identity does not match this Runner",
        ));
    }
    #[cfg(windows)]
    {
        let (active_repositories, running_jobs) = crate::agent_lifecycle::restart_blockers(runner);
        if active_repositories != 0 || running_jobs != 0 {
            return Ok(tool_error(
                ToolErrorContentCode::ExecutionInProgress,
                &format!(
                    "Runner restart refused because real work is active ({active_repositories} repositories with foreground work, {running_jobs} durable managed jobs). Idle repository access leases do not block restart."
                ),
            ));
        }
        crate::agent_lifecycle::request_desktop_restart(&runner.config_dir)?;
        let output = ManageRunnersOutput::RunnerRestartRequested(
            ManageRunnersOutputRunnerRestartRequested {
                accepted: LiteralTrue,
                kind: ManageRunnersOutputRunnerRestartRequestedKind::RunnerRestartRequested,
                message: "Safe Runner restart accepted; the verified Developer Desktop lifecycle owner is restarting the internal Runner after this response drains. Developer Desktop and Tunnel remain running.".into(),
                runner: runner.slug.clone(),
            },
        );
        structured(output)
    }
    #[cfg(not(windows))]
    Ok(tool_error(
        ToolErrorContentCode::InvalidConfig,
        "restart_runner is supported only by the Windows Developer lifecycle",
    ))
}

async fn manage_projects(
    runner: &Runner,
    call: &ToolCall,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: ManageProjectsInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    if let ManageProjectsInput::Plan(plan) = &input
        && let Some(after) = &plan.after
    {
        return match crate::plan::observe(
            &runner.config_dir,
            &plan.project,
            plan.plan.as_deref(),
            after,
            cancellation,
        )
        .await
        {
            Ok(snapshot) => structured(snapshot),
            Err(error) => Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                &error.to_string(),
            )),
        };
    }
    match core::manage_projects(
        &runner.config_dir,
        input,
        &runner.leases,
        runner.project_transition.as_ref(),
    )
    .await
    {
        Ok(output) => structured(output),
        Err(failure) => core_failure(failure),
    }
}

async fn manage_artifacts(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let mut arguments = call.arguments.clone();
    arguments.remove("runner");
    match crate::artifacts::manage(&runner.config_dir, &arguments) {
        Ok(value) => structured(value),
        Err(error) => Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        )),
    }
}

async fn runner_memory(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let mut arguments = call.arguments.clone();
    arguments.remove("runner");
    let outcome = if arguments.get("action").and_then(Value::as_str) == Some("search") {
        crate::runner_memory::search(&runner.config_dir, &runner.slug, &arguments).await
    } else {
        crate::runner_memory::manage(&runner.config_dir, &runner.slug, &arguments)
    };
    match outcome {
        Ok(value) => structured(value),
        Err(crate::runner_memory::Failure::Invalid(message)) => {
            Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message))
        }
        Err(crate::runner_memory::Failure::Internal(error)) => Err(error),
    }
}

async fn manage_mcp(
    runner: &Runner,
    call: &ToolCall,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: ManageMcpInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }

    let mut operation = serde_json::to_value(&input)
        .context("failed to serialize manage_mcp input")?
        .as_object()
        .cloned()
        .context("manage_mcp input must serialize to an object")?;
    operation.remove("runner");
    let action = operation
        .get("action")
        .and_then(Value::as_str)
        .context("manage_mcp action is missing")?
        .to_string();

    if action == "list" {
        let _transition = match runner.project_transition.try_read() {
            Ok(guard) => guard,
            Err(_) => {
                return Ok(tool_error(
                    ToolErrorContentCode::ExecutionInProgress,
                    "Runner configuration is changing; retry the same manage_mcp action",
                ));
            }
        };
        return match crate::mcp_lifecycle::inventory(&runner.config_dir) {
            Ok(servers) => structured(json!({"kind":"mcp_inventory","servers":servers})),
            Err(error) => Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                &error.to_string(),
            )),
        };
    }

    let name = operation
        .get("name")
        .and_then(Value::as_str)
        .context("manage_mcp name is missing")?
        .to_string();
    let project = operation
        .get("project")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let result = match action.as_str() {
        "install" => {
            let _transition = runner.project_transition.write().await;
            crate::mcp_lifecycle::install_npm(&runner.config_dir, &operation, cancellation).await
        }
        "test" => {
            operation.insert("action".into(), json!("test-mcp"));
            let _transition = match runner.project_transition.try_read() {
                Ok(guard) => guard,
                Err(_) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::ExecutionInProgress,
                        "Runner configuration is changing; retry the same manage_mcp action",
                    ));
                }
            };
            crate::mcp_lifecycle::manage(&runner.config_dir, &project, &operation).await
        }
        "register" => {
            operation.insert("action".into(), json!("add-mcp"));
            let _transition = runner.project_transition.write().await;
            crate::mcp_lifecycle::manage(&runner.config_dir, &project, &operation).await
        }
        "edit" => {
            operation.insert("action".into(), json!("edit-mcp"));
            let _transition = runner.project_transition.write().await;
            crate::mcp_lifecycle::manage(&runner.config_dir, &project, &operation).await
        }
        "enable" => {
            operation.insert("action".into(), json!("enable-mcp"));
            let _transition = runner.project_transition.write().await;
            crate::mcp_lifecycle::manage(&runner.config_dir, &project, &operation).await
        }
        "disable" => {
            operation.insert("action".into(), json!("disable-mcp"));
            let _transition = runner.project_transition.write().await;
            crate::mcp_lifecycle::manage(&runner.config_dir, &project, &operation).await
        }
        "remove" => {
            operation.insert("action".into(), json!("remove-mcp"));
            let _transition = runner.project_transition.write().await;
            crate::mcp_lifecycle::manage(&runner.config_dir, &project, &operation).await
        }
        "repair" | "reinstall" => {
            let _transition = runner.project_transition.write().await;
            let providers = runner
                .leases
                .live_leases()
                .into_iter()
                .flat_map(|lease| lease.runtime.owner_server_names().into_iter())
                .collect::<std::collections::BTreeSet<_>>();
            crate::mcp_lifecycle::repair_or_reinstall(
                &runner.config_dir,
                &name,
                action == "reinstall",
                &providers,
                cancellation,
            )
            .await
        }
        _ => unreachable!("validated manage_mcp action"),
    };

    let result = match result {
        Ok(result) => result,
        Err(error) => {
            let code = if action == "install" {
                ToolErrorContentCode::InstallFailed
            } else {
                ToolErrorContentCode::InvalidConfig
            };
            return Ok(tool_error(code, &error.to_string()));
        }
    };
    let requires_lease_reopen =
        result.changed && !runner.leases.repositories().is_empty() && action != "test";
    let mut response = json!({
        "kind":"mcp_operation",
        "changed":result.changed,
        "requires_lease_reopen":requires_lease_reopen
    });
    if let Some(test) = result.test {
        response["test"] = test;
    }
    if action != "remove" {
        let config = match crate::core::runtime_config::RuntimeConfig::load(&runner.config_dir) {
            Ok(config) => config,
            Err(error) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    &error.to_string(),
                ));
            }
        };
        if let Some(server) = config.servers.get(&name) {
            response["server"] = crate::mcp_lifecycle::safe_inventory(&name, Some(server));
        }
    }
    structured(response)
}

fn workspace_busy(runner: &Runner, workspace: &crate::workspace::Workspace) -> Result<bool> {
    if runner.leases.holds_workspace(&workspace.id) {
        return Ok(true);
    }
    crate::host_job::has_running(&runner.config_dir, &workspace.root)
}

async fn manage_workspaces(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let input: ManageWorkspacesInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let _transition = if matches!(&input, ManageWorkspacesInput::List(_)) {
        None
    } else {
        match runner.project_transition.try_write() {
            Ok(guard) => Some(guard),
            Err(_) => {
                return Ok(tool_error(
                    ToolErrorContentCode::ExecutionInProgress,
                    "Runner configuration is changing; retry the same Workspace action",
                ));
            }
        }
    };
    match input {
        ManageWorkspacesInput::List(_) => match crate::workspace::list(&runner.config_dir) {
            Ok(workspaces) => structured(json!({"kind":"workspace_list","workspaces":workspaces})),
            Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
        },
        ManageWorkspacesInput::Archive(input) => {
            let workspace = input.workspace;
            let target = match crate::workspace::ephemeral_any(&runner.config_dir, &workspace) {
                Ok((workspace, _)) => workspace,
                Err(error) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        &error.to_string(),
                    ));
                }
            };
            match workspace_busy(runner, &target) {
                Ok(true) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::ExecutionInProgress,
                        "workspace has a live lease or managed execution",
                    ));
                }
                Ok(false) => {}
                Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
            match crate::workspace::archive(&runner.config_dir, &workspace) {
                Ok(()) => structured(json!({"kind":"workspace_archived","workspace":workspace})),
                Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
        }
        ManageWorkspacesInput::Delete(input) => {
            let workspace = input.workspace;
            let confirm_workspace = input.confirm_workspace;
            if confirm_workspace != workspace {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "delete requires confirm_workspace to exactly match workspace",
                ));
            }
            let target = match crate::workspace::ephemeral_any(&runner.config_dir, &workspace) {
                Ok((workspace, _)) => workspace,
                Err(error) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        &error.to_string(),
                    ));
                }
            };
            match workspace_busy(runner, &target) {
                Ok(true) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::ExecutionInProgress,
                        "workspace has a live lease or managed execution",
                    ));
                }
                Ok(false) => {}
                Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
            match crate::workspace::delete(&runner.config_dir, &workspace) {
                Ok(()) => structured(json!({"kind":"workspace_deleted","workspace":workspace})),
                Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
        }
        ManageWorkspacesInput::Promote(input) => {
            let workspace = input.workspace;
            let project = input.project;
            let confirm_workspace = input.confirm_workspace;
            if confirm_workspace != workspace {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "promotion requires confirm_workspace to exactly match workspace",
                ));
            }
            let target = match crate::workspace::ephemeral_any(&runner.config_dir, &workspace) {
                Ok((workspace, archived)) if !archived => workspace,
                Ok(_) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        "archived workspace cannot be promoted",
                    ));
                }
                Err(error) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        &error.to_string(),
                    ));
                }
            };
            match workspace_busy(runner, &target) {
                Ok(true) => {
                    return Ok(tool_error(
                        ToolErrorContentCode::ExecutionInProgress,
                        "workspace has a live lease or managed execution",
                    ));
                }
                Ok(false) => {}
                Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
            match core::promote_ephemeral_workspace(&runner.config_dir, &workspace, &project) {
                Ok(snapshot) => structured(json!({
                    "kind":"workspace_promoted",
                    "workspace":workspace,
                    "project":snapshot.project_name,
                    "repository":snapshot.canonical_repository,
                })),
                Err(failure) => core_failure(failure),
            }
        }
    }
}

async fn open_ephemeral_workspace(
    runner: &Runner,
    call: &ToolCall,
    runner_slug: Option<&str>,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: OpenEphemeralWorkspaceInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    if let Some(slug) = runner_slug
        && !lease::is_slug(slug)
    {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "Runner self slug does not satisfy the frozen slug grammar",
        ));
    }

    let project_read = match runner.project_transition.try_read() {
        Ok(guard) => guard,
        Err(_) => {
            return Ok(tool_error(
                ToolErrorContentCode::ExecutionInProgress,
                "Runner configuration is changing; retry this Workspace open and do not create another Workspace",
            ));
        }
    };
    let workspace = match input.workspace.as_deref() {
        Some(id) => match crate::workspace::ephemeral(&runner.config_dir, id) {
            Ok(workspace) => workspace,
            Err(error) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    &error.to_string(),
                ));
            }
        },
        None => {
            match crate::workspace::create_ephemeral(&runner.config_dir, input.title.as_deref()) {
                Ok(workspace) => workspace,
                Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
        }
    };

    if let Some(existing) = runner.leases.get_by_workspace(&workspace.id) {
        if cancellation.is_cancelled() {
            return Ok(tool_error(
                ToolErrorContentCode::InternalError,
                "open_ephemeral_workspace was cancelled by the client",
            ));
        }
        drop(project_read);
        return open_ephemeral_workspace_output(existing);
    }

    if let Err(error) = crate::workspace::preflight_ephemeral_mutation(&workspace) {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        ));
    }
    let build = core::build_runtime(&runner.config_dir, &workspace);
    let built = tokio::select! {
        _ = cancellation.cancelled() => {
            return Ok(tool_error(
                ToolErrorContentCode::InternalError,
                "open_ephemeral_workspace was cancelled by the client",
            ));
        }
        result = build => match result {
            Ok(built) => built,
            Err(failure) => return core_failure(failure),
        }
    };
    if cancellation.is_cancelled() {
        drop(project_read);
        built.runtime.close().await;
        return Ok(tool_error(
            ToolErrorContentCode::InternalError,
            "open_ephemeral_workspace was cancelled by the client",
        ));
    }
    let token = lease::mint(&runner.lease_owner);
    let entry = Arc::new(Lease::new(token, workspace, built.runtime, None));
    if let Err(InsertRefusal::RepositoryInUse) = runner.leases.insert_exclusive(Arc::clone(&entry))
    {
        drop(project_read);
        entry.runtime.close().await;
        if let Some(existing) = runner.leases.get_by_workspace(&entry.workspace.id) {
            return open_ephemeral_workspace_output(existing);
        }
        return Ok(tool_error(
            ToolErrorContentCode::RepositoryInUse,
            "workspace lease changed concurrently during open_ephemeral_workspace",
        ));
    }
    drop(project_read);
    open_ephemeral_workspace_output(entry)
}

fn open_ephemeral_workspace_output(lease: Arc<Lease>) -> Result<Outcome> {
    let tools = match lease.runtime.catalog_output() {
        Ok(tools) => tools,
        Err(failure) => return core_failure(failure),
    };
    let instructions = format!(
        "{}\n\n{}.\n\nWorkspace: durable ephemeral {}. Lease capabilities: {}.",
        crate::engineering::bootstrap_instructions(&lease.project_instructions),
        lease.runtime.execution_instruction(),
        lease.workspace.id,
        lease.runtime.capability_summary()
    );
    structured(json!({
        "lease": lease.token(),
        "workspace": lease.workspace.id,
        "workspace_kind": "ephemeral",
        "root": lease.workspace.root.to_string_lossy(),
        "title": lease.workspace.display_title(),
        "instructions": instructions,
        "skills": [],
        "tools": tools,
    }))
}

fn history_error(error: anyhow::Error) -> Outcome {
    let message = error.to_string();
    let lower = message.to_ascii_lowercase();
    if [
        "cursor",
        "filter",
        "not present",
        "invalid",
        "limit",
        "requires",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        tool_error(ToolErrorContentCode::InvalidConfig, &message)
    } else {
        Outcome::Tool(mcp::internal_tool_error(&error))
    }
}

fn history_limit(
    value: Option<i64>,
    default: usize,
    max: usize,
    label: &str,
) -> std::result::Result<usize, Outcome> {
    let value = value.unwrap_or(default as i64);
    match usize::try_from(value) {
        Ok(value) if (1..=max).contains(&value) => Ok(value),
        _ => Err(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &format!("{label} must be between 1 and {max}"),
        )),
    }
}

fn history_repository_assertion(
    lease: &Lease,
    repository: Option<&str>,
) -> std::result::Result<(), Outcome> {
    let Some(repository) = repository else {
        return Ok(());
    };
    if repository == lease.project_name
        || repository == lease.canonical_repository.to_string_lossy()
    {
        Ok(())
    } else {
        Err(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "query_history repository assertion does not match the live lease repository",
        ))
    }
}

fn repository_history(
    runner: &Runner,
    lease: &Lease,
) -> Result<crate::repository_history::RepositoryHistory> {
    let history = crate::repository_history::RepositoryHistory::open(
        &runner.config_dir,
        &lease.canonical_repository,
    )?;
    if history.is_empty()? {
        let legacy =
            crate::activity::history_export(&runner.config_dir, &lease.canonical_repository)?;
        if !legacy.is_empty() {
            history.import_legacy_activity(&legacy)?;
        }
    }
    Ok(history)
}

fn turn_bundle_value(bundle: crate::repository_history::TurnBundleRecord) -> Result<Value> {
    let user_prompt = bundle
        .turn
        .prompt_bytes
        .map(String::from_utf8)
        .transpose()
        .context("repository history prompt bytes are not UTF-8")?;
    let log_items = bundle
        .log_items
        .into_iter()
        .map(|item| {
            json!({
                "item_id": item.item_id,
                "ordinal": item.ordinal,
                "occurred_at": item.occurred_at,
                "kind": item.kind,
                "summary": item.summary,
                "status": item.status,
                "detail_available": item.detail_sha256.is_some(),
            })
        })
        .collect::<Vec<_>>();
    let artifacts = bundle
        .artifacts
        .into_iter()
        .map(|artifact| {
            json!({
                "artifact_id": artifact.artifact_id,
                "ordinal": artifact.ordinal,
                "created_at": artifact.created_at,
                "label": artifact.label,
                "uri": artifact.uri,
                "stale": artifact.stale,
                "metadata": artifact.metadata,
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "turn_id": bundle.turn.turn_id,
        "session_id": bundle.turn.conversation_id,
        "started_at": bundle.turn.started_at,
        "user_prompt": user_prompt,
        "title": bundle.turn.title,
        "log_items": log_items,
        "artifacts": artifacts,
    }))
}

fn turn_bundle_page_value(
    history: &crate::repository_history::RepositoryHistory,
    cursor: Option<&str>,
    limit: usize,
) -> Result<Value> {
    let cursor = cursor
        .map(crate::repository_history::decode_turn_cursor)
        .transpose()?;
    let (bundles, next) = history.turn_bundle_page(cursor.as_ref(), limit)?;
    let turns = bundles
        .into_iter()
        .map(turn_bundle_value)
        .collect::<Result<Vec<_>>>()?;
    let next_cursor = next
        .as_ref()
        .map(crate::repository_history::encode_turn_cursor)
        .transpose()?;
    Ok(json!({
        "kind": "turn_bundles",
        "turns": turns,
        "next_cursor": next_cursor,
        "has_more": next_cursor.is_some(),
    }))
}

fn query_history(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let input: QueryHistoryInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let Some(lease) = runner.leases.get(&input.lease) else {
        return Ok(lease_not_live());
    };
    let host_session_hash = crate::activity::transport::current_host_session_hash();
    if lease.conversation_conflicts(host_session_hash.as_deref()) {
        return Ok(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "repository lease belongs to another host conversation",
        ));
    }
    if let Err(outcome) = history_repository_assertion(&lease, input.repository.as_deref()) {
        return Ok(outcome);
    }
    let limit = match history_limit(input.limit, 20, 50, "query_history limit") {
        Ok(limit) => limit,
        Err(outcome) => return Ok(outcome),
    };
    let history = match repository_history(runner, &lease) {
        Ok(history) => history,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let value = match turn_bundle_page_value(&history, input.cursor.as_deref(), limit) {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let output: QueryHistoryOutput = serde_json::from_value(value)
        .context("failed to construct query_history TurnBundle output")?;
    structured(output)
}

fn read_log_item(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let input: ReadLogItemInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let Some(lease) = runner.leases.get(&input.lease) else {
        return Ok(lease_not_live());
    };
    let host_session_hash = crate::activity::transport::current_host_session_hash();
    if lease.conversation_conflicts(host_session_hash.as_deref()) {
        return Ok(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "repository lease belongs to another host conversation",
        ));
    }
    if let Err(outcome) = history_repository_assertion(&lease, input.repository.as_deref()) {
        return Ok(outcome);
    }
    let history = match repository_history(runner, &lease) {
        Ok(history) => history,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let detail = match history.log_item_detail(&input.item_id) {
        Ok(Some(detail)) => detail,
        Ok(None) => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "repository log item is unavailable",
            ));
        }
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let value = json!({
        "item_id": detail.item.item_id,
        "turn_id": detail.item.turn_id,
        "ordinal": detail.item.ordinal,
        "occurred_at": detail.item.occurred_at,
        "kind": detail.item.kind,
        "summary": detail.item.summary,
        "status": detail.item.status,
        "detail": detail.detail,
    });
    let output: ReadLogItemOutput =
        serde_json::from_value(value).context("failed to construct read_log_item output")?;
    structured(output)
}

async fn open_repository(
    runner: &Runner,
    call: &ToolCall,
    runner_slug: Option<&str>,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: OpenRepositoryInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    if let Some(slug) = runner_slug
        && !lease::is_slug(slug)
    {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "Runner self slug does not satisfy the frozen slug grammar",
        ));
    }

    let project_read = match runner.project_transition.try_read() {
        Ok(guard) => guard,
        Err(_) => {
            return Ok(tool_error(
                ToolErrorContentCode::ExecutionInProgress,
                "Runner configuration is changing; retry this open_repository call and do not switch to an Ephemeral Workspace",
            ));
        }
    };
    let snapshot = match core::resolve_repository(&runner.config_dir, &input.repository) {
        Ok(snapshot) => snapshot,
        Err(failure) => return core_failure(failure),
    };
    let workspace = match crate::workspace::repository(
        &runner.config_dir,
        &snapshot.project_name,
        &snapshot.canonical_repository,
    ) {
        Ok(workspace) => workspace,
        Err(error) => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                &error.to_string(),
            ));
        }
    };
    let conversation_owner_hash = crate::activity::transport::current_host_session_hash();
    if let Some(existing) = runner.leases.get_by_repository_for_conversation(
        &snapshot.canonical_repository,
        conversation_owner_hash.as_deref(),
    ) {
        if cancellation.is_cancelled() {
            return Ok(tool_error(
                ToolErrorContentCode::InternalError,
                "open_repository was cancelled by the client",
            ));
        }
        drop(project_read);
        return open_repository_output(
            runner,
            existing,
            input.work_title.as_deref(),
            input.work_objective.as_deref(),
        );
    }

    let build = core::build_runtime(&runner.config_dir, &workspace);
    let built = tokio::select! {
        _ = cancellation.cancelled() => {
            return Ok(tool_error(
                ToolErrorContentCode::InternalError,
                "open_repository was cancelled by the client",
            ));
        }
        result = build => match result {
            Ok(built) => built,
            Err(failure) => return core_failure(failure),
        }
    };
    if cancellation.is_cancelled() {
        drop(project_read);
        built.runtime.close().await;
        return Ok(tool_error(
            ToolErrorContentCode::InternalError,
            "open_repository was cancelled by the client",
        ));
    }
    let token = lease::mint(&runner.lease_owner);
    let entry = Arc::new(Lease::new(
        token,
        workspace,
        built.runtime,
        conversation_owner_hash.clone(),
    ));
    match runner.leases.insert_repository(Arc::clone(&entry)) {
        RepositoryInsert::Inserted => {}
        RepositoryInsert::Existing(existing) => {
            drop(project_read);
            entry.runtime.close().await;
            return open_repository_output(
                runner,
                existing,
                input.work_title.as_deref(),
                input.work_objective.as_deref(),
            );
        }
    }

    drop(project_read);
    open_repository_output(
        runner,
        entry,
        input.work_title.as_deref(),
        input.work_objective.as_deref(),
    )
}

fn running_jobs(lease: &Lease) -> Result<Vec<Value>> {
    Ok(
        crate::host_job::running_jobs(lease.runtime.config_dir(), &lease.canonical_repository)?
            .into_iter()
            .map(|job| {
                json!({
                    "operation_ref": format!("job:{}", job.job_id),
                    "job_id": job.job_id,
                    "status": "running",
                    "started_at": job.started_at,
                    "result_available": false,
                    "output_via": "manage_execution output",
                })
            })
            .collect(),
    )
}

fn bridged_task_awareness_debts(lease: &Lease) -> Result<Vec<Value>> {
    crate::task_bridge::reconcile_stale(lease.runtime.config_dir(), &lease.canonical_repository)?;
    Ok(crate::task_bridge::pending_awareness(
        lease.runtime.config_dir(),
        &lease.canonical_repository,
    )?
    .into_iter()
    .map(|record| {
        let status = serde_json::to_value(record.task.status())
            .unwrap_or_else(|_| Value::String("unknown".into()));
        let result_available = matches!(
            record.task.payload,
            rmcp::model::TaskPayload::Completed { .. }
        );
        let input_required = record.task.status() == rmcp::model::TaskStatus::InputRequired;
        json!({
            "operation_ref": crate::task_bridge::operation_ref(&record),
            "provider": record.provider,
            "status": status,
            "result_available": result_available,
            "input_required": input_required,
            "acknowledgement": "pending"
        })
    })
    .collect())
}

fn live_execution_awareness(lease: &Lease) -> Result<Option<JsonObject>> {
    let jobs = running_jobs(lease)?;
    let bridged_tasks = bridged_task_awareness_debts(lease)?;
    if jobs.is_empty() && bridged_tasks.is_empty() {
        return Ok(None);
    }
    Ok(json!({
        "managed_jobs": jobs,
        "bridged_tasks": bridged_tasks,
    })
    .as_object()
    .cloned())
}

fn current_work_session(lease: &Arc<Lease>) -> Arc<crate::activity::Session> {
    let current = lease
        .current_session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let Some(current) = current else {
        return Arc::clone(&lease.activity);
    };
    lease
        .sessions
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&current)
        .cloned()
        .unwrap_or_else(|| Arc::clone(&lease.activity))
}

fn resolve_work_session(
    lease: &Arc<Lease>,
    requested: Option<&str>,
) -> std::result::Result<Arc<crate::activity::Session>, Outcome> {
    let Some(id) = requested else {
        return Ok(current_work_session(lease));
    };
    if id == lease.activity.id {
        return Ok(Arc::clone(&lease.activity));
    }
    lease
        .sessions
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(id)
        .cloned()
        .ok_or_else(|| {
            tool_error(
                ToolErrorContentCode::SessionMismatch,
                "work_session is stale, unknown, or belongs to another repository lease; reopen the repository and use the returned work_session",
            )
        })
}

fn open_access_session(
    lease: &Arc<Lease>,
    title: Option<&str>,
    objective: Option<&str>,
) -> Result<Arc<crate::activity::Session>> {
    let title = title.map(str::trim);
    if title.is_some_and(|title| title.is_empty() || title.chars().any(char::is_control)) {
        anyhow::bail!(
            "work_title must be non-empty human-readable text without control characters"
        );
    }

    let current_id = lease
        .current_session
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let session = if let Some(current_id) = current_id {
        lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&current_id)
            .cloned()
            .unwrap_or_else(|| Arc::clone(&lease.activity))
    } else {
        let session = Arc::new(match title {
            Some(title) => crate::activity::Session::titled(title.to_owned()),
            None => crate::activity::Session::new(),
        });
        lease
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(session.id.clone(), Arc::clone(&session));
        *lease
            .current_session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(session.id.clone());
        session
    };

    lease.set_pending_turn(title.map(str::to_owned), objective.map(str::to_owned));
    Ok(session)
}

fn activate_work_session(
    runner: &Runner,
    lease: &Arc<Lease>,
    session: &Arc<crate::activity::Session>,
    ingress: Option<&crate::activity::transport::TurnIngress>,
) -> Result<()> {
    let history = repository_history(runner, lease)?;
    history.ensure_conversation(&session.id, session.started_at, "host")?;

    let pending = lease.take_pending_turn();
    let (title, objective) = pending
        .as_ref()
        .map(|(title, objective)| (title.as_deref(), objective.as_deref()))
        .unwrap_or((None, None));

    let turn = if let Some(ingress) = ingress {
        Some(
            history
                .ensure_turn(
                    &session.id,
                    Some(&ingress.host_turn_hash),
                    ingress.prompt_bytes.as_deref(),
                    crate::activity::now(),
                    title,
                )?
                .0,
        )
    } else if pending.is_some() || session.current_turn_id().is_none() {
        Some(
            history
                .ensure_turn(&session.id, None, None, crate::activity::now(), title)?
                .0,
        )
    } else {
        None
    };

    if let Some(turn) = turn
        && (session.current_turn_id().as_deref() != Some(turn.turn_id.as_str())
            || objective.is_some())
    {
        session.resume_turn(turn.turn_id, objective.map(str::to_owned))?;
    }
    Ok(())
}

fn open_repository_output(
    runner: &Runner,
    lease: Arc<Lease>,
    work_title: Option<&str>,
    work_objective: Option<&str>,
) -> Result<Outcome> {
    let tools = match lease.runtime.catalog_output() {
        Ok(tools) => tools,
        Err(failure) => return core_failure(failure),
    };
    let session = match open_access_session(&lease, work_title, work_objective) {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let history = match repository_history(runner, &lease) {
        Ok(history) => history,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    if let Err(error) = history.ensure_conversation(&session.id, session.started_at, "host") {
        return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
    }
    let handoff = match history.handoff() {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let mut history_value = match turn_bundle_page_value(&history, None, 20) {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    if let Some(history_object) = history_value.as_object_mut() {
        history_object.remove("kind");
    }
    let live_execution = match live_execution_awareness(&lease) {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let instructions = format!(
        "{}\n\n{}.\n\nLease capabilities: {}. Access Session: {}. open_repository itself creates no semantic Turn. Repository history is the compact TurnBundle stream returned here and paged with query_history; use read_log_item only to expand one row's real redacted detail. Every invoke and close_repository must carry the complete current Repository Handoff Snapshot v1 (RHS-1): goal, current_state, completed, next_actions, blockers, verification, changed_areas, and relevant_artifacts. RHS-1 replaces the current snapshot; never paste the chronological tool log into it. Exact user prompt bytes are persisted only when the host supplies explicit turn ingress metadata and are never reconstructed. When this current interaction is finished and no further call or durable-job observation is needed, close_repository before the final response even if repository work remains pending for a later turn.",
        crate::engineering::bootstrap_instructions(&lease.project_instructions),
        lease.runtime.execution_instruction(),
        lease.runtime.capability_summary(),
        session.id,
    );

    let value = json!({
        "handoff": handoff,
        "history": history_value,
        "instructions": instructions,
        "lease": lease.token(),
        "live_execution": live_execution,
        "project": lease.project_name,
        "repository": lease.canonical_repository.to_string_lossy(),
        "session_id": session.id,
        "skills": [],
        "tools": tools,
        "turn_id": Value::Null,
        "work_objective": work_objective,
        "work_session": session.id,
        "work_title": work_title.map(str::to_owned).or_else(|| session.title.clone()),
        "workspace": lease.workspace.id,
        "workspace_kind": "repository",
    });
    let output: OpenRepositoryOutput =
        serde_json::from_value(value).context("failed to construct open_repository R7 output")?;
    structured(output)
}

fn replace_repository_handoff<T: Serialize>(
    runner: &Runner,
    lease: &Lease,
    handoff: &T,
) -> std::result::Result<(), Outcome> {
    let history = repository_history(runner, lease)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    let value = serde_json::to_value(handoff).map_err(|error| {
        Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
            "failed to serialize RHS-1 handoff: {error}"
        )))
    })?;
    history
        .replace_handoff(&value, crate::activity::now())
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    lease.activity.changed.notify_waiters();
    Ok(())
}

fn apply_invoke_handoff(
    runner: &Runner,
    lease: &Lease,
    input: &InvokeInput,
) -> std::result::Result<(), Outcome> {
    replace_repository_handoff(runner, lease, &input.handoff)
}

fn apply_close_handoff(
    runner: &Runner,
    lease: &Lease,
    input: &CloseRepositoryInput,
) -> std::result::Result<(), Outcome> {
    replace_repository_handoff(runner, lease, &input.handoff)
}

fn history_log_kind(tool: &str) -> &'static str {
    if tool.starts_with("octofs__view") || tool.starts_with("octofs__extract") {
        "viewed"
    } else if tool.starts_with("octofs__text_editor") || tool.starts_with("octofs__batch_edit") {
        "edited"
    } else if tool == "shell" || tool == "manage_execution" {
        "ran"
    } else if tool.contains("verify") || tool.contains("test") {
        "verified"
    } else {
        "called"
    }
}

fn history_log_detail(input: &InvokeInput, result: &Result<Outcome>) -> Value {
    if input.tool == "manage_credentials" {
        return json!({
            "tool": input.tool,
            "arguments": {"redacted": "credential operation"},
            "result": {"redacted": "credential operation"},
        });
    }
    let result = match result {
        Ok(Outcome::Tool(value)) | Ok(Outcome::Cancelled(value)) => {
            crate::activity::transport::redact_value(Value::Object(value.clone()))
        }
        Err(_) => json!({"error": "internal execution error"}),
    };
    json!({
        "tool": input.tool,
        "arguments": crate::activity::transport::redact_value(Value::Object(input.arguments.clone())),
        "result": result,
    })
}

fn append_history_log(
    runner: &Runner,
    lease: &Lease,
    session: &crate::activity::Session,
    linked_event_id: &str,
    input: &InvokeInput,
    result: &Result<Outcome>,
) {
    let Some(turn_id) = session.current_turn_id() else {
        return;
    };
    let status = match result {
        Ok(Outcome::Cancelled(_)) => "cancelled",
        Ok(Outcome::Tool(value)) if value.get("isError").and_then(Value::as_bool) == Some(true) => {
            "failed"
        }
        Ok(Outcome::Tool(_)) => "success",
        Err(_) => "failed",
    };
    let kind = history_log_kind(&input.tool);
    let detail = history_log_detail(input, result);
    let write = repository_history(runner, lease).and_then(|history| {
        history.append_log_item_auto(crate::repository_history::AutoLogItemWrite {
            item_id: linked_event_id,
            turn_id: &turn_id,
            occurred_at: crate::activity::now(),
            kind,
            summary: &format!("{} · {kind}", input.tool),
            status: Some(status),
            detail: Some(&detail),
        })
    });
    if write.is_err() {
        session.mark_degraded();
    } else {
        session.changed.notify_waiters();
    }
}

async fn invoke(
    runner: &Runner,
    call: &ToolCall,
    colab_offload_enabled: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: InvokeInput = match invoke_input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let Some(lease) = runner.leases.get(&input.lease) else {
        return Ok(lease_not_live());
    };
    let host_session_hash = crate::activity::transport::current_host_session_hash();
    if lease.conversation_conflicts(host_session_hash.as_deref()) {
        return Ok(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "repository lease belongs to another host conversation",
        ));
    }
    let session = match resolve_work_session(&lease, input.work_session.as_deref()) {
        Ok(session) => session,
        Err(outcome) => return Ok(outcome),
    };

    let turn_ingress = match crate::activity::transport::current_turn_ingress() {
        Ok(ingress) => ingress,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(outcome) = apply_invoke_handoff(runner, &lease, &input) {
        return Ok(outcome);
    }
    let read_only = match crate::activity::ACTIVE_SESSION
        .scope(
            session.clone(),
            lease
                .runtime
                .invocation_is_read_only(&input.tool, &input.arguments, cancellation),
        )
        .await
    {
        Ok(value) => value,
        Err(failure) => return core_failure(failure),
    };
    if read_only {
        if let Err(error) = activate_work_session(runner, &lease, &session, turn_ingress.as_ref()) {
            return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
        }
        let linked_event_id = Uuid::new_v4().to_string();
        publish_post_tool_correlation(runner, &lease, &session, &linked_event_id, &input.tool);
        return crate::activity::ACTIVE_SESSION
            .scope(session.clone(), async {
                let result =
                    invoke_leased(runner, &lease, &input, colab_offload_enabled, cancellation)
                        .await;
                append_history_log(runner, &lease, &session, &linked_event_id, &input, &result);
                result
            })
            .await;
    }

    if let Err(error) = crate::workspace::preflight_ephemeral_mutation(&lease.workspace) {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        ));
    }
    let durable_job_running =
        match crate::host_job::has_running(lease.runtime.config_dir(), &lease.canonical_repository)
        {
            Ok(value) => value,
            Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
        };
    let _work_claim = match runner
        .leases
        .enter_repository_work(&lease, durable_job_running)
    {
        Ok(permit) => permit,
        Err(crate::lease::WorkClaimFailure::Busy) => {
            return Ok(tool_error(
                ToolErrorContentCode::RepositoryWorkBusy,
                "repository has active work in another session; continue after the active call or durable job finishes",
            ));
        }
        Err(crate::lease::WorkClaimFailure::Superseded) => {
            return Ok(tool_error(
                ToolErrorContentCode::RepositoryWorkSuperseded,
                "this repository work claim was superseded by a newer session; close and reopen the repository before starting more work",
            ));
        }
    };
    if let Err(error) = activate_work_session(runner, &lease, &session, turn_ingress.as_ref()) {
        return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
    }
    let linked_event_id = Uuid::new_v4().to_string();
    publish_post_tool_correlation(runner, &lease, &session, &linked_event_id, &input.tool);
    crate::activity::ACTIVE_SESSION
        .scope(session.clone(), async {
            let provider_request = json!({
                "tool": &input.tool,
                "arguments": &input.arguments,
            });
            crate::activity::transport::record(
                crate::activity::transport::Phase::ProviderRunning,
                Some(&provider_request),
                Some(&input.tool),
            );
            let result =
                invoke_leased(runner, &lease, &input, colab_offload_enabled, cancellation).await;
            let (transport_phase, provider_response) = match &result {
                Ok(Outcome::Cancelled(value)) => (
                    crate::activity::transport::Phase::Cancelled,
                    Some(Value::Object(value.clone())),
                ),
                Ok(Outcome::Tool(value))
                    if value.get("isError").and_then(Value::as_bool) != Some(true) =>
                {
                    (
                        crate::activity::transport::Phase::ProviderCompleted,
                        Some(Value::Object(value.clone())),
                    )
                }
                Ok(Outcome::Tool(value)) => (
                    crate::activity::transport::Phase::ProviderFailed,
                    Some(Value::Object(value.clone())),
                ),
                Err(_) => (crate::activity::transport::Phase::ProviderFailed, None),
            };
            crate::activity::transport::record(
                transport_phase,
                provider_response.as_ref(),
                Some(&input.tool),
            );
            append_history_log(runner, &lease, &session, &linked_event_id, &input, &result);
            result
        })
        .await
}

async fn invoke_leased(
    runner: &Runner,
    lease: &Arc<Lease>,
    input: &InvokeInput,
    colab_offload_enabled: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    if !lease.runtime.contains(&input.tool) {
        return Ok(tool_error(
            ToolErrorContentCode::ToolNotFound,
            "tool is not present in this lease's immutable catalog",
        ));
    }
    if input.tool == crate::runner_memory::TOOL_NAME {
        let arguments = input.arguments.clone();
        let outcome = if arguments.get("action").and_then(Value::as_str) == Some("search") {
            crate::runner_memory::search(&runner.config_dir, &runner.slug, &arguments).await
        } else {
            crate::runner_memory::manage(&runner.config_dir, &runner.slug, &arguments)
        };
        return match outcome {
            Ok(value) => structured(value),
            Err(crate::runner_memory::Failure::Invalid(message)) => {
                Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message))
            }
            Err(crate::runner_memory::Failure::Internal(error)) => Err(error),
        };
    }
    if input.tool == core::EXECUTION_TOOL_NAME {
        return manage_execution(
            runner,
            Arc::clone(lease),
            input,
            colab_offload_enabled,
            cancellation,
        )
        .await;
    }

    let execution = if input.tool == "manage_skills" {
        InvocationPermit::None
    } else {
        match lease.execution.enter_foreground() {
            Ok(permit) => InvocationPermit::Foreground(permit),
            Err(conflict) => return Ok(execution_conflict(conflict, "invoke")),
        }
    };

    if !runner.leases.contains_lease(lease) {
        return Ok(lease_not_live());
    }

    execution.keep_alive();
    // Reuse the existing project transition boundary for capability membership changes.
    let _configuration = if input.tool == "manage_skills" {
        Some(runner.project_transition.write().await)
    } else {
        None
    };
    execute(lease.as_ref(), input, cancellation).await
}

fn current_managed_job_correlation() -> Option<crate::host_job::ToolCorrelation> {
    POST_TOOL_CORRELATION
        .try_with(|slot| {
            let guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let value = guard.as_ref()?;
            Some(crate::host_job::ToolCorrelation {
                session_id: value.get("session_id")?.as_str()?.to_owned(),
                turn_id: value
                    .get("turn_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                linked_event_id: value.get("linked_event_id")?.as_str()?.to_owned(),
            })
        })
        .ok()
        .flatten()
}

fn managed_execution_wait_timeout(timeout_secs: i64) -> Option<Duration> {
    u64::try_from(timeout_secs)
        .ok()
        .filter(|value| *value > 0)
        .map(Duration::from_secs)
}

fn acknowledge_terminal_output(lease: &Lease, job_id: &str, done: bool) -> Result<()> {
    if done {
        crate::host_job::mark_terminal_delivered(
            lease.runtime.config_dir(),
            &lease.canonical_repository,
            job_id,
        )?;
    }
    Ok(())
}

enum ManagedExecutionRef<'a> {
    Job(&'a str),
    Bridge(&'a str),
}

fn managed_execution_ref(value: &str) -> Option<ManagedExecutionRef<'_>> {
    if let Some(job_id) = value.strip_prefix("job:").filter(|value| !value.is_empty()) {
        return Some(ManagedExecutionRef::Job(job_id));
    }
    crate::task_bridge::bridge_id(value).map(ManagedExecutionRef::Bridge)
}

fn bridge_execution_outcome(record: &crate::task_bridge::BridgeRecord) -> Result<Outcome> {
    let operation_ref = crate::task_bridge::operation_ref(record);
    let state = match record.task.status() {
        TaskStatus::Working => "working",
        TaskStatus::InputRequired => "input_required",
        TaskStatus::Completed => "complete",
        TaskStatus::Failed => "failed",
        TaskStatus::Cancelled => "cancelled",
        _ => "unknown",
    };
    structured(json!({
        "state": state,
        "operation_ref": operation_ref,
        "provider": record.provider,
        "task": record.task,
    }))
}

fn acknowledge_bridge_observation(
    lease: &Lease,
    record: &crate::task_bridge::BridgeRecord,
) -> Result<()> {
    if record.task.status() != TaskStatus::Working {
        crate::task_bridge::mark_delivered(
            lease.runtime.config_dir(),
            &lease.canonical_repository,
            &record.bridge_id,
        )?;
    }
    Ok(())
}

fn bridge_record(
    lease: &Lease,
    bridge_id: &str,
) -> Result<Option<crate::task_bridge::BridgeRecord>> {
    crate::task_bridge::get(
        lease.runtime.config_dir(),
        &lease.canonical_repository,
        bridge_id,
    )
}

async fn managed_bridge_wait(
    lease: &Lease,
    bridge_id: &str,
    timeout: Duration,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let deadline = tokio::time::Instant::now()
        .checked_add(timeout)
        .context("manage_execution wait timeout exceeds the platform clock range")?;
    loop {
        let Some(record) = bridge_record(lease, bridge_id)? else {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "manage_execution operation_ref is unknown",
            ));
        };
        if record.task.status() != TaskStatus::Working {
            acknowledge_bridge_observation(lease, &record)?;
            return bridge_execution_outcome(&record);
        }
        tokio::select! {
            result = crate::task_bridge::wait_change(
                lease.runtime.config_dir(),
                &lease.canonical_repository,
                bridge_id,
            ) => {
                if let Err(error) = result {
                    return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
                }
            }
            _ = tokio::time::sleep_until(deadline) => return bridge_execution_outcome(&record),
            _ = cancellation.cancelled() => {
                return Ok(cancelled(
                    "manage_execution wait was cancelled; asynchronous work continues",
                ));
            }
        }
    }
}

fn child_execution_failure_outcome(error: CoreFailure) -> Outcome {
    match error {
        CoreFailure::Cancelled => cancelled("child MCP operation was cancelled"),
        CoreFailure::Tool {
            code,
            message,
            details,
        } => Outcome::Tool(mcp::tool_error_result(code, &message, details)),
        CoreFailure::Internal(error) => Outcome::Tool(mcp::internal_tool_error(&error)),
    }
}

async fn manage_execution(
    runner: &Runner,
    lease: Arc<Lease>,
    invoke: &InvokeInput,
    colab_offload_enabled: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let action: ManageExecutionInput =
        match serde_json::from_value(Value::Object(invoke.arguments.clone())) {
            Ok(action) => action,
            Err(error) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    &error.to_string(),
                ));
            }
        };
    if let Err(message) = action.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }

    match action {
        ManageExecutionInput::Status(status) => {
            let offset = match status.offset {
                Some(value) => match usize::try_from(value) {
                    Ok(value) => value,
                    Err(_) => {
                        return Ok(tool_error(
                            ToolErrorContentCode::InvalidConfig,
                            "manage_execution status offset must be >= 0",
                        ));
                    }
                },
                None => 0,
            };
            let limit = match status.limit {
                Some(value) => match usize::try_from(value) {
                    Ok(value) if (1..=50).contains(&value) => value,
                    _ => {
                        return Ok(tool_error(
                            ToolErrorContentCode::InvalidConfig,
                            "manage_execution status limit must be between 1 and 50",
                        ));
                    }
                },
                None => 10,
            };
            managed_execution_status(lease.as_ref(), offset, limit)
        }
        ManageExecutionInput::Wait(wait) => {
            let Some(timeout) = managed_execution_wait_timeout(wait.timeout_secs) else {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution wait timeout_secs must be positive",
                ));
            };
            match managed_execution_ref(&wait.operation_ref) {
                Some(ManagedExecutionRef::Job(job_id)) => {
                    managed_execution_wait(lease.as_ref(), job_id, timeout, cancellation).await
                }
                Some(ManagedExecutionRef::Bridge(bridge_id)) => {
                    managed_bridge_wait(lease.as_ref(), bridge_id, timeout, cancellation).await
                }
                None => Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution operation_ref must start with job: or bridge:",
                )),
            }
        }
        ManageExecutionInput::Output(output) => {
            match managed_execution_ref(&output.operation_ref) {
                Some(ManagedExecutionRef::Bridge(bridge_id)) => {
                    let Some(record) = bridge_record(lease.as_ref(), bridge_id)? else {
                        return Ok(tool_error(
                            ToolErrorContentCode::InvalidConfig,
                            "manage_execution operation_ref is unknown",
                        ));
                    };
                    acknowledge_bridge_observation(lease.as_ref(), &record)?;
                    bridge_execution_outcome(&record)
                }
                Some(ManagedExecutionRef::Job(job_id)) => {
                    let offset = match output.offset {
                        Some(value) => match u64::try_from(value) {
                            Ok(value) => value,
                            Err(_) => {
                                return Ok(tool_error(
                                    ToolErrorContentCode::InvalidConfig,
                                    "manage_execution output offset must be >= 0",
                                ));
                            }
                        },
                        None => 0,
                    };
                    let max_bytes = match output.max_bytes {
                        Some(value) => match usize::try_from(value) {
                            Ok(value) if (1..=65_536).contains(&value) => value,
                            _ => {
                                return Ok(tool_error(
                                    ToolErrorContentCode::InvalidConfig,
                                    "manage_execution output max_bytes must be between 1 and 65536",
                                ));
                            }
                        },
                        None => 16_384,
                    };
                    let running = match crate::host_job::status(
                        lease.runtime.config_dir(),
                        &lease.canonical_repository,
                        job_id,
                    ) {
                        Ok(Some(crate::host_job::Status::Running { .. })) => true,
                        Ok(Some(crate::host_job::Status::Complete { .. })) => false,
                        Ok(Some(crate::host_job::Status::Idle)) | Ok(None) => {
                            return Ok(tool_error(
                                ToolErrorContentCode::InvalidConfig,
                                "manage_execution operation_ref is unknown",
                            ));
                        }
                        Err(error) => {
                            return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
                        }
                    };
                    match crate::host_job::read_log_with_limit(
                        lease.runtime.config_dir(),
                        &lease.canonical_repository,
                        job_id,
                        offset,
                        max_bytes,
                    ) {
                        Ok(Some(chunk)) => {
                            let done = !running && chunk.at_end;
                            if let Err(error) =
                                acknowledge_terminal_output(lease.as_ref(), job_id, done)
                            {
                                return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
                            }
                            structured(serde_json::json!({
                                "state": "output",
                                "operation_ref": output.operation_ref,
                                "offset": chunk.offset,
                                "next_offset": chunk.next_offset,
                                "done": done,
                                "output": chunk.data,
                            }))
                        }
                        Ok(None) => Ok(tool_error(
                            ToolErrorContentCode::InvalidConfig,
                            "manage_execution operation_ref is unknown",
                        )),
                        Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
                    }
                }
                None => Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution operation_ref must start with job: or bridge:",
                )),
            }
        }
        ManageExecutionInput::Stop(stop) => match managed_execution_ref(&stop.operation_ref) {
            Some(ManagedExecutionRef::Job(job_id)) => {
                match crate::host_job::request_stop(
                    lease.runtime.config_dir(),
                    &lease.canonical_repository,
                    job_id,
                ) {
                    Ok(Some(status)) => managed_execution_outcome(status),
                    Ok(None) => Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        "manage_execution operation_ref is unknown",
                    )),
                    Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
                }
            }
            Some(ManagedExecutionRef::Bridge(bridge_id)) => {
                let Some(record) = bridge_record(lease.as_ref(), bridge_id)? else {
                    return Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        "manage_execution operation_ref is unknown",
                    ));
                };
                if record.task.status().is_terminal() {
                    acknowledge_bridge_observation(lease.as_ref(), &record)?;
                    return bridge_execution_outcome(&record);
                }
                match lease
                    .runtime
                    .cancel_child_task(&record.provider, &record.downstream_task_id, cancellation)
                    .await
                {
                    Ok(()) => structured(json!({
                        "state": "cancelling",
                        "operation_ref": stop.operation_ref,
                        "provider": record.provider,
                    })),
                    Err(error) => Ok(child_execution_failure_outcome(error)),
                }
            }
            None => Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "manage_execution operation_ref must start with job: or bridge:",
            )),
        },
        ManageExecutionInput::Update(update) => {
            let Some(ManagedExecutionRef::Bridge(bridge_id)) =
                managed_execution_ref(&update.operation_ref)
            else {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution update requires a bridge: operation_ref",
                ));
            };
            let Some(record) = bridge_record(lease.as_ref(), bridge_id)? else {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution operation_ref is unknown",
                ));
            };
            let TaskPayload::InputRequired { input_requests } = &record.task.payload else {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution update requires input_required child work",
                ));
            };
            let expected = input_requests
                .keys()
                .collect::<std::collections::BTreeSet<_>>();
            let supplied = update
                .input_responses
                .keys()
                .collect::<std::collections::BTreeSet<_>>();
            if expected != supplied {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution update responses must match outstanding input request keys exactly",
                ));
            }
            match lease
                .runtime
                .update_child_task(
                    &record.provider,
                    &record.downstream_task_id,
                    update.input_responses.into_iter().collect(),
                    cancellation,
                )
                .await
            {
                Ok(()) => structured(json!({
                    "state": "updating",
                    "operation_ref": update.operation_ref,
                    "provider": record.provider,
                })),
                Err(error) => Ok(child_execution_failure_outcome(error)),
            }
        }
        ManageExecutionInput::Run(run) => {
            let timeout_secs = match run.timeout_secs {
                Some(value) => match u64::try_from(value) {
                    Ok(value) if value > 0 => value,
                    _ => {
                        return Ok(tool_error(
                            ToolErrorContentCode::InvalidConfig,
                            "manage_execution run timeout_secs must be positive when supplied",
                        ));
                    }
                },
                None => 0,
            };
            if runner.leases.get(&invoke.lease).is_none() {
                return Ok(lease_not_live());
            }
            match crate::host_job::start_with_correlation(
                lease.runtime.config_dir(),
                &lease.canonical_repository,
                lease.runtime.execution_target(),
                &run.command,
                timeout_secs,
                colab_offload_enabled,
                run.idempotency_key.as_deref(),
                current_managed_job_correlation(),
            ) {
                Ok(crate::host_job::Start::Started { job }) => {
                    // Job creation is itself an owner-state change. Wake the existing shared
                    // observer path directly so idle reconciliation never needs a polling timer.
                    lease.activity.changed.notify_waiters();
                    managed_execution_outcome(crate::host_job::Status::Running { job })
                }
                Ok(crate::host_job::Start::Existing { status }) => {
                    managed_execution_outcome(status)
                }
                Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            }
        }
    }
}

pub(crate) fn managed_execution_classification(state: &str) -> &'static str {
    match state {
        "completed" => "managed_execution_success",
        "failed" => "source_build_failure",
        "cancelled" => "managed_execution_cancelled",
        "timed_out" => "managed_execution_timed_out",
        "interrupted" => "managed_execution_interrupted",
        _ => "managed_execution_unknown",
    }
}
pub(crate) fn managed_execution_outcome(status: crate::host_job::Status) -> Result<Outcome> {
    match status {
        crate::host_job::Status::Idle => Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "managed execution job has no initialized state",
        )),
        crate::host_job::Status::Running { job } => {
            let operation_ref = format!("job:{}", job.job_id);
            structured(serde_json::json!({
                "state": "running",
                "operation_ref": operation_ref,
                "job": job,
            }))
        }
        crate::host_job::Status::Complete { job, result } => {
            let classification = managed_execution_classification(&job.state);
            let command_is_error = job.state != "completed"
                || result.get("isError").and_then(Value::as_bool) == Some(true);
            Ok(Outcome::Tool(mcp::structured_result(serde_json::json!({
                "state": "complete",
                "classification": classification,
                "command_is_error": command_is_error,
                "job": job,
                "result": result,
            }))))
        }
    }
}

fn managed_execution_status(lease: &Lease, offset: usize, limit: usize) -> Result<Outcome> {
    match crate::host_job::jobs_page(
        lease.runtime.config_dir(),
        &lease.canonical_repository,
        offset,
        limit,
    ) {
        Ok((jobs, has_more)) => {
            let jobs = jobs
                .into_iter()
                .filter_map(|job| serde_json::to_value(job).ok())
                .collect::<Vec<_>>();
            let next_offset = offset.saturating_add(jobs.len());
            structured(serde_json::json!({
                "state":"jobs",
                "jobs":jobs,
                "offset":offset,
                "limit":limit,
                "next_offset":next_offset,
                "has_more":has_more
            }))
        }
        Err(error) => Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    }
}

async fn managed_execution_wait(
    lease: &Lease,
    job_id: &str,
    timeout: Duration,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let deadline = match tokio::time::Instant::now().checked_add(timeout) {
        Some(deadline) => deadline,
        None => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "manage_execution wait timeout_secs exceeds the platform clock range",
            ));
        }
    };
    let mut events = None;
    loop {
        let status = match crate::host_job::status(
            lease.runtime.config_dir(),
            &lease.canonical_repository,
            job_id,
        ) {
            Ok(Some(status)) => status,
            Ok(None) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "manage_execution wait job_id is unknown",
                ));
            }
            Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
        };
        if !matches!(&status, crate::host_job::Status::Running { .. }) {
            return managed_execution_outcome(status);
        }
        let crate::host_job::Status::Running { job } = &status else {
            unreachable!()
        };
        if events.is_none() {
            events = match crate::host_job::JobEvents::new(
                lease.runtime.config_dir(),
                &lease.canonical_repository,
                job_id,
                job.pid,
            ) {
                Ok(events) => Some(events),
                Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            };
            // Close the read/register race by reconciling again after registration.
            continue;
        }
        tokio::select! {
            result = events.as_ref().unwrap().changed() => {
                if let Err(error) = result { return Ok(Outcome::Tool(mcp::internal_tool_error(&error))); }
            }
            _ = tokio::time::sleep_until(deadline) => return managed_execution_outcome(status),
            _ = cancellation.cancelled() => return Ok(cancelled("manage_execution wait was cancelled; durable job continues")),
        }
    }
}

pub(crate) async fn managed_execution_wait_terminal(
    lease: &Lease,
    job_id: &str,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let mut events = None;
    loop {
        let status = match crate::host_job::status(
            lease.runtime.config_dir(),
            &lease.canonical_repository,
            job_id,
        ) {
            Ok(Some(status)) => status,
            Ok(None) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "managed execution job_id is unknown",
                ));
            }
            Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
        };
        if !matches!(&status, crate::host_job::Status::Running { .. }) {
            return managed_execution_outcome(status);
        }
        let crate::host_job::Status::Running { job } = &status else {
            unreachable!()
        };
        if events.is_none() {
            events = Some(
                match crate::host_job::JobEvents::new(
                    lease.runtime.config_dir(),
                    &lease.canonical_repository,
                    job_id,
                    job.pid,
                ) {
                    Ok(events) => events,
                    Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
                },
            );
            continue;
        }
        tokio::select! {
            result = events.as_ref().unwrap().changed() => {
                if let Err(error) = result {
                    return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
                }
            }
            _ = cancellation.cancelled() => {
                return Ok(cancelled(
                    "managed execution observation was cancelled; durable job continues and its terminal outcome remains pending for continuity",
                ));
            }
        }
    }
}

async fn execute(
    lease: &Lease,
    input: &InvokeInput,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    match core::execute(&lease.runtime, &input.tool, &input.arguments, cancellation).await {
        Ok(native) => Ok(Outcome::Tool(native)),
        Err(failure) => core_failure(failure),
    }
}

async fn close_repository(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let input: CloseRepositoryInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let Some(lease) = runner.leases.get(&input.lease) else {
        return Ok(lease_not_live());
    };
    let host_session_hash = crate::activity::transport::current_host_session_hash();
    if lease.conversation_conflicts(host_session_hash.as_deref()) {
        return Ok(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "repository lease belongs to another host conversation",
        ));
    }
    if let Err(outcome) = resolve_work_session(&lease, input.work_session.as_deref()) {
        return Ok(outcome);
    }
    if let Err(outcome) = apply_close_handoff(runner, &lease, &input) {
        return Ok(outcome);
    }

    let transition = match lease.execution.begin_repository_transition() {
        Ok(permit) => permit,
        Err(conflict) => return Ok(execution_conflict(conflict, "close_repository")),
    };
    if transition.foreground_count() > 0 {
        return Ok(tool_error(
            ToolErrorContentCode::ExecutionInProgress,
            "repository has active foreground invocations",
        ));
    }
    if runner.leases.lease_owns_repository_work(&lease)
        && runner
            .leases
            .repository_has_active_work(&lease.canonical_repository)
    {
        return Ok(tool_error(
            ToolErrorContentCode::ExecutionInProgress,
            "this repository work claim still owns an active call",
        ));
    }

    let final_owner = transition.release_owner();
    if !final_owner {
        lease.activity.changed.notify_waiters();
        return structured(CloseRepositoryOutput {
            closed: LiteralTrue,
        });
    }

    transition.mark_closing();
    lease.runtime.close().await;
    if runner.leases.remove(&input.lease).is_none() {
        return Ok(lease_not_live());
    }
    lease.activity.changed.notify_waiters();
    structured(CloseRepositoryOutput {
        closed: LiteralTrue,
    })
}

fn invoke_input(call: &ToolCall) -> std::result::Result<InvokeInput, String> {
    match input(call) {
        Ok(input) => Ok(input),
        Err(current_error) => {
            let Some(handoff) = call.arguments.get("handoff").and_then(Value::as_object) else {
                return Err(current_error);
            };
            if handoff.len() != 2 {
                return Err(current_error);
            }
            let Some(kind) = handoff.get("kind").and_then(Value::as_str) else {
                return Err(current_error);
            };
            let Some(text) = handoff.get("text").and_then(Value::as_str) else {
                return Err(current_error);
            };
            if !matches!(
                kind,
                "continuation"
                    | "finding"
                    | "decision"
                    | "milestone"
                    | "verification"
                    | "blocker"
                    | "handoff"
            ) || text.chars().count() < 1
                || text.chars().count() > 480
            {
                return Err(current_error);
            }

            // A host conversation can retain the pre-RHS-1 invoke schema across an in-place
            // Runner upgrade. Accept only that exact stale {kind,text} envelope, but normalize it
            // immediately into the current singleton snapshot. New discovery remains RHS-1-only;
            // no legacy append-only handoff authority is restored.
            let mut arguments = call.arguments.clone();
            arguments.insert(
                "handoff".into(),
                json!({
                    "goal": "Continue repository work from a host session opened before RHS-1.",
                    "current_state": format!("Legacy host update ({kind}): {text}"),
                    "completed": [],
                    "next_actions": [],
                    "blockers": [],
                    "verification": [],
                    "changed_areas": [],
                    "relevant_artifacts": []
                }),
            );
            serde_json::from_value(Value::Object(arguments)).map_err(|_| current_error)
        }
    }
}

fn input<T: DeserializeOwned>(call: &ToolCall) -> std::result::Result<T, String> {
    serde_json::from_value(Value::Object(call.arguments.clone())).map_err(|error| error.to_string())
}

fn structured<T: Serialize>(value: T) -> Result<Outcome> {
    Ok(Outcome::Tool(mcp::structured_result(
        serde_json::to_value(value).context("failed to serialize contract output")?,
    )))
}

fn tool_error(code: ToolErrorContentCode, message: &str) -> Outcome {
    Outcome::Tool(mcp::tool_error_result(code, message, None))
}

fn lease_not_live() -> Outcome {
    tool_error(
        ToolErrorContentCode::LeaseInvalid,
        "lease is not live on this Runner",
    )
}

fn core_failure(failure: CoreFailure) -> Result<Outcome> {
    match failure {
        CoreFailure::Cancelled => Ok(cancelled("tool invocation was cancelled")),
        CoreFailure::Tool {
            code,
            message,
            details,
        } => Ok(Outcome::Tool(mcp::tool_error_result(
            code, &message, details,
        ))),
        CoreFailure::Internal(error) => Err(error),
    }
}

fn cancelled(message: &str) -> Outcome {
    match tool_error(ToolErrorContentCode::InternalError, message) {
        Outcome::Tool(value) | Outcome::Cancelled(value) => Outcome::Cancelled(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invoke_input_normalizes_exact_pre_rhs1_handoff() {
        let call = ToolCall {
            name: INVOKE.into(),
            arguments: json!({
                "lease": "fixture-lease",
                "tool": "shell",
                "arguments": {"command": "git status"},
                "handoff": {"kind": "continuation", "text": "Continue the already-open release turn."}
            })
            .as_object()
            .unwrap()
            .clone(),
        };

        let parsed = invoke_input(&call).expect("legacy live-host invoke must normalize to RHS-1");
        assert_eq!(
            parsed.handoff.goal,
            "Continue repository work from a host session opened before RHS-1."
        );
        assert_eq!(
            parsed.handoff.current_state,
            "Legacy host update (continuation): Continue the already-open release turn."
        );
        assert!(parsed.handoff.completed.is_empty());
        assert!(parsed.handoff.next_actions.is_empty());
    }

    #[test]
    fn invoke_input_rejects_noncanonical_legacy_handoff_shape() {
        let call = ToolCall {
            name: INVOKE.into(),
            arguments: json!({
                "lease": "fixture-lease",
                "tool": "shell",
                "arguments": {},
                "handoff": {"kind": "continuation", "text": "continue", "extra": true}
            })
            .as_object()
            .unwrap()
            .clone(),
        };

        assert!(invoke_input(&call).is_err());
    }

    #[test]
    fn managed_execution_run_accepts_a_stable_caller_idempotency_key() {
        let input = serde_json::json!({
            "action":"run", "command":"echo once", "idempotency_key":"required-build"
        });
        assert!(
            serde_json::from_value::<ManageExecutionInput>(input).is_ok(),
            "a retried request needs a stable durable identity before it can safely resume"
        );
    }
    #[test]
    fn managed_execution_wait_is_diagnostic_and_not_capped_at_ten_seconds() {
        let input = serde_json::json!({
            "action": "wait",
            "operation_ref": "job:job-1",
            "timeout_secs": 10
        });
        let parsed = serde_json::from_value::<ManageExecutionInput>(input)
            .expect("diagnostic wait action should deserialize from the contract");
        assert!(matches!(parsed, ManageExecutionInput::Wait(_)));
        assert_eq!(
            managed_execution_wait_timeout(10),
            Some(Duration::from_secs(10))
        );
        assert_eq!(
            managed_execution_wait_timeout(11),
            Some(Duration::from_secs(11))
        );
        assert_eq!(
            managed_execution_wait_timeout(3_600),
            Some(Duration::from_secs(3_600))
        );
    }

    fn outcome_value(outcome: Outcome) -> Value {
        match outcome {
            Outcome::Tool(value) | Outcome::Cancelled(value) => Value::Object(value),
        }
    }

    #[cfg(windows)]
    fn runner_fixture() -> (std::path::PathBuf, std::path::PathBuf, Runner) {
        let root =
            std::env::temp_dir().join(format!("developer-close-reopen-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        std::fs::write(
            root.join("install.json"),
            serde_json::to_vec(&json!({
                "slug":"fixture",
                "lease_owner":"fixture-user",
                "listen":"127.0.0.1:57123"
            }))
            .unwrap(),
        )
        .unwrap();

        let octofs_script = root.join("octofs-fixture.ps1");
        std::fs::write(
            &octofs_script,
            r#"
while (($line = [Console]::In.ReadLine()) -ne $null) {
    try {
        $request = $line | ConvertFrom-Json
        if ($null -eq $request.id) { continue }
        if ($request.method -eq 'initialize') {
            $result = @{
                protocolVersion = $request.params.protocolVersion
                capabilities = @{ tools = @{} }
                serverInfo = @{ name = 'octofs-fixture'; version = '1' }
            }
        } elseif ($request.method -eq 'tools/list') {
            $result = @{
                tools = @(
                    @{ name='view'; description='fixture'; inputSchema=@{type='object'} },
                    @{ name='text_editor'; description='fixture'; inputSchema=@{type='object'} },
                    @{ name='batch_edit'; description='fixture'; inputSchema=@{type='object'} },
                    @{ name='extract_lines'; description='fixture'; inputSchema=@{type='object'} }
                )
            }
        } elseif ($request.method -eq 'tools/call') {
            $result = @{ content = @(@{ type = 'text'; text = 'octofs-ok' }) }
        } else {
            $result = @{}
        }
        [Console]::Out.WriteLine((@{
            jsonrpc = '2.0'
            id = $request.id
            result = $result
        } | ConvertTo-Json -Depth 20 -Compress))
        [Console]::Out.Flush()
    } catch {
    }
}
"#,
        )
        .unwrap();

        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&json!({
                "servers":{
                    "octofs":{
                        "lifecycle":"owner",
                        "enabled":true,
                        "execution_binding":"host",
                        "command":"powershell.exe",
                        "args":[
                            "-NoLogo",
                            "-NoProfile",
                            "-NonInteractive",
                            "-ExecutionPolicy",
                            "Bypass",
                            "-File",
                            octofs_script
                        ],
                        "tools":["view","text_editor","batch_edit","extract_lines"]
                    }
                },
                "projects":{
                    "Fixture":{
                        "repository":repository
                    }
                }
            }))
            .unwrap(),
        )
        .unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        (root, repository, runner)
    }

    #[cfg(windows)]
    async fn dispatch_fixture(runner: &Runner, name: &str, mut arguments: Value) -> Value {
        if matches!(name, INVOKE | CLOSE_REPOSITORY)
            && let Some(object) = arguments.as_object_mut()
            && !object.contains_key("handoff")
        {
            object.insert(
                "handoff".into(),
                json!({
                    "goal": "Exercise native R7 lifecycle regression fixtures.",
                    "current_state": "The fixture reached the requested operation.",
                    "completed": [],
                    "next_actions": [],
                    "blockers": [],
                    "verification": [],
                    "changed_areas": [],
                    "relevant_artifacts": []
                }),
            );
        }
        outcome_value(
            dispatch_native(
                runner,
                &ToolCall {
                    name: name.into(),
                    arguments: arguments.as_object().unwrap().clone(),
                },
                Some(&runner.slug),
                false,
                &CancellationToken::new(),
            )
            .await
            .unwrap(),
        )
    }
    #[cfg(windows)]
    async fn dispatch_fixture_with_host_session(
        runner: &Runner,
        name: &str,
        arguments: Value,
        host_session: &str,
    ) -> Value {
        let body = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":1,
            "params":{"_meta":{"openai/session":host_session}}
        }))
        .unwrap();
        let capture = Arc::new(crate::activity::transport::Capture::new(
            body.into(),
            &hyper::HeaderMap::new(),
        ));
        crate::activity::transport::REQUEST
            .scope(capture, dispatch_fixture(runner, name, arguments))
            .await
    }

    #[cfg(windows)]
    fn structured_content(value: &Value) -> &Value {
        value
            .get("structuredContent")
            .expect("tool result must contain structuredContent")
    }
    #[tokio::test]
    #[cfg(windows)]
    async fn same_host_chat_reuses_repository_lease_and_work_session_with_child_turns() {
        let (root, _, runner) = runner_fixture();
        let first = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"First turn",
                "work_objective":"Establish the conversation-owned repository."
            }),
            "chat-a",
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let first = structured_content(&first);
        let lease_token = first["lease"].as_str().unwrap().to_owned();
        let session = first["work_session"].as_str().unwrap().to_owned();
        let first_activity = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "arguments":{"command":"Write-Output first-turn","timeout_secs":5}
            }),
            "chat-a",
        )
        .await;
        assert_ne!(
            first_activity.get("isError"),
            Some(&Value::Bool(true)),
            "{first_activity}"
        );

        let second = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"Second turn",
                "work_objective":"Continue the same chat without a new Work Session."
            }),
            "chat-a",
        )
        .await;
        assert_ne!(second.get("isError"), Some(&Value::Bool(true)), "{second}");
        let second = structured_content(&second);
        assert_eq!(second["lease"], lease_token);
        assert_eq!(second["work_session"], session);
        let second_activity = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "arguments":{"command":"Write-Output second-turn","timeout_secs":5}
            }),
            "chat-a",
        )
        .await;
        assert_ne!(
            second_activity.get("isError"),
            Some(&Value::Bool(true)),
            "{second_activity}"
        );
        let lease = runner.leases.get(&lease_token).unwrap();
        let history = repository_history(&runner, &lease).unwrap();
        let handoff = history.handoff().unwrap().unwrap();
        assert_eq!(
            handoff["goal"],
            "Exercise native R7 lifecycle regression fixtures."
        );
        assert_eq!(
            handoff["current_state"],
            "The fixture reached the requested operation."
        );
        assert!(handoff.get("kind").is_none());
        assert!(handoff.get("text").is_none());

        let (bundles, next) = history.turn_bundle_page(None, 20).unwrap();
        assert!(next.is_none());
        assert_eq!(bundles.len(), 2);
        assert_eq!(bundles[0].turn.title.as_deref(), Some("Second turn"));
        assert_eq!(bundles[1].turn.title.as_deref(), Some("First turn"));
        assert_eq!(bundles[0].turn.conversation_id, session);
        assert_eq!(bundles[1].turn.conversation_id, session);
        assert_ne!(bundles[0].turn.turn_id, bundles[1].turn.turn_id);
        assert!(
            bundles.iter().all(|bundle| !bundle.log_items.is_empty()),
            "each invoke TurnBundle must contain its real tool log item"
        );

        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":lease_token,"work_session":session}),
            "chat-a",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn restart_blockers_ignore_idle_lease_but_detect_foreground_work() {
        let (root, _repository, runner) = runner_fixture();
        let opened = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
            "chat-restart-blocker",
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)), "{opened}");
        let opened = structured_content(&opened);
        let lease = runner
            .leases
            .get(opened["lease"].as_str().unwrap())
            .unwrap();

        assert_eq!(crate::agent_lifecycle::restart_blockers(&runner), (0, 0));
        let foreground = runner.leases.enter_repository_work(&lease, false).unwrap();
        assert_eq!(crate::agent_lifecycle::restart_blockers(&runner), (1, 0));
        drop(foreground);
        assert_eq!(crate::agent_lifecycle::restart_blockers(&runner), (0, 0));

        lease.runtime.close().await;
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn same_host_chat_starts_new_access_session_after_runner_reload_with_history_continuity()
    {
        let (root, _, runner) = runner_fixture();
        let first = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"Before restart",
                "work_objective":"Create one persistent conversation Work Session."
            }),
            "chat-restart",
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let first = structured_content(&first);
        let session = first["work_session"].as_str().unwrap().to_owned();
        let lease_token = first["lease"].as_str().unwrap().to_owned();

        let before_restart = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "arguments":{"command":"Write-Output before-restart","timeout_secs":5}
            }),
            "chat-restart",
        )
        .await;
        assert_ne!(
            before_restart.get("isError"),
            Some(&Value::Bool(true)),
            "{before_restart}"
        );
        // A real Runner restart tears down provider children without ending the semantic
        // Work Session. Mirror that lifecycle so Windows does not retain the fixture script.
        runner
            .leases
            .get(&lease_token)
            .unwrap()
            .runtime
            .close()
            .await;
        drop(runner);

        let restarted = Runner::load(root.clone()).unwrap();
        let reopened = dispatch_fixture_with_host_session(
            &restarted,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"After restart",
                "work_objective":"Resume the same host conversation without a new Work Session."
            }),
            "chat-restart",
        )
        .await;
        assert_ne!(
            reopened.get("isError"),
            Some(&Value::Bool(true)),
            "{reopened}"
        );
        let reopened = structured_content(&reopened);
        let reopened_session = reopened["work_session"].as_str().unwrap().to_owned();
        assert_ne!(
            reopened_session, session,
            "Runner reload must create a fresh ephemeral Access Session"
        );
        assert!(reopened["turn_id"].is_null());
        let bootstrap_turns = reopened["history"]["turns"].as_array().unwrap();
        assert_eq!(bootstrap_turns.len(), 1);
        assert_eq!(bootstrap_turns[0]["session_id"], session);
        assert_eq!(bootstrap_turns[0]["title"], "Before restart");

        let reopened_lease = reopened["lease"].as_str().unwrap().to_owned();
        let after_restart = dispatch_fixture_with_host_session(
            &restarted,
            INVOKE,
            json!({
                "lease":reopened_lease,
                "work_session":reopened_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output after-restart","timeout_secs":5}
            }),
            "chat-restart",
        )
        .await;
        assert_ne!(
            after_restart.get("isError"),
            Some(&Value::Bool(true)),
            "{after_restart}"
        );

        let history = dispatch_fixture_with_host_session(
            &restarted,
            QUERY_HISTORY,
            json!({
                "lease":reopened_lease,
                "limit":10
            }),
            "chat-restart",
        )
        .await;
        assert_ne!(
            history.get("isError"),
            Some(&Value::Bool(true)),
            "{history}"
        );
        let history = structured_content(&history);
        let turns = history["turns"].as_array().unwrap();
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0]["title"], "After restart");
        assert_eq!(turns[0]["session_id"], reopened_session);
        assert_eq!(turns[1]["title"], "Before restart");
        assert_eq!(turns[1]["session_id"], session);

        let closed = dispatch_fixture_with_host_session(
            &restarted,
            CLOSE_REPOSITORY,
            json!({
                "lease":reopened_lease,
                "work_session":reopened_session
            }),
            "chat-restart",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn history_context_reports_same_host_predecessor_session_and_last_turn() {
        let (root, _, runner) = runner_fixture();
        let first = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"Predecessor turn",
                "work_objective":"Establish predecessor context."
            }),
            "chat-context",
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let first = structured_content(&first);
        let first_lease = first["lease"].as_str().unwrap().to_owned();
        let first_session = first["session_id"].as_str().unwrap().to_owned();
        assert!(first["turn_id"].is_null());

        let first_work = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":first_lease,
                "work_session":first_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output predecessor","timeout_secs":5}
            }),
            "chat-context",
        )
        .await;
        assert_ne!(
            first_work.get("isError"),
            Some(&Value::Bool(true)),
            "{first_work}"
        );
        let first_turn = runner
            .leases
            .get(&first_lease)
            .unwrap()
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&first_session)
            .unwrap()
            .current_turn_id()
            .unwrap();

        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({
                "lease":first_lease,
                "work_session":first_session,
                "outcome":"completed"
            }),
            "chat-context",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);

        let second = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"Successor turn",
                "work_objective":"Verify predecessor context."
            }),
            "chat-context",
        )
        .await;
        assert_ne!(second.get("isError"), Some(&Value::Bool(true)), "{second}");
        let second = structured_content(&second);
        let second_lease = second["lease"].as_str().unwrap().to_owned();
        let second_session = second["session_id"].as_str().unwrap().to_owned();
        assert_ne!(second_session, first_session);
        assert!(second["turn_id"].is_null());

        let successor_work = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":second_lease,
                "work_session":second_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output successor","timeout_secs":5}
            }),
            "chat-context",
        )
        .await;
        assert_ne!(
            successor_work.get("isError"),
            Some(&Value::Bool(true)),
            "{successor_work}"
        );
        let successor_turn = runner
            .leases
            .get(&second_lease)
            .unwrap()
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&second_session)
            .unwrap()
            .current_turn_id()
            .unwrap();

        let follow_up = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"Successor follow-up",
                "work_objective":"Exercise bounded Turn pagination."
            }),
            "chat-context",
        )
        .await;
        assert_ne!(
            follow_up.get("isError"),
            Some(&Value::Bool(true)),
            "{follow_up}"
        );
        let follow_up = structured_content(&follow_up);
        assert_eq!(follow_up["lease"], second_lease);
        assert_eq!(follow_up["session_id"], second_session);
        assert!(follow_up["turn_id"].is_null());

        let follow_up_work = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":second_lease,
                "work_session":second_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output follow-up","timeout_secs":5}
            }),
            "chat-context",
        )
        .await;
        assert_ne!(
            follow_up_work.get("isError"),
            Some(&Value::Bool(true)),
            "{follow_up_work}"
        );
        let follow_up_turn = runner
            .leases
            .get(&second_lease)
            .unwrap()
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(&second_session)
            .unwrap()
            .current_turn_id()
            .unwrap();
        assert_ne!(follow_up_turn, successor_turn);

        let page_one = dispatch_fixture_with_host_session(
            &runner,
            QUERY_HISTORY,
            json!({
                "lease":second_lease,
                "repository":"Fixture",
                "limit":1
            }),
            "chat-context",
        )
        .await;
        assert_ne!(
            page_one.get("isError"),
            Some(&Value::Bool(true)),
            "{page_one}"
        );
        let page_one = structured_content(&page_one);
        assert_eq!(page_one["kind"], "turn_bundles");
        assert_eq!(page_one["turns"].as_array().unwrap().len(), 1);
        assert_eq!(page_one["turns"][0]["turn_id"], follow_up_turn);
        assert_eq!(page_one["turns"][0]["session_id"], second_session);
        assert_eq!(page_one["has_more"], true);
        let cursor_one = page_one["next_cursor"].as_str().unwrap().to_owned();

        let page_two = dispatch_fixture_with_host_session(
            &runner,
            QUERY_HISTORY,
            json!({
                "lease":second_lease,
                "cursor":cursor_one,
                "limit":1
            }),
            "chat-context",
        )
        .await;
        let page_two = structured_content(&page_two);
        assert_eq!(page_two["kind"], "turn_bundles");
        assert_eq!(page_two["turns"].as_array().unwrap().len(), 1);
        assert_eq!(page_two["turns"][0]["turn_id"], successor_turn);
        assert_eq!(page_two["turns"][0]["session_id"], second_session);
        assert_eq!(page_two["has_more"], true);
        let cursor_two = page_two["next_cursor"].as_str().unwrap().to_owned();

        let page_three = dispatch_fixture_with_host_session(
            &runner,
            QUERY_HISTORY,
            json!({
                "lease":second_lease,
                "cursor":cursor_two,
                "limit":1
            }),
            "chat-context",
        )
        .await;
        let page_three = structured_content(&page_three);
        assert_eq!(page_three["kind"], "turn_bundles");
        assert_eq!(page_three["turns"].as_array().unwrap().len(), 1);
        assert_eq!(page_three["turns"][0]["turn_id"], first_turn);
        assert_eq!(page_three["turns"][0]["session_id"], first_session);
        assert_eq!(page_three["has_more"], false);
        let cleanup = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({
                "lease":second_lease,
                "work_session":second_session,
                "outcome":"completed"
            }),
            "chat-context",
        )
        .await;
        assert_eq!(structured_content(&cleanup)["closed"], true);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn repository_access_is_nonexclusive_but_work_claim_is_single_and_fenced() {
        let (root, repository, runner) = runner_fixture();
        let first = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Owner turn"}),
            "chat-owner",
        )
        .await;
        let second = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Other turn"}),
            "chat-other",
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        assert_ne!(second.get("isError"), Some(&Value::Bool(true)), "{second}");
        let first = structured_content(&first);
        let second = structured_content(&second);
        let first_lease = first["lease"].as_str().unwrap().to_owned();
        let second_lease = second["lease"].as_str().unwrap().to_owned();
        let first_session = first["session_id"].as_str().unwrap().to_owned();
        let second_session = second["session_id"].as_str().unwrap().to_owned();

        assert_ne!(first_lease, second_lease);
        assert_ne!(first_session, second_session);
        assert!(first["turn_id"].is_null());
        assert!(second["turn_id"].is_null());
        assert_eq!(runner.leases.leases_by_repository(&repository).len(), 2);

        let history =
            repository_history(&runner, &runner.leases.get(&first_lease).unwrap()).unwrap();
        let (turns, _) = history.turn_bundle_page(None, 20).unwrap();
        assert!(
            turns.is_empty(),
            "open_repository must not create semantic TurnBundle history"
        );

        let read_only = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":first_lease,
                "work_session":first_session,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
            "chat-owner",
        )
        .await;
        assert_ne!(
            read_only.get("isError"),
            Some(&Value::Bool(true)),
            "{read_only}"
        );
        let (turns, _) = history.turn_bundle_page(None, 20).unwrap();
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].turn.conversation_id, first_session);

        let first_live = runner.leases.get(&first_lease).unwrap();
        let active = runner
            .leases
            .enter_repository_work(&first_live, false)
            .expect("first session should claim repository work");
        assert!(runner.leases.repository_has_active_work(&repository));

        let blocked = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":second_lease,
                "work_session":second_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output blocked","timeout_secs":5}
            }),
            "chat-other",
        )
        .await;
        assert_eq!(blocked.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(structured_content(&blocked)["code"], "RepositoryWorkBusy");
        drop(active);
        assert!(!runner.leases.repository_has_active_work(&repository));

        let takeover = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":second_lease,
                "work_session":second_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output takeover","timeout_secs":5}
            }),
            "chat-other",
        )
        .await;
        assert_ne!(
            takeover.get("isError"),
            Some(&Value::Bool(true)),
            "{takeover}"
        );
        assert!(!runner.leases.repository_has_active_work(&repository));

        let (turns, _) = history.turn_bundle_page(None, 20).unwrap();
        assert_eq!(turns.len(), 2);
        assert!(
            turns
                .iter()
                .any(|bundle| bundle.turn.conversation_id == second_session)
        );

        let stale = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":first_lease,
                "work_session":first_session,
                "tool":"shell",
                "arguments":{"command":"Write-Output stale","timeout_secs":5}
            }),
            "chat-owner",
        )
        .await;
        assert_eq!(stale.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(
            structured_content(&stale)["code"],
            "RepositoryWorkSuperseded"
        );

        let foreign_close = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":first_lease,"work_session":first_session}),
            "chat-other",
        )
        .await;
        assert_eq!(foreign_close.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(
            structured_content(&foreign_close)["code"],
            "SessionMismatch"
        );

        let closed_first = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":first_lease,"work_session":first_session}),
            "chat-owner",
        )
        .await;
        assert_eq!(structured_content(&closed_first)["closed"], true);
        let closed_second = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":second_lease,"work_session":second_session}),
            "chat-other",
        )
        .await;
        assert_eq!(structured_content(&closed_second)["closed"], true);
        assert!(runner.leases.leases_by_repository(&repository).is_empty());

        let encoded = serde_json::to_string(&second).unwrap();
        assert!(!encoded.contains("chat-owner"));
        assert!(!encoded.contains("chat-other"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn exclusive_repository_mutation_uses_active_work_not_lease_count() {
        let (root, repository, runner) = runner_fixture();
        let git = crate::platform::git_program(None);
        assert!(
            std::process::Command::new(&git)
                .current_dir(&repository)
                .args(["init", "--quiet", "--initial-branch=main"])
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(repository.join("README.md"), "fixture").unwrap();
        for args in [
            vec!["config", "user.name", "Developer Test"],
            vec!["config", "user.email", "developer@example.invalid"],
            vec!["add", "README.md"],
            vec!["commit", "--quiet", "-m", "initial"],
        ] {
            assert!(
                std::process::Command::new(&git)
                    .current_dir(&repository)
                    .args(args)
                    .status()
                    .unwrap()
                    .success()
            );
        }

        let first = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"First"}),
            "chat-one",
        )
        .await;
        let second = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Second"}),
            "chat-two",
        )
        .await;
        let first = structured_content(&first);
        let second = structured_content(&second);
        assert_eq!(runner.leases.leases_by_repository(&repository).len(), 2);

        let idle_switch = crate::core::projects::owner_repository_management(
            &root,
            "Fixture",
            "switch_branch",
            Some("main"),
            &runner.leases,
        );
        assert!(
            idle_switch.is_ok(),
            "idle leases must not block branch switching"
        );

        let first_live = runner.leases.get(first["lease"].as_str().unwrap()).unwrap();
        let active = runner
            .leases
            .enter_repository_work(&first_live, false)
            .expect("first lease should claim work");
        let blocked = crate::core::projects::owner_repository_management(
            &root,
            "Fixture",
            "switch_branch",
            Some("main"),
            &runner.leases,
        )
        .unwrap_err();
        match blocked {
            crate::core::projects::ProjectFailure::InvalidConfig(message) => {
                assert!(message.contains("active repository work"), "{message}");
            }
            other => panic!("unexpected branch-switch result: {other:?}"),
        }
        drop(active);

        let closed_first = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({
                "lease":first["lease"].as_str().unwrap(),
                "work_session":first["session_id"].as_str().unwrap()
            }),
            "chat-one",
        )
        .await;
        assert_eq!(structured_content(&closed_first)["closed"], true);
        let closed_second = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({
                "lease":second["lease"].as_str().unwrap(),
                "work_session":second["session_id"].as_str().unwrap()
            }),
            "chat-two",
        )
        .await;
        assert_eq!(structured_content(&closed_second)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    #[cfg(windows)]
    async fn open_repository_fails_fast_during_configuration_transition_without_leaking_lease() {
        let (root, _, runner) = runner_fixture();
        let writer = runner.project_transition.write().await;
        let opened = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            dispatch_fixture(
                &runner,
                OPEN_REPOSITORY,
                json!({"repository":"Fixture","runner":"fixture"}),
            ),
        )
        .await
        .expect("open_repository must not queue behind a configuration mutation");
        assert_eq!(opened.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(structured_content(&opened)["code"], "ExecutionInProgress");
        assert!(runner.leases.live_leases().is_empty());
        drop(writer);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn manage_mcp_list_fails_fast_during_configuration_transition() {
        let (root, _, runner) = runner_fixture();
        let writer = runner.project_transition.write().await;
        let listed = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            dispatch_fixture(
                &runner,
                MANAGE_MCP,
                json!({"action":"list","runner":"fixture"}),
            ),
        )
        .await
        .expect("manage_mcp list must not queue behind a configuration mutation");
        assert_eq!(listed.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(structured_content(&listed)["code"], "ExecutionInProgress");
        drop(writer);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn cancelled_open_repository_does_not_materialize_a_lease() {
        let (root, _, runner) = runner_fixture();
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let opened = outcome_value(
            dispatch_native(
                &runner,
                &ToolCall {
                    name: OPEN_REPOSITORY.into(),
                    arguments: json!({"repository":"Fixture","runner":"fixture"})
                        .as_object()
                        .unwrap()
                        .clone(),
                },
                Some(&runner.slug),
                false,
                &cancellation,
            )
            .await
            .unwrap(),
        );
        assert_eq!(opened.get("isError"), Some(&Value::Bool(true)));
        assert!(runner.leases.live_leases().is_empty());
        drop(runner);
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn open_repository_keeps_terminal_history_out_of_bootstrap_without_replay() {
        let (root, repository, runner) = runner_fixture();
        let running = crate::host_job::test_running_job(&root, &repository).unwrap();
        let job_id = running.job_id().to_string();
        crate::host_job::request_stop(&root, &repository, &job_id)
            .unwrap()
            .expect("fixture job should exist");
        let mut terminal = false;
        for _ in 0..40 {
            if matches!(
                crate::host_job::status(&root, &repository, &job_id)
                    .unwrap()
                    .unwrap(),
                crate::host_job::Status::Complete { .. }
            ) {
                terminal = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(terminal, "fixture job must reach terminal state");

        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)), "{opened}");
        let bootstrap = structured_content(&opened);
        assert!(
            bootstrap.get("continuity").is_none(),
            "legacy continuity must stay retired from the R7 open_repository bootstrap"
        );
        assert!(
            bootstrap["history"]["turns"]
                .as_array()
                .is_some_and(Vec::is_empty),
            "terminal execution history must not be projected into repository TurnBundles"
        );
        assert_eq!(
            crate::host_job::statuses(&root, &repository)
                .unwrap()
                .into_iter()
                .filter(|status| match status {
                    crate::host_job::Status::Running { job }
                    | crate::host_job::Status::Complete { job, .. } => job.job_id == job_id,
                    crate::host_job::Status::Idle => false,
                })
                .count(),
            1,
            "continuity must never replay terminal work"
        );

        drop(running);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn final_close_reopen_keeps_runner_alive_and_invalidates_only_old_lease() {
        let (root, _, runner) = runner_fixture();
        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)));
        let old_lease = structured_content(&opened)["lease"]
            .as_str()
            .unwrap()
            .to_string();

        let before = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":old_lease,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
        )
        .await;
        assert_ne!(before.get("isError"), Some(&Value::Bool(true)));

        let closed = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":old_lease})).await;
        assert_eq!(structured_content(&closed)["closed"], true);

        let old_rejected = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":old_lease,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
        )
        .await;
        assert_eq!(old_rejected.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(
            structured_content(&old_rejected)["code"],
            "LeaseInvalid",
            "old lease invalidation must not terminate the Runner"
        );

        let reopened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        assert_ne!(reopened.get("isError"), Some(&Value::Bool(true)));
        let new_lease = structured_content(&reopened)["lease"].as_str().unwrap();
        assert_ne!(new_lease, old_lease);

        let after = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
        )
        .await;
        assert_ne!(after.get("isError"), Some(&Value::Bool(true)));
        let cleanup = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":new_lease})).await;
        assert_eq!(structured_content(&cleanup)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn close_with_durable_job_invalidates_only_lease_and_does_not_poison_reopen() {
        let (root, repository, runner) = runner_fixture();
        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        let lease = structured_content(&opened)["lease"]
            .as_str()
            .unwrap()
            .to_string();
        let running = crate::host_job::test_running_job(&root, &repository).unwrap();
        let live_lease = runner.leases.get(&lease).unwrap();
        let work_owner = runner
            .leases
            .enter_repository_work(&live_lease, false)
            .expect("fixture lease should own repository work before starting its job");
        drop(work_owner);

        let closed = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":lease})).await;
        assert_eq!(structured_content(&closed)["closed"], true);

        let old_rejected = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":lease,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
        )
        .await;
        assert_eq!(old_rejected.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(structured_content(&old_rejected)["code"], "LeaseInvalid");

        crate::host_job::request_stop(&root, &repository, running.job_id())
            .unwrap()
            .unwrap();
        let status = crate::host_job::status(&root, &repository, running.job_id())
            .unwrap()
            .unwrap();
        if let crate::host_job::Status::Running { job } = status {
            crate::host_job::JobEvents::new(&root, &repository, running.job_id(), job.pid)
                .unwrap()
                .process_exited()
                .await
                .unwrap();
        }

        let reopened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        assert_ne!(reopened.get("isError"), Some(&Value::Bool(true)));
        let new_lease = structured_content(&reopened)["lease"]
            .as_str()
            .unwrap()
            .to_string();
        assert_ne!(new_lease, lease);

        let after = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
        )
        .await;
        assert_ne!(after.get("isError"), Some(&Value::Bool(true)));
        let cleanup = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":new_lease})).await;
        assert_eq!(structured_content(&cleanup)["closed"], true);

        drop(running);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn mcp_refresh_register_test_enable_close_reopen_discovers_and_invokes_new_provider() {
        let (root, _, runner) = runner_fixture();
        let script = root.join("refresh-provider.ps1");
        std::fs::write(
            &script,
            r#"
while (($line = [Console]::In.ReadLine()) -ne $null) {
    try {
        $request = $line | ConvertFrom-Json
        if ($null -eq $request.id) { continue }
        if ($request.method -eq 'initialize') {
            $result = @{
                protocolVersion = $request.params.protocolVersion
                capabilities = @{ tools = @{} }
                serverInfo = @{ name = 'refresh-fixture'; version = '1' }
            }
        } elseif ($request.method -eq 'tools/list') {
            $result = @{
                tools = @(@{
                    name = 'echo'
                    description = 'Refresh fixture'
                    inputSchema = @{ type = 'object' }
                })
            }
        } elseif ($request.method -eq 'tools/call') {
            $result = @{ content = @(@{ type = 'text'; text = 'refresh-ok' }) }
        } else {
            $result = @{}
        }
        [Console]::Out.WriteLine((@{
            jsonrpc = '2.0'
            id = $request.id
            result = $result
        } | ConvertTo-Json -Depth 20 -Compress))
        [Console]::Out.Flush()
    } catch {
    }
}
"#,
        )
        .unwrap();

        let initial = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        let old_lease = structured_content(&initial)["lease"]
            .as_str()
            .unwrap()
            .to_string();
        let absent = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":old_lease,
                "tool":"discover_tools",
                "arguments":{"name":"refresh__echo"}
            }),
        )
        .await;
        assert!(
            !serde_json::to_string(&absent)
                .unwrap()
                .contains(r#""name":"refresh__echo""#),
            "existing immutable lease must not gain a provider registered later"
        );

        let registered = dispatch_fixture(
            &runner,
            MANAGE_MCP,
            json!({
                "action":"register",
                "runner":"fixture",
                "name":"refresh",
                "transport":"stdio",
                "binding":"host",
                "command":"powershell.exe",
                "args":[
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    script
                ],
                "tools":["echo"]
            }),
        )
        .await;
        assert_eq!(structured_content(&registered)["changed"], true);
        assert_eq!(
            structured_content(&registered)["requires_lease_reopen"],
            true
        );

        let tested = dispatch_fixture(
            &runner,
            MANAGE_MCP,
            json!({
                "action":"test",
                "runner":"fixture",
                "name":"refresh",
                "project":"Fixture"
            }),
        )
        .await;
        assert_eq!(structured_content(&tested)["test"]["state"], "ready");
        assert_eq!(structured_content(&tested)["test"]["tool_count"], 1);
        let timing = &structured_content(&tested)["test"]["startup_timing_ms"];
        for phase in ["prepare", "transport", "initialize", "tools_list", "total"] {
            assert!(timing[phase].as_u64().is_some(), "missing {phase} timing");
        }
        assert!(timing["total"].as_u64() >= timing["initialize"].as_u64());
        let disabled = dispatch_fixture(
            &runner,
            MANAGE_MCP,
            json!({"action":"disable","runner":"fixture","name":"refresh"}),
        )
        .await;
        assert_eq!(structured_content(&disabled)["changed"], true);
        let enabled = dispatch_fixture(
            &runner,
            MANAGE_MCP,
            json!({"action":"enable","runner":"fixture","name":"refresh"}),
        )
        .await;
        assert_eq!(structured_content(&enabled)["changed"], true);
        assert_eq!(structured_content(&enabled)["requires_lease_reopen"], true);

        let still_absent = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":old_lease,
                "tool":"discover_tools",
                "arguments":{"name":"refresh__echo"}
            }),
        )
        .await;
        assert!(
            !serde_json::to_string(&still_absent)
                .unwrap()
                .contains(r#""name":"refresh__echo""#)
        );

        let closed = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":old_lease})).await;
        assert_eq!(structured_content(&closed)["closed"], true);

        let reopened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture"}),
        )
        .await;
        let new_lease = structured_content(&reopened)["lease"]
            .as_str()
            .unwrap()
            .to_string();
        assert_ne!(new_lease, old_lease);

        let discovered = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"discover_tools",
                "arguments":{"name":"refresh__echo"}
            }),
        )
        .await;
        assert!(
            serde_json::to_string(&discovered)
                .unwrap()
                .contains(r#""name":"refresh__echo""#),
            "reopened lease must materialize the refreshed MCP catalog"
        );

        let invoked = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"refresh__echo",
                "arguments":{}
            }),
        )
        .await;
        assert_ne!(invoked.get("isError"), Some(&Value::Bool(true)));
        assert!(
            serde_json::to_string(&invoked)
                .unwrap()
                .contains("refresh-ok")
        );

        let cleanup = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":new_lease})).await;
        assert_eq!(structured_content(&cleanup)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn multiple_consecutive_final_reopens_do_not_leak_lease_state() {
        let (root, _, runner) = runner_fixture();
        let mut previous = None::<String>;
        for _ in 0..3 {
            let opened = dispatch_fixture(
                &runner,
                OPEN_REPOSITORY,
                json!({"repository":"Fixture","runner":"fixture"}),
            )
            .await;
            let lease = structured_content(&opened)["lease"]
                .as_str()
                .unwrap()
                .to_string();
            if let Some(previous) = previous.as_deref() {
                assert_ne!(lease, previous);
            }
            let invoked = dispatch_fixture(
                &runner,
                INVOKE,
                json!({
                    "lease":lease,
                    "tool":"discover_tools",
                    "arguments":{"name":"shell"}
                }),
            )
            .await;
            assert_ne!(invoked.get("isError"), Some(&Value::Bool(true)));
            let closed = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":lease})).await;
            assert_eq!(structured_content(&closed)["closed"], true);
            previous = Some(lease);
        }
        assert!(runner.leases.live_leases().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    async fn execution_wait_fixture() -> (std::path::PathBuf, Lease, crate::host_job::TestRunningJob)
    {
        let repository =
            std::env::temp_dir().join(format!("developer-native-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&repository).unwrap();
        let runtime_config = serde_json::json!({
            "projects": {
                "test": {
                    "repository": repository.to_string_lossy()
                }
            }
        });
        std::fs::write(
            repository.join("runtime.json"),
            serde_json::to_vec(&runtime_config).unwrap(),
        )
        .unwrap();
        let runtime = crate::core::component_fixture_runtime(&repository, &repository, "test")
            .await
            .unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        let workspace = crate::workspace::repository(&repository, "test", &repository).unwrap();
        let lease = Lease::new("execution-wait-test".into(), workspace, runtime, None);
        let running = crate::host_job::test_running_job(&repository, &repository).unwrap();
        (repository, lease, running)
    }

    #[test]
    fn routed_runner_is_optional_but_must_match_self_when_present() {
        let absent = ToolCall {
            name: OPEN_REPOSITORY.into(),
            arguments: JsonObject::new(),
        };
        assert!(routed_runner_mismatch(&absent, Some("runner-a")).is_none());

        let mut matching_arguments = JsonObject::new();
        matching_arguments.insert("runner".into(), Value::String("runner-a".into()));
        let matching = ToolCall {
            name: OPEN_REPOSITORY.into(),
            arguments: matching_arguments,
        };
        assert!(routed_runner_mismatch(&matching, Some("runner-a")).is_none());

        let mut foreign_arguments = JsonObject::new();
        foreign_arguments.insert("runner".into(), Value::String("runner-b".into()));
        let foreign = ToolCall {
            name: OPEN_REPOSITORY.into(),
            arguments: foreign_arguments,
        };
        let rejected = outcome_value(routed_runner_mismatch(&foreign, Some("runner-a")).unwrap());
        assert_eq!(
            rejected
                .pointer("/structuredContent/code")
                .and_then(Value::as_str),
            Some("InvalidConfig")
        );
    }
    #[test]
    fn diagnostic_execution_wait_accepts_any_positive_duration() {
        assert_eq!(
            managed_execution_wait_timeout(1),
            Some(Duration::from_secs(1))
        );
        assert_eq!(
            managed_execution_wait_timeout(11),
            Some(Duration::from_secs(11))
        );
        assert_eq!(
            managed_execution_wait_timeout(3_600),
            Some(Duration::from_secs(3_600))
        );
        assert_eq!(managed_execution_wait_timeout(0), None);
        assert_eq!(managed_execution_wait_timeout(-1), None);
    }

    #[tokio::test]
    async fn execution_wait_expiry_is_repeatable_and_does_not_duplicate_or_stop_job() {
        let (repository, lease, running) = execution_wait_fixture().await;
        let job_id = running.job_id().to_string();
        let cancellation = CancellationToken::new();

        for _ in 0..2 {
            let observed = outcome_value(
                managed_execution_wait(&lease, &job_id, Duration::from_millis(60), &cancellation)
                    .await
                    .unwrap(),
            );
            assert_eq!(
                observed
                    .pointer("/structuredContent/state")
                    .and_then(Value::as_str),
                Some("running")
            );
        }

        assert!(matches!(
            crate::host_job::status(&repository, &repository, &job_id).unwrap(),
            Some(crate::host_job::Status::Running { .. })
        ));
        let matching_jobs = crate::host_job::statuses(&repository, &repository)
            .unwrap()
            .into_iter()
            .filter(|status| match status {
                crate::host_job::Status::Running { job }
                | crate::host_job::Status::Complete { job, .. } => job.job_id == job_id,
                crate::host_job::Status::Idle => false,
            })
            .count();
        assert_eq!(matching_jobs, 1);

        drop(running);
        std::fs::remove_dir_all(repository).unwrap();
    }

    #[tokio::test]
    async fn execution_wait_cancellation_returns_control_and_preserves_durable_job() {
        let (repository, lease, running) = execution_wait_fixture().await;
        let job_id = running.job_id().to_string();
        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let observed = outcome_value(
            managed_execution_wait(&lease, &job_id, Duration::from_secs(1), &cancellation)
                .await
                .unwrap(),
        );
        assert_eq!(observed.get("isError").and_then(Value::as_bool), Some(true));
        assert!(
            observed
                .pointer("/content/0/text")
                .and_then(Value::as_str)
                .is_some_and(|message| message.contains("durable job continues"))
        );
        assert!(matches!(
            crate::host_job::status(&repository, &repository, &job_id).unwrap(),
            Some(crate::host_job::Status::Running { .. })
        ));

        drop(running);
        std::fs::remove_dir_all(repository).unwrap();
    }

    #[tokio::test]
    async fn execution_wait_rejects_unknown_job_without_starting_work() {
        let (repository, lease, running) = execution_wait_fixture().await;
        let known_job_id = running.job_id().to_string();
        let observed = outcome_value(
            managed_execution_wait(
                &lease,
                "missing-job",
                Duration::from_millis(20),
                &CancellationToken::new(),
            )
            .await
            .unwrap(),
        );
        assert_eq!(observed.get("isError").and_then(Value::as_bool), Some(true));
        assert_eq!(
            observed
                .pointer("/structuredContent/code")
                .and_then(Value::as_str),
            Some("InvalidConfig")
        );
        assert!(matches!(
            crate::host_job::status(&repository, &repository, &known_job_id).unwrap(),
            Some(crate::host_job::Status::Running { .. })
        ));

        drop(running);
        std::fs::remove_dir_all(repository).unwrap();
    }

    #[tokio::test]
    async fn execution_wait_observes_completion_of_the_same_job() {
        let (repository, lease, running) = execution_wait_fixture().await;
        let job_id = running.job_id().to_string();
        crate::host_job::request_stop(&repository, &repository, &job_id)
            .unwrap()
            .expect("running job should exist");

        let observed = outcome_value(
            managed_execution_wait(
                &lease,
                &job_id,
                Duration::from_secs(2),
                &CancellationToken::new(),
            )
            .await
            .unwrap(),
        );
        assert_eq!(
            observed
                .pointer("/structuredContent/state")
                .and_then(Value::as_str),
            Some("complete")
        );
        assert_eq!(
            observed
                .pointer("/structuredContent/job/job_id")
                .and_then(Value::as_str),
            Some(job_id.as_str())
        );

        drop(running);
        std::fs::remove_dir_all(repository).unwrap();
    }
    #[tokio::test]
    async fn attached_terminal_observation_has_no_product_timeout() {
        let (repository, lease, running) = execution_wait_fixture().await;
        let job_id = running.job_id().to_string();
        crate::host_job::request_stop(&repository, &repository, &job_id)
            .unwrap()
            .expect("fixture job should exist");

        let observed = outcome_value(
            managed_execution_wait_terminal(&lease, &job_id, &CancellationToken::new())
                .await
                .unwrap(),
        );
        assert_eq!(
            observed
                .pointer("/structuredContent/state")
                .and_then(Value::as_str),
            Some("complete")
        );
        assert_eq!(
            observed
                .pointer("/structuredContent/job/job_id")
                .and_then(Value::as_str),
            Some(job_id.as_str())
        );
        assert_eq!(
            crate::host_job::pending_terminal_jobs(&repository, &repository)
                .unwrap()
                .iter()
                .filter(|job| job.job_id == job_id)
                .count(),
            1,
            "attached completion does not erase reconnect debt before transport acknowledgement"
        );

        acknowledge_terminal_output(&lease, &job_id, true).unwrap();
        assert_eq!(
            crate::host_job::pending_terminal_jobs(&repository, &repository)
                .unwrap()
                .iter()
                .filter(|job| job.job_id == job_id)
                .count(),
            0,
            "explicit terminal output retrieval acknowledges reconnect debt"
        );

        drop(running);
        std::fs::remove_dir_all(repository).unwrap();
    }
}
