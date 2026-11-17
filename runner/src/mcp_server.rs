use std::borrow::Cow;
use std::sync::Arc;

use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
    Implementation, ListToolsResult, MetaObject, PaginatedRequestParams, ProtocolVersion,
    ResultType, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};

use crate::mcp::ToolCall;
use crate::native::{self, Outcome};
use crate::server::Runner;

// No positive freshness promise until the product has an owner-approved stale
// window or a client invalidation/version-partition contract.
const TOOLS_LIST_TTL_MS: u64 = 0;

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

    fn post_tool_review_text(
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> String {
        let correlation = Self::post_tool_review_correlation(runner_slug, tool, correlation, None);
        format!(
            "Post-tool review: inspect this actual result before the next Developer call. If a work-producing call creates or revises repository/project semantic state, carry exactly one concise next handoff as continuation, finding, decision, milestone, verification, blocker, or handoff; access/read-only calls do not create semantic repository history. If the result reveals a verified stable machine-specific fact/procedure, use Runner Memory instead. Also decide whether the CURRENT TURN/INTERACTION is finished: if no further Developer call or durable-job observation is needed in this turn, close_repository before the final response. Repository/project/Shrimp work may remain unfinished for a later turn. Correlation: {}.",
            serde_json::to_string(&correlation).unwrap_or_else(|_| "{}".to_owned())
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
        serde_json::json!({
            "correlation": correlation,
            "semantic_kinds": [
                "continuation",
                "finding",
                "decision",
                "milestone",
                "verification",
                "blocker",
                "handoff"
            ],
            "repository_action": "Review the actual result. Persist repository/project semantic state only for work-producing calls through the normal invoke/close handoff boundary; access/read-only calls stay semantically quiet.",
            "turn_close_action": "Decide whether the current turn/interaction is finished. If no further Developer call or durable-job observation is needed in this turn, close_repository before the final response. Project/repository/Shrimp work may remain unfinished for later turns; closing the lease is turn hygiene, not project completion.",
            "runner_memory_action": "If the result reveals or revises a verified stable machine-specific fact/procedure, search Runner Memory on this Runner and record-or-update it. Do not copy transient repository findings into Runner Memory.",
            "finding_history": "Finding corrections and resolutions are append-only; supersede or resolve a prior finding instead of deleting history."
        })
    }

    fn stamp_post_tool_review(
        mut result: CallToolResult,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> CallToolResult {
        let review = Self::post_tool_review_value(runner_slug, tool, correlation, Some(&result));
        let mut meta = result
            .meta
            .take()
            .unwrap_or_else(|| MetaObject(Default::default()));
        meta.0.insert("developer/postToolReview".into(), review);
        result.meta = Some(meta);
        result
            .content
            .push(ContentBlock::text(Self::post_tool_review_text(
                runner_slug,
                tool,
                correlation,
            )));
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

    fn stamp_reviews(
        result: CallToolResult,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> CallToolResult {
        Self::stamp_runner_memory_review(
            Self::stamp_post_tool_review(result, runner_slug, tool, correlation),
            runner_slug,
        )
    }

    fn stamp_reviews_error(
        error: rmcp::ErrorData,
        runner_slug: &str,
        tool: &str,
        correlation: Option<&serde_json::Value>,
    ) -> rmcp::ErrorData {
        Self::stamp_runner_memory_review_error(
            Self::stamp_post_tool_review_error(error, runner_slug, tool, correlation),
            runner_slug,
        )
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

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let tool_name = request.name.as_ref().to_owned();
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
            let correlation_value = correlation
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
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
        result.map_err(|error| {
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
        assert!(meta.contains_key("developer/runnerMemoryReview"));
        assert!(
            review["turn_close_action"]
                .as_str()
                .is_some_and(|text| text.contains("current turn/interaction is finished"))
        );
        assert!(review["turn_close_action"].as_str().is_some_and(|text| {
            text.contains("Project/repository/Shrimp work may remain unfinished")
        }));
        assert!(encoded["content"].as_array().unwrap().iter().any(|item| {
            item["text"]
                .as_str()
                .is_some_and(|text| text.contains("Post-tool review"))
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
        assert_eq!(data["developer/runnerMemoryReview"]["runner"], "runner-a");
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
                    "work_title":"Capture propagation"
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
        let expected_owner = <sha2::Sha256 as sha2::Digest>::digest(host_session.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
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
                    "work_session": work_session.clone(),
                    "tool": "manage_execution",
                    "arguments": {
                        "action": "run",
                        "command": "Write-Output non-tasks-ok",
                        "idempotency_key": "non-tasks-can-start"
                    },
                    "handoff": {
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
                        "work_session": work_session,
                        "tool": "manage_execution",
                        "arguments": {
                            "action": "wait",
                            "operation_ref": format!("job:{job_id}"),
                            "timeout_secs": 10
                        },
                        "handoff": {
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
                "manage_workspaces",
                "open_repository",
                "query_history",
                "read_log_item",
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
