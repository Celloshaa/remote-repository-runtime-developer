# Native MCP integration decision

Status: current rmcp-native architecture; supersedes the historical V16 Goose decision.

Developer uses pinned rmcp 3.5.0 for inbound MCP and configured child stdio or remote Streamable HTTP MCP. The host owns inference and planning; Developer directly dispatches the validated immutable lease catalog. There is no Goose provider/runtime, ExtensionManager, generic lifecycle-hook framework, execution permission state machine or second planner.

runtime.json owns Project/server/Skill membership. Required child initialization and tools/list must succeed before publication. Child/native content, structuredContent and isError pass through unchanged. Developer validation errors use the existing structured boundary. Client cancellation remains request-scoped; durable managed executions retain their explicit job lifecycle.

Remote provider secrets use Vault credential identities in http_header_credentials or env_credentials. Vault metadata points to private owner files; discovery returns metadata, never values. Existing owner credential files remain their value authority and are never copied or rotated by registration. No token-management API is introduced. The existing local filesystem trust boundary does not hide secrets from authorized shell execution.

Verification uses focused Runner tests, native remote MCP smoke, exact result/cancellation tests and existing xtask source/package gates. GitNexus and LSP remain complementary evidence tools; Shrimp remains sole live task state. No hooks are added merely to satisfy a historical document.
## Desktop host boundary

Phase 11 adds an unpackaged WinUI 3 owner shell around the existing rmcp-native Developer architecture. The shell is not a second MCP host and does not own repository/runtime state.

- Shared owner HTTP/MCP requests retain the existing `/r/...` contract and are relayed only to the configured loopback Runner for the exact current instance.
- Native-only actions use an explicit versioned WebView2 message allowlist and the existing DPAPI-authenticated per-instance Agent named pipe.
- No generic WebView host object, second planner, second runtime registry, duplicate health store or duplicate credential authority is introduced.
- Windows/WSL repository paths selected by the native FolderPicker remain provider-native inputs. Existing Runner canonicalization and `wslpath` handling remain authoritative.
- The central GitHub Worker secret remains Online-owned. Desktop does not create a local duplicate.
- Packaging, signing, runtime/framework materialization, service registration, upgrade and final cutover remain Phase 12 concerns.
