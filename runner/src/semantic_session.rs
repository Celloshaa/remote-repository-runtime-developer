//! Model-facing work sessions over the existing repository runtime and Activity authority.
use std::sync::Arc;

use anyhow::{Context, Result};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::{Outcome, input, structured, tool_error};
use crate::activity::{ACTIVE_SESSION, Session};
use crate::contract::{
    CallSessionToolInput, EndSessionInput, FindCapabilitiesInput, ManageOperationInput,
    ManageOperationInputAction, ReadContinuityInput, ReadContinuityOutput,
    SetExecutionEnvironmentInput, StartSessionInput, StartSessionOutput, ToolErrorContentCode,
};
use crate::lease::Lease;
use crate::mcp::ToolCall;
use crate::server::Runner;

fn mismatch() -> Outcome {
    tool_error(
        ToolErrorContentCode::SessionMismatch,
        "session_ref is stale, unknown or belongs to another project/Runner; start a session for the intended project",
    )
}

fn resolve(
    runner: &Runner,
    reference: &str,
) -> std::result::Result<(Arc<Lease>, Arc<Session>), Outcome> {
    let (token, id) = reference.rsplit_once(':').ok_or_else(mismatch)?;
    let lease = runner.leases.get(token).ok_or_else(mismatch)?;
    let session = lease
        .sessions
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(id)
        .cloned()
        .ok_or_else(mismatch)?;
    Ok((lease, session))
}

fn reference(lease: &Lease, session: &Session) -> String {
    format!("{}:{}", lease.token(), session.id)
}

fn capability_directory(lease: &Lease) -> Value {
    let summary = lease.runtime.capability_summary();
    json!({
        "catalog_revision": summary["catalog_revision"],
        "native_tools": summary["native_tools"],
        "mcp_tools": summary["mcp_tools"],
        "skills": summary["skills"],
        "discovery_tool": "find_capabilities",
        "invoke_tool": "call_session_tool",
        "operation_tool": "manage_operation",
        "resume_tool": "read_continuity",
        "cards": summary["cards"],
    })
}

fn running_jobs(lease: &Lease) -> Result<Vec<Value>> {
    Ok(crate::host_job::statuses(lease.runtime.config_dir(), &lease.canonical_repository)?
        .into_iter()
        .filter_map(|status| match status {
            crate::host_job::Status::Running { job } => Some(json!({
                "operation_ref": format!("job:{}", job.job_id),
                "job_id": job.job_id,
                "status": "running",
                "started_at": job.started_at,
                "result_available": false,
                "output_via": "manage_operation output",
            })),
            _ => None,
        })
        .collect())
}

fn terminal_completion_debts(lease: &Lease) -> Result<Vec<Value>> {
    Ok(crate::host_job::pending_terminal_jobs(
        lease.runtime.config_dir(),
        &lease.canonical_repository,
    )?
    .into_iter()
    .map(|job| {
        json!({
            "operation_ref": format!("job:{}", job.job_id),
            "job_id": job.job_id,
            "status": job.state,
            "classification": crate::native::managed_execution_classification(&job.state),
            "started_at": job.started_at,
            "completed_at": job.completed_at,
            "exit_code": job.exit_code,
            "result_available": true,
            "result_via": "manage_operation status",
            "output_via": "manage_operation output",
            "acknowledgement": "pending"
        })
    })
    .collect())
}

fn compact_continuity(runner: &Runner, lease: &Lease) -> Result<Value> {
    let plan = match crate::plan::continuity(&runner.config_dir, &lease.project_name) {
        Ok(value) => value,
        Err(_) => {
            let plan_revision = crate::activity::revision(&json!({
                "project": lease.project_name,
                "shrimp": "unavailable",
            }))?;
            json!({
                "plan_revision": plan_revision,
                "objective": format!("Continue work on project {} from repository/runtime authorities.", lease.project_name),
                "current_task": Value::Null,
                "completed_tasks": [],
                "constraints": [],
                "decisions": [],
                "do_not_repeat": [],
                "unresolved_items": [
                    "Shrimp task continuity is unavailable on this Runner; do not infer task completion from Activity."
                ],
                "ready_tasks": [],
                "next_action": "Use find_capabilities to inspect available project capabilities; resume authoritative task work when Shrimp is available."
            })
        }
    };
    let plan_revision = plan["plan_revision"]
        .as_str()
        .context("Shrimp continuity has no plan revision")?;
    let material = crate::activity::continuity_material(&runner.config_dir, lease, plan_revision)?;
    let jobs = running_jobs(lease)?;
    let terminal_completions = terminal_completion_debts(lease)?;
    let capabilities = capability_directory(lease);

    let completed_tasks = plan["completed_tasks"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut completed_milestones = completed_tasks
        .iter()
        .filter_map(|task| task["name"].as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    for checkpoint in &material.checkpoint_preview {
        let Some(text) = checkpoint["text"].as_str() else {
            continue;
        };
        // The cursor starts immediately after this exact checkpoint prefix, so every
        // skipped checkpoint must be represented here even when its prose resembles a task name.
        completed_milestones.push(format!("Activity checkpoint: {text}"));
    }

    let mut do_not_repeat = plan["do_not_repeat"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect::<Vec<_>>();

    let mut unresolved_items = plan["unresolved_items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    for completion in &terminal_completions {
        if let Some(operation_ref) = completion["operation_ref"].as_str() {
            do_not_repeat.push(format!(
                "Do not restart {operation_ref}; its durable terminal result already exists."
            ));
            unresolved_items.push(Value::String(format!(
                "Managed execution {operation_ref} reached terminal state {}; inspect its existing result before continuing.",
                completion["status"].as_str().unwrap_or("unknown")
            )));
        }
    }
    for job in &jobs {
        if let Some(operation_ref) = job["operation_ref"].as_str() {
            do_not_repeat.push(format!(
                "Do not restart {operation_ref}; inspect the existing operation with manage_operation."
            ));
        }
    }
    for operation in &material.operations {
        if operation["status"] == "running"
            && let Some(operation_ref) = operation["operation_ref"].as_str()
        {
            do_not_repeat.push(format!(
                "Do not restart {operation_ref}; inspect the existing deferred operation with manage_operation."
            ));
        }
    }

    let mut artifact_refs = jobs
        .iter()
        .filter_map(|job| {
            Some(json!({
                "kind": "host_job",
                "operation_ref": job["operation_ref"].as_str()?,
                "result_available": false,
                "output_via": "manage_operation output",
            }))
        })
        .collect::<Vec<_>>();

    artifact_refs.extend(terminal_completions.iter().filter_map(|completion| {
        Some(json!({
            "kind": "host_job_terminal",
            "operation_ref": completion["operation_ref"].as_str()?,
            "result_available": true,
            "result_via": "manage_operation status",
            "output_via": "manage_operation output"
        }))
    }));
    artifact_refs.extend(material.operations.iter().filter_map(|operation| {
        (operation["result_available"].as_bool() == Some(true)).then(|| {
            json!({
                "kind": "activity_operation_result",
                "operation_ref": operation["operation_ref"],
                "result_available": true,
                "output_via": "manage_operation output",
            })
        })
    }));

    let source = json!({
        "plan_revision": plan_revision,
        "history_revision": material.history_revision.clone(),
        "capability_directory": capabilities,
        "current_task": plan["current_task"],
        "objective": plan["objective"],
        "constraints": plan["constraints"],
        "decisions": plan["decisions"],
        "do_not_repeat": do_not_repeat,
        "unresolved_items": unresolved_items,
        "next_action": plan["next_action"],
        "running_jobs": jobs.clone(),
        "terminal_completions": terminal_completions.clone(),
        "operations": material.operations.clone(),
        "artifact_refs": artifact_refs.clone(),
        "checkpoint_state": material.checkpoint_state,
        "completed_milestones": completed_milestones,
    });
    let bootstrap_revision = crate::activity::revision(&source)?;

    let host_session_hash = crate::activity::transport::current_host_session_hash();
    let suppressed = crate::activity::should_suppress_bootstrap(
        &runner.config_dir,
        &lease.canonical_repository,
        host_session_hash.as_deref(),
    )?;

    if suppressed && terminal_completions.is_empty() {
        return Ok(json!({
            "suppressed": true,
            "bootstrap_revision": bootstrap_revision,
            "next_action": source["next_action"],
        }));
    }

    let mut continuity = json!({
        "suppressed": false,
        "bootstrap_revision": bootstrap_revision,
        "objective": source["objective"],
        "completed_milestones": source["completed_milestones"],
        "constraints": source["constraints"],
        "decisions": source["decisions"],
        "do_not_repeat": source["do_not_repeat"],
        "unresolved_items": source["unresolved_items"],
        "running_jobs": source["running_jobs"],
        "terminal_completions": source["terminal_completions"],
        "operations": source["operations"],
        "artifact_refs": source["artifact_refs"],
        "checkpoint_state": source["checkpoint_state"],
        "next_action": source["next_action"],
    });
    if source["current_task"].is_object() {
        continuity["current_task"] = source["current_task"].clone();
    }
    if let Some(cursor) = crate::activity::continuity_cursor(
        &runner.config_dir,
        &lease.canonical_repository,
        continuity["bootstrap_revision"]
            .as_str()
            .context("continuity bootstrap revision is missing")?,
        &material,
        material.checkpoint_preview.len(),
    )? {
        continuity["cursor"] = Value::String(cursor);
    }
    Ok(continuity)
}

fn output(lease: &Lease, session: &Session, continuity: Value, warning: Option<&str>) -> Value {
    let mut value = json!({
        "session_ref": reference(lease, session),
        "activity_session_id": session.id,
        "title": session.title.as_deref().unwrap_or(&lease.project_name),
        "project": lease.project_name,
        "repository": lease.canonical_repository.to_string_lossy(),
        "execution_environment": lease.runtime.execution_target(),
        "execution_label": lease.runtime.execution_target().display_name(),
        "instructions": format!("{}\n\n{}\nUse find_capabilities for exact tool/Skill schemas. Keep session_ref for subsequent work.",
            crate::engineering::bootstrap_instructions(&lease.project_instructions),
            lease.runtime.execution_instruction()),
        "capability_directory": capability_directory(lease),
        "continuity": continuity,
    });
    if let Some(warning) = warning {
        value["activity_warning"] = warning.into();
    }
    value
}

pub(super) async fn start(
    runner: &Runner,
    call: &ToolCall,
    slug: Option<&str>,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: StartSessionInput = match input(call) {
        Ok(input) => input,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    if let Some(reference) = &input.session_ref {
        let (lease, session) = match resolve(runner, reference) {
            Ok(value) => value,
            Err(error) => return Ok(error),
        };
        let project = match crate::core::resolve_repository(&runner.config_dir, &input.project) {
            Ok(project) => project,
            Err(failure) => return super::core_failure(failure),
        };
        if project.canonical_repository != lease.canonical_repository {
            return Ok(mismatch());
        }
        let continuity = match compact_continuity(runner, &lease) {
            Ok(value) => value,
            Err(error) => {
                return Ok(tool_error(
                    ToolErrorContentCode::InternalError,
                    &format!("cannot reconstruct continuity bootstrap: {error:#}"),
                ));
            }
        };
        return structured(output(&lease, &session, continuity, None));
    }
    let title = input.title.as_deref().unwrap_or(&input.project).trim();
    if title.is_empty() || title.chars().any(char::is_control) {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "session title must be non-empty human-readable text without control characters",
        ));
    }
    let opened = super::open_repository(
        runner,
        &ToolCall {
            name: "open_repository".into(),
            arguments: json!({"repository": input.project})
                .as_object()
                .unwrap()
                .clone(),
        },
        slug,
        cancellation,
    )
    .await?;
    let Outcome::Tool(value) = &opened else {
        return Ok(opened);
    };
    if value.get("isError").and_then(Value::as_bool) == Some(true) {
        return Ok(opened);
    }
    let token = value
        .get("structuredContent")
        .and_then(|v| v.get("lease"))
        .and_then(Value::as_str)
        .context("repository runtime did not return its internal identity")?;
    let Some(lease) = runner.leases.get(token) else {
        return Ok(mismatch());
    };
    let _permit = match lease.execution.enter_foreground() {
        Ok(permit) => permit,
        Err(conflict) => return Ok(super::execution_conflict(conflict, "start_session")),
    };
    // Compute before recording the new session so same-host suppression only reflects
    // continuity already delivered to this host conversation.
    let continuity = match compact_continuity(runner, &lease) {
        Ok(value) => value,
        Err(error) => {
            return Ok(tool_error(
                ToolErrorContentCode::InternalError,
                &format!("cannot reconstruct continuity bootstrap: {error:#}"),
            ));
        }
    };
    let session = Arc::new(Session::titled(title.to_owned()));
    let recorded = !runner.activity_enabled()
        || crate::activity::begin_session(&runner.config_dir, &lease, &session).is_ok();
    crate::activity::transport::bind(
        &runner.config_dir,
        &lease,
        &session,
        runner.activity_enabled(),
    );
    crate::activity::transport::record(
        crate::activity::transport::Phase::RunnerDispatch,
        None,
        Some("start_session"),
    );
    lease
        .sessions
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(session.id.clone(), Arc::clone(&session));
    lease.activity.changed.notify_waiters();
    structured(output(
        &lease,
        &session,
        continuity,
        (!recorded).then_some("Activity history could not be recorded; work remains available."),
    ))
}

fn read_continuity(
    runner: &Runner,
    lease: &Lease,
    arguments: serde_json::Map<String, Value>,
) -> Result<Outcome> {
    let input: ReadContinuityInput = match serde_json::from_value(Value::Object(arguments)) {
        Ok(value) => value,
        Err(error) => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                &error.to_string(),
            ));
        }
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }
    let limit = input
        .limit
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(8);
    match crate::activity::continuity_page(
        &runner.config_dir,
        &lease.canonical_repository,
        &input.cursor,
        limit,
    ) {
        Ok(value) => structured(value),
        Err(error) => Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &format!("continuity cursor cannot be resumed: {error:#}"),
        )),
    }
}

async fn invoke_resolved(
    runner: &Runner,
    lease: Arc<Lease>,
    session: Arc<Session>,
    tool: String,
    arguments: serde_json::Map<String, Value>,
    offload: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    if tool == "manage_operation" {
        return manage_operation(runner, &lease, &session, arguments);
    }
    if tool == "read_continuity" {
        return read_continuity(runner, &lease, arguments);
    }
    let _permit = match lease.execution.enter_foreground() {
        Ok(permit) => permit,
        Err(conflict) => return Ok(super::execution_conflict(conflict, "call_session_tool")),
    };
    let call = ToolCall {
        name: "invoke".into(),
        arguments: json!({"lease":lease.token(),"tool":tool,"arguments":arguments})
            .as_object()
            .unwrap()
            .clone(),
    };
    crate::activity::transport::bind(
        &runner.config_dir,
        &lease,
        &session,
        runner.activity_enabled(),
    );
    crate::activity::transport::record(
        crate::activity::transport::Phase::RunnerDispatch,
        None,
        Some("call_session_tool"),
    );
    ACTIVE_SESSION
        .scope(session, super::invoke(runner, &call, offload, cancellation))
        .await
}

async fn invoke(
    runner: &Runner,
    reference: &str,
    tool: String,
    arguments: serde_json::Map<String, Value>,
    offload: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let (lease, session) = match resolve(runner, reference) {
        Ok(value) => value,
        Err(error) => return Ok(error),
    };
    invoke_resolved(
        runner,
        lease,
        session,
        tool,
        arguments,
        offload,
        cancellation,
    )
    .await
}

fn child_operation_value(
    runner: &Runner,
    lease: &Lease,
    session: &Session,
    operation_ref: &str,
    include_result: bool,
) -> Result<Value> {
    let Some(mut operation) = crate::activity::operation(
        &runner.config_dir,
        &lease.canonical_repository,
        operation_ref,
    )?
    else {
        anyhow::bail!("deferred operation is unknown");
    };
    if operation.session_id != session.id {
        anyhow::bail!("deferred operation belongs to another semantic session");
    }
    if operation.status == crate::activity::Status::Running
        && lease.active_operation(operation_ref).is_none()
    {
        operation = crate::activity::mark_operation_unknown(
            &runner.config_dir,
            &lease.canonical_repository,
            operation_ref,
        )?
        .context("deferred operation disappeared while being reconciled")?;
    }
    let state = match operation.status {
        crate::activity::Status::Running => "working",
        crate::activity::Status::Success => "completed",
        crate::activity::Status::Failed => "failed",
        crate::activity::Status::Cancelled => "cancelled",
        crate::activity::Status::Unknown => "unknown",
    };
    let mut value = json!({
        "state":state,
        "operation_ref":operation.operation_ref,
        "tool":operation.tool,
        "started_at":operation.started_at,
        "updated_at":operation.updated_at,
    });
    if include_result
        && let Some(result) = crate::activity::operation_result(
            &runner.config_dir,
            &lease.canonical_repository,
            &operation,
        )?
    {
        value["result"] = result;
    }
    Ok(value)
}

fn manage_operation(
    runner: &Runner,
    lease: &Arc<Lease>,
    session: &Arc<Session>,
    arguments: serde_json::Map<String, Value>,
) -> Result<Outcome> {
    let input: ManageOperationInput = match serde_json::from_value(Value::Object(arguments)) {
        Ok(value) => value,
        Err(error) => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                &error.to_string(),
            ));
        }
    };
    if let Err(message) = input.validate() {
        return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message));
    }

    if let Some(job_id) = input.operation_ref.strip_prefix("job:") {
        if job_id.is_empty() || job_id.contains(':') {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "invalid native operation_ref",
            ));
        }
        return match input.action {
            ManageOperationInputAction::Status => {
                match crate::host_job::status(
                    lease.runtime.config_dir(),
                    &lease.canonical_repository,
                    job_id,
                ) {
                    Ok(Some(status @ crate::host_job::Status::Running { .. })) => {
                        super::managed_execution_outcome(status)
                    }
                    Ok(Some(status @ crate::host_job::Status::Complete { .. })) => {
                        let outcome = super::managed_execution_outcome(status)?;
                        crate::host_job::mark_terminal_delivered(
                            lease.runtime.config_dir(),
                            &lease.canonical_repository,
                            job_id,
                        )?;
                        Ok(outcome)
                    }
                    Ok(None) | Ok(Some(crate::host_job::Status::Idle)) => Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        "native operation_ref is unknown",
                    )),
                    Err(error) => Ok(Outcome::Tool(crate::mcp::internal_tool_error(&error))),
                }
            }
            ManageOperationInputAction::Output => {
                let offset = input
                    .offset
                    .and_then(|value| u64::try_from(value).ok())
                    .unwrap_or(0);
                let max_bytes = input
                    .max_bytes
                    .and_then(|value| usize::try_from(value).ok())
                    .filter(|value| (1..=65_536).contains(value))
                    .unwrap_or(16_384);
                let running = matches!(
                    crate::host_job::status(lease.runtime.config_dir(), &lease.canonical_repository, job_id),
                    Ok(Some(crate::host_job::Status::Running { .. }))
                );
                match crate::host_job::read_log_with_limit(
                    lease.runtime.config_dir(),
                    &lease.canonical_repository,
                    job_id,
                    offset,
                    max_bytes,
                ) {
                    Ok(Some(chunk)) => structured(json!({
                        "state":"output",
                        "operation_ref":input.operation_ref,
                        "offset":chunk.offset,
                        "next_offset":chunk.next_offset,
                        "done":!running && chunk.at_end,
                        "output":chunk.data,
                    })),
                    Ok(None) => Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        "native operation_ref is unknown",
                    )),
                    Err(error) => Ok(Outcome::Tool(crate::mcp::internal_tool_error(&error))),
                }
            }
            ManageOperationInputAction::Cancel => {
                match crate::host_job::request_stop(lease.runtime.config_dir(), &lease.canonical_repository, job_id) {
                    Ok(Some(status)) => super::managed_execution_outcome(status),
                    Ok(None) => Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        "native operation_ref is unknown",
                    )),
                    Err(error) => Ok(Outcome::Tool(crate::mcp::internal_tool_error(&error))),
                }
            }
        };
    }

    if !input.operation_ref.starts_with("call:") {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "operation_ref must start with job: or call:",
        ));
    }
    match input.action {
        ManageOperationInputAction::Status => {
            match child_operation_value(runner, lease, session, &input.operation_ref, false) {
                Ok(value) => structured(value),
                Err(error) => Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    &error.to_string(),
                )),
            }
        }
        ManageOperationInputAction::Output => {
            match child_operation_value(runner, lease, session, &input.operation_ref, true) {
                Ok(value) => structured(value),
                Err(error) => Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    &error.to_string(),
                )),
            }
        }
        ManageOperationInputAction::Cancel => {
            let cancelled = lease.cancel_operation(&input.operation_ref);
            if !cancelled {
                if let Err(error) = crate::activity::mark_operation_unknown(
                    &runner.config_dir,
                    &lease.canonical_repository,
                    &input.operation_ref,
                ) {
                    return Ok(tool_error(
                        ToolErrorContentCode::InvalidConfig,
                        &error.to_string(),
                    ));
                }
            }
            match child_operation_value(runner, lease, session, &input.operation_ref, false) {
                Ok(mut value) => {
                    value["cancellation_requested"] = Value::Bool(cancelled);
                    structured(value)
                }
                Err(error) => Ok(tool_error(
                    ToolErrorContentCode::InvalidConfig,
                    &error.to_string(),
                )),
            }
        }
    }
}

pub(crate) fn should_defer(input: &CallSessionToolInput) -> bool {
    if input.defer == Some(true) {
        return true;
    }
    input.tool.starts_with("chrome-devtools__")
        && (input.tool.contains("wait") || input.tool.contains("evaluate"))
}

pub(crate) async fn defer(runner: Arc<Runner>, call: &ToolCall, offload: bool) -> Result<Outcome> {
    let input: CallSessionToolInput = match input(call) {
        Ok(value) => value,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    let (lease, session) = match resolve(&runner, &input.session_ref) {
        Ok(value) => value,
        Err(error) => return Ok(error),
    };
    if !lease.runtime.is_child_tool(&input.tool) {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "defer is supported only for child MCP capabilities; use manage_execution run for long native commands",
        ));
    }
    if !runner.activity_enabled() {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            "deferred child calls require Activity so lifecycle and terminal results have one persisted authority",
        ));
    }
    let operation_ref = crate::activity::new_operation_ref(&session);
    let operation = match crate::activity::start_operation(
        &runner.config_dir,
        &lease,
        &session,
        &operation_ref,
        &input.tool,
    ) {
        Ok(operation) => operation,
        Err(error) => {
            return Ok(tool_error(
                ToolErrorContentCode::InternalError,
                &format!("cannot persist deferred operation start: {error:#}"),
            ));
        }
    };
    let active = lease.register_operation(operation_ref.clone(), operation.started_at);
    let task_lease = Arc::clone(&lease);
    let task_session = Arc::clone(&session);
    let task_runner = Arc::clone(&runner);
    let task_ref = operation_ref.clone();
    let task_tool = input.tool.clone();
    let task_arguments = input.arguments;
    tokio::spawn(async move {
        let outcome = invoke_resolved(
            task_runner.as_ref(),
            Arc::clone(&task_lease),
            Arc::clone(&task_session),
            task_tool.clone(),
            task_arguments,
            offload,
            &active.cancellation,
        )
        .await;
        let (status, result) = match outcome {
            Ok(Outcome::Cancelled(value)) => (
                crate::activity::Status::Cancelled,
                Some(Value::Object(value)),
            ),
            Ok(Outcome::Tool(value)) => {
                let status = if value.get("isError").and_then(Value::as_bool) == Some(true) {
                    crate::activity::Status::Failed
                } else {
                    crate::activity::Status::Success
                };
                (status, Some(Value::Object(value)))
            }
            Err(_) => (crate::activity::Status::Failed, None),
        };
        if crate::activity::finish_operation(
            &task_runner.config_dir,
            &task_lease,
            &task_session,
            &task_ref,
            &task_tool,
            active.started_at,
            status,
            result.as_ref(),
        )
        .is_err()
        {
            task_session.mark_degraded();
        }
        task_lease.finish_operation(&task_ref);
        task_runner.event_changed.notify_waiters();
    });
    structured(json!({
        "state":"working",
        "operation_ref":operation_ref,
        "tool":input.tool,
        "started_at":operation.started_at
    }))
}

pub(super) async fn call(
    runner: &Runner,
    call: &ToolCall,
    offload: bool,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: CallSessionToolInput = match input(call) {
        Ok(value) => value,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    invoke(
        runner,
        &input.session_ref,
        input.tool,
        input.arguments,
        offload,
        cancellation,
    )
    .await
}

pub(super) async fn find(
    runner: &Runner,
    call: &ToolCall,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: FindCapabilitiesInput = match input(call) {
        Ok(value) => value,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    let mut arguments = call.arguments.clone();
    arguments.remove("session_ref");
    invoke(
        runner,
        &input.session_ref,
        "discover_tools".into(),
        arguments,
        false,
        cancellation,
    )
    .await
}

pub(super) async fn end(runner: &Runner, call: &ToolCall) -> Result<Outcome> {
    let input: EndSessionInput = match input(call) {
        Ok(value) => value,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    let (lease, session) = match resolve(runner, &input.session_ref) {
        Ok(value) => value,
        Err(error) => return Ok(error),
    };
    let transition = match lease.execution.begin_repository_transition() {
        Ok(permit) => permit,
        Err(conflict) => return Ok(super::execution_conflict(conflict, "end_session")),
    };
    if session.is_running() || transition.foreground_count() != 0 {
        return Ok(tool_error(
            ToolErrorContentCode::ExecutionInProgress,
            "finish in-flight session calls before ending the session; durable jobs are independent",
        ));
    }
    crate::activity::transport::bind(
        &runner.config_dir,
        &lease,
        &session,
        runner.activity_enabled(),
    );
    crate::activity::transport::record(
        crate::activity::transport::Phase::RunnerDispatch,
        None,
        Some("end_session"),
    );
    let outcome = input.outcome.map(serde_json::to_value).transpose()?;
    ACTIVE_SESSION.sync_scope(Arc::clone(&session), || {
        crate::activity::end(
            &runner.config_dir,
            &lease,
            outcome.as_ref().and_then(Value::as_str),
        )
    });
    let empty = {
        let mut sessions = lease.sessions.lock().unwrap_or_else(|p| p.into_inner());
        sessions.remove(&session.id);
        sessions.is_empty()
    };
    let final_owner = transition.release_owner();
    if empty && final_owner {
        transition.mark_closing();
        runner.leases.remove(&lease.token());
        // host_job executors own their lifetime and captured target independently.
        lease.runtime.close().await;
    }
    lease.activity.changed.notify_waiters();
    structured(json!({"closed":true}))
}

pub(super) async fn set_environment(
    runner: &Runner,
    call: &ToolCall,
    slug: Option<&str>,
    cancellation: &CancellationToken,
) -> Result<Outcome> {
    let input: SetExecutionEnvironmentInput = match input(call) {
        Ok(value) => value,
        Err(message) => return Ok(tool_error(ToolErrorContentCode::InvalidConfig, &message)),
    };
    let (lease, session) = match resolve(runner, &input.session_ref) {
        Ok(value) => value,
        Err(error) => return Ok(error),
    };
    crate::activity::transport::bind(
        &runner.config_dir,
        &lease,
        &session,
        runner.activity_enabled(),
    );
    crate::activity::transport::record(
        crate::activity::transport::Phase::RunnerDispatch,
        None,
        Some("set_execution_environment"),
    );
    let requested = serde_json::to_value(input.target)?;
    let target = match requested["kind"].as_str() {
        Some("machine_default") => None,
        Some("native") => Some(crate::execution_target::ExecutionTargetConfig::Native),
        Some("wsl") => Some(crate::execution_target::ExecutionTargetConfig::Wsl {
            distribution: requested["distribution"]
                .as_str()
                .context("WSL distribution is required")?
                .into(),
        }),
        _ => {
            return Ok(tool_error(
                ToolErrorContentCode::InvalidConfig,
                "unsupported execution environment",
            ));
        }
    };
    // Validate the selected target before persisting it. No repository is moved or cloned.
    if let Err(error) = crate::execution_target::resolve(
        &runner.config_dir,
        &lease.canonical_repository,
        target.as_ref(),
    )
    .await
    {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &format!("execution environment is unavailable: {error}"),
        ));
    }
    let project_transition = runner.project_transition.write().await;
    let transition = match lease.execution.begin_repository_transition() {
        Ok(permit) => permit,
        Err(conflict) => {
            return Ok(super::execution_conflict(
                conflict,
                "set_execution_environment",
            ));
        }
    };
    if transition.foreground_count() != 0 {
        return Ok(tool_error(
            ToolErrorContentCode::ExecutionInProgress,
            "finish in-flight repository calls before changing execution environment; durable jobs may continue",
        ));
    }
    let previous_jobs_running = crate::host_job::has_running(lease.runtime.config_dir(), &lease.canonical_repository)?;
    if let Err(error) = crate::execution_environment::mutate_settings(
        &runner.config_dir,
        crate::execution_environment::SettingsMutation::SetProject {
            project: lease.project_name.clone(),
            target,
        },
    ) {
        return Ok(tool_error(
            ToolErrorContentCode::InvalidConfig,
            &error.to_string(),
        ));
    }
    transition.mark_closing();
    runner.leases.remove(&lease.token());
    let sessions = lease
        .sessions
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .values()
        .cloned()
        .collect::<Vec<_>>();
    for ended in sessions {
        ACTIVE_SESSION.sync_scope(ended, || {
            crate::activity::end(
                &runner.config_dir,
                &lease,
                Some("execution_environment_changed"),
            )
        });
    }
    lease.runtime.close().await;
    drop(project_transition);
    let started = start(runner, &ToolCall { name: "start_session".into(), arguments: json!({
        "project":lease.project_name, "title":session.title.as_deref().unwrap_or(&lease.project_name)
    }).as_object().unwrap().clone() }, slug, cancellation).await?;
    match started {
        Outcome::Tool(result) => {
            if result.get("isError").and_then(Value::as_bool) != Some(true)
                && let Some(Value::Object(mut value)) = result.get("structuredContent").cloned()
            {
                value.insert("previous_jobs_running".into(), previous_jobs_running.into());
                return structured(value);
            }
            Ok(Outcome::Tool(result))
        }
        other => Ok(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture() -> (PathBuf, Runner) {
        let root = std::env::temp_dir().join(format!(
            "developer-semantic-session-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(root.join("repo-a")).unwrap();
        std::fs::create_dir_all(root.join("repo-b")).unwrap();
        let config = json!({"projects": {
            "Alpha": {"repository":root.join("repo-a"),"servers":[],"skills":[]},
            "Beta": {"repository":root.join("repo-b"),"servers":[],"skills":[]}
        }});
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("install.json"),
            serde_json::to_vec(&json!({"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"})).unwrap(),
        )
        .unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        (root, runner)
    }

    fn fixture_three_repositories() -> (PathBuf, Runner) {
        let root = std::env::temp_dir().join(format!(
            "developer-semantic-session-three-{}",
            uuid::Uuid::new_v4()
        ));
        for repository in ["repo-a", "repo-b", "repo-c"] {
            std::fs::create_dir_all(root.join(repository)).unwrap();
        }
        let config = json!({"projects": {
            "Alpha": {"repository":root.join("repo-a"),"servers":[],"skills":[]},
            "Beta": {"repository":root.join("repo-b"),"servers":[],"skills":[]},
            "Gamma": {"repository":root.join("repo-c"),"servers":[],"skills":[]}
        }});
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("install.json"),
            serde_json::to_vec(&json!({"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"})).unwrap(),
        )
        .unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        (root, runner)
    }

    fn fixture_with_semantic_providers() -> (PathBuf, Runner) {
        let root = std::env::temp_dir().join(format!(
            "developer-semantic-session-providers-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(root.join("repo-a")).unwrap();
        let config = json!({
            "servers": {
                "chrome-devtools": {"command":"fixture"},
                "gitnexus": {"command":"fixture"},
                "shrimp": {"command":"fixture"},
                "lsp": {"command":"fixture"}
            },
            "projects": {
                "Alpha": {"repository":root.join("repo-a"),"skills":[]}
            }
        });
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("install.json"),
            serde_json::to_vec(&json!({"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"})).unwrap(),
        )
        .unwrap();
        let runner = Runner::load(root.clone()).unwrap();
        (root, runner)
    }

    async fn dispatch(runner: &Runner, name: &str, arguments: Value) -> Value {
        let result = super::super::dispatch_native(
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
        .unwrap();
        match result {
            Outcome::Tool(value) | Outcome::Cancelled(value) => Value::Object(value),
        }
    }

    async fn dispatch_with_host(
        runner: &Runner,
        name: &str,
        arguments: Value,
        host_session: &str,
    ) -> Value {
        let body = serde_json::to_vec(&json!({
            "jsonrpc":"2.0",
            "id":"continuity-test",
            "method":"tools/call",
            "params":{
                "_meta":{"openai/session":host_session},
                "arguments":{"tool":name}
            }
        }))
        .unwrap();
        let capture = Arc::new(crate::activity::transport::Capture::new(
            hyper::body::Bytes::from(body),
            &hyper::HeaderMap::new(),
        ));
        crate::activity::transport::REQUEST
            .scope(capture, dispatch(runner, name, arguments))
            .await
    }

    #[tokio::test]
    async fn start_session_provider_directory_is_compact_and_contract_valid() {
        let (root, runner) = fixture_with_semantic_providers();
        let opened = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"MCP3 size fixture"}),
        )
        .await;
        assert_ne!(opened["isError"], true, "{opened}");
        assert_eq!(opened["content"], json!([]));
        let structured = opened["structuredContent"].clone();
        let contract: StartSessionOutput = serde_json::from_value(structured.clone()).unwrap();
        contract.validate().unwrap();

        let cards = structured["capability_directory"]["cards"]
            .as_array()
            .unwrap();
        assert_eq!(cards.len(), 4);
        assert_eq!(
            cards
                .iter()
                .map(|card| card["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec!["browser", "code_graph", "tasks", "language_intelligence"]
        );
        for card in cards {
            assert!(card.get("inputSchema").is_none());
            assert!(card.get("descriptor").is_none());
            assert!(card.get("provider").is_none());
        }

        let serialized_chars = serde_json::to_string(&structured).unwrap().chars().count();
        eprintln!("MCP3_START_SESSION_STRUCTURED_CHARS={serialized_chars}");
        assert!(
            serialized_chars <= 2703,
            "start_session grew materially beyond the audited 2162-char baseline: {serialized_chars}"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn same_chatgpt_host_suppresses_redundant_bootstrap_but_generic_host_does_not() {
        let (root, runner) = fixture();
        let first = dispatch_with_host(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"First host session"}),
            "same-chat",
        )
        .await;
        assert_ne!(first["isError"], true, "{first}");
        let first = first["structuredContent"].clone();
        let contract: StartSessionOutput = serde_json::from_value(first.clone()).unwrap();
        contract.validate().unwrap();
        assert_eq!(first["continuity"]["suppressed"], false);
        assert_eq!(
            first["capability_directory"]["resume_tool"],
            "read_continuity"
        );
        assert_eq!(
            first["continuity"]["bootstrap_revision"]
                .as_str()
                .unwrap()
                .len(),
            64
        );

        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        let repeated = dispatch_with_host(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Same host again"}),
            "same-chat",
        )
        .await["structuredContent"]
            .clone();
        assert_eq!(repeated["continuity"]["suppressed"], true);
        assert!(repeated["continuity"].get("objective").is_none());
        let repository = std::fs::canonicalize(root.join("repo-a")).unwrap();
        let snapshot = crate::activity::snapshot(
            &root,
            &repository,
            &runner.leases,
            repeated["activity_session_id"].as_str(),
        )
        .unwrap();
        let repeated_session = snapshot["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|session| session["session_id"] == repeated["activity_session_id"])
            .expect("repeated host session must be listed");
        assert_eq!(
            repeated_session["resumed_from"], first["activity_session_id"],
            "same-host semantic work must expose continuity to the prior work segment"
        );

        let generic = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Generic host"}),
        )
        .await["structuredContent"]
            .clone();
        assert_eq!(generic["continuity"]["suppressed"], false);
        assert!(generic["continuity"]["objective"].is_string());
        assert!(
            generic["continuity"]["unresolved_items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item
                    .as_str()
                    .is_some_and(|text| text.contains("Shrimp task continuity is unavailable")))
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn pending_terminal_completion_bypasses_same_host_bootstrap_suppression() {
        let (root, runner) = fixture();
        let first = dispatch_with_host(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Completion debt source"}),
            "same-chat-terminal",
        )
        .await;
        assert_ne!(first["isError"], true, "{first}");

        let repository = std::fs::canonicalize(root.join("repo-a")).unwrap();
        let running = crate::host_job::test_running_job(&root, &repository).unwrap();
        let job_id = running.job_id().to_string();
        crate::host_job::request_stop(&root, &repository, &job_id)
            .unwrap()
            .expect("fixture job should exist");
        assert!(matches!(
            crate::host_job::status(&root, &repository, &job_id)
                .unwrap()
                .unwrap(),
            crate::host_job::Status::Complete { .. }
        ));

        let resumed_response = dispatch_with_host(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Completion debt reader"}),
            "same-chat-terminal",
        )
        .await;
        let resumed = resumed_response["structuredContent"].clone();
        assert_eq!(resumed["continuity"]["suppressed"], false);
        let completions = resumed["continuity"]["terminal_completions"]
            .as_array()
            .expect("terminal completions must be surfaced");
        assert!(completions.iter().any(|completion| {
            completion["job_id"].as_str() == Some(job_id.as_str())
                && completion["acknowledgement"] == "pending"
                && completion["result_available"] == true
        }));
        assert!(resumed["continuity"]["do_not_repeat"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .any(|text| text.contains(&format!("job:{job_id}"))));

        drop(running);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn start_session_reports_deferred_operation_status_and_result_availability() {
        let (root, runner) = fixture();
        let opened = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Deferred continuity"}),
        )
        .await["structuredContent"]
            .clone();
        let session_ref = opened["session_ref"].as_str().unwrap().to_owned();
        let (lease, session) = match resolve(&runner, &session_ref) {
            Ok(value) => value,
            Err(_) => panic!("newly returned semantic session_ref must resolve"),
        };
        let operation_ref = crate::activity::new_operation_ref(&session);
        let operation = crate::activity::start_operation(
            &runner.config_dir,
            &lease,
            &session,
            &operation_ref,
            "fixture__slow",
        )
        .unwrap();
        lease.register_operation(operation_ref.clone(), operation.started_at);

        let running = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","session_ref":session_ref}),
        )
        .await["structuredContent"]
            .clone();
        let running_operation = running["continuity"]["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|operation| operation["operation_ref"] == operation_ref)
            .unwrap();
        assert_eq!(running_operation["status"], "running");
        assert_eq!(running_operation["result_available"], false);
        assert!(
            running["continuity"]["do_not_repeat"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value
                    .as_str()
                    .is_some_and(|text| text.contains(&operation_ref)))
        );

        crate::activity::finish_operation(
            &runner.config_dir,
            &lease,
            &session,
            &operation_ref,
            "fixture__slow",
            operation.started_at,
            crate::activity::Status::Success,
            Some(&json!({"content":[{"type":"text","text":"done"}],"isError":false})),
        )
        .unwrap();
        let events = crate::activity::operation_events(
            &runner.config_dir,
            &lease.canonical_repository,
            None,
            "operation.completed",
            Some(&operation_ref),
        )
        .unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].operation_ref, operation_ref);
        assert!(events[0].result_available);
        assert!(!events[0].event_id.is_empty());
        assert!(
            crate::activity::operation_events(
                &runner.config_dir,
                &lease.canonical_repository,
                Some(&events[0].cursor),
                "operation.completed",
                Some(&operation_ref),
            )
            .unwrap()
            .is_empty()
        );
        lease.finish_operation(&operation_ref);

        let completed = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","session_ref":opened["session_ref"]}),
        )
        .await["structuredContent"]
            .clone();
        let completed_operation = completed["continuity"]["operations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|operation| operation["operation_ref"] == operation_ref)
            .unwrap();
        assert_eq!(completed_operation["status"], "success");
        assert_eq!(completed_operation["result_available"], true);
        assert!(
            completed["continuity"]["artifact_refs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|artifact| artifact["operation_ref"] == operation_ref)
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn start_session_surfaces_existing_native_job_without_restarting_it() {
        let (root, runner) = fixture();
        let opened = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Native job continuity"}),
        )
        .await["structuredContent"]
            .clone();
        let repository = std::fs::canonicalize(root.join("repo-a")).unwrap();
        let job = crate::host_job::test_running_job(&repository, &repository).unwrap();
        let operation_ref = format!("job:{}", job.job_id());

        let resumed = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","session_ref":opened["session_ref"]}),
        )
        .await["structuredContent"]
            .clone();
        let running = resumed["continuity"]["running_jobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|candidate| candidate["operation_ref"] == operation_ref)
            .expect("existing host_job must be surfaced");
        assert_eq!(running["status"], "running");
        assert_eq!(running["result_available"], false);
        assert!(
            resumed["continuity"]["artifact_refs"]
                .as_array()
                .unwrap()
                .iter()
                .any(|artifact| artifact["operation_ref"] == operation_ref)
        );
        assert!(
            resumed["continuity"]["do_not_repeat"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value
                    .as_str()
                    .is_some_and(|text| text.contains(&operation_ref)))
        );
        drop(job);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn missing_and_stale_checkpoints_reconstruct_current_task_from_shrimp() {
        let (root, runner) = fixture();
        let opened = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Continuity reconstruction"}),
        )
        .await["structuredContent"]
            .clone();
        let session_ref = opened["session_ref"].as_str().unwrap().to_owned();

        let mut config: Value =
            serde_json::from_slice(&std::fs::read(root.join("runtime.json")).unwrap()).unwrap();
        config["servers"] = json!({
            "shrimp":{"command":"unused","env":{"DATA_DIR":"planner"}}
        });
        std::fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        std::fs::create_dir_all(root.join("repo-a/planner")).unwrap();
        std::fs::write(
            root.join("repo-a/planner/tasks.json"),
            serde_json::to_vec(&json!({"tasks":[
                {
                    "id":"task-a",
                    "name":"First authoritative task",
                    "description":"Objective A",
                    "status":"in_progress",
                    "dependencies":[],
                    "updatedAt":"2026-10-25T10:00:00Z",
                    "verificationCriteria":"Verify A"
                }
            ]}))
            .unwrap(),
        )
        .unwrap();

        let missing = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","session_ref":session_ref}),
        )
        .await["structuredContent"]
            .clone();
        assert_eq!(missing["continuity"]["checkpoint_state"], "missing");
        assert_eq!(missing["continuity"]["current_task"]["id"], "task-a");
        assert_eq!(missing["continuity"]["objective"], "Objective A");

        let checkpoint = dispatch(
            &runner,
            "call_session_tool",
            json!({
                "session_ref": opened["session_ref"],
                "tool":"report_progress",
                "arguments":{"text":"Checkpoint before authoritative task change."}
            }),
        )
        .await;
        assert_ne!(checkpoint["isError"], true, "{checkpoint}");

        std::fs::write(
            root.join("repo-a/planner/tasks.json"),
            serde_json::to_vec(&json!({"tasks":[
                {
                    "id":"task-a",
                    "name":"First authoritative task",
                    "description":"Objective A",
                    "status":"completed",
                    "dependencies":[],
                    "updatedAt":"2026-10-25T10:01:00Z"
                },
                {
                    "id":"task-b",
                    "name":"New authoritative task",
                    "description":"Objective B",
                    "status":"in_progress",
                    "dependencies":[{"taskId":"task-a"}],
                    "updatedAt":"2026-10-25T10:02:00Z",
                    "verificationCriteria":"Verify B"
                }
            ]}))
            .unwrap(),
        )
        .unwrap();

        let stale = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","session_ref":opened["session_ref"]}),
        )
        .await["structuredContent"]
            .clone();
        assert_eq!(stale["continuity"]["checkpoint_state"], "stale");
        assert_eq!(stale["continuity"]["current_task"]["id"], "task-b");
        assert_eq!(stale["continuity"]["objective"], "Objective B");
        assert!(
            stale["continuity"]["next_action"]
                .as_str()
                .unwrap()
                .contains("New authoritative task")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn read_continuity_resumes_the_revision_pinned_checkpoint_window() {
        let (root, runner) = fixture();
        let first = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Pagination source"}),
        )
        .await["structuredContent"]
            .clone();
        for sequence in 1..=6 {
            let result = dispatch(
                &runner,
                "call_session_tool",
                json!({
                    "session_ref": first["session_ref"],
                    "tool":"report_progress",
                    "arguments":{"text":format!("Pagination milestone {sequence}.")}
                }),
            )
            .await;
            assert_ne!(result["isError"], true, "{result}");
        }

        let resumed = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Pagination reader"}),
        )
        .await["structuredContent"]
            .clone();
        let cursor = resumed["continuity"]["cursor"]
            .as_str()
            .expect("six checkpoints must leave a paginated remainder")
            .to_owned();
        let bootstrap_revision = resumed["continuity"]["bootstrap_revision"]
            .as_str()
            .unwrap()
            .to_owned();
        let injected = resumed["continuity"]["completed_milestones"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .filter(|text| text.starts_with("Activity checkpoint:"))
            .count();
        assert_eq!(injected, 4);

        let appended = dispatch(
            &runner,
            "call_session_tool",
            json!({
                "session_ref": first["session_ref"],
                "tool":"report_progress",
                "arguments":{"text":"Pagination milestone appended after cursor."}
            }),
        )
        .await;
        assert_ne!(appended["isError"], true, "{appended}");

        let page = dispatch(
            &runner,
            "call_session_tool",
            json!({
                "session_ref": resumed["session_ref"],
                "tool":"read_continuity",
                "arguments":{"cursor":cursor,"limit":2}
            }),
        )
        .await;
        assert_ne!(page["isError"], true, "{page}");
        let page = &page["structuredContent"];
        let contract: ReadContinuityOutput = serde_json::from_value(page.clone()).unwrap();
        contract.validate().unwrap();
        assert_eq!(page["bootstrap_revision"], bootstrap_revision);
        assert_eq!(page["complete"], true);
        assert_eq!(page["items"].as_array().unwrap().len(), 2);
        assert!(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|item| item["text"] != "Pagination milestone appended after cursor.")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn owner_active_work_projects_three_live_semantic_sessions_across_repositories() {
        let (root, runner) = fixture_three_repositories();
        let mut opened = Vec::new();
        for (project, title, host) in [
            ("Alpha", "Checkout repair", "host-alpha"),
            ("Beta", "Search review", "host-beta"),
            ("Gamma", "Release notes", "host-gamma"),
        ] {
            let response = dispatch_with_host(
                &runner,
                "start_session",
                json!({"project":project,"title":title}),
                host,
            )
            .await;
            assert_ne!(response["isError"], true, "{response}");
            opened.push(response["structuredContent"].clone());
        }

        let active = crate::activity::active_sessions(&root, &runner.leases);
        assert_eq!(active.len(), 3, "{active:?}");
        for (project, title) in [
            ("Alpha", "Checkout repair"),
            ("Beta", "Search review"),
            ("Gamma", "Release notes"),
        ] {
            let session = active
                .iter()
                .find(|session| session["project"] == project)
                .expect("each live semantic session must appear in owner Active work");
            assert_eq!(session["title"], title);
            assert_eq!(session["execution_environment"]["kind"], "native");
            assert!(
                session["execution_label"]
                    .as_str()
                    .is_some_and(|value| !value.is_empty())
            );
            assert!(
                session["last_activity"].as_u64().unwrap()
                    >= session["started_at"].as_u64().unwrap()
            );
            assert!(session["client"]["host_session_hash"].as_str().is_some());
            assert!(matches!(
                session["state"].as_str(),
                Some("ready" | "running" | "deferred")
            ));
            assert!(
                session.get("session_ref").is_none(),
                "technical semantic reference is not projected"
            );
        }

        for session in opened {
            let ended = dispatch(
                &runner,
                "end_session",
                json!({"session_ref":session["session_ref"]}),
            )
            .await;
            assert_eq!(ended["structuredContent"]["closed"], true);
        }
        assert!(crate::activity::active_sessions(&root, &runner.leases).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn semantic_sessions_reuse_runtime_but_keep_titles_history_and_references_separate() {
        let (root, runner) = fixture();
        let first = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Fix checkout"}),
        )
        .await;
        assert_ne!(first["isError"], true, "{first}");
        let first = first["structuredContent"].clone();
        let second = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Review search"}),
        )
        .await["structuredContent"]
            .clone();
        assert_eq!(
            runner.leases.repositories().len(),
            1,
            "one canonical repository runtime is shared"
        );
        assert_ne!(first["session_ref"], second["session_ref"]);
        assert_ne!(first["activity_session_id"], second["activity_session_id"]);
        assert_eq!(first["title"], "Fix checkout");
        assert_eq!(second["title"], "Review search");
        assert_eq!(first["execution_environment"]["kind"], "native");
        assert!(first.get("lease").is_none());
        assert!(
            first.get("tools").is_none(),
            "startup does not repeat the capability schemas"
        );
        let resumed = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","session_ref":first["session_ref"]}),
        )
        .await;
        assert_eq!(
            resumed["structuredContent"]["session_ref"],
            first["session_ref"]
        );
        assert_eq!(resumed["structuredContent"]["title"], first["title"]);
        let wrong_project = dispatch(
            &runner,
            "start_session",
            json!({"project":"Beta","session_ref":first["session_ref"]}),
        )
        .await;
        assert_eq!(
            wrong_project["structuredContent"]["code"],
            "SessionMismatch"
        );
        for (work, text) in [(&first, "Checkout fixed"), (&second, "Search reviewed")] {
            let report = dispatch(&runner,"call_session_tool",json!({"session_ref":work["session_ref"],"tool":"report_progress","arguments":{"text":text}})).await;
            assert_ne!(report["isError"], true, "{report}");
        }
        let repository = std::fs::canonicalize(root.join("repo-a")).unwrap();
        for (work, text, other) in [
            (&first, "Checkout fixed", "Search reviewed"),
            (&second, "Search reviewed", "Checkout fixed"),
        ] {
            let snapshot = crate::activity::snapshot(
                &root,
                &repository,
                &runner.leases,
                work["activity_session_id"].as_str(),
            )
            .unwrap();
            assert_eq!(snapshot["selected"], work["activity_session_id"]);
            assert_eq!(
                snapshot["live"], true,
                "every still-open semantic session remains live when explicitly selected"
            );
            assert!(snapshot.to_string().contains(text));
            assert!(!snapshot.to_string().contains(other));
            let session = snapshot["sessions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|session| session["session_id"] == work["activity_session_id"])
                .expect("selected semantic session must be listed");
            assert_eq!(session["title"], work["title"]);
            assert!(
                session["last_activity"].as_u64().unwrap()
                    >= session["started_at"].as_u64().unwrap()
            );
            assert!(session["ending"].is_null());
        }
        let capabilities = dispatch(
            &runner,
            "find_capabilities",
            json!({"session_ref":first["session_ref"],"name":"report_progress"}),
        )
        .await;
        assert_ne!(capabilities["isError"], true, "{capabilities}");
        let ended = dispatch(
            &runner,
            "end_session",
            json!({"session_ref":first["session_ref"]}),
        )
        .await;
        assert_eq!(ended["structuredContent"]["closed"], true);
        assert_eq!(
            runner.leases.repositories().len(),
            1,
            "ending one conversation retains the shared runtime"
        );
        let ended_snapshot = crate::activity::snapshot(
            &root,
            &repository,
            &runner.leases,
            first["activity_session_id"].as_str(),
        )
        .unwrap();
        assert_eq!(ended_snapshot["live"], false);
        let ended_session = ended_snapshot["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|session| session["session_id"] == first["activity_session_id"])
            .expect("ended semantic session remains reconstructible");
        assert_eq!(ended_session["title"], first["title"]);
        assert_eq!(ended_session["ending"]["outcome"], "released_unknown");
        assert!(ended_session["ending"]["ended_at"].as_u64().is_some());
        let stale = dispatch(
            &runner,
            "find_capabilities",
            json!({"session_ref":first["session_ref"]}),
        )
        .await;
        assert_eq!(stale["structuredContent"]["code"], "SessionMismatch");
        let live = dispatch(
            &runner,
            "find_capabilities",
            json!({"session_ref":second["session_ref"],"name":"report_progress"}),
        )
        .await;
        assert_ne!(live["isError"], true, "{live}");
        dispatch(
            &runner,
            "end_session",
            json!({"session_ref":second["session_ref"]}),
        )
        .await;
        assert_eq!(runner.leases.repositories().len(), 0);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn session_target_transition_requires_owner_intent_and_preserves_other_repository_and_jobs()
     {
        let (root, runner) = fixture();
        let opened = dispatch(
            &runner,
            "start_session",
            json!({"project":"Alpha","title":"Switch execution"}),
        )
        .await["structuredContent"]
            .clone();
        let beta = dispatch(
            &runner,
            "start_session",
            json!({"project":"Beta","title":"Independent review"}),
        )
        .await["structuredContent"]
            .clone();
        let denied = dispatch(&runner,"set_execution_environment",json!({"session_ref":opened["session_ref"],"owner_requested":false,"target":{"kind":"native"}})).await;
        assert_eq!(denied["isError"], true);
        let repository = std::fs::canonicalize(root.join("repo-a")).unwrap();
        let job = crate::host_job::test_running_job(&repository, &repository).unwrap();
        let before = match crate::host_job::status(&repository, &repository, job.job_id())
            .unwrap()
            .unwrap()
        {
            crate::host_job::Status::Running { job } => serde_json::to_value(job).unwrap(),
            _ => panic!("fixture job must be running"),
        };
        let switched = dispatch(&runner,"set_execution_environment",json!({"session_ref":opened["session_ref"],"owner_requested":true,"target":{"kind":"native"}})).await;
        assert_ne!(switched["isError"], true, "{switched}");
        let new = &switched["structuredContent"];
        assert_ne!(new["session_ref"], opened["session_ref"]);
        assert_eq!(new["previous_jobs_running"], true);
        assert_eq!(new["title"], opened["title"]);
        let after = match crate::host_job::status(&repository, &repository, job.job_id())
            .unwrap()
            .unwrap()
        {
            crate::host_job::Status::Running { job } => serde_json::to_value(job).unwrap(),
            _ => panic!("captured fixture job must remain running"),
        };
        assert_eq!(
            before, after,
            "durable execution is never restarted or rewritten"
        );
        let persisted = crate::core::runtime_config::RuntimeConfig::load(&root).unwrap();
        assert_eq!(persisted.projects["Beta"].execution_target, None);
        assert_eq!(
            dispatch(
                &runner,
                "find_capabilities",
                json!({"session_ref":opened["session_ref"]})
            )
            .await["structuredContent"]["code"],
            "SessionMismatch"
        );
        assert_ne!(
            dispatch(
                &runner,
                "find_capabilities",
                json!({"session_ref":beta["session_ref"],"name":"report_progress"})
            )
            .await["isError"],
            true
        );
        drop(job);
        dispatch(
            &runner,
            "end_session",
            json!({"session_ref":new["session_ref"]}),
        )
        .await;
        dispatch(
            &runner,
            "end_session",
            json!({"session_ref":beta["session_ref"]}),
        )
        .await;
        std::fs::remove_dir_all(root).unwrap();
    }
}
