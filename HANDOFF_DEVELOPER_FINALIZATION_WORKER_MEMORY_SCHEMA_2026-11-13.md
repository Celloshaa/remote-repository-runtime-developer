# HANDOFF — Developer 8.0.13 finalization, Worker/Workers AI audit, Runner Memory and schema surface

Date: 2026-11-13
Repository: D:\Developer\Repositories\p3b-v7
Task authority: **Shrimp only**. This handoff is onboarding/evidence, not a second task authority.

## 0. Why this handoff exists

The owner explicitly stopped the current chat and requested a clean continuation in a new chat.

The next chat MUST read BOTH root handoffs completely before doing any implementation:

1. `HANDOFF_DEVELOPER_BROWSER_REMEDIATION_2026-11-13.md`
2. `HANDOFF_DEVELOPER_FINALIZATION_WORKER_MEMORY_SCHEMA_2026-11-13.md` (this file)

The older Browser handoff contains the original Browser failure history, architecture constraints, and mandatory Browser acceptance matrix. Its source snapshot is old, but its owner requirements/regression cases remain binding.

This new handoff records the **current live state**, which is substantially newer than the Browser handoff and newer than the earlier Phase 1 summary.

Do not rely on conversational memory. Re-open the repository with Developer and verify live state first.

---

## 1. Mandatory onboarding sequence for the next chat

Use **Developer only** for this repository.

Before any mutation:

1. Open exactly `D:\Developer\Repositories\p3b-v7`.
2. Read `HANDOFF_DEVELOPER_BROWSER_REMEDIATION_2026-11-13.md` completely.
3. Read this file completely.
4. Read the current Shrimp dashboard and the full detail of task:
   `34ff26c7-0c7e-40f4-96fd-dcf8285a3b5c`.
5. Verify live:
   - `git status --short --branch`
   - HEAD and recent commits
   - `release.toml`
   - installed D8 `/version`
   - existing 8.0.13 build artifacts/logs
   - whether `D:\Developer-8.0.13-USB-FINAL` exists
   - latest managed execution statuses
6. Treat the dirty working tree as user work. Preserve it.
7. Do NOT create another plan/TODO/handoff authority. Shrimp remains the only plan authority.
8. Do NOT build/install/package before the first report requested below.

### First action after onboarding: REPORT ONLY

The first response in the new chat must be an evidence-based report, with **no source mutation yet**, covering:

### Report A — Current Worker role in the whole architecture

Explain from source/runtime evidence:

- what the Cloudflare Worker/Edge currently does;
- what it does NOT own;
- whether any Worker role is unnecessary, duplicative, state-duplicating, or architecturally problematic;
- whether the Worker can be simplified/optimized according to current MCP/Cloudflare/OpenAI patterns;
- whether Activity receipts, public Control MCP, owner API proxying, or any other Edge role duplicates Runner authority;
- whether any history/memory is duplicated in the Worker;
- whether Workers AI / Vectorize should remain called directly by Runner or move behind Worker, and why.

Do not speculate. Distinguish current evidence from recommendations.

### Report B — How far the final 8.0.13 release has progressed

Report:

- completed source architecture work;
- current dirty work;
- exact blocker(s);
- source version;
- installed version;
- build/package/install state;
- live acceptance still missing;
- USB-final state;
- Browser/terminal/tasks/memory/schema status.

### Report C — Current Shrimp plan

Report:

- whether the requested plan is already registered;
- exact task IDs/statuses;
- which requests are already included in current Phase 2;
- whether anything from the owner's current requirements is missing from Shrimp.

Do not create a new plan unless the existing task genuinely fails to cover a requirement; prefer updating the existing Phase 2 task if necessary.

### Report D — All current workstreams

Give a compact status matrix for:

- MCP Tasks / long-running same-turn behavior;
- Worker/Edge architecture;
- high-level public capability schema;
- Runner Memory;
- Workers AI / embeddings / Vectorize / account fallback;
- Browser;
- existing Windows terminal/Codex control;
- release/install/live stress/USB.

After these reports, stop and wait for the owner's instruction to continue/finalize.

---

## 2. Current live repository state at handoff creation

Direct live evidence from Developer:

- Branch: `main...origin/main [ahead 3]`
- HEAD: `4e475bd176bfb63b77edc31458cacfd8b758ca79`
- Recent commits:
  - `4e475bd security: patch terminal Hono dependencies`
  - `b97dbf4 release: finalize 8.0.13 tasks-only long work`
  - `a62ef57 perf: bound retained history and observer work`
- `release.toml` source version: **8.0.13**
- Chrome DevTools MCP source pin:
  - release: **1.12.0**
  - commit: `af2834411a564d366f9cab63efb046d9084f4dba`

### Installed product is still 8.0.12

Live installed Runner process:

`C:\Program Files\Developer D8\repository-runner.exe serve --config-dir C:\Users\arsha\AppData\Local\DeveloperD8\instance`

Installed loopback `/version` returned:

```json
{
  "contract_sha256": "1ec1dbe18696e78a60ab82d14cf0344315489fbb8fe98de98969c35efaa86ab2",
  "mcp_revision": "2026-07-28",
  "release_version": "8.0.12"
}
```

Therefore source 8.0.13 and installed 8.0.12 MUST NOT be conflated.

### Current dirty working tree

At handoff creation:

```text
 M CONTRACT.json
 M Cargo.toml
 M edge/src/contract.ts
 M edge/src/control-mcp.ts
 M edge/src/routing.ts
 M edge/src/worker.ts
 M runner/src/activity.rs
 M runner/src/contract.rs
 D runner/src/learning.rs
 M runner/src/main.rs
 M runner/src/mcp_server.rs
 M runner/src/native.rs
 M runner/src/retrieval.rs
 M runner/src/runtime.rs
 M runner/src/server.rs
 D ui/src/api/learnings.ts
 M ui/src/app/store.ts
 M ui/src/components/Header.tsx
 M ui/src/components/Navigation.tsx
 D ui/src/features/learnings/LearningsPanel.tsx
 D ui/src/features/learnings/learnings.css
 M ui/src/pages/ManagePage.tsx
 M ui/src/types/contract.ts
 M xtask/src/contract_codegen.rs
 M xtask/src/gates.rs
?? runner/src/runner_memory.rs
?? ui/src/api/memory.ts
?? ui/src/features/memory/
```

These changes are the in-progress **high-level capability surface + Runner Memory / Workers AI redesign**. Preserve them.

---

## 3. Current Shrimp authority

Live Shrimp dashboard:

- completed: 1
- in_progress: 1
- pending: 0
- blocked: 0

### Completed

`dc13103c-f32c-4f85-9769-7ae5e120ad7d`

**Phase 1 — runtime, Browser, terminal control, source acceptance**

This task completed the main runtime/Browser/terminal source work described later and in the older Browser handoff.

### Current in-progress authority

`34ff26c7-0c7e-40f4-96fd-dcf8285a3b5c`

**Phase 2 — 8.0.13 release, install, live stress, USB final**

Current task description already includes:

- MCP Tasks as the long-work lifecycle;
- high-level capability/schema refresh;
- replacement of generic learning with Runner-scoped operational memory;
- Runner identity as mandatory memory ownership boundary;
- no automatic global memory writes;
- search Runner Memory before machine-specific rediscovery;
- centralized post-tool-call Runner Memory review prompt;
- model-judged explicit writes;
- canonical source gates;
- signed build/install;
- >125s live Tasks acceptance;
- Browser/terminal/UI/resource stress;
- final USB.

Do not split this into a new parallel plan unless evidence demands it. The owner explicitly requested a maximum of two execution phases and Phase 2 is already the active authority.

---

## 4. Phase 1 work already completed — do not redo from scratch

Phase 1 was previously source-accepted and marked completed.

### MCP / long-running work work

Earlier work:

- public MCP Tasks support was added;
- durable host jobs remain the execution truth;
- task routing/subscriptions were implemented;
- long jobs are not supposed to be ordinary short shell work;
- the old ~125 second cancellation behavior was repeatedly reproduced on installed 8.0.12;
- source 8.0.13 subsequently moved to a **Tasks-only deferred long-work contract**.

Current dirty/source contract must be inspected before changing this again.

### Browser

Phase 1 implemented the intended Developer Browser architecture direction:

- one Developer-owned Chrome;
- persistent Developer profile;
- fixed loopback CDP endpoint;
- explicit DIRECT networking;
- no per-agent browser or per-agent port;
- Work Session-specific chrome-devtools client/page state;
- page ownership isolation;
- bounded repair;
- typed stale-page recovery;
- model does not discover browser binary/profile/port in normal flow.

The older Browser handoff contains the original failure evidence and full mandatory regression matrix. Read it.

Final installed 8.0.13 Browser acceptance is still required after installation.

### Existing Windows terminals / Codex

A native `manage_terminal` capability was designed to access already-open Windows Console/ConPTY sessions:

- list;
- read;
- guarded send.

Safety design included:

- `terminal_ref` binds root PID + creation identity;
- `send_to` process guard required;
- wildcard target forbidden;
- process group revalidated immediately before send;
- no SendKeys/focus/resize/debugger/process injection.

The live Codex terminal was diagnosed read-only. Send was proven only on a disposable PowerShell terminal.

Final installed acceptance remains required.

---

## 5. Critical MCP Tasks / same-turn distinction

The owner clarified that the important requirement is **within the same assistant turn**:

> A model starts long work once; it should not have to know to poll/status/wait. It should remain informed and ultimately receive the terminal result during the same turn.

Do not confuse this with “remember the result next turn”.

### Current source 8.0.13 contract is Tasks-only for deferred run

Current dirty/generated `CONTRACT.json` says:

- `io.modelcontextprotocol/tasks` is advertised;
- long work MUST use `manage_execution` + MCP Tasks;
- host follows `pollIntervalMs` until terminal;
- `subscriptions/listen` may deliver state changes;
- **non-Tasks clients cannot start `manage_execution run`**.

Current `runner/src/mcp_server.rs::project_call_result` enforces:

- if a deferred operation projects to a Task and the client lacks Tasks capability, return `MISSING_REQUIRED_CLIENT_CAPABILITY`;
- it does not silently detach a non-Tasks long job.

This is reflected in commit:

`b97dbf4 release: finalize 8.0.13 tasks-only long work`

### Installed 8.0.12 is different

The currently installed 8.0.12 live descriptor still reports an older fallback policy:

- Tasks-capable clients get standard Task notifications;
- non-Tasks clients are attached to the durable job in the original `tools/call`;
- installed runtime config currently contains:
  - `liveness_secs = 30`
  - `non_tasks_wait_timeout_secs = 1800`
  - `child_call_timeout_secs = 1800`

Do not use installed 8.0.12 behavior as proof of current 8.0.13 source behavior.

### Required next-chat audit before final release

The owner previously asked to finalize this according to **official OpenAI documentation**, without trial-and-error and without weakening previous durability work.

The next chat must use current official OpenAI documentation plus the MCP specification to answer:

1. Does the actual ChatGPT MCP/Plugin host support MCP Tasks for this integration?
2. Does the host automatically observe a returned Task until terminal in the same assistant turn?
3. Does it honor `pollIntervalMs` and/or `subscriptions/listen` without model-authored polling?
4. What exactly can the server guarantee vs what is host-owned?
5. Is the current source Tasks-only contract correct for OpenAI, or must a standards-compatible synchronous fallback exist?
6. Whatever decision is made must preserve:
   - durable host job truth;
   - no job replay;
   - no request-bound cancellation of durable execution;
   - continuity/recovery for real disconnects;
   - no model-authored polling as a correctness requirement.

Do not weaken the existing implementation merely to make a smoke test pass.

---

## 6. Current high-level capability/schema redesign

The owner asked that fundamental Developer capabilities be visible without forcing a model to blindly search for them.

The goal is NOT to expose every child tool eagerly.

The goal is:

- a compact stable high-level capability map;
- aligned names/wording/categories;
- low-level/provider tools still lazy via `discover_tools` / `invoke`;
- models should know that Browser, Runner Memory, execution/tasks, terminals, files, code intelligence, Shrimp/task planning, skills, artifacts/integrations etc. exist.

### Current dirty implementation already has a public `capabilities` tool

Current `CONTRACT.json` description:

> High-level Developer capability map. Shows the stable capability categories models should know without blind search: Runner Memory, Browser, Execution & MCP Tasks, Terminals, Files, Code Intelligence, Task Planning/Shrimp, Skills, and Projects/Workspaces/Integrations. This is navigation only; detailed child tools remain lazy through discover_tools/invoke.

Current public tool order includes:

- `capabilities`
- `runner_memory`
- `manage_projects`
- `manage_artifacts`
- `manage_mcp`
- `manage_workspaces`
- `open_repository`
- `open_ephemeral_workspace`
- `invoke`
- `close_repository`

Public Edge additionally exposes control tools such as `manage_runners` / `get_logs` where appropriate.

The new chat must audit whether the taxonomy, naming and wording actually cover all essential high-level concepts cleanly without catalog bloat.

Especially check the owner's requested concepts:

- Browser;
- Runner Memory;
- Execution & MCP Tasks;
- Terminals;
- Files;
- Code Intelligence;
- Task Planning / Shrimp;
- Skills;
- Projects / Workspaces;
- MCP integrations;
- artifacts;
- credentials / owner-managed capabilities where appropriate.

Do not turn the public catalog into every low-level provider tool.

---

## 7. Generic learning is being replaced by Runner Memory

The owner requested a conceptual redesign, not just a rename.

### Binding owner intent

Operational knowledge should stop repeated trial-and-error on the same machine.

Example:

- first time a model discovers how to open a specific video app on this machine, it may need investigation;
- once verified, the durable procedure should be recorded;
- on future similar work, the model should search this Runner's memory first and immediately reuse the known procedure instead of rediscovering it.

### Scope rules

For now:

- memories are owned by one persistent Runner/machine;
- automatic/global memory is not allowed;
- no automatic global promotion;
- future global promotion may be an explicit owner/UI action, but is not part of automatic behavior;
- machine/Runner identity must be mandatory and unambiguous.

### Current dirty source

Old generic learning files are being removed:

- `runner/src/learning.rs` deleted;
- `ui/src/api/learnings.ts` deleted;
- `ui/src/features/learnings/*` deleted.

New files:

- `runner/src/runner_memory.rs`
- `ui/src/api/memory.ts`
- `ui/src/features/memory/*`

### Current Runner Memory API semantics

Current public `runner_memory` actions:

- `list`
- `search`
- `get`
- `record-or-update`
- `forget`

Important behavior:

- every call requires `runner`;
- search is bounded:
  - default limit 5;
  - maximum 10;
  - default snippet 320 chars;
  - maximum snippet 800 chars;
- full text is returned only by explicit `get`;
- list returns compact metadata, not full content;
- record-or-update deduplicates exact content hash or updates by explicit id;
- legacy learning migrates once into the current Runner;
- store rejects records belonging to another Runner.

This is aligned with the owner's requirement that whole memories not be dumped into model context.

---

## 8. Central post-tool-call Runner Memory review is already being implemented

Current dirty `runner/src/mcp_server.rs` centrally stamps Runner-bound tool responses.

Current review text is effectively:

> Runner Memory review [<runner>]: Did this call reveal or revise a verified stable machine-specific fact or procedure that would prevent future rediscovery or trial-and-error? If yes, search runner_memory on this Runner for an existing record, then record-or-update it. If no, do nothing.

It also adds structured metadata:

- `runner`
- `scope = runner_only`
- review question
- action guidance
- explicit rule: record verified stable machine-specific facts/procedures only; never transient output/noise/credentials/secrets.

This is centralized at the MCP result boundary, not duplicated per tool.

The next chat must verify:

- this is attached to every Runner-bound Developer tool result that should receive it;
- non-Runner/global calls do not invent a machine;
- it does not corrupt child tool structured payload semantics;
- it is concise enough not to bloat context;
- it actually drives model behavior in golden/model-comprehension tests;
- terminal Task results receive equivalent review semantics when appropriate.

---

## 9. Workers AI / embeddings / Vectorize — current source architecture

This area is important and currently incomplete/dirty.

### Current semantic model

`runner/src/retrieval.rs` currently selects:

- Workers AI model: `@cf/qwen/qwen3-embedding-0.6b`
- dimensions: **1024**

The Runner calls Cloudflare REST directly:

`https://api.cloudflare.com/client/v4/accounts/<account>/ai/run/<model>`

This is not currently routed through the Edge Worker.

### Primary + backup accounts

Current settings support:

- primary Workers AI account;
- multiple backup accounts;
- states:
  - Draft
  - ActivePrimaryOnly
  - ActiveWithBackup

Current embedding failover behavior:

- primary first;
- on eligible provider/account/quota/capacity/timeout/auth failures, iterate backups;
- invalid agreement/privacy/input/model-contract failures do NOT silently fail over;
- usage is tracked by account role.

This is good groundwork but must be fully audited against the owner's requirement that if account 1 reaches a limit, account 2 works cleanly and the system remains synchronized.

### Current batching

Workers AI document embedding transport currently batches by:

- provider max 100 items;
- conservative 8 KiB text bytes per batch;
- does not intentionally truncate the corpus.

### Runner Memory canonical text vs Cloudflare

Current design appears to be:

- canonical full Runner Memory records stored locally on the Runner;
- Cloudflare used for semantic retrieval/indexing;
- Vectorize metadata stores IDs/hashes, not memory text;
- search returns bounded snippets from the local canonical store;
- explicit `get` returns one full record.

This is deliberately context-efficient and privacy/size-friendly.

Do NOT assume this is automatically the final best architecture. The owner explicitly requested research on whether the best free-tier architecture should keep canonical memory locally, in Cloudflare, or hybrid.

### Vectorize intent

Current code intends one per-Runner Vectorize index name:

`developer-rm-<sha256(runner)[0..24]>`

Vector IDs are derived from:

`sha256(runner + ":" + memory_id)`

Index description explicitly says:

> Developer Runner Memory semantic index; vectors only, no memory text

### Current fallback if Vectorize is unavailable

Current `rank_runner_memory` falls back to local semantic/lexical recovery when Vectorize is unavailable.

This must be evaluated for correctness and cost.

---

## 10. IMPORTANT CURRENT COMPILE BLOCKER in Runner Memory / Vectorize

At handoff creation the latest direct:

`cargo check -p repository-runner --locked`

failed with two real compile errors:

```text
error[E0425]: cannot find value RUNNER_MEMORY_VECTOR_INDEX in this scope
 --> runner/src/retrieval.rs:1034:48

error[E0425]: cannot find value RUNNER_MEMORY_VECTOR_INDEX in this scope
 --> runner/src/retrieval.rs:1067:48
```

The source defines:

`RUNNER_MEMORY_VECTOR_INDEX_PREFIX`

and computes:

`runner_memory_index_name(runner)`

but current `upsert_runner_memory_vectors` and `query_runner_memory_vectors` still reference the stale/undefined `RUNNER_MEMORY_VECTOR_INDEX`.

This is an exact, current blocker. Do not rerun broad gates until it is fixed.

The likely intended fix is to consistently use `runner_memory_index_name(runner)`, but verify all affected paths and tests before editing.

---

## 11. Workers AI / Vectorize design questions that MUST be audited in the next chat

The owner explicitly requested these, and they are not yet fully closed:

### Free-tier efficiency

Research current official Cloudflare documentation for:

- Workers AI free allocation / neuron/token/request limits;
- Vectorize free limits:
  - index count;
  - vector count;
  - dimensions/storage;
  - query/update limits;
  - metadata limits;
  - any billing/retention implications;
- free Worker request/runtime limits if Worker participation is considered.

Use current official Cloudflare sources; do not guess from old limits.

### Primary/backup synchronization

Current source clearly has **embedding failover**, but Vectorize must be audited carefully.

From current code evidence:

- `ensure_runner_memory_index` is currently called on the primary account;
- indexed-hash lookup appears primary;
- upsert/query paths shown in current source use one account and need review;
- backup synchronization/failover of Vectorize indexes is not yet proven.

The owner wants:

- if primary Workers AI account reaches limits, backup works;
- accounts remain synchronized enough that failover does not cause retrieval drift or missing memory;
- no uncontrolled duplicate full-memory storage;
- free accounts should not be exhausted by unnecessary synchronization.

The next chat must design the cheapest robust policy from evidence.

### Context efficiency

Never inject the entire Runner Memory corpus into model context.

Required retrieval shape:

- model issues a query;
- relevance layer returns a small bounded result set;
- result should contain compact metadata + snippets;
- full record only on explicit get;
- semantic vector search should not return full corpus text.

This is already the intended dirty implementation and must be preserved.

---

## 12. Current Cloudflare Worker / Edge role — source evidence to audit first

The owner wants the next chat's first report to explain whether the Worker has unnecessary/duplicative/problematic responsibilities.

Current source evidence:

### `edge/src/worker.ts`

The Worker is the public origin/router for:

- authenticated owner UI;
- public MCP POST endpoint;
- per-Runner owner APIs;
- Runner selection/routing.

The legacy Durable Object export:

`class Control`

is explicitly compatibility-only and returns HTTP 410. Source comment says Developer v7 does not bind or route requests to this class.

### Public MCP routing

`edge/src/routing.ts::routePublicMcp`:

- routes Edge-native control tools such as high-level public control/catalog operations;
- forwards lease-bound Runner tools to the selected Runner;
- forwards pre-lease Runner tools to the selected Runner;
- forwards MCP Task methods to the task's Runner;
- forwards `subscriptions/listen` to the selected Runner.

### Thin Runner forwarding

Runner-bound request bytes are forwarded to Runner with Access headers and the body is forwarded as bytes.

For `subscriptions/listen`, the downstream stream is returned directly.

### Activity

For ordinary non-streaming forwarded MCP responses, Edge receives an Activity context header from Runner and posts a compact receipt back to Runner containing metadata such as:

- request/response hash;
- bytes;
- status;
- timestamps/context.

The source explicitly comments:

> Activity receipt is fail-open; the Runner MCP response remains authoritative.

Owner Activity API is proxied to Runner.

Therefore current evidence says Activity/history authority is Runner-side, not Edge-side.

The next chat must still audit whether this receipt path is worth its complexity or duplicates information that can be derived locally.

### Runner Memory / Workers AI owner API

Owner Runner Memory and Workers AI settings APIs are proxied by Edge to Runner.

Current semantic embedding calls in `runner/src/retrieval.rs` call Cloudflare REST directly from Runner.

So current Worker is not the canonical memory store and is not currently the semantic query executor.

### Worker audit questions

The first report must answer, with source evidence:

- Is Edge currently only thin routing/auth/UI/control, or does it still own any state it should not?
- Does public Control MCP duplicate Runner protocol authority?
- Is Activity receipt metadata necessary or removable?
- Is any full-history broadcast or duplication still present?
- Should Workers AI/Vectorize calls remain direct from Runner or use Worker bindings?
- Would moving semantic retrieval to Worker save quota/latency or instead add duplicate authority and failure modes?
- Is the legacy 410 Durable Object export harmless migration baggage or removable?
- Are owner API proxy routes the correct trust boundary?
- Is Worker role compliant with local-authoritative Activity/history requirements?

Do not change Worker before producing this report.

---

## 13. Owner's memory / learning requirements — binding

The owner's requirements must be preserved exactly in spirit:

1. Memory/learning search should use Workers AI semantic retrieval where useful.
2. The model queries memory; only relevant bounded results return.
3. Never inject the whole memory corpus into context.
4. Embeddings should be high-quality and efficient.
5. Cloudflare free-tier constraints matter; architecture must not exhaust free accounts unnecessarily.
6. Primary/backup Workers AI accounts must fail over cleanly.
7. Backup behavior must not produce divergent/silent semantic indexes.
8. Operational memory should primarily be **per Runner/machine**.
9. Avoid generic/global automatic memory for now.
10. A future owner/UI action may promote a memory globally, but automatic model writes stay Runner-only.
11. Before machine-specific trial-and-error, the model should search Runner Memory first.
12. After every Runner-bound tool call, the model should be explicitly asked whether the result taught a stable machine-specific fact/procedure worth recording/updating.
13. The prompt must name the Runner/machine identity.
14. Memory write is model-judged, not automatic noise capture.
15. Stable procedures should prevent future rediscovery.
16. Before recording, search for an existing memory and update instead of creating duplicates.
17. No credentials/secrets/transient logs/noisy output in memory.

---

## 14. Owner's schema/capability requirements — binding

The owner explicitly asked for a real schema review, not more exposed low-level tools.

Requirements:

- fundamental capabilities should be obvious from normal public discovery;
- detailed child tools remain lazy;
- names, wording and categories must be coherent;
- Browser must be recognizable as a high-level capability;
- Runner Memory must be recognizable as a high-level capability;
- Task planning/Shrimp should be conceptually clear;
- execution/MCP Tasks should be clear;
- terminals, files and code intelligence should be clearly separated;
- public schema should help a fresh model choose the right capability without blind search;
- do not flood tools/list with every provider tool;
- do not duplicate tool descriptions in multiple authorities;
- model-comprehension/golden tests should prove the intended navigation.

The current dirty `capabilities` + `runner_memory` approach is the candidate implementation, not automatically accepted final truth.

---

## 15. Current source validation state

There were successful source gates earlier, including multiple successful canonical checks before the newest Runner Memory edits.

Recent managed jobs show:

- `cargo clippy --workspace --all-targets --locked -- -D warnings` — completed successfully earlier;
- `cargo build -p repository-runner --bin repository-runner --locked` — completed successfully earlier;
- `cargo test --workspace --locked` — completed successfully earlier;
- multiple `cargo xtask check` runs — some completed successfully before newest edits;
- focused MCP server tests — later completed successfully.

However **the current dirty tree is NOT source-green** because the newest Runner Memory Vectorize edits have the compile blocker in section 10.

Latest current `cargo check -p repository-runner --locked` failed with the undefined Vectorize index constant.

A later canonical check was also cancelled by installed 8.0.12 around the known ~125 second boundary.

Do not claim current source acceptance until the compile blocker is fixed and current gates rerun.

---

## 16. 8.0.13 build/release state

Source version is 8.0.13 and there is a release-related commit, but the final product is NOT delivered.

Existing build forensic files:

- `D:\DeveloperBuild\8.0.13-build.exit`
- `D:\DeveloperBuild\8.0.13-build.log`
- `D:\DeveloperBuild\8.0.13-build.stderr.log`
- `D:\DeveloperBuild\8.0.13-build.stdout.log`
- `D:\DeveloperBuild\run-8.0.13-build.ps1`

Current `8.0.13-build.exit` contains:

`1`

The visible tail of the failed build log shows a PowerShell `NativeCommandError` around `Build-WindowsRelease.ps1` while cargo output said a dev target finished. Inspect the full existing logs before any retry.

Do not blindly rerun the old build job.

### Installed product

Still 8.0.12, as proven by live `/version`.

### Final USB

`D:\Developer-8.0.13-USB-FINAL` does **not** exist at handoff creation.

Therefore final build/install/live acceptance/USB is still incomplete.

---

## 17. Browser requirements from the old handoff remain mandatory

Read the old Browser handoff fully.

At minimum final installed acceptance still must prove:

- fresh session direct Browser tool use without model-side port/process/profile discovery;
- canonical one Chrome/profile/CDP endpoint;
- login persistence;
- DIRECT networking;
- Colab not going through broken `127.0.0.1:10809` system proxy;
- two concurrent sessions on independent pages;
- crash recovery;
- stable endpoint across restart;
- no alternate browser/profile/Edge/temp browser;
- no obsolete Scheduled Task/workaround after canonical lifecycle is proven;
- stale page IDs fail deterministically;
- repeated tab/navigation/close/reconnect stress.

Do not redo architecture work already committed unless current evidence disproves it.

---

## 18. Terminal requirements remain mandatory

Final installed 8.0.13 acceptance must prove:

- existing Windows console/ConPTY list/read/send works;
- guarded send cannot target unrelated terminal accidentally;
- stale `terminal_ref` fails closed;
- PID guard works;
- disposable test terminal receives and executes input;
- unrelated Codex/terminal processes are not disturbed.

---

## 19. Activity/history/local-authoritative performance requirements

Earlier owner requirements remain binding:

- Activity/history are local-authoritative;
- lazy;
- bounded;
- paginated;
- events should carry change/invalidation rather than full-history broadcast;
- Edge/Worker should not become duplicate history authority;
- avoid unbounded retained state, polling or context injection;
- CPU/RAM/disk I/O/concurrency/state retention should remain efficient.

The Worker audit in the next chat must explicitly check this against the current Activity receipt and owner proxy paths.

---

## 20. What NOT to do in the new chat

Before the initial report:

- do not edit source;
- do not modify Shrimp;
- do not build/install;
- do not deploy Worker;
- do not delete build artifacts;
- do not delete either handoff;
- do not re-run old long jobs;
- do not assume the old handoff's source snapshot is current;
- do not assume source 8.0.13 is installed;
- do not assume Workers AI failover implies Vectorize failover;
- do not assume the Worker should own memory just because Workers AI is a Cloudflare product;
- do not inject full Runner Memory records into context.

After the owner says continue:

- keep current Shrimp Phase 2 as authority;
- fix only evidence-backed defects;
- run focused tests before broad gates;
- inspect existing build logs before any release retry;
- only after current source is fully green proceed to canonical release/install/live acceptance/USB.

---

## 21. Recommended continuation order AFTER the owner approves continuation

This is not a new plan; it is the execution order inside existing Shrimp Phase 2.

1. Fix the current `RUNNER_MEMORY_VECTOR_INDEX` compile blocker and add focused tests for per-Runner index naming in ensure/upsert/query.
2. Audit Worker/Edge role and produce the requested architecture recommendation before changing Edge.
3. Audit official Cloudflare free-tier limits and current Workers AI/Vectorize best practices.
4. Decide/verify canonical memory placement:
   - likely local canonical text + Cloudflare semantic vectors is the current candidate;
   - prove whether it is best for free tier, privacy, latency, sync and availability.
5. Complete primary/backup account behavior:
   - embedding failover;
   - Vectorize index/data synchronization/failover policy;
   - quota-aware behavior;
   - no uncontrolled duplicate text.
6. Audit/finalize high-level capability taxonomy and wording.
7. Verify centralized Runner Memory review stamping and pre-work memory search behavior with model-comprehension tests.
8. Resolve MCP Tasks/OpenAI same-turn behavior using current official OpenAI documentation and live integration evidence. Preserve durability.
9. Run current focused/full source gates.
10. Inspect existing failed 8.0.13 build logs before deciding whether a corrected canonical build is needed.
11. Build/package/install only after source acceptance.
12. Verify installed `/version` and source/contract identity.
13. Run live >125s long-work acceptance.
14. Run Browser, terminal, Activity/UI/CPU/RAM/concurrency/resource stress.
15. Remove obsolete duplicate Browser workaround/Scheduled Task only after canonical installed Browser is proven.
16. Create and verify `D:\Developer-8.0.13-USB-FINAL` with hashes, Authenticode, offline components/media and V7 isolation.
17. Mark Shrimp Phase 2 complete only after all final acceptance passes.

---

## 22. Exact prompt for the next chat

Use the following prompt verbatim or nearly verbatim:

> فقط با Developer روی `D:\Developer\Repositories\p3b-v7` کار کن. هیچ اتکایی به حافظه‌ی چت قبلی نداشته باش. ابتدا هر دو فایل روت زیر را کامل بخوان:
>
> 1. `HANDOFF_DEVELOPER_BROWSER_REMEDIATION_2026-11-13.md`
> 2. `HANDOFF_DEVELOPER_FINALIZATION_WORKER_MEMORY_SCHEMA_2026-11-13.md`
>
> سپس از live state دوباره onboard شو: Shrimp را task authority واحد بگیر، dirty tree را حفظ کن، HEAD/status/release.toml/installed `/version`/managed jobs/build artifacts را verify کن و source را با installed state قاطی نکن.
>
> **اولین کار بعد از onboarding فقط گزارش است؛ هنوز هیچ تغییری نده.**
>
> گزارش اول:
> - نقش Worker/Edge فعلی در کل معماری دقیقاً چیست؟
> - چه چیزهایی را route/proxy/auth می‌کند و چه stateهایی واقعاً روی Runner authoritative هستند؟
> - آیا نقش Worker غیرضروری، duplicate، مشکل‌زا یا قابل ساده‌سازی است؟
> - آیا Activity receipt، Control MCP، owner proxy routes یا هر مسیر دیگری authority/state را تکرار می‌کند؟
> - Workers AI/Vectorize بهتر است مستقیم از Runner استفاده شود یا از Worker binding/Edge؟ با evidence و استاندارد/هزینه توضیح بده.
>
> گزارش دوم:
> - نسخه نهایی 8.0.13 دقیقاً تا کجا پیش رفته؟
> - چه چیزهایی کامل شده؟
> - dirty work فعلی چیست؟
> - blockerهای واقعی چیست؟
> - source version، installed version، build/package/install/USB state را جداگانه بگو.
>
> گزارش سوم:
> - Shrimp plan فعلی چیست؟
> - task ID/statusها را بگو.
> - آیا همه‌ی خواسته‌های فعلی من داخل Phase 2 ثبت شده‌اند؟
>
> گزارش چهارم:
> برای همه‌ی workstreamهای فعلی status بده: MCP Tasks/same-turn، Worker، public capability schema، Runner Memory، Workers AI/embeddings/Vectorize/fallback، Browser، terminal/Codex، release/install/live stress/USB.
>
> در audit حافظه حتماً بررسی کن:
> - مدل باید قبل از trial-and-error ماشین-specific، Runner Memory همین Runner را search کند.
> - بعد از هر Runner-bound tool call باید یک review prompt مرکزی با نام Runner بگیرد که بپرسد آیا stable machine-specific fact/procedure ارزش ثبت/update دارد.
> - automatic global memory ممنوع؛ فعلاً memoryها Runner-scoped و با identity دائمی Runner یکتا باشند.
> - search فقط bounded snippets/metadata برگرداند؛ full text فقط explicit get؛ هیچ full-corpus context injection.
> - Workers AI embedding و Cloudflare Vectorize را با مستندات رسمی فعلی Cloudflare و محدودیت‌های free tier بررسی کن.
> - primary + backup account failover باید هم برای embedding و هم semantic index consistency بررسی شود؛ صرف embedding fallback کافی نیست.
> - اگر account اول به limit خورد backup باید بدون retrieval drift کار کند، ولی free quota با sync بی‌دلیل هدر نرود.
> - current source را برای per-Runner Vectorize index audit کن؛ compile blocker فعلی `RUNNER_MEMORY_VECTOR_INDEX` در `runner/src/retrieval.rs` را حتماً گزارش کن.
>
> schema را هم evidence-based audit کن: high-level capabilities باید از tools/list/capabilities معلوم باشند، اما low-level child tools lazy بمانند. Browser، Runner Memory، Execution/MCP Tasks، Terminals، Files، Code Intelligence، Shrimp، Skills، Projects/Workspaces/Integrations و owner capabilities را از نظر taxonomy/naming/wording بررسی کن.
>
> MCP Tasks و same-turn long work را با مستندات رسمی فعلی OpenAI و MCP بررسی کن؛ implementation قبلی durability/continuity را ضعیف نکن.
>
> بعد از این چهار گزارش **متوقف شو و منتظر ادامه‌ی من بمان**. در مرحله‌ی گزارش build/install/deploy/edit نکن.

---

## 23. Final handoff rule

The two root handoffs together are onboarding evidence only.

**Shrimp is the only task authority.**

The next chat must not delete either handoff until the owner explicitly asks for cleanup after final release.
