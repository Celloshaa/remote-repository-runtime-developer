# Agent Entry Point — Remote Repository Runtime

Status: CURRENT DESIGN — release/installation approval is verification-gated
Date: 2026-10-12
Canonical source: GitHub repository `Celloshaa/remote-repository-runtime-developer`
Current release version: read `release.toml`; historical release labels are evidence only

## Mandatory authority order

Before implementation, review, debugging, build, packaging, installation, deployment or architecture change, read:

1. explicit owner-approved behavior in the current conversation/task;
2. `CONTRACT.json` — wire schemas, tool order, errors and observable MCP semantics;
3. `LIFECYCLE.md` — build/install/update/runtime ordering;
4. `ARCHITECTURE.md` — boundaries, state ownership, topology and rationale;
5. `ARCHITECTURE_GOVERNANCE.md` and `ARCHITECTURE_PURIFICATION_PROMPT.md` — change discipline;
6. `VERIFICATION.md` and `EVIDENCE.md` — independent oracles and observed evidence;
7. Shrimp Task Manager state, when a new owner-authorized implementation task exists, is the sole project task-planning authority. Canonical `main` intentionally persists no active plan or handoff; start a fresh Shrimp plan from the current owner request and current authorities when new work begins.

Tests, generated output, snapshots, comments, old manual plans and old handoffs are evidence only and never override the authorities above.

## Runtime instruction surfaces

Developer does not control the agent loop and does not append continuation/recovery/retry/success prose to tool results.

`server/discover.instructions` contains only compact product-usage instructions needed to use the public surface correctly. `open_repository.instructions` always contains the release-embedded mandatory engineering constitution plus configured Project instructions. Detailed engineering-workflow references are universally available on demand without optional skill membership. Tool results preserve the called Runner/child MCP `content`, `structuredContent` and `isError` semantics.

`manage_learning` is explicit operational memory. Its only actions are `list`, `search`, `record-or-update`, and `forget`. Developer does not auto-inject learnings, hidden playbooks, promoted rules, RAG/vector results, or failure-specific continuation prompts.

## Concurrency and long-running execution

Use direct `shell` only for genuinely bounded commands. Use `manage_execution` when a command needs a request-independent durable job handle.

Each accepted `manage_execution run` creates its own `job_id`, state/result/cancel files and authoritative `host.log`. Multiple independent jobs in the same repository may overlap; there is no repository-global job slot, queue, semaphore, retry framework, watchdog or product-defined concurrency count. `status`, `wait`, `output` and `stop` address exact job IDs. A caller-supplied timeout is an explicit caller control; omission adds no Developer job deadline.

Ordinary foreground invokes use request-scoped cancellation. Repository transitions such as close may reject while real foreground or managed work is active, using only the smallest shared-state boundary required for correctness.

## Source and release discipline

- GitHub canonical history is durable source/release lineage; a numeric version or separate worktree never establishes authority.
- Two independently dirty product source trees are prohibited.
- A release is produced from one clean committed source snapshot and built exactly once.
- Versioning follows Semantic Versioning 2.0.0 and `release.toml` is the current version source.
- Rust `cargo xtask` is the only top-level build/check/package/verify/promotion workflow.
- Generated contract types, UI dist, Worker bundle, setup payload and release metadata are derived output, never source authority.
- Current development-machine toolchain is already installed globally: Node.js 24.18.1, npm/npx 11.16.0, pnpm 11.21.0, Corepack 0.35.0, MCP Inspector 2.7.0 via `/usr/local/bin`, and Rust 1.96.1 via rustup; do not re-diagnose or reinstall these unless an actual command fails.
- For an owner-scoped x86-only release, target-scoped packaging MUST exclude ARM/mobile from the critical path and destination promotion MUST consume the exact already-verified artifact without rebuilding.
- Colab implementation/auth/package plumbing remains present, but this release defaults to local Windows/WSL execution and introduces no Edge/global Colab selector or automatic offload policy.

## Product invariants

- MCP revision is exactly `2026-07-28` for the current product surface; do not add a positive legacy runtime/protocol compatibility path.
- Edge public-root catalog is exactly six tools in order: `manage_runners`, `manage_projects`, `open_repository`, `get_logs`, `invoke`, `close_repository`.
- Managed/local Runner public catalog is exactly four tools in order: `manage_projects`, `open_repository`, `invoke`, `close_repository`.
- Before a lease exists, public calls that need a Runner carry the explicit Runner slug. Edge validates/consumes that routing field. There is no `active_slug`, Control state, server-global selection, routing database or fallback Runner.
- `manage_runners list` is read-only `RUNNERS` inventory; `diagnose_runner` is a read-only protocol/transport diagnosis.
- After `open_repository`, `invoke` and `close_repository` route only from the Runner-bound lease. Reopening the same live canonical repository returns that live lease.
- The Worker is stateless application routing plus the single `/r` owner UI. `/r/_runners` is read-only inventory; browser Runner selection is tab-local. `/r/<slug>` is managed MCP POST transport, not another UI.
- Runner is rmcp-native. It owns direct tools `shell`, `write`, `edit`, `load_skill`, `manage_execution`, `manage_learning`, `verify_engineering`, `manage_credentials`, `manage_skills`, and `gitnexus_readiness`, and starts configured child MCP servers directly over stdio or Streamable HTTP. The owner Activity journal contains allowlisted invocation metadata, outside public MCP discovery; Shrimp and managed-job output retain their distinct authorities. There is no Goose runtime, provider loop, Agent, ExtensionManager, Workbench, replay executor or duplicate task/output store.
- `runtime.json` is the project/server/skill configuration authority. Child tool filtering is opt-in and requires an explicit current reason; native child capability is otherwise preserved.
- Shrimp is the sole persistent task-state authority for this Developer repository; the model plans. Shrimp-generated state is changed only through Shrimp tools.
- Learning is reusable operational memory only and is not planning/policy injection.
- Git is code/history authority; Shrimp is task/decision-state authority; managed job state/`host.log` is long-execution authority.
- Child/native tool results pass through `invoke` without semantic rewriting. Developer-owned validation/control failures remain Developer-owned structured tool errors.
- Client disconnect/request cancellation must terminate request-owned process trees. Long managed jobs are deliberately request-independent and are stopped only through their explicit job lifecycle.

## Cloudflare/MCP cancellation invariant

MCP Streamable HTTP cancellation follows the protocol: client disconnect cancels that request. Edge relies on Cloudflare's official incoming-request signal passthrough to propagate cancellation to its Runner `fetch()` subrequest. Do not replace this with a guessed request/turn timeout or a parallel cancellation protocol.

## Credential authority invariant

- Central GitHub and Cloudflare credentials are owner-managed, long-lived, preserve-by-default authorities.
- No model, agent, setup/update/recovery path or ordinary implementation task may create, rotate, replace, revoke, delete, attenuate permissions, add/shorten expiry or add IP restrictions unless the owner explicitly requests that credential mutation in the current task.
- Historical scripts, caches and copied tokens are never credential authority.
- Raw credentials must never be printed, committed, written to planning/handoff/log files, or exposed through diagnostics.
- Future permission-catalog drift is diagnostic input for owner review, not authorization for autonomous credential mutation.

## Update-in-place invariant

A newer supported release updates the selected existing instance rather than recreating it. Normal update preserves instance/slug/origins/Worker/Tunnel/listener/services, stored credentials unless explicitly replaced by the owner, setup-owned `RUNNERS`, `runtime.json` project/server/skill state, Developer learning, and repository files. Release-owned binaries/modules/UI/service templates/current setup metadata may change. Live leases are ephemeral and may end across Runner restart.

Setup-time forward migration may touch only setup-owned persisted state needed to preserve the installation. It must converge to one current schema; downgrade is rejected before mutation.

## Change rules

Every new element requires a present consumer, source of truth, lifecycle owner, observable behavior and verification method. Prefer direct implementation and deletion of superseded paths over compatibility layers or parallel systems.

Never add generic retry/failover/reaper/registry/background-update infrastructure, arbitrary timeout/result/concurrency caps, or hidden agent-control guidance without a separately verified present requirement or binding external contract.

Do not claim implementation/release approval until every mandatory current gate in `VERIFICATION.md` passes on the exact committed source/package/deployment being claimed.
