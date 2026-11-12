# HANDOFF — System-Wide Performance, Resource, and Data-Flow Audit
**Date:** 2026-11-11  
**Repository:** `D:\Developer\Repositories\p3b-v7`  
**Runner:** `arsha`  
**Branch:** `main`  
**Purpose:** Continue in a new chat with a full-system performance/architecture audit. Do not treat this as one more local bug fix. The explicit user requirement is to inspect the entire product for CPU, RAM, disk I/O, state retention, concurrency, UI/Online data flow, and unnecessary eager work; fix every justified inefficiency using simple, standard, production-grade engineering.

---

## 0. Mandatory operating rule for the next chat

Do **not** trust this handoff as a substitute for live inspection. Use it as the context map, then verify every material fact from the live repository/runtime before changing code.

Start with:
1. `manage_projects inspect_repository` for this repo.
2. `open_repository` on this repo only after it is registered.
3. Read this handoff fully.
4. Read the current product/architecture authorities again: `AGENT_ENTRYPOINT.md`, `PRODUCT.md`, `ARCHITECTURE.md`, `LIFECYCLE.md`, `ARCHITECTURE_GOVERNANCE.md`, `CONTRACT.json`, `VERIFICATION.md`, `EVIDENCE.md`, `release.toml`.
5. Read live git status/diff/HEAD/origin.
6. Inspect current installed D8 version, Runner/Tunnel health, active processes, CPU/RAM/I/O, and current state-directory sizes.
7. Use Shrimp as task authority for the new audit plan. Keep the plan simple and bounded (prefer 2 phases: audit+source optimization, then release+live acceptance).
8. Use GitNexus only if fresh. If stale, either reindex once when justified or use source/Octofs as authority; do not block the audit on graph availability.
9. Repo writes must use Octofs. Builds/tests/packages/installs must use `manage_execution run`.
10. V7 is protected. Do not modify V7.

Do not create workaround paths, duplicate authorities, hidden caches, background daemons, retry storms, or parallel data paths unless a measured requirement truly needs them.

---

# 1. Why this audit exists

The earlier work was too defect-local. We correctly fixed individual symptoms, but the investigation repeatedly expanded only after a new hotspot was exposed:

- First: release/runtime acceptance defects.
- Then: `open_repository`/project lifecycle 524 timeouts.
- Then: high CPU in Windows connection supervision.
- Then: per-client owner observation fan-out.
- Then: expensive job-history scanning.
- Now: the user correctly asks a broader question: **if these paths were this inefficient, what else in the codebase is similarly eager, duplicated, unbounded, or resource-heavy?**

The next chat must answer that systemically.

The user’s desired design principle is explicit:

> Each machine/Runner is the durable local data authority. Data stays local. UI/Online should receive only the exact bounded slice it asks for, when it asks for it. Historical data is not continuously alive, not continuously broadcast, and not fully replayed/uploaded. Use lazy reads, pagination/cursors, bounded payloads, and change notifications rather than aggressive synchronization.

This principle should be tested against every relevant subsystem, not just Activity.

---

# 2. Product/architecture direction that must be preserved

The product already has several strong architectural choices. Preserve them unless measurement disproves them:

- **Runner is the execution/data authority** for local project state.
- **Desktop and Online are projections of the same product/UI**, not separate execution authorities.
- **Edge/Cloudflare is routing/auth/public boundary**, not the execution/data authority.
- **Projects and Ephemeral Workspaces are distinct concepts**.
- **Leases are explicit execution ownership**, not implicit global sessions.
- **Managed execution is durable**, rather than tying long-running work to a single HTTP request.
- **Runtime config uses atomic persistence** and should remain the single authority.
- **No force-push/history rewriting/arbitrary WIP auto-commit** in project lifecycle.
- **Events should be compact references/invalidation**, not giant state payloads.
- **Private Activity payloads are stored locally by digest**, which is directionally correct.

The audit should simplify and optimize these paths, not replace them with a second architecture.

---

# 3. Version/commit history relevant to this audit

Important recent commits on `main`:

- `6c12e79...` — `fix: remediate D8 runtime acceptance defects`
- `bf320ea...` — `fix: reconcile release MCP component ownership`
- `81a5da6...` — `fix: make repository lifecycle nonblocking`
- `d81e118...` — `fix: stop Windows disconnect observer CPU spin`
- `44fab208abbdef15eba4515c224b828a7cc2e065` — `fix: share owner observation across clients`

At the moment this handoff was written:
- `HEAD == origin/main == 44fab208abbdef15eba4515c224b828a7cc2e065`
- Working tree is **dirty** with exactly two modified files:
  - `runner/src/host_job.rs`
  - `runner/src/server.rs`
- Installed D8 version is **8.0.11**.
- Because there are uncommitted post-8.0.11 source changes, the next shipped immutable release must be **8.0.12 or later**. Do not mutate/reissue 8.0.11 with different bits.

The installed/uninstalled state must be re-verified live.

---

# 4. Current uncommitted source work — DO NOT LOSE THIS

The working tree contains an unfinished optimization intended for the next immutable release.

## 4.1 `runner/src/host_job.rs`
A new lightweight projection was added:

`running_jobs(config_dir, repository) -> Result<Vec<Job>>`

Intent:
- Iterate job directories.
- Read only lightweight `state.json`.
- Skip `state == "complete"` without decoding `result.json`.
- Only call the normal locked `status(...)` path for nonterminal candidates, so exit races still reconcile correctly.
- Sort running jobs by `started_at`.

`has_running()` was changed to use `running_jobs()`.

A regression test was added:
`running_jobs_skips_terminal_result_payloads`

It creates:
- one completed job,
- deliberately corrupts its terminal `result.json`,
- creates one running job,
- asserts `running_jobs()` returns only the running job.

This test **passed**.

## 4.2 `runner/src/server.rs`
`any_owner_job_changed()` was changed from:

- calling full `host_job::statuses()` for each live lease and filtering `Running`

to:

- directly iterating `host_job::running_jobs()`.

This is intended to remove repeated decoding of terminal job results from the central owner observer path.

## 4.3 Current test state for these uncommitted changes
- `cargo test -p repository-runner running_jobs_skips_terminal_result_payloads -- --nocapture` → **PASS**
- `cargo check -p repository-runner --tests --locked` → **PASS**
- `cargo fmt --all -- --check` → **FAIL**, because the new changes were not yet formatted when the user interrupted.

Before any further work:
1. Inspect the diff live.
2. Run `cargo fmt --all`.
3. Re-run focused test/check.
4. Decide whether this projection remains correct after the broader audit. Do not blindly commit it if the audit finds a simpler/better model.

---

# 5. Major defects already found and fixed

## 5.1 Project lifecycle / `open_repository` 524 issue
Root cause:
- Long Git/GitHub lifecycle operations held Runner-global `project_transition` write lock.
- `open_repository` waited for the same lock.
- Edge/Cloudflare cut requests at ~125s with HTTP 524.
- Models then interpreted this as `open_repository` internal failure and tried Workspace fallbacks.
- `open_ephemeral_workspace` also used the same synchronization, worsening contention.
- Client timeout/cancellation could happen before queued work resumed, creating orphaned downstream work.

Fix direction implemented in 8.0.10-era source:
- Long Git/GitHub I/O moved outside the short configuration transition.
- Only short config/registration mutation is synchronized.
- `open_repository` uses fail-fast `try_read` and returns typed `ExecutionInProgress` rather than queueing to 524.
- Guard is released before expensive continuity/bootstrap.
- Repository create schema was clarified:
  - `create {project}` = create new repo under configured repository root.
  - `create {project, working_dirs:[existingFolder]}` = onboard existing local folder.
  - `clone_repository {github_repository}` = import existing GitHub repo.
- Agent guidance explicitly says not to switch to Ephemeral Workspace when `ExecutionInProgress` is returned.

Observed post-fix behavior:
- During startup reconciliation, `open_repository` immediately returned `ExecutionInProgress`.
- Retrying the same call after reconciliation succeeded.
- No 125s hang, no 524, no need for Workspace fallback.

This behavior is desirable and should be preserved.

## 5.2 Windows disconnect observer CPU spin
A Windows transport hotspot was found and corrected in commit `d81e118`.
The implementation uses event-driven WinSock behavior rather than a CPU-spinning disconnect loop.
Do not regress this.

## 5.3 Per-client owner observation fan-out
Before `44fab20`:
- each `/observe` SSE client ran its own expensive `wait_for_owner_change()`,
- which included activity/config/job observation,
- so multiple connected UIs multiplied the same filesystem/job work.

Fix in `44fab20`:
- one Runner-wide owner observer,
- `tokio::sync::watch` revision publisher,
- all `/observe` clients are subscribers only,
- event payload is compact `owner.changed`,
- no per-client historical scan.

Focused regression:
`owner_change_revision_wakes_all_subscribers_once`

Source tests and release gates were green before commit.

This architecture is the correct pattern to generalize: **one source observer, many cheap subscribers**.

---

# 6. Quantitative CPU evidence

These measurements matter because the next audit must remain measurement-driven.

### Before transport/observer optimizations
Independent 8-second sampling of `repository-runner serve`:
- about **13.7 CPU-seconds in 8 seconds**
- approximately **171% of one logical core** while effectively idle

This was unacceptable.

### After the Windows disconnect fix, before shared observer was fully effective
A later installed measurement was still roughly:
- about **97% of one core** idle

### After 8.0.11 shared owner observer
Installed 8.0.11 with about **12 established connections**:
- approximately **47% of one core** during a 10-second idle sample

This is a major improvement but still too high for an idle local service.

Thread-level evidence previously showed several concurrently busy threads and correlated with multiple long-lived connections before the shared observer change.

The next audit must establish a clean baseline again after startup settles and then measure:
- no UI connections,
- 1 UI,
- several UI/SSE clients,
- active execution,
- after execution completion,
- repeated open/close cycles.

Desired invariant:
**idle CPU should be near zero and should not scale linearly with connected observers.**

Do not set a fake acceptance number from intuition alone. Measure the platform baseline first, then set a conservative service-idle budget. Any periodic full-tree/full-history scan that causes visible sustained CPU is suspect.

---

# 7. Current state sizes — strong signal for audit

At handoff time, under `%LOCALAPPDATA%\DeveloperD8\instance`:

- `activity`: **199 files**, **18 directories**, about **29.83 MB**
- `jobs`: **4775 files**, **907 directories**, about **10,805.48 MB (~10.8 GB)**
- `workspaces`: tiny (~0.01 MB)

Largest Activity bucket:
- repo state key `88acca240b0badeb4407441e976b5002a41cf342e29bd5fb55a8500086d2d11c`
- **111 files / ~20.58 MB**

Other Activity buckets:
- ~6.89 MB
- ~1.86 MB
- then small.

Earlier job-state inspection showed most disk volume came from repeated executor copies, not merely `result.json`.
Do not assume deleting history is the correct fix. First audit:
- why each job stores what it stores,
- what must be retained,
- what can be content-addressed/deduplicated,
- what can be compacted/aged out,
- what UI actually needs,
- what handoff/recovery semantics require.

The user explicitly prefers durable local history with lazy access, not aggressive deletion as a substitute for architecture.

---

# 8. New user-required Activity/data architecture

This is now a first-class requirement.

## 8.1 Core principle
Each Runner behaves like a local database/data authority:
- durable history lives on that Runner’s disk,
- Online/Desktop do not receive all history proactively,
- browsers do not keep the entire past “alive,”
- data is fetched **only when requested**,
- in **bounded pages/windows**,
- with **cursor/pagination**,
- and only the requested repository/session/time slice is materialized.

## 8.2 Events must be invalidation/change signals, not history transport
Long-lived owner/SSE streams should say things like:
- data changed,
- revision changed,
- operation completed,
- a new item is available.

They should **not** push:
- entire Activity history,
- all sessions,
- all spans,
- all checkpoints,
- all operations,
- all job history,
- all payloads.

A client receiving a change signal should request the exact page/slice it needs.

This is analogous to successful commercial designs:
- durable server-side store,
- cursor/keyset pagination,
- compact invalidation/event stream,
- on-demand detail fetch,
- bounded response sizes,
- no N×client repeated history scans.

## 8.3 Current Activity implementation that must be audited
Current good parts:
- Activity is local/private on Runner.
- Journal is per-session JSONL under repo-specific Activity state.
- Full-fidelity transport payloads are private blobs referenced by digest.
- Diagnostic payload/job output is already lazy/byte-paged in UI:
  - `offset`
  - `max_bytes`
  - default currently 16 KiB in UI helpers.
- Edge proxies `/r/<slug>/activity` rather than becoming data authority.

Current suspicious/eager parts:
- UI `ActivitySnapshot` currently contains arrays:
  - `sessions`
  - `spans`
  - `checkpoints`
  - `transport`
  - `operations`
  - plus jobs/live/degraded/etc.
- UI opens `EventSource` and listens to `activity.snapshot`.
- That shape strongly suggests snapshots can carry broad state rather than only compact invalidation. Verify server behavior precisely before changing.
- `activity::operation_events()` scans all journal files under the repo Activity directory, parses records, collects events, sorts them, then returns them; no obvious bounded limit is visible in that function.
- `latest_operation_event_cursor()` calls `operation_events(...)` and takes `.last()`, which may scan/reconstruct all events just to find the latest cursor.
- `continuity_journals()` scans all session journals and `read_optional()` replays whole journals into session/spans/checkpoints/operations.
- `replay_records()` materializes maps/vectors for spans, operations, checkpoints.
- `operation()` reads/replays an entire session journal to find one operation.
- These may be acceptable at current scale for some paths, but they are exactly the kind of eager full-history behavior that the audit must measure and redesign if needed.

Do not prematurely add SQLite or another database merely because the user used the “database” analogy. First determine whether the existing append-only local journal + compact per-session/index metadata + cursor pagination is sufficient. Prefer the simplest robust storage model. A database is justified only if measurement/query complexity shows it materially improves correctness/performance.

## 8.4 Desired query model
For Activity and similar historical surfaces, design toward:
- explicit `limit` with a hard maximum,
- stable cursor/keyset pagination rather than expensive deep offset where possible,
- filter by repository,
- optionally filter by session/task/type/time as existing product needs require,
- response includes `items`, `next_cursor`, `has_more`/completion signal,
- initial page should be recent/current work only,
- older pages fetched on scroll/user request,
- details/payloads fetched separately,
- Online Edge simply proxies bounded requests,
- no full-history upload.

Choose exact page limits from actual UI needs/tests; do not invent arbitrary numbers without measurement. But the API must always be bounded.

## 8.5 Retention/compaction
Audit separately:
- How long Activity journals should remain.
- Whether terminal job executor binaries can be deduplicated/content-addressed.
- Whether old large payload blobs can be retained by policy or safely garbage-collected when unreferenced.
- Whether per-session summary metadata is enough to list history without replaying every JSONL.
- Whether indexes can be rebuilt from the journal, so the journal remains source of truth.
- Any index/cache must be derived, bounded, and rebuildable — never a second authority.

---

# 9. Entire-codebase performance audit scope

Do not stop after Activity. Search the full repo for patterns that can create CPU/RAM/I/O/network amplification.

## 9.1 CPU
Audit:
- polling loops,
- periodic timers,
- per-client watchers,
- repeated directory scans,
- repeated JSON parse/deserialize of immutable historical data,
- repeated hashing,
- repeated process enumeration,
- unbounded sort/collect,
- synchronous blocking work on async workers,
- busy waits,
- duplicated reconciliation,
- expensive work performed on every UI event/connection,
- repeated child-provider startup.

Search for:
- `loop {`
- `interval`
- `sleep`
- `read_dir`
- `statuses()`
- `collect::<Vec<_>>()`
- `sort*`
- `spawn_blocking`
- `watch` / `Notify`
- per-connection task creation
- full state reconstruction.

Do not optimize based on grep alone. Measure hot paths and verify fan-in/fan-out.

## 9.2 RAM
Audit:
- full-history vectors/maps,
- large JSON snapshots,
- clones of config/catalog/state,
- retained Arc graphs,
- SSE subscriber state,
- unbounded channels/buffers,
- process output retained in memory,
- duplicate payload strings,
- full payload decode where streaming/page reads would work.

Measure working set over:
- idle,
- repository open,
- Activity page open,
- multiple clients,
- long execution,
- execution completion,
- repeated cycles.

Look for monotonic growth/leaks, not just one-time allocation.

## 9.3 Disk I/O
Audit:
- scans of all historical jobs/activity on every change check,
- replaying all session files for “latest” queries,
- repeated hash of large unchanged files,
- copying executors/toolchains per job,
- unnecessary fsync/write amplification,
- temporary build/runtime copies,
- unbounded logs,
- retention.

Idle should perform almost no disk I/O except justified health/reconciliation.

## 9.4 Network / Online
Audit:
- full JSON snapshots sent repeatedly,
- SSE events with large payloads,
- Edge buffering entire downstream responses,
- duplicate fetches after every invalidation,
- browser reconnect storms,
- unnecessary upload of local history,
- repeated auth/provider calls.

Desired:
- compact event notification,
- bounded page fetch,
- detail fetch only on demand,
- backpressure,
- no surprise full-history transfer.

## 9.5 Concurrency
Audit:
- locks held across I/O,
- global locks for repository-local operations,
- cancellation-unaware waits,
- orphan tasks after client disconnect,
- multiple observers doing same work,
- duplicate retries/fallbacks,
- race between registration and open,
- background work that outlives its authority.

The successful pattern from the 524 fix should be reused:
**short consistency boundary, long I/O outside it, cancellation-aware, fail-fast when appropriate.**

## 9.6 Startup / reconciliation
Audit startup because `open_repository` legitimately sees short `ExecutionInProgress` during reconciliation.
Ensure:
- reconciliation is bounded,
- no full historical scans unless necessary,
- no duplicate component repair,
- no network dependency in hot startup path unless required,
- startup settles quickly.

## 9.7 MCP/provider lifecycle
Audit:
- provider process count,
- one-per-lease vs shared where product semantics allow,
- stale providers after lease close,
- cancellation/restart behavior,
- Browser/LSP/GitNexus resource use,
- provider startup only when needed if compatible with product contract.

Do not over-share providers if isolation is intentional.

## 9.8 UI rendering
Audit:
- rendering thousands of Activity items at once,
- large SolidJS reactive arrays,
- duplicated snapshots in store,
- JSON stringify of huge data,
- pages that fetch data when hidden,
- tabs that keep unnecessary subscriptions alive,
- lack of virtualization for long lists.

Historical UI should be bounded, paginated, and optionally virtualized only if measurement justifies it.

---

# 10. Performance design rules to apply

Use these as review criteria:

1. **Single authority**
   - One durable source of truth for each state domain.
   - Derived indexes/caches must be rebuildable.

2. **Demand-driven work**
   - Do not compute/read/transfer history until a caller asks for it.

3. **Bounded work**
   - Every history/query/list endpoint must have a bound.
   - Avoid unbounded collect/sort/response payloads.

4. **Change notification != data transfer**
   - SSE/watch events signal revision/change.
   - Clients fetch data separately.

5. **No work multiplication by client count**
   - Shared observers/publishers.
   - Subscriber cost should be near O(1).

6. **Short synchronization**
   - No lock across Git/network/filesystem work unless absolutely unavoidable.
   - Prefer snapshot + work + short atomic commit.

7. **Cancellation-aware**
   - Client disconnect must not leave queued work that later creates leases/providers.

8. **Backpressure**
   - No unbounded in-memory queues.

9. **Locality**
   - Repository-local data and work should remain repository-local.
   - A busy repo should not freeze unrelated repos.

10. **Retention is explicit**
    - Durable history is intentional, not accidental accumulation.
    - Compaction/GC must preserve recovery semantics.

11. **No speculative complexity**
    - Do not add SQLite, Redis-like layers, caches, workers, queues, or indexes unless measurement shows the current simpler mechanism is insufficient.

12. **Measure before and after**
    - Every optimization must have evidence.

---

# 11. Required audit methodology

For each subsystem:
1. Establish the product contract and source authority.
2. Build a small dependency/call-flow map.
3. Measure baseline CPU/RAM/I/O/latency.
4. Identify amplification:
   - by number of clients,
   - number of repositories,
   - number of jobs,
   - number of Activity sessions,
   - history size.
5. Form one specific hypothesis.
6. Add or identify a regression test.
7. Make the smallest source change that removes the root cause.
8. Re-measure.
9. Keep the change only if evidence improves and semantics remain correct.
10. Run broad gates only after focused acceptance is green.

Avoid endless verification loops. Do not rerun already-green heavy suites unless source changed in their scope.

---

# 12. Concrete test matrix for the next chat

At minimum, create a repeatable benchmark/stress harness for:

### Runner idle
- 0 active executions.
- 0/1/multiple UI connections.
- Measure CPU, RSS/working set, disk read/write for 30–60s.

### Owner stream scaling
- 1, 5, 10+ subscribers.
- CPU must not grow linearly with subscribers.

### Activity scale
Create or use real fixture with:
- many sessions,
- many checkpoints/spans/operations,
- payload blobs.
Test:
- first page latency,
- next page latency,
- latest page,
- one old page,
- one operation detail.
Ensure each request reads only bounded data.

### Job history scale
- hundreds of terminal jobs + one running job.
- owner observer should not decode terminal results.
- terminal history list should be paginated/lazy if exposed.

### Repository lifecycle
- one long project lifecycle operation.
- unrelated `open_repository` must stay responsive/fail-fast, never 524.
- cancellation must not create orphan lease/provider.

### Repeated open/close
- enough cycles to expose leaks.
- process count and memory should settle, not grow monotonically.

### Browser/Online
- Activity page open but idle.
- switch away from Activity tab: verify unnecessary subscription/data fetch stops if product design permits.
- reconnect: no full-history blast.

---

# 13. Release/version rule

Installed version at handoff: **8.0.11**.

Because there are already uncommitted source changes after 8.0.11:
- Any final shipped bits after this audit must be **8.0.12 or later**.
- Do not rebuild different bits under 8.0.11.
- Do not create final USB media until the full performance acceptance is green.

Previous release media/build artifacts exist under `D:\DeveloperBuild` and `dist\windows`.
Use current local caches and signing assets; avoid unnecessary downloads.

The user ultimately wants a final USB-ready folder in the same proven layout as prior releases. For the final immutable release, use:
`D:\Developer-<FINAL_VERSION>-USB-FINAL`

It should contain the signed installer, identity MSIX, full offline runtime/component media, release metadata, and `SHA256.txt`, mirroring the prior proven USB layout.

---

# 14. Existing release gates known to be important

Before final release, all relevant gates should be green:
- `cargo fmt --all -- --check`
- focused regression tests
- `cargo check -p repository-runner --tests --locked`
- `cargo test -p repository-runner --locked`
- `cargo test --workspace --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo xtask model-eval`
- `cargo xtask sync`
- UI TypeScript `tsc --noEmit`
- Edge TypeScript `tsc --noEmit`
- `git diff --check`
- canonical Windows build/signing
- installer/MSIX hash matches release JSON
- Authenticode valid
- installed version correct
- Runner/Tunnel healthy
- git clean/synced
- live CPU/RAM/I/O acceptance
- live `open_repository` no-524 behavior
- MCP inventory healthy
- V7 unchanged

Do not use a failed long aggregate gate as an excuse to rerun work blindly; decompose only when the tool transport itself cancels a long job.

---

# 15. Known Activity code facts to inspect first

### `runner/src/activity.rs`
- Per-repository Activity root from workspace state key.
- Per-session JSONL journals.
- `replay_records()` materializes full record collections.
- `read_optional()` / `read()` replay journals.
- `operation_events()` scans Activity directory and collects/sorts matching events.
- `latest_operation_event_cursor()` currently derives latest via `operation_events(...).last()`.
- `continuity_journals()` scans all session journal files and replays each.
- `continuity_material()` builds bootstrap/continuity across journals.
- Private full-fidelity payload blobs are separate and digest-referenced.

### `ui/src/api/activity.ts`
Current `ActivitySnapshot` includes:
- sessions
- spans
- checkpoints
- transport
- operations
- live/degraded/enabled/ending/jobs

The browser uses `EventSource` for Activity and listens to `activity.snapshot`.

Diagnostic payload/job detail helpers are already byte-bounded:
- `offset`
- `max_bytes`
- default UI helper ~16 KiB.

This is a useful existing pattern to retain.

### Edge
`/r/<slug>/activity` is proxied to Runner.
The Edge should remain a transport boundary, not a historical data store.

---

# 16. Questions the audit must answer explicitly

1. Does Activity SSE currently transmit full snapshots on every change? If yes, replace with revision/invalidation + bounded fetch.
2. How much data is read from disk for:
   - initial Activity page,
   - one change,
   - latest event cursor,
   - one operation detail?
3. Can session list/history be served from small derived metadata without replaying all journals?
4. Is a rebuildable side index justified, or is bounded journal scanning enough?
5. Why is `jobs` ~10.8 GB? What part is necessary retention vs repeated copies?
6. Can executor/tool artifacts be shared/deduplicated safely rather than copied per job?
7. Are completed job results ever scanned in idle/watch paths? They should not be.
8. Are hidden UI tabs still connected/subscribed/fetching?
9. Are multiple Runner clients causing duplicated work anywhere besides owner observation?
10. Are there other global scans in startup/health/connection/capability/component paths?
11. Does memory return to baseline after leases/providers close?
12. Are long-lived processes/providers leaked after client disconnect?
13. Are any endpoint responses unbounded?
14. Is any local historical data unnecessarily uploaded through Edge/Online?

Document answers with source references and measurements.

---

# 17. Things NOT to do

- Do not delete all old Activity/jobs as the first “optimization.”
- Do not hide CPU by increasing polling intervals without fixing duplicated/eager work.
- Do not raise Cloudflare timeout.
- Do not add retries that can create retry storms.
- Do not create a second Activity database unless justified.
- Do not make Edge the history authority.
- Do not push all Activity to browser then paginate only in UI; pagination must be server/Runner-side.
- Do not keep per-client history watchers.
- Do not load all history then slice it after materialization; bound the read itself.
- Do not retain unlimited in-memory pages.
- Do not rebuild/reinstall after every tiny change; source acceptance first, one immutable final release.
- Do not touch V7.
- Do not trust stale GitNexus results.
- Do not claim final until live measurements are green.

---

# 18. Immediate next safe action

The next chat should **not** start by building a release.

Immediate actions:
1. Open repo and read this handoff.
2. Inspect the current dirty diff in `host_job.rs` and `server.rs`.
3. Format those changes and re-run their focused tests, but do not commit yet.
4. Audit the Activity server route and UI/Edge flow precisely to determine current snapshot semantics and query bounds.
5. Build a system-wide performance inventory/table:
   - subsystem
   - authority
   - trigger
   - current work complexity
   - client multiplication factor
   - history multiplication factor
   - CPU/RAM/I/O/network evidence
   - proposed simplification.
6. Create a new Shrimp plan for the complete audit.
7. Fix high-confidence root causes in priority order.
8. Only after the entire audit is complete, bump to the next immutable patch release (at least 8.0.12), run release gates once, build/install once, perform final stress/CPU/RAM/I/O acceptance, and make final USB media.

---

# 19. User’s quality bar

The user explicitly wants:
- standard commercial-grade software engineering,
- real best practices,
- simple/direct/efficient design,
- no parallel/duplicate paths,
- no unnecessary complexity,
- low CPU and RAM,
- lazy bounded local data access,
- pagination,
- complete whole-codebase review,
- every justified optimization actually applied,
- final version only after live validation.

Treat performance and resource efficiency as first-class product correctness, not optional polish.

---

# 20. Short status at handoff

- Installed: **Developer D8 8.0.11**
- Source HEAD/origin: **44fab208abbdef15eba4515c224b828a7cc2e065**
- Dirty files: **runner/src/host_job.rs**, **runner/src/server.rs**
- Current pending optimization: lightweight `running_jobs()` projection for owner observer.
- Focused projection test: **PASS**
- Compile tests: **PASS**
- Formatter: **currently FAIL** because pending diff has not yet been formatted.
- Last measured installed 8.0.11 idle CPU after shared owner observer: roughly **47% of one core with ~12 established connections** — improved but still unacceptable.
- Activity data: ~**29.83 MB / 199 files**
- Job state: ~**10.8 GB / 4775 files / 907 dirs**
- `open_repository` 524/global lock defect: fixed directionally; now fail-fast `ExecutionInProgress` during short mutation and succeeds after retry.
- Final release/USB: **NOT FINAL**. Next immutable release must be **8.0.12+** after the full audit.

