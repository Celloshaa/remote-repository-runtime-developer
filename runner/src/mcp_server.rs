use std::borrow::Cow;
use std::sync::Arc;

use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    DiscoverResult, Implementation, ListToolsResult, MetaObject, PaginatedRequestParams,
    ProtocolVersion, ResultType, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::mcp::ToolCall;
use crate::native::{self, Outcome};
use crate::server::Runner;

// No positive freshness promise until the product has an owner-approved stale
// window or a client invalidation/version-partition contract.
const TOOLS_LIST_TTL_MS: u64 = 0;
const RUN_OBSERVATION_GUIDANCE: &str = "Run observation: if this gate is materially slower than comparable runs, or remains on the same step across one meaningful observation with no evidence of progress, diagnose now: active step -> logs -> process/fixture -> cache -> nearest comparable successful run. Do not repeatedly poll unchanged status, and do not impose an arbitrary runtime limit to control waiting or mask unexplained slowness.";
const TERMINAL_CONTINUATION_GUIDANCE: &str = "Terminal external work is resolved. Continue or finalize the current critical path immediately in this same Turn using this result; do not wait for another owner message, timer, scheduled tick, or polling call. If the result failed, diagnose and take the next valid action now. Ask the owner only when genuinely blocked on owner input.";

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

    fn post_tool_review_correlation(
        runner_slug: &str,
        tool: &str,
        supplied: Option<&serde_json::Value>,
        result: Option<&CallToolResult>,
    ) -> serde_json::Value {
        let mut correlation = serde_json::json!({
            "runner": runner_slug,
            "tool": tool,
            "repository": serde_json::Value::Null,
            "session_id": serde_json::Value::Null,
            "turn_id": serde_json::Value::Null,
            "linked_event_id": serde_json::Value::Null,
        });
        let object = correlation
            .as_object_mut()
            .expect("correlation is an object");
        if let Some(supplied) = supplied.and_then(serde_json::Value::as_object) {
            for key in [
                "repository",
                "session_id",
                "turn_id",
                "linked_event_id",
                "tool",
            ] {
                if let Some(value) = supplied.get(key) {
                    object.insert(key.to_owned(), value.clone());
                }
            }
        } else if let Some(structured) = result
            .and_then(|result| result.structured_content.as_ref())
            .and_then(serde_json::Value::as_object)
        {
            for (source, target) in [
                ("repository", "repository"),
                ("session_id", "session_id"),
                ("work_session", "session_id"),
                ("turn_id", "turn_id"),
            ] {
                if object.get(target).is_none_or(serde_json::Value::is_null)
                    && let Some(value) = structured.get(source)
                {
                    object.insert(target.to_owned(), value.clone());
                }
            }
        }
        correlation
    }

    fn run_observation_tool(tool: &str) -> bool {
        let tool = tool.to_ascii_lowercase();
        tool == "manage_execution"
            || tool.contains("workflow_run")
            || tool.contains("workflow_job")
            || tool.contains("job_log")
            || tool.contains("actions_run")
            || tool.contains("actions_job")
    }

    fn result_matches(
        result: Option<&CallToolResult>,
        predicate: fn(&serde_json::Value) -> bool,
    ) -> bool {
        let Some(result) = result else {
            return false;
        };
        if result
            .structured_content
            .as_ref()
            .is_some_and(predicate)
        {
            return true;
        }
        result.content.iter().any(|block| {
            let encoded = serde_json::to_value(block).unwrap_or(serde_json::Value::Null);
            encoded
                .get("text")
                .and_then(serde_json::Value::as_str)
                .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
                .is_some_and(|value| predicate(&value))
        })
    }

    fn github_run_observation_value(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(object) => {
                let status = object.get("status").and_then(serde_json::Value::as_str);
                let here = object.contains_key("conclusion")
                    && status.is_some_and(|status| {
                        matches!(
                            status,
                            "queued"
                                | "in_progress"
                                | "completed"
                                | "waiting"
                                | "pending"
                                | "requested"
                        )
                    });
                here || object.values().any(Self::github_run_observation_value)
            }
            serde_json::Value::Array(values) => {
                values.iter().any(Self::github_run_observation_value)
            }
            _ => false,
        }
    }

    fn github_terminal_value(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(object) => {
                let here = object.get("status").and_then(serde_json::Value::as_str)
                    == Some("completed")
                    && object.contains_key("conclusion");
                here || object.values().any(Self::github_terminal_value)
            }
            serde_json::Value::Array(values) => values.iter().any(Self::github_terminal_value),
            _ => false,
        }
    }

    fn managed_execution_terminal_value(value: &serde_json::Value) -> bool {
        let Some(object) = value.as_object() else {
            return false;
        };
        match object.get("state").and_then(serde_json::Value::as_str) {
            Some("complete" | "failed" | "cancelled") => true,
            Some("output") => object.get("done").and_then(serde_json::Value::as_bool) == Some(true),
            _ => false,
        }
    }

    fn run_observation(tool: &str, result: Option<&CallToolResult>) -> bool {
        if Self::run_observation_tool(tool) {
            return true;
        }
        tool.eq_ignore_ascii_case("github__actions_get")
            && Self::result_matches(result, Self::github_run_observation_value)
    }

    fn terminal_observation(tool: &str, result: Option<&CallToolResult>) -> bool {
        if tool.eq_ignore_ascii_case("manage_execution") {
            return Self::result_matches(result, Self::managed_execution_terminal_value);
        }
        Self::run_observation(tool, result)
            && Self::result_matches(result, Self::github_terminal_value)
    }

    fn post_tool_review_text(
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
        result: Option<&CallToolResult>,
    ) -> String {
        let correlation =
            Self::post_tool_review_correlation(runner_slug, tool, correlation, result);
        let link = correlation
            .get("linked_event_id")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        let observed_tool = correlation
            .get("tool")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(tool);
        let run_observation = Self::run_observation(observed_tool, result);
        let terminal_observation = Self::terminal_observation(observed_tool, result);
        let continuation_guidance = if terminal_observation {
            format!(" {TERMINAL_CONTINUATION_GUIDANCE}")
        } else if run_observation {
            format!(" {RUN_OBSERVATION_GUIDANCE}")
        } else {
            String::new()
        };
        format!(
            "Post-tool review: next invoke/finalize/close must use review_of={link} and carry review, changed handoff_delta and next_action; no acknowledgement-only call.{continuation_guidance}"
        )
    }

    fn post_tool_review_value(
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
        result: Option<&CallToolResult>,
    ) -> serde_json::Value {
        let correlation =
            Self::post_tool_review_correlation(runner_slug, tool, correlation, result);
        let observed_tool = correlation
            .get("tool")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(tool);
        let run_observation = Self::run_observation(observed_tool, result);
        let terminal_observation = Self::terminal_observation(observed_tool, result);
        serde_json::json!({
            "correlation": correlation,
            "run_observation": run_observation.then_some(RUN_OBSERVATION_GUIDANCE),
            "terminal_continuation": terminal_observation.then_some(TERMINAL_CONTINUATION_GUIDANCE),
            "questions": {
                "finding": "What new finding, if any, does this result establish?",
                "decision": "What decision, if any, follows from this result?",
                "milestone": "What milestone, if any, was reached?",
                "verification": "What was verified, if anything?",
                "blocker": "What blocker, if any, is established?",
                "continuation": "What concise continuation state, if any, should be recorded?",
                "handoff_update": "Did the one structured current Handoff change? Answer changed or unchanged and send only changed fields.",
                "turn_finalization": "Should the current user interaction continue or close?",
                "runner_memory": "Did this result reveal verified stable machine-operation knowledge that prevents future machine rediscovery? Repository/project/task knowledge is forbidden. Answer none or handled; if handled, search and record/update runner_memory independently before continuing."
            },
            "transport": "Carry review answers with the exact prior linked_event_id as review_of plus bounded handoff_delta and next_action in the next invoke/close. Never make an acknowledgement-only call.",
            "finding_history": "Finding corrections and resolutions are append-only; supersede or resolve a prior finding instead of deleting history."
        })
    }

    fn stamp_post_tool_review(
        mut result: CallToolResult,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> CallToolResult {
        if let Some(structured) = &result.structured_content {
            result.content.retain(|block| {
                let encoded = serde_json::to_value(block).unwrap_or(serde_json::Value::Null);
                let duplicate = encoded
                    .get("text")
                    .and_then(serde_json::Value::as_str)
                    .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok());
                duplicate.as_ref() != Some(structured)
            });
        }
        let review = Self::post_tool_review_value(runner_slug, tool, correlation, Some(&result));
        let review_text =
            Self::post_tool_review_text(runner_slug, tool, correlation, Some(&result));
        let mut meta = result
            .meta
            .take()
            .unwrap_or_else(|| MetaObject(Default::default()));
        meta.0.insert("developer/postToolReview".into(), review);
        result.meta = Some(meta);
        result.content.push(ContentBlock::text(review_text));
        result
    }

    fn stamp_post_tool_review_error(
        mut error: rmcp::ErrorData,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> rmcp::ErrorData {
        let review = Self::post_tool_review_value(runner_slug, tool, correlation, None);
        error.data = Some(match error.data.take() {
            Some(serde_json::Value::Object(mut data)) => {
                data.insert("developer/postToolReview".into(), review);
                serde_json::Value::Object(data)
            }
            Some(details) => serde_json::json!({
                "details": details,
                "developer/postToolReview": review
            }),
            None => serde_json::json!({
                "developer/postToolReview": review
            }),
        });
        error
    }

    fn prepend_live_guidance(
        result: &mut CallToolResult,
        guidance: serde_json::Value,
        correlation: Option<&serde_json::Value>,
    ) {
        let review_of = correlation.and_then(|value| value["linked_event_id"].as_str()).unwrap_or_default();
        let text = format!(
            "Live Guidance from this Turn\n{} Use review_of={review_of} and persist replies to unanswered owner messages in review.guidance_answers. Model requests in the thread are context, not owner messages to answer.\n{}",
            guidance["instruction"].as_str().unwrap_or_default(),
            serde_json::json!({"guidance":guidance}),
        );
        let meta = result.meta.get_or_insert_with(|| MetaObject(Default::default()));
        meta.0.insert("guidance".into(), guidance);
        result.content.insert(0, ContentBlock::text(text));
    }

    fn stamp_reviews(
        result: CallToolResult,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> CallToolResult {
        Self::stamp_post_tool_review(result, runner_slug, tool, correlation)
    }

    fn stamp_reviews_error(
        error: rmcp::ErrorData,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> rmcp::ErrorData {
        Self::stamp_post_tool_review_error(error, runner_slug, tool, correlation)
    }

    fn stamp_reviews_object(
        result: crate::contract::JsonObject,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> Result<crate::contract::JsonObject, rmcp::ErrorData> {
        let result: CallToolResult = serde_json::from_value(serde_json::Value::Object(result))
            .map_err(|error| {
                rmcp::ErrorData::internal_error(
                    format!("post-tool review received invalid MCP tool result: {error}"),
                    None,
                )
            })?;
        let value =
            serde_json::to_value(Self::stamp_reviews(result, runner_slug, tool, correlation))
                .map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("post-tool review encoding failed: {error}"),
                        None,
                    )
                })?;
        value.as_object().cloned().ok_or_else(|| {
            rmcp::ErrorData::internal_error(
                "post-tool review encoding did not produce an object",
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
}

impl ServerHandler for DeveloperServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "developer",
                crate::contract::RELEASE_VERSION,
            ))
            .with_instructions(crate::core::server_instructions())
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(ProtocolVersion::KNOWN_VERSIONS)
    }

    fn discover(
        &self,
        _context: RequestContext<RoleServer>,
    ) -> impl std::future::Future<Output = Result<DiscoverResult, rmcp::ErrorData>> + Send + '_
    {
        std::future::ready(
            serde_json::from_str(crate::contract::SERVER_DISCOVER_RESULT_JSON)
                .map_err(|error| rmcp::ErrorData::internal_error(error.to_string(), None)),
        )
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
            .chain(
                serde_json::from_str::<Vec<Tool>>(crate::contract::RUNNER_CONTROL_TOOLS_JSON)
                    .ok()?,
            )
            .find(|tool| tool.name == name)
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let tool_name = request.name.as_ref().to_owned();
        let host_conversation = crate::activity::transport::host_conversation_key(
            &serde_json::to_value(&request.meta).unwrap_or(serde_json::Value::Null),
        );
        let correlation = Arc::new(std::sync::Mutex::new(None::<serde_json::Value>));
        let result = async {
            if self.get_tool(&request.name).is_none() {
                return Err(rmcp::ErrorData::invalid_params(
                    format!("Unknown tool: {}", request.name),
                    None,
                ));
            }
            let cancellation = context.ct.clone();
            let call = ToolCall {
                name: request.name.into_owned(),
                arguments: request.arguments.unwrap_or_default(),
            };
            let dispatch = native::POST_TOOL_CORRELATION.scope(
                Arc::clone(&correlation),
                crate::activity::REQUEST_ID.scope(context.id.clone(), async {
                    native::dispatch_native(
                        self.runner.as_ref(),
                        &call,
                        Some(&self.runner.slug),
                        self.colab_offload_enabled,
                        &cancellation,
                    )
                    .await
                }),
            );
            let dispatch =
                crate::activity::transport::HOST_CONVERSATION.scope(host_conversation, dispatch);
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
            let mut result: CallToolResult = serde_json::from_value(serde_json::Value::Object(result))
                .map_err(|error| {
                    rmcp::ErrorData::internal_error(
                        format!("Developer tool result is invalid MCP: {error}"),
                        None,
                    )
                })?;
            let correlation_value = correlation
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            if let Some(guidance) = native::result_guidance(&self.runner, correlation_value.as_ref())
                .map_err(|error| rmcp::ErrorData::internal_error(format!("Live Guidance delivery failed: {error}"), None))?
            {
                Self::prepend_live_guidance(&mut result, guidance, correlation_value.as_ref());
            }
            let cleanup_errors = crate::turn_resources::reconcile(&self.runner).await;
            crate::server::notify_repository_outputs(&self.runner);
            let resources = crate::turn_resources::snapshot(&self.runner.config_dir, &self.runner.leases, cleanup_errors).await;
            let server = &resources["server"];
            let storage = |used: &str, total: &str, percent: &str| match (
                server[used].as_u64(), server[total].as_u64(), server[percent].as_f64()
            ) {
                (Some(used), Some(total), Some(percent)) => format!("{:.1}/{:.1} GiB ({percent:.1}%)", used as f64 / 1073741824.0, total as f64 / 1073741824.0),
                _ => "?".to_owned(),
            };
            let cpu = server["cpu_percent"].as_f64().map(|value| format!("{value:.1}%")).unwrap_or_else(|| "?".to_owned());
            let mut rows = vec![format!("Server: RAM {} | CPU {} | Disk {}",
                storage("ram_used_bytes", "ram_total_bytes", "ram_percent"), cpu,
                storage("disk_used_bytes", "disk_total_bytes", "disk_percent"))];
            if let Some(errors) = resources["cleanup_errors"].as_array() {
                for error in errors { rows.push(format!("Cleanup incomplete: {}", error.as_str().unwrap_or("unknown"))); }
            }
            result.meta.get_or_insert_with(|| MetaObject(Default::default())).0.insert("resources".into(), resources);
            result.content.push(ContentBlock::text(rows.join("\n")));
            Ok(Self::stamp_reviews(
                Self::stamp_complete_result_type(result),
                &self.runner.slug,
                &tool_name,
                correlation_value.as_ref(),
            )
            .into())
        }
        .await;
        let correlation_value = correlation
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let error_resources = if result.is_err() {
            let errors = crate::turn_resources::reconcile(&self.runner).await;
            Some(crate::turn_resources::snapshot(&self.runner.config_dir, &self.runner.leases, errors).await)
        } else { None };
        result.map_err(|mut error| {
            if let Some(resources) = error_resources {
                let mut data = match error.data.take() {
                    Some(serde_json::Value::Object(data)) => data,
                    Some(value) => serde_json::Map::from_iter([("original".into(), value)]),
                    None => serde_json::Map::new(),
                };
                data.insert("resources".into(), resources);
                error.data = Some(serde_json::Value::Object(data));
            }
            Self::stamp_reviews_error(
                error,
                &self.runner.slug,
                &tool_name,
                correlation_value.as_ref(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    #[test]
    fn post_tool_review_error_has_one_independent_runner_memory_question() {
        let error = rmcp::ErrorData::invalid_params(
            "synthetic failure",
            Some(serde_json::json!({"original":true})),
        );
        let stamped = DeveloperServer::stamp_reviews_error(error, "runner-a", "invoke", None);
        let data = stamped.data.expect("review data");
        assert_eq!(data["original"], true);
        assert!(
            data["developer/postToolReview"]["questions"]["runner_memory"]
                .as_str()
                .is_some()
        );
        assert!(data.get("developer/runnerMemoryReview").is_none());
    }

    #[test]
    fn live_guidance_is_the_first_readable_result_with_the_exact_review_link() {
        let correlation = serde_json::json!({"linked_event_id":"original-result","tool":"chrome-devtools__new_page"});
        let guidance = serde_json::json!({
            "instruction":"Reply before continuing.",
            "thread":[{"id":"g1","owner":"Check the popup first","answer":null}]
        });
        let mut result = CallToolResult::structured(serde_json::json!({"ok":true}));
        DeveloperServer::prepend_live_guidance(&mut result, guidance.clone(), Some(&correlation));
        let result = DeveloperServer::stamp_reviews(result, "fixture", "invoke", Some(&correlation));
        let encoded = serde_json::to_value(result).unwrap();
        let first = encoded["content"][0]["text"].as_str().unwrap();
        assert!(first.starts_with("Live Guidance from this Turn"));
        assert!(first.contains("Check the popup first"));
        assert!(first.contains("review_of=original-result"));
        assert_eq!(encoded["_meta"]["guidance"], guidance);
        assert_eq!(encoded["structuredContent"], serde_json::json!({"ok":true}));
    }

    #[test]
    fn post_tool_review_is_stamped_on_success_with_exact_correlation() {
        let correlation = serde_json::json!({
            "runner": "runner-a",
            "tool": "invoke",
            "repository": "C:\\repo",
            "session_id": "11111111-1111-4111-8111-111111111111",
            "turn_id": "22222222-2222-4222-8222-222222222222",
            "linked_event_id": "33333333-3333-4333-8333-333333333333"
        });
        let result = DeveloperServer::stamp_reviews(
            CallToolResult::structured(serde_json::json!({"ok":true})),
            "runner-a",
            "invoke",
            Some(&correlation),
        );
        let encoded = serde_json::to_value(result).unwrap();
        let meta = encoded["_meta"].as_object().expect("result meta");
        let review = &meta["developer/postToolReview"];
        assert_eq!(review["correlation"]["repository"], "C:\\repo");
        assert_eq!(
            review["correlation"]["session_id"],
            "11111111-1111-4111-8111-111111111111"
        );
        assert_eq!(
            review["correlation"]["turn_id"],
            "22222222-2222-4222-8222-222222222222"
        );
        assert_eq!(
            review["correlation"]["linked_event_id"],
            "33333333-3333-4333-8333-333333333333"
        );
        assert!(!meta.contains_key("developer/runnerMemoryReview"));
        assert!(
            review["questions"]["turn_finalization"]
                .as_str()
                .is_some_and(|text| text.contains("current user interaction continue or close"))
        );
        assert!(encoded["content"].as_array().unwrap().iter().any(|item| {
            item["text"]
                .as_str()
                .is_some_and(|text| text.contains("Post-tool review"))
        }));
    }


    #[test]
    fn run_observation_guidance_is_scoped_to_execution_observation_tools() {
        let execution = serde_json::json!({
            "tool": "manage_execution",
            "linked_event_id": "request:run"
        });
        let text = DeveloperServer::post_tool_review_text(
            "runner-a",
            "invoke",
            Some(&execution),
            None,
        );
        assert!(text.contains(RUN_OBSERVATION_GUIDANCE));
        let review = DeveloperServer::post_tool_review_value(
            "runner-a",
            "invoke",
            Some(&execution),
            None,
        );
        assert_eq!(review["run_observation"], RUN_OBSERVATION_GUIDANCE);

        let unrelated = serde_json::json!({
            "tool": "octofs__view",
            "linked_event_id": "request:file"
        });
        assert!(!DeveloperServer::post_tool_review_text(
            "runner-a",
            "invoke",
            Some(&unrelated),
            None,
        )
        .contains(RUN_OBSERVATION_GUIDANCE));
    }

    #[test]
    fn terminal_continuation_guidance_is_terminal_only_and_handles_generic_actions_get() {
        let actions = serde_json::json!({
            "tool": "github__actions_get",
            "linked_event_id": "request:actions"
        });

        let mut terminal = CallToolResult::structured(serde_json::json!({"unused":true}));
        terminal.structured_content = None;
        terminal.content = vec![ContentBlock::text(
            r#"{"id":49557998516,"status":"completed","conclusion":"failure"}"#,
        )];
        let terminal_text = DeveloperServer::post_tool_review_text(
            "runner-a",
            "invoke",
            Some(&actions),
            Some(&terminal),
        );
        assert!(terminal_text.contains(TERMINAL_CONTINUATION_GUIDANCE));
        assert!(!terminal_text.contains(RUN_OBSERVATION_GUIDANCE));
        let terminal_review = DeveloperServer::post_tool_review_value(
            "runner-a",
            "invoke",
            Some(&actions),
            Some(&terminal),
        );
        assert_eq!(
            terminal_review["terminal_continuation"],
            TERMINAL_CONTINUATION_GUIDANCE
        );
        assert_eq!(terminal_review["run_observation"], RUN_OBSERVATION_GUIDANCE);

        let mut running = CallToolResult::structured(serde_json::json!({"unused":true}));
        running.structured_content = None;
        running.content = vec![ContentBlock::text(
            r#"{"id":49557998516,"status":"in_progress","conclusion":null}"#,
        )];
        let running_text = DeveloperServer::post_tool_review_text(
            "runner-a",
            "invoke",
            Some(&actions),
            Some(&running),
        );
        assert!(running_text.contains(RUN_OBSERVATION_GUIDANCE));
        assert!(!running_text.contains(TERMINAL_CONTINUATION_GUIDANCE));
        let running_review = DeveloperServer::post_tool_review_value(
            "runner-a",
            "invoke",
            Some(&actions),
            Some(&running),
        );
        assert!(running_review["terminal_continuation"].is_null());

        let execution = serde_json::json!({
            "tool": "manage_execution",
            "linked_event_id": "request:execution"
        });
        let managed_terminal = CallToolResult::structured(serde_json::json!({
            "state":"complete",
            "classification":"managed_execution_success",
            "job":{"job_id":"fixture","state":"completed"}
        }));
        assert!(DeveloperServer::post_tool_review_text(
            "runner-a",
            "invoke",
            Some(&execution),
            Some(&managed_terminal),
        )
        .contains(TERMINAL_CONTINUATION_GUIDANCE));
    }
    #[test]
    fn review_removes_only_exact_structured_json_duplicates() {
        let payload =
            serde_json::json!({"catalog":[{"name":"tool","description":"D".repeat(8192)}]});
        let mut result = CallToolResult::structured(payload.clone());
        result.content.push(ContentBlock::text(
            serde_json::to_string_pretty(&payload).unwrap(),
        ));
        result
            .content
            .push(ContentBlock::text("Human-readable evidence"));
        result
            .content
            .push(ContentBlock::text(r#"{"different":true}"#));
        let before_bytes = serde_json::to_vec(&result).unwrap().len();
        let result = DeveloperServer::stamp_reviews(result, "runner-a", "invoke", None);
        let value = serde_json::to_value(result).unwrap();
        let after_bytes = serde_json::to_vec(&value).unwrap().len();
        assert!(after_bytes < before_bytes);
        eprintln!(
            "structured payload budget: {before_bytes} -> {after_bytes} bytes with review metadata preserved"
        );
        assert_eq!(value["structuredContent"], payload);
        let texts = value["content"].as_array().unwrap();
        assert!(
            texts
                .iter()
                .any(|item| item["text"] == "Human-readable evidence")
        );
        assert!(
            texts
                .iter()
                .any(|item| item["text"] == r#"{"different":true}"#)
        );
        assert!(!texts.iter().any(|item| {
            item["text"]
                .as_str()
                .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
                .as_ref()
                == Some(&payload)
        }));
    }

    #[test]
    fn post_tool_review_preserves_tool_level_failure_semantics() {
        let result = DeveloperServer::stamp_reviews(
            CallToolResult::structured_error(serde_json::json!({"code":"synthetic"})),
            "runner-a",
            "fixture__tool",
            None,
        );
        let encoded = serde_json::to_value(result).unwrap();
        assert_eq!(encoded["isError"], true);
        assert_eq!(encoded["structuredContent"]["code"], "synthetic");
        assert!(encoded["_meta"]["developer/postToolReview"].is_object());
        assert_eq!(
            encoded["_meta"]["developer/postToolReview"]["correlation"]["tool"],
            "fixture__tool"
        );
    }

    #[test]
    fn post_tool_review_is_stamped_on_protocol_error_without_losing_details() {
        let correlation = serde_json::json!({
            "runner": "runner-a",
            "tool": "invoke",
            "repository": "C:\\repo",
            "session_id": "11111111-1111-4111-8111-111111111111",
            "turn_id": serde_json::Value::Null,
            "linked_event_id": "33333333-3333-4333-8333-333333333333"
        });
        let error = rmcp::ErrorData::invalid_params(
            "synthetic failure",
            Some(serde_json::json!({"original":true})),
        );
        let stamped =
            DeveloperServer::stamp_reviews_error(error, "runner-a", "invoke", Some(&correlation));
        let data = stamped.data.expect("review data");
        assert_eq!(data["original"], true);
        assert_eq!(
            data["developer/postToolReview"]["correlation"]["linked_event_id"],
            "33333333-3333-4333-8333-333333333333"
        );
        assert_eq!(
            data["developer/postToolReview"]["correlation"]["turn_id"],
            serde_json::Value::Null
        );
        assert_eq!(
            data["developer/postToolReview"]["correlation"]["runner"],
            "runner-a"
        );
    }

    #[cfg(windows)]
    fn zero_poll_runner_fixture() -> (PathBuf, PathBuf, Arc<Runner>) {
        let root =
            std::env::temp_dir().join(format!("developer-zero-poll-{}", uuid::Uuid::new_v4()));
        let repository = root.join("repository");
        std::fs::create_dir_all(&repository).unwrap();
        let repository = std::fs::canonicalize(repository).unwrap();
        assert!(
            std::process::Command::new("git")
                .args(["init", "--quiet"])
                .current_dir(&repository)
                .status()
                .unwrap()
                .success()
        );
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
                    "runner":"fixture",
                    "user_prompt":"Exercise the OpenAI-standard managed execution lifecycle."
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
        assert_ne!(value["isError"], true, "open_repository failed: {value:?}");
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
        let server_task = tokio::spawn(serve_server(
            DeveloperServer::new(Arc::clone(&runner), false)
                .with_request_capture(Arc::clone(&capture)),
            server_transport,
        ));
        let client_service = serve_client_with_lifecycle(
            client_config,
            client_transport,
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .expect("client MCP discovery should start");

        let first_call = client_service.call_tool_once(
            CallToolRequestParams::new("open_repository").with_arguments(
                serde_json::json!({
                    "repository":"Fixture",
                    "runner":"fixture",
                    "work_title":"Capture propagation",
                    "user_prompt":"Capture propagation"
                })
                .as_object()
                .unwrap()
                .clone(),
            ),
        );
        let (server_service, response) = tokio::join!(
            async {
                server_task
                    .await
                    .expect("server MCP startup task should join")
                    .expect("server MCP lifecycle should start")
            },
            first_call
        );
        let response = response.expect("open_repository should succeed through the SDK boundary");
        assert!(matches!(response, CallToolResponse::Complete(_)));

        let lease = runner
            .leases
            .get_by_repository(&repository)
            .expect("open_repository must create the repository lease");
        let expected_owner = crate::activity::transport::host_conversation_key(
            &serde_json::json!({"openai/session":host_session}),
        )
        .unwrap();
        assert_eq!(
            lease.conversation_owner_hash.as_deref(),
            Some(expected_owner.as_str()),
            "SDK handler must preserve the HTTP request Capture for conversation ownership"
        );

        lease.runtime.close().await;
        client_service.cancel().await.unwrap();
        server_service.cancel().await.unwrap();
        drop(lease);
        drop(runner);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[cfg(windows)]
    async fn openai_standard_client_uses_one_complete_manage_execution_lifecycle() {
        use rmcp::model::{ClientCapabilities, ClientConfig};
        use rmcp::{ClientLifecycleMode, serve_client_with_lifecycle, serve_server};

        let (root, _repository, runner) = zero_poll_runner_fixture();
        let (lease, work_session) = open_zero_poll_fixture(runner.as_ref()).await;

        let client_config = ClientConfig::new(
            ClientCapabilities::builder().build(),
            Implementation::new("openai-standard-client", "1.0.0"),
        )
        .with_protocol_version(ProtocolVersion::V_2026_07_28);
        let (client_transport, server_transport) = tokio::io::duplex(64 * 1024);
        let server_task = tokio::spawn(serve_server(
            DeveloperServer::new(Arc::clone(&runner), false),
            server_transport,
        ));
        let client_service = serve_client_with_lifecycle(
            client_config,
            client_transport,
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .expect("client MCP discovery should start");

        let first_call = client_service.call_tool_once(
            CallToolRequestParams::new("invoke").with_arguments(
                serde_json::json!({
                    "lease": lease.clone(),
                    "turn_id": runner.leases.get(&lease).unwrap().activity.current_turn_id().unwrap(),
                    "work_session": work_session.clone(),
                    "tool": "manage_execution",
                    "arguments": {
                        "action": "run",
                        "command": "Write-Output non-tasks-ok",
                        "idempotency_key": "non-tasks-can-start"
                    },
                    "next_action":"Start the durable managed execution job.",
                    "handoff_delta": {
                        "goal":"Exercise the OpenAI-standard managed execution lifecycle.",
                        "current_state":"The durable managed execution job is starting.",
                        "completed":[],
                        "next_actions":["Observe the same durable job to terminal state."],
                        "blockers":[],
                        "verification":[],
                        "changed_areas":[],
                        "relevant_artifacts":[]
                    }
                })
                .as_object()
                .unwrap()
                .clone(),
            ),
        );
        let (server_service, response) = tokio::join!(
            async {
                server_task
                    .await
                    .expect("server MCP startup task should join")
                    .expect("server MCP lifecycle should start")
            },
            first_call
        );
        let response =
            response.expect("standard MCP clients should receive a durable managed job result");

        let review_of = match &response {
            CallToolResponse::Complete(result) => result
                .meta
                .as_ref()
                .and_then(|meta| meta.0.get("developer/postToolReview"))
                .and_then(|review| review["correlation"]["linked_event_id"].as_str())
                .expect("the managed result must carry its review correlation")
                .to_owned(),
            other => panic!("expected complete durable job result, got {other:?}"),
        };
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
                    "unexpected managed start payload: {structured:?}"
                );
                assert!(
                    structured
                        .get("operation_ref")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|operation_ref| operation_ref.starts_with("job:")),
                    "missing canonical managed operation_ref in {structured:?}"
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
                        "turn_id": runner.leases.get(&lease).unwrap().activity.current_turn_id().unwrap(),
                        "work_session": work_session,
                        "tool": "manage_execution",
                        "arguments": {
                            "action": "wait",
                            "operation_ref": format!("job:{job_id}"),
                            "timeout_secs": 10
                        },
                        "next_action":"Observe the same durable job to terminal state.",
                        "review_of":review_of,
                        "review":{
                            "finding":"", "decision":"", "milestone":"Started the durable managed execution job.",
                            "verification":"", "blocker":"", "continuation":"Observe the same job.",
                            "handoff_update":"changed", "turn_finalization":"continue", "runner_memory":"none"
                        },
                        "handoff_delta": {
                            "goal":"Exercise the OpenAI-standard managed execution lifecycle.",
                            "current_state":"The durable managed execution job is being observed.",
                            "completed":["Started the durable managed execution job."],
                            "next_actions":[],
                            "blockers":[],
                            "verification":[],
                            "changed_areas":[],
                            "relevant_artifacts":[]
                        }
                    })
                    .as_object()
                    .unwrap()
                    .clone(),
                ),
            )
            .await
            .expect("standard MCP clients should observe the same durable operation through manage_execution");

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

        let live_lease = runner
            .leases
            .get(&lease)
            .expect("managed execution fixture lease must remain live");
        live_lease.runtime.close().await;
        drop(live_lease);
        client_service.cancel().await.unwrap();
        server_service.cancel().await.unwrap();
        drop(runner);
        let _ = std::fs::remove_dir_all(root);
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
                "manage_skills",
                "manage_components",
                "manage_workspaces",
                "open_repository",
                "query_history",
                "read_log_item",
                "open_ephemeral_workspace",
                "invoke",
                "finalize_turn",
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

    #[test]
    #[cfg(windows)]
    fn edge_restart_delegate_is_resolvable_but_not_a_runner_inventory_authority() {
        let (config, _repository, runner) = zero_poll_runner_fixture();
        let server = DeveloperServer::new(runner, false);
        let tool = server
            .get_tool("manage_runners")
            .expect("Edge restart must reach Runner dispatch");
        assert_eq!(tool.name, "manage_runners");
        assert!(
            !DeveloperServer::public_tools()
                .unwrap()
                .iter()
                .any(|tool| tool.name == "manage_runners")
        );
        drop(server);
        std::fs::remove_dir_all(config).unwrap();
    }
}
