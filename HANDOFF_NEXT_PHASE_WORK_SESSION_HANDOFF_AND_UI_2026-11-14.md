# HANDOFF — Next Phase: Installed Feature Revalidation, Repository Work-Session Handoffs, and Hierarchical Work-Session UI

Date: 2026-11-14
Repository: D:\Developer\Repositories\p3b-v7
Runner: arsha
Branch: main
Accepted 8.0.14 release source commit: 7bff88d34c614c2882f3f92dc06840a9258f0872
Shrimp state at handoff creation: 11 completed / 0 pending / 0 in_progress / 0 blocked
Installed release baseline: Developer D8 8.0.14 final acceptance previously completed
USB/offline package baseline: D:\Developer-8.0.14-USB-FINAL

## 0. Authority and onboarding rules

Do not trust previous-chat memory for repository or machine facts.

In the new chat:

1. Select Runner `arsha`.
2. Open the registered Project `p3b-v7`.
3. Capture the native `open_repository` continuity/bootstrap result before reading this handoff in detail, because one explicit goal of this phase is to measure how useful the existing Activity/Journal/continuity system is by itself.
4. Read this handoff completely from disk.
5. Independently verify live Git state, Shrimp state, installed version, Runner/Tunnel health, and relevant live process state before making implementation claims.
6. Shrimp remains the only task-plan/status authority.
7. Git/source remains source authority.
8. managed execution/host_job remains execution-result authority.
9. Runner Memory remains stable machine-learning/memory authority.
10. Activity/Journal remains telemetry/continuity evidence, not task authority.
11. The new repository handoff mechanism must remain a continuity narrative, not a competing task database.

Do not delete or rewrite the already accepted 8.0.14 release history merely to start this phase.

## 1. Current baseline

The 8.0.14 Shrimp graph is closed:

- completed: 11
- pending: 0
- in_progress: 0
- blocked: 0

Important completed areas include:

- Runner Memory / learning exposure and persistence
- fixed Developer Browser lifecycle
- high-level Browser API and Work-Session page ownership isolation
- generic Windows terminal management
- MCP Tasks durability/capability behavior
- Shrimp Windows task authority/path behavior
- updater/state-preserving install lifecycle
- Work Session semantics and Activity hierarchy source work

The accepted release source commit is:

`7bff88d34c614c2882f3f92dc06840a9258f0872`

Do not assume the current working tree is still identical; verify live.

The final offline/USB package exists at:

`D:\Developer-8.0.14-USB-FINAL`

It was verified against the 8.0.12 USB layout with 29 files, 19/19 component hashes valid, release/SHA256 hashes valid, and valid Setup/MSIX signatures.

This packaging fact is background only; the next phase is about runtime behavior, continuity/handoff design, and UI hierarchy.

## 2. FIRST PHASE IN THE NEW CHAT — revalidate the new runtime functions before designing anything

Before implementing the new handoff feature, perform a bounded installed/runtime revalidation of the recently added Developer capabilities.

Do not blindly rerun every expensive historical acceptance. Prefer live smoke + focused invariants. Only repeat long-duration tests if current evidence is insufficient or a regression is suspected.

### 2.1 Capability discovery / lazy loading

Verify from a fresh lease:

- `capabilities` remains compact.
- child schemas are lazy through `discover_tools`.
- Browser, Files/Octofs, Code Intelligence, Shrimp, Runner Memory, Tasks/managed execution, terminals, Skills, Projects/Workspaces, MCP/integrations, and owner operations remain reachable.
- opening a repository does not eagerly inject every child schema.

### 2.2 Work Session semantics

Verify live:

- one host chat/conversation maps to one semantic Work Session;
- later turns in the same host chat are children/turns of that Work Session rather than new top-level sessions;
- a truly new host chat creates a new Work Session;
- a different host chat cannot silently attach to a repository lease owned by another conversation;
- close_repository is the explicit ownership release boundary;
- reopening after a normal continuation restores the correct Work Session when intended.

Record actual IDs/evidence, not assumptions.

### 2.3 Browser

Run a bounded installed smoke:

- use only Developer Browser high-level tools;
- model-facing schemas expose no Chrome executable/profile/CDP arguments;
- open/list/select/close one owned page;
- if practical, use two independent Work Sessions and re-prove cross-session select/close rejection;
- closing one session-owned page must not expose or close another session's or unowned pages;
- do not manipulate Chrome directly through shell/process tools.

### 2.4 Generic terminal

Verify:

- list eligible existing console/ConPTY sessions;
- exact terminal_ref identity is required;
- read works;
- guarded send/execute semantics remain generic, not Codex-specific;
- no wildcard/focus/SendKeys behavior.

Use a disposable safe target for any write/send smoke.

### 2.5 MCP Tasks / managed execution

Verify a short live managed task:

- Tasks-capable path can create and reach terminal result;
- non-Tasks rejection still happens before job creation when exercised through a suitable client/test;
- durable result can be retrieved;
- do not repeat the historical >125s acceptance unless necessary.

### 2.6 Shrimp

Verify live list/get and authority location.

At phase start there should be no open Shrimp task from 8.0.14.

Do not create the new implementation task until the baseline observations below have been collected.

## 3. SECOND FIRST-CLASS TEST — Runner Memory / learning

The owner explicitly wants learning tested before the new task is planned.

Test the installed/live learning path, not only source tests.

Minimum acceptance:

1. `runner_memory search` returns bounded snippets.
2. explicit `get` returns the full selected record.
3. record-or-update deduplicates when the same stable fact is submitted.
4. explicit update preserves the intended record identity.
5. data remains Runner-scoped.
6. close/reopen repository lease and prove the stable record remains available.
7. no secret or noisy transient output is written merely to satisfy the test.
8. semantic retrieval is exercised with a query that is not only an exact literal match.
9. if semantic ranking falls back to lexical, capture the exact reason and treat that as evidence to investigate rather than silently calling semantic retrieval healthy.

Use a harmless verified machine fact if a write is needed.

## 4. THIRD FIRST-CLASS TEST — Workers AI queries and semantic retrieval

The owner explicitly wants the actual query path and Workers AI behavior tested.

Relevant current contract intent:

- model: `@cf/qwen/qwen3-embedding-0.6b`
- Runner Memory performs direct Runner-to-Cloudflare REST.
- primary Workers AI account is preferred.
- backup Workers AI inference is fallback only.
- each active account has one deterministic per-Runner Vectorize index.
- vectors should be embedded once and mirrored/reused by content hash rather than re-embedded solely for synchronization.
- primary Vectorize serves retrieval while healthy.
- backup Vectorize is used only when primary storage is unavailable.
- full memory text remains Runner-local; remote vector storage contains only vectors plus minimal id/hash metadata.

Required live/focused evidence:

### 4.1 Normal query path

- run at least one semantic memory query that should require embedding/search rather than pure exact-match lookup;
- prove whether Workers AI was actually invoked;
- compare relevant Developer-observed Workers AI usage counters before/after where safe;
- verify the returned memory result corresponds to the expected Runner-local record;
- verify no credential value or full memory body is leaked into Usage/Activity/provider metadata.

### 4.2 Query quality / fallback observation

Determine whether the current live semantic path is:

- primary semantic retrieval,
- backup semantic retrieval,
- or lexical fallback.

If semantic is unavailable, identify the exact failure boundary: Workers AI inference, Vectorize, account config, query contract, index state, or another cause.

Do not repair by guessing.

### 4.3 Primary/backup invariants

Do not damage production credentials merely to force a failure.

Use focused tests/isolated fixtures when a live safe failover cannot be induced.

Verify:

- primary preferred when healthy;
- backup inference only when primary inference is unavailable;
- backup Vectorize only when primary storage is unavailable;
- one newly generated vector can be mirrored/reused by content hash;
- no needless duplicate embedding quota consumption;
- no retrieval drift caused by querying both indexes while primary is healthy;
- stale/deleted vector cleanup remains safe.

### 4.4 Usage/observability distinction

Confirm UI/backend continue to distinguish:

- Workers AI inference requests / prompt tokens / Neurons observed by Developer;
- ordinary Cloudflare REST API request-rate quota;
- credential roles.

Do not treat REST API request quota as Workers AI inference usage.

## 5. BEFORE DESIGN — measure how useful current Activity / Journal / continuity actually is

This is a required research step.

The owner wants the new chat to determine empirically how much the current continuity surfaces help a model understand prior work.

Use the fresh-chat bootstrap captured before relying on this handoff and inspect:

- `open_repository.continuity`
- checkpoint preview
- `read_continuity` pagination
- Work Session/Turn journal/checkpoint information
- Activity data visible through current product/tool surfaces
- execution references where they are naturally linked

Evaluate:

1. What important previous decisions can be reconstructed without a handoff?
2. What is missing?
3. What is duplicated/noisy?
4. How many pages/tool calls are needed to recover a coherent picture?
5. Does the data explain WHY a decision was made, or mainly WHAT happened?
6. Does it preserve unresolved questions and next-safe-action clearly?
7. Does it distinguish durable decisions from transient command output?
8. How much context/token cost would full replay require?
9. Can a model reliably identify the last meaningful state without reading hundreds of events?
10. Does current hierarchy reflect Repository -> Work Session -> Turn, or does any surface flatten it?

Write the findings into the new Shrimp task before implementation.

The new handoff feature must complement these systems rather than duplicate raw Activity logs.

## 6. AFTER BASELINE TESTS — create a NEW Shrimp plan/task

Only after Sections 2-5 are observed live, create a new Shrimp task or task tree.

Suggested master scope:

**Repository Work-Session Handoff Continuity + Hierarchical Work-Session UI**

Split it according to evidence. A likely decomposition is:

A. Handoff storage model and lifecycle
B. Per-tool handoff review/update integration
C. open_repository bootstrap injection + prior-session retrieval
D. bounded size / compaction / pagination
E. privacy, authority and failure semantics
F. hierarchical Work Session UI across all relevant surfaces
G. focused source tests
H. installed/fresh-chat acceptance

Do not blindly use these exact task boundaries if live architecture suggests a cleaner split.

Shrimp must remain the task-status authority for this work.

## 7. PRODUCT REQUIREMENT — repository-specific handoff mechanism

This is the main new feature requested by the owner.

### 7.1 Core intent

Create a durable, repository-local handoff narrative so that a future model can understand prior work quickly without replaying raw logs.

This is separate from:

- Activity
- raw logs
- execution output
- Runner Memory
- Shrimp task state

It must summarize semantic continuity, not copy those stores.

### 7.2 Scope by Work Session

Handoffs must be unique/scoped by Work Session.

A Work Session may contain multiple user/model turns. Those turns remain children of the same Work Session and contribute to the same Work-Session handoff.

Do not create one handoff file per message/turn.

Preferred conceptual path:

`.handoff/<work-session-id>.md`

or an equivalently clear repository-local Work-Session path.

The exact naming scheme can include a safe title/date, but Work Session identity must be unambiguous.

### 7.3 First update and subsequent updates

Owner requirement:

- when work begins for a Work Session, the first relevant tool boundary must establish the Work Session handoff;
- later tool boundaries append/update that same Work Session handoff;
- the model should be prompted/reviewed for handoff continuity at the same centralized boundary where Runner Memory currently asks whether a stable learning should be recorded.

Important: do not naïvely dump raw tool request/response bodies into the handoff.

Each semantic entry should be compact and answer things such as:

- intent/current objective
- evidence learned
- decision made
- files/areas changed
- verification performed
- blocker/unresolved question
- next safe action
- important do-not-repeat fact

The feature must be model-curated/semantic enough to be useful in a fresh chat.

### 7.4 Every tool-call review without recursive tool spam

The owner wants handoff review tied to every tool invocation, analogous to the existing learning review.

Design this carefully.

Requirements:

- every relevant tool result must pass through a centralized handoff-review decision;
- the first relevant call creates the current Work Session handoff if missing;
- subsequent meaningful results append/update it;
- a redundant/no-information call may produce a deliberate no-change decision, but the review itself must not be skipped;
- the handoff update operation must not recursively trigger another handoff-update obligation forever;
- do not require the model to make a second generic tool call after every tool if the same result can be captured safely at the Runner boundary;
- do not double Activity volume just to implement handoff.

Investigate whether the existing required `work_state` / post-call review machinery can be extended cleanly rather than building a parallel orchestration stack.

### 7.5 Storage format

The owner prefers the handoff the next model receives to be clean readable text, not a raw JSON structure.

Recommended default: Markdown with appendable timestamped/sequence sections and a compact header/current-state summary.

JSONL may be used internally only if there is a deterministic clean-text renderer and the model-facing bootstrap remains readable.

Do not make a future model parse a large raw JSON event log to understand previous work.

### 7.6 Bounded growth / compaction

The handoff must never grow into a multi-megabyte file.

Design an explicit bound.

A reasonable target to investigate:

- keep the automatically injected handoff comfortably below roughly 32 KiB / about 8k tokens;
- preserve a compact current-state summary;
- preserve recent high-value entries;
- compact older entries into a stable summary when the threshold is approached;
- never silently drop unresolved blockers, owner constraints, final decisions, verification evidence, or next-safe-action.

If storage compaction rewrites the file, preserve monotonic sequence/provenance so corruption or accidental loss can be detected.

The exact threshold should be justified by measured bootstrap/token behavior, not chosen blindly.

### 7.7 Automatic bootstrap behavior

The owner does NOT want the model to have to remember to call a special handoff tool merely to receive the latest handoff.

Expected behavior:

- `open_repository` automatically returns/injects the latest relevant repository handoff as clean text.
- If the same Work Session is being resumed, inject that Work Session's handoff.
- If a genuinely new chat creates a new Work Session, inject the most recent prior Work Session handoff for that same repository as predecessor context.
- do not inject a handoff from another repository.
- do not inject all historical Work Sessions by default.

Full injection is preferred when the bounded/compacted handoff is small enough.

If the handoff is above the safe bootstrap budget, return the compacted current summary plus an explicit cursor/continuation mechanism rather than silently truncating.

### 7.8 Older Work Sessions on demand

The model must be able to request earlier repository handoffs when needed.

Provide a lazy capability such as:

- list repository Work Session handoffs
- get/read one handoff by Work Session identity
- paginated/continued read only when necessary

This history tool should not be required for the latest handoff.

Keep schemas compact and lazily discoverable.

### 7.9 Failure behavior

Handoff failure must not corrupt repository work.

Define behavior for:

- missing `.handoff` folder;
- malformed handoff file;
- concurrent Work Sessions;
- interrupted append;
- compaction interruption;
- read-only repository;
- very large legacy handoff;
- deleted/moved repository.

Prefer atomic writes/append discipline and fail visibly when continuity cannot be safely updated.

Do not let handoff persistence become a second repository ownership authority.

### 7.10 Git / privacy decision

Decide explicitly whether `.handoff` should be Git-tracked or local/ignored.

Default bias: operational continuity should not silently alter release provenance or leak machine/session details into source history.

But make the decision from product requirements and portability needs, document it, and test it.

Never write credentials, owner tokens, raw private payloads, or secret-bearing command output into handoff files.

## 8. PRODUCT REQUIREMENT — Work Session UI must be hierarchical, not flat

The owner reports that Work Sessions still appear flat in UI surfaces.

This must be tested in the actual current UI, not inferred from existing source tests.

Expected mental model:

Repository
  -> Work Session
      -> Turn
          -> Activity / execution / learning / relevant child records

Audit every surface that exposes Work Session or turn/history data, including at minimum:

- Activity
- Executions
- Learnings
- any repository overview/history/session list
- any Desktop and Online variants that share or duplicate presentation logic

Requirements:

- top-level Work Sessions must be visually distinct parent nodes;
- turns must be nested children, not peers;
- child activities/executions/learnings must preserve the correct Work Session/Turn association where such association exists;
- collapsing/expanding a Work Session should be considered if it improves dense history;
- stable ordering and timestamps must be clear;
- do not create fake hierarchy by indentation while the underlying grouping is still wrong;
- do not regress demand-driven Activity streaming;
- do not delete Activity or online UI.

Use actual rendered-browser evidence.

## 9. Acceptance for the new handoff feature

A fresh-chat acceptance must prove the feature rather than only unit-test it.

Suggested end-to-end scenario:

1. Work Session A opens repository.
2. `open_repository` receives predecessor handoff if one exists.
3. First relevant tool use causes A handoff to exist.
4. Several different tools are used.
5. Handoff contains concise semantic updates, not raw payload dumps.
6. Multiple turns in A remain in the same handoff.
7. Close A.
8. Start a truly new host chat/Work Session B on the same repository.
9. B's `open_repository` automatically receives A's latest clean-text handoff without B calling a handoff-read tool.
10. B can correctly state A's objective, key decisions, verified state, blockers, and next action.
11. B can lazily retrieve an older Work Session handoff if requested.
12. Another repository does not receive A's handoff.
13. Size/compaction acceptance proves bootstrap stays bounded.
14. No secrets appear.
15. Shrimp/Activity/Runner Memory authorities remain unchanged.
16. UI renders Work Sessions hierarchically on relevant surfaces.

Also compare B's comprehension from the handoff against comprehension from Activity/Journal alone. Record the difference.

## 10. Testing discipline

Do not make this phase slow by rebuilding after every small edit.

Use:

1. live baseline evidence;
2. architecture/code graph impact analysis for significant changes;
3. focused tests for the exact invariant;
4. rendered UI tests for hierarchy;
5. one canonical full gate once source stabilizes;
6. one installed/fresh-chat acceptance after the feature is actually built.

Do not repeatedly rerun long MCP Tasks timing tests unless a change touches that behavior.

Preserve user work and credentials.

## 11. Do-not-regress invariants

- Shrimp is sole task authority.
- Runner Memory remains Runner-scoped stable machine knowledge.
- handoff is repository/Work-Session continuity, not machine-global memory.
- Activity remains telemetry and stays available in Desktop + Online.
- host_job/managed execution remains execution truth.
- Browser remains high-level and pathless to models.
- Browser page ownership remains Work-Session scoped.
- Terminal remains generic.
- Edge/Worker remains thin; do not move Runner business state into Edge.
- Workers AI/Vectorize full memory text remains local.
- online UI must not be removed.
- do not start unrelated Telegram work.
- do not rewrite the product into a different architecture merely to implement handoff.

## 12. Likely source areas to inspect, not assumptions

Current relevant areas include:

- `runner/src/runtime.rs`
- `runner/src/server.rs`
- Work Session / continuity / journal implementation in Runner
- `runner/src/retrieval.rs` for Workers AI / Vectorize
- `runner/src/usage.rs`
- `CONTRACT.json`
- `ui/src/pages/ManagePage.tsx`
- Activity / Executions / Learnings UI feature components
- Edge routing only where owner-authenticated forwarding is actually involved

Use code graph/LSP discovery before significant architecture edits.

## 13. Definition of done

This next phase is complete only when:

- current 8.0.14 runtime capabilities have been revalidated;
- Runner Memory learning is live-tested;
- Workers AI semantic query path is live-tested and its actual primary/backup/fallback state is known;
- current Activity/Journal continuity usefulness has been empirically evaluated;
- a new Shrimp plan/task has been created from that evidence;
- repository-local Work-Session handoff persistence exists;
- every relevant tool boundary performs centralized handoff review;
- handoff remains bounded and secret-safe;
- latest prior handoff is injected automatically by `open_repository`;
- older Work Session handoffs are lazily retrievable;
- fresh-chat comprehension is proven;
- UI Work Sessions are actually hierarchical across relevant surfaces;
- focused tests, full gate, and final installed/fresh-chat acceptance are green;
- no known blocker remains.

## 14. Starter prompt for the new chat

Use the prompt supplied to the owner together with this file. The key rule is: do not rely on old chat memory; prove baseline behavior live, then plan and implement the new feature under Shrimp authority.
