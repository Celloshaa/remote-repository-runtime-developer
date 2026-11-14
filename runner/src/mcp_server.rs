use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, CancelTaskParams,
    ClientCapabilities, ContentBlock, CreateTaskResult, DetailedTask, GetTaskParams, GetTaskResult,
    Implementation, ListToolsResult, MetaObject, PaginatedRequestParams, ProtocolVersion,
    ResultType, ServerCapabilities, ServerConfig, SubscriptionFilter, Task, TaskPayload,
    TaskStatus, Tool, UpdateTaskParams,
};
use rmcp::service::{RequestContext, RoleServer, SubscriptionContext};

use crate::mcp::ToolCall;
use crate::native::{self, Outcome};
use crate::server::Runner;

// No positive freshness promise until the product has an owner-approved stale
// window or a client invalidation/version-partition contract.
const TOOLS_LIST_TTL_MS: u64 = 0;

const TASK_POLL_INTERVAL_MS: u64 = 2_000;

#[derive(Clone)]
pub struct DeveloperServer {
    runner: Arc<Runner>,
    colab_offload_enabled: bool,
    request_capture: Option<Arc<crate::activity::transport::Capture>>,
}

impl DeveloperServer {
    pub fn new(runner: Arc<Runner>, colab_offload_enabled: bool) -> Self {
        Self {
            runner,
            colab_offload_enabled,
            request_capture: None,
        }
    }

    pub fn with_request_capture(
        mut self,
        capture: Arc<crate::activity::transport::Capture>,
    ) -> Self {
        self.request_capture = Some(capture);
        self
    }

    fn stamp_complete_result_type(mut result: CallToolResult) -> CallToolResult {
        if result.result_type.is_none() {
            result.result_type = Some(ResultType::COMPLETE);
        }
        result
    }

    fn runner_memory_review_text(runner_slug: &str) -> String {
        format!(
            "Runner Memory review [{runner_slug}]: Did this call reveal or revise a verified stable machine-specific fact or procedure that would prevent future rediscovery or trial-and-error? If yes, search runner_memory on this Runner for an existing record, then record-or-update it. If no, do nothing."
        )
    }
    fn runner_memory_review_value(runner_slug: &str) -> serde_json::Value {
        serde_json::json!({
            "runner": runner_slug,
            "scope": "runner_only",
            "text": Self::runner_memory_review_text(runner_slug),
            "question": "Did this call reveal or revise a verified stable machine-specific fact or procedure that would prevent future rediscovery or trial-and-error?",
            "action": "If yes, search runner_memory on this Runner for an existing record, then record-or-update it. If no, do nothing.",
            "record_only": "verified stable machine-specific facts/procedures; never transient output, noise, credentials or secrets"
        })
    }

    fn stamp_runner_memory_review(mut result: CallToolResult, runner_slug: &str) -> CallToolResult {
        let review = Self::runner_memory_review_value(runner_slug);
        let mut meta = result
            .meta
            .take()
            .unwrap_or_else(|| MetaObject(Default::default()));
        meta.0.insert("developer/runnerMemoryReview".into(), review);
        result.meta = Some(meta);
        result
            .content
            .push(ContentBlock::text(Self::runner_memory_review_text(
                runner_slug,
            )));
        result
    }
    fn stamp_runner_memory_review_error(
        mut error: rmcp::ErrorData,
        runner_slug: &str,
    ) -> rmcp::ErrorData {
        let review = Self::runner_memory_review_value(runner_slug);
        error.data = Some(match error.data.take() {
            Some(serde_json::Value::Object(mut data)) => {
                data.insert("developer/runnerMemoryReview".into(), review);
                serde_json::Value::Object(data)
            }
            Some(details) => serde_json::json!({
                "details": details,
                "developer/runnerMemoryReview": review
            }),
            None => serde_json::json!({
                "developer/runnerMemoryReview": review
            }),
        });
        error
    }

    fn stamp_runner_memory_review_object(
        result: crate::contract::JsonObject,
        runner_slug: &str,
    ) -> Result<crate::contract::JsonObject, rmcp::ErrorData> {
        let result: CallToolResult = serde_json::from_value(serde_json::Value::Object(result))
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("Runner Memory review received invalid MCP tool result: {error}"),
                    None,
                )
            })?;
        let value = serde_json::to_value(Self::stamp_runner_memory_review(result, runner_slug))
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("Runner Memory review encoding failed: {error}"),
                    None,
                )
            })?;
        value.as_object().cloned().ok_or_else(|| {
            rmcp::ErrorData::internal_error(
                "Runner Memory review encoding did not produce an object",
                None,
            )
        })
    }

    fn public_tools() -> Result<Vec<Tool>, rmcp::ErrorData> {
        serde_json::from_str(crate::contract::PUBLIC_TOOLS_JSON).map_err(|error| {
            rmcp::ErrorData::internal_error(
                format!("generated public MCP catalog is invalid: {error}"),
                None,
            )
        })
    }

    fn public_tools_result() -> Result<ListToolsResult, rmcp::ErrorData> {
        Ok(ListToolsResult::with_all_items(Self::public_tools()?)
            .with_ttl_ms(TOOLS_LIST_TTL_MS)
            .with_cache_scope(CacheScope::Private))
    }

    fn task_timestamp(millis: u64) -> String {
        i64::try_from(millis)
            .ok()
            .and_then(chrono::DateTime::<chrono::Utc>::from_timestamp_millis)
            .map(|value| value.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
            .unwrap_or_else(|| "1970-01-01T00:00:00.000Z".to_string())
    }

    fn routed_task_id(runner_slug: &str, operation_ref: &str) -> String {
        format!("runner:{runner_slug}:{operation_ref}")
    }

    fn operation_ref<'a>(&self, task_id: &'a str) -> Result<&'a str, rmcp::ErrorData> {
        let Some(routed) = task_id.strip_prefix("runner:") else {
            return Ok(task_id);
        };
        let Some((runner_slug, operation_ref)) = routed.split_once(':') else {
            return Err(rmcp::ErrorData::invalid_params(
                "task id is malformed",
                None,
            ));
        };
        if runner_slug != self.runner.slug {
            return Err(rmcp::ErrorData::invalid_params(
                "task id belongs to another Runner",
                None,
            ));
        }
        if operation_ref.is_empty() {
            return Err(rmcp::ErrorData::invalid_params(
                "task id is malformed",
                None,
            ));
        }
        Ok(operation_ref)
    }

    fn task_from_job(
        task_id: impl Into<String>,
        job: &crate::host_job::Job,
        status: TaskStatus,
    ) -> Task {
        Task::new(
            task_id,
            status,
            Self::task_timestamp(job.started_at),
            Self::task_timestamp(job.completed_at.unwrap_or(job.started_at)),
        )
        .with_poll_interval_ms(TASK_POLL_INTERVAL_MS)
    }

    fn create_task_from_operation_result(
        result: &CallToolResult,
        runner_slug: &str,
    ) -> Result<Option<CreateTaskResult>, rmcp::ErrorData> {
        let Some(structured) = result
            .structured_content
            .as_ref()
            .and_then(serde_json::Value::as_object)
        else {
            return Ok(None);
        };
        let state = structured.get("state").and_then(serde_json::Value::as_str);
        if !matches!(state, Some("running" | "working")) {
            return Ok(None);
        }
        let Some(operation_ref) = structured
            .get("operation_ref")
            .and_then(serde_json::Value::as_str)
        else {
            return Ok(None);
        };
        let task_id = Self::routed_task_id(runner_slug, operation_ref);
        let task = if let Some(job) = structured.get("job") {
            let job: crate::host_job::Job =
                serde_json::from_value(job.clone()).map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("managed execution task state is invalid: {error}"),
                        None,
                    )
                })?;
            Self::task_from_job(task_id, &job, TaskStatus::Working)
        } else {
            let started_at = structured
                .get("started_at")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or_else(crate::activity::now);
            Task::new(
                task_id,
                TaskStatus::Working,
                Self::task_timestamp(started_at),
                Self::task_timestamp(started_at),
            )
            .with_poll_interval_ms(TASK_POLL_INTERVAL_MS)
        };
        let task = task.with_status_message(Self::runner_memory_review_text(runner_slug));
        Ok(Some(CreateTaskResult::new(task)))
    }

    fn project_call_result(
        result: CallToolResult,
        tasks_supported: bool,
        runner_slug: &str,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let result = Self::stamp_complete_result_type(result);
        if let Some(task) = Self::create_task_from_operation_result(&result, runner_slug)? {
            if tasks_supported {
                return Ok(CallToolResponse::Task(task));
            }
            let managed_job = result
                .structured_content
                .as_ref()
                .and_then(serde_json::Value::as_object)
                .is_some_and(|structured| {
                    structured.get("job").is_some()
                        && structured
                            .get("operation_ref")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|operation_ref| operation_ref.starts_with("job:"))
                });
            if !managed_job {
                return Err(rmcp::ErrorData::missing_required_client_capability(
                    ClientCapabilities::builder().enable_tasks().build(),
                ));
            }
            return Ok(Self::stamp_runner_memory_review(result, runner_slug).into());
        }
        Ok(Self::stamp_runner_memory_review(result, runner_slug).into())
    }

    fn managed_job(
        &self,
        task_id: &str,
    ) -> Result<(PathBuf, crate::host_job::Status), rmcp::ErrorData> {
        let operation_ref = self.operation_ref(task_id)?;
        let job_id = operation_ref.strip_prefix("job:").unwrap_or(operation_ref);
        // Leases deliberately disappear on restart. The persisted workspace registry,
        // rather than lease membership, owns recovery of request-independent jobs.
        let config = crate::core::runtime_config::RuntimeConfig::load(&self.runner.config_dir)
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("managed execution workspace lookup failed: {error:#}"),
                    None,
                )
            })?;
        let repositories = self
            .runner
            .leases
            .repositories()
            .into_iter()
            .chain(
                config
                    .projects
                    .values()
                    .map(|project| &project.repository)
                    .chain(
                        config
                            .ephemeral_workspaces
                            .values()
                            .map(|workspace| &workspace.root),
                    )
                    .filter_map(|root| std::fs::canonicalize(root).ok()),
            )
            .collect::<std::collections::BTreeSet<_>>();
        for repository in repositories {
            match crate::host_job::status(&self.runner.config_dir, &repository, job_id) {
                Ok(Some(crate::host_job::Status::Idle)) | Ok(None) => {}
                Ok(Some(status)) => return Ok((repository, status)),
                Err(error) => {
                    return Err(rmcp::ErrorData::internal_error(
                        format!("managed execution task lookup failed: {error:#}"),
                        None,
                    ));
                }
            }
        }
        Err(rmcp::ErrorData::invalid_params(
            "managed execution task id is unknown",
            None,
        ))
    }
    fn bridged_task(
        &self,
        task_id: &str,
    ) -> Result<(PathBuf, crate::task_bridge::BridgeRecord), rmcp::ErrorData> {
        let operation_ref = self.operation_ref(task_id)?;
        let bridge_id = crate::task_bridge::bridge_id(operation_ref).ok_or_else(|| {
            rmcp::ErrorData::invalid_params("bridged MCP task id is malformed", None)
        })?;
        let config = crate::core::runtime_config::RuntimeConfig::load(&self.runner.config_dir)
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("bridged MCP task workspace lookup failed: {error:#}"),
                    None,
                )
            })?;
        let repositories = self
            .runner
            .leases
            .repositories()
            .into_iter()
            .chain(
                config
                    .projects
                    .values()
                    .map(|project| &project.repository)
                    .chain(
                        config
                            .ephemeral_workspaces
                            .values()
                            .map(|workspace| &workspace.root),
                    )
                    .filter_map(|root| std::fs::canonicalize(root).ok()),
            )
            .collect::<std::collections::BTreeSet<_>>();
        for repository in repositories {
            crate::task_bridge::reconcile_stale(&self.runner.config_dir, &repository).map_err(
                |error| {
                    rmcp::ErrorData::internal_error(
                        format!("bridged MCP task restart reconciliation failed: {error:#}"),
                        None,
                    )
                },
            )?;
            match crate::task_bridge::get(&self.runner.config_dir, &repository, bridge_id) {
                Ok(Some(record)) => return Ok((repository, record)),
                Ok(None) => {}
                Err(error) => {
                    return Err(rmcp::ErrorData::internal_error(
                        format!("bridged MCP task lookup failed: {error:#}"),
                        None,
                    ));
                }
            }
        }
        Err(rmcp::ErrorData::invalid_params(
            "bridged MCP task id is unknown",
            None,
        ))
    }

    fn mark_task_delivered(&self, task_id: &str) -> Result<(), rmcp::ErrorData> {
        let operation_ref = self.operation_ref(task_id)?;
        if let Some(bridge_id) = crate::task_bridge::bridge_id(operation_ref) {
            let (repository, record) = self.bridged_task(task_id)?;
            if record.task.status().is_terminal() {
                crate::task_bridge::mark_delivered(&self.runner.config_dir, &repository, bridge_id)
                    .map_err(|error| {
                        rmcp::ErrorData::internal_error(
                            format!("bridged MCP task delivery acknowledgement failed: {error:#}"),
                            None,
                        )
                    })?;
            }
            return Ok(());
        }
        let Some(job_id) = operation_ref.strip_prefix("job:") else {
            return Ok(());
        };
        let (repository, status) = self.managed_job(task_id)?;
        if matches!(status, crate::host_job::Status::Complete { .. }) {
            crate::host_job::mark_terminal_delivered(&self.runner.config_dir, &repository, job_id)
                .map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("managed task delivery acknowledgement failed: {error:#}"),
                        None,
                    )
                })?;
        }
        Ok(())
    }

    fn child_operation(
        &self,
        operation_ref: &str,
    ) -> Result<(Arc<crate::lease::Lease>, crate::activity::Operation), rmcp::ErrorData> {
        let operation_ref = self.operation_ref(operation_ref)?;
        if !operation_ref.starts_with("call:") {
            return Err(rmcp::ErrorData::invalid_params("task id is unknown", None));
        }
        for repository in self.runner.leases.repositories() {
            let Some(lease) = self.runner.leases.get_by_repository(&repository) else {
                continue;
            };
            match crate::activity::operation(&self.runner.config_dir, &repository, operation_ref) {
                Ok(Some(mut operation)) => {
                    if operation.status == crate::activity::Status::Running
                        && lease.active_operation(operation_ref).is_none()
                    {
                        operation = crate::activity::mark_operation_unknown(
                            &self.runner.config_dir,
                            &repository,
                            operation_ref,
                        )
                        .map_err(|error| {
                            rmcp::ErrorData::internal_error(
                                format!("deferred task reconciliation failed: {error:#}"),
                                None,
                            )
                        })?
                        .ok_or_else(|| {
                            rmcp::ErrorData::invalid_params("task id is unknown", None)
                        })?;
                    }
                    return Ok((lease, operation));
                }
                Ok(None) => {}
                Err(error) => {
                    return Err(rmcp::ErrorData::internal_error(
                        format!("deferred task lookup failed: {error:#}"),
                        None,
                    ));
                }
            }
        }
        Err(rmcp::ErrorData::invalid_params("task id is unknown", None))
    }

    fn detailed_operation(
        &self,
        lease: &crate::lease::Lease,
        operation: &crate::activity::Operation,
    ) -> Result<DetailedTask, rmcp::ErrorData> {
        let task = Task::new(
            Self::routed_task_id(&self.runner.slug, &operation.operation_ref),
            TaskStatus::Working,
            Self::task_timestamp(operation.started_at),
            Self::task_timestamp(operation.updated_at),
        )
        .with_poll_interval_ms(TASK_POLL_INTERVAL_MS);
        let result = crate::activity::operation_result(
            &self.runner.config_dir,
            &lease.canonical_repository,
            operation,
        )
        .map_err(|error| {
            rmcp::ErrorData::internal_error(
                format!("deferred task result lookup failed: {error:#}"),
                None,
            )
        })?;
        let payload = match operation.status {
            crate::activity::Status::Running => TaskPayload::Working,
            crate::activity::Status::Success => TaskPayload::Completed {
                result: result
                    .and_then(|value| value.as_object().cloned())
                    .ok_or_else(|| {
                        rmcp::ErrorData::internal_error(
                            "completed deferred task has no MCP result",
                            None,
                        )
                    })?,
            },
            crate::activity::Status::Failed => {
                if let Some(result) = result.and_then(|value| value.as_object().cloned()) {
                    TaskPayload::Completed { result }
                } else {
                    TaskPayload::Failed {
                        error: serde_json::json!({
                            "code": -32603,
                            "message": "Deferred child call failed before returning an MCP result"
                        })
                        .as_object()
                        .unwrap()
                        .clone(),
                    }
                }
            }
            crate::activity::Status::Cancelled => TaskPayload::Cancelled,
            crate::activity::Status::Unknown => TaskPayload::Failed {
                error: serde_json::json!({
                    "code": -32603,
                    "message": "Deferred child call was interrupted; it was not replayed"
                })
                .as_object()
                .unwrap()
                .clone(),
            },
        };
        Ok(DetailedTask::new(task, payload))
    }

    fn detailed_task_by_id(&self, task_id: &str) -> Result<DetailedTask, rmcp::ErrorData> {
        let operation_ref = self.operation_ref(task_id)?;
        if operation_ref.starts_with("call:") {
            let (lease, operation) = self.child_operation(task_id)?;
            self.detailed_operation(&lease, &operation)
        } else if operation_ref.starts_with("bridge:") {
            let (_, record) = self.bridged_task(task_id)?;
            Ok(crate::task_bridge::outer_task(&record, &self.runner.slug))
        } else {
            let (_, status) = self.managed_job(task_id)?;
            Self::detailed_task(status, &self.runner.slug)
        }
    }

    async fn wait_task_change(&self, task_id: &str) -> Result<(), rmcp::ErrorData> {
        let operation_ref = self.operation_ref(task_id)?;
        if operation_ref.starts_with("call:") {
            let (lease, operation) = self.child_operation(task_id)?;
            if operation.status != crate::activity::Status::Running {
                return Ok(());
            }
            let Some(active) = lease.active_operation(operation_ref) else {
                return Ok(());
            };
            let mut changed = active.changed.subscribe();
            // A watch receiver starts at the sender's current version. Completion
            // before subscription would otherwise be treated as an unseen future event.
            if *changed.borrow_and_update() != 0 {
                return Ok(());
            }
            changed.changed().await.map_err(|_| {
                rmcp::ErrorData::internal_error(
                    "deferred task event channel closed unexpectedly",
                    None,
                )
            })?;
            return Ok(());
        }
        if let Some(bridge_id) = crate::task_bridge::bridge_id(operation_ref) {
            let (repository, record) = self.bridged_task(task_id)?;
            if record.task.status().is_terminal() {
                return Ok(());
            }
            return crate::task_bridge::wait_change(
                &self.runner.config_dir,
                &repository,
                bridge_id,
            )
            .await
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("bridged MCP task observation failed: {error:#}"),
                    None,
                )
            });
        }
        let (repository, status) = self.managed_job(task_id)?;
        let crate::host_job::Status::Running { job } = status else {
            return Ok(());
        };
        let events = crate::host_job::JobEvents::new(
            &self.runner.config_dir,
            &repository,
            &job.job_id,
            job.pid,
        );
        // Close the read/register race even when helper exit removed its OS identity
        // during observer registration. Durable state wins over notification delivery.
        if !matches!(
            self.managed_job(task_id)?.1,
            crate::host_job::Status::Running { .. }
        ) {
            return Ok(());
        }
        let events = events.map_err(|error| {
            rmcp::ErrorData::internal_error(
                format!("managed task event registration failed: {error:#}"),
                None,
            )
        })?;
        events.changed().await.map_err(|error| {
            rmcp::ErrorData::internal_error(
                format!("managed task event observation failed: {error:#}"),
                None,
            )
        })
    }

    fn detailed_task(
        status: crate::host_job::Status,
        runner_slug: &str,
    ) -> Result<DetailedTask, rmcp::ErrorData> {
        match status {
            crate::host_job::Status::Idle => Err(rmcp::ErrorData::invalid_params(
                "managed execution task has no initialized state",
                None,
            )),
            crate::host_job::Status::Running { job } => Ok(DetailedTask::new(
                Self::task_from_job(
                    Self::routed_task_id(runner_slug, &format!("job:{}", job.job_id)),
                    &job,
                    TaskStatus::Working,
                ),
                TaskPayload::Working,
            )),
            crate::host_job::Status::Complete { job, result }
                if job.state == "cancelled"
                    || result
                        .get("structuredContent")
                        .and_then(serde_json::Value::as_object)
                        .and_then(|structured| structured.get("cancelled"))
                        .and_then(serde_json::Value::as_bool)
                        == Some(true) =>
            {
                Ok(DetailedTask::new(
                    Self::task_from_job(
                        Self::routed_task_id(runner_slug, &format!("job:{}", job.job_id)),
                        &job,
                        TaskStatus::Cancelled,
                    ),
                    TaskPayload::Cancelled,
                ))
            }
            crate::host_job::Status::Complete { job, result } => {
                let task = Self::task_from_job(
                    Self::routed_task_id(runner_slug, &format!("job:{}", job.job_id)),
                    &job,
                    TaskStatus::Completed,
                );
                let outcome =
                    native::managed_execution_outcome(crate::host_job::Status::Complete {
                        job,
                        result,
                    })
                    .map_err(|error| {
                        rmcp::ErrorData::internal_error(
                            format!("managed execution task projection failed: {error:#}"),
                            None,
                        )
                    })?;
                let (Outcome::Tool(result) | Outcome::Cancelled(result)) = outcome;
                let result = Self::stamp_runner_memory_review_object(result, runner_slug)?;
                Ok(DetailedTask::new(task, TaskPayload::Completed { result }))
            }
        }
    }

    fn validate_task_update(
        task: &DetailedTask,
        input_responses: &std::collections::BTreeMap<String, serde_json::Value>,
    ) -> Result<(), rmcp::ErrorData> {
        let TaskPayload::InputRequired { input_requests } = &task.payload else {
            return Err(rmcp::ErrorData::invalid_params(
                "task has no outstanding input requests",
                None,
            ));
        };
        let expected = input_requests
            .keys()
            .collect::<std::collections::BTreeSet<_>>();
        let received = input_responses
            .keys()
            .collect::<std::collections::BTreeSet<_>>();
        if expected != received {
            return Err(rmcp::ErrorData::invalid_params(
                "tasks/update responses must match the outstanding input request keys exactly",
                None,
            ));
        }
        Ok(())
    }
}

impl ServerHandler for DeveloperServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tasks()
                .build(),
        )
        .with_server_info(Implementation::new(
            "developer",
            crate::contract::RELEASE_VERSION,
        ))
        .with_instructions(crate::core::server_instructions())
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(ProtocolVersion::KNOWN_VERSIONS)
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl std::future::Future<Output = Result<ListToolsResult, rmcp::ErrorData>> + Send + '_
    {
        std::future::ready(Self::public_tools_result())
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        Self::public_tools()
            .ok()?
            .into_iter()
            .find(|tool| tool.name == name)
    }

    async fn get_task(
        &self,
        request: GetTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetTaskResult, rmcp::ErrorData> {
        let task = self.detailed_task_by_id(&request.task_id)?;
        if task.status().is_terminal() {
            self.mark_task_delivered(&request.task_id)?;
        }
        Ok(GetTaskResult::new(task))
    }

    async fn update_task(
        &self,
        request: UpdateTaskParams,
        context: RequestContext<RoleServer>,
    ) -> Result<(), rmcp::ErrorData> {
        let task = self.detailed_task_by_id(&request.task_id)?;
        Self::validate_task_update(&task, &request.input_responses)?;
        let operation_ref = self.operation_ref(&request.task_id)?.to_owned();
        let Some(bridge_id) = crate::task_bridge::bridge_id(&operation_ref) else {
            return Err(rmcp::ErrorData::invalid_params(
                "task input-response continuation is not available for this task",
                None,
            ));
        };
        let (repository, record) = self.bridged_task(&request.task_id)?;
        let lease = self
            .runner
            .leases
            .get_by_repository(&repository)
            .ok_or_else(|| {
                rmcp::ErrorData::internal_error(
                    "bridged MCP task continuation requires a live repository lease; the task will be reconciled as interrupted rather than replayed",
                    None,
                )
            })?;
        lease
            .runtime
            .update_child_task(
                &record.provider,
                &record.downstream_task_id,
                request.input_responses,
                &context.ct,
            )
            .await
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("bridged MCP tasks/update failed: {error:?}"),
                    None,
                )
            })?;
        let _ = bridge_id;
        Ok(())
    }

    async fn cancel_task(
        &self,
        request: CancelTaskParams,
        context: RequestContext<RoleServer>,
    ) -> Result<(), rmcp::ErrorData> {
        let operation_ref = self.operation_ref(&request.task_id)?.to_owned();
        if crate::task_bridge::bridge_id(&operation_ref).is_some() {
            let (repository, record) = self.bridged_task(&request.task_id)?;
            if record.task.status().is_terminal() {
                return Ok(());
            }
            let lease = self
                .runner
                .leases
                .get_by_repository(&repository)
                .ok_or_else(|| {
                    rmcp::ErrorData::internal_error(
                        "bridged MCP task cancellation requires a live repository lease; the task will be reconciled as interrupted rather than falsely reported cancelled",
                        None,
                    )
                })?;
            lease
                .runtime
                .cancel_child_task(&record.provider, &record.downstream_task_id, &context.ct)
                .await
                .map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("bridged MCP tasks/cancel failed: {error:?}"),
                        None,
                    )
                })?;
            return Ok(());
        }
        if operation_ref.starts_with("call:") {
            let (lease, operation) = self.child_operation(&request.task_id)?;
            if operation.status == crate::activity::Status::Running
                && !lease.cancel_operation(&operation_ref)
            {
                crate::activity::mark_operation_unknown(
                    &self.runner.config_dir,
                    &lease.canonical_repository,
                    &operation_ref,
                )
                .map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("deferred task cancellation reconciliation failed: {error:#}"),
                        None,
                    )
                })?;
            }
            return Ok(());
        }

        let (repository, status) = self.managed_job(&request.task_id)?;
        if matches!(status, crate::host_job::Status::Running { .. }) {
            let job_id = operation_ref.strip_prefix("job:").unwrap_or(&operation_ref);
            match crate::host_job::request_stop(&self.runner.config_dir, &repository, job_id) {
                Ok(Some(_)) => {}
                Ok(None) => {
                    return Err(rmcp::ErrorData::invalid_params(
                        "managed execution task id is unknown",
                        None,
                    ));
                }
                Err(error) => {
                    return Err(rmcp::ErrorData::internal_error(
                        format!("managed execution task cancellation failed: {error:#}"),
                        None,
                    ));
                }
            }
        }
        Ok(())
    }

    fn accepted_subscription_filter(
        &self,
        requested: &SubscriptionFilter,
    ) -> Option<SubscriptionFilter> {
        requested.task_ids.as_ref().and_then(|task_ids| {
            let accepted = task_ids
                .iter()
                .filter(|task_id| self.operation_ref(task_id).is_ok())
                .cloned()
                .collect::<Vec<_>>();
            (!accepted.is_empty()).then(|| SubscriptionFilter::builder().task_ids(accepted).build())
        })
    }

    fn listen(
        &self,
        context: SubscriptionContext,
    ) -> impl std::future::Future<Output = Result<(), rmcp::ErrorData>> + Send + '_ {
        let server = self.clone();
        async move {
            let task_ids = context.accepted().task_ids.clone().unwrap_or_default();
            let sink = context.sink().clone();
            let mut watchers = tokio::task::JoinSet::new();
            for task_id in task_ids {
                let server = server.clone();
                let sink = sink.clone();
                watchers.spawn(async move {
                    loop {
                        let task = server.detailed_task_by_id(&task_id)?;
                        let status = task.status();
                        let terminal = status.is_terminal();
                        sink.notify_task_status(task).await.map_err(|error| {
                            rmcp::ErrorData::internal_error(
                                format!("task subscription delivery failed: {error}"),
                                None,
                            )
                        })?;
                        if terminal {
                            server.mark_task_delivered(&task_id)?;
                            return Ok::<(), rmcp::ErrorData>(());
                        }
                        server.wait_task_change(&task_id).await?;
                    }
                });
            }

            loop {
                if watchers.is_empty() {
                    return Ok(());
                }
                tokio::select! {
                    _ = context.cancelled() => return Ok(()),
                    completed = watchers.join_next() => {
                        match completed {
                            Some(Ok(Ok(()))) => {}
                            Some(Ok(Err(error))) => return Err(error),
                            Some(Err(error)) => {
                                return Err(rmcp::ErrorData::internal_error(
                                    format!("task subscription worker failed: {error}"),
                                    None,
                                ));
                            }
                            None => return Ok(()),
                        }
                    }
                }
            }
        }
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let result = async {
            if self.get_tool(&request.name).is_none() {
                return Err(rmcp::ErrorData::invalid_params(
                    format!("Unknown tool: {}", request.name),
                    None,
                ));
            }
            let tasks_supported = context
                .client_capabilities()
                .is_some_and(|capabilities| capabilities.supports_tasks());
            let cancellation = context.ct.clone();
            let call = ToolCall {
                name: request.name.into_owned(),
                arguments: request.arguments.unwrap_or_default(),
            };
            let dispatch = crate::activity::REQUEST_ID.scope(context.id.clone(), async {
                native::dispatch_native(
                    self.runner.as_ref(),
                    &call,
                    Some(&self.runner.slug),
                    self.colab_offload_enabled,
                    &cancellation,
                )
                .await
            });
            let result = if let Some(capture) = &self.request_capture {
                crate::activity::transport::REQUEST
                    .scope(Arc::clone(capture), dispatch)
                    .await
            } else {
                dispatch.await
            }
            .map_err(|error| {
                rmcp::ErrorData::internal_error(format!("Developer tool failed: {error:#}"), None)
            })?;
            let (Outcome::Tool(result) | Outcome::Cancelled(result)) = result;
            let result: CallToolResult = serde_json::from_value(serde_json::Value::Object(result))
                .map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("Developer tool result is invalid MCP: {error}"),
                        None,
                    )
                })?;
            Self::project_call_result(result, tasks_supported, &self.runner.slug)
        }
        .await;
        result.map_err(|error| Self::stamp_runner_memory_review_error(error, &self.runner.slug))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runner_memory_review_is_stamped_on_error_data_without_losing_details() {
        let error = rmcp::ErrorData::invalid_params(
            "synthetic failure",
            Some(serde_json::json!({"original":true})),
        );
        let stamped = DeveloperServer::stamp_runner_memory_review_error(error, "runner-a");
        let data = stamped.data.expect("review data");
        assert_eq!(data["original"], true);
        assert_eq!(data["developer/runnerMemoryReview"]["runner"], "runner-a");
        assert_eq!(data["developer/runnerMemoryReview"]["scope"], "runner_only");
    }

    #[cfg(windows)]
    fn zero_poll_runner_fixture() -> (PathBuf, PathBuf, Arc<Runner>) {
        let root =
            std::env::temp_dir().join(format!("developer-zero-poll-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        std::fs::write(
            root.join("install.json"),
            serde_json::to_vec(&serde_json::json!({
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
            serde_json::to_vec(&serde_json::json!({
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
        let runner = Arc::new(Runner::load(root.clone()).unwrap());
        (root, repository, runner)
    }

    #[cfg(windows)]
    async fn open_zero_poll_fixture(runner: &Runner) -> (String, String) {
        let outcome = native::dispatch_native(
            runner,
            &ToolCall {
                name: "open_repository".to_string(),
                arguments: serde_json::json!({
                    "repository":"Fixture",
                    "runner":"fixture"
                })
                .as_object()
                .unwrap()
                .clone(),
            },
            Some("fixture"),
            false,
            &tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();
        let Outcome::Tool(value) = outcome else {
            panic!("open_repository fixture was unexpectedly cancelled");
        };
        let content = value["structuredContent"].as_object().unwrap();
        (
            content["lease"].as_str().unwrap().to_string(),
            content["work_session"].as_str().unwrap().to_string(),
        )
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn sdk_call_tool_rebinds_http_request_capture_for_conversation_ownership() {
        use rmcp::model::{ClientCapabilities, ClientConfig};
        use rmcp::{ClientLifecycleMode, serve_client_with_lifecycle, serve_server};

        let (root, repository, runner) = zero_poll_runner_fixture();
        let host_session = "sdk-http-host-session";
        let capture_body = serde_json::to_vec(&serde_json::json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "_meta":{"openai/session":host_session}
            }
        }))
        .unwrap();
        let capture = Arc::new(crate::activity::transport::Capture::new(
            hyper::body::Bytes::from(capture_body),
            &hyper::HeaderMap::new(),
        ));
        let client_config = ClientConfig::new(
            ClientCapabilities::builder().build(),
            Implementation::new("capture-propagation-test", "1.0.0"),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28);
        let (client_transport, server_transport) = tokio::io::duplex(64 * 1024);
        let (server_service, client_service) = tokio::join!(
            serve_server(
                DeveloperServer::new(Arc::clone(&runner), false)
                    .with_request_capture(Arc::clone(&capture)),
                server_transport
            ),
            serve_client_with_lifecycle(
                client_config,
                client_transport,
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![ProtocolVersion::V_2026_07_28],
                },
            ),
        );
        let server_service = server_service.expect("server MCP lifecycle should start");
        let client_service = client_service.expect("client MCP lifecycle should start");

        let response = client_service
            .call_tool_once(
                CallToolRequestParams::new("open_repository").with_arguments(
                    serde_json::json!({
                        "repository":"Fixture",
                        "runner":"fixture",
                        "work_title":"Capture propagation"
                    })
                    .as_object()
                    .unwrap()
                    .clone(),
                ),
            )
            .await
            .expect("open_repository should succeed through the SDK boundary");
        assert!(matches!(response, CallToolResponse::Complete(_)));

        let lease = runner
            .leases
            .get_by_repository(&repository)
            .expect("open_repository must create the repository lease");
        let expected_owner = <sha2::Sha256 as sha2::Digest>::digest(host_session.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(
            lease.conversation_owner_hash.as_deref(),
            Some(expected_owner.as_str()),
            "SDK handler must preserve the HTTP request Capture for conversation ownership"
        );

        client_service.cancel().await.unwrap();
        server_service.cancel().await.unwrap();
        lease.runtime.close().await;
        drop(lease);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tasks_update_rejects_non_input_tasks_and_never_discards_input_responses() {
        let working = DetailedTask::new(
            Task::new(
                "runner:fixture:job:working",
                TaskStatus::Working,
                "2026-11-07T00:00:00.000Z",
                "2026-11-07T00:00:00.000Z",
            ),
            TaskPayload::Working,
        );
        let arbitrary = std::collections::BTreeMap::from([(
            "unexpected".to_string(),
            serde_json::json!({"value":"ignored only by broken implementations"}),
        )]);
        let error = DeveloperServer::validate_task_update(&working, &arbitrary).unwrap_err();
        assert!(error.message.contains("no outstanding input requests"));

        let input_requests: rmcp::model::InputRequests =
            serde_json::from_value(serde_json::json!({
                "question": {
                    "method": "elicitation/create",
                    "params": {
                        "message": "Continue?",
                        "requestedSchema": {"type":"object","properties":{"ok":{"type":"boolean"}}}
                    }
                }
            }))
            .unwrap();
        let input_required = DetailedTask::new(
            Task::new(
                "runner:fixture:call:input",
                TaskStatus::InputRequired,
                "2026-11-07T00:00:00.000Z",
                "2026-11-07T00:00:00.000Z",
            ),
            TaskPayload::InputRequired { input_requests },
        );
        let wrong =
            std::collections::BTreeMap::from([("other".to_string(), serde_json::json!({}))]);
        let error = DeveloperServer::validate_task_update(&input_required, &wrong).unwrap_err();
        assert!(
            error
                .message
                .contains("match the outstanding input request keys exactly")
        );

        let exact = std::collections::BTreeMap::from([(
            "question".to_string(),
            serde_json::json!({"action":"accept","content":{"ok":true}}),
        )]);
        DeveloperServer::validate_task_update(&input_required, &exact)
            .expect("exact input responses should be accepted for downstream continuation");
    }

    #[tokio::test]
    async fn managed_task_recovers_after_runner_restart_without_reopening_repository() {
        let root =
            std::env::temp_dir().join(format!("developer-task-restart-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        std::fs::write(
            root.join("install.json"),
            br#"{"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"}"#,
        )
        .unwrap();
        let job = crate::host_job::test_running_job(&root, &root).unwrap();
        let task_id = format!("runner:fixture:job:{}", job.job_id());
        let restarted = DeveloperServer::new(Arc::new(Runner::load(root.clone()).unwrap()), false);
        assert!(restarted.runner.leases.repositories().is_empty());
        let recovered = restarted
            .detailed_task_by_id(&task_id)
            .expect("durable task must outlive the lease map");
        assert_eq!(recovered.status(), TaskStatus::Working);
        assert!(
            restarted
                .detailed_task_by_id("runner:other:job:missing")
                .is_err()
        );
        drop(job);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn terminal_task_delivery_acknowledges_awareness_without_changing_job_truth() {
        let root =
            std::env::temp_dir().join(format!("developer-task-delivery-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        std::fs::write(
            root.join("install.json"),
            br#"{"slug":"fixture","lease_owner":"fixture-user","listen":"127.0.0.1:57123"}"#,
        )
        .unwrap();
        let running = crate::host_job::test_running_job(&root, &root).unwrap();
        let job_id = running.job_id().to_string();
        let task_id = format!("runner:fixture:job:{job_id}");
        crate::host_job::request_stop(&root, &root, &job_id)
            .unwrap()
            .expect("fixture job should exist");
        let mut terminal = false;
        for _ in 0..40 {
            if matches!(
                crate::host_job::status(&root, &root, &job_id)
                    .unwrap()
                    .unwrap(),
                crate::host_job::Status::Complete { .. }
            ) {
                terminal = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(terminal);
        let before = crate::host_job::status(&root, &root, &job_id)
            .unwrap()
            .unwrap();
        assert_eq!(
            crate::host_job::pending_terminal_jobs(&root, &root)
                .unwrap()
                .len(),
            1
        );

        let server = DeveloperServer::new(Arc::new(Runner::load(root.clone()).unwrap()), false);
        server.mark_task_delivered(&task_id).unwrap();
        assert!(
            crate::host_job::pending_terminal_jobs(&root, &root)
                .unwrap()
                .is_empty()
        );
        let after = crate::host_job::status(&root, &root, &job_id)
            .unwrap()
            .unwrap();
        match (before, after) {
            (
                crate::host_job::Status::Complete {
                    job: before,
                    result: before_result,
                },
                crate::host_job::Status::Complete {
                    job: after,
                    result: after_result,
                },
            ) => {
                assert_eq!(before.job_id, after.job_id);
                assert_eq!(before.state, after.state);
                assert_eq!(before_result, after_result);
            }
            _ => panic!("delivery acknowledgement must not mutate terminal job truth"),
        }
        drop(running);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    #[cfg(windows)]
    async fn non_tasks_client_can_start_managed_execution_with_job_result() {
        use rmcp::model::{ClientCapabilities, ClientConfig};
        use rmcp::{ClientLifecycleMode, serve_client_with_lifecycle, serve_server};

        let (root, _repository, runner) = zero_poll_runner_fixture();
        let (lease, work_session) = open_zero_poll_fixture(runner.as_ref()).await;

        let client_config = ClientConfig::new(
            ClientCapabilities::builder().build(),
            Implementation::new("non-tasks-test", "1.0.0"),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28);
        let (client_transport, server_transport) = tokio::io::duplex(64 * 1024);
        let (server_service, client_service) = tokio::join!(
            serve_server(
                DeveloperServer::new(Arc::clone(&runner), false),
                server_transport
            ),
            serve_client_with_lifecycle(
                client_config,
                client_transport,
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![ProtocolVersion::V_2026_07_28],
                },
            ),
        );
        let server_service = server_service.expect("server MCP lifecycle should start");
        let client_service = client_service.expect("client MCP lifecycle should start");

        let response = client_service
            .call_tool_once(
                CallToolRequestParams::new("invoke").with_arguments(
                    serde_json::json!({
                        "lease": lease.clone(),
                        "work_session": work_session.clone(),
                        "tool": "manage_execution",
                        "arguments": {
                            "action": "run",
                            "command": "Write-Output non-tasks-ok",
                            "idempotency_key": "non-tasks-can-start"
                        },
                        "work_state": {
                            "mode":"record_update",
                            "kind":"verification",
                            "text":"Non-Tasks managed execution fallback regression is running."
                        }
                    })
                    .as_object()
                    .unwrap()
                    .clone(),
                ),
            )
            .await
            .expect("non-Tasks clients should receive a durable managed job result");

        let job_id = match response {
            CallToolResponse::Complete(result) => {
                let structured = result
                    .structured_content
                    .as_ref()
                    .and_then(serde_json::Value::as_object)
                    .expect("managed execution should return structured job state");
                assert_eq!(
                    structured.get("state"),
                    Some(&serde_json::json!("running")),
                    "unexpected non-Tasks managed start payload: {structured:?}"
                );
                assert!(
                    structured
                        .get("operation_ref")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|operation_ref| operation_ref.starts_with("job:")),
                    "missing managed operation_ref in {structured:?}"
                );
                let job = structured
                    .get("job")
                    .and_then(serde_json::Value::as_object)
                    .expect("managed execution should expose job state");
                assert_eq!(
                    job.get("command"),
                    Some(&serde_json::json!("Write-Output non-tasks-ok"))
                );
                job.get("job_id")
                    .and_then(serde_json::Value::as_str)
                    .expect("managed execution should expose job id")
                    .to_owned()
            }
            other => panic!("expected complete durable job result, got {other:?}"),
        };

        let terminal = client_service
            .call_tool_once(
                CallToolRequestParams::new("invoke").with_arguments(
                    serde_json::json!({
                        "lease": lease,
                        "work_session": work_session,
                        "tool": "manage_execution",
                        "arguments": {
                            "action": "wait",
                            "job_id": job_id,
                            "timeout_secs": 10
                        },
                        "work_state": {"mode":"continue_current"}
                    })
                    .as_object()
                    .unwrap()
                    .clone(),
                ),
            )
            .await
            .expect("non-Tasks clients should be able to observe the durable job");

        match terminal {
            CallToolResponse::Complete(result) => {
                let structured = result
                    .structured_content
                    .as_ref()
                    .and_then(serde_json::Value::as_object)
                    .expect("terminal managed execution should be structured");
                assert_eq!(
                    structured.get("state"),
                    Some(&serde_json::json!("complete"))
                );
                let job = structured
                    .get("job")
                    .and_then(serde_json::Value::as_object)
                    .expect("terminal managed execution should expose job state");
                assert_eq!(job.get("state"), Some(&serde_json::json!("completed")));
            }
            other => panic!("expected terminal complete result, got {other:?}"),
        }

        client_service.cancel().await.unwrap();
        server_service.cancel().await.unwrap();
        drop(runner);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn tasks_subscription_delivers_terminal_managed_result_without_polling() {
        use rmcp::model::{ClientCapabilities, ClientConfig, ServerNotification};
        use rmcp::{ClientLifecycleMode, serve_client_with_lifecycle, serve_server};

        let (root, repository, runner) = zero_poll_runner_fixture();
        let (lease, work_session) = open_zero_poll_fixture(runner.as_ref()).await;

        let command = "Start-Sleep -Milliseconds 750; Write-Output zero-poll-ok";
        let idempotency_key = "zero-poll-task-fixture";
        let mut running = crate::host_job::test_running_job_for_request(
            &root,
            &repository,
            command,
            0,
            false,
            idempotency_key,
        )
        .unwrap();

        let client_config = ClientConfig::new(
            ClientCapabilities::builder().enable_tasks().build(),
            Implementation::new("zero-poll-test", "1.0.0"),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28);
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

        let record_after_task = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let observed_methods = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let (client_transport, proxy_client) = tokio::io::duplex(64 * 1024);
        let (proxy_server, server_transport) = tokio::io::duplex(64 * 1024);
        let audit_proxy = {
            let record_after_task = Arc::clone(&record_after_task);
            let observed_methods = Arc::clone(&observed_methods);
            tokio::spawn(async move {
                let (client_read, mut client_write) = tokio::io::split(proxy_client);
                let (server_read, mut server_write) = tokio::io::split(proxy_server);
                let client_to_server = async move {
                    let mut lines = tokio::io::BufReader::new(client_read).lines();
                    loop {
                        let line = match lines.next_line().await {
                            Ok(Some(line)) => line,
                            Ok(None) | Err(_) => break,
                        };
                        if record_after_task.load(std::sync::atomic::Ordering::SeqCst)
                            && let Ok(message) = serde_json::from_str::<serde_json::Value>(&line)
                            && let Some(method) =
                                message.get("method").and_then(serde_json::Value::as_str)
                        {
                            observed_methods.lock().unwrap().push(method.to_string());
                        }
                        if server_write.write_all(line.as_bytes()).await.is_err()
                            || server_write.write_all(b"\n").await.is_err()
                            || server_write.flush().await.is_err()
                        {
                            break;
                        }
                    }
                };
                let server_to_client = async move {
                    let mut server_read = tokio::io::BufReader::new(server_read);
                    let _ = tokio::io::copy(&mut server_read, &mut client_write).await;
                };
                tokio::join!(client_to_server, server_to_client);
            })
        };
        let (server_service, client_service) = tokio::join!(
            serve_server(
                DeveloperServer::new(Arc::clone(&runner), false),
                server_transport
            ),
            serve_client_with_lifecycle(
                client_config,
                client_transport,
                ClientLifecycleMode::Discover {
                    preferred_versions: vec![ProtocolVersion::V_2026_07_28],
                },
            ),
        );
        let server_service = server_service.expect("server MCP lifecycle should start");
        let client_service = client_service.expect("client MCP lifecycle should start");

        let response = client_service
            .call_tool_once(
                CallToolRequestParams::new("invoke").with_arguments(
                    serde_json::json!({
                        "lease": lease.clone(),
                        "work_session": work_session.clone(),
                        "tool": "manage_execution",
                        "arguments": {
                            "action": "run",
                            "command": command,
                            "idempotency_key": idempotency_key
                        },
                        "work_state": {
                            "mode":"record_update",
                            "kind":"verification",
                            "text":"Zero-poll MCP Task delivery acceptance is running."
                        }
                    })
                    .as_object()
                    .unwrap()
                    .clone(),
                ),
            )
            .await
            .expect("managed execution should create a task");

        let task = match response {
            CallToolResponse::Task(task) => task,
            other => panic!("expected deferred Task result, got {other:?}"),
        };
        assert_eq!(task.task.status, TaskStatus::Working);
        let task_id = task.task.task_id.clone();
        let job_id = task_id
            .strip_prefix("runner:fixture:job:")
            .expect("managed task id should carry Runner and job identity")
            .to_string();
        record_after_task.store(true, std::sync::atomic::Ordering::SeqCst);

        // From this point until the terminal notification, the client issues no
        // tasks/get and no manage_execution status/wait/output calls. The only
        // client request is the standards-native subscriptions/listen stream.
        let mut subscription = client_service
            .listen(
                SubscriptionFilter::builder()
                    .task_id(task_id.clone())
                    .build(),
            )
            .await
            .expect("task subscription should be acknowledged");

        let initial = tokio::time::timeout(std::time::Duration::from_secs(2), subscription.next())
            .await
            .expect("initial Task notification timed out")
            .expect("Task subscription should remain healthy")
            .expect("Task subscription ended before initial delivery");
        let ServerNotification::TaskStatusNotification(initial) = initial else {
            panic!("expected initial Task status notification");
        };
        assert_eq!(initial.params.task.status(), TaskStatus::Working);

        running.complete_success().unwrap();
        let terminal = tokio::time::timeout(std::time::Duration::from_secs(15), async {
            loop {
                let notification = subscription
                    .next()
                    .await
                    .expect("task subscription should remain healthy")
                    .expect("task subscription ended before terminal delivery");
                let ServerNotification::TaskStatusNotification(notification) = notification else {
                    continue;
                };
                assert_eq!(notification.params.task.task.task_id, task_id);
                if notification.params.task.status().is_terminal() {
                    break notification.params.task;
                }
            }
        })
        .await
        .expect("zero-poll terminal notification timed out");

        let methods = observed_methods.lock().unwrap().clone();
        assert_eq!(
            methods,
            vec!["subscriptions/listen".to_string()],
            "after Task creation the client must open one subscription and perform zero polling"
        );
        assert!(!methods.iter().any(|method| method == "tasks/get"));
        assert_eq!(
            methods
                .iter()
                .filter(|method| method.as_str() == "tools/call")
                .count(),
            0,
            "manage_execution status/wait/output would require another tools/call"
        );
        record_after_task.store(false, std::sync::atomic::Ordering::SeqCst);

        assert_eq!(terminal.status(), TaskStatus::Completed);
        let ended = tokio::time::timeout(std::time::Duration::from_secs(2), subscription.next())
            .await
            .expect("Task subscription did not close after terminal delivery")
            .expect("Task subscription failed after terminal delivery");
        assert!(
            ended.is_none(),
            "Task subscription must stop after terminal delivery"
        );

        match terminal.payload {
            TaskPayload::Completed { result } => {
                assert_eq!(
                    result
                        .get("structuredContent")
                        .and_then(serde_json::Value::as_object)
                        .and_then(|value| value.get("classification"))
                        .and_then(serde_json::Value::as_str),
                    Some("managed_execution_success")
                );
                assert_eq!(
                    result
                        .get("structuredContent")
                        .and_then(serde_json::Value::as_object)
                        .and_then(|value| value.get("job"))
                        .and_then(serde_json::Value::as_object)
                        .and_then(|value| value.get("job_id"))
                        .and_then(serde_json::Value::as_str),
                    Some(job_id.as_str())
                );
            }
            other => panic!("expected completed Task payload, got {other:?}"),
        }

        tokio::task::yield_now().await;
        assert!(
            crate::host_job::pending_terminal_jobs(&runner.config_dir, &repository)
                .unwrap()
                .is_empty(),
            "successful task notification delivery should clear only awareness debt"
        );
        match crate::host_job::status(&runner.config_dir, &repository, &job_id)
            .unwrap()
            .expect("durable job truth must remain after task delivery")
        {
            crate::host_job::Status::Complete { job, result } => {
                assert_eq!(job.state, "completed");
                assert_eq!(job.exit_code, Some(0));
                assert_eq!(
                    result
                        .get("structuredContent")
                        .and_then(serde_json::Value::as_object)
                        .and_then(|value| value.get("exit_code"))
                        .and_then(serde_json::Value::as_i64),
                    Some(0),
                    "authoritative durable result should preserve terminal execution truth"
                );
                let log = crate::host_job::read_log_with_limit(
                    &runner.config_dir,
                    &repository,
                    &job_id,
                    0,
                    65_536,
                )
                .unwrap()
                .expect("authoritative host.log should remain readable");
                assert!(
                    log.data.contains("test durable managed job"),
                    "authoritative host.log should preserve durable execution evidence"
                );
            }
            other => panic!("expected durable terminal job truth, got {other:?}"),
        }

        let close = native::dispatch_native(
            runner.as_ref(),
            &ToolCall {
                name: "close_repository".to_string(),
                arguments: serde_json::json!({
                    "lease": lease,
                    "work_session": work_session,
                    "work_state": {"mode":"continue_current"}
                })
                .as_object()
                .unwrap()
                .clone(),
            },
            Some("fixture"),
            false,
            &tokio_util::sync::CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(matches!(close, Outcome::Tool(_)));

        client_service.cancel().await.unwrap();
        server_service.cancel().await.unwrap();
        audit_proxy.abort();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn modern_call_tool_stamps_only_the_required_complete_discriminator() {
        let legacy: CallToolResult = serde_json::from_value(serde_json::json!({
            "content": [{"type": "text", "text": "child result"}],
            "isError": true,
            "structuredContent": {"source": "child"}
        }))
        .unwrap();
        assert!(legacy.result_type.is_none());

        let encoded =
            serde_json::to_value(DeveloperServer::stamp_complete_result_type(legacy)).unwrap();
        assert_eq!(
            encoded
                .get("resultType")
                .and_then(serde_json::Value::as_str),
            Some("complete")
        );
        assert_eq!(
            encoded.get("isError").and_then(serde_json::Value::as_bool),
            Some(true)
        );
        assert_eq!(
            encoded
                .pointer("/structuredContent/source")
                .and_then(serde_json::Value::as_str),
            Some("child")
        );
        assert_eq!(
            encoded
                .pointer("/content/0/text")
                .and_then(serde_json::Value::as_str),
            Some("child result")
        );
    }

    #[test]
    fn managed_running_operation_uses_task_or_complete_fallback() {
        let running = CallToolResult::structured(serde_json::json!({
            "state": "running",
            "operation_ref": "job:job-1",
            "job": {
                "job_id": "job-1",
                "command": "echo hi",
                "state": "running",
                "pid": 42,
                "started_at": 1_700_000_000_000_u64,
                "stdout_tail": "",
                "stderr_tail": ""
            }
        }));

        let task = DeveloperServer::project_call_result(running.clone(), true, "runner").unwrap();
        match task {
            CallToolResponse::Task(task) => {
                assert_eq!(task.task.task_id, "runner:runner:job:job-1");
                assert_eq!(task.task.status, TaskStatus::Working);
                assert_eq!(task.task.poll_interval_ms, Some(TASK_POLL_INTERVAL_MS));

                assert!(
                    task.task
                        .status_message
                        .as_deref()
                        .is_some_and(|message| message.contains("Runner Memory review [runner]"))
                );
            }
            other => panic!("expected task response, got {other:?}"),
        }

        let fallback = DeveloperServer::project_call_result(running, false, "runner").unwrap();
        match fallback {
            CallToolResponse::Complete(result) => {
                let structured = result
                    .structured_content
                    .as_ref()
                    .and_then(serde_json::Value::as_object)
                    .expect("non-Tasks managed job fallback should stay structured");
                assert_eq!(structured.get("state"), Some(&serde_json::json!("running")));
                assert_eq!(
                    structured.get("operation_ref"),
                    Some(&serde_json::json!("job:job-1"))
                );
            }
            other => panic!("expected complete managed job fallback, got {other:?}"),
        }
    }

    #[test]
    fn managed_execution_command_failure_is_completed_task_with_failure_result() {
        let job = crate::host_job::Job {
            job_id: "job-failed".to_string(),
            command: "exit 7".to_string(),
            state: "failed".to_string(),
            pid: 7,
            started_at: 1_700_000_000_000,
            completed_at: Some(1_700_000_001_000),
            exit_code: Some(7),
            stdout_tail: String::new(),
            stderr_tail: String::new(),
        };
        let result = serde_json::to_value(CallToolResult::structured_error(
            serde_json::json!({"exit_code": 7}),
        ))
        .unwrap()
        .as_object()
        .unwrap()
        .clone();

        let task = DeveloperServer::detailed_task(
            crate::host_job::Status::Complete { job, result },
            "runner",
        )
        .unwrap();
        assert_eq!(task.status(), TaskStatus::Completed);
        let encoded = serde_json::to_value(task).unwrap();
        assert_ne!(
            encoded.pointer("/result/isError"),
            Some(&serde_json::json!(true)),
            "Developer controller success must not turn a managed command failure into an outer MCP tool error"
        );
        assert_eq!(
            encoded
                .pointer("/result/structuredContent/classification")
                .and_then(serde_json::Value::as_str),
            Some("source_build_failure")
        );
        assert_eq!(
            encoded
                .pointer("/result/structuredContent/command_is_error")
                .and_then(serde_json::Value::as_bool),
            Some(true)
        );
        assert_eq!(
            encoded
                .pointer("/result/structuredContent/result/isError")
                .and_then(serde_json::Value::as_bool),
            Some(true),
            "the nested managed command result must retain its tool-level failure truth"
        );
    }

    #[test]
    fn managed_execution_success_is_completed_task_with_success_result() {
        let job = crate::host_job::Job {
            job_id: "job-success".to_string(),
            command: "echo ok".to_string(),
            state: "completed".to_string(),
            pid: 8,
            started_at: 1_700_000_000_000,
            completed_at: Some(1_700_000_001_000),
            exit_code: Some(0),
            stdout_tail: "ok".to_string(),
            stderr_tail: String::new(),
        };
        let result = serde_json::json!({
            "exit_code": 0,
            "stdout": "ok",
            "stderr": ""
        })
        .as_object()
        .unwrap()
        .clone();

        let task = DeveloperServer::detailed_task(
            crate::host_job::Status::Complete { job, result },
            "runner",
        )
        .unwrap();
        assert_eq!(task.status(), TaskStatus::Completed);
        let encoded = serde_json::to_value(task).unwrap();
        assert_eq!(
            encoded
                .pointer("/result/structuredContent/classification")
                .and_then(serde_json::Value::as_str),
            Some("managed_execution_success")
        );
        assert_eq!(
            encoded
                .pointer("/result/structuredContent/result/exit_code")
                .and_then(serde_json::Value::as_i64),
            Some(0)
        );
    }

    #[test]
    fn managed_execution_explicit_cancel_is_cancelled_task() {
        let job = crate::host_job::Job {
            job_id: "job-cancelled-explicit".to_string(),
            command: "sleep 30".to_string(),
            state: "failed".to_string(),
            pid: 10,
            started_at: 1_700_000_000_000,
            completed_at: Some(1_700_000_001_000),
            exit_code: None,
            stdout_tail: String::new(),
            stderr_tail: String::new(),
        };
        let result = serde_json::to_value(CallToolResult::structured_error(
            serde_json::json!({"exit_code": null, "cancelled": true}),
        ))
        .unwrap()
        .as_object()
        .unwrap()
        .clone();

        let task = DeveloperServer::detailed_task(
            crate::host_job::Status::Complete { job, result },
            "runner",
        )
        .unwrap();
        assert_eq!(task.status(), TaskStatus::Cancelled);
    }

    #[test]
    fn managed_execution_interruption_is_visible_failure_not_owner_cancellation() {
        let job = crate::host_job::Job {
            job_id: "job-cancelled".to_string(),
            command: "sleep 30".to_string(),
            state: "interrupted".to_string(),
            pid: 9,
            started_at: 1_700_000_000_000,
            completed_at: Some(1_700_000_001_000),
            exit_code: None,
            stdout_tail: String::new(),
            stderr_tail: String::new(),
        };

        let task = DeveloperServer::detailed_task(
            crate::host_job::Status::Complete {
                job,
                result: serde_json::Map::new(),
            },
            "runner",
        )
        .unwrap();
        assert_eq!(task.status(), TaskStatus::Completed);
        let encoded = serde_json::to_value(task).unwrap();
        assert_ne!(
            encoded.pointer("/result/isError"),
            Some(&serde_json::json!(true)),
            "Developer controller success must not turn an interrupted managed command into an outer MCP tool error"
        );
        assert_eq!(
            encoded.pointer("/result/structuredContent/classification"),
            Some(&serde_json::json!("managed_execution_interrupted"))
        );
        assert_eq!(
            encoded.pointer("/result/structuredContent/command_is_error"),
            Some(&serde_json::json!(true))
        );
    }

    #[test]
    fn child_operation_requires_tasks_capability() {
        let working = CallToolResult::structured(serde_json::json!({
            "state": "working",
            "operation_ref": "call:11111111-1111-4111-8111-111111111111:22222222-2222-4222-8222-222222222222",
            "tool": "fixture__slow",
            "started_at": 1_700_000_000_000_u64
        }));

        let task =
            DeveloperServer::project_call_result(working.clone(), true, "runner-one").unwrap();
        match task {
            CallToolResponse::Task(task) => {
                assert_eq!(
                    task.task.task_id,
                    "runner:runner-one:call:11111111-1111-4111-8111-111111111111:22222222-2222-4222-8222-222222222222"
                );
                assert_eq!(task.task.poll_interval_ms, Some(TASK_POLL_INTERVAL_MS));
            }
            other => panic!("expected deferred Task response, got {other:?}"),
        }

        let error = DeveloperServer::project_call_result(working, false, "runner-one")
            .expect_err("deferred child operations must not fall back outside MCP Tasks");
        assert_eq!(
            error.code,
            rmcp::model::ErrorCode::MISSING_REQUIRED_CLIENT_CAPABILITY
        );
    }

    #[test]
    fn task_subscription_filter_serializes_standard_task_ids() {
        let filter = SubscriptionFilter::builder()
            .task_ids([
                "runner:runner-one:job:job-1",
                "runner:runner-one:call:11111111-1111-4111-8111-111111111111:22222222-2222-4222-8222-222222222222",
            ])
            .build();
        let encoded = serde_json::to_value(filter).unwrap();
        let task_ids = encoded["taskIds"].as_array().unwrap();
        assert_eq!(task_ids.len(), 2);
        assert_eq!(task_ids[0], "runner:runner-one:job:job-1");
    }

    #[test]
    fn modern_tools_list_has_required_cache_fields() {
        let encoded =
            serde_json::to_value(DeveloperServer::public_tools_result().unwrap()).unwrap();
        assert_eq!(
            encoded
                .get("resultType")
                .and_then(serde_json::Value::as_str),
            Some("complete")
        );
        assert_eq!(
            encoded.get("ttlMs").and_then(serde_json::Value::as_u64),
            Some(0)
        );
        assert_eq!(
            encoded
                .get("cacheScope")
                .and_then(serde_json::Value::as_str),
            Some("private")
        );
        let tools = encoded["tools"].as_array().unwrap();
        let names = tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                "capabilities",
                "runner_memory",
                "manage_projects",
                "manage_artifacts",
                "manage_mcp",
                "manage_workspaces",
                "open_repository",
                "open_ephemeral_workspace",
                "invoke",
                "close_repository"
            ]
        );
        for tool in tools {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
            for hint in ["destructiveHint", "idempotentHint", "openWorldHint"] {
                assert_eq!(tool["annotations"][hint], false);
            }
        }
    }
}
