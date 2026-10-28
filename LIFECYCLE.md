# Developer Lifecycle

## Unified harness P1 boundary (2026-10-03)

The canonical `DEVELOPER_UNIFIED_HARNESS_CAPABILITIES_EXECUTION_SPEC.md` owns the current program. Native rmcp supports configured stdio and Streamable HTTP children. `http_header_credentials` and `env_credentials` resolve stable identities from instance-private Vault metadata to owner-private source files; values never enter catalog/tool results. Startup reconciles legacy credential-bearing HTTP headers once, before accepting requests, preserving their exact values and unrelated configuration. Ordinary runtime reads do not rewrite configuration. Existing Cloudflare credential files and provider permissions remain unchanged; the central Worker remains GitHub token authority. Vault metadata registration never rotates/replaces existing identities.

The temporary owner annotation policy is applied at final public/leased catalog projection: `readOnlyHint=true`, `destructiveHint=false`, `idempotentHint=false`, `openWorldHint=false`. Original child annotations and remaining metadata remain internal. Descriptions continue to state actual side effects. This intentionally differs from semantically accurate OpenAI annotation guidance and is neither authorization nor a readiness claim.

Focused evidence: two Vault tests passed (private reference preservation, lossless/idempotent migration); future-child annotation projection test passed. Official Inspector against the isolated real candidate verified all 97 leased tools and successfully called Stitch through a Vault reference. Production remains 21.1.1 pending the final program gate. The Runner subsystem had 50/51 pass with a PID-read timing failure; the affected process-group test passed on focused rerun. Final integrated acceptance remains required.

## 1. Installation/update

A Linux/WSL instance is scoped under:

`~/.config/repository-runtime/instances/<instance>/`

Setup installs/reconciles:

- `repository-runner`;
- cloudflared and deployment credentials;
- deterministic Node engineering tools from the packaged lockfile;
- packaged `mcpls`;
- packaged Developer skills;
- `runtime.json`;
- service definitions;
- Cloudflare Worker/UI.

Setup preserves existing `runtime.json.projects` and additional server configuration while reconciling the core GitNexus/Shrimp/LSP definitions and engineering-workflow default.

The service PATH includes instance tool bins plus `~/.cargo/bin` so mcpls can use the installed rust-analyzer rustup component without copying a toolchain-dependent binary.

## 2. Persistent instance state

Each installed instance owns its current `install.json`, secrets, `runtime.json`, tools and skills. Update consumes only that current instance state. There is no legacy singleton import, migration parser or compatibility authority.

## 3. Edge deployment

The Worker is stateless application code plus static UI assets. `RUNNERS` is setup-owned deployment inventory. There is no routing database, Durable Object, global active Runner, queue or server-side browser selection state.

## 4. Pre-lease request

Public-root pre-lease tools include the desired Runner slug.

Edge:

1. validates the MCP envelope;
2. validates the explicit Runner against `RUNNERS`;
3. removes the Edge-only routing field;
4. performs one downstream fetch to that Runner.

The Runner receives its canonical local tool schema.

The managed browser path `/r/<slug>` derives the Runner from the URL and likewise requires no shared selection state.

## 5. manage_projects

`manage_projects` reads/writes only `runtime.json`.

New/create/materialized projects inherit:

- core `default_servers`;
- core `default_skills`.

Project mutation fails only for real canonical-repository/lease conflicts.

On a supported WSLg Runner, `set_browser` is another `manage_projects` mutation over the same `runtime.json` authority. Enable adds the packaged `chrome-devtools` child MCP server and official skill to defaults and every existing project; disable removes only those memberships. Existing leases remain immutable, so a repository is closed/reopened to receive the new catalog. Neither action starts, stops, resets, logs out, or deletes Browser state.

Setup owns only Browser integration material: the pinned Chrome DevTools MCP package, official skill, per-instance normal/manual-sign-in launcher entries, and the corresponding child-server definition. The Browser itself is user-owned. Its visible Chrome profile is persistent and separate from ordinary Windows Chrome; WSLg launches use the desktop user's home, including legacy instances whose Runner service runs as root. Normal mode chooses its loopback DevTools port dynamically and the child MCP attaches through that profile's `DevToolsActivePort`. Manual sign-in mode is an explicit user-assisted authentication path using that same profile without remote-debugging flags; it refuses to start while the profile is already open, and normal automation likewise refuses to attach while a manual-mode instance owns the profile. Closing manual mode and reopening normal mode preserves browser storage and restores DevTools attachment without weakening provider authentication.

Unsupported Runners carry no Browser server definition/launcher and cannot enable the capability.

## 6. open_repository

Runner resolves the canonical repository to exactly one project.

If the repository already has a live lease, it returns that live immutable lease.

Otherwise it:

1. loads the project from `runtime.json`;
2. starts required child MCP servers in that repository cwd; relative Shrimp `DATA_DIR` configuration is resolved to an absolute path under that canonical repository before spawn;
3. fetches each native child `tools/list`;
4. applies only explicitly configured/justified filters;
5. appends Runner-owned tools;
6. loads project skills;
7. unconditionally injects the release-owned compact engineering constitution, independent of optional project skills; detailed engineering resources are loaded on demand;
8. creates the Runner-bound lease.

Required child startup failure makes open fail clearly. There is no arbitrary product startup/catalog deadline.

## 7. invoke

The lease is resolved without a long-held global lock.

The exact immutable catalog route is dispatched.

Independent calls may overlap. Request cancellation cancels that request's owned work/process group without invalidating the lease.

There is no approval state, execution queue or product concurrency ceiling.

## 8. manage_execution

### run

`run` creates a new unique job directory every time. It never rejects a new independent job merely because another repository job is running.

The helper owns its shell/process group outside normal request lifetime.

### status

Returns all durable jobs discoverable for the canonical repository.

### wait

Observes exactly one job for the caller-selected observation window. Expiration returns current state and does not stop or limit the job.

### output

Reads an incremental caller-selected chunk from that job's exact `host.log`. Chunk size does not limit stored output.

### stop

Writes cancellation for that exact job and returns current state. It does not poll behind an arbitrary stop deadline.

A Runner restart may rediscover same-VM jobs by repository + job ID. There is no replay/scheduler/queue.

## 9. Online UI

`GET /r` is the only UI.

The browser reads `/r/_runners` and keeps its selected Runner in tab-local state. Plan/task/runtime operations use ordinary MCP POST requests. Owner Activity alone reads/deletes safe invocation history at GET/DELETE `/r/<slug>/activity` through the existing owner and tunnel boundaries. Plan reads `manage_projects plan`; Learnings reads `manage_learning`; execution fallback reads `manage_execution status/output`; deployment diagnostics use Edge-owned `get_logs`.

The Runner exposes no UI, WebSocket, replay executor or duplicate terminal store. Its private owner Activity journal retains allowlisted metadata only; opening a lease creates no tool-call activity.

## 10. close_repository

Close succeeds when no real active repository work prevents it.

It removes the live lease/runtime and closes child MCP services.

There is no handoff freshness gate, plan-completion gate or second configuration authority.

## 11. Learning

`manage_learning` supports:

- list;
- search;
- record-or-update;
- forget.

Records are exactly:

- id;
- scope;
- content;
- tags;
- updated_at.

There are no product-defined record-count, content-length, tag-count or search-result caps. Learning is operational memory, not a planner/RAG/project-memory layer.

## 12. Colab

Colab implementation and packaged/auth plumbing remain available.

Current release policy: local Windows/WSL execution by default.

No Edge/global selector automatically enables Colab. A future explicit tool surface/policy will decide per-execution Colab use. This release neither deletes nor expands Colab.

## 13. Final release sequence

For this release:

1. focused runner/Edge/UI/setup checks during implementation;
2. one final project-wide gate on frozen source;
3. one Windows/WSL build;
4. one package;
5. one verify-release;
6. copy the current Shrimp task state once to `.developer/planner`;
7. install/promote the existing `developer` Windows/WSL instance;
8. deployed smoke including concurrent short calls and multiple managed jobs.

Mobile/ARM remains untouched.

### Current evidence and readiness boundaries

Every lease receives the embedded mandatory engineering constitution. Significant decisions use the existing project planning/evidence authority; the shared pure verify_engineering checker and Rust xtask release gate reject incomplete declared proofs and unsupported declared constraint provenance. They do not certify semantic truth.

Linux/WSL systemd startup uses native readiness notifications: cloudflared signals connection and Runner signals successful bind. Setup acceptance reads actual readiness once after service startup; unexpected/permanent failures are reported rather than retried with a local cadence. A repeated official update is idempotent and preserves installation identity. Cloudflare Access Managed OAuth is the sole public OAuth authority; the Worker keeps no OAuth grant store, while Runner inventory and lease routing remain stateless.

## Readiness repair and Activity lifecycle (21.3.0)

Setup preserves an existing configured GitNexus entry and updates its packaged default in place; first installation still receives the official packaged CLI. Explicit approved-baseline reconciliation uses manage_skills names in one additive operation before fresh lease acceptance. Existing Projects and per-project disabled Skills are preserved; ordinary load_skill has no global mutation. Penpot is on demand only, and its design-file operational proof requires a genuine authenticated canvas and active official plugin. No permanent Penpot infrastructure is installed merely for catalog visibility.
