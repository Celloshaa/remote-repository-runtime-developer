# Developer Architecture

This document describes the current product architecture. Historical standalone Linux, Termux, Android, universal-installer, and cross-platform promotion architectures are not supported and are not retained.

## 1. Product boundary

Developer is one Windows product.

- `Developer.exe` is the sole public executable and startup authority.
- `DeveloperSetup.exe` is the sole installable release artifact.
- Runner is an internal supervised component.
- Desktop is part of the Windows product and owns user-facing local control.
- Edge is the public Cloudflare boundary.
- `repository-setup.exe` is an internal Windows bootstrap/onboarding helper with exactly two commands.
- There is no Linux, Termux, or Android product variant.

WSL 2 is an execution environment selected from the Windows product. It does not create a second product/runtime authority.

## 2. Single resource authority

Developer-managed physical paths are resolved by one Installation/Resource/Component Resolver.

Each resolved resource carries:

- logical identity;
- management class;
- concrete physical path;
- optional version/integrity/compatibility metadata;
- explicit authority metadata.

Developer, Desktop, Runner, Browser, Cloudflared, Shrimp, Node, GitNexus, managed jobs and components do not independently synthesize physical paths.

System-managed resources are explicit exceptions, not fallbacks.

## 3. Startup architecture

Installer/bootstrap writes explicit package/config/startup authority.

`Developer.exe`:

1. resolves the active installation/resources;
2. validates required release/integrity metadata;
3. starts Desktop/product services;
4. launches and supervises the internal Runner;
5. provides recovery/restart through the product control plane.

Runner does not independently discover itself from executable siblings, AppData, Temp, Run keys, or package-root guesses.

## 4. Repository and lease architecture

Repository registration is owner-controlled.

Opening a repository resolves one canonical repository and creates one immutable lease snapshot. The snapshot contains the exact:

- repository identity/path;
- execution target;
- provider/catalog configuration;
- resource bindings;
- relevant runtime configuration.

Required initialization failure rejects the open. No partial lease is published.

A live lease does not mutate when later settings change; a later lease sees the new state.

## 5. Execution target architecture

A repository lease selects exactly one execution target:

- native Windows; or
- one explicit WSL 2 distribution.

Native Windows uses Windows process/path/filesystem semantics.

WSL execution is launched through Windows-owned `wsl.exe` integration. The selected distribution is exact and must be installed as WSL 2. Paths are translated with provider-native mechanisms such as `wslpath`; Developer does not synthesize mount paths.

Durable jobs persist the resolved target. Changing settings cannot migrate a running job.

WSL helper bytes packaged under the Windows installation are internal component resources. They are not a Linux release artifact and have no independent installation lifecycle.

## 6. Platform primitives

Host process, job, filesystem-observation, locking and shell ownership semantics are implemented by the host platform layer.

On Windows this includes native Windows process ownership, Job Objects, directory observation and locking primitives.

WSL child execution remains owned from the Windows side and must not require a persistent Linux Developer daemon or systemd service.

## 7. Workspace architecture

Workspace is the semantic execution boundary.

A Work Session belongs to exactly one Workspace:

- Repository Workspace; or
- durable Ephemeral Workspace.

Workspace-owned state includes:

- Activity;
- Journal;
- Plan projection;
- executions;
- logs;
- resume/continuity state.

Workspace promotion is explicit, owner-authorized and transactional. Failed promotion leaves the original Workspace intact.

No last-repository fallback, fake Project, or automatic Git initialization is allowed.

## 8. Activity architecture

Activity has one authoritative journal and one live transport.

The Runner owns Activity production/journaling. Live delivery flows through the existing Edge/Desktop trust boundaries without polling and without a second history authority.

Revision-based resume must not duplicate snapshots/events.

Recovery may repair only provably incomplete trailing journal records. Interior corruption remains visible/detectable.

Repository history is authoritative in the existing repository-scoped SQLite store. Each repository has independent Conversations containing ordered Turns and lazy evidence. ChatGPT request metadata (`openai/session`, subject and organization), partitioned by the verified Edge subject when present, resolves a durable Conversation binding. Raw correlation identifiers are not stored. These hints confer no authorization. Generic hosts explicitly resume by `conversation_id`; omission creates a new Conversation.

Lease/work execution ownership is temporary. Closing a lease or finalizing a Turn never rotates the durable Conversation. The model supplies the exact current user prompt at `open_repository`; an interaction ID identifies retries, never a Conversation, and prompt similarity is never an identity rule. `invoke` requires the active `turn_id`. `finalize_turn` records immutable semantic final state without releasing the lease; `close_repository` releases ownership and may finalize unfinished work. New turns atomically classify unfinished predecessors. Only invoked requests can be recorded: MCP supplies neither every chat message nor an automatic final-answer callback.

Conversation lists and Turn headers are paginated descriptors. Prompt, logs, artifacts and final state can be selected independently. Header metadata contains counts and a bounded prompt preview, never full evidence. The UI reads this authority and retains no durable history of its own. An explicitly supplied Handoff hash suppresses only an exactly matching body already held by that client.

## 9. Planning and learning authority

Shrimp is the sole persisted implementation-plan authority.

Learning uses one store with explicit global/project scope. Neither UI nor setup creates a second planning or learning database.

## 10. Provider architecture

The Runner owns provider discovery/execution for repository work.

Local provider execution is bound explicitly to either:

- repository execution target; or
- host/system target where the provider contract requires it.

Remote HTTP providers are host-independent.

Provider configuration, credentials and membership are separate authorities. Secret values do not enter ordinary runtime snapshots, Activity, logs, or non-secret config files.

## 11. Remote access architecture

Cloudflare Edge is stateless with respect to repository execution authority.

Cloudflare onboarding provisions:

- Worker;
- exact public origin;
- Tunnel;
- DNS;
- Access configuration;
- exact Runner mappings.

Cloudflare Access authorization/session behavior is separate from MCP OAuth grant/token lifecycle.

ConnectionProfile identity is exact across issuer, resource/public origin and OAuth client identity. A failure/revocation for one profile does not invalidate unrelated profiles.

## 12. Browser architecture

Browser is an optional Windows-product capability.

Developer owns only the narrow browser launch/attach/resource boundary. The browser profile is persistent and separate from the user's ordinary browser profile.

Normal managed pages use the selected persistent profile and Runner-configured manual proxy. Explicit owner-requested direct pages use isolated direct contexts. Attaching verifies the existing Chrome process's profile and launch/network arguments; a mismatch requires a managed Browser restart before navigation, without a direct fallback. Page handles remain Work-Session owned. Chrome/CDP availability, page loss/crash and navigation failures are distinct from Runner health; reattachment invalidates stale raw handles explicitly. Authentication completion still requires real managed-browser acceptance.

When WSLg is selected, Browser resources/processes may be inside the selected WSL environment while remaining a Windows Developer capability. This does not create a Linux product/runtime authority.

## 13. Desktop and UI architecture

Desktop is the native Windows owner-control surface.

The web/owner UI and Desktop project the same authoritative product state; they do not persist a second copy of repository, plan, Activity, execution or connection authority.

Repository workspace navigation is explicit. Switching context clears/invalidates stale repository-derived projections and late responses from a previous context.

## 14. Build and release architecture

Rust `xtask` owns source/Contract/static verification and the Windows Edge/onboarding helper build.

`desktop/packaging/Build-WindowsRelease.ps1` is the sole installable-package builder.

There is no universal package builder and no release target matrix spanning Linux/Android.

Current Windows target authority:

```text
x86_64-pc-windows-msvc
```

Additional Windows MSVC targets may be conditional/future product targets, but unsupported platforms cannot be smuggled in as compatibility targets.

Colab is source-check-only.

## 15. Deployment architecture

A candidate is staged side-by-side and validated before cutover.

Relocation tests independently vary Developer-managed roots to prove no stale physical-path authority.

Final deployment is a minimal atomic switch with prevalidated rollback. Source verification, package verification and live/production acceptance are separate claims.

Repository history is accessible through bounded keyset pages across all Conversations with `query_history(scope=repository)`. An explicit `view` selects prompts, logs, artifacts or final states; each Turn retains its Conversation ID, date and evidence continuation cursors. Header reads project only the existing 240-character prompt preview in SQLite, and selected evidence queries omit unrelated prompt/metadata bodies. Finalization retains the existing bounded Git status/diff-stat representation before and after work; full diffs stay explicit file/Git retrievals. Handoff remains the single repository snapshot, while documents and artifact bodies remain in their existing file/artifact authorities.

The owner Console starts with Turn headers and fetches only the selected evidence tab, with a loading indicator. Loaded evidence is retained during header refreshes. Live log observation is attached only while the current Turn's logs tab is open. MCP, Skill/plugin packages and optional component membership remain Runner-global; repository execution binding controls where a provider executes, never where it is installed or enabled. Existing leases retain their immutable global capability snapshot.

Runner-global `manage_skills` and `manage_components` are public controls beside `manage_mcp`, without Project/lease arguments. The old leased Skill management/preflight dispatcher is removed; repository readiness remains a separate concern. Component HTTP/UI and MCP control share `component_operation`, preserving existing mutation locks, artifact reuse and active-use/core/baseline safeguards.
