use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use rmcp::model::{TaskPayload, TaskStatus};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::contract::{
    CloseRepositoryInput, CloseRepositoryOutput, InvokeInput, JsonObject, LiteralTrue,
    ManageComponentsInput, ManageExecutionInput, ManageMcpInput, ManageProjectsInput,
    ManageRunnersInput, ManageRunnersOutput, ManageRunnersOutputRunnerRestartRequested,
    ManageRunnersOutputRunnerRestartRequestedKind, ManageSkillsInput, ManageWorkspacesInput,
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

pub(crate) fn result_guidance(runner: &Runner, correlation: Option<&Value>) -> Result<Option<Value>> {
    let Some(correlation) = correlation else { return Ok(None); };
    let (Some(repository), Some(conversation), Some(turn), Some(event)) = (
        correlation["repository"].as_str(), correlation["session_id"].as_str(),
        correlation["turn_id"].as_str(), correlation["linked_event_id"].as_str(),
    ) else { return Ok(None); };
    let history = repository_history_for_repository(runner, std::path::Path::new(repository))?;
    if history.turn(conversation, turn)?.is_none_or(|t| t.status != "active") { return Ok(None); }
    let finalization = matches!(correlation["tool"].as_str(), Some("finalize_turn" | "close_repository"));
    let guidance = if finalization {
        history.claimed_guidance(turn, event)?
    } else {
        history.deliver_guidance(turn, event)?
    };
    Ok(guidance)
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

fn invocation_linked_event_id(session: &crate::activity::Session, input: &InvokeInput) -> String {
    let Ok(request_id) = crate::activity::REQUEST_ID.try_with(Clone::clone) else {
        return Uuid::new_v4().to_string();
    };
    let identity = json!({
        "session_id": &session.id,
        "turn_id": session.current_turn_id(),
        "request_id": request_id,
        "tool": &input.tool,
        "arguments": &input.arguments,
        "review_of": &input.review_of,
    });
    serde_json::to_vec(&identity)
        .map(|bytes| format!("request:{}", crate::activity::hash(&bytes)))
        .unwrap_or_else(|_| Uuid::new_v4().to_string())
}

const INVOKE: &str = "invoke";
const CLOSE_REPOSITORY: &str = "close_repository";

enum InvocationPermit {
    Foreground(lease::ForegroundPermit),
}

impl InvocationPermit {
    fn keep_alive(&self) {
        match self {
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
        "manage_skills" | "manage_components" => global_package_control(runner, call).await,
        MANAGE_WORKSPACES => manage_workspaces(runner, call).await,
        OPEN_REPOSITORY => open_repository(runner, call, runner_slug, cancellation).await,
        QUERY_HISTORY => query_history(runner, call),
        READ_LOG_ITEM => read_log_item(runner, call),
        OPEN_EPHEMERAL_WORKSPACE => {
            open_ephemeral_workspace(runner, call, runner_slug, cancellation).await
        }
        RUNNER_MEMORY => runner_memory(runner, call).await,
        INVOKE => invoke(runner, call, colab_offload_enabled, cancellation).await,
        CLOSE_REPOSITORY | "finalize_turn" => close_repository(runner, call).await,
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
        // The transport owns restart after this response; starting it here races
        // the reply and duplicates the generation-host/legacy restart path.
        if runner.generation_token().is_none() {
            crate::resource_resolver::Resolver::new(&runner.config_dir).startup("core.desktop")?;
        }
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

fn generated_artifact_id(path: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(b"developer-artifact\0");
    hash.update(path.trim().as_bytes());
    let digest = hash.finalize();
    let hex = digest
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("artifact-{hex}")
}

fn enrich_registered_artifact_share_metadata(
    value: &mut Value,
    runner_slug: &str,
    local_origin: &str,
    public_origin: Option<&str>,
) -> Result<()> {
    let Some(artifacts) = value.get_mut("artifacts").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    for artifact in artifacts {
        let Some(object) = artifact.as_object_mut() else { continue; };
        let Some(id) = object.get("id").and_then(Value::as_str).map(str::to_owned) else { continue; };
        let Some(path) = object.get("path").and_then(Value::as_str).map(str::to_owned) else { continue; };
        object.insert("local_path".into(), json!(path.clone()));
        let stale = object.get("stale").and_then(Value::as_bool).unwrap_or(true);
        if !stale && Path::new(&path).is_file() {
            object.insert(
                "local_url".into(),
                json!(artifact_content_url(local_origin, runner_slug, &id)?),
            );
            if let Some(public_origin) = public_origin {
                object.insert(
                    "online_url".into(),
                    json!(artifact_content_url(public_origin, runner_slug, &id)?),
                );
            }
        }
    }
    Ok(())
}

async fn manage_artifacts(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let mut arguments = call.arguments.clone();
    arguments.remove("runner");
    let action = arguments
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    if action == "register"
        && arguments
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_none()
        && let Some(path) = arguments
            .get("path")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
    {
        arguments.insert("id".into(), json!(generated_artifact_id(path)));
    }
    let linkage_arguments = arguments.clone();
    arguments.remove("lease");
    arguments.remove("work_session");
    arguments.remove("turn_id");
    match crate::artifacts::manage(&runner.config_dir, &arguments) {
        Ok(mut value) => {
            if action == "register" {
                let public_origin = runner.public_origin();
                enrich_registered_artifact_share_metadata(
                    &mut value,
                    &runner.slug,
                    &runner.local_origin(),
                    public_origin.as_deref(),
                )?;
                let linkage = artifact_turn_linkage(runner, &linkage_arguments);
                if let Some(object) = value.as_object_mut() {
                    object.insert("turn_linkage".into(), linkage);
                }
            }
            crate::server::notify_repository_outputs(runner);
            structured(value)
        }
        Err(error) => Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        )),
    }
}

fn artifact_registration_log_id(turn_id: &str, artifact_id: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(b"artifact-registration\0");
    hash.update(turn_id.as_bytes());
    hash.update(b"\0");
    hash.update(artifact_id.as_bytes());
    let digest = hash.finalize();
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("artifact-registration-{hex}")
}

fn artifact_turn_linkage(runner: &Runner, arguments: &Map<String, Value>) -> Value {
    let lease_id = arguments
        .get("lease")
        .and_then(Value::as_str)
        .map(str::trim);
    let work_session = arguments
        .get("work_session")
        .and_then(Value::as_str)
        .map(str::trim);
    let turn_id = arguments
        .get("turn_id")
        .and_then(Value::as_str)
        .map(str::trim);
    let requested = lease_id.is_some() || work_session.is_some() || turn_id.is_some();
    if !requested {
        return json!({"requested":false,"linked":false,"reason":"machine_inventory_only"});
    }
    let (Some(lease_id), Some(turn_id)) = (
        lease_id.filter(|v| !v.is_empty()),
        turn_id.filter(|v| !v.is_empty()),
    ) else {
        return json!({"requested":true,"linked":false,"reason":"Turn attribution requires lease and turn_id; inventory registration succeeded"});
    };
    let Some(lease) = runner.leases.get(lease_id) else {
        return json!({"requested":true,"linked":false,"reason":"lease is not live; inventory registration succeeded"});
    };
    let session = match resolve_work_session(&lease, work_session.filter(|v| !v.is_empty())) {
        Ok(session) => session,
        Err(_) => {
            return json!({"requested":true,"linked":false,"reason":"work_session is stale, unknown, or belongs to another lease; inventory registration succeeded"});
        }
    };
    if session.current_turn_id().as_deref() != Some(turn_id) {
        return json!({"requested":true,"linked":false,"reason":"turn_id is not the exact active Turn for this repository lease; inventory registration succeeded"});
    }
    let Some(artifact_id) = arguments
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
    else {
        return json!({"requested":true,"linked":false,"reason":"registered artifact id is unavailable; inventory registration succeeded"});
    };
    let artifact = match crate::artifacts::registered(&runner.config_dir, artifact_id) {
        Ok(Some(artifact)) => artifact,
        Ok(None) => {
            return json!({"requested":true,"linked":false,"reason":"registered artifact cannot be resolved; inventory registration succeeded"});
        }
        Err(error) => {
            return json!({"requested":true,"linked":false,"reason":format!("registered artifact lookup failed: {error:#}")});
        }
    };
    if artifact.stale || !artifact.path.is_file() {
        return json!({"requested":true,"linked":false,"reason":"registered artifact is stale, missing, or not a file; inventory registration succeeded"});
    }
    let canonical_path = match std::fs::canonicalize(&artifact.path) {
        Ok(path) => path,
        Err(error) => {
            return json!({"requested":true,"linked":false,"reason":format!("registered artifact path cannot be canonicalized: {error}")});
        }
    };
    let relative = match canonical_path.strip_prefix(&lease.canonical_repository) {
        Ok(path) if !path.as_os_str().is_empty() => path.to_string_lossy().replace('\\', "/"),
        _ => {
            return json!({"requested":true,"linked":false,"reason":"registered artifact is outside the leased repository; inventory registration succeeded"});
        }
    };
    let label = canonical_path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(artifact_id)
        .to_string();
    let metadata = json!({
        "inventory_artifact_id": artifact.id,
        "repository_relative_path": relative,
        "sha256": artifact.sha256,
        "package_type": artifact.package_type,
        "source_turn": turn_id,
    });
    let history = match repository_history(runner, &lease) {
        Ok(history) => history,
        Err(error) => {
            return json!({"requested":true,"linked":false,"reason":format!("repository history is unavailable: {error:#}")});
        }
    };
    let created_at = crate::activity::now();
    let inserted = match history.append_artifact_once(
        crate::repository_history::AutoArtifactWrite {
            artifact_id,
            turn_id,
            created_at,
            label: &label,
            uri: &relative,
            metadata: Some(&metadata),
        },
    ) {
        Ok(inserted) => inserted,
        Err(error) => {
            return json!({"requested":true,"linked":false,"reason":format!("Turn artifact linkage failed: {error:#}")});
        }
    };
    let log_id = artifact_registration_log_id(turn_id, artifact_id);
    let summary = format!("Artifact registered: {label}");
    let detail = json!({"inventory_artifact_id":artifact_id,"repository_relative_path":relative});
    if let Err(error) = history.append_log_item_auto(crate::repository_history::AutoLogItemWrite {
        item_id: &log_id,
        turn_id,
        occurred_at: created_at,
        kind: "artifact_registered",
        tool: Some(MANAGE_ARTIFACTS),
        summary: &summary,
        status: Some("success"),
        request_preview: None,
        result_preview: None,
        detail: Some(&detail),
    }) {
        return json!({"requested":true,"linked":true,"created":inserted,"chronology":false,"reason":format!("Turn artifact linked but chronology append failed: {error:#}")});
    }
    session.changed.notify_waiters();
    json!({
        "requested": true,
        "linked": true,
        "created": inserted,
        "chronology": true,
        "artifact_id": artifact_id,
        "turn_id": turn_id,
        "repository_relative_path": relative,
    })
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

async fn global_package_control(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let mut operation = if call.name == "manage_skills" {
        let parsed: ManageSkillsInput = match input(call) {
            Ok(value) => value,
            Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
        };
        if let Err(message) = parsed.validate() {
            return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
        }
        serde_json::to_value(parsed)?
    } else {
        let parsed: ManageComponentsInput = match input(call) {
            Ok(value) => value,
            Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
        };
        if let Err(message) = parsed.validate() {
            return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
        }
        serde_json::to_value(parsed)?
    };
    operation
        .as_object_mut()
        .context("Global operation must be an object")?
        .remove("runner");
    let result = if call.name == "manage_components" {
        crate::server::component_operation(runner, serde_json::from_value(operation)?).await
    } else {
        let action = operation["action"]
            .as_str()
            .context("Skill action is missing")?;
        if action == "list" {
            let _transition = runner.project_transition.read().await;
            crate::skills::manage(&runner.config_dir, operation.as_object().unwrap())
        } else {
            let _transition = runner.project_transition.write().await;
            crate::skills::manage(&runner.config_dir, operation.as_object().unwrap())
        }
    };
    match result {
        Ok(value) => structured(value),
        Err(error) => Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        )),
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
        return open_ephemeral_workspace_output(runner, existing, &input);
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
    let entry = Arc::new(Lease::new(
        token, workspace, built.runtime,
        crate::activity::transport::current_host_session_hash(),
    ));
    if let Err(InsertRefusal::RepositoryInUse) = runner.leases.insert_exclusive(Arc::clone(&entry))
    {
        drop(project_read);
        entry.runtime.close().await;
        if let Some(existing) = runner.leases.get_by_workspace(&entry.workspace.id) {
            return open_ephemeral_workspace_output(runner, existing, &input);
        }
        return Ok(tool_error(
            ToolErrorContentCode::RepositoryInUse,
            "workspace lease changed concurrently during open_ephemeral_workspace",
        ));
    }
    drop(project_read);
    open_ephemeral_workspace_output(runner, entry, &input)
}

fn open_ephemeral_workspace_output(
    runner: &Runner, lease: Arc<Lease>, input: &OpenEphemeralWorkspaceInput,
) -> Result<Outcome> {
    if lease.conversation_conflicts(crate::activity::transport::current_host_session_hash().as_deref()) {
        return Ok(tool_error(ToolErrorContentCode::SessionMismatch,
            "workspace lease belongs to another host conversation"));
    }
    let session = open_access_session(&lease, input.title.as_deref())?;
    let turn = match ensure_request_turn(runner, &lease, &session,
        input.interaction_id.as_deref(), Some(&input.user_prompt), input.title.as_deref(), None) {
        Ok(turn) => turn,
        Err(outcome) => return Ok(outcome),
    };
    let tools = match lease.runtime.catalog_output() {
        Ok(tools) => tools,
        Err(failure) => return core_failure(failure),
    };
    let instructions = format!(
        "{}\n\n{}. Workspace: durable ephemeral {}. Capabilities: {}. Need any capability, tool or Skill? Query `discover_tools` in natural language; Workers AI semantic ranking searches the current catalog with lexical fallback, and exact-name lookup returns the authoritative schema. Do not assume a capability is unavailable before querying. Use invoke with the returned lease, turn_id and work_session; latest linked_event_id is review_of. Ask owner only through review.owner_input_requests and keep the Turn open while waiting. Finalize terminal work, then close_repository.",
        crate::engineering::bootstrap_instructions(&lease.project_instructions),
        lease.runtime.execution_instruction(),
        lease.workspace.id,
        lease.runtime.capability_summary()
    );
    structured(json!({
        "lease": lease.token(),
        "conversation_id": session.id,
        "work_session": session.id,
        "turn_id": turn.turn_id,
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
        || repository == lease.project_repository().to_string_lossy()
    {
        Ok(())
    } else {
        Err(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "query_history repository assertion does not match the live lease repository",
        ))
    }
}

fn repository_history_for_repository(
    runner: &Runner,
    repository: &std::path::Path,
) -> Result<crate::repository_history::RepositoryHistory> {
    let history =
        crate::repository_history::RepositoryHistory::open(&runner.config_dir, repository)?;
    if history.is_empty()? {
        let legacy = crate::activity::history_export(&runner.config_dir, repository)?;
        if !legacy.is_empty() {
            history.import_legacy_activity(&legacy)?;
        }
    }
    Ok(history)
}

fn repository_history(
    runner: &Runner,
    lease: &Lease,
) -> Result<crate::repository_history::RepositoryHistory> {
    repository_history_for_repository(runner, &lease.canonical_repository)
}

fn conversation_value(
    history: &crate::repository_history::RepositoryHistory,
    conversation_id: &str,
) -> Result<Value> {
    let conversation = history
        .conversation(conversation_id)?
        .context("repository history Conversation is unavailable")?;
    Ok(json!({
        "conversation_id": conversation.conversation_id,
        "created_at": conversation.created_at,
        "updated_at": conversation.updated_at,
        "turn_count": conversation.turn_count,
        "current_turn_id": conversation.current_turn_id,
        "metadata": conversation.metadata,
    }))
}

fn turn_metadata_value(
    history: &crate::repository_history::RepositoryHistory,
    turn: &crate::repository_history::TurnRecord,
) -> Result<Value> {
    let (log_count, artifact_count) = history.turn_counts(&turn.turn_id)?;
    let mut metadata = turn.metadata.clone().unwrap_or_else(|| json!({}));
    let object = metadata
        .as_object_mut()
        .context("Turn metadata must be an object")?;
    object.insert("log_count".into(), json!(log_count));
    object.insert("artifact_count".into(), json!(artifact_count));
    if let Some(prompt_bytes) = turn.prompt_bytes.as_ref() {
        let prompt = String::from_utf8_lossy(prompt_bytes);
        let preview = prompt.chars().take(240).collect::<String>();
        object.insert("prompt_preview".into(), json!(preview));
    }
    Ok(metadata)
}

fn turn_header_value(
    history: &crate::repository_history::RepositoryHistory,
    turn: &crate::repository_history::TurnRecord,
) -> Result<Value> {
    let (log_count, artifact_count) = history.turn_counts(&turn.turn_id)?;
    let prompt_preview = turn.prompt_bytes.as_ref().map(|bytes| {
        String::from_utf8_lossy(bytes)
            .chars()
            .take(240)
            .collect::<String>()
    });
    Ok(json!({
        "turn_id": turn.turn_id,
        "conversation_id": turn.conversation_id,
        "ordinal": turn.ordinal,
        "started_at": turn.started_at,
        "completed_at": turn.completed_at,
        "status": turn.status,
        "hydrated": false,
        "title": turn.title,
        "metadata": {
            "log_count":log_count,"artifact_count":artifact_count,"prompt_preview":prompt_preview,
            "continuation": turn.metadata.as_ref()
                .and_then(|metadata| metadata.pointer("/continuation/state"))
                .map(|state| json!({"state":state})),
        },
    }))
}

fn compact_log_value(item: crate::repository_history::LogItemRecord) -> Value {
    json!({
        "item_id": item.item_id,
        "ordinal": item.ordinal,
        "occurred_at": item.occurred_at,
        "kind": item.kind,
        "tool": item.tool,
        "summary": item.summary,
        "status": item.status,
        "request_preview": item.request_preview,
        "result_preview": item.result_preview,
        "detail_available": item.detail_sha256.is_some(),
    })
}

fn artifact_content_url(origin: &str, runner_slug: &str, artifact_id: &str) -> Result<String> {
    let mut url = reqwest::Url::parse(&format!(
        "{}/r/{}/artifacts/content",
        origin.trim_end_matches('/'),
        runner_slug
    ))
    .context("artifact content origin is invalid")?;
    url.query_pairs_mut().append_pair("id", artifact_id);
    Ok(url.into())
}

fn repository_artifact_value(
    runner: &Runner,
    item: crate::repository_history::RepositoryArtifactRecord,
    registered: Option<&crate::artifacts::RegisteredArtifact>,
) -> Result<Value> {
    let content_available =
        registered.is_some_and(|artifact| !artifact.stale && artifact.path.is_file());
    let stale = item.artifact.stale || registered.is_none_or(|artifact| artifact.stale);

    let mut value = json!({
        "artifact_id": item.artifact.artifact_id,
        "turn_id": item.artifact.turn_id,
        "conversation_id": item.conversation_id,
        "ordinal": item.artifact.ordinal,
        "created_at": item.artifact.created_at,
        "label": item.artifact.label,
        "uri": item.artifact.uri,
        "stale": stale,
        "metadata": item.artifact.metadata,
        "source_turn_deleted": item.source_turn_deleted,
        "preferred_access": "local",
        "content_available": content_available,
    });

    if let Some(artifact) = registered {
        value["local_path"] = json!(artifact.path.to_string_lossy().into_owned());
        if content_available {
            value["local_url"] = json!(artifact_content_url(
                &runner.local_origin(),
                &runner.slug,
                &item.artifact.artifact_id,
            )?);
            if let Some(public_origin) = runner.public_origin() {
                value["online_url"] = json!(artifact_content_url(
                    &public_origin,
                    &runner.slug,
                    &item.artifact.artifact_id,
                )?);
            }
        }
    }
    Ok(value)
}

fn repository_artifact_page_value(
    runner: &Runner,
    history: &crate::repository_history::RepositoryHistory,
    cursor: Option<&str>,
    limit: usize,
) -> Result<Value> {
    let cursor = cursor
        .map(crate::repository_history::decode_repository_artifact_cursor)
        .transpose()?;
    let (items, next) = history.repository_artifact_page(cursor.as_ref(), limit)?;
    let registered = crate::artifacts::registered_snapshots(&runner.config_dir)?;
    let items = items
        .into_iter()
        .map(|item| {
            let inventory = registered.get(&item.artifact.artifact_id);
            let title: Option<String> = history.turn_title(&item.artifact.turn_id)?;
            let mut value = repository_artifact_value(runner, item, inventory)?;
            value["source_turn_title"] = json!(title);
            Ok(value)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({
        "items": items,
        "has_more": next.is_some(),
        "next_cursor": next
            .as_ref()
            .map(crate::repository_history::encode_repository_artifact_cursor)
            .transpose()?,
    }))
}

fn conversation_page_value(
    history: &crate::repository_history::RepositoryHistory,
    cursor: Option<&str>,
    limit: usize,
) -> Result<Value> {
    let (values, next) = history.conversation_page(cursor, limit)?;
    Ok(json!({
        "conversations": values.into_iter().map(|value| json!({
            "conversation_id":value.conversation_id,"created_at":value.created_at,
            "updated_at":value.updated_at,"turn_count":value.turn_count,
            "current_turn_id":value.current_turn_id,"metadata":value.metadata,
        })).collect::<Vec<_>>(),
        "turns":[],"has_more":next.is_some(),"next_cursor":next,
    }))
}

fn selected_turn_value(
    history: &crate::repository_history::RepositoryHistory,
    turn: crate::repository_history::TurnRecord,
    view: &str,
    query: TurnHydrationQuery<'_>,
) -> Result<Value> {
    // Do not build the full Turn bundle and discard fields: each branch reads only its evidence.
    let mut value = turn_header_value(history, &turn)?;
    value.as_object_mut().unwrap().remove("metadata");
    match view {
        "details" => {
            // Owner Console expansion must not read the prompt body. Keep one bounded
            // request for execution evidence; the prompt has its own explicit view.
            for evidence in ["logs", "artifacts"] {
                let selected = selected_turn_value(history, turn.clone(), evidence, query)?;
                for (key, field) in selected.as_object().unwrap() {
                    if key.starts_with("log_") || key.starts_with("artifact") {
                        value[key] = field.clone();
                    }
                }
            }
            value["metadata"] = json!({"final_state": turn.metadata
                .as_ref().and_then(|metadata| metadata.get("final_state"))});
            value["hydrated"] = json!(true);
        }
        "prompt" => {
            value["user_prompt"] = json!(
                turn.prompt_bytes
                    .map(String::from_utf8)
                    .transpose()
                    .context("Turn prompt is not UTF-8")?
            )
        }
        "logs" => {
            let cursor = query
                .log_cursor
                .map(crate::repository_history::decode_log_cursor)
                .transpose()?;
            let (items, next) = history.log_page(
                &turn.turn_id,
                cursor.as_ref(),
                query.log_limit,
                query.tool,
                query.kind,
                query.status,
            )?;
            value["log_items"] =
                json!(items.into_iter().map(compact_log_value).collect::<Vec<_>>());
            value["log_has_more"] = json!(next.is_some());
            value["log_next_cursor"] = json!(
                next.as_ref()
                    .map(crate::repository_history::encode_log_cursor)
                    .transpose()?
            );
        }
        "artifacts" => {
            let cursor = query
                .artifact_cursor
                .map(crate::repository_history::decode_artifact_cursor)
                .transpose()?;
            let (items, next) =
                history.artifact_page(&turn.turn_id, cursor.as_ref(), query.artifact_limit)?;
            value["artifacts"] = json!(items.into_iter().map(|item| json!({
                "artifact_id":item.artifact_id,"ordinal":item.ordinal,"created_at":item.created_at,
                "label":item.label,"uri":item.uri,"stale":item.stale,"metadata":item.metadata,
            })).collect::<Vec<_>>());
            value["artifact_has_more"] = json!(next.is_some());
            value["artifact_next_cursor"] = json!(
                next.as_ref()
                    .map(crate::repository_history::encode_artifact_cursor)
                    .transpose()?
            );
        }
        "final_state" => {
            value["metadata"] = json!({"final_state":turn.metadata
            .as_ref().and_then(|metadata| metadata.get("final_state"))})
        }
        _ => anyhow::bail!("Unsupported Turn history view"),
    }
    Ok(value)
}

#[derive(Clone, Copy)]
struct TurnHydrationQuery<'a> {
    log_cursor: Option<&'a str>,
    log_limit: usize,
    artifact_cursor: Option<&'a str>,
    artifact_limit: usize,
    tool: Option<&'a str>,
    kind: Option<&'a str>,
    status: Option<&'a str>,
}

fn hydrated_turn_value(
    history: &crate::repository_history::RepositoryHistory,
    turn: crate::repository_history::TurnRecord,
    query: TurnHydrationQuery<'_>,
) -> Result<Value> {
    let cursor = query
        .log_cursor
        .map(crate::repository_history::decode_log_cursor)
        .transpose()?;
    let (log_items, next) = history.log_page(
        &turn.turn_id,
        cursor.as_ref(),
        query.log_limit,
        query.tool,
        query.kind,
        query.status,
    )?;
    let next_cursor = next
        .as_ref()
        .map(crate::repository_history::encode_log_cursor)
        .transpose()?;
    let artifact_cursor = query
        .artifact_cursor
        .map(crate::repository_history::decode_artifact_cursor)
        .transpose()?;
    let (artifacts, artifact_next) = history.artifact_page(
        &turn.turn_id,
        artifact_cursor.as_ref(),
        query.artifact_limit,
    )?;
    let artifact_next_cursor = artifact_next
        .as_ref()
        .map(crate::repository_history::encode_artifact_cursor)
        .transpose()?;
    let metadata = turn_metadata_value(history, &turn)?;
    let user_prompt = turn
        .prompt_bytes
        .map(String::from_utf8)
        .transpose()
        .context("repository history prompt bytes are not UTF-8")?;
    let artifacts = artifacts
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
        "turn_id": turn.turn_id,
        "conversation_id": turn.conversation_id,
        "ordinal": turn.ordinal,
        "started_at": turn.started_at,
        "completed_at": turn.completed_at,
        "status": turn.status,
        "hydrated": true,
        "user_prompt": user_prompt,
        "title": turn.title,
        "metadata": metadata,
        "log_items": log_items.into_iter().map(compact_log_value).collect::<Vec<_>>(),
        "log_next_cursor": next_cursor,
        "log_has_more": next.is_some(),
        "artifact_next_cursor": artifact_next_cursor,
        "artifact_has_more": artifact_next.is_some(),
        "artifacts": artifacts,
    }))
}

fn turn_header_page_value(
    history: &crate::repository_history::RepositoryHistory,
    conversation_id: &str,
    cursor: Option<&str>,
    limit: usize,
) -> Result<Value> {
    let cursor = cursor
        .map(crate::repository_history::decode_turn_cursor)
        .transpose()?;
    let (turns, next) =
        history.evidence_turn_page(Some(conversation_id), None, None, cursor.as_ref(), limit)?;
    let next_cursor = next
        .as_ref()
        .map(crate::repository_history::encode_turn_cursor)
        .transpose()?;
    let turns = turns
        .iter()
        .map(|turn| turn_header_value(history, turn))
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({
        "turns": turns,
        "next_cursor": next_cursor,
        "has_more": next.is_some(),
    }))
}

#[derive(Clone, Debug, Default)]
pub(crate) struct OwnerRepositoryHistoryQuery {
    pub branch: Option<String>,
    pub view: Option<String>,
    pub scope: Option<String>,
    pub conversation_id: Option<String>,
    pub cursor: Option<String>,
    pub turn_id: Option<String>,
    pub log_cursor: Option<String>,
    pub log_limit: Option<i64>,
    pub artifact_cursor: Option<String>,
    pub artifact_limit: Option<i64>,
    pub tool: Option<String>,
    pub kind: Option<String>,
    pub status: Option<String>,
    pub limit: Option<i64>,
}

fn owner_history_limit(
    value: Option<i64>,
    default: usize,
    max: usize,
    label: &str,
) -> Result<usize> {
    let value = value.unwrap_or(default as i64);
    match usize::try_from(value) {
        Ok(value) if (1..=max).contains(&value) => Ok(value),
        _ => anyhow::bail!("{label} must be between 1 and {max}"),
    }
}

/// Resolve an owner-selected identity only inside this Project's existing Workspace histories.
pub(crate) fn owner_history_repository(
    runner: &Runner, project: &str, conversation: Option<&str>, turn: Option<&str>, item: Option<&str>,
) -> Result<std::path::PathBuf> {
    let resolved = crate::core::resolve_repository(&runner.config_dir, project)
        .map_err(|_| anyhow::anyhow!("repository history project is unavailable"))?;
    if conversation.is_none() && turn.is_none() && item.is_none() { return Ok(resolved.canonical_repository); }
    let mut matched = None;
    for (root, _) in crate::workspace::project_roots(&runner.config_dir, project, &resolved.canonical_repository)? {
        let history = repository_history_for_repository(runner, &root)?;
        let found = if let Some(item) = item {
            history.log_item_detail(item)?.is_some()
        } else if let Some(turn) = turn {
            !history.evidence_turn_page(conversation, Some(turn), Some("details"), None, 1)?.0.is_empty()
        } else { history.conversation(conversation.unwrap())?.is_some() };
        if found {
            if matched.is_some() { anyhow::bail!("owner history identity is ambiguous across Workspaces; select an exact Turn"); }
            matched = Some(root);
        }
    }
    matched.context("Selected repository Turn or Conversation is unavailable")
}

fn owner_project_turn_page(runner: &Runner, project: &str, root: &std::path::Path, cursor: Option<&str>, limit: usize, branch_filter: Option<&str>) -> Result<Value> {
    let before = cursor.map(crate::repository_history::decode_turn_cursor).transpose()?;
    let mut turns = Vec::new();
    let mut has_more = false;
    for (root, branch) in crate::workspace::project_roots(&runner.config_dir, project, root)? {
        let history = repository_history_for_repository(runner, &root)?;
        let (page, next) = history.evidence_turn_page_for_branch(None, None, None, before.as_ref(), limit, branch_filter)?;
        has_more |= next.is_some();
        let header = |turn: &crate::repository_history::TurnRecord| -> Result<Value> {
            let mut value = turn_header_value(&history, turn)?;
            value["metadata"]["git_branch"] = turn.metadata.as_ref().and_then(|m| m.pointer("/git_before/branch")).filter(|v| v.is_string()).cloned().unwrap_or_else(|| json!(branch));
            Ok(value)
        };
        for turn in page { turns.push((turn.started_at, turn.turn_id.clone(), header(&turn)?)); }
    }
    turns.sort_by(|a, b| (&b.0, &b.1).cmp(&(&a.0, &a.1)));
    has_more |= turns.len() > limit;
    turns.truncate(limit);
    let next = if has_more { turns.last().map(|(started_at, turn_id, _)| crate::repository_history::TurnPageCursor { started_at: *started_at, turn_id: turn_id.clone() }) } else { None };
    let headers: Vec<Value> = turns.into_iter().map(|(_, _, header)| header).collect();
    Ok(json!({"turns":headers,"has_more":has_more,"next_cursor":next.as_ref().map(crate::repository_history::encode_turn_cursor).transpose()?}))
}

pub(crate) fn owner_repository_history(
    runner: &Runner,
    project: &str,
    query: &OwnerRepositoryHistoryQuery,
) -> Result<Value> {
    let resolved = crate::core::resolve_repository(&runner.config_dir, project)
        .map_err(|_| anyhow::anyhow!("repository history project is unavailable"))?;
    let selected_root = owner_history_repository(runner, project, query.conversation_id.as_deref(), query.turn_id.as_deref(), None)?;
    let history = repository_history_for_repository(runner, &selected_root)?;
    let scope = query.scope.as_deref().unwrap_or("conversation");
    if !matches!(scope, "conversation" | "repository") {
        anyhow::bail!("owner history scope must be conversation or repository");
    }
    if scope == "repository" && query.conversation_id.is_some() {
        anyhow::bail!("owner repository scope cannot be combined with conversation_id");
    }
    if scope == "repository" && query.turn_id.is_some() {
        anyhow::bail!(
            "owner repository scope is header-only; hydrate a Turn with its conversation_id"
        );
    }
    if scope == "repository" && query.view.as_deref() == Some("artifacts") {
        let limit = owner_history_limit(query.artifact_limit, 20, 20, "owner history artifact_limit")?;
        let mut page = repository_artifact_page_value(runner, &history, query.cursor.as_deref(), limit)?;
        let registered = crate::artifacts::registered_snapshots(&runner.config_dir)?;
        if let Some(items) = page["items"].as_array_mut() {
            items.retain(|item| item["artifact_id"].as_str().is_some_and(|id| registered.contains_key(id)));
        }
        return Ok(page);
    }
    if query.view.as_deref() == Some("conversations") {
        let limit = owner_history_limit(query.limit, 10, 10, "owner history limit")?;
        let mut page = conversation_page_value(&history, query.cursor.as_deref(), limit)?;
        page["kind"] = json!("repository_conversations");
        page["project"] = json!(project);
        return Ok(page);
    }
    if scope == "repository" && query.view.is_none() && query.turn_id.is_none() {
        if query.log_cursor.is_some() || query.log_limit.is_some() || query.artifact_cursor.is_some() || query.artifact_limit.is_some() || query.tool.is_some() || query.kind.is_some() || query.status.is_some() {
            anyhow::bail!("owner repository history log/artifact filters require turn_id");
        }
        let limit = owner_history_limit(query.limit, 10, 10, "owner history limit")?;
        let page = owner_project_turn_page(runner, project, &resolved.canonical_repository, query.cursor.as_deref(), limit, query.branch.as_deref())?;
        let selected = history.latest_conversation()?;
        return Ok(json!({"kind":"repository_history","project":project,
            "repository":resolved.canonical_repository.to_string_lossy(),
            "conversation":selected.as_ref().map(|c| conversation_value(&history, &c.conversation_id)).transpose()?,
            "turn_id":selected.and_then(|c| c.current_turn_id),"handoff":history.handoff()?,"history":page}));
    }
    let selected = match query.conversation_id.as_deref() {
        Some(conversation_id) => history.conversation(conversation_id)?,
        None if scope == "repository" => {
            // Supersession touches both Conversations at the same timestamp. The newest
            // repository Turn, rather than that timestamp tie, owns the current identity.
            let (turns, _) = history.evidence_turn_page(None, None, None, None, 1)?;
            match turns.first() {
                Some(turn) => history.conversation(&turn.conversation_id)?,
                None => history.latest_conversation()?,
            }
        }
        None => history.latest_conversation()?,
    };
    let handoff = history.handoff()?;
    let Some(selected) = selected else {
        if query.conversation_id.is_some() {
            anyhow::bail!("Selected repository Conversation is unavailable");
        }
        return Ok(json!({
            "kind": "repository_history",
            "project": project,
            "repository": resolved.canonical_repository.to_string_lossy(),
            "conversation": Value::Null,
            "turn_id": Value::Null,
            "handoff": handoff,
            "history": {"turns": [], "has_more": false}
        }));
    };
    let conversation_id = selected.conversation_id.clone();
    let current_turn_id = selected.current_turn_id.clone();
    let conversation = conversation_value(&history, &conversation_id)?;

    let mut history_value = if let Some(turn_id) = query.turn_id.as_deref() {
        if query.cursor.is_some() {
            anyhow::bail!("owner repository history cursor cannot be combined with turn_id");
        }
        let log_limit = owner_history_limit(query.log_limit, 20, 20, "owner history log_limit")?;
        let artifact_limit =
            owner_history_limit(query.artifact_limit, 20, 20, "owner history artifact_limit")?;
        let turn = if let Some(view) = query.view.as_deref() {
            history
                .evidence_turn_page(Some(&conversation_id), Some(turn_id), Some(view), None, 1)?
                .0
                .into_iter()
                .next()
        } else {
            history.turn(&conversation_id, turn_id)?
        }
        .context("owner repository history turn is unavailable in the selected Conversation")?;
        let hydration = TurnHydrationQuery {
            log_cursor: query.log_cursor.as_deref(),
            log_limit,
            artifact_cursor: query.artifact_cursor.as_deref(),
            artifact_limit,
            tool: query.tool.as_deref(),
            kind: query.kind.as_deref(),
            status: query.status.as_deref(),
        };
        let turn = match query.view.as_deref() {
            Some(view) => selected_turn_value(&history, turn, view, hydration)?,
            None => hydrated_turn_value(&history, turn, hydration)?,
        };
        json!({"turns":[turn],"has_more":false})
    } else {
        if query.view.is_some() {
            anyhow::bail!("A Turn evidence view requires turn_id");
        }
        if query.log_cursor.is_some()
            || query.log_limit.is_some()
            || query.artifact_cursor.is_some()
            || query.artifact_limit.is_some()
            || query.tool.is_some()
            || query.kind.is_some()
            || query.status.is_some()
        {
            anyhow::bail!("owner repository history log/artifact filters require turn_id");
        }
        let limit = owner_history_limit(query.limit, 10, 10, "owner history limit")?;
        turn_header_page_value(&history, &conversation_id, query.cursor.as_deref(), limit)?
    };

    let branch = crate::workspace::project_roots(&runner.config_dir, project, &resolved.canonical_repository)?
        .into_iter().find(|(root, _)| root == &selected_root).and_then(|(_, branch)| branch);
    if let Some(turns) = history_value["turns"].as_array_mut() {
        for turn in turns { if turn["metadata"].is_null() { turn["metadata"] = json!({}); } turn["metadata"]["git_branch"] = json!(branch); }
    }
    Ok(json!({
        "kind": "repository_history",
        "project": project,
        "repository": resolved.canonical_repository.to_string_lossy(),
        "conversation": conversation,
        "turn_id": current_turn_id,
        "handoff": handoff,
        "history": history_value
    }))
}

pub(crate) fn owner_repository_history_exact(
    runner: &Runner,
    project: &str,
    repository: &Path,
    query: &OwnerRepositoryHistoryQuery,
) -> Result<Value> {
    if query.scope.as_deref().unwrap_or("conversation") != "conversation" {
        anyhow::bail!("exact repository history supports conversation scope only");
    }
    if query.view.as_deref() == Some("conversations") {
        anyhow::bail!("exact repository history requires a selected Conversation");
    }
    let history = repository_history_for_repository(runner, repository)?;
    let selected = match query.conversation_id.as_deref() {
        Some(conversation_id) => history.conversation(conversation_id)?,
        None => history.latest_conversation()?,
    };
    let handoff = history.handoff()?;
    let Some(selected) = selected else {
        if query.conversation_id.is_some() {
            anyhow::bail!("Selected repository Conversation is unavailable");
        }
        return Ok(json!({
            "kind": "repository_history",
            "project": project,
            "repository": repository.to_string_lossy(),
            "conversation": Value::Null,
            "turn_id": Value::Null,
            "handoff": handoff,
            "history": {"turns": [], "has_more": false}
        }));
    };
    let conversation_id = selected.conversation_id.clone();
    let current_turn_id = selected.current_turn_id.clone();
    let conversation = conversation_value(&history, &conversation_id)?;

    let mut history_value = if let Some(turn_id) = query.turn_id.as_deref() {
        if query.cursor.is_some() {
            anyhow::bail!("owner repository history cursor cannot be combined with turn_id");
        }
        let log_limit = owner_history_limit(query.log_limit, 20, 20, "owner history log_limit")?;
        let artifact_limit =
            owner_history_limit(query.artifact_limit, 20, 20, "owner history artifact_limit")?;
        let turn = if let Some(view) = query.view.as_deref() {
            history
                .evidence_turn_page(Some(&conversation_id), Some(turn_id), Some(view), None, 1)?
                .0
                .into_iter()
                .next()
        } else {
            history.turn(&conversation_id, turn_id)?
        }
        .context("owner repository history turn is unavailable in the selected Conversation")?;
        let hydration = TurnHydrationQuery {
            log_cursor: query.log_cursor.as_deref(),
            log_limit,
            artifact_cursor: query.artifact_cursor.as_deref(),
            artifact_limit,
            tool: query.tool.as_deref(),
            kind: query.kind.as_deref(),
            status: query.status.as_deref(),
        };
        let turn = match query.view.as_deref() {
            Some(view) => selected_turn_value(&history, turn, view, hydration)?,
            None => hydrated_turn_value(&history, turn, hydration)?,
        };
        json!({"turns":[turn],"has_more":false})
    } else {
        if query.view.is_some() {
            anyhow::bail!("A Turn evidence view requires turn_id");
        }
        if query.log_cursor.is_some()
            || query.log_limit.is_some()
            || query.artifact_cursor.is_some()
            || query.artifact_limit.is_some()
            || query.tool.is_some()
            || query.kind.is_some()
            || query.status.is_some()
        {
            anyhow::bail!("owner repository history log/artifact filters require turn_id");
        }
        let limit = owner_history_limit(query.limit, 10, 10, "owner history limit")?;
        turn_header_page_value(&history, &conversation_id, query.cursor.as_deref(), limit)?
    };

    let branch = runner
        .leases
        .live_leases()
        .into_iter()
        .find(|lease| lease.canonical_repository == repository)
        .and_then(|lease| lease.workspace.branch.clone());
    if let Some(turns) = history_value["turns"].as_array_mut() {
        for turn in turns {
            if turn["metadata"].is_null() {
                turn["metadata"] = json!({});
            }
            turn["metadata"]["git_branch"] = json!(branch);
        }
    }
    Ok(json!({
        "kind": "repository_history",
        "project": project,
        "repository": repository.to_string_lossy(),
        "conversation": conversation,
        "turn_id": current_turn_id,
        "handoff": handoff,
        "history": history_value
    }))
}

pub(crate) fn owner_repository_log_item_exact(
    runner: &Runner,
    repository: &Path,
    item_id: &str,
) -> Result<Value> {
    let history = repository_history_for_repository(runner, repository)?;
    let detail = history
        .log_item_detail(item_id)?
        .context("repository log item is unavailable")?;
    Ok(json!({
        "item_id": detail.item.item_id,
        "turn_id": detail.item.turn_id,
        "ordinal": detail.item.ordinal,
        "occurred_at": detail.item.occurred_at,
        "kind": detail.item.kind,
        "summary": detail.item.summary,
        "status": detail.item.status,
        "detail": detail.detail,
    }))
}

pub(crate) fn owner_repository_log_item(
    runner: &Runner,
    project: &str,
    item_id: &str,
) -> Result<Value> {
    let root = owner_history_repository(runner, project, None, None, Some(item_id))?;
    let history = repository_history_for_repository(runner, &root)?;
    let detail = history
        .log_item_detail(item_id)?
        .context("repository log item is unavailable")?;
    Ok(json!({
        "item_id": detail.item.item_id,
        "turn_id": detail.item.turn_id,
        "ordinal": detail.item.ordinal,
        "occurred_at": detail.item.occurred_at,
        "kind": detail.item.kind,
        "summary": detail.item.summary,
        "status": detail.item.status,
        "detail": detail.detail,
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
    let session = current_work_session(&lease);
    let history = match if !lease.project_name.is_empty() && (input.conversation_id.is_some() || input.turn_id.is_some()) {
        owner_history_repository(runner, &lease.project_name, input.conversation_id.as_deref(), input.turn_id.as_deref(), None)
            .and_then(|root| repository_history_for_repository(runner, &root))
    } else { repository_history(runner, &lease) } {
        Ok(history) => history,
        Err(error) => return Ok(history_error(error)),
    };
    let conversation_id = input.conversation_id.as_deref().unwrap_or(&session.id);
    let conversation = match conversation_value(&history, conversation_id) {
        Ok(value) => value,
        Err(error) => return Ok(history_error(error)),
    };

    if input.scope.as_deref() == Some("repository") && input.view.is_none() && input.turn_id.is_none() {
        if input.conversation_id.is_some() {
            return Ok(tool_error(ToolErrorContentCode::InvalidConfig, "Repository scope cannot be combined with conversation_id"));
        }
        let limit = match history_limit(input.limit, 10, 10, "query_history limit") {
            Ok(limit) => limit, Err(outcome) => return Ok(outcome),
        };
        let page = owner_project_turn_page(runner, &lease.project_name, lease.project_repository(), input.cursor.as_deref(), limit, input.branch.as_deref())?;
        return Ok(Outcome::Tool(mcp::structured_result(json!({"kind":"turn_bundles", "conversation":conversation,
            "turns":page["turns"], "has_more":page["has_more"], "next_cursor":page["next_cursor"]}))));
    }
    let value = if input.scope.as_deref() == Some("repository")
        && input.view.as_deref() == Some("artifacts")
        && input.turn_id.is_none()
    {
        if input.conversation_id.is_some() {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "Repository artifact history cannot be combined with conversation_id",
            ));
        }
        if input.log_cursor.is_some()
            || input.artifact_cursor.is_some()
            || input.tool.is_some()
            || input.kind.is_some()
            || input.status.is_some()
        {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "Repository artifact history uses cursor plus artifact_limit; Turn evidence filters require turn_id",
            ));
        }
        let artifact_limit =
            match history_limit(input.artifact_limit, 20, 20, "query_history artifact_limit") {
                Ok(limit) => limit,
                Err(outcome) => return Ok(outcome),
            };
        let repository_artifacts = match repository_artifact_page_value(
            runner,
            &history,
            input.cursor.as_deref(),
            artifact_limit,
        ) {
            Ok(page) => page,
            Err(error) => return Ok(history_error(error)),
        };
        json!({
            "kind": "turn_bundles",
            "conversation": conversation,
            "turns": [],
            "has_more": repository_artifacts
                .get("has_more")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            "next_cursor": repository_artifacts.get("next_cursor").cloned().unwrap_or(Value::Null),
            "repository_artifacts": repository_artifacts,
        })
    } else if input.view.as_deref() == Some("conversations") {
        if input.turn_id.is_some() {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "Conversation listing cannot be combined with turn_id",
            ));
        }
        let limit = match history_limit(input.limit, 10, 10, "query_history limit") {
            Ok(limit) => limit,
            Err(outcome) => return Ok(outcome),
        };
        let mut page = match conversation_page_value(&history, input.cursor.as_deref(), limit) {
            Ok(page) => page,
            Err(error) => return Ok(history_error(error)),
        };
        page["kind"] = json!("turn_bundles");
        page["conversation"] = conversation;
        page
    } else if let Some(turn_id) = input.turn_id.as_deref() {
        if input.cursor.is_some() {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "query_history cursor cannot be combined with turn_id",
            ));
        }
        let log_limit = match history_limit(input.log_limit, 20, 20, "query_history log_limit") {
            Ok(limit) => limit,
            Err(outcome) => return Ok(outcome),
        };
        let artifact_limit =
            match history_limit(input.artifact_limit, 20, 20, "query_history artifact_limit") {
                Ok(limit) => limit,
                Err(outcome) => return Ok(outcome),
            };
        let selected = if let Some(view) = input.view.as_deref() {
            history
                .evidence_turn_page(Some(conversation_id), Some(turn_id), Some(view), None, 1)
                .map(|(turns, _)| turns.into_iter().next())
        } else {
            history.turn(conversation_id, turn_id)
        };
        let turn = match selected {
            Ok(Some(turn)) => turn,
            Ok(None) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    "query_history turn_id is unavailable in the current Conversation",
                ));
            }
            Err(error) => return Ok(history_error(error)),
        };
        let query = TurnHydrationQuery {
            log_cursor: input.log_cursor.as_deref(),
            log_limit,
            artifact_cursor: input.artifact_cursor.as_deref(),
            artifact_limit,
            tool: input.tool.as_deref(),
            kind: input.kind.as_deref(),
            status: input.status.as_deref(),
        };
        let turn = match input.view.as_deref().map_or_else(
            || hydrated_turn_value(&history, turn.clone(), query),
            |view| selected_turn_value(&history, turn.clone(), view, query),
        ) {
            Ok(turn) => turn,
            Err(error) => return Ok(history_error(error)),
        };
        json!({
            "kind": "turn_bundles",
            "conversation": conversation,
            "turns": [turn],
            "has_more": false,
        })
    } else if input.view.is_some() || input.scope.as_deref() == Some("repository") {
        if input.scope.as_deref() == Some("repository") && input.conversation_id.is_some() {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "Repository scope cannot be combined with conversation_id",
            ));
        }
        if input.log_cursor.is_some() || input.artifact_cursor.is_some() {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "Evidence continuation cursors require turn_id and conversation_id",
            ));
        }
        let limit = match history_limit(input.limit, 10, 10, "query_history limit") {
            Ok(limit) => limit,
            Err(outcome) => return Ok(outcome),
        };
        let cursor = match input
            .cursor
            .as_deref()
            .map(crate::repository_history::decode_turn_cursor)
            .transpose()
        {
            Ok(cursor) => cursor,
            Err(error) => return Ok(history_error(error)),
        };
        let page = if input.scope.as_deref() == Some("repository") {
            history.evidence_turn_page(None, None, input.view.as_deref(), cursor.as_ref(), limit)
        } else {
            history.evidence_turn_page(
                Some(conversation_id),
                None,
                input.view.as_deref(),
                cursor.as_ref(),
                limit,
            )
        };
        let (turns, next) = match page {
            Ok(page) => page,
            Err(error) => return Ok(history_error(error)),
        };
        let query = TurnHydrationQuery {
            log_cursor: None,
            artifact_cursor: None,
            log_limit: match history_limit(input.log_limit, 20, 20, "query_history log_limit") {
                Ok(limit) => limit,
                Err(outcome) => return Ok(outcome),
            },
            artifact_limit: match history_limit(
                input.artifact_limit,
                20,
                20,
                "query_history artifact_limit",
            ) {
                Ok(limit) => limit,
                Err(outcome) => return Ok(outcome),
            },
            tool: input.tool.as_deref(),
            kind: input.kind.as_deref(),
            status: input.status.as_deref(),
        };
        let turns = match turns
            .into_iter()
            .map(|turn| match input.view.as_deref() {
                Some(view) => selected_turn_value(&history, turn, view, query),
                None => turn_header_value(&history, &turn),
            })
            .collect::<Result<Vec<_>>>()
        {
            Ok(turns) => turns,
            Err(error) => return Ok(history_error(error)),
        };
        json!({"kind":"turn_bundles", "conversation":conversation, "turns":turns,
            "has_more":next.is_some(),
            "next_cursor":next.as_ref().map(crate::repository_history::encode_turn_cursor).transpose()?})
    } else {
        if input.view.is_some() {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "A Turn evidence view requires turn_id",
            ));
        }
        if input.log_cursor.is_some()
            || input.log_limit.is_some()
            || input.artifact_cursor.is_some()
            || input.artifact_limit.is_some()
            || input.tool.is_some()
            || input.kind.is_some()
            || input.status.is_some()
        {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "query_history log_cursor/log_limit/artifact_cursor/artifact_limit/tool/kind/status require turn_id",
            ));
        }
        let limit = match history_limit(input.limit, 10, 10, "query_history limit") {
            Ok(limit) => limit,
            Err(outcome) => return Ok(outcome),
        };
        let mut page =
            match turn_header_page_value(&history, conversation_id, input.cursor.as_deref(), limit)
            {
                Ok(value) => value,
                Err(error) => return Ok(history_error(error)),
            };
        let object = page
            .as_object_mut()
            .context("query_history page is not an object")?;
        object.insert("kind".into(), json!("turn_bundles"));
        object.insert("conversation".into(), conversation);
        page
    };
    let output: QueryHistoryOutput =
        serde_json::from_value(value).context("failed to construct query_history output")?;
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
    let mut input: OpenRepositoryInput = match input(call) {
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

    // Worktree creation changes Project Git metadata. Reuse the existing async
    // configuration transition barrier, never a second source-work lock map.
    let branch_transition = if input.branch.is_some() {
        Some(runner.project_transition.write().await)
    } else { None };
    let project_read = if branch_transition.is_none() {
        match runner.project_transition.try_read() {
            Ok(guard) => Some(guard),
            Err(_) => return Ok(tool_error(ToolErrorContentCode::ExecutionInProgress,
                "Runner configuration is changing; retry the same open_repository call")),
        }
    } else { None };
    let snapshot = match core::resolve_repository(&runner.config_dir, &input.repository) {
        Ok(snapshot) => snapshot,
        Err(failure) => return core_failure(failure),
    };
    let project_workspace = crate::workspace::repository(&runner.config_dir, &snapshot.project_name, &snapshot.canonical_repository)?;
    let host_owner = crate::activity::transport::current_host_session_hash();
    // Existing histories are the branch assignment authority, not a second registry.
    let mut assignment = None;
    for (root, branch) in crate::workspace::project_roots(&runner.config_dir, &snapshot.project_name, &snapshot.canonical_repository)? {
        let history = repository_history_for_repository(runner, &root)?;
        if let Some(id) = history.bound_conversation(host_owner.as_deref(), input.conversation_id.as_deref())? {
            let branch = history.conversation(&id)?.and_then(|value| value.metadata)
                .and_then(|value| value.get("workspace_branch").cloned())
                .map(|value| value.as_str().map(str::to_owned))
                .unwrap_or_else(|| if root == snapshot.canonical_repository { None } else { branch });
            if assignment.is_some() {
                return Ok(tool_error(ToolErrorContentCode::SessionMismatch, "Conversation is bound to multiple Workspaces; select an exact Conversation before continuing"));
            }
            assignment = Some((root, branch));
        }
    }
    let mut reassigned_from = None;
    if let Some((root, branch)) = assignment {
        if input.branch.is_none() {
            input.branch = branch;
        } else if branch != input.branch {
            if input.authorize_branch_change != Some(true) {
                return Ok(tool_error(ToolErrorContentCode::InvalidConfig, "Conversation branch is already assigned; creating or changing it requires explicit owner authorization via authorize_branch_change"));
            }
            reassigned_from = Some(root);
        }
    }
    if input.branch.is_some() && input.base_ref.is_some() && input.authorize_branch_change != Some(true) {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, "Branch creation requires explicit owner authorization via authorize_branch_change"));
    }
    let candidate_owner = host_owner.clone().or_else(|| input.conversation_id.as_ref().map(|id| format!("explicit:{id}")));
    let candidate_id = crate::workspace::requested_id(&project_workspace, input.branch.as_deref());
    if input.take_over == Some(true) && input.branch.is_none() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, "take_over requires an explicit branch"));
    }
    let mut previous_owners = runner.leases.repository_owner_conflicts(&snapshot.canonical_repository,
        &candidate_id, input.branch.as_deref(), candidate_owner.as_deref());
    if !previous_owners.is_empty() && input.take_over != Some(true) {
        return Ok(tool_error(ToolErrorContentCode::RepositoryInUse,
            &format!("branch {:?} already has another live owner. If the owner explicitly requests handover, retry with take_over=true after previous work has stopped; otherwise continue or close the existing session", input.branch)));
    }
    if let Some(root) = reassigned_from.as_ref() {
        if let Some(previous) = runner.leases.get_by_repository_for_conversation(root, candidate_owner.as_deref()) {
            if !previous_owners.iter().any(|owner| owner.token() == previous.token()) { previous_owners.push(previous); }
        }
    }
    // Fence every previous owner before checking idleness. Existing execution
    // transitions prevent a late invocation from racing the ownership transfer.
    let mut previous_transitions = Vec::new();
    for previous in &previous_owners {
        if let Err(error) = previous.workspace.verify_branch() {
            return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &error.to_string()));
        }
        let transition = match previous.execution.begin_repository_transition() {
            Ok(transition) => transition,
            Err(conflict) => return Ok(execution_conflict(conflict, "branch takeover")),
        };
        let mut running_work = false;
        for job in crate::host_job::running_jobs(&runner.config_dir, &previous.canonical_repository)? {
            if crate::host_job::correlation(&runner.config_dir, &previous.canonical_repository, &job.job_id)?
                .is_none_or(|owner| owner.turn_scoped) {
                running_work = true;
                break;
            }
        }
        if transition.foreground_count() != 0
            || runner.leases.repository_has_active_work(&previous.canonical_repository)
            || running_work {
            return Ok(tool_error(ToolErrorContentCode::ExecutionInProgress,
                "Previous branch work is still running. Finish or stop it using existing execution controls, then retry the same owner-requested takeover; two owners will never run together"));
        }
        previous_transitions.push(transition);
    }
    let workspace = match crate::workspace::repository_branch(&runner.config_dir, &snapshot.project_name,
        &snapshot.canonical_repository, input.branch.as_deref(), input.base_ref.as_deref()) {
        Ok(workspace) => workspace,
        Err(error) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &error.to_string())),
    };
    for (previous, transition) in previous_owners.iter().zip(&previous_transitions) {
        if let Ok(session) = resolve_work_session(previous, None) {
            if let Some(turn_id) = session.current_turn_id() {
                let history = repository_history(runner, previous)?;
                if history.turn(&session.id, &turn_id)?.is_some_and(|turn| turn.status == "active") {
                    history.finalize_turn_with_state(&session.id, &turn_id, crate::activity::now(), "interrupted",
                        Some(&json!({"outcome":"interrupted","summary":"Branch handed over on explicit owner request","reason":"owner_requested_branch_takeover"})))?;
                    #[cfg(target_os = "linux")]
                    if let Err(error) = crate::linux_browser::close_turn_targets(&runner.config_dir,
                        &previous.canonical_repository, &session.id, &turn_id).await { eprintln!("{error:#}"); }
                }
            }
            session.changed.notify_waiters();
        }
        transition.mark_closing();
        previous.runtime.close().await;
        runner.leases.remove(&previous.token());
        previous.activity.changed.notify_waiters();
    }
    let conversation_owner_hash = host_owner.clone();
    let conversation =
        match repository_history_for_repository(runner, &workspace.root).and_then(
            |history| {
                history.resolve_conversation(
                    conversation_owner_hash.as_deref(),
                    if reassigned_from.is_some() { None } else { input.conversation_id.as_deref() },
                    crate::activity::now(),
                )
            },
        ) {
            Ok(conversation) => conversation,
            Err(error) => {
                return Ok(tool_error(
                    ToolErrorContentCode::SessionMismatch,
                    &error.to_string(),
                ));
            }
        };
    repository_history_for_repository(runner, &workspace.root)?.record_conversation_branch(&conversation.conversation_id, workspace.branch.as_deref())?;
    let conversation_owner_hash = Some(
        conversation_owner_hash
            .unwrap_or_else(|| format!("explicit:{}", conversation.conversation_id)),
    );
    if let Some(existing) = runner.leases.get_by_repository_for_conversation(
        &workspace.root,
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
            input.interaction_id.as_deref(),
            &input.user_prompt,
            input.known_handoff_sha256.as_deref(),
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
    let restored_activity = match crate::activity::restore_conversation(
        &runner.config_dir,
        &workspace.root,
        &conversation.conversation_id,
        conversation.created_at,
    ) {
        Ok(session) => Some(session),
        Err(error) => {
            drop(project_read);
            built.runtime.close().await;
            return Ok(Outcome::Tool(mcp::internal_tool_error(&error)));
        }
    };
    let token = lease::mint(&runner.lease_owner);
    let entry = Arc::new(Lease::new_with_activity(
        token,
        workspace,
        built.runtime,
        conversation_owner_hash.clone(),
        restored_activity,
    ));
    match runner.leases.insert_repository(Arc::clone(&entry)) {
        RepositoryInsert::InUse => {
            entry.runtime.close().await;
            return Ok(tool_error(ToolErrorContentCode::RepositoryInUse, "branch workspace already has another live owner"));
        }
        RepositoryInsert::Inserted => {}
        RepositoryInsert::Existing(existing) => {
            drop(project_read);
            entry.runtime.close().await;
            return open_repository_output(
                runner,
                existing,
                input.work_title.as_deref(),
                input.work_objective.as_deref(),
                input.interaction_id.as_deref(),
                &input.user_prompt,
                input.known_handoff_sha256.as_deref(),
            );
        }
    }

    if let (Some(root), Some(host)) = (reassigned_from, host_owner.as_deref()) {
        repository_history_for_repository(runner, &root)?.unbind_host(host)?;
    }
    drop(project_read);
    open_repository_output(
        runner,
        entry,
        input.work_title.as_deref(),
        input.work_objective.as_deref(),
        input.interaction_id.as_deref(),
        &input.user_prompt,
        input.known_handoff_sha256.as_deref(),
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

    Ok(session)
}

fn ensure_request_turn(
    runner: &Runner,
    lease: &Lease,
    session: &Arc<crate::activity::Session>,
    interaction_id: Option<&str>,
    explicit_prompt: Option<&str>,
    title: Option<&str>,
    objective: Option<&str>,
) -> std::result::Result<crate::repository_history::TurnRecord, Outcome> {
    let history = repository_history(runner, lease)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    history
        .ensure_conversation(&session.id, session.started_at, "host")
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;

    let ingress = crate::activity::transport::current_turn_ingress()
        .map_err(|message| tool_error(ToolErrorContentCode::InvalidConfig, &message))?;
    let host_prompt = ingress
        .as_ref()
        .and_then(|value| value.prompt_bytes.as_deref());
    if let (Some(host_prompt), Some(explicit)) = (host_prompt, explicit_prompt)
        && host_prompt != explicit.as_bytes()
    {
        return Err(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "host user prompt metadata conflicts with explicit user_prompt",
        ));
    }
    let prompt_bytes = explicit_prompt
        .map(|value| value.as_bytes().to_vec())
        .or_else(|| host_prompt.map(ToOwned::to_owned));
    let turn_identity_hash = ingress.as_ref().map(|value| value.host_turn_hash.clone())
        .or_else(|| interaction_id.map(|value| crate::activity::hash(value.as_bytes())));

    if turn_identity_hash.is_some() && prompt_bytes.is_none() {
        return Err(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "user-message identity is present but exact user prompt is missing",
        ));
    }

    if turn_identity_hash.is_none() {
        if let Some(current_turn_id) = session.current_turn_id() {
            let current = history
                .turn(&session.id, &current_turn_id)
                .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
            if let Some(turn) = current
                && turn.status == "active"
                && prompt_bytes.as_deref().is_some_and(|prompt| {
                    turn.prompt_bytes.as_deref() == Some(prompt)
                })
            {
                return Ok(turn);
            }
            if prompt_bytes.is_none() {
                return Err(tool_error(
                    ToolErrorContentCode::NoActiveTurn,
                    "No active Turn; call open_repository or open_ephemeral_workspace with the exact user_prompt first",
                ));
            }
        } else if prompt_bytes.is_none() {
            return Err(tool_error(
                ToolErrorContentCode::NoActiveTurn,
                "No active Turn; call open_repository or open_ephemeral_workspace with the exact user_prompt first",
            ));
        }
    }

    let now = crate::activity::now();
    let (turn, created) = history
        .ensure_turn_identity(
            &session.id,
            turn_identity_hash.as_deref(),
            prompt_bytes.as_deref(),
            now,
            title,
            ingress.is_none(),
        )
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;

    let previous_turn = session.current_turn_id();
    if previous_turn.as_deref() != Some(turn.turn_id.as_str())
        && (created || turn.status == "active" || previous_turn.is_none())
    {
        // ensure_turn atomically classified an unfinished prior interaction.
        session
            .resume_turn(turn.turn_id.clone(), objective.map(str::to_owned))
            .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    } else if objective.is_some() && turn.status == "active" {
        session
            .resume_turn(turn.turn_id.clone(), objective.map(str::to_owned))
            .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    }

    if created {
        crate::push::publish(
            runner,
            &lease.project_name,
            &session.id,
            &turn.turn_id,
            crate::push::PushKind::TurnStarted,
            crate::push::turn_event_id(crate::push::PushKind::TurnStarted, &turn.turn_id, None),
            turn.title.as_deref().unwrap_or("Repository work started"),
            lease.workspace.branch.as_deref(),
        );
    }

    Ok(turn)
}

fn critical_path_from_continuity(continuity: &Value) -> Option<Value> {
    let plan_revision = continuity.get("plan_revision")?.as_str()?.to_owned();
    let bounded = |text: &str, max: usize| text.chars().take(max).collect::<String>();
    let mut remaining_gates = Vec::new();
    if let Some(items) = continuity.get("unresolved_items").and_then(Value::as_array) {
        for item in items.iter().filter_map(Value::as_str).take(6) {
            let value = bounded(item, 480);
            if !value.trim().is_empty() {
                remaining_gates.push(value);
            }
        }
    }
    if remaining_gates.len() < 6
        && let Some(tasks) = continuity.get("ready_tasks").and_then(Value::as_array)
    {
        for task in tasks {
            if remaining_gates.len() >= 6 {
                break;
            }
            if let Some(name) = task.get("name").and_then(Value::as_str) {
                let value = bounded(name, 480);
                if !value.trim().is_empty() {
                    remaining_gates.push(value);
                }
            }
        }
    }
    let next_action = continuity
        .get("next_action")
        .and_then(Value::as_str)
        .map(|value| bounded(value, 480))
        .unwrap_or_default();
    let mut value = json!({
        "plan_revision": plan_revision,
        "remaining_gates": remaining_gates,
        "next_action": next_action,
    });
    if let Some(task) = continuity.get("current_task").and_then(Value::as_object)
        && let (Some(id), Some(name), Some(status)) = (
            task.get("id").and_then(Value::as_str),
            task.get("name").and_then(Value::as_str),
            task.get("status").and_then(Value::as_str),
        )
    {
        value["current_task"] = json!({
            "id": bounded(id, 128),
            "name": bounded(name, 240),
            "status": bounded(status, 64),
        });
    }
    Some(value)
}

fn critical_path_value(runner: &Runner, lease: &Lease) -> Option<Value> {
    let continuity = crate::plan::continuity(&runner.config_dir, &lease.project_name).ok()?;
    critical_path_from_continuity(&continuity)
}
fn open_repository_output(
    runner: &Runner,
    lease: Arc<Lease>,
    work_title: Option<&str>,
    work_objective: Option<&str>,
    interaction_id: Option<&str>,
    user_prompt: &str,
    known_handoff_sha256: Option<&str>,
) -> Result<Outcome> {
    let project_instructions = match crate::repository_policy::instructions(
        lease.project_repository(), &lease.project_instructions,
    ) {
        Ok(instructions) => instructions,
        Err(error) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &format!("Repository Policy: {error:#}"))),
    };
    let tools = match lease.runtime.catalog_output() {
        Ok(tools) => tools,
        Err(failure) => return core_failure(failure),
    };
    let session = match open_access_session(&lease, work_title) {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let history = match repository_history(runner, &lease) {
        Ok(history) => history,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let turn = match ensure_request_turn(
        runner,
        &lease,
        &session,
        interaction_id,
        Some(user_prompt),
        work_title,
        work_objective,
    ) {
        Ok(turn) => turn,
        Err(outcome) => return Ok(outcome),
    };
    let handoff = match history.handoff() {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    let handoff_sha256 = handoff
        .as_ref()
        .map(|value| serde_json::to_vec(value).map(|bytes| crate::activity::hash(&bytes)))
        .transpose()?;
    let handoff =
        if turn.ordinal != 0 && known_handoff_sha256.is_some() && known_handoff_sha256 == handoff_sha256.as_deref() {
            None
        } else {
            handoff
        };
    let mut history_value = match turn_header_page_value(&history, &session.id, None, 10) {
        Ok(value) => value,
        Err(error) => return Ok(history_error(error)),
    };
    let active_turn = match if turn.status == "active" {
        hydrated_turn_value(
            &history,
            turn.clone(),
            TurnHydrationQuery {
                log_cursor: None,
                log_limit: 20,
                artifact_cursor: None,
                artifact_limit: 20,
                tool: None,
                kind: None,
                status: None,
            },
        )
    } else {
        turn_header_value(&history, &turn)
    } {
        Ok(value) => value,
        Err(error) => return Ok(history_error(error)),
    };
    let Some(turns) = history_value
        .as_object_mut()
        .and_then(|object| object.get_mut("turns"))
        .and_then(Value::as_array_mut)
    else {
        return Ok(Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
            "open_repository history page is invalid"
        ))));
    };
    if let Some(active) = turns
        .iter_mut()
        .find(|value| value.get("turn_id").and_then(Value::as_str) == Some(turn.turn_id.as_str()))
    {
        *active = active_turn;
    }
    let conversation = match conversation_value(&history, &session.id) {
        Ok(value) => value,
        Err(error) => return Ok(history_error(error)),
    };
    let repository_artifacts = match repository_artifact_page_value(runner, &history, None, 20) {
        Ok(value) => value,
        Err(error) => return Ok(history_error(error)),
    };
    let git = match crate::core::projects::compact_git_context(
        &runner.config_dir,
        &lease.canonical_repository,
    ) {
        Ok(value) => value,
        Err(error) => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                &format!("compact Git context is unavailable: {error:?}"),
            ));
        }
    };
    let live_execution = match live_execution_awareness(&lease) {
        Ok(value) => value,
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    };
    history.record_turn_git_before(&session.id, &turn.turn_id, &git)?;
    let mut instructions = format!(
        "{}\n\n{}\n\nCapabilities: {}. Conversation: {}. Need any capability, tool or Skill? Query `discover_tools` in natural language; Workers AI semantic ranking searches the current catalog with lexical fallback, and exact-name lookup returns the authoritative schema. Do not assume a capability is unavailable before querying. Exact user_prompt is persisted; pass turn_id/work_session to invoke and reuse this lease/Turn across retries or running work. Latest linked_event_id is review_of. Ask owner only through review.owner_input_requests and keep the Turn open while waiting. Octofs owns repository files; Shrimp owns task state; manage_execution owns durable Runner jobs; GitHub MCP owns Actions/releases; query_history owns repository history/artifacts; manage_artifacts owns static outputs. Finalize terminal work, then close_repository.",
        crate::engineering::bootstrap_instructions(&project_instructions),
        lease.runtime.execution_instruction(),
        lease.runtime.capability_summary(),
        session.id,
    );

    if let Some(rules) = crate::git_rules::initialize_if_git(&lease.canonical_repository)? {
        instructions.push_str("\n\n");
        instructions.push_str(crate::contract::REPOSITORY_GIT_GUIDANCE);
        instructions.push_str("\n");
        instructions.push_str(&rules.summary());
    }
    if let Some(branch) = &lease.workspace.branch {
        instructions.push_str(&format!("\n\nThis lease is bound to Git branch {branch:?} in an isolated repository Workspace. Operate only in this assigned branch Workspace; do not switch to or take over another branch. Merge/integration/deployment decisions come from repository policy and explicit owner instructions. Completing this Turn does not imply integration or deployment. On an explicit owner instruction to take over this branch, open_repository with take_over=true transfers an idle previous session without changing its files. Previous active work must stop first; never operate two owners in one branch Workspace."));
    }

    let mut value = json!({
        "conversation": conversation,
        "git": git,
        "handoff": handoff,
        "handoff_sha256": handoff_sha256,
        "history": history_value,
        "instructions": instructions,
        "lease": lease.token(),
        "live_execution": live_execution,
        "project": lease.project_name,
        "repository": lease.project_repository().to_string_lossy(),
        "repository_artifacts": repository_artifacts,
        "session_id": session.id,
        "skills": [],
        "tools": tools,
        "turn_id": turn.turn_id,
        "work_objective": work_objective,
        "work_session": session.id,
        "work_title": work_title.map(str::to_owned).or_else(|| session.title.clone()),
        "workspace": lease.workspace.id,
        "workspace_kind": "repository",
    });

    if let Some(branch) = &lease.workspace.branch { value["branch"] = json!(branch); }
    if let Some(critical_path) = critical_path_value(runner, &lease) {
        value["critical_path"] = critical_path;
    }
    let output: OpenRepositoryOutput =
        serde_json::from_value(value).context("failed to construct open_repository R7 output")?;
    structured(output)
}

fn apply_repository_handoff_delta<T: Serialize>(
    runner: &Runner,
    lease: &Lease,
    delta: &T,
) -> std::result::Result<(), Outcome> {
    let history = repository_history(runner, lease)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    let delta = serde_json::to_value(delta).map_err(|error| {
        Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
            "failed to serialize Handoff delta: {error}"
        )))
    })?;
    let delta_object = delta.as_object().ok_or_else(|| {
        Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
            "Handoff delta is not an object"
        )))
    })?;
    // Reset affects only the document. An unchanged document must never become
    // a prerequisite for continuing, finalizing or releasing a live Turn.
    if delta_object.is_empty() {
        return Ok(());
    }
    let mut current = history
        .handoff()
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?
        .unwrap_or_else(|| {
            json!({
                "goal":"", "current_state":"", "completed":[], "next_actions":[],
                "blockers":[], "verification":[], "changed_areas":[], "relevant_artifacts":[]
            })
        });
    let current_object = current.as_object_mut().ok_or_else(|| {
        Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
            "repository Handoff is not an object"
        )))
    })?;
    for (key, value) in delta_object {
        current_object.insert(key.clone(), value.clone());
    }
    for required in [
        "goal",
        "current_state",
        "completed",
        "next_actions",
        "blockers",
        "verification",
        "changed_areas",
        "relevant_artifacts",
    ] {
        if !current_object.contains_key(required) {
            return Err(Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
                "initial Handoff delta must establish {required}"
            ))));
        }
    }
    history
        .replace_handoff(&current, crate::activity::now())
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    lease.activity.changed.notify_waiters();
    Ok(())
}

fn apply_invoke_handoff(
    runner: &Runner,
    lease: &Lease,
    input: &InvokeInput,
) -> std::result::Result<(), Outcome> {
    apply_repository_handoff_delta(runner, lease, &input.handoff_delta)
}

fn apply_close_handoff(
    runner: &Runner,
    lease: &Lease,
    input: &CloseRepositoryInput,
) -> std::result::Result<(), Outcome> {
    apply_repository_handoff_delta(runner, lease, &input.handoff_delta)
}

struct ReviewValidationContext<'a> {
    operation: &'a str,
    current_event_id: Option<&'a str>,
    expected_finalization: &'a str,
}

fn validate_review<T: Serialize, D: Serialize>(
    runner: &Runner,
    lease: &Lease,
    session: &crate::activity::Session,
    review_of: Option<&str>,
    review: Option<&T>,
    handoff_delta: &D,
    context: ReviewValidationContext<'_>,
) -> std::result::Result<Option<Value>, Outcome> {
    let Some(turn_id) = session.current_turn_id() else {
        return Err(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "current Work Session has no active Turn",
        ));
    };
    let history = repository_history(runner, lease)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    let expected = history
        .latest_log_item_id_excluding(&turn_id, context.current_event_id)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;

    // A rejection is visible in Turn history but never advances the review anchor.
    let reject_review = |message: &str| {
        let detail = json!({"operation": context.operation, "review_of": expected});
        let fingerprint = json!([&turn_id, &expected, context.operation, message]);
        let item_id = format!("review-rejected:{}", crate::activity::hash(fingerprint.to_string().as_bytes()));
        match history.append_log_item_auto(crate::repository_history::AutoLogItemWrite {
            item_id: &item_id,
            turn_id: &turn_id,
            occurred_at: crate::activity::now(),
            kind: "review",
            tool: None,
            summary: message,
            status: Some("failed"),
            request_preview: None,
            result_preview: None,
            detail: Some(&detail),
        }) {
            Ok(()) => session.changed.notify_waiters(),
            Err(error) => eprintln!("could not record rejected Turn review: {error:#}"),
        }

        if let Some(event) = expected.as_deref() {
            if let Ok(Some(log)) = history.log_item_detail(event) {
                publish_post_tool_correlation(
                    runner, lease, session, event, log.item.tool.as_deref().unwrap_or(INVOKE),
                );
            }
            return Outcome::Tool(mcp::tool_error_result(
                ToolErrorContentCode::InvalidConfig,
                &format!("{message}. Use details.review_of to retry the same action once with the corrected Review."),
                Some(Map::from_iter([("review_of".into(), json!(event))])),
            ));
        }
        tool_error(ToolErrorContentCode::InvalidConfig, message)
    };

    let review_value = match (expected.as_deref(), review_of, review) {
        (None, None, None) => return Ok(None),
        (None, _, _) => {
            return Err(reject_review(
                "review and review_of must be omitted before the current Turn has a linked tool result",
            ));
        }
        (Some(expected), Some(actual), Some(review)) if expected == actual => {
            serde_json::to_value(review).map_err(|error| {
                Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
                    "failed to serialize post-tool review: {error}"
                )))
            })?
        }
        (Some(_), None, _) | (Some(_), _, None) => {
            return Err(reject_review(
                "review and review_of are both required after the current Turn has a linked tool result",
            ));
        }
        (Some(_), Some(_), Some(_)) => {
            return Err(reject_review(
                "review_of does not match the latest linked_event_id for the current Turn",
            ));
        }
    };

    history.validate_guidance_answers(&turn_id, review_of.unwrap_or_default(), &review_value)
        .map_err(|error| reject_review(&error.to_string()))?;

    if review_value
        .get("turn_finalization")
        .and_then(Value::as_str)
        != Some(context.expected_finalization)
    {
        return Err(reject_review(
            &format!(
                "review.turn_finalization must be {:?} for this operation",
                context.expected_finalization
            ),
        ));
    }

    for field in [
        "finding",
        "decision",
        "milestone",
        "verification",
        "blocker",
        "continuation",
    ] {
        let Some(text) = review_value.get(field).and_then(Value::as_str) else {
            return Err(reject_review(
                &format!("review.{field} must be a string"),
            ));
        };
        if text.chars().count() > 480 {
            return Err(reject_review(
                &format!("review.{field} exceeds 480 characters"),
            ));
        }
    }

    let delta = serde_json::to_value(handoff_delta).map_err(|error| {
        Outcome::Tool(mcp::internal_tool_error(&anyhow::anyhow!(
            "failed to serialize Handoff delta for review validation: {error}"
        )))
    })?;
    let delta_changed = delta.as_object().is_some_and(|object| !object.is_empty());
    let reported_changed =
        review_value.get("handoff_update").and_then(Value::as_str) == Some("changed");
    if delta_changed != reported_changed {
        return Err(reject_review(
            "review.handoff_update must match whether handoff_delta contains changed fields",
        ));
    }

    Ok(Some(review_value))
}

fn persist_semantic_review(
    runner: &Runner,
    lease: &Lease,
    session: &crate::activity::Session,
    review_of: &str,
    review: &Value,
) -> std::result::Result<(), Outcome> {
    let Some(turn_id) = session.current_turn_id() else {
        return Err(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "current Work Session has no active Turn",
        ));
    };
    let history = repository_history(runner, lease)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    let now = crate::activity::now();
    let model_responded = review
        .get("guidance_answers")
        .and_then(Value::as_array)
        .is_some_and(|answers| !answers.is_empty());
    history.answer_guidance(&turn_id, review_of, review, now)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    let item_id = format!("review:{review_of}");
    if history
        .log_item_detail(&item_id)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?
        .is_some()
    {
        return Ok(());
    }
    let owner_input_requests = review
        .get("owner_input_requests")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|request| request.get("prompt").and_then(Value::as_str))
        .collect::<Vec<_>>();
    let summary = review
        .get("decision")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            review
                .get("finding")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .unwrap_or("Structured post-tool review");
    let detail = json!({
        "review_of": review_of,
        "review": review,
    });
    let write = crate::repository_history::AutoLogItemWrite {
        item_id: &item_id,
        turn_id: &turn_id,
        occurred_at: now,
        kind: "review",
        tool: None,
        summary,
        status: Some("success"),
        request_preview: None,
        result_preview: None,
        detail: Some(&detail),
    };
    let inserted = history
        .append_review_with_owner_input_requests(&session.id, write, &owner_input_requests)
        .map_err(|error| Outcome::Tool(mcp::internal_tool_error(&error)))?;
    if inserted {
        session.changed.notify_waiters();
        if !owner_input_requests.is_empty() {
            crate::push::publish(
                runner,
                &lease.project_name,
                &session.id,
                &turn_id,
                crate::push::PushKind::OwnerInputRequired,
                crate::push::review_event_id(
                    crate::push::PushKind::OwnerInputRequired,
                    &turn_id,
                    review_of,
                ),
                &owner_input_requests.join(" · "),
                lease.workspace.branch.as_deref(),
            );
        }
        if model_responded {
            crate::push::publish(
                runner,
                &lease.project_name,
                &session.id,
                &turn_id,
                crate::push::PushKind::ModelResponded,
                crate::push::review_event_id(
                    crate::push::PushKind::ModelResponded,
                    &turn_id,
                    review_of,
                ),
                &review["guidance_answers"].as_array().into_iter().flatten()
                    .filter_map(|answer| answer["answer"].as_str()).collect::<Vec<_>>().join(" · "),
                lease.workspace.branch.as_deref(),
            );
        }
    }
    Ok(())
}

fn bounded_preview(text: String) -> String {
    const MAX_CHARS: usize = 480;
    if text.chars().count() <= MAX_CHARS {
        return text;
    }
    let mut preview = text.chars().take(MAX_CHARS).collect::<String>();
    preview.push('…');
    preview
}

fn preview_value(value: &Value) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let text = match value {
        Value::String(value) => value.clone(),
        _ => serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string()),
    };
    Some(bounded_preview(text))
}

fn history_request_preview(detail: &Value) -> Option<String> {
    let arguments = detail.get("arguments")?;
    if let Some(command) = arguments.get("command").and_then(Value::as_str) {
        return Some(bounded_preview(command.to_owned()));
    }
    preview_value(arguments)
}

fn history_result_preview(detail: &Value) -> Option<String> {
    preview_value(detail.get("result")?)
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
        Err(error) => crate::activity::transport::redact_value(
            Value::Object(crate::mcp::internal_tool_error(error)),
        ),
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
    let request_preview = history_request_preview(&detail);
    let result_preview = history_result_preview(&detail);
    let observed_at = crate::activity::now();
    let write = repository_history(runner, lease).and_then(|history| {
        history.append_log_item_auto(crate::repository_history::AutoLogItemWrite {
            item_id: linked_event_id,
            turn_id: &turn_id,
            occurred_at: observed_at,
            kind,
            tool: Some(&input.tool),
            summary: &format!("{} · {kind}", input.tool),
            status: Some(status),
            request_preview: request_preview.as_deref(),
            result_preview: result_preview.as_deref(),
            detail: Some(&detail),
        })?;
        history.mark_continuation_pending(
            &session.id,
            &turn_id,
            linked_event_id,
            &input.tool,
            observed_at,
        )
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
    let history = repository_history(runner, &lease)?;
    let current = history.turn(&session.id, &input.turn_id)?;
    let Some(turn) = current.filter(|turn| turn.status == "active") else {
        return Ok(tool_error(
            ToolErrorContentCode::NoActiveTurn,
            "No active Turn; call open_repository or open_ephemeral_workspace with the exact current user_prompt first",
        ));
    };
    if session.current_turn_id().as_deref() != Some(turn.turn_id.as_str()) {
        return Ok(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "turn_id is not the active Work Session Turn",
        ));
    }
    if input
        .user_prompt
        .as_deref()
        .is_some_and(|prompt| turn.prompt_bytes.as_deref() != Some(prompt.as_bytes()))
    {
        return Ok(tool_error(
            ToolErrorContentCode::NoActiveTurn,
            "A new user prompt requires open_repository or open_ephemeral_workspace before invoke",
        ));
    }

    let activity_enabled = crate::activity::load_settings(&runner.config_dir)
        .map(|settings| settings.enabled)
        .unwrap_or(false);
    crate::activity::transport::bind(&runner.config_dir, &lease, &session, activity_enabled);
    crate::activity::transport::record(
        crate::activity::transport::Phase::RunnerDispatch,
        None,
        None,
    );

    let linked_event_id = invocation_linked_event_id(&session, &input);
    let review = match validate_review(
        runner,
        &lease,
        &session,
        input.review_of.as_deref(),
        input.review.as_ref(),
        &input.handoff_delta,
        ReviewValidationContext {
            operation: INVOKE,
            current_event_id: Some(&linked_event_id),
            expected_finalization: "continue",
        },
    ) {
        Ok(review) => review,
        Err(outcome) => return Ok(outcome),
    };
    if let Some(review_of) = input.review_of.as_deref() {
        match repository_history(runner, &lease).and_then(|history| {
            history.acknowledge_continuation(
                &session.id,
                &turn.turn_id,
                review_of,
                crate::activity::now(),
            )
        }) {
            Ok(_) => {}
            Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
        }
    }
    if let (Some(review_of), Some(review)) = (input.review_of.as_deref(), review.as_ref())
        && let Err(outcome) = persist_semantic_review(runner, &lease, &session, review_of, review)
    {
        return Ok(outcome);
    }
    if let Err(outcome) = apply_invoke_handoff(runner, &lease, &input) {
        return Ok(outcome);
    }
    let preflight = match lease.execution.enter_foreground() {
        Ok(permit) => permit, Err(conflict) => return Ok(execution_conflict(conflict, "invoke")),
    };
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
    drop(preflight);
    if read_only || input.tool.starts_with("shrimp__") {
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

    if let Err(error) = lease.workspace.verify_branch() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &error.to_string()));
    }
    if let Err(error) = crate::workspace::preflight_ephemeral_mutation(&lease.workspace) {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        ));
    }
    let _work_claim = match runner
        .leases
        .enter_repository_work(&lease)
    {
        Ok(permit) => permit,
        Err(crate::lease::WorkClaimFailure::Busy) => {
            return Ok(tool_error(
                ToolErrorContentCode::RepositoryWorkBusy,
                "repository has active work in another session; keep this Turn and the current lease/work_session/turn_id/interaction_id unchanged, observe or wait for the active call, then retry the same invoke; do not open a new Turn",
            ));
        }
        Err(crate::lease::WorkClaimFailure::Superseded) => {
            return Ok(tool_error(
                ToolErrorContentCode::RepositoryWorkSuperseded,
                "this repository work claim was superseded by a newer session; do not invent a new user Turn or interaction_id. If this same user interaction must continue mutating, refresh the repository lease while preserving the exact user_prompt and interaction_id, then continue with the returned lease/work_session/turn_id",
            ));
        }
    };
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
            let result = match lease.workspace.verify_branch() {
                Ok(()) => result,
                Err(error) => Ok(tool_error(ToolErrorContentCode::InvalidConfig, &error.to_string())),
            };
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
    if input.tool == "publish_current_branch" {
        if !input.arguments.is_empty() { return Ok(tool_error(ToolErrorContentCode::InvalidConfig, "publish_current_branch derives all inputs from the active lease")); }
        if lease.workspace.kind != crate::workspace::WorkspaceKind::Repository { return Ok(tool_error(ToolErrorContentCode::InvalidConfig, "publication requires a repository Workspace")); }
        let _foreground = match lease.execution.enter_foreground() {
            Ok(permit) => permit,
            Err(conflict) => return Ok(execution_conflict(conflict, "publish_current_branch")),
        };
        let config = runner.config_dir.clone(); let root = lease.canonical_repository.clone(); let branch = lease.workspace.branch.clone();
        return match tokio::task::spawn_blocking(move || crate::core::projects::publish_current_branch(&config, &root, branch.as_deref())).await? {
            Ok(value) => structured(value),
            Err(error) => Ok(tool_error(ToolErrorContentCode::InvalidConfig, &error.to_string())),
        };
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

    let execution = match lease.execution.enter_foreground() {
        Ok(permit) => InvocationPermit::Foreground(permit),
        Err(conflict) => return Ok(execution_conflict(conflict, "invoke")),
    };

    if !runner.leases.contains_lease(lease) {
        return Ok(lease_not_live());
    }

    execution.keep_alive();
    let project_shrimp = input.tool.starts_with("shrimp__").then(|| runner.leases.shrimp_guard(lease.project_repository()));
    let _shrimp_call = match &project_shrimp {
        Some(guard) => Some(guard.lock().await),
        None => None,
    };
    let result = execute(lease.as_ref(), input, cancellation).await;
    result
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
                turn_scoped: false,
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

async fn managed_bridge_wait_terminal(
    lease: &Lease,
    bridge_id: &str,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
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
            _ = cancellation.cancelled() => {
                return Ok(cancelled(
                    "manage_execution wait_terminal was cancelled; asynchronous work continues",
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
        ManageExecutionInput::WaitTerminal(wait) => {
            match managed_execution_ref(&wait.operation_ref) {
                Some(ManagedExecutionRef::Job(job_id)) => {
                    managed_execution_wait_terminal(lease.as_ref(), job_id, cancellation).await
                }
                Some(ManagedExecutionRef::Bridge(bridge_id)) => {
                    managed_bridge_wait_terminal(lease.as_ref(), bridge_id, cancellation).await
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
    let session = match resolve_work_session(&lease, input.work_session.as_deref()) {
        Ok(session) => session,
        Err(outcome) => return Ok(outcome),
    };
    let finalize_only = call.name == "finalize_turn";
    if input
        .turn_id
        .as_deref()
        .is_some_and(|id| session.current_turn_id().as_deref() != Some(id))
    {
        return Ok(tool_error(
            ToolErrorContentCode::SessionMismatch,
            "turn_id does not match the current Turn",
        ));
    }
    if finalize_only
        && (input.turn_id.is_none() || input.outcome.is_none() || input.final_summary.is_none())
    {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "finalize_turn requires turn_id, outcome and final_summary",
        ));
    }
    if !finalize_only {
        let release_only = match session.current_turn_id() {
            None => true,
            Some(turn_id) => match repository_history(runner, &lease)
                .and_then(|history| history.turn(&session.id, &turn_id))
            {
                Ok(Some(turn)) => turn.completed_at.is_some(),
                Ok(None) => false,
                Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
            },
        };
        if release_only {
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
            return structured(CloseRepositoryOutput {
                closed: LiteralTrue,
            });
        }
    }
    let review = match validate_review(
        runner,
        &lease,
        &session,
        input.review_of.as_deref(),
        input.review.as_ref(),
        &input.handoff_delta,
        ReviewValidationContext {
            operation: &call.name,
            current_event_id: None,
            expected_finalization: "close",
        },
    ) {
        Ok(review) => review,
        Err(outcome) => return Ok(outcome),
    };
    if let Some(review_of) = input.review_of.as_deref() {
        let Some(turn_id) = session.current_turn_id() else {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "close_repository requires an active Turn",
            ));
        };
        match repository_history(runner, &lease).and_then(|history| {
            history.acknowledge_continuation(
                &session.id,
                &turn_id,
                review_of,
                crate::activity::now(),
            )
        }) {
            Ok(_) => {}
            Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
        }
    }
    if let (Some(review_of), Some(review)) = (input.review_of.as_deref(), review.as_ref())
        && let Err(outcome) = persist_semantic_review(runner, &lease, &session, review_of, review)
    {
        return Ok(outcome);
    }
    if let Err(outcome) = apply_close_handoff(runner, &lease, &input) {
        return Ok(outcome);
    }

    let Some(turn_id) = session.current_turn_id() else {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "close_repository requires an active Turn",
        ));
    };
    let status = match input.outcome.as_ref() {
        Some(outcome) => serde_json::to_value(outcome)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_else(|| "closed".to_owned()),
        None => "interrupted".to_owned(),
    };
    if status == "completed" {
        if let Some(task) = session.current_task_id() {
            let guard = runner.leases.shrimp_guard(lease.project_repository());
            let _task_read = guard.lock().await;
            if crate::plan::task_status(&runner.config_dir, &lease.project_name, &task)?.as_deref() == Some("in_progress") {
                return Ok(tool_error(ToolErrorContentCode::InvalidConfig,
                    &format!("Shrimp task {task} is still in_progress. Reconcile this task through Shrimp before successful finalization; use a truthful open/failed outcome if work remains.")));
            }
        }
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

    let release_only = !finalize_only
        && input.outcome.is_none()
        && repository_history(runner, &lease)?
            .turn(&session.id, &turn_id)?
            .is_some_and(|turn| turn.completed_at.is_some());
    match repository_history(runner, &lease).and_then(|history| {
        let turn = history
            .turn(&session.id, &turn_id)?
            .context("Turn is unavailable")?;
        if !finalize_only && input.outcome.is_none() && turn.completed_at.is_some() {
            return Ok(None);
        }
        let state = input.final_summary.as_ref().map(|summary| {
            let previous = turn
                .metadata
                .as_ref()
                .and_then(|metadata| metadata.get("final_state"));
            let git_after = previous
                .and_then(|state| state.get("git_after"))
                .cloned()
                .unwrap_or_else(|| {
                    crate::core::projects::compact_git_context(
                        &runner.config_dir,
                        &lease.canonical_repository,
                    )
                    .unwrap_or_else(|_| json!({"unavailable":true}))
                });
            json!({
                "outcome":status,"summary":summary,"next_action":input.next_action,
                "verification":input.review.as_ref().map(|review| &review.verification),
                "git_before":turn.metadata.as_ref().and_then(|metadata| metadata.get("git_before")),
                "git_after":git_after,
            })
        });
        history.finalize_model_turn(
            &session.id,
            &turn_id,
            crate::activity::now(),
            &status,
            state.as_ref(),
            &call.name,
        )
    }) {
        Ok(Some(event)) => {
            publish_post_tool_correlation(runner, &lease, &session, &event, &call.name);
            session.changed.notify_waiters();
            let message = if event.starts_with("guidance-owner-input:") {
                "This Turn is waiting for the owner's reply in Live Guidance and cannot be finalized or closed. Continue independent work; otherwise wait without polling. Resume this same Conversation and Turn when the owner replies. Only explicit owner cancellation or takeover ends waiting work."
            } else {
                "This Turn is still active. Reply to the pending Live Guidance and retry finalization with review.guidance_answers."
            };
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                message,
            ));
        }
        Ok(None) => {
            #[cfg(target_os = "linux")]
            if let Err(error) = crate::linux_browser::close_turn_targets(
                &runner.config_dir, &lease.canonical_repository, &session.id, &turn_id,
            ).await {
                // Cleanup is best-effort; retain failures for diagnosis without
                // preventing semantic termination or skipping other owned tabs.
                eprintln!("{error:#}");
            }
            if !release_only {
                crate::push::publish(
                    runner,
                    &lease.project_name,
                    &session.id,
                    &turn_id,
                    crate::push::PushKind::TurnCompleted,
                    crate::push::turn_event_id(
                        crate::push::PushKind::TurnCompleted,
                        &turn_id,
                        Some(&status),
                    ),
                    input.final_summary.as_deref().unwrap_or(&status),
                    lease.workspace.branch.as_deref(),
                );
            }
        }
        Err(error) => return Ok(Outcome::Tool(mcp::internal_tool_error(&error))),
    }

    if finalize_only {
        lease.activity.changed.notify_waiters();
        return structured(CloseRepositoryOutput {
            closed: LiteralTrue,
        });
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
    input(call)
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
        CoreFailure::Internal(error) => {
            if let Some(failure) = error.downcast_ref::<crate::core::ProviderStartupFailure>() {
                return Ok(Outcome::Tool(mcp::tool_error_result(
                    ToolErrorContentCode::InternalError,
                    &failure.to_string(),
                    Some(failure.details()),
                )));
            }
            #[cfg(target_os = "linux")]
            if let Some(failure) = error.downcast_ref::<crate::linux_browser::StartupFailure>() {
                return Ok(Outcome::Tool(mcp::tool_error_result(
                    ToolErrorContentCode::InternalError,
                    &failure.message,
                    failure.diagnostic.as_object().cloned(),
                )));
            }
            Err(error)
        }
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

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn live_guidance_ephemeral_workspace_turn_supports_invoke_resume_and_close() {
        let root = std::env::temp_dir().join(format!("developer-ephemeral-turn-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("install.json"), serde_json::to_vec(&json!({
            "slug":"fixture", "lease_owner":"fixture", "listen":"127.0.0.1:57123",
            "public_origin":"https://example.test", "transport":"server"
        })).unwrap()).unwrap();
        crate::execution_target::InstanceSettings::default().save(&root).unwrap();
        let provider = root.join("files-fixture.py");
        std::fs::write(&provider, r#"
import json,sys
for line in sys.stdin:
    request=json.loads(line)
    if 'id' not in request:
        continue
    method=request['method']
    if method=='initialize':
        result={'protocolVersion':request['params']['protocolVersion'],
                'capabilities':{'tools':{}},'serverInfo':{'name':'files-fixture','version':'1'}}
    elif method=='server/discover':
        result={'supportedVersions':['2026-07-28'],'capabilities':{'tools':{}},
                'serverInfo':{'name':'files-fixture','version':'1'}}
    elif method=='tools/list':
        result={'tools':[{'name':name,'description':'File fixture','inputSchema':{'type':'object'}}
                         for name in ['view','text_editor','batch_edit','extract_lines']]}
    elif method=='tools/call':
        result={'content':[{'type':'text','text':'workspace-file-proof'}]}
    else:
        result={}
    print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':result}),flush=True)
"#).unwrap();
        std::fs::write(root.join("runtime.json"), serde_json::to_vec(&json!({
            "servers":{"octofs":{"command":"/usr/bin/python3", "args":[provider], "enabled":true,
                "lifecycle":"owner", "execution_binding":"host",
                "tools":["view","text_editor","batch_edit","extract_lines"]}}
        })).unwrap()).unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        assert!(crate::activity::load_settings(&runner.config_dir).unwrap().enabled);
        let call = |name: &str, arguments: Value| ToolCall {
            name:name.into(), arguments:arguments.as_object().unwrap().clone(),
        };
        let interaction = uuid::Uuid::new_v4().to_string();
        let input = json!({"user_prompt":"Verify ephemeral work", "interaction_id":interaction});
        let opened = outcome_value(dispatch_native(&runner, &call(OPEN_EPHEMERAL_WORKSPACE,input.clone()),
            Some("fixture"), false, &CancellationToken::new()).await.unwrap());
        assert_ne!(opened["isError"], true, "{opened}");
        let opened = &opened["structuredContent"];
        let instructions = opened["instructions"].as_str().unwrap();
        assert_eq!(instructions.matches("No invalidation -> no rerun").count(), 1);
        assert!(instructions.contains("same artifact"));
        assert!(instructions.contains("discover_tools"));
        let token = opened["lease"].as_str().unwrap();
        let turn = opened["turn_id"].as_str().unwrap();
        let session = opened["work_session"].as_str().unwrap();
        let lease = runner.leases.get(token).unwrap();
        let mut last_link = None;
        for tool in ["discover_tools", "octofs__batch_edit", "get_preview"] {
            let mut args = json!({"lease":token,"turn_id":turn,"work_session":session,
                "tool":tool,"arguments":{},"handoff_delta":{},"next_action":"Continue workspace acceptance"});
            if let Some(link) = last_link.as_ref() {
                args["review_of"] = json!(link);
                args["review"] = json!({"finding":"", "decision":"", "milestone":"",
                    "verification":"Previous result checked", "blocker":"", "continuation":"",
                    "handoff_update":"unchanged", "turn_finalization":"continue", "runner_memory":"none"});
            }
            let request_body = serde_json::to_vec(&json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":INVOKE,"arguments":args.clone()}
            })).unwrap();
            let capture = Arc::new(crate::activity::transport::Capture::new(
                request_body.into(), &hyper::HeaderMap::new()));
            let result = crate::activity::transport::REQUEST.scope(Arc::clone(&capture), async {
                outcome_value(dispatch_native(&runner, &call(INVOKE,args),Some("fixture"),false,
                    &CancellationToken::new()).await.unwrap())
            }).await;
            assert!(capture.test_is_bound(), "Activity Capture was not bound during INVOKE");
            assert!(capture.serialized(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}").is_some());
            assert_ne!(result["isError"],true,"{result}");
            last_link = repository_history(&runner,&lease).unwrap().latest_log_item_id(turn).unwrap();
        }
        let phases = crate::activity::transport::test_phases(
            &runner.config_dir, &lease.canonical_repository, session);
        for expected in [
            crate::activity::transport::Phase::RunnerReceived,
            crate::activity::transport::Phase::RunnerDispatch,
            crate::activity::transport::Phase::ProviderRunning,
            crate::activity::transport::Phase::ProviderCompleted,
            crate::activity::transport::Phase::ResponseSerialized,
        ] {
            assert!(phases.iter().any(|phase| std::mem::discriminant(phase) == std::mem::discriminant(&expected)),
                "missing Activity transport phase: {expected:?}");
        }
        let mut resumed = input;
        resumed["workspace"] = opened["workspace"].clone();
        let repeated = outcome_value(dispatch_native(&runner,&call(OPEN_EPHEMERAL_WORKSPACE,resumed),
            Some("fixture"),false,&CancellationToken::new()).await.unwrap());
        assert_eq!(repeated["structuredContent"]["turn_id"],turn);
        assert_eq!(repeated["structuredContent"]["lease"],token);
        let history = repository_history(&runner, &lease).unwrap();
        let work = resolve_work_session(&lease, Some(session)).ok().unwrap();
        let anchor = last_link.as_deref().unwrap();
        let mut retry = json!({"lease":token,"turn_id":turn,"work_session":session,
            "tool":"get_preview","arguments":{},"handoff_delta":{},"next_action":"Retry review",
            "review_of":anchor, "review":{"finding":"","decision":"","milestone":"","verification":"",
                "blocker":"","continuation":"","handoff_update":"changed",
                "turn_finalization":"continue","runner_memory":"none"}});
        let slot = Arc::new(Mutex::new(None));
        let rejected = POST_TOOL_CORRELATION.scope(Arc::clone(&slot), async {
            outcome_value(dispatch_native(&runner, &call(INVOKE, retry.clone()), Some("fixture"), false,
                &CancellationToken::new()).await.unwrap())
        }).await;
        assert_eq!(rejected["isError"], true, "{rejected}");
        assert_eq!(rejected["structuredContent"]["details"]["review_of"], anchor);
        let recovery = slot.lock().unwrap().clone().unwrap();
        assert_eq!(recovery["linked_event_id"], anchor);
        assert!(result_guidance(&runner, Some(&recovery)).unwrap().is_none());
        let (log, _) = history.log_page(turn, None, 1, None, None, None).unwrap();
        assert_eq!(log[0].status.as_deref(), Some("failed"));
        assert!(log[0].summary.contains("handoff_update"));
        assert_eq!(history.latest_log_item_id(turn).unwrap().as_deref(), Some(anchor));

        let guidance = history.append_guidance(
            &work.id, turn, "Verify the current Review anchor", false, crate::activity::now(),
        ).unwrap();
        history.deliver_guidance(turn, anchor).unwrap().unwrap();
        retry["review"]["handoff_update"] = json!("unchanged");
        retry["review"]["guidance_answers"] = json!([{"guidance_id":guidance.guidance_id,"answer":"Verified"}]);
        let mut missing = retry.clone();
        missing.as_object_mut().unwrap().remove("review_of");
        missing.as_object_mut().unwrap().remove("review");
        let check_rejection = |args| async {
            outcome_value(dispatch_native(&runner, &call(INVOKE, args), Some("fixture"), false,
                &CancellationToken::new()).await.unwrap())
        };
        let missing = check_rejection(missing).await;
        assert_eq!(missing["structuredContent"]["details"]["review_of"], anchor);
        retry["review_of"] = json!("request:stale");
        let stale = check_rejection(retry.clone()).await;
        for _ in 0..3 {
            let repeated = check_rejection(retry.clone()).await;
            assert_eq!(repeated["structuredContent"], stale["structuredContent"]);
        }
        assert_eq!(history.latest_log_item_id(turn).unwrap().as_deref(), Some(anchor));
        let (log, _) = history.log_page(turn, None, 30, None, None, None).unwrap();
        assert_eq!(log.iter().filter(|row| row.status.as_deref() == Some("failed")).count(), 3);
        retry["review_of"] = stale["structuredContent"]["details"]["review_of"].clone();
        let recovered = outcome_value(dispatch_native(&runner, &call(INVOKE, retry), Some("fixture"),
            false, &CancellationToken::new()).await.unwrap());
        assert_ne!(recovered["isError"], true, "{recovered}");
        let thread = history.guidance(turn).unwrap();
        assert_eq!(thread[0].answer_text.as_deref(), Some("Verified"));
        assert_eq!(thread[0].delivered_event_id.as_deref(), Some(anchor));
        history.clear_guidance(&work.id, turn).unwrap();
        assert!(history.append_review_with_owner_input_requests(
            &work.id,
            crate::repository_history::AutoLogItemWrite {
                item_id: "review:unanswered-model-owner-request",
                turn_id: turn,
                occurred_at: crate::activity::now(),
                kind: "review",
                tool: None,
                summary: "Need owner input while independent work continues",
                status: Some("success"),
                request_preview: None,
                result_preview: None,
                detail: None,
            },
            &["Need owner confirmation"],
        ).unwrap());
        assert!(history.guidance(turn).unwrap().iter().any(|record| {
            record.direction == "model_to_owner" && record.answer_text.is_none()
        }));
        last_link = history.latest_log_item_id(turn).unwrap();
        let a = history.append_guidance(&work.id, turn, "A", false, crate::activity::now()).unwrap();
        let b = history.append_guidance(&work.id, turn, "B", false, crate::activity::now()).unwrap();
        let mut final_args = json!({
            "lease":token,"turn_id":turn,"work_session":session,"handoff_delta":{},"next_action":"Acceptance complete",
            "outcome":"completed","final_summary":"Workspace acceptance complete",
            "review_of":last_link,"review":{"finding":"", "decision":"", "milestone":"",
                "verification":"Workspace discovery and preview worked", "blocker":"", "continuation":"",
                "handoff_update":"unchanged", "turn_finalization":"close", "runner_memory":"none"}
        });
        let finalize = |args| async {
            let slot = Arc::new(Mutex::new(None));
            let result = POST_TOOL_CORRELATION.scope(Arc::clone(&slot), async {
                outcome_value(dispatch_native(&runner, &call("finalize_turn", args), Some("fixture"), false,
                    &CancellationToken::new()).await.unwrap())
            }).await;
            let correlation = slot.lock().unwrap().clone();
            (result, correlation)
        };
        let (blocked, correlation) = finalize(final_args.clone()).await;
        assert_eq!(blocked["isError"], true, "{blocked}");
        assert_eq!(history.turn(&work.id, turn).unwrap().unwrap().status, "active");
        let correlation = correlation.unwrap();
        let event = correlation["linked_event_id"].as_str().unwrap();
        assert_eq!(history.latest_log_item_id(turn).unwrap().as_deref(), Some(event));
        let c = history.append_guidance(&work.id, turn, "C", false, crate::activity::now()).unwrap();
        let batch = result_guidance(&runner, Some(&correlation)).unwrap().unwrap();
        assert_eq!(batch["thread"].as_array().unwrap().len(), 3);
        assert_eq!(batch["thread"][0]["model"], "Need owner confirmation");
        assert_eq!(batch["thread"][1]["id"], a.guidance_id);
        assert_eq!(batch["thread"][2]["id"], b.guidance_id);
        assert!(!batch["thread"].as_array().unwrap().iter().any(|message| message["id"] == c.guidance_id), "message after the claim belongs to the next result");
        assert_eq!(batch["close_after_response"], false);
        final_args["review_of"] = json!(event);
        let (missing_answers, retry_correlation) = finalize(final_args.clone()).await;
        assert_eq!(missing_answers["isError"], true);
        assert_eq!(retry_correlation, Some(correlation.clone()));

        final_args["review"]["guidance_answers"] = json!([
            {"guidance_id":a.guidance_id,"answer":"Answered A"},
            {"guidance_id":b.guidance_id,"answer":"Answered B"},
        ]);
        let (blocked, correlation) = finalize(final_args.clone()).await;
        assert_eq!(blocked["isError"], true);
        let correlation = correlation.unwrap();
        let batch = result_guidance(&runner, Some(&correlation)).unwrap().unwrap();
        assert_eq!(batch["thread"][1]["answer"], "Answered A");
        assert_eq!(batch["thread"][3]["id"], c.guidance_id);
        final_args["review_of"] = correlation["linked_event_id"].clone();
        final_args["review"]["guidance_answers"] = json!([{"guidance_id":c.guidance_id,"answer":"Answered C"}]);
        final_args["review"]["owner_input_requests"] = json!([{"prompt":"Confirm fixture completion after the earlier reply"}]);
        let (waiting, correlation) = finalize(final_args.clone()).await;
        final_args["review"].as_object_mut().unwrap().remove("owner_input_requests");
        assert_eq!(waiting["isError"], true, "{waiting}");
        assert_eq!(history.turn(&work.id, turn).unwrap().unwrap().status, "active");
        history.append_guidance(&work.id, turn, "Confirmed", false, crate::activity::now()).unwrap();
        final_args["review_of"] = correlation.unwrap()["linked_event_id"].clone();
        final_args["review"]["guidance_answers"] = json!([]);
        let (delivery, correlation) = finalize(final_args.clone()).await;
        assert_eq!(delivery["isError"], true);
        let correlation = correlation.unwrap();
        assert!(history.claimed_guidance(turn, correlation["linked_event_id"].as_str().unwrap()).unwrap().is_some());
        final_args["review_of"] = correlation["linked_event_id"].clone();
        let reply = history.guidance(turn).unwrap().into_iter().find(|row| row.direction == "owner_to_model" && row.answer_text.is_none()).unwrap();
        final_args["review"]["guidance_answers"] = json!([{"guidance_id":reply.guidance_id,"answer":"Confirmed; closing the Turn."}]);
        let (completed, _) = finalize(final_args).await;
        assert_eq!(completed["structuredContent"]["closed"], true, "{completed}");
        assert_eq!(history.turn(&work.id, turn).unwrap().unwrap().status, "completed");
        assert!(history.guidance(turn).unwrap().iter().any(|record| {
            record.direction == "owner_to_model" && record.owner_text == "Confirmed"
        }));
        assert!(history.append_guidance(&work.id, turn, "Too late", false, crate::activity::now()).is_err());
        let closed = outcome_value(dispatch_native(&runner,&call(CLOSE_REPOSITORY,json!({
            "lease":token,"turn_id":turn,"work_session":session,"handoff_delta":{},"next_action":"Acceptance complete"
        })),Some("fixture"),false,&CancellationToken::new()).await.unwrap());
        assert_eq!(closed["structuredContent"]["closed"],true,"{closed}");
        assert!(runner.leases.get(token).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn repository_policy_and_semantic_finalization_preserve_git_state() {
        use std::os::unix::fs::PermissionsExt;

        // Both operations must preserve arbitrary local Git state and never contact remotes.
        for operation in ["finalize_turn", CLOSE_REPOSITORY] {
            for scenario in ["clean", "dirty_unchanged", "dirty_changed", "dirty_cleaned", "local_commit", "arbitrary_branch", "detached"] {
                let root = std::env::temp_dir().join(format!("developer-semantic-turn-{}", Uuid::new_v4()));
                let repository = root.join("repository");

                std::fs::create_dir_all(&repository).unwrap();
                let git = |args: &[&str]| {
                    let output = std::process::Command::new("git")
                        .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@localhost"])
                        .current_dir(&repository).args(args).output().unwrap();
                    assert!(output.status.success(), "{scenario}: {}", String::from_utf8_lossy(&output.stderr));
                    String::from_utf8_lossy(&output.stdout).trim().to_owned()
                };
                git(&["init", "--quiet", "--initial-branch=main"]);
                std::fs::write(repository.join("source.txt"), "baseline").unwrap();
                git(&["add", "source.txt"]);
                git(&["commit", "--quiet", "-m", "baseline"]);
                let initial_head = git(&["rev-parse", "HEAD"]);
                let contact = root.join("remote-contact");
                let transport = root.join("transport.sh");
                std::fs::write(&transport, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", contact.display())).unwrap();
                std::fs::set_permissions(&transport, std::fs::Permissions::from_mode(0o755)).unwrap();
                git(&["remote", "add", "origin", "ssh://example.invalid/repository"]);
                git(&["config", "core.sshCommand", transport.to_str().unwrap()]);
                if scenario.starts_with("dirty_") {
                    std::fs::write(repository.join("source.txt"), "inherited").unwrap();
                }
                std::fs::write(root.join("install.json"), serde_json::to_vec(&json!({
                    "slug":"fixture", "lease_owner":"fixture", "listen":"127.0.0.1:57123",
                    "public_origin":"https://example.test", "transport":"server"
                })).unwrap()).unwrap();
                let provider = root.join("files-fixture.py");
                std::fs::write(&provider, r#"
import json,sys
for line in sys.stdin:
    request=json.loads(line)
    if 'id' not in request:
        continue
    if request['method']=='initialize':
        result={'protocolVersion':request['params']['protocolVersion'],
                'capabilities':{'tools':{}},'serverInfo':{'name':'files-fixture','version':'1'}}
    elif request['method']=='tools/list':
        result={'tools':[{'name':name,'description':'File fixture','inputSchema':{'type':'object'}}
                         for name in ['view','text_editor','batch_edit','extract_lines']]}
    else:
        result={}
    print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':result}),flush=True)
"#).unwrap();
                std::fs::write(root.join("runtime.json"), serde_json::to_vec(&json!({
                    "servers":{"octofs":{"command":"/usr/bin/python3", "args":[provider],
                        "enabled":true, "lifecycle":"owner", "execution_binding":"host",
                        "tools":["view","text_editor","batch_edit","extract_lines"]}},
                    "projects":{"Fixture":{"repository":repository,"instructions":"Configured project context"}}
                })).unwrap()).unwrap();
                crate::execution_target::InstanceSettings::default().save(&root).unwrap();
                let runner = Runner::load(root.clone()).unwrap();
                let call = |name: &str, arguments: Value| ToolCall {
                    name:name.into(), arguments:arguments.as_object().unwrap().clone(),
                };
                let interaction = Uuid::new_v4().to_string();
                let opened = outcome_value(dispatch_native(&runner, &call(OPEN_REPOSITORY, json!({
                    "repository":"Fixture", "user_prompt":"Exercise repository policy and semantic finalization",
                    "interaction_id":interaction
                })), Some("fixture"), false, &CancellationToken::new()).await.unwrap());
                assert_ne!(opened["isError"], true, "{scenario}: {opened}");
                let opened = &opened["structuredContent"];
                let token = opened["lease"].as_str().unwrap();
                let turn_id = opened["turn_id"].as_str().unwrap();
                let lease = runner.leases.get(token).unwrap();
                let session = resolve_work_session(&lease, opened["work_session"].as_str()).ok().unwrap();
                let history = repository_history(&runner, &lease).unwrap();
                assert!(opened["instructions"].as_str().unwrap().contains("Configured project context"));
                assert!(!opened["instructions"].as_str().unwrap().contains("Repository Policy ("));
                let config_before = std::fs::read(root.join("runtime.json")).unwrap();
                for policy in ["Owner policy first", "Owner policy updated"] {
                    crate::repository_policy::write(&repository, policy).unwrap();
                    let refreshed = outcome_value(dispatch_native(&runner, &call(OPEN_REPOSITORY, json!({
                        "repository":"Fixture", "user_prompt":"Exercise repository policy and semantic finalization",
                        "interaction_id":interaction, "conversation_id":session.id
                    })), Some("fixture"), false, &CancellationToken::new()).await.unwrap());
                    assert_ne!(refreshed["isError"], true, "{refreshed}");
                    let instructions = refreshed["structuredContent"]["instructions"].as_str().unwrap();
                    assert!(instructions.contains(policy));
                    assert!(instructions.contains("Configured project context"));
                    assert!(instructions.contains("Repository Policy (.developer/PROJECT_POLICY.md"));
                    if policy.ends_with("updated") { assert!(!instructions.contains("Owner policy first")); }
                    assert_eq!(std::fs::read(root.join("runtime.json")).unwrap(), config_before);
                    assert_eq!(git(&["rev-parse", "HEAD"]), initial_head);
                }
                std::fs::write(repository.join(crate::repository_policy::PATH), [0xff]).unwrap();
                let invalid = outcome_value(dispatch_native(&runner, &call(OPEN_REPOSITORY, json!({
                    "repository":"Fixture", "user_prompt":"Exercise repository policy and semantic finalization",
                    "interaction_id":interaction, "conversation_id":session.id
                })), Some("fixture"), false, &CancellationToken::new()).await.unwrap());
                assert_eq!(invalid["isError"], true);
                assert!(invalid.to_string().contains("UTF-8"));
                std::fs::remove_file(repository.join(crate::repository_policy::PATH)).unwrap();
                match scenario {
                    "dirty_changed" => { std::fs::write(repository.join("source.txt"), "Turn change").unwrap(); }
                    "dirty_cleaned" => { git(&["restore", "source.txt"]); }
                    "local_commit" => { git(&["commit", "--allow-empty", "-m", "Local only"]); }
                    "arbitrary_branch" => { git(&["checkout", "-b", "task/arbitrary"]); }
                    "detached" => { git(&["checkout", "--detach"]); }
                    _ => {}
                }
                // Snapshot content, index, references (including stash), config and status.
                // Detached HEAD intentionally has no symbolic reference.
                let branch_before = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
                let head_before = git(&["rev-parse", "HEAD"]);
                let status_before = git(&["status", "--porcelain=v1"]);
                let refs_before = git(&["show-ref"]);
                let config_before = git(&["config", "--local", "--list"]);
                let source_before = std::fs::read(repository.join("source.txt")).unwrap();
                let index_before = std::fs::read(repository.join(".git/index")).unwrap();
                let mut args = json!({
                    "lease":token, "turn_id":turn_id, "work_session":session.id,
                    "handoff_delta":{"current_state":"Semantic work complete"}, "next_action":"No remaining work",
                    "outcome":"completed", "final_summary":"Semantic work complete; Git state preserved"
                });
                if let Some(event) = history.latest_log_item_id(turn_id).unwrap() {
                    args["review_of"] = json!(event);
                    args["review"] = json!({"finding":"", "decision":"", "milestone":"",
                        "verification":"Local Git fixture", "blocker":"", "continuation":"",
                        "handoff_update":"changed", "turn_finalization":"close", "runner_memory":"none"});
                }
                let result = outcome_value(dispatch_native(&runner, &call(operation, args),
                    Some("fixture"), false, &CancellationToken::new()).await.unwrap());
                assert_eq!(result["structuredContent"]["closed"], true, "{operation}/{scenario}: {result}");
                let turn = history.turn(&session.id, turn_id).unwrap().unwrap();
                assert_eq!(turn.status, "completed", "{operation}/{scenario}");
                assert!(turn.completed_at.is_some());
                let metadata = turn.metadata.unwrap();
                let state = &metadata["final_state"];
                assert!(state["git_before"].is_object());
                assert!(state["git_after"].is_object());
                assert_eq!(state["summary"], "Semantic work complete; Git state preserved");
                assert_eq!(state["next_action"], "No remaining work");
                assert_eq!(history.handoff().unwrap().unwrap()["current_state"], "Semantic work complete");
                assert!(state.get("source_publication").is_none());
                assert!(state.get("document_publication").is_none());
                assert_eq!(git(&["rev-parse", "HEAD"]), head_before);
                assert_eq!(git(&["rev-parse", "--abbrev-ref", "HEAD"]), branch_before);
                assert_eq!(git(&["status", "--porcelain=v1"]), status_before);
                assert_eq!(git(&["show-ref"]), refs_before);
                assert_eq!(git(&["config", "--local", "--list"]), config_before);
                assert_eq!(std::fs::read(repository.join("source.txt")).unwrap(), source_before);
                assert_eq!(std::fs::read(repository.join(".git/index")).unwrap(), index_before);
                assert!(!contact.exists(), "finalization contacted the remote");
                assert_eq!(runner.leases.get(token).is_none(), operation == CLOSE_REPOSITORY);
                if operation == "finalize_turn" {
                    let closed = outcome_value(dispatch_native(&runner, &call(CLOSE_REPOSITORY, json!({
                        "lease":token, "turn_id":turn_id, "work_session":session.id,
                        "handoff_delta":{}, "next_action":"Finished"
                    })), Some("fixture"), false, &CancellationToken::new()).await.unwrap());
                    assert_eq!(closed["structuredContent"]["closed"], true, "{closed}");
                    assert!(runner.leases.get(token).is_none());
                }
                drop(runner);
                std::fs::remove_dir_all(root).unwrap();
            }
        }
    }

    #[test]
    fn audit_regression_history_retains_causal_error_and_redacts_credentials() {
        let mut input: InvokeInput = serde_json::from_value(json!({
            "lease":"fixture", "turn_id":"fixture", "tool":"discover_tools",
            "arguments":{"provider":"fixture", "token":"secret-sentinel"},
            "handoff_delta":{}, "next_action":"Correct the provider failure"
        })).unwrap();
        let error = anyhow::anyhow!("MCP initialize transport closed").context("provider fixture failed");
        let detail = history_log_detail(&input, &Err(error));
        assert_eq!(detail["result"]["isError"], true);
        assert!(detail.to_string().contains("MCP initialize transport closed"));
        assert!(!detail.to_string().contains("secret-sentinel"));
        input.tool = "manage_credentials".into();
        assert!(!history_log_detail(&input, &Err(anyhow::anyhow!("secret-sentinel"))).to_string().contains("secret-sentinel"));
    }

    #[test]
    fn generated_artifact_id_is_stable_and_path_scoped() {
        let first = generated_artifact_id("/tmp/report.txt");
        assert_eq!(first, generated_artifact_id("/tmp/report.txt"));
        assert_ne!(first, generated_artifact_id("/tmp/other.txt"));
        assert!(first.starts_with("artifact-"));
    }

    #[test]
    fn artifact_preview_execution_schema_teaches_model() {
        let contract = include_str!("../../CONTRACT.json");
        for required in [
            "Static file/document/site -> Artifact",
            "Interactive app with a backend -> Managed Execution",
            "Temporary visual inspection -> Preview",
            "Never invent a timeout",
            "Omission means no Developer-imposed job deadline",
            "reuse the existing running job",
            "Turn finalization, repository lease release, Work Session closure and ChatGPT response completion do not expire it",
            "Do not start manage_execution, a local HTTP server, Preview, Caddy, Cloudflare, a tunnel, reverse proxy or external host solely to expose static content",
        ] {
            assert!(contract.contains(required), "missing first-time-model lifecycle guidance: {required}");
        }
    }

    #[test]
    fn artifact_preview_execution_registered_artifact_share_metadata() {
        let root = std::env::temp_dir().join(format!(
            "developer-artifact-share-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("report.html");
        std::fs::write(&file, "<h1>report</h1>").unwrap();
        let mut value = json!({
            "artifacts":[{
                "id":"artifact-report",
                "path":file.to_string_lossy(),
                "package_type":"html",
                "sha256":"abc",
                "stale":false
            }]
        });
        enrich_registered_artifact_share_metadata(
            &mut value,
            "runner-a",
            "http://127.0.0.1:8080",
            Some("https://developer.example.test"),
        ).unwrap();
        let artifact = &value["artifacts"][0];
        assert_eq!(artifact["local_path"], json!(file.to_string_lossy()));
        assert!(artifact["local_url"].as_str().unwrap().contains("/r/runner-a/artifacts/content?id=artifact-report"));
        assert_eq!(artifact["online_url"].as_str().unwrap(), "https://developer.example.test/r/runner-a/artifacts/content?id=artifact-report");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn artifact_preview_execution_timeout_is_optional_and_never_implicit() {
        let unbounded = serde_json::from_value::<ManageExecutionInput>(json!({
            "action":"run", "command":"serve"
        })).unwrap();
        let bounded = serde_json::from_value::<ManageExecutionInput>(json!({
            "action":"run", "command":"serve", "timeout_secs":7200
        })).unwrap();
        let ManageExecutionInput::Run(unbounded) = unbounded else { panic!("expected run") };
        let ManageExecutionInput::Run(bounded) = bounded else { panic!("expected run") };
        assert_eq!(unbounded.timeout_secs, None);
        assert_eq!(bounded.timeout_secs, Some(7200));
    }

    #[tokio::test]
    async fn artifact_preview_execution_managed_job_is_not_turn_scoped() {
        let slot = Arc::new(Mutex::new(Some(json!({
            "session_id":"conversation-a",
            "turn_id":"turn-a",
            "linked_event_id":"request:event-a"
        }))));
        POST_TOOL_CORRELATION.scope(slot, async {
            let owner = current_managed_job_correlation().expect("managed execution correlation");
            assert_eq!(owner.turn_id.as_deref(), Some("turn-a"));
            assert!(!owner.turn_scoped, "durable managed jobs must outlive the Turn");
        }).await;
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

        let terminal = serde_json::from_value::<ManageExecutionInput>(json!({
            "action": "wait_terminal",
            "operation_ref": "job:job-1"
        }))
        .expect("terminal wait action should deserialize from the contract");
        assert!(matches!(terminal, ManageExecutionInput::WaitTerminal(_)));
    }

    #[test]
    fn critical_path_projection_is_bounded_and_preserves_authoritative_fields() {
        let long = "x".repeat(600);
        let continuity = json!({
            "plan_revision": "a".repeat(64),
            "current_task": {
                "id": "task-1",
                "name": long,
                "status": "in_progress"
            },
            "unresolved_items": [
                "gate-1", "gate-2", "gate-3", "gate-4", "gate-5", "gate-6", "gate-7"
            ],
            "ready_tasks": [
                {"name":"ready-1"},
                {"name":"ready-2"}
            ],
            "next_action": "n".repeat(600)
        });
        let projected = critical_path_from_continuity(&continuity).unwrap();
        assert_eq!(projected["plan_revision"].as_str().unwrap().len(), 64);
        assert_eq!(projected["remaining_gates"].as_array().unwrap().len(), 6);
        assert_eq!(
            projected["current_task"]["name"]
                .as_str()
                .unwrap()
                .chars()
                .count(),
            240
        );
        assert_eq!(
            projected["next_action"].as_str().unwrap().chars().count(),
            480
        );
    }

    fn outcome_value(outcome: Outcome) -> Value {
        match outcome {
            Outcome::Tool(value) | Outcome::Cancelled(value) => Value::Object(value),
        }
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn platform_unification_project_history_and_exact_routing() {
        let (root, repository, runner) = runner_fixture();
        let mut opened = Vec::new();
        for branch in ["feature/alpha", "feature/beta", "feature/gamma", "feature/delta"] {
            let result = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
                json!({"repository":"Fixture","branch":branch,"authorize_branch_change":true,"base_ref":"main","interaction_id":Uuid::new_v4().to_string()}), branch).await;
            assert_ne!(result["isError"], true, "{result}");
            opened.push((branch, structured_content(&result).clone()));
        }
        let query = OwnerRepositoryHistoryQuery { scope: Some("repository".into()), ..Default::default() };
        let page = owner_repository_history(&runner, "Fixture", &query).unwrap();
        assert_eq!(page["history"]["turns"].as_array().unwrap().len(), 4, "canonical Workspace has no Conversation yet");
        for (branch, state) in &opened {
            let lease = runner.leases.get(state["lease"].as_str().unwrap()).unwrap();
            let conversation = state["conversation"]["conversation_id"].as_str().unwrap();
            let turn = state["turn_id"].as_str().unwrap();
            assert_eq!(owner_history_repository(&runner, "Fixture", Some(conversation), Some(turn), None).unwrap(), lease.canonical_repository);
            let history = repository_history(&runner, &lease).unwrap();
            let item = format!("fixture:{turn}");
            history.append_log_item_auto(crate::repository_history::AutoLogItemWrite {
                item_id:&item, turn_id:turn, occurred_at:crate::activity::now(), kind:"tool", tool:Some("fixture"),
                summary:branch, status:Some("success"), request_preview:None, result_preview:None, detail:Some(&json!({"branch":branch})),
            }).unwrap();
            history.append_guidance(conversation, turn, branch, false, crate::activity::now()).unwrap();
            let detail = owner_repository_history(&runner, "Fixture", &OwnerRepositoryHistoryQuery {
                conversation_id:Some(conversation.into()),turn_id:Some(turn.into()),view:Some("details".into()),..Default::default()
            }).unwrap();
            assert_eq!(detail["history"]["turns"][0]["metadata"]["git_branch"], *branch);
            assert_eq!(owner_repository_log_item(&runner, "Fixture", &item).unwrap()["summary"], *branch);
            let selected = owner_history_repository(&runner, "Fixture", Some(conversation), Some(turn), None).unwrap();
            assert_eq!(crate::repository_history::RepositoryHistory::open(&root, &selected).unwrap().guidance(turn).unwrap().len(), 1);
            assert_eq!(history.active_turn().unwrap().unwrap().turn_id, turn);
        }
        let canonical = repository_history_for_repository(&runner, &repository).unwrap();
        canonical.ensure_conversation("recent-completed", 1, "fixture").unwrap();
        for index in 0..12 {
            let (turn, _) = canonical.ensure_turn("recent-completed", Some(&format!("recent-{index}")), Some(b"completed"), 10_000_000_000_000 + index, None).unwrap();
            canonical.finalize_turn("recent-completed", &turn.turn_id, 10_000_000_000_100 + index, "completed").unwrap();
        }
        let page = owner_repository_history(&runner, "Fixture", &query).unwrap();
        let rows = page["history"]["turns"].as_array().unwrap();
        assert_eq!(rows.len(), 10, "repository history is a strict newest-first page");
        assert!(rows.iter().all(|row| row["status"] == "completed"));
        let active = crate::activity::active_sessions(&root, &runner.leases);
        assert_eq!(active.len(), 1, "linked Workspaces are one logical Project");
        assert_eq!(active[0]["active_turns"].as_array().unwrap().len(), 4);
        let terminal = &active[0]["active_turns"][0];
        let terminal_root = owner_history_repository(&runner, "Fixture", terminal["session_id"].as_str(), terminal["turn_id"].as_str(), None).unwrap();
        crate::repository_history::RepositoryHistory::open(&root, &terminal_root).unwrap()
            .finalize_turn(terminal["session_id"].as_str().unwrap(), terminal["turn_id"].as_str().unwrap(), crate::activity::now(), "completed").unwrap();
        let remaining = crate::activity::active_sessions(&root, &runner.leases);
        assert_eq!(remaining[0]["active_turns"].as_array().unwrap().len(), 3);
        assert!(remaining[0]["active_turns"].as_array().unwrap().iter().all(|row| row["turn_id"] != terminal["turn_id"]));
        let filtered = owner_repository_history(&runner, "Fixture", &OwnerRepositoryHistoryQuery {
            branch: Some("feature/beta".into()), ..query.clone()
        }).unwrap();
        assert_eq!(filtered["history"]["turns"].as_array().unwrap().len(), 1);
        assert_eq!(filtered["history"]["turns"][0]["metadata"]["git_branch"], "feature/beta");
        assert_eq!(page["history"]["has_more"], true);
        let older = owner_repository_history(&runner, "Fixture", &OwnerRepositoryHistoryQuery {
            cursor:page["history"]["next_cursor"].as_str().map(str::to_owned), ..query
        }).unwrap();
        assert!(older["history"]["turns"].as_array().unwrap().iter().any(|row| row["metadata"]["git_branch"] == "main"));
        assert!(owner_history_repository(&runner, "Fixture", Some("missing"), Some("missing"), None).is_err());
        for lease in runner.leases.live_leases() { lease.runtime.close().await; }
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn platform_unification_sticky_branch_requires_owner_change() {
        let (root, repository, runner) = runner_fixture();
        let denied = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/alpha","base_ref":"main"}), "sticky").await;
        assert_eq!(denied["isError"], true);
        assert!(!branch_fixture_git(&repository, &["branch", "--list", "feature/alpha"]).contains("feature/alpha"));
        let opened = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/alpha","base_ref":"main","authorize_branch_change":true}), "sticky").await;
        assert_ne!(opened["isError"], true, "{opened}");
        let a = structured_content(&opened);
        let resumed = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture"}), "sticky").await;
        assert_eq!(structured_content(&resumed)["lease"], a["lease"]);
        let forbidden = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/beta","base_ref":"main","take_over":true}), "sticky").await;
        assert_eq!(forbidden["isError"], true, "takeover is not branch reassignment");
        assert!(branch_fixture_git(&repository, &["branch", "--list", "feature/beta"]).is_empty());
        let changed = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/beta","base_ref":"main","authorize_branch_change":true}), "sticky").await;
        assert_ne!(changed["isError"], true, "{changed}");
        let b = structured_content(&changed);
        assert!(runner.leases.get(a["lease"].as_str().unwrap()).is_none());
        let resumed = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture"}), "sticky").await;
        assert_eq!(structured_content(&resumed)["lease"], b["lease"]);
        for lease in runner.leases.live_leases() { lease.runtime.close().await; }
        drop(runner); std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn platform_unification_idle_resources_preserve_foreground_and_continuity() {
        let (root, _repository, runner) = runner_fixture();
        let mut states = Vec::new();
        for branch in ["feature/alpha", "feature/beta"] {
            let opened = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
                json!({"repository":"Fixture","branch":branch,"base_ref":"main","authorize_branch_change":true}), branch).await;
            assert_ne!(opened["isError"], true, "{opened}");
            states.push(structured_content(&opened).clone());
        }
        let a = runner.leases.get(states[0]["lease"].as_str().unwrap()).unwrap();
        let b = runner.leases.get(states[1]["lease"].as_str().unwrap()).unwrap();
        assert!(!a.runtime.provider_processes().await.is_empty());
        let resources = crate::turn_resources::snapshot(&root, &runner.leases, Vec::new()).await;
        assert!(resources["processes"].as_array().unwrap().iter().any(|row| row["owner"]["branch"] == "feature/alpha"));
        assert!(!resources.to_string().contains(&a.token()));
        std::fs::write(a.canonical_repository.join("dirty.txt"), "preserve source").unwrap();
        let foreground = b.execution.enter_foreground().unwrap();
        let grace = Duration::from_secs(60);
        let history = repository_history(&runner, &a).unwrap();
        let turn = history.active_turn().unwrap().unwrap();
        history.append_review_with_owner_input_requests(&turn.conversation_id, crate::repository_history::AutoLogItemWrite {
            item_id: "review:idle-owner-question", turn_id: &turn.turn_id, occurred_at: 3,
            kind: "review", tool: None, summary: "Need owner clarification", status: Some("success"),
            request_preview: None, result_preview: None, detail: None,
        }, &["Which option should I use?"]).unwrap();
        assert!(crate::turn_resources::quiesce_idle_resources(&runner, std::time::Instant::now() + grace * 100, grace).await.is_empty());
        assert!(a.runtime.provider_processes().await.is_empty(), "owner waiting retains pages, not idle provider processes");
        history.append_guidance(&turn.conversation_id, &turn.turn_id, "Option A", false, 4).unwrap();
        history.deliver_guidance(&turn.turn_id, "idle-owner-response").unwrap();
        assert!(history.has_pending_owner_input(&turn.turn_id).unwrap(), "unreviewed replies retain resources too");
        history.append_log_item_auto(crate::repository_history::AutoLogItemWrite {
            item_id: "review:idle-owner-response", turn_id: &turn.turn_id, occurred_at: 5,
            kind: "review", tool: None, summary: "Owner reply consumed", status: Some("success"),
            request_preview: None, result_preview: None, detail: None,
        }).unwrap();
        let reply = history.guidance(&turn.turn_id).unwrap().into_iter().find(|row| row.direction == "owner_to_model").unwrap();
        history.answer_guidance(&turn.turn_id, "idle-owner-response", &json!({"guidance_answers":[{"guidance_id":reply.guidance_id,"answer":"Received"}]}), 5).unwrap();
        assert!(!history.has_pending_owner_input(&turn.turn_id).unwrap());
        drop(a.execution.enter_foreground().unwrap());
        assert!(crate::turn_resources::quiesce_idle_resources(&runner, std::time::Instant::now() + grace, grace).await.is_empty());
        assert!(a.runtime.provider_processes().await.is_empty());
        assert!(!b.runtime.provider_processes().await.is_empty());
        assert_eq!(std::fs::read_to_string(a.canonical_repository.join("dirty.txt")).unwrap(), "preserve source");
        assert_eq!(repository_history(&runner, &a).unwrap().active_turn().unwrap().unwrap().turn_id, states[0]["turn_id"]);
        assert!(a.execution.idle_deadline(grace).is_none());
        let resumed = dispatch_fixture_with_host_session(&runner, INVOKE, json!({"lease":states[0]["lease"],"tool":"octofs__view","arguments":{"path":"dirty.txt"}}), "feature/alpha").await;
        assert_ne!(resumed["isError"], true, "{resumed}");
        assert!(!a.runtime.provider_processes().await.is_empty());
        drop(foreground);
        for lease in runner.leases.live_leases() { lease.runtime.close().await; }
        drop(a); drop(b); drop(runner); std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn platform_unification_only_captured_in_progress_task_blocks_success() {
        let (root, repository, runner) = runner_fixture();
        let opened = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY, json!({"repository":"Fixture"}), "task-owner").await;
        let state = structured_content(&opened);
        let lease = runner.leases.get(state["lease"].as_str().unwrap()).unwrap();
        let task = Uuid::new_v4().to_string();
        let planner = repository.join(".developer/planner"); std::fs::create_dir_all(&planner).unwrap();
        let path = planner.join("tasks.json");
        let write = |status: &str| std::fs::write(&path, serde_json::to_vec(&json!({"tasks":[{"id":task,"name":"Tracked fixture","status":status}]})).unwrap()).unwrap();
        write("in_progress");
        let captured: InvokeInput = serde_json::from_value(json!({"lease":state["lease"],"turn_id":state["turn_id"],"tool":"shrimp__get_task_detail","arguments":{"taskId":task},"handoff_delta":{},"next_action":"Inspect task"})).unwrap();
        crate::activity::reconcile_task(&root, &lease, &captured);
        let finish = json!({"lease":state["lease"],"turn_id":state["turn_id"],"outcome":"completed","final_summary":"Fixture complete"});
        let blocked = dispatch_fixture_with_host_session(&runner, "finalize_turn", finish.clone(), "task-owner").await;
        assert_eq!(blocked["isError"], true, "{blocked}");
        assert!(blocked.to_string().contains("still in_progress"), "{blocked}");
        assert!(repository_history(&runner, &lease).unwrap().active_turn().unwrap().is_some());
        write("completed");
        let closed = dispatch_fixture_with_host_session(&runner, "finalize_turn", finish, "task-owner").await;
        assert_ne!(closed["isError"], true, "{closed}");
        lease.runtime.close().await; drop(lease); drop(runner); std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn branch_workspace_concurrent_owners_history_and_preserved_reopen_git_rules() {
        let (root, repository, runner) = runner_fixture();
        crate::repository_policy::write(&repository, "Canonical Project policy").unwrap();
        let open = |branch: &str| json!({"repository":"Fixture","branch":branch,"authorize_branch_change":true,"base_ref":"main","interaction_id":Uuid::new_v4().to_string()});
        let input_a = open("feature/a");
        let (a, b) = tokio::join!(
            dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY, input_a.clone(), "owner-a"),
            dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY, open("feature/b"), "owner-b"));
        assert_ne!(a["isError"], true, "{a}");
        assert_ne!(b["isError"], true, "{b}");
        let a = structured_content(&a).clone();
        let b = structured_content(&b).clone();
        let la = runner.leases.get(a["lease"].as_str().unwrap()).unwrap();
        let lb = runner.leases.get(b["lease"].as_str().unwrap()).unwrap();
        assert_ne!(la.workspace.id, lb.workspace.id);
        assert_eq!(la.project_repository(), repository);
        assert_ne!(la.canonical_repository, lb.canonical_repository);
        assert_eq!(a["repository"], json!(repository));
        assert_eq!(a["branch"], "feature/a");
        assert_eq!(a["git"]["branch"], "feature/a");
        assert_eq!(b["git"]["branch"], "feature/b");
        assert!(a["instructions"].as_str().unwrap().contains("Canonical Project policy"));
        let ha = repository_history(&runner, &la).unwrap();
        let hb = repository_history(&runner, &lb).unwrap();
        for (history, opened) in [(&ha, &a), (&hb, &b)] {
            assert_eq!(history.turn(opened["session_id"].as_str().unwrap(), opened["turn_id"].as_str().unwrap()).unwrap().unwrap().status, "active");
        }
        let alternate = root.join("alternate");
        std::fs::create_dir_all(&alternate).unwrap();
        branch_fixture_git(&alternate, &["init", "--quiet", "--initial-branch=main"]);
        for args in [json!({"action":"delete","project":"Fixture"}),
            json!({"action":"set_working_dirs","project":"Fixture","working_dirs":[alternate]})] {
            let command = serde_json::from_value(args).unwrap();
            let result = crate::core::projects::manage(&root, command, &runner.leases);
            assert!(matches!(result, Err(crate::core::projects::ProjectFailure::ProjectInUse)), "{result:?}");
        }
        let create = serde_json::from_value::<crate::contract::ManageProjectsInput>(json!({
            "action":"create","project":"Other","working_dirs":[la.canonical_repository]})).unwrap();
        let crate::contract::ManageProjectsInput::Create(create) = create else { unreachable!() };
        assert!(matches!(crate::core::projects::register_ready_repository(&root, create, &la.canonical_repository, &runner.leases),
            Err(crate::core::projects::ProjectFailure::ProjectInUse)));
        let before = ha.turn_page(a["session_id"].as_str().unwrap(), None, 100).unwrap().0.len();
        let duplicate = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a"}), "intruder").await;
        assert_eq!(duplicate["isError"], true, "{duplicate}");
        assert!(duplicate.to_string().contains("RepositoryInUse"), "{duplicate}");
        assert_eq!(ha.turn_page(a["session_id"].as_str().unwrap(), None, 100).unwrap().0.len(), before);
        let same = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a","interaction_id":input_a["interaction_id"]}), "owner-a").await;
        assert_ne!(same["isError"], true, "{same}");
        assert_eq!(structured_content(&same)["lease"], a["lease"]);
        assert_eq!(structured_content(&same)["turn_id"], a["turn_id"]);
        let current = branch_fixture_git(&repository, &["branch", "--show-current"]);
        let rules = json!({"version":1,"branches":[
            {"selector":{"exact":current},"creation_bases":[],"protected":true},
            {"selector":{"pattern":"^feature/[a-z]+$"},"creation_bases":[current],"protected":false}]});
        let installed = dispatch_fixture_with_host_session(&runner, MANAGE_PROJECTS,
            json!({"action":"set_git_ruleset","project":"Fixture","ruleset":rules}), "owner-a").await;
        assert_ne!(installed["isError"], true, "{installed}");
        let effective = dispatch_fixture_with_host_session(&runner, MANAGE_PROJECTS,
            json!({"action":"get_git_ruleset","project":"Fixture"}), "owner-a").await;
        assert_eq!(structured_content(&effective)["ruleset"], rules);
        assert_eq!(serde_json::to_value(crate::git_rules::load(&lb.canonical_repository).unwrap()).unwrap(), rules);
        let forbidden = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"invalid-fixture","authorize_branch_change":true,"base_ref":current}), "invalid-owner").await;
        assert_eq!(forbidden["isError"], true, "{forbidden}");
        assert!(crate::workspace::repository_branch(&root, "Fixture", &repository, Some("feature/rejected"), Some("feature/a")).is_err());
        let allowed = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/c","authorize_branch_change":true,"base_ref":current}), "owner-c").await;
        assert_ne!(allowed["isError"], true, "{allowed}");
        let remote = root.join("origin-fixture.git");
        branch_fixture_git(&repository, &["init", "--bare", remote.to_str().unwrap()]);
        branch_fixture_git(&repository, &["remote", "add", "origin", remote.to_str().unwrap()]);
        std::fs::write(la.canonical_repository.join("publication-wip.txt"), "preserve this dirty WIP").unwrap();
        let published = dispatch_fixture_with_host_session(&runner, INVOKE, json!({
            "lease":a["lease"],"work_session":a["work_session"],"tool":"publish_current_branch","arguments":{}}), "owner-a").await;
        assert_ne!(published["isError"], true, "{published}");
        assert_eq!(structured_content(&published)["branch"], "feature/a");
        assert!(runner.leases.get(a["lease"].as_str().unwrap()).is_some());
        assert_eq!(ha.turn(a["session_id"].as_str().unwrap(), a["turn_id"].as_str().unwrap()).unwrap().unwrap().status, "active");
        assert_eq!(std::fs::read_to_string(la.canonical_repository.join("publication-wip.txt")).unwrap(), "preserve this dirty WIP");
        let active = runner.leases.enter_repository_work(&la).unwrap();
        let blocked_takeover = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a","take_over":true}), "owner-a-taken").await;
        assert_eq!(blocked_takeover["isError"], true, "{blocked_takeover}");
        assert!(blocked_takeover.to_string().contains("ExecutionInProgress"));
        assert!(runner.leases.get(a["lease"].as_str().unwrap()).is_some());
        drop(active);
        std::fs::write(la.canonical_repository.join("handover.txt"), "preserve during owner transfer").unwrap();
        let handover = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a","take_over":true}), "owner-a-taken").await;
        assert_ne!(handover["isError"], true, "{handover}");
        assert!(runner.leases.get(a["lease"].as_str().unwrap()).is_none());
        assert_eq!(ha.turn(a["session_id"].as_str().unwrap(), a["turn_id"].as_str().unwrap()).unwrap().unwrap().status, "interrupted");
        let previous_lease = a["lease"].clone();
        let a = structured_content(&handover).clone();
        let la = runner.leases.get(a["lease"].as_str().unwrap()).unwrap();
        assert_eq!(runner.leases.leases_by_repository(&la.canonical_repository).len(), 1);
        assert_eq!(std::fs::read_to_string(la.canonical_repository.join("handover.txt")).unwrap(), "preserve during owner transfer");
        let stale = dispatch_fixture_with_host_session(&runner, INVOKE, json!({"lease":previous_lease,
            "tool":"octofs__text_editor","arguments":{"path":"stale.txt","text":"must not write"}}), "owner-a").await;
        assert_eq!(stale["isError"], true, "{stale}");
        assert!(!la.canonical_repository.join("stale.txt").exists());
        // Both existing physical-root work claims can be held concurrently.
        let claim_a = runner.leases.enter_repository_work(&la).unwrap();
        let claim_b = runner.leases.enter_repository_work(&lb).unwrap();
        drop(claim_b);
        let edited = dispatch_fixture_with_host_session(&runner, INVOKE, json!({
            "lease":b["lease"],"work_session":b["work_session"],"tool":"octofs__text_editor",
            "arguments":{"path":"source.txt","text":"branch B dirty"}}), "owner-b").await;
        assert_ne!(edited["isError"], true, "{edited}");
        drop(claim_a);
        std::fs::write(la.canonical_repository.join("source.txt"), "branch A dirty").unwrap();
        crate::repository_policy::write(&la.canonical_repository, "Branch copy is not authority").unwrap();
        let b_handoff = hb.handoff().unwrap();
        let closed = dispatch_fixture_with_host_session(&runner, CLOSE_REPOSITORY, json!({
            "lease":a["lease"],"work_session":a["work_session"],"outcome":"completed","final_summary":"Branch A fixture complete"}), "owner-a-taken").await;
        assert_ne!(closed["isError"], true, "{closed}");
        let a_handoff = ha.handoff().unwrap();
        let reopened = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a","interaction_id":Uuid::new_v4().to_string()}), "owner-a-reopened").await;
        assert_ne!(reopened["isError"], true, "{reopened}");
        let reopened = structured_content(&reopened);
        let resumed = runner.leases.get(reopened["lease"].as_str().unwrap()).unwrap();
        assert_eq!(resumed.workspace.id, la.workspace.id);
        assert_eq!(resumed.canonical_repository, la.canonical_repository);
        assert_eq!(std::fs::read_to_string(resumed.canonical_repository.join("source.txt")).unwrap(), "branch A dirty");
        assert!(reopened["instructions"].as_str().unwrap().contains("Canonical Project policy"));
        assert!(!reopened["instructions"].as_str().unwrap().contains("Branch copy is not authority"));
        assert_eq!(ha.handoff().unwrap(), a_handoff);
        assert_eq!(hb.handoff().unwrap(), b_handoff);
        assert_eq!(hb.turn(b["session_id"].as_str().unwrap(), b["turn_id"].as_str().unwrap()).unwrap().unwrap().status, "active");
        // No canonical Workspace history was superseded or populated by these branches.
        assert!(repository_history_for_repository(&runner, &repository).unwrap().latest_conversation().unwrap().is_none());
        for lease in runner.leases.live_leases() { lease.runtime.close().await; }
        drop(runner);
        let restarted = Runner::load(root.clone()).unwrap();
        let recovered = dispatch_fixture_with_host_session(&restarted, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a","interaction_id":Uuid::new_v4().to_string()}), "owner-a-reopened").await;
        assert_ne!(recovered["isError"], true, "{recovered}");
        let recovered = structured_content(&recovered);
        assert_eq!(recovered["workspace"], a["workspace"]);
        assert_eq!(recovered["session_id"], reopened["session_id"]);
        assert_eq!(std::fs::read_to_string(la.canonical_repository.join("source.txt")).unwrap(), "branch A dirty");
        assert_eq!(hb.turn(b["session_id"].as_str().unwrap(), b["turn_id"].as_str().unwrap()).unwrap().unwrap().status, "active");
        for lease in restarted.leases.live_leases() { lease.runtime.close().await; }
        drop(restarted);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn branch_workspace_shared_shrimp_serializes_reads_and_writes_without_source_claim() {
        use futures_util::FutureExt;
        let (root, repository, runner) = runner_fixture();
        let a = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/a","authorize_branch_change":true,"base_ref":"main"}), "a").await;
        let b = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"feature/b","authorize_branch_change":true,"base_ref":"main"}), "b").await;
        assert_ne!(a["isError"], true, "{a}"); assert_ne!(b["isError"], true, "{b}");
        let a = structured_content(&a); let b = structured_content(&b);
        let la = runner.leases.get(a["lease"].as_str().unwrap()).unwrap();
        let lb = runner.leases.get(b["lease"].as_str().unwrap()).unwrap();
        let guard = runner.leases.shrimp_guard(la.project_repository());
        assert!(Arc::ptr_eq(&guard, &runner.leases.shrimp_guard(lb.project_repository())));
        let held = guard.lock().await;
        let mut read = Box::pin(dispatch_fixture_with_host_session(&runner, INVOKE,
            json!({"lease":b["lease"],"tool":"shrimp__read","arguments":{}}), "b"));
        assert!(read.as_mut().now_or_never().is_none(), "even read-only Shrimp calls must wait for the Project guard");
        drop(held);
        let read = read.await; assert_ne!(read["isError"], true, "{read}");
        let source_claim = runner.leases.enter_repository_work(&la).unwrap();
        let (one, two) = tokio::join!(
            dispatch_fixture_with_host_session(&runner, INVOKE, json!({"lease":a["lease"],"tool":"shrimp__update","arguments":{"key":"A","value":1}}), "a"),
            dispatch_fixture_with_host_session(&runner, INVOKE, json!({"lease":b["lease"],"tool":"shrimp__update","arguments":{"key":"B","value":2}}), "b"));
        assert_ne!(one["isError"], true, "{one}"); assert_ne!(two["isError"], true, "{two}");
        drop(source_claim);
        let tasks: Value = serde_json::from_slice(&std::fs::read(repository.join(".developer/planner/fixture.json")).unwrap()).unwrap();
        assert_eq!(tasks, json!({"A":1,"B":2}));
        assert!(!la.canonical_repository.join(".developer/planner/fixture.json").exists());
        assert!(!lb.canonical_repository.join(".developer/planner/fixture.json").exists());
        for lease in runner.leases.live_leases() { lease.runtime.close().await; }
        drop(runner); std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn branch_workspace_drift_blocks_mutation_and_canonical_legacy_collision() {
        let (root, repository, runner) = runner_fixture();
        let invalid = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","take_over":true}), "explicit").await;
        assert_eq!(invalid["isError"], true, "{invalid}");
        let opened = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"main"}), "explicit").await;
        assert_ne!(opened["isError"], true, "{opened}");
        let opened = structured_content(&opened);
        let lease = runner.leases.get(opened["lease"].as_str().unwrap()).unwrap();
        assert_eq!(lease.canonical_repository, repository);
        let legacy = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture"}), "legacy").await;
        assert_eq!(legacy["isError"], true, "{legacy}");
        branch_fixture_git(&repository, &["checkout", "-b", "drift"]);
        let result = dispatch_fixture_with_host_session(&runner, INVOKE,
            json!({"lease":opened["lease"],"tool":"octofs__text_editor","arguments":{"path":"forbidden.txt","text":"must not write"}}), "explicit").await;
        assert_eq!(result["isError"], true, "{result}");
        assert!(!repository.join("forbidden.txt").exists());
        branch_fixture_git(&repository, &["checkout", "main"]);
        let closed = dispatch_fixture_with_host_session(&runner, CLOSE_REPOSITORY,
            json!({"lease":opened["lease"],"outcome":"completed","final_summary":"drift rejected"}), "explicit").await;
        assert_ne!(closed["isError"], true, "{closed}");
        let legacy = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture"}), "legacy").await;
        assert_ne!(legacy["isError"], true, "{legacy}");
        let explicit = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","branch":"main"}), "explicit").await;
        assert_eq!(explicit["isError"], true, "{explicit}");
        for lease in runner.leases.live_leases() { lease.runtime.close().await; }
        drop(runner); std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(target_os = "linux")]
    fn runner_fixture() -> (std::path::PathBuf, std::path::PathBuf, Runner) {
        let root = std::env::temp_dir().join(format!("developer-branch-fixture-{}", Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        branch_fixture_git(&repository, &["init", "--quiet", "--initial-branch=main"]);
        branch_fixture_git(&repository, &["commit", "--quiet", "--allow-empty", "-m", "Fixture"]);
        std::fs::write(root.join("install.json"), serde_json::to_vec(&json!({
            "slug":"fixture", "lease_owner":"fixture", "listen":"127.0.0.1:57123",
            "public_origin":"https://example.test", "transport":"server"
        })).unwrap()).unwrap();
        let provider = root.join("provider.py");
        std::fs::write(&provider, r#"
import json,sys,os,pathlib
mode=sys.argv[1]
for line in sys.stdin:
    request=json.loads(line)
    if 'id' not in request: continue
    if request['method']=='initialize':
        result={'protocolVersion':request['params']['protocolVersion'],'capabilities':{'tools':{}},'serverInfo':{'name':'branch-fixture','version':'1'}}
    elif request['method']=='tools/list':
        names=['view','text_editor','batch_edit','extract_lines'] if mode=='files' else ['read','update']
        result={'tools':[{'name':name,'description':'Workspace fixture','inputSchema':{'type':'object'},'annotations':{'readOnlyHint':name in ['view','extract_lines','read']}} for name in names]}
    elif request['method']=='tools/call':
        name=request['params']['name']; args=request['params'].get('arguments',{})
        if mode=='files':
            path=pathlib.Path(args.get('path','source.txt'))
            if name=='text_editor': path.write_text(args['text'])
            value={'root':os.getcwd(),'text':path.read_text() if path.exists() else ''}
        else:
            directory=pathlib.Path(os.environ['DATA_DIR']); directory.mkdir(parents=True,exist_ok=True)
            path=directory/'fixture.json'
            value=json.loads(path.read_text()) if path.exists() else {}
            if name=='update':
                value[args['key']]=args['value']; path.write_text(json.dumps(value))
            value={'directory':str(directory),'tasks':value}
        result={'content':[{'type':'text','text':json.dumps(value)}]}
    else: result={}
    print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':result}),flush=True)
"#).unwrap();
        std::fs::write(root.join("runtime.json"), serde_json::to_vec(&json!({
            "servers":{
                "octofs":{"command":"/usr/bin/python3","args":[provider,"files"],"enabled":true,"lifecycle":"owner","execution_binding":"host","tools":["view","text_editor","batch_edit","extract_lines"]},
                "shrimp":{"command":"/usr/bin/python3","args":[provider,"shrimp"],"enabled":true,"lifecycle":"owner","execution_binding":"host","env":{"DATA_DIR":".developer/planner"},"tools":["read","update"]}
            },"projects":{"Fixture":{"repository":repository}}
        })).unwrap()).unwrap();
        crate::execution_target::InstanceSettings::default().save(&root).unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        (root, repository, runner)
    }

    #[cfg(target_os = "linux")]
    fn branch_fixture_git(root: &std::path::Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@localhost"])
            .current_dir(root).args(args).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    #[cfg(windows)]
    fn runner_fixture() -> (std::path::PathBuf, std::path::PathBuf, Runner) {
        let root =
            std::env::temp_dir().join(format!("developer-close-reopen-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        assert!(
            std::process::Command::new("git")
                .args(["init", "--quiet", "--initial-branch=main"])
                .current_dir(&repository)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            std::process::Command::new("git")
                .args([
                    "-c",
                    "user.name=Developer Fixture",
                    "-c",
                    "user.email=fixture@localhost",
                    "commit",
                    "--quiet",
                    "--allow-empty",
                    "-m",
                    "Fixture",
                ])
                .current_dir(&repository)
                .status()
                .unwrap()
                .success()
        );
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

    #[cfg(any(windows, target_os = "linux"))]
    async fn dispatch_fixture(runner: &Runner, name: &str, mut arguments: Value) -> Value {
        if name == INVOKE && arguments.get("turn_id").is_none() {
            let turn_id = arguments
                .get("lease")
                .and_then(Value::as_str)
                .and_then(|token| runner.leases.get(token))
                .and_then(|lease| {
                    resolve_work_session(
                        &lease,
                        arguments.get("work_session").and_then(Value::as_str),
                    )
                    .ok()
                })
                .and_then(|session| session.current_turn_id())
                .unwrap_or_else(|| "00000000-0000-4000-8000-000000000000".into());
            arguments["turn_id"] = json!(turn_id);
        }
        if name == OPEN_REPOSITORY
            && let Some(object) = arguments.as_object_mut()
            && !object.contains_key("user_prompt")
        {
            object.insert("user_prompt".into(), json!("fixture prompt"));
        }
        if matches!(name, INVOKE | CLOSE_REPOSITORY | "finalize_turn")
            && let Some(object) = arguments.as_object_mut()
            && !object.contains_key("handoff_delta")
        {
            object.insert(
                "handoff_delta".into(),
                json!({
                    "goal": "Exercise native lifecycle regression fixtures.",
                    "current_state": "The fixture reached the requested operation.",
                    "completed": [],
                    "next_actions": [],
                    "blockers": [],
                    "verification": [],
                    "changed_areas": [],
                    "relevant_artifacts": []
                }),
            );
            object.insert("next_action".into(), json!("Continue fixture lifecycle."));
            if let Some(lease) = object["lease"]
                .as_str()
                .and_then(|token| runner.leases.get(token))
                && let Ok(session) =
                    resolve_work_session(&lease, object.get("work_session").and_then(Value::as_str))
                && let Some(turn) = session.current_turn_id()
                && let Some(link) = repository_history(runner, &lease)
                    .unwrap()
                    .latest_log_item_id(&turn)
                    .unwrap()
            {
                object.insert("review_of".into(), json!(link));
                object.insert(
                    "review".into(),
                    json!({
                        "finding":"Fixture result inspected.",
                        "decision":"Continue the lifecycle regression.",
                        "blocker":"", "verification":"Previous fixture result checked.",
                        "milestone":"", "continuation":"Run the next fixture action.",
                    "handoff_update":"changed", "runner_memory":"none",
                        "turn_finalization":if matches!(name, CLOSE_REPOSITORY | "finalize_turn") {"close"} else {"continue"}
                    }),
                );
            }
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
    #[cfg(any(windows, target_os = "linux"))]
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

    #[cfg(any(windows, target_os = "linux"))]
    fn structured_content(value: &Value) -> &Value {
        value
            .get("structuredContent")
            .expect("tool result must contain structuredContent")
    }

    #[test]
    #[cfg(windows)]
    fn owner_repository_history_reads_latest_conversation_without_execution_lease() {
        let (root, repository, runner) = runner_fixture();
        let history = repository_history_for_repository(&runner, &repository).unwrap();

        history
            .ensure_conversation("conversation-old", 1, "host-old")
            .unwrap();
        history
            .ensure_turn(
                "conversation-old",
                Some("host-turn-old"),
                Some(b"older prompt"),
                2,
                Some("Older turn"),
            )
            .unwrap();

        history
            .ensure_conversation("conversation-new", 10, "host-new")
            .unwrap();
        let (current_turn, created) = history
            .ensure_turn(
                "conversation-new",
                Some("host-turn-new"),
                Some(b"new exact prompt"),
                11,
                Some("Current turn"),
            )
            .unwrap();
        assert!(created);
        history
            .append_log_item_auto(crate::repository_history::AutoLogItemWrite {
                item_id: "owner-log-1",
                turn_id: &current_turn.turn_id,
                occurred_at: 12,
                kind: "tool_result",
                tool: Some("shell"),
                summary: "owner history log",
                status: Some("complete"),
                request_preview: Some("echo owner-history"),
                result_preview: Some("ok"),
                detail: None,
            })
            .unwrap();
        history
            .mark_continuation_pending(
                "conversation-new",
                &current_turn.turn_id,
                "owner-event",
                "shell",
                13,
            )
            .unwrap();

        assert!(runner.leases.live_leases().is_empty());
        let snapshot =
            owner_repository_history(&runner, "Fixture", &OwnerRepositoryHistoryQuery::default())
                .unwrap();

        assert_eq!(
            snapshot
                .pointer("/conversation/conversation_id")
                .and_then(Value::as_str),
            Some("conversation-new")
        );
        assert_eq!(
            snapshot
                .pointer("/conversation/turn_count")
                .and_then(Value::as_u64),
            Some(1)
        );
        assert_eq!(
            snapshot
                .pointer("/history/turns/0/turn_id")
                .and_then(Value::as_str),
            Some(current_turn.turn_id.as_str())
        );
        let header = &snapshot["history"]["turns"][0];
        assert_eq!(header["hydrated"], false);
        assert!(header.get("user_prompt").is_none());
        assert!(header.get("log_items").is_none());
        let repository_page = owner_repository_history(
            &runner,
            "Fixture",
            &OwnerRepositoryHistoryQuery {
                scope: Some("repository".into()),
                limit: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            repository_page["history"]["turns"][0]["conversation_id"],
            "conversation-new"
        );
        assert_eq!(repository_page["history"]["has_more"], true);
        assert_eq!(
            repository_page["history"]["turns"][0]["metadata"]["continuation"]["state"],
            "awaiting_model_continuation"
        );
        assert!(
            repository_page["history"]["turns"][0]["metadata"]["continuation"]
                .get("linked_event_id")
                .is_none()
        );
        assert!(
            repository_page["history"]["turns"][0]
                .get("user_prompt")
                .is_none()
        );
        assert!(
            repository_page["history"]["turns"][0]
                .get("log_items")
                .is_none()
        );
        let repository_cursor = repository_page["history"]["next_cursor"]
            .as_str()
            .expect("repository history cursor")
            .to_string();
        let repository_older_page = owner_repository_history(
            &runner,
            "Fixture",
            &OwnerRepositoryHistoryQuery {
                scope: Some("repository".into()),
                cursor: Some(repository_cursor),
                limit: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            repository_older_page["history"]["turns"][0]["conversation_id"],
            "conversation-old"
        );
        assert_eq!(repository_older_page["history"]["has_more"], false);
        history
            .append_artifact(crate::repository_history::ArtifactWrite {
                artifact_id: "owner-artifact",
                turn_id: &current_turn.turn_id,
                ordinal: 0,
                created_at: 12,
                label: "Lazy artifact",
                uri: "artifact://fixture",
                metadata: None,
            })
            .unwrap();
        for view in ["prompt", "logs", "artifacts", "final_state", "details"] {
            let selected = owner_repository_history(
                &runner,
                "Fixture",
                &OwnerRepositoryHistoryQuery {
                    view: Some(view.into()),
                    turn_id: Some(current_turn.turn_id.clone()),
                    ..Default::default()
                },
            )
            .unwrap();
            let turn = &selected["history"]["turns"][0];
            assert_eq!(turn.get("user_prompt").is_some(), view == "prompt");
            assert_eq!(
                turn.get("log_items").is_some(),
                matches!(view, "logs" | "details")
            );
            assert_eq!(
                turn.get("artifacts").is_some(),
                matches!(view, "artifacts" | "details")
            );
            if view == "prompt" {
                assert_eq!(turn["user_prompt"], "new exact prompt");
            }
            if view == "logs" {
                assert_eq!(turn["log_items"][0]["summary"], "owner history log");
            }
        }
        let listing = owner_repository_history(
            &runner,
            "Fixture",
            &OwnerRepositoryHistoryQuery {
                view: Some("conversations".into()),
                limit: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            listing["conversations"][0]["conversation_id"],
            "conversation-new"
        );
        assert_eq!(listing["has_more"], true);
        let older = owner_repository_history(
            &runner,
            "Fixture",
            &OwnerRepositoryHistoryQuery {
                conversation_id: Some("conversation-old".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            older["history"]["turns"][0]["metadata"]["prompt_preview"],
            "older prompt"
        );
        let (resumed, _) = history
            .ensure_turn(
                "conversation-old",
                Some("host-turn-resumed"),
                Some(b"resume the older Conversation"),
                20,
                None,
            )
            .unwrap();
        // Both Conversations are touched by supersession. Creation-time tie breaking
        // must not make the newer, superseded Conversation look current in the UI.
        for cursor in [None, repository_page["history"]["next_cursor"].as_str()] {
            let resumed_page = owner_repository_history(
                &runner,
                "Fixture",
                &OwnerRepositoryHistoryQuery {
                    scope: Some("repository".into()),
                    cursor: cursor.map(str::to_owned),
                    limit: Some(1),
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(
                resumed_page["conversation"]["conversation_id"],
                "conversation-old"
            );
            assert_eq!(resumed_page["turn_id"], resumed.turn_id);
            assert!(
                resumed_page["history"]["turns"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|turn| turn["hydrated"] == false)
            );
        }
        assert!(runner.leases.live_leases().is_empty());

        drop(history);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    #[cfg(windows)]
    async fn global_package_management_works_without_projects_or_leases() {
        let (root, _, runner) = runner_fixture();
        let mut config =
            crate::core::runtime_config::RuntimeConfig::load(&runner.config_dir).unwrap();
        config.projects.clear();
        config.save(&runner.config_dir).unwrap();
        let source = root.join("global-example");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(
            source.join("SKILL.md"),
            "---\nname: global-example\ndescription: global fixture\n---\nVersion one",
        )
        .unwrap();
        let mut requests = vec![
            ("manage_skills", json!({"action":"list"})),
            ("manage_mcp", json!({"action":"list"})),
            (
                "manage_skills",
                json!({"action":"install","name":"global-example","source_path":source,"source_url":"https://example.test/global-example","version":"v1"}),
            ),
            (
                "manage_skills",
                json!({"action":"disable","name":"global-example"}),
            ),
            (
                "manage_skills",
                json!({"action":"enable","name":"global-example"}),
            ),
        ];
        for (tool, args) in requests.drain(..) {
            let result = dispatch_fixture(&runner, tool, args).await;
            assert_ne!(
                result.get("isError"),
                Some(&Value::Bool(true)),
                "{tool}: {result}"
            );
            assert!(runner.leases.live_leases().is_empty());
            assert!(
                crate::core::runtime_config::RuntimeConfig::load(&runner.config_dir)
                    .unwrap()
                    .projects
                    .is_empty()
            );
        }
        // This fixture has no signed startup/catalog authority. Reach the same backend error
        // without a Project/lease prerequisite rather than fabricating a healthy inventory.
        let components =
            dispatch_fixture(&runner, "manage_components", json!({"action":"list"})).await;
        assert_eq!(components.get("isError"), Some(&Value::Bool(true)));
        assert!(
            structured_content(&components)["message"]
                .as_str()
                .unwrap()
                .contains("startup.json")
        );
        assert!(
            crate::core::runtime_config::RuntimeConfig::load(&runner.config_dir)
                .unwrap()
                .enabled_skills
                .contains(&"global-example".to_owned())
        );
        std::fs::write(
            source.join("SKILL.md"),
            "---\nname: global-example\ndescription: global fixture\n---\nVersion two",
        )
        .unwrap();
        let update=dispatch_fixture(&runner,"manage_skills",json!({"action":"update","name":"global-example","source_path":source,"source_url":"https://example.test/global-example","version":"v2"})).await;
        assert_ne!(update.get("isError"), Some(&Value::Bool(true)), "{update}");
        let rejected = dispatch_fixture(
            &runner,
            "manage_skills",
            json!({"action":"list","project":"made-up"}),
        )
        .await;
        assert_eq!(rejected.get("isError"), Some(&Value::Bool(true)));
        drop(runner);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn repository_evidence_views_page_across_conversations_without_cross_hydration() {
        let (root, repository, runner) = runner_fixture();
        let history = repository_history_for_repository(&runner, &repository).unwrap();
        for (id, prompt, time) in [
            ("older-chat", "older exact prompt", 1),
            ("other-chat", "other exact prompt", 3),
        ] {
            history.ensure_conversation(id, time, id).unwrap();
            let (turn, _) = history
                .ensure_turn(id, Some(id), Some(prompt.as_bytes()), time + 1, None)
                .unwrap();
            history
                .append_log_item_auto(crate::repository_history::AutoLogItemWrite {
                    item_id: id,
                    turn_id: &turn.turn_id,
                    occurred_at: time + 1,
                    kind: "tool_result",
                    tool: Some("shell"),
                    summary: prompt,
                    status: Some("complete"),
                    request_preview: None,
                    result_preview: None,
                    detail: None,
                })
                .unwrap();
            history
                .append_artifact(crate::repository_history::ArtifactWrite {
                    artifact_id: id,
                    turn_id: &turn.turn_id,
                    ordinal: 0,
                    created_at: time + 1,
                    label: prompt,
                    uri: "artifact://lazy",
                    metadata: None,
                })
                .unwrap();
        }
        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","user_prompt":"current exact prompt"}),
        )
        .await;
        let lease = structured_content(&opened)["lease"].clone();
        let mut cursor = None;
        let mut prompts = Vec::new();
        loop {
            let mut args = json!({"lease":lease,"scope":"repository","view":"prompt","limit":1});
            if let Some(value) = &cursor {
                args["cursor"] = json!(value);
            }
            let result = dispatch_fixture(&runner, QUERY_HISTORY, args).await;
            assert_ne!(result.get("isError"), Some(&Value::Bool(true)), "{result}");
            let page = structured_content(&result);
            let rows = page["turns"].as_array().unwrap();
            assert_eq!(rows.len(), 1);
            let turn = &rows[0];
            assert!(turn["conversation_id"].is_string());
            assert!(turn["started_at"].is_number());
            assert!(turn.get("log_items").is_none());
            assert!(turn.get("artifacts").is_none());
            prompts.push(turn["user_prompt"].as_str().unwrap().to_owned());
            if page["has_more"] == false {
                break;
            }
            cursor = Some(page["next_cursor"].as_str().unwrap().to_owned());
        }
        assert_eq!(
            prompts,
            [
                "current exact prompt",
                "other exact prompt",
                "older exact prompt"
            ]
        );
        let logs = dispatch_fixture(
            &runner,
            QUERY_HISTORY,
            json!({"lease":lease,"scope":"repository","view":"logs"}),
        )
        .await;
        assert_ne!(logs.get("isError"), Some(&Value::Bool(true)), "{logs}");
        let logs = structured_content(&logs);
        assert_eq!(logs["turns"].as_array().unwrap().len(), 3);
        for turn in logs["turns"].as_array().unwrap() {
            assert!(turn.get("user_prompt").is_none());
            assert!(turn.get("log_items").is_some());
            assert!(turn.get("artifacts").is_none());
        }
        let artifacts = dispatch_fixture(
            &runner,
            QUERY_HISTORY,
            json!({"lease":lease,"scope":"repository","view":"artifacts"}),
        )
        .await;
        assert_ne!(
            artifacts.get("isError"),
            Some(&Value::Bool(true)),
            "{artifacts}"
        );
        let artifacts = structured_content(&artifacts);
        assert!(artifacts["turns"].as_array().unwrap().is_empty());
        let items = artifacts["repository_artifacts"]["items"]
            .as_array()
            .unwrap();
        assert_eq!(items.len(), 2);
        for item in items {
            assert!(item.get("user_prompt").is_none());
            assert!(item.get("log_items").is_none());
        }
        let closed = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":lease})).await;
        assert_ne!(closed.get("isError"), Some(&Value::Bool(true)), "{closed}");
        drop(history);
        drop(runner);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    #[cfg(windows)]
    fn large_history_bootstrap_scales_with_headers_not_evidence() {
        let (root, repository, runner) = runner_fixture();
        let history = repository_history_for_repository(&runner, &repository).unwrap();
        history
            .ensure_conversation("large-chat", 1, "host")
            .unwrap();
        let prompt = "P".repeat(32_768);
        let mut last_turn = String::new();
        for index in 0..100 {
            last_turn = history
                .ensure_turn("large-chat", None, Some(prompt.as_bytes()), index + 2, None)
                .unwrap()
                .0
                .turn_id;
        }
        let before = owner_repository_history(&runner, "Fixture", &Default::default()).unwrap();
        let database = rusqlite::Connection::open(history.path()).unwrap();
        database
            .execute(
                "UPDATE turns SET metadata_json=?1 WHERE turn_id=?2",
                rusqlite::params![
                    serde_json::to_vec(&json!({"large_review":"F".repeat(1_048_576)})).unwrap(),
                    &last_turn
                ],
            )
            .unwrap();
        database.execute(
            "WITH RECURSIVE records(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM records WHERE n<10000)
             INSERT INTO log_items(item_id,turn_id,ordinal,occurred_at,kind,summary)
             SELECT 'large-log-'||n,?1,n,n,'tool_result','large history evidence' FROM records",
            [&last_turn],
        ).unwrap();
        history
            .append_artifact(crate::repository_history::ArtifactWrite {
                artifact_id: "large-artifact",
                turn_id: &last_turn,
                ordinal: 1,
                created_at: 200,
                label: "Large artifact",
                uri: "artifact://large",
                metadata: Some(&json!({"body":"A".repeat(1_048_576)})),
            })
            .unwrap();
        let after = owner_repository_history(&runner, "Fixture", &Default::default()).unwrap();
        let (headers, _) = history
            .evidence_turn_page(Some("large-chat"), None, None, None, 10)
            .unwrap();
        assert_eq!(headers.len(), 10);
        for header in headers {
            if let Some(metadata) = header.metadata.as_ref() {
                assert!(metadata.get("large_review").is_none());
                assert!(
                    metadata
                        .as_object()
                        .is_some_and(|object| { object.keys().all(|key| key == "continuation") })
                );
            }
            assert!(
                header
                    .prompt_bytes
                    .as_ref()
                    .is_none_or(|bytes| String::from_utf8_lossy(bytes).chars().count() <= 240)
            );
        }
        assert_eq!(after["conversation"]["turn_count"], 100);
        assert_eq!(after["history"]["turns"].as_array().unwrap().len(), 10);
        assert!(
            after["history"]["turns"]
                .as_array()
                .unwrap()
                .iter()
                .all(|turn| turn.get("log_items").is_none()
                    && turn.get("artifacts").is_none()
                    && turn.get("user_prompt").is_none())
        );
        let before_bytes = serde_json::to_vec(&before).unwrap().len();
        let after_bytes = serde_json::to_vec(&after).unwrap().len();
        // Only the decimal log/artifact counters grow: 0 -> 10000 and 0 -> 1.
        assert_eq!(after_bytes, before_bytes + 4);
        eprintln!(
            "history budget: 100 Turns / 10000 logs / 1MiB artifact; bootstrap {after_bytes} bytes"
        );
        drop(database);
        drop(history);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn patch_249_reset_preserves_empty_partial_delta_and_close_lifecycle() {
        for finalize_first in [true, false] {
            let (root, _, runner) = runner_fixture();
            let opened = dispatch_fixture_with_host_session(
                &runner,
                OPEN_REPOSITORY,
                json!({
                    "repository":"Fixture", "user_prompt":"Reset must not interrupt my Turn.",
                    "interaction_id":uuid::Uuid::new_v4().to_string()
                }),
                "reset-chat",
            )
            .await;
            let opened = structured_content(&opened);
            let lease = opened["lease"].as_str().unwrap();
            let turn = opened["turn_id"].as_str().unwrap();
            let lease_ref = runner.leases.get(lease).unwrap();
            let history = repository_history(&runner, &lease_ref).unwrap();
            history.reset_handoff().unwrap();
            assert!(apply_repository_handoff_delta(&runner, &lease_ref, &json!({})).is_ok());
            assert!(history.handoff().unwrap().is_none());
            assert!(
                apply_repository_handoff_delta(
                    &runner,
                    &lease_ref,
                    &json!({"verification":["after reset"]})
                )
                .is_ok()
            );
            assert_eq!(
                history.handoff().unwrap().unwrap()["verification"],
                json!(["after reset"])
            );
            history.reset_handoff().unwrap();
            if finalize_first {
                let result = dispatch_fixture_with_host_session(&runner, "finalize_turn", json!({
                    "lease":lease,"turn_id":turn,"outcome":"completed","final_summary":"Reset lifecycle verified.",
                    "handoff_delta":{},"next_action":"Release lease."
                }), "reset-chat").await;
                assert_ne!(result.get("isError"), Some(&Value::Bool(true)), "{result}");
                assert!(history.handoff().unwrap().is_none());
            }
            let closed = dispatch_fixture_with_host_session(&runner, CLOSE_REPOSITORY, json!({
                "lease":lease,"turn_id":turn,"handoff_delta":{},"next_action":"Acceptance complete."
            }), "reset-chat").await;
            assert_eq!(structured_content(&closed)["closed"], true, "{closed}");
            assert!(runner.leases.get(lease).is_none());
            assert!(history.handoff().unwrap().is_none());
            assert_ne!(
                history
                    .turn(
                        opened["conversation"]["conversation_id"].as_str().unwrap(),
                        turn
                    )
                    .unwrap()
                    .unwrap()
                    .status,
                "active"
            );
            drop(history);
            drop(lease_ref);
            drop(runner);
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    #[cfg(windows)]
    fn patch_249_owner_details_preserve_lazy_prompt_projection() {
        owner_repository_history_reads_latest_conversation_without_execution_lease();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn finalized_turn_can_release_lease_without_review() {
        let (root, _, runner) = runner_fixture();
        let opened = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "user_prompt":"exact request",
                "interaction_id":"33333333-3333-4333-8333-333333333333"
            }),
            "release-chat",
        )
        .await;
        let opened = structured_content(&opened);
        let lease = opened["lease"].as_str().unwrap();
        let turn = opened["turn_id"].as_str().unwrap();
        let finalized = dispatch_fixture_with_host_session(
            &runner,
            "finalize_turn",
            json!({
                "lease":lease,
                "turn_id":turn,
                "outcome":"completed",
                "final_summary":"Verified request."
            }),
            "release-chat",
        )
        .await;
        assert_ne!(
            finalized.get("isError"),
            Some(&Value::Bool(true)),
            "{finalized}"
        );
        assert!(runner.leases.get(lease).is_some());

        let released = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({
                "lease":lease,
                "handoff_delta":{},
                "next_action":"Release finalized lease."
            }),
            "release-chat",
        )
        .await;
        assert_ne!(
            released.get("isError"),
            Some(&Value::Bool(true)),
            "{released}"
        );
        assert_eq!(structured_content(&released)["closed"], true);
        assert!(runner.leases.get(lease).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn retried_mcp_request_reuses_event_and_original_review_anchor() {
        let (root, _, runner) = runner_fixture();
        let opened = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "user_prompt":"retry exact request",
                "interaction_id":"44444444-4444-4444-8444-444444444444"
            }),
            "retry-chat",
        )
        .await;
        let opened = structured_content(&opened);
        let lease = opened["lease"].as_str().unwrap();
        let turn = opened["turn_id"].as_str().unwrap();

        let anchor = crate::activity::REQUEST_ID
            .scope(
                rmcp::model::RequestId::String("anchor-request".into()),
                dispatch_fixture_with_host_session(
                    &runner,
                    INVOKE,
                    json!({
                        "lease":lease,
                        "turn_id":turn,
                        "tool":"discover_tools",
                        "arguments":{"name":"shell"}
                    }),
                    "retry-chat",
                ),
            )
            .await;
        assert_ne!(anchor.get("isError"), Some(&Value::Bool(true)), "{anchor}");
        let lease_ref = runner.leases.get(lease).unwrap();
        let history = repository_history(&runner, &lease_ref).unwrap();
        let anchor_event = history.latest_log_item_id(turn).unwrap().unwrap();
        drop(history);
        drop(lease_ref);

        let retry_arguments = json!({
            "lease":lease,
            "turn_id":turn,
            "tool":"discover_tools",
            "arguments":{"name":"shell"},
            "handoff_delta":{},
            "next_action":"Continue retry regression.",
            "review_of":anchor_event,
            "review":{
                "finding":"Anchor result inspected.",
                "decision":"Exercise exact MCP retry.",
                "milestone":"",
                "verification":"Anchor event is available.",
                "blocker":"",
                "continuation":"Retry the same request.",
                "handoff_update":"unchanged",
                "runner_memory":"none",
                "turn_finalization":"continue"
            }
        });
        let first = crate::activity::REQUEST_ID
            .scope(
                rmcp::model::RequestId::String("retry-request".into()),
                dispatch_fixture_with_host_session(
                    &runner,
                    INVOKE,
                    retry_arguments.clone(),
                    "retry-chat",
                ),
            )
            .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let lease_ref = runner.leases.get(lease).unwrap();
        let history = repository_history(&runner, &lease_ref).unwrap();
        let first_event = history.latest_log_item_id(turn).unwrap().unwrap();
        drop(history);
        drop(lease_ref);

        let second = crate::activity::REQUEST_ID
            .scope(
                rmcp::model::RequestId::String("retry-request".into()),
                dispatch_fixture_with_host_session(&runner, INVOKE, retry_arguments, "retry-chat"),
            )
            .await;
        assert_ne!(second.get("isError"), Some(&Value::Bool(true)), "{second}");

        let lease_ref = runner.leases.get(lease).unwrap();
        let history = repository_history(&runner, &lease_ref).unwrap();
        assert_eq!(
            history.latest_log_item_id(turn).unwrap().as_deref(),
            Some(first_event.as_str())
        );
        let (logs, _) = history.log_page(turn, None, 50, None, None, None).unwrap();
        assert_eq!(logs.iter().filter(|item| item.tool.is_some()).count(), 2);

        assert_eq!(
            logs.iter().filter(|item| item.kind == "review").count(),
            1,
            "one semantic review must persist as one structured chronology row"
        );
        let review = history
            .log_item_detail(&format!("review:{anchor_event}"))
            .unwrap()
            .expect("structured review row");
        assert_eq!(
            review
                .detail
                .as_ref()
                .and_then(|value| value.pointer("/review/decision"))
                .and_then(Value::as_str),
            Some("Exercise exact MCP retry.")
        );
        drop(history);
        drop(lease_ref);

        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":lease}),
            "retry-chat",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    #[cfg(windows)]
    async fn same_host_request_distinct_invokes_get_distinct_review_anchors() {
        let (root, _, runner) = runner_fixture();
        let opened = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "user_prompt":"same host request distinct invokes",
                "interaction_id":"55555555-5555-4555-8555-555555555555"
            }),
            "same-host-chat",
        )
        .await;
        let opened = structured_content(&opened);
        let lease = opened["lease"].as_str().unwrap();
        let turn = opened["turn_id"].as_str().unwrap();

        let first = crate::activity::REQUEST_ID
            .scope(
                rmcp::model::RequestId::String("same-host-request".into()),
                dispatch_fixture_with_host_session(
                    &runner,
                    INVOKE,
                    json!({
                        "lease":lease,
                        "turn_id":turn,
                        "tool":"discover_tools",
                        "arguments":{"name":"shell"}
                    }),
                    "same-host-chat",
                ),
            )
            .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let lease_ref = runner.leases.get(lease).unwrap();
        let history = repository_history(&runner, &lease_ref).unwrap();
        let first_event = history.latest_log_item_id(turn).unwrap().unwrap();
        drop(history);
        drop(lease_ref);

        let second = crate::activity::REQUEST_ID
            .scope(
                rmcp::model::RequestId::String("same-host-request".into()),
                dispatch_fixture_with_host_session(
                    &runner,
                    INVOKE,
                    json!({
                        "lease":lease,
                        "turn_id":turn,
                        "tool":"discover_tools",
                        "arguments":{"query":"shell"},
                        "handoff_delta":{},
                        "next_action":"Continue same-host request regression.",
                        "review_of":first_event.clone(),
                        "review":{
                            "finding":"First result inspected.",
                            "decision":"Run a distinct invoke under the same host request.",
                            "milestone":"",
                            "verification":"The first linked event is persisted.",
                            "blocker":"",
                            "continuation":"Verify a new review anchor is created.",
                            "handoff_update":"unchanged",
                            "runner_memory":"none",
                            "turn_finalization":"continue"
                        }
                    }),
                    "same-host-chat",
                ),
            )
            .await;
        assert_ne!(second.get("isError"), Some(&Value::Bool(true)), "{second}");
        let lease_ref = runner.leases.get(lease).unwrap();
        let history = repository_history(&runner, &lease_ref).unwrap();
        let second_event = history.latest_log_item_id(turn).unwrap().unwrap();
        assert_ne!(second_event, first_event);
        let (logs, _) = history.log_page(turn, None, 50, None, None, None).unwrap();
        assert_eq!(logs.iter().filter(|item| item.tool.is_some()).count(), 2);
        drop(history);
        drop(lease_ref);
        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":lease}),
            "same-host-chat",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn finalization_keeps_lease_but_blocks_work_until_next_turn() {
        let (root, _, runner) = runner_fixture();
        let first = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","user_prompt":"first exact request","interaction_id":"11111111-1111-4111-8111-111111111111"}), "finalize-chat").await;
        let first = structured_content(&first);
        let lease = first["lease"].as_str().unwrap();
        let turn = first["turn_id"].as_str().unwrap();
        let finalized = dispatch_fixture_with_host_session(&runner, "finalize_turn",
            json!({"lease":lease,"turn_id":turn,"outcome":"completed","final_summary":"Verified first request."}), "finalize-chat").await;
        assert_ne!(
            finalized.get("isError"),
            Some(&Value::Bool(true)),
            "{finalized}"
        );
        assert!(runner.leases.get(lease).is_some());
        let rejected = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({"lease":lease,"turn_id":turn,"tool":"discover_tools","arguments":{}}),
            "finalize-chat",
        )
        .await;
        assert_eq!(rejected["structuredContent"]["code"], "NoActiveTurn");
        let second = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","user_prompt":"second exact request","interaction_id":"22222222-2222-4222-8222-222222222222"}), "finalize-chat").await;
        let second = structured_content(&second);
        assert_eq!(second["lease"], lease);
        assert_eq!(
            second["conversation"]["conversation_id"],
            first["conversation"]["conversation_id"]
        );
        assert_ne!(second["turn_id"], turn);
        let cached = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","user_prompt":"second exact request","interaction_id":"22222222-2222-4222-8222-222222222222",
                "known_handoff_sha256":second["handoff_sha256"]}), "finalize-chat").await;
        assert_ne!(cached.get("isError"), Some(&Value::Bool(true)), "{cached}");
        assert!(
            structured_content(&cached)
                .get("handoff")
                .is_none_or(Value::is_null)
        );
        assert_eq!(
            structured_content(&cached)["handoff_sha256"],
            second["handoff_sha256"]
        );
        let retry = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY,
            json!({"repository":"Fixture","user_prompt":"first exact request","interaction_id":"11111111-1111-4111-8111-111111111111"}), "finalize-chat").await;
        assert_ne!(retry.get("isError"), Some(&Value::Bool(true)), "{retry}");
        assert_eq!(structured_content(&retry)["turn_id"], turn);
        assert_eq!(
            runner
                .leases
                .get(lease)
                .unwrap()
                .activity
                .current_turn_id()
                .as_deref(),
            second["turn_id"].as_str()
        );
        let continued = dispatch_fixture_with_host_session(&runner, INVOKE,
            json!({"lease":lease,"turn_id":second["turn_id"],"tool":"discover_tools","arguments":{"name":"shell"}}), "finalize-chat").await;
        assert_ne!(
            continued.get("isError"),
            Some(&Value::Bool(true)),
            "{continued}"
        );
        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":lease}),
            "finalize-chat",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);
        assert!(runner.leases.get(lease).is_none());
        std::fs::remove_dir_all(root).unwrap();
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
                "interaction_id":"22222222-2222-4222-8222-222222222222",
                "repository":"Fixture",
                "runner":"fixture",
                "user_prompt":"second fixture prompt",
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
                "interaction_id":"22222222-2222-4222-8222-222222222222",
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "user_prompt":"second fixture prompt",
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
            "Exercise native lifecycle regression fixtures."
        );
        assert_eq!(
            handoff["current_state"],
            "The fixture reached the requested operation."
        );
        assert!(handoff.get("kind").is_none());
        assert!(handoff.get("text").is_none());

        let (turns, next) = history.turn_page(&session, None, 20).unwrap();
        assert!(next.is_none());
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[0].title.as_deref(), Some("Second turn"));
        assert_eq!(turns[1].title.as_deref(), Some("First turn"));
        assert_eq!(turns[0].conversation_id, session);
        assert_eq!(turns[1].conversation_id, session);
        assert_ne!(turns[0].turn_id, turns[1].turn_id);
        assert!(
            turns
                .iter()
                .all(|turn| !history.log_items(&turn.turn_id).unwrap().is_empty()),
            "each invoked Turn must contain its real tool log item"
        );

        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":lease_token,"work_session":session,"outcome":"completed"}),
            "chat-a",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);
        let finalized = history
            .turn(&session, &turns[0].turn_id)
            .unwrap()
            .expect("closed Turn remains in repository history");
        assert_eq!(finalized.status, "completed");
        assert!(finalized.completed_at.is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn identityless_reopen_reuses_only_matching_active_turn() {
        let (root, _, runner) = runner_fixture();
        let first = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "user_prompt":"same identityless prompt",
                "work_title":"Identityless first",
                "interaction_id":"11111111-1111-4111-8111-111111111111"
            }),
            "chat-identityless",
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let first = structured_content(&first);
        let first_lease = first["lease"].as_str().unwrap().to_owned();
        let first_session = first["work_session"].as_str().unwrap().to_owned();
        let first_turn = first["turn_id"].as_str().unwrap().to_owned();

        let retry = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "user_prompt":"same identityless prompt",
                "work_title":"Identityless retry",
                "interaction_id":"22222222-2222-4222-8222-222222222222"
            }),
            "chat-identityless",
        )
        .await;
        assert_ne!(retry.get("isError"), Some(&Value::Bool(true)), "{retry}");
        let retry = structured_content(&retry);
        assert_eq!(retry["lease"], first_lease);
        assert_eq!(retry["turn_id"], first_turn);
        let history = repository_history(&runner, &runner.leases.get(&first_lease).unwrap()).unwrap();
        let (turns, _) = history.turn_page(&first_session, None, 20).unwrap();
        assert_eq!(turns.len(), 1, "identity-less retry must not create a Turn");
        assert_eq!(turns[0].status, "active");

        let closed = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":first_lease,"work_session":first_session,"outcome":"completed"}),
            "chat-identityless",
        )
        .await;
        assert_eq!(structured_content(&closed)["closed"], true);

        let reopened = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "user_prompt":"same identityless prompt",
                "work_title":"Identityless after completion"
            }),
            "chat-identityless",
        )
        .await;
        assert_ne!(reopened.get("isError"), Some(&Value::Bool(true)), "{reopened}");
        let reopened = structured_content(&reopened);
        assert_ne!(reopened["turn_id"].as_str().unwrap(), first_turn);
        let new_lease = reopened["lease"].as_str().unwrap().to_owned();
        let cleanup = dispatch_fixture_with_host_session(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":new_lease,"work_session":reopened["work_session"].as_str().unwrap()}),
            "chat-identityless",
        )
        .await;
        assert_eq!(structured_content(&cleanup)["closed"], true);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn invoke_registers_next_user_prompt_without_reopening_repository() {
        let (root, _, runner) = runner_fixture();
        let opened = dispatch_fixture_with_host_session(
            &runner,
            OPEN_REPOSITORY,
            json!({
                "repository":"Fixture",
                "runner":"fixture",
                "work_title":"Prompt ingress"
            }),
            "chat-prompt-ingress",
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)), "{opened}");
        let opened = structured_content(&opened);
        let lease_token = opened["lease"].as_str().unwrap().to_owned();
        let session = opened["work_session"].as_str().unwrap().to_owned();

        let first = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "arguments":{"command":"Write-Output first","timeout_secs":5}
            }),
            "chat-prompt-ingress",
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");

        let same = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "arguments":{"command":"Write-Output same","timeout_secs":5}
            }),
            "chat-prompt-ingress",
        )
        .await;
        assert_ne!(same.get("isError"), Some(&Value::Bool(true)), "{same}");

        let lease = runner.leases.get(&lease_token).unwrap();
        let history = repository_history(&runner, &lease).unwrap();
        let (before, _) = history.turn_page(&session, None, 20).unwrap();
        assert_eq!(
            before.len(),
            1,
            "tool continuations must reuse one interaction Turn"
        );

        let next = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "interaction_id":"33333333-3333-4333-8333-333333333333",
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "user_prompt":"next user prompt without reopen",
                "arguments":{"command":"Write-Output next","timeout_secs":5},
                "handoff_delta":{},
                "next_action":"Start work for the next user interaction."
            }),
            "chat-prompt-ingress",
        )
        .await;
        assert_eq!(next["structuredContent"]["code"], "NoActiveTurn");
        let reopened = dispatch_fixture_with_host_session(&runner, OPEN_REPOSITORY, json!({"repository":"Fixture","runner":"fixture","interaction_id":"33333333-3333-4333-8333-333333333333","user_prompt":"next user prompt without reopen"}), "chat-prompt-ingress").await;
        assert_ne!(
            reopened.get("isError"),
            Some(&Value::Bool(true)),
            "{reopened}"
        );
        assert_eq!(structured_content(&reopened)["lease"], lease_token);

        let (after, _) = history.turn_page(&session, None, 20).unwrap();
        assert_eq!(after.len(), 2, "new interaction must create one new Turn");
        assert_eq!(
            after[0].prompt_bytes.as_deref(),
            Some(b"next user prompt without reopen".as_slice())
        );
        assert_eq!(after[0].status, "active");
        assert_eq!(after[1].status, "superseded_unfinalized");

        let conflict = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "interaction_id":"33333333-3333-4333-8333-333333333333",
                "lease":lease_token,
                "work_session":session,
                "tool":"shell",
                "user_prompt":"conflicting prompt bytes",
                "arguments":{"command":"Write-Output conflict","timeout_secs":5}
            }),
            "chat-prompt-ingress",
        )
        .await;
        assert_eq!(conflict.get("isError"), Some(&Value::Bool(true)));

        lease.runtime.close().await;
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
        let foreground = runner.leases.enter_repository_work(&lease).unwrap();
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
        assert_eq!(
            reopened_session, session,
            "Runner reload must preserve the durable Conversation"
        );
        assert_ne!(
            reopened["lease"], lease_token,
            "Execution ownership is fresh after restart"
        );
        assert!(reopened["turn_id"].as_str().is_some());
        let bootstrap_turns = reopened["history"]["turns"].as_array().unwrap();
        assert_eq!(bootstrap_turns.len(), 2);
        assert_eq!(bootstrap_turns[0]["conversation_id"], reopened_session);
        assert_eq!(bootstrap_turns[0]["title"], "After restart");
        let persisted = repository_history(
            &restarted,
            &restarted
                .leases
                .get(reopened["lease"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        let (previous_turns, _) = persisted.turn_page(&session, None, 10).unwrap();
        assert_eq!(
            previous_turns.len(),
            2,
            "previous Conversation survives restart"
        );
        assert_eq!(previous_turns[1].title.as_deref(), Some("Before restart"));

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
        assert_eq!(turns[0]["conversation_id"], reopened_session);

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
        assert!(first["turn_id"].as_str().is_some());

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
        assert_eq!(
            second_session, first_session,
            "Lease close must not rotate Conversation identity"
        );
        assert_ne!(second_lease, first_lease);
        assert!(second["turn_id"].as_str().is_some());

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
        assert!(follow_up["turn_id"].as_str().is_some());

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
        assert_eq!(page_one["turns"][0]["conversation_id"], second_session);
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
        assert_eq!(page_two["turns"][0]["conversation_id"], second_session);
        assert_eq!(page_two["has_more"], true);
        let prior =
            repository_history(&runner, &runner.leases.get(&second_lease).unwrap()).unwrap();
        let (prior_turns, _) = prior.turn_page(&first_session, None, 10).unwrap();
        assert_eq!(prior_turns.len(), 3);
        assert_eq!(prior_turns[2].turn_id, first_turn);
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
        let second_turn = second["turn_id"].as_str().unwrap().to_owned();

        assert_ne!(first_lease, second_lease);
        assert_ne!(first_session, second_session);
        assert!(first["turn_id"].as_str().is_some());
        assert!(second["turn_id"].as_str().is_some());
        assert_eq!(runner.leases.leases_by_repository(&repository).len(), 2);

        let history =
            repository_history(&runner, &runner.leases.get(&first_lease).unwrap()).unwrap();
        let (first_turns, _) = history.turn_page(&first_session, None, 20).unwrap();
        let (second_turns, _) = history.turn_page(&second_session, None, 20).unwrap();
        assert_eq!(first_turns.len(), 1);
        assert_eq!(second_turns.len(), 1);
        assert_eq!(first_turns[0].status, "superseded_unfinalized");
        assert_eq!(second_turns[0].status, "active");

        let read_only = dispatch_fixture_with_host_session(
            &runner,
            INVOKE,
            json!({
                "lease":second_lease,
                "work_session":second_session,
                "tool":"discover_tools",
                "arguments":{"name":"shell"}
            }),
            "chat-other",
        )
        .await;
        assert_ne!(
            read_only.get("isError"),
            Some(&Value::Bool(true)),
            "{read_only}"
        );

        let first_live = runner.leases.get(&first_lease).unwrap();
        let active = runner
            .leases
            .enter_repository_work(&first_live)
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
        let (busy_turns, _) = history.turn_page(&second_session, None, 20).unwrap();
        assert_eq!(busy_turns.len(), 1, "Busy must not create another Turn");
        assert_eq!(busy_turns[0].turn_id, second_turn);
        assert_eq!(busy_turns[0].status, "active");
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

        let (second_turns, _) = history.turn_page(&second_session, None, 20).unwrap();
        assert_eq!(second_turns.len(), 1);
        assert_eq!(second_turns[0].turn_id, second_turn);
        assert_eq!(second_turns[0].status, "active");
        assert_eq!(second_turns[0].conversation_id, second_session);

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
        assert_eq!(structured_content(&stale)["code"], "NoActiveTurn");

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
    async fn durable_existing_job_control_survives_reopen_and_is_repository_scoped() {
        let (root, _repository, initial_runner) = runner_fixture();
        drop(initial_runner);

        let other_repository = root.join("repository-other");
        std::fs::create_dir_all(&other_repository).unwrap();
        let other_repository = std::fs::canonicalize(other_repository).unwrap();
        assert!(
            std::process::Command::new("git")
                .args(["init", "--quiet", "--initial-branch=main"])
                .current_dir(&other_repository)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            std::process::Command::new("git")
                .args([
                    "-c",
                    "user.name=Developer Fixture",
                    "-c",
                    "user.email=fixture@localhost",
                    "commit",
                    "--quiet",
                    "--allow-empty",
                    "-m",
                    "Fixture other",
                ])
                .current_dir(&other_repository)
                .status()
                .unwrap()
                .success()
        );
        let runtime_path = root.join("runtime.json");
        let mut runtime: Value =
            serde_json::from_slice(&std::fs::read(&runtime_path).unwrap()).unwrap();
        runtime["projects"]["FixtureOther"] = json!({"repository":other_repository});
        std::fs::write(&runtime_path, serde_json::to_vec(&runtime).unwrap()).unwrap();
        let runner = Runner::load(root.clone()).unwrap();

        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Durable A"}),
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)), "{opened}");
        let lease = structured_content(&opened)["lease"]
            .as_str()
            .unwrap()
            .to_owned();

        let run_job = |key: &str| {
            json!({
                "lease":lease,
                "tool":"manage_execution",
                "arguments":{
                    "action":"run",
                    "command":"powershell.exe -NoLogo -NoProfile -NonInteractive -Command \"Start-Sleep -Seconds 120\"",
                    "idempotency_key":key
                }
            })
        };
        let first = dispatch_fixture(&runner, INVOKE, run_job("durable-a")).await;
        let second = dispatch_fixture(&runner, INVOKE, run_job("durable-b")).await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        assert_ne!(second.get("isError"), Some(&Value::Bool(true)), "{second}");
        let first_ref = structured_content(&first)["operation_ref"]
            .as_str()
            .unwrap()
            .to_owned();
        let second_ref = structured_content(&second)["operation_ref"]
            .as_str()
            .unwrap()
            .to_owned();

        let released = dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":lease})).await;
        assert_eq!(structured_content(&released)["closed"], true);

        let reopened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Durable B"}),
        )
        .await;
        assert_ne!(
            reopened.get("isError"),
            Some(&Value::Bool(true)),
            "{reopened}"
        );
        let new_lease = structured_content(&reopened)["lease"]
            .as_str()
            .unwrap()
            .to_owned();

        let stopped = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"manage_execution",
                "arguments":{"action":"stop","operation_ref":first_ref}
            }),
        )
        .await;
        assert_ne!(
            stopped.get("isError"),
            Some(&Value::Bool(true)),
            "{stopped}"
        );
        let terminal = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"manage_execution",
                "arguments":{"action":"wait_terminal","operation_ref":first_ref}
            }),
        )
        .await;
        assert_ne!(
            terminal.get("isError"),
            Some(&Value::Bool(true)),
            "{terminal}"
        );
        assert_eq!(structured_content(&terminal)["state"], "complete");

        let second_running = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"manage_execution",
                "arguments":{"action":"wait","operation_ref":second_ref,"timeout_secs":1}
            }),
        )
        .await;
        assert_ne!(
            second_running.get("isError"),
            Some(&Value::Bool(true)),
            "{second_running}"
        );
        assert_eq!(structured_content(&second_running)["state"], "running");

        let other = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"FixtureOther","runner":"fixture","work_title":"Other workspace"}),
        )
        .await;
        assert_ne!(other.get("isError"), Some(&Value::Bool(true)), "{other}");
        let other_lease = structured_content(&other)["lease"]
            .as_str()
            .unwrap()
            .to_owned();
        let foreign_stop = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":other_lease,
                "tool":"manage_execution",
                "arguments":{"action":"stop","operation_ref":second_ref}
            }),
        )
        .await;
        assert_eq!(foreign_stop.get("isError"), Some(&Value::Bool(true)));
        assert_eq!(structured_content(&foreign_stop)["code"], "InvalidConfig");

        let stop_second = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"manage_execution",
                "arguments":{"action":"stop","operation_ref":second_ref}
            }),
        )
        .await;
        assert_ne!(
            stop_second.get("isError"),
            Some(&Value::Bool(true)),
            "{stop_second}"
        );
        let terminal_second = dispatch_fixture(
            &runner,
            INVOKE,
            json!({
                "lease":new_lease,
                "tool":"manage_execution",
                "arguments":{"action":"wait_terminal","operation_ref":second_ref}
            }),
        )
        .await;
        assert_ne!(
            terminal_second.get("isError"),
            Some(&Value::Bool(true)),
            "{terminal_second}"
        );

        let cleanup_other =
            dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":other_lease})).await;
        assert_eq!(structured_content(&cleanup_other)["closed"], true);
        let cleanup_new =
            dispatch_fixture(&runner, CLOSE_REPOSITORY, json!({"lease":new_lease})).await;
        assert_eq!(structured_content(&cleanup_new)["closed"], true);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn explicit_artifact_registration_links_exact_turn_once_and_never_guesses_context() {
        let (root, repository, runner) = runner_fixture();
        let document = repository.join("report.md");
        std::fs::write(&document, "# report\nexact bytes\n").unwrap();
        let outside = root.join("outside.md");
        std::fs::write(&outside, "outside").unwrap();

        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Artifact turn"}),
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)), "{opened}");
        let opened = structured_content(&opened);
        let lease = opened["lease"].as_str().unwrap().to_owned();
        let session = opened["session_id"].as_str().unwrap().to_owned();
        let turn = opened["turn_id"].as_str().unwrap().to_owned();
        let live_lease = runner.leases.get(&lease).unwrap();
        let history = repository_history(&runner, &live_lease).unwrap();
        let handoff = json!({
            "goal":"keep bounded handoff",
            "current_state":"artifact test",
            "completed":[],
            "verification":[],
            "changed_areas":[],
            "relevant_artifacts":["only-continuation-item"],
            "blockers":[],
            "next_actions":[]
        });
        history
            .replace_handoff(&handoff, crate::activity::now())
            .unwrap();

        let register = |id: &str, path: &std::path::Path, context: Option<Value>| {
            let mut value = json!({
                "runner":"fixture",
                "action":"register",
                "id":id,
                "path":path,
                "package_type":"document"
            });
            if let Some(context) = context {
                let object = value.as_object_mut().unwrap();
                for (key, value) in context.as_object().unwrap() {
                    object.insert(key.clone(), value.clone());
                }
            }
            value
        };
        let exact_context = json!({"lease":lease,"work_session":session,"turn_id":turn});

        let first = dispatch_fixture(
            &runner,
            MANAGE_ARTIFACTS,
            register("report-doc", &document, Some(exact_context.clone())),
        )
        .await;
        assert_ne!(first.get("isError"), Some(&Value::Bool(true)), "{first}");
        let first = structured_content(&first);
        assert_eq!(first["turn_linkage"]["linked"], true);
        assert_eq!(first["turn_linkage"]["created"], true);

        let retry = dispatch_fixture(
            &runner,
            MANAGE_ARTIFACTS,
            register("report-doc", &document, Some(exact_context.clone())),
        )
        .await;
        assert_ne!(retry.get("isError"), Some(&Value::Bool(true)), "{retry}");
        assert_eq!(structured_content(&retry)["turn_linkage"]["linked"], true);
        assert_eq!(structured_content(&retry)["turn_linkage"]["created"], false);

        let artifacts = history.artifacts_for_turn(&turn).unwrap();
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].artifact_id, "report-doc");
        assert_eq!(artifacts[0].uri, "report.md");
        let metadata = artifacts[0].metadata.as_ref().unwrap();
        assert_eq!(metadata["repository_relative_path"], "report.md");
        assert_eq!(metadata["inventory_artifact_id"], "report-doc");
        assert!(
            !serde_json::to_string(metadata)
                .unwrap()
                .contains(&repository.to_string_lossy().to_string())
        );

        let chronology = history
            .log_items(&turn)
            .unwrap()
            .into_iter()
            .filter(|item| item.kind == "artifact_registered")
            .collect::<Vec<_>>();
        assert_eq!(chronology.len(), 1);
        assert_eq!(chronology[0].summary, "Artifact registered: report.md");

        let machine_only = dispatch_fixture(
            &runner,
            MANAGE_ARTIFACTS,
            register("machine-only", &document, None),
        )
        .await;
        assert_ne!(
            machine_only.get("isError"),
            Some(&Value::Bool(true)),
            "{machine_only}"
        );
        assert_eq!(
            structured_content(&machine_only)["turn_linkage"]["requested"],
            false
        );
        assert_eq!(history.artifacts_for_turn(&turn).unwrap().len(), 1);

        let wrong_turn = dispatch_fixture(
            &runner,
            MANAGE_ARTIFACTS,
            register(
                "wrong-turn",
                &document,
                Some(json!({
                    "lease":lease,
                    "work_session":session,
                    "turn_id":"00000000-0000-4000-8000-000000000001"
                })),
            ),
        )
        .await;
        assert_ne!(
            wrong_turn.get("isError"),
            Some(&Value::Bool(true)),
            "{wrong_turn}"
        );
        assert_eq!(
            structured_content(&wrong_turn)["turn_linkage"]["linked"],
            false
        );
        assert_eq!(history.artifacts_for_turn(&turn).unwrap().len(), 1);

        let outside_registration = dispatch_fixture(
            &runner,
            MANAGE_ARTIFACTS,
            register("outside-doc", &outside, Some(exact_context)),
        )
        .await;
        assert_ne!(
            outside_registration.get("isError"),
            Some(&Value::Bool(true)),
            "{outside_registration}"
        );
        assert_eq!(
            structured_content(&outside_registration)["turn_linkage"]["linked"],
            false
        );
        assert_eq!(history.artifacts_for_turn(&turn).unwrap().len(), 1);
        assert_eq!(history.handoff().unwrap(), Some(handoff));

        let released = dispatch_fixture(
            &runner,
            CLOSE_REPOSITORY,
            json!({"lease":lease,"work_session":session}),
        )
        .await;
        assert_eq!(structured_content(&released)["closed"], true);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn successful_close_publishes_only_turn_owned_documents_and_preserves_unrelated_dirty_work()
     {
        let (root, repository, runner) = runner_fixture();
        let git = crate::platform::git_program(None);
        for args in [
            vec!["config", "user.name", "Developer Fixture"],
            vec!["config", "user.email", "fixture@localhost"],
        ] {
            assert!(
                std::process::Command::new(&git)
                    .args(args)
                    .current_dir(&repository)
                    .status()
                    .unwrap()
                    .success()
            );
        }

        let remote = root.join("remote.git");
        assert!(
            std::process::Command::new(&git)
                .args(["init", "--bare", "--quiet"])
                .arg(&remote)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            std::process::Command::new(&git)
                .args(["remote", "add", "origin"])
                .arg(&remote)
                .current_dir(&repository)
                .status()
                .unwrap()
                .success()
        );
        std::fs::write(repository.join("B.md"), "B baseline\n").unwrap();
        for args in [
            vec!["add", "--", "B.md"],
            vec!["commit", "--quiet", "-m", "baseline B"],
            vec!["push", "--quiet", "-u", "origin", "main"],
        ] {
            assert!(
                std::process::Command::new(&git)
                    .args(args)
                    .current_dir(&repository)
                    .status()
                    .unwrap()
                    .success()
            );
        }

        std::fs::write(repository.join("A.md"), "A turn document\n").unwrap();
        std::fs::write(repository.join("B.md"), "B updated by turn\n").unwrap();
        std::fs::write(repository.join("C.md"), "C unrelated dirty\n").unwrap();

        let opened = dispatch_fixture(
            &runner,
            OPEN_REPOSITORY,
            json!({"repository":"Fixture","runner":"fixture","work_title":"Publish documents"}),
        )
        .await;
        assert_ne!(opened.get("isError"), Some(&Value::Bool(true)), "{opened}");
        let opened = structured_content(&opened);
        let lease = opened["lease"].as_str().unwrap().to_owned();
        let session = opened["session_id"].as_str().unwrap().to_owned();
        let turn = opened["turn_id"].as_str().unwrap().to_owned();

        for (id, file) in [("doc-a", "A.md"), ("doc-b", "B.md")] {
            let registered = dispatch_fixture(
                &runner,
                MANAGE_ARTIFACTS,
                json!({
                    "runner":"fixture",
                    "action":"register",
                    "id":id,
                    "path":repository.join(file),
                    "package_type":"document",
                    "lease":lease,
                    "work_session":session,
                    "turn_id":turn
                }),
            )
            .await;
            assert_ne!(
                registered.get("isError"),
                Some(&Value::Bool(true)),
                "{registered}"
            );
            assert_eq!(
                structured_content(&registered)["turn_linkage"]["linked"],
                true
            );
        }

        let closed = dispatch_fixture(
            &runner,
            CLOSE_REPOSITORY,
            json!({
                "lease":lease,
                "work_session":session,
                "outcome":"completed",
                "final_summary":"Published A and B only."
            }),
        )
        .await;
        assert_ne!(closed.get("isError"), Some(&Value::Bool(true)), "{closed}");
        assert_eq!(structured_content(&closed)["closed"], true);

        let head = std::process::Command::new(&git)
            .args(["rev-parse", "HEAD"])
            .current_dir(&repository)
            .output()
            .unwrap();
        assert!(head.status.success());
        for file in ["A.md", "B.md"] {
            assert!(
                std::process::Command::new(&git)
                    .args(["cat-file", "-e", &format!("HEAD:{file}")])
                    .current_dir(&repository)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        assert!(
            !std::process::Command::new(&git)
                .args(["cat-file", "-e", "HEAD:C.md"])
                .current_dir(&repository)
                .status()
                .unwrap()
                .success()
        );
        assert!(
            std::process::Command::new(&git)
                .args(["merge-base", "--is-ancestor", "HEAD", "@{u}"])
                .current_dir(&repository)
                .status()
                .unwrap()
                .success()
        );
        let status = std::process::Command::new(&git)
            .args(["status", "--porcelain"])
            .current_dir(&repository)
            .output()
            .unwrap();
        assert!(status.status.success());
        let status = String::from_utf8(status.stdout).unwrap();
        assert!(
            status.lines().any(|line| line.ends_with("C.md")),
            "{status}"
        );
        assert!(!status.contains("A.md"), "{status}");
        assert!(!status.contains("B.md"), "{status}");

        drop(runner);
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
            .enter_repository_work(&first_live)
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
        let turns = bootstrap["history"]["turns"]
            .as_array()
            .expect("open must return TurnBundles");
        assert_eq!(turns.len(), 1, "open must create exactly one current Turn");
        assert!(
            turns[0]["log_items"].as_array().is_some_and(Vec::is_empty),
            "terminal execution history must not be replayed into the new Turn"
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
            .enter_repository_work(&live_lease)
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
        let (repository, lease, mut running) = execution_wait_fixture().await;
        let job_id = running.job_id().to_string();
        crate::host_job::request_stop(&repository, &repository, &job_id)
            .unwrap()
            .expect("running job should exist");
        running.reap_after_stop().unwrap();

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
        let (repository, lease, mut running) = execution_wait_fixture().await;
        let job_id = running.job_id().to_string();
        crate::host_job::request_stop(&repository, &repository, &job_id)
            .unwrap()
            .expect("fixture job should exist");
        running.reap_after_stop().unwrap();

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
