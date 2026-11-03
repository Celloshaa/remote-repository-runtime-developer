# HANDOFF — p3b-v7 turn-sized ten-phase execution plan

Date: 2026-11-03
Project registration: `p3b-v7` on D7 Runner `mcp`
Source authority checkout: `D:\Developer\Rebaseline\p3b-v7-no-legacy`
Current source branch: `p9-integrated-acceptance`
Current canonical source after this closure: `rebaseline/p9-integrated-acceptance` on branch `p9-integrated-acceptance`; P9 implementation/verification stack is recorded below.
Current phase boundary: P9 `e409253f-41c5-4a8c-997e-6e13ccfa9fc4` is **completed at source/candidate/package scope**; P10 is pending and was not started in this turn.
This file is the **single repository-local execution handoff authority** for the remaining work. Shrimp is the task-state authority. Old handoff/start-prompt files are retired and must not be used as current authority.

Completed work is intentionally excluded from the phases:
- `OPS-D7-STORAGE` is already completed.
- old `ACT-I0` Journal-filtering isolation is `REJECTED/SUPERSEDED` and must not be revived.

## Mandatory onboarding before planning or every phase

Use only D7 for this repository.

Before the first planning turn and before each execution phase:

1. Diagnose Runner/Tunnel health.
2. Run project `list` and `doctor`.
3. Open `p3b-v7` and establish a Work Session.
4. Read this HANDOFF completely.
5. Read live Shrimp and reconcile task status from source/test/runtime evidence.
6. Inspect durable jobs; do not rerun old work blindly.
7. Inspect Git branch/HEAD/status/refs and determine actual source authority.
8. Verify the currently running DeveloperV7/Runner/Cloudflare control plane is healthy.
9. Re-check the currently deployed/runtime version before any cutover.
10. Do not rely on conversational memory when D7/source/Shrimp evidence exists.

Current Shrimp state to revalidate:
- `P1 — Finalize Source Rebaseline & Canonical Commit`: **completed**. Canonical ref `rebaseline/p1-canonical` is established; immutable source/closure commit and tree evidence are recorded below.
- `P2 — Resolver Core & Resource Registry`: **completed**. Canonical ref `rebaseline/p2-resolver` and closure evidence are recorded below.
- `P3 — Single-Entry Startup & Fallback Elimination`: **completed**. The current source baseline for later phases is the Windows-only no-legacy descendant `rebaseline/windows-only-no-legacy` at `3c0ea5786e95e6394ee88a1b357e916fc1feaee7`.
- `P4 — Workspace Authority & Durable Ephemeral Workspace`: **completed** in Shrimp and source acceptance. Implementation commit `af687fd9507bea1aedbe1814d148d83d2161853a` and canonical P4 closure evidence are recorded below.
- `P5 — Activity Journal Durability & Recovery`: **completed** in Shrimp and source acceptance. Implementation commit `0475b8a05f761b651c1d4eb7170bd798855f7200` and final verification evidence are recorded below.
- `P6 — Live Activity Transport & UI Acceptance`: **completed** in Shrimp and source acceptance. Implementation commit `bbc949f01d71c94321834b2fb3b7833a5c468aa8` and final live/rendered acceptance evidence are recorded below. `P7 — ConnectionProfile & Silent OAuth Refresh` is **completed** in Shrimp and source acceptance; implementation commit `2d356a8e96e9b3855a2560e3216be1e9004cf4ad`, hygiene correction `80497930c912dc2c2a0b966cfbbff3acd9ff98d6`, and final verification evidence are recorded below. `P8 — Thin Edge Routing + Multi-Origin / Multi-Runner Isolation` is **completed at source/package scope** with implementation commit `75bda64b2d56a2aed1eded15394dae9e1a1bf74f`. `P9 — Relocation, Thin-Edge Conformance & Integrated Acceptance` is now **completed at source/candidate/package scope** with implementation commit `7ec0935467ba15ca8505c1254bc7cd77da00d975`, packaging-EOL hygiene commit `21b65c29e696f6e171660054f258971d302d0874`, and stable generated-contract hash commit `f1e2cb75737e6fe02f3ca17ecd3b58bd6dcf2864`; P10 alone remains pending.
- Legacy `ARCH-W0` is absorbed by the completed architecture lock; `MIG-P3B` completes with P1; `ACT-I1`/`ACT-I2` map to P6; permanent Activity recovery maps to P5.
- `OPS-D7-STORAGE` remains completed; old `ACT-I0` remains rejected/superseded.

## Execution governance

After onboarding, use the **ten turn-sized phases** defined below as the execution and Shrimp authority. The older five large sections remain only as a detailed scope registry so nothing is discarded.

For every execution turn:
- execute at most one phase;
- produce one concrete outcome plus focused verification;
- reconcile Shrimp and HANDOFF before stopping;
- do not automatically continue into the next phase;
- do not run broad full-suite acceptance unless the active phase requires it.

The first turn of any new chat may perform onboarding/reconciliation and then continue the currently active phase only if its exact next action is already explicit in Shrimp/HANDOFF and no new ambiguity is discovered.

## Live-safety / zero-downtime rule

The running DeveloperV7 is the D7 control plane and must remain available.

Target **zero downtime**.

Use:
- isolated worktrees/clones
- side-by-side builds
- staged artifacts/state
- candidate validation
- atomic cutover
- prevalidated rollback/recovery

Do not stop live Runner/Desktop/Cloudflare for ordinary build, test, migration, or development.

If restart/cutover is unavoidable:
- perform it only at the final validated cutover
- keep it minimal and bounded
- verify replacement before switching
- immediately verify D7 reconnect/health
- if risk of prolonged D7 loss appears, abort cutover and redesign

---

# Turn-sized execution sequence — authoritative

The detailed five legacy phase sections below are retained as a scope registry so no requirement is lost. They are no longer the turn boundaries. Execution and Shrimp use the ten phases below.

1. **P1 — Finalize Source Rebaseline & Canonical Commit**
   - Finish only the already-started rebaseline: recheck the clean candidate, create the canonical rebaseline commit/ref descending from `origin/v7-final`, record commit/tree evidence, preserve recovery refs/backups, reconcile HANDOFF/Shrimp, and stop.
   - No resolver/workspace/activity/auth feature implementation in this turn.
2. **P2 — Resolver Core & Resource Registry**
   - Define and implement the single logical Installation/Resource/Component Resolver and migrate resource discovery/configuration to it, with explicit `developer-managed` vs `system-managed` metadata.
3. **P3 — Single-Entry Startup & Fallback Elimination**
   - Make `Developer.exe` the sole public startup authority for Runner resolution/validation/launch/supervision; remove sibling/AppData/Temp/implicit-root fallbacks and enforce no-hardcode/static contracts.
4. **P4 — Workspace Authority & Durable Ephemeral Workspace**
   - Implement Repository/Ephemeral Workspace semantics, workspace-owned state, isolation, restart/resume, explicit transactional promotion, and no last-repository/fake-project/implicit-git behavior.
5. **P5 — Activity Journal Durability & Recovery**
   - Complete permanent Activity journal recovery and workspace ownership: recover only provably incomplete trailing records, preserve interior-corruption detection, quarantine deterministically, and prevent one bad session from blocking others.
6. **P6 — Live Activity Transport & UI Acceptance**
   - Complete ACT-I1 Runner SSE → Edge → Desktop trusted bridge with revision resume/no polling/no duplicate authority, then ACT-I2 RTL/relative-age/display-path polish without mutating canonical identity.
7. **P7 — ConnectionProfile & Silent OAuth Refresh**
   - Diagnose reconnect root cause; implement exact ConnectionProfile identity, secure credential authority, 90d/365d/≥365d policy, single-flight silent refresh, and per-profile reauthentication semantics.
8. **P8 — Thin Edge Routing + Multi-Origin / Multi-Runner Isolation**
   - Implement the approved Thin Edge architecture while completing concurrent-origin/Runner isolation and Cloudflare separation: preserve one public origin and the existing model-facing tool flow, but remove hand-written/duplicated Runner MCP server semantics from Edge. Route Runner-bound MCP by standard `Mcp-Method` / `Mcp-Name` / `Mcp-Param-Runner` / `Mcp-Param-Lease` headers to Runner-owned `rmcp` Streamable HTTP; keep only auth/security, routing inventory, tunnel selection and observability in the router. Edge-native bootstrap/control behavior must have one SDK-backed MCP authority rather than custom JSON-RPC synthesis. Fix owner-route parity including inherited `/components` and source `/onboarding` gaps. No live cutover in P8.
9. **P9 — Relocation, Thin-Edge Conformance & Integrated Acceptance**
   - Run relocation plus complete architecture/workspace/activity/auth/thin-edge regression matrices; stage and exercise a side-by-side candidate/preview with a real MCP client; prove there is no duplicate hand-written Runner MCP protocol authority in Edge, owner-route parity is coherent, Components/Onboarding/Tools work, and rollback is ready without touching live control-plane availability.
10. **P10 — Staged Migration & Atomic Live Cutover**
    - Perform only the final minimal/atomic cutover after P9 is green; switch the staged Thin Edge + candidate application stack, immediately verify Runner protocol, standard header routing, tunnel, D7 open_repository/invoke/close, Components/Onboarding/Tools, Desktop/UI, Activity and remote auth continuity; rollback on critical failure and reconcile all Shrimp/legacy work.

## Per-turn boundary
- One phase maximum per turn; never start the next phase automatically.
- A phase must have one concrete outcome, focused verification, a Shrimp state update, and a short handoff/next action.
- Broad full-suite tests are not repeated on every turn. Use focused tests during implementation; reserve full integrated matrices for P9/P10 unless a change specifically requires broader regression earlier.
- If an unexpected blocker would make the turn unbounded, record the blocker/evidence and stop at a deterministic checkpoint instead of expanding scope.

## Complete scope mapping
- `ARCH-W0` → P1 architecture lock already recorded; P1 now only finalizes the source baseline.
- `MIG-P3B` → P1.
- Resolver/path/component authority → P2.
- Developer.exe startup/supervision/no-hardcode/fallback removal → P3.
- Workspace + durable ephemeral + promotion/isolation → P4.
- Permanent Activity journal recovery → P5.
- `ACT-I1` + `ACT-I2` → P6.
- Reconnect diagnosis + ConnectionProfile + secure credentials + silent refresh → P7.
- Multi-origin/multi-Runner + grant/outage isolation + Cloudflare Access separation → P8.
- Relocation + complete conformance/regression + side-by-side candidate/rollback validation → P9.
- Final staged migration/cutover + post-cutover control-plane acceptance + Shrimp closure → P10.
- `OPS-D7-STORAGE` remains completed. old `ACT-I0` remains rejected/superseded.
# SCOPE REGISTRY A — Architecture lock + source authority + safe rebaseline

## Goal

Establish one coherent source lineage and freeze the final architecture decisions before broad implementation.

## Included work

### 1. Reconcile all existing Shrimp work

Classify every existing task as:
- implemented
- partially implemented
- pending
- blocked
- obsolete/superseded

Do not infer completion from task labels alone.

### 2. Final architecture decision for DeveloperV7

Lock these invariants:

**One product / one public executable**
- exactly one public entrypoint: `Developer.exe`
- Runner may remain a separate OS process only as an internal supervised implementation detail

**No physical path as architectural contract**
No fixed:
- drive letter
- `C:\` / `D:\`
- install root
- state root
- temp root
- component root
- browser root/profile
- repository root
- workspace root
- Runner subpath
- `LOCALAPPDATA` or `TEMP` runtime authority

Current `D:\DeveloperV7\...` paths are deployment facts only.

**Single resolution authority**
Desktop, Runner, Browser, Cloudflare, Shrimp, Node, GitNexus and jobs must not independently synthesize physical paths.

Define one Installation / Path / Component Resolver authority based on:
- logical identity
- authoritative metadata
- component activation
- validated resolved resources
- explicit `developer-managed` vs `system-managed`

System Git and Microsoft WebView2 may resolve outside Developer-owned storage when explicitly `system-managed`.

**Startup authority**
`Developer.exe` must:
1. resolve installation/config/state authority
2. resolve internal Runner by logical identity
3. validate version/integrity/compatibility
4. launch and supervise Runner
5. pass resolved resources/context
6. surface resolution/repair errors

Runner must not independently fall back to AppData/Temp/another implicit root.

### 3. Final Workspace architecture decision

Every model Work Session has exactly one Workspace.

Workspace kinds:
- Repository Workspace
- durable Ephemeral Workspace

Ephemeral Workspace must have independent:
- folder/root
- Activity
- Journal
- Plan/Shrimp
- executions/logs
- resume state

Rules:
- no fallback to last repository
- no fake Project
- no automatic `git init`
- promotion to Repository Workspace only explicit + owner-authorized
- old ACT-I0 Journal-filtering isolation remains rejected

Compare and choose explicitly:
- `open_workspace(repository | ephemeral)`
- or `open_repository` + `open_ephemeral_workspace`

Do not optionalize repository inside `open_repository` merely for convenience.

### 4. Final Remote/Auth architecture decision

Product requirements:
- OAuth access token = 90 days
- refresh token = 365 days
- client registration >= 365 days
- `revokeExistingGrants=false`
- silent refresh while refresh authorization remains valid
- repeated interactive reconnect before refresh expiry = failure

Do not blindly change TTL constants; current source already encodes 90d/365d/365d.

Cloudflare Access and MCP OAuth remain separate lifecycles.

Define first-class `ConnectionProfile` identity from exact:
- OAuth issuer
- resource/public_origin
- OAuth client identity

No global token slot.

### 5. Source authority / MIG-P3B

Execute `MIG-P3B` preservation-first:

- no in-place reset/checkout/rebase
- do not discard meaningful tracked/untracked recovered source
- do not assume clean `main` alone is authoritative
- preserve current meaningful source/planner evidence before Git metadata changes
- reconstruct/reconcile in isolated clone/worktree
- reconcile generated outputs from canonical contract authority
- port current valid ACT/CF/recovered work deliberately
- reach one coherent Git lineage
- compile/test before canonical cutover

## Phase 1 locked decisions and source-authority record

### Architecture lock
- Public product boundary: exactly one public executable, `Developer.exe`; Runner remains an internal supervised process only.
- Runtime physical paths are deployment facts, never architectural identities. All Developer-managed logical resources converge on one Installation / Resource / Component Resolver in Phase 2; system Git, Windows system binaries and Microsoft WebView2 may remain explicit `system-managed` resources.
- Startup authority remains `Developer.exe`: resolve installation/config/state, resolve the internal Runner by logical identity, validate version/integrity/compatibility, launch/supervise it, pass resolved runtime context, and surface repair errors. Runner may not invent an AppData/Temp/sibling fallback authority.
- Workspace public API decision: retain `open_repository(repository)` for Repository Workspace and add a distinct `open_ephemeral_workspace` for durable no-repository work. Internally both converge on one Workspace abstraction. `open_repository` does not gain an optional repository parameter. This preserves explicit Git capability semantics and avoids a compatibility/fallback ambiguity.
- Every Work Session has exactly one Workspace. Ephemeral Workspace is durable and independently owns Activity, Journal, Shrimp/Plan, executions/logs and resume state; there is no last-repository fallback, fake Project, implicit Git initialization or implicit promotion.
- Remote/Auth identity is `ConnectionProfile = exact(OAuth issuer, resource/public_origin, OAuth client identity)`. There is no global token slot. Cloudflare Access and MCP OAuth remain separate lifecycles. Required policy remains access token 90 days, refresh token 365 days, client registration >=365 days, `revokeExistingGrants=false`, and silent refresh while the refresh authorization remains valid.

- **Thin Edge architecture amendment (2026-11-03):** the public Cloudflare layer remains necessary for one-origin multi-Runner auth, security, routing, tunnel selection and observability, but it must not remain a second hand-written MCP server authority. Runner-bound MCP protocol semantics belong to Runner/`rmcp::StreamableHttpService`. Routing may inspect the standard MCP routing headers (`Mcp-Method`, `Mcp-Name`, and schema-derived `Mcp-Param-*`) but must not parse Runner-bound JSON-RPC bodies, synthesize Runner `tools/list` / `server/discover` / structured tool responses, or duplicate Runner protocol state. `runner` selection becomes an explicit schema-routed header (`x-mcp-header: Runner`); lease-bound calls retain `x-mcp-header: Lease`. Genuinely Edge-owned bootstrap/control tools such as Runner inventory/diagnostics remain in the same Worker deployment but behind a separate official `@modelcontextprotocol/server` v2 web-standard Control MCP handler, which is their sole MCP authority; the router itself remains protocol-transparent for Runner-bound requests. Public schemas come from one generated/shared contract, not the current custom `mcp-static.ts` façade. This amendment is implemented in P8, proven side-by-side in P9, and deployed only in P10.

### Legacy task reconciliation
- `OPS-D7-STORAGE`: implemented/completed; do not reopen.
- `ARCH-W0`: architecture-review intent is implemented by the Phase 1 lock above and absorbed into P1.
- `MIG-P3B`: executed by the preservation-first rebaseline in this phase; completion requires isolated candidate validation and one coherent Git lineage.
- `ACT-I1`: partially implemented source exists (`runner/src/activity_transport.rs`, Edge/Desktop/UI changes) but acceptance is not established; remains mapped to P3.
- `ACT-I2`: partial UI/source changes exist but acceptance is not established; remains mapped to P3.
- Permanent Activity journal recovery: pending and mapped to P3.
- old `ACT-I0`: rejected/superseded; must not be revived.

### Source authority and duplicate-authority catalogue
- Pre-rebaseline local `main` and `origin/main` are the same legacy 20.5 commit: `bc741587fb97c4ad8ab944203a71c0b126bd3f09`. They are a separate lineage from the coherent v7 branch and are preserved as recovery/history evidence, not as the final source base.
- `origin/v7-final` at `99e031a943d6e9acee60a31d4efa2e13db103aba` is the coherent v7 source baseline: it retains the v7 contract, patched dependencies, setup/tooling, docs/tests and other committed files absent from the mixed working tree.
- The recovered working tree contains later but incomplete implementation evidence. Meaningful tracked modifications and untracked source are preserved, while `.developer/`, `.gitnexus-claude/`, Desktop `bin/` and `obj/`, `dist/`, `target/` and similar generated/cache state are not canonical source.
- Preservation evidence was created outside the repository at `D:\Developer\Backups\p3b-v7\2026-11-02-p1`: Git bundle SHA-256 `700FE74BFD23FC170B6671CA3B27461A9A867BAB5D503558E652ED3D21F19527`, tracked binary patch SHA-256 `587C2BCFFCDEBDD78895D556E9AD3C14BC38ADB7BAD4140864F937C1B90B67C7`, and verified 89-entry meaningful-untracked archive SHA-256 `E245957756A856B96C876A0577CA8F5AB4E14B0274D2002D387F7EB98F7E1AAA`.
- Isolated validation proved the broad recovered overlay is not a coherent source generation: it references later Work Session/Activity/contract APIs that are missing from the recovered snapshot. Therefore incomplete ACT/semantic-session changes are preserved for later reconciliation and map to P5/P6 as appropriate; they are not promoted into the P1 canonical baseline.
- Confirmed runtime path-authority violations to remove in P2/P3 as appropriate: `desktop/Developer.Desktop/AgentProcessHost.cs` resolves `repository-runner.exe` as an executable sibling; `DesktopConfiguration.cs` resolves static content/config from executable adjacency and fallback chains; `ChannelConfiguration.cs` falls back to `LOCALAPPDATA`; `runner/src/agent_lifecycle.rs` independently derives packaged state from `LOCALAPPDATA`; `runner/src/host_job.rs` roots managed-execution state in OS temp; Windows shell helper startup is coupled to `current_exe`/its parent and must be reviewed under the resolver/startup contracts.
- Explicit non-violations/exceptions: `%SystemRoot%\System32\wsl.exe` is a system-managed OS resource; build-time `target`/`dist` paths, tests/fixtures and provably disposable temporary scratch do not become runtime authority.
- Final P1 source authority is `rebaseline/p1-canonical`, a coherent lineage descending from `origin/v7-final` `99e031a943d6e9acee60a31d4efa2e13db103aba`. The legacy 20.5 lineage and incomplete recovered implementation remain preserved and reachable as recovery evidence.
- Rebaseline source commit: `4d9306bdf16a7ab14bd2db5656415d5019a4c627`.
- Rebaseline source tree: `a08842ec89e78a20b7328f520a0ced5d286883a7`.
- P1 HANDOFF closure commit: `7e97ee2688f4cc6b239bb0cfd15ec4ebd7f74354`.
- P1 HANDOFF closure tree: `12674b182f61387e722ab1199f14780612239707`.
- Canonical ref: `rebaseline/p1-canonical` → `7e97ee2688f4cc6b239bb0cfd15ec4ebd7f74354`; ancestry check from `99e031a...` returned exit 0.
- Recovery ref remains reachable: `recovery/pre-p1-2026-11-02` → `dd0e75ba0c67ad6b5708b92a41c75c6e5e577279`.
- Verification evidence: focused P1 regression job `9c382e99f7654d599bd817999a900b41` exit 0; Desktop x64/bootstrap job `47d4eaed810841a4af205f015d5cf3e6` exit 0; final contract-sync/diff-integrity job `0c9581c2094944e9b3c77c3220fd60bd` exit 0.

### Phase 1 acceptance

- architecture decisions above are explicit and internally consistent
- all Shrimp statuses reconciled
- source-level hardcode/fallback/duplicate authorities are catalogued
- repository source lineage is coherent
- meaningful recovered work is not lost
- no broad feature implementation occurs before coherent baseline
- live DeveloperV7 remains healthy

---

# SCOPE REGISTRY B — Unified resolver + single-entry startup/runtime architecture

## Goal

Implement the one-product/one-entrypoint runtime model and eliminate duplicate path authority.

## Included work

### 1. Unified Installation / Resource / Component Resolver

Introduce one authoritative resolution layer for logical resources such as:
- `core.runner`
- `component.browser.chrome`
- `component.remote-access`
- `component.shrimp`
- `component.gitnexus`
- `state.instance`
- `state.jobs`
- `state.temp`
- `browser.profile`
- Workspace resources

Resolved resource must carry enough validated metadata to distinguish:
- logical identity
- management: developer-managed/system-managed
- resolved path
- version
- integrity/digest where applicable
- authority/source

Different components may live in unrelated folders/drives.

### 2. Remove duplicate/fallback path authorities

Eliminate runtime dependence on:
- executable sibling assumptions
- fixed Runner filename/subpath
- fixed install/component/browser roots
- `LOCALAPPDATA` fallback as runtime authority
- `TEMP`/OS temp for durable state
- independent path construction in Desktop/Runner/providers/jobs
- fixed component subpath assumptions in consumer modules

Provisioning defaults may exist only as explicit first-install placement choices, not hidden runtime contracts.

### 3. `Developer.exe` startup orchestration

Implement:
- resolve installation/state/config
- resolve Runner by logical identity
- validate version/integrity/compatibility
- launch/supervise Runner
- pass resolved runtime context
- preserve crash isolation / Job Object supervision where appropriate
- no independent Runner fallback authority

### 4. Static no-hardcode contract

Add automated checks preventing runtime reintroduction of:
- fixed drive letters
- AppData/Temp assumptions
- fixed install root
- fixed component subpaths
- duplicate logical-id -> physical-path construction outside resolver

Allow only narrowly explicit:
- tests/fixtures
- docs/examples
- system-managed discovery
- non-authoritative disposable temp
- explicit remote sandbox environment contracts

### P2 completion record — Resolver Core & Resource Registry

- P2 source commit: `372f6a7863bdaa7ed3e19d257176b2775bc075c4`.
- P2 source tree: `7e4c77e65c703c3e8b0958a6f0c4788dd432a33c`.
- Parent: P1 canonical closure `7e97ee2688f4cc6b239bb0cfd15ec4ebd7f74354`.
- One Runner-side `Resolver` now resolves logical resources with explicit logical identity, management class, physical path, optional version/integrity and authority metadata. It reuses component receipts/activations rather than creating a second persisted registry.
- Instance resources are explicit and independently rooted: `state.instance`, `state.jobs`, `state.temp`, and `browser.profile`. Cross-instance tests prove distinct instance roots do not share managed state.
- Durable managed-execution state now resolves from `state.jobs` under explicit instance `config_dir`; production `host_job` no longer uses OS Temp as durable authority, and all production call sites pass instance authority explicitly.
- Component consumers migrated in P2 include system Git selection, release capability resources, remote-access Cloudflared, and browser readiness/activation. Direct production bypass through `components::resource` is statically prohibited for migrated consumers.
- System Git fallback is explicit `system-managed` discovery. Developer-managed Cloudflared no longer falls back to an arbitrary executable search path.
- P3 remains responsible for public `Developer.exe` startup orchestration and removal of Desktop/Runner sibling/AppData/other startup fallbacks. No P3 cutover/startup implementation was performed in P2.
- Live Runner is intentionally still the pre-P2 deployed version until the final staged cutover; source acceptance does not mutate live runtime placement.
- GitNexus final index completed successfully. `detect-changes` reports 16 changed files, 78 changed symbols, 157 affected execution flows and critical graph risk; this drove extra Native/Activity regression coverage. FTS/VECTOR optional extensions were unavailable, but structural indexing and change mapping completed.
- Verification: focused resolver/jobs/components/release job `83652f40e220454b977155993cb11ab5` exit 0; final resolver + all-targets Clippy job `3b027dfe9b454f7b98ef5b6bf8a106c5` exit 0; Native managed-execution wait tests in job `3557a541bd9848c6ab6404f6a52aa4f3` passed 4/4; final Activity multi-job + all-targets Clippy job `7d02ddd32c694ad18baaf57b51c55515` exit 0.
- `semantic_session.rs` is not part of the current compiled module graph; its host-job signatures were kept source-compatible, but zero-test filters are not counted as acceptance evidence.
- Canonical P2 closure ref: `rebaseline/p2-resolver` (created from the subsequent HANDOFF closure commit).
### Registry B integrated acceptance — P2 + P3

- exactly one public executable model is implemented
- Runner remains internal/supervised
- all relevant consumers use resolver authority
- components can resolve from independent roots
- system-managed resources remain explicit
- static no-hardcode tests pass
- live version remains available until final validated cutover

---

# SCOPE REGISTRY C — Workspace authority + Activity reliability/live UX

## Goal

Make Workspace the semantic execution boundary and complete Activity correctness, durability and UI behavior.

## Included work

### 1. Workspace identity/model

Implement stable Workspace identity independent of raw repository path.

Repository Workspace:
- real registered repository semantics
- Git-specific capabilities available

Ephemeral Workspace:
- durable non-Git folder
- own Activity/Journal/Plan/executions/logs
- resumable across app/Runner restart
- no fake Project
- no automatic Git init
- no last-repository fallback

### 2. Public API

Implement the Phase-1-selected API shape while preserving clear repository semantics.

If compatibility allows, preferred clear split may remain:
- `open_repository`
- `open_ephemeral_workspace`

Internally unify both through Workspace abstraction.

### 3. Workspace-owned state

Move semantic identity away from repository-path hashing where inappropriate.

Workspace identity must own:
- Work Session binding
- Activity
- Journal
- Plan/Shrimp
- execution/job state
- continuity/resume
- provider working-directory context

Repository-only capabilities must remain gated to Repository Workspace.

### 4. Ephemeral lifecycle + promotion

Implement:
- create
- open/resume
- archive/delete
- promotion to repository

Promotion:
- explicit
- owner-authorized
- transactional
- refuses unsafe active work/jobs
- leaves original authoritative state intact on failure/cancel
- enables repository-only capabilities only after successful transition
- no hidden duplicate writable roots

### P4 completion record — Workspace Authority & Durable Ephemeral Workspace

- P4 implementation commit: `af687fd9507bea1aedbe1814d148d83d2161853a`.
- P4 implementation tree: `65059513bdfd575200101a3914f1130945c99c98`.
- Parent is exactly the Windows-only no-legacy baseline `3c0ea5786e95e6394ee88a1b357e916fc1feaee7`; ancestry check returned exit 0.
- Workspace is now the semantic runtime/state boundary. Repository Workspace identity is stable independently of raw physical path, and durable Ephemeral Workspaces have independent registered roots without fake Projects, last-repository fallback, or automatic Git initialization.
- Public API preserves explicit `open_repository(repository)` and adds distinct `open_ephemeral_workspace` plus `manage_workspaces` for list/archive/delete/explicit promotion. Contract generation is authoritative; Runner/Edge/UI generated schemas are synchronized.
- Lease/runtime authority is workspace-bound. Activity/journal roots, continuity cursors, managed execution/log state, provider working directory, and ephemeral Shrimp `DATA_DIR` scope resolve from Workspace identity rather than raw-path hashing.
- Repository-only capabilities are gated for Ephemeral Workspace: GitNexus readiness, Project skill mutation, and Project learning are absent from the ephemeral catalog. File/execution providers continue to operate against the ephemeral workspace root.
- Promotion is explicit and confirmation-gated, requires an already-existing exact Git worktree, refuses live lease/running-job state, performs no implicit `git init`, atomically transfers the same `workspace_id` into Project registration, and leaves the original ephemeral registration intact when validation/save fails.
- Focused P4 acceptance job `0827e1da32cf4c11bd3f5051cc707370` exit 0: 6/6 Workspace tests plus ephemeral capability/Shrimp scoping, failure-safe promotion/state preservation, job/log isolation, and workspace-bound continuity paging all PASS.
- Activity transport regression job `b916b0f42a9e4eaa94667f54cbdaef2c` exit 0: 4/4 focused transport tests PASS with Workspace-registered Activity authority.
- Final engineering gate job `0538453a05bd475bbe01c8593ac23cd0` exit 0: `cargo fmt --check`, Runner all-targets Clippy with `-D warnings`, `cargo xtask sync`, Edge TypeScript, UI TypeScript, and `git diff --check` all PASS. Contract sync is stable at SHA-256 `72e69f2f3607c1ea5cbe887812b62735230ee768150d5603acc413584daa0258`, 224 generated types, 6 Runner public tools.
- Active-source negative scan found no raw repository-path identity fallback in Activity/jobs/continuity. The only production `git init` is the pre-existing explicit `manage_projects initialize_repository` action; P4 promotion itself contains no initialization path.
- GitNexus structural evidence for the clean P4 clone was not current/usable: the registered project points at the intentionally dirty legacy primary and the older P3 graph had degraded FTS, so P4 used direct source/LSP-style evidence and focused tests rather than reindexing the wrong authority.
- No live Runner/Desktop/Tunnel/package/cutover was changed. Broad P9/P10 integrated acceptance was intentionally not pulled forward; the inherited no-legacy full-gate managed-execution architecture oracle recorded above remains separate from P4.
- Shrimp task `80d6295a-ee24-40f0-81f3-2988e41c7d3a` is completed. P5 permanent Activity journal recovery is next and was not started in this turn.

### 5. Permanent Activity journal recovery fix

Known defect:
A prior Work Session ended with a 5,136-byte all-NUL trailing record after Runner failure and caused `open_repository` for the entire repository to fail. The corrupt abandoned journal was removed as immediate recovery.

Permanent behavior:
- crash/interrupted append/truncated final JSON/zero-filled trailing extent must never block future repository/workspace open
- recover/quarantine only a provably incomplete trailing record
- interior committed-history corruption must still fail loudly or be explicitly quarantined
- one abandoned Activity session must not block all future Work Sessions
- recovery semantics deterministic and tested

Required regressions:
- truncated final JSON
- all-NUL trailing extent
- interrupted final record
- valid multi-session history
- interior corruption remains detectable

### P5 completion record — Activity Journal Durability & Recovery

- P5 implementation commit: `0475b8a05f761b651c1d4eb7170bd798855f7200`.
- P5 implementation tree: `7e016172b376e3e92e4090d6fa5b9ec1d6ce6190`.
- Parent is exactly the P4 closure `f44d9a269f70c68b861eb058220a3634999e509e`.
- Activity JSONL newline framing is now the explicit commit boundary for recovery. Only a non-newline-terminated final extent is eligible for repair, and every earlier committed record must parse successfully before any mutation occurs.
- Recovery preserves the exact incomplete tail in a deterministic private quarantine sibling keyed by committed byte offset plus SHA-256 digest, then truncates only that tail. A journal containing only an uncommitted initial extent is quarantined and removed explicitly so it cannot block valid history.
- Newline-terminated malformed committed history is never silently repaired: replay and continuity still fail, source bytes remain unchanged, and no recovery quarantine is created for that committed corruption.
- The shared recovery parser now covers normal replay, continuity material, operation-event replay, prior-host-session lookup, and snapshot journal inspection rather than leaving independent readers that could bypass recovery semantics.
- Final P5 verification job `57b6272399294bd999e05e052fb7c144` exit 0: 7/7 recovery regressions PASS, including truncated final JSON, the historical 5,136-byte all-NUL trailing extent, a complete-but-unterminated interrupted final record, valid multi-session history with one damaged session, a wholly uncommitted abandoned session, interior committed corruption detection, and cross-workspace isolation. Existing continuity paging and terminal operation-event replay regressions PASS; 6/6 Workspace tests PASS; `cargo fmt --check`, Runner all-targets Clippy with `-D warnings`, and `git diff --check` PASS.
- `verify_engineering` reported declared proof complete for the source claim. GitNexus `detect_changes` was attempted, but the registered `p3b-v7` graph points at a separate checkout and rejected the authoritative clean clone as a worktree; the wrong checkout was not reindexed or treated as source evidence.
- No live Runner/Desktop/Tunnel/package/cutover changed, and no P6 SSE/UI implementation was started. Broad integrated acceptance remains reserved for P9/P10.
- Shrimp task `fd0b7345-71b3-4e5a-bff2-f759a0cab486` is completed. P6 — Live Activity Transport & UI Acceptance is next and remains pending.

### 6. ACT-I1 — live Activity

Complete existing `ACT-I1`:

- preserve Runner Activity SSE
- Edge forwards/streams SSE correctly
- Desktop does not buffer infinite SSE through WebResourceRequested
- Desktop host subscribes to Runner SSE and pushes typed Activity events through existing trusted bridge
- no polling
- no second Activity authority/store
- reconnect resumes from revision without duplicate application
- live acceptance: new Activity appears without manual Refresh

### 7. ACT-I2 — Activity/UI polish

Complete existing `ACT-I2`:

- Persian Activity prose RTL only where appropriate
- English remains LTR
- compact relative age beside timestamps
- display raw Win32 paths without `\\?\` prefix
- never mutate canonical identity/path values for display convenience
- UNC display normalization correct

### P6 completion record — Live Activity Transport & UI Acceptance

- P6 implementation commit: `bbc949f01d71c94321834b2fb3b7833a5c468aa8`.
- P6 implementation tree: `3b6d74aaf1f6e62ba74a9c593279fef1bee73400`.
- Parent is exactly the P5 closure `5e901333e88842d6a3b5a5d41aa292b31c42eade`.
- Runner remains the sole Activity authority. The existing event-driven Runner SSE and Edge streaming path are preserved, with revision IDs and `Last-Event-ID` resume semantics; no polling or second Activity store was introduced.
- Desktop now owns an explicit native Activity SSE subscriber in `ActivityStreamBridge`: it uses `ResponseHeadersRead`, retains only the latest revision for reconnect, forwards full snapshots, suppresses duplicate event IDs, and cancels subscriptions with Desktop lifecycle.
- `LocalOwnerTransport` now intercepts accidental Activity EventSource requests before the finite `ResponseContentRead`/byte-array path and returns 204, so an infinite SSE response is never buffered through `WebResourceRequested`.
- The existing trusted `DesktopBridge` carries typed `developer.desktop.event` Activity messages onto the WebView UI dispatcher. The shared UI observer selects this bridge only on Desktop and keeps native `EventSource` through Edge for the web surface; both use the same Activity snapshot parser and revision de-duplication.
- ACT-I2 presentation is complete: human Activity narrative/checkpoint text uses automatic bidi direction, compact relative age is shown beside relevant timestamps, and extended Win32/UNC prefixes are normalized only for display. Canonical repository/workspace identity and filter values are not rewritten.
- Final P6 engineering gate `9f8685aaa45f4630a4d09f05daef39db` exit 0: Rust formatting and all-targets Clippy with `-D warnings`, Edge/UI TypeScript, production Vite build, Desktop x64 build with 0 warnings/0 errors, 23/23 bundled UI/Desktop/Edge contract tests, Runner SSE identity/no-poll observation plus 4/4 Activity transport tests, and `git diff --check` all PASS.
- Rendered candidate browser acceptance verified Persian Activity narrative and checkpoint prose compute RTL, English Activity narrative computes LTR, compact relative ages render beside timestamps, and an extended UNC source path is displayed as ordinary UNC. The temporary visual harness was removed after acceptance.
- Side-by-side live acceptance job `beee4bace32e4c54bac354cb1e4c70ac` exit 0 used the compiled candidate Desktop subscriber against the currently running Runner without replacing installed binaries: baseline revision `93eaed102e09a956af5e4709cb09aca74457f1869c17cc474be6a9b1c07f2c34` was established, then a newer full Activity snapshot revision `98f5fc9c8b73f6f8eb546ec7f778a9460469a618ccae92946483ca439420c81b` arrived from subsequent real work without manual Refresh.
- `verify_engineering` reported declared proof complete for the source claim. GitNexus `detect_changes` was attempted, but the registered `p3b-v7` graph belongs to a separate checkout and rejected the authoritative clean clone as a worktree; no wrong-authority reindex was performed.
- No installed Runner/Desktop/Tunnel/package was cut over or replaced. Shrimp task `0a35e28a-a11e-4527-89c5-9065ec41a7c2` is completed. P7 — ConnectionProfile & Silent OAuth Refresh is now **in_progress** and its exact WIP checkpoint follows.


### P7 completion record — ConnectionProfile & Silent OAuth Refresh

- P7 implementation commit: `2d356a8e96e9b3855a2560e3216be1e9004cf4ad`.
- P7 implementation tree: `cd3c83d47078c348194c364cd7028d97091ea55e`.
- Parent is exactly the P6 closure `599feed04f23ee6989cd09501be5f5b08ce6524a`.
- Repository-hygiene correction `80497930c912dc2c2a0b966cfbbff3acd9ff98d6` / tree `df9ecaf0695a257dd6a0bdd8e64fb565e52b9949` removes accidentally captured reproducible `ConnectionProfileTests` `bin/obj` outputs and adds explicit ignore rules; no P7 runtime logic changed in that correction.
- `ConnectionProfile` identity is exact `(OAuth issuer, resource/public_origin, OAuth client identity)` with no global token slot. Per-profile metadata is durable and non-secret; access token, refresh token and optional client secret live only in a DPAPI-protected native credential envelope.
- Native authorization performs protected-resource and authorization-server discovery, exact issuer/resource binding, loopback callback state validation, PKCE S256, first-use DCR, persisted client reuse and authorization-code exchange. OAuth secrets do not cross into WebView contracts.
- Silent refresh is proactive/on-use near access expiry, single-flight per exact profile, preserves a prior refresh token when the provider does not rotate it, and keeps credentials intact across retryable provider/network outages. Refresh expiry or `invalid_grant` transitions only that exact profile to `reauthentication_required`.
- Managed OAuth reconciliation keeps access-token lifetime `2160h` (90d) and grant/session duration `8760h` (365d), keeps DCR enabled and preserves unrelated owner-managed OAuth settings. No source change shortens the locked client-registration policy or revokes existing grants.
- Fresh final verification: job `5be27d118065426d97f7eaeea0826e58` exit 0 with all 11 ConnectionProfile PASS markers; job `d4226940ed484f08be2390d69fb48e47` exit 0 with Rust fmt, setup Clippy `-D warnings`, and OAuth tests 3/3; job `36e138bf2915410e877c45f902b5ed0e` exit 0 with Edge/UI TypeScript, production Vite and setup-first-run 8/8; job `6be9fafe3a084e108696f3ddc8e71f4a` exit 0 with Desktop x64 Release build 0 warnings/0 errors plus `git diff --check`.
- `verify_engineering` reported declared proof complete for the P7 source claim. GitNexus is missing for this isolated source clone, so no wrong-authority reindex was performed.
- Read-only deployed evidence remains: public origin `https://mcp.7x0.ir`, issuer `https://arshamdadvand.cloudflareaccess.com`, Managed OAuth enabled, DCR/loopback DCR enabled; no live Access/Worker/Runner/Desktop/Tunnel/package mutation or cutover occurred during P7.
- Shrimp task `27b5d9c7-bc98-4d5e-a522-cd8a3175833c` was verified **completed** with score 98. Canonical P7 closure ref is `rebaseline/p7-oauth-profile`.
- P8 task `150f2cac-05ed-4d82-b913-95bc204753d6` remains pending. Thin Edge redesign, multi-origin/multi-Runner routing, `/components`, `/onboarding`, and deployed/source UI-skew work were not pulled into P7.

### Phase 3 acceptance

Workspace matrix must prove:
- repository A cannot contaminate B
- ephemeral X cannot contaminate Y
- no-repo work never falls back to last repository
- ephemeral resume survives restart
- promotion preserves correct state
- failed promotion leaves original intact
- one workspace delete/archive cannot affect another

Activity tests and live Activity/UI acceptance all pass.

---

# SCOPE REGISTRY D — Long-lived OAuth + multi-host/multi-Runner connection authority

## Goal

Eliminate unnecessary reconnects and make multiple Developer hosts/connections first-class and isolated.

## Included work

### 1. Reconnect root-cause diagnosis

Determine actual cause using evidence, including:
- deployed Worker still using old policy
- refresh token not persisted
- client re-registering unnecessarily
- global token/profile overwrite
- issuer/resource/public_origin missing from key
- no proactive refresh
- `invalid_grant` incorrectly causing global reconnect
- app restart losing ConnectionProfile
- Cloudflare Access browser-session issue vs MCP OAuth issue

Do not assume source equals deployed Worker.

### 2. ConnectionProfile model

Each profile keyed by exact:
- OAuth issuer
- resource/public_origin
- OAuth client identity

Each profile independently stores secure credential material.

Non-sensitive metadata may persist separately.

### 3. Secure secret handling

Never expose access/refresh/client secrets in:
- Activity
- logs
- URL
- command line
- repository files
- RUNNERS
- ordinary localStorage

Use platform/client secure credential storage.

Do not create an unnecessary parallel server database.

Authorities remain:
- OAUTH_KV/provider = provider grant/token authority
- RUNNERS = routing inventory
- secure client credential store = client credential authority
- client metadata store = non-sensitive profile metadata only

### 4. Silent refresh lifecycle

Implement:
- proactive/on-expiry silent refresh
- single-flight refresh per ConnectionProfile
- valid refresh window must not require interactive reconnect
- `invalid_grant`, revocation or refresh expiry marks only that profile ReauthenticationRequired
- other profiles remain usable
- connection outage must not delete credentials

### 5. Multi-origin + multi-Runner behavior

Support simultaneously remembered/connected:
- Connection A -> Machine A1/A2
- Connection B -> Machine B1
- Connection C -> Machine C1/C2

Rules:
- one origin never overwrites another
- new authorization does not revoke prior grants
- revoke/disconnect affects selected profile only
- outage isolation between profiles
- multiple Runners under one public_origin use same OAuth connection
- switching Runner requires no new OAuth login
- no server-side global active Runner
- selection is explicit and request/tab/session scoped

### 6. Cloudflare Access separation

Cloudflare Access protects interactive `/authorize` and Owner UI.

MCP OAuth provider independently owns:
- client registration
- authorization grants
- access tokens
- refresh tokens
- token refresh/revocation

Do not solve MCP reconnect merely by extending Cloudflare Access browser session.


### 7. Thin Edge MCP routing authority

P8 owns the architectural simplification; do not pull it into P7.

Target responsibilities:
- Runner remains the MCP protocol authority for Runner-bound work and serves it through `rmcp` Streamable HTTP.
- Edge router may authenticate, enforce origin/security policy, resolve routing inventory, select tunnel/Runner and collect observability.
- Edge router may inspect standard routing headers but does not parse Runner-bound JSON-RPC bodies.
- Parameters used for routing must be represented in the public schema with `x-mcp-header`: at minimum `Runner` for pre-lease Runner selection and `Lease` for lease-bound calls.
- Edge no longer hand-builds Runner-facing `tools/list`, `server/discover`, structured tool responses, transport JSON-RPC errors or duplicate Runner tool schemas.
- Edge-native bootstrap/control capabilities use one official `@modelcontextprotocol/server` v2 web-standard Control MCP handler in the same Worker deployment and one generated/shared public contract. This is the actual MCP authority for those control tools, not a façade duplicating Runner semantics; do not introduce a separate control process/service unless P8 evidence proves the Worker SDK path insufficient.
- Existing one-public-origin UX remains: the model still calls `manage_runners`, `open_repository(runner=...)`, then lease-bound tools; routing complexity does not leak into model prompts or require endpoint switching.
- The inherited `/r/<runner>/components` 404 is fixed during the same owner-routing cleanup. GET/PUT must reach the selected Runner under the existing auth/origin rules.
- Do not add another persistent routing database. Existing routing inventory remains the authority unless P8 evidence proves a concrete gap.
- No live Worker/Runner/Tunnel/Desktop replacement or restart is permitted in P8.

P8 implementation sequence:
1. Add/verify `x-mcp-header: Runner` on Runner-selecting public tool inputs and prove client emission of `Mcp-Param-Runner`; preserve `Lease`.
2. Separate the Edge router from Control MCP behavior.
3. Replace custom protocol synthesis/parsing with SDK-backed control authority plus raw Runner forwarding.
4. Remove obsolete duplicate MCP schema/response code only after focused parity tests are green.
5. Fix/declaratively cover owner routing including Components.
6. Run multi-origin/multi-Runner/OAuth isolation acceptance entirely side-by-side/preview.

P8 acceptance adds:
- one public origin and current model-facing D7 flow remain unchanged;
- Runner selection and lease routing are standard-header-driven with no global active Runner;
- Runner-bound MCP request/response bodies pass through Edge without custom JSON-RPC parsing/synthesis;
- Runner/`rmcp` is the sole Runner-bound MCP protocol authority;
- Control MCP owns only genuine Edge bootstrap/control capabilities through an SDK-backed implementation;
- `/components` GET/PUT and Tools UI are healthy;
- no live control-plane mutation occurred.


P8 codebase-wide impact gates — mandatory before deleting the old façade:
- **Contract-first migration:** change `CONTRACT.json` first and regenerate `runner/src/contract.rs`, `edge/src/contract.ts`, and `ui/src/types/contract.ts` only through `cargo xtask sync`. Public-root and managed-Runner projections must be explicit: public pre-lease tools require `runner` plus `x-mcp-header: Runner`; managed `/r/<slug>` inputs may keep `runner` optional.
- **Runner routing assertion:** Runner must accept an absent `runner` for old-Edge compatibility, but when present it must equal Runner self slug before execution. This removes the current Edge body rewrite/delete dependency without allowing misrouting.
- **Tasks are an explicit decision surface:** current public Edge discovery advertises tools/events but not Tasks while Runner implements Tasks and Edge contains task routing. P8 must either advertise and fully route Tasks or remove the non-advertised public path; no half-enabled state.
- **Task routing:** `tasks/get|update|cancel` route from standard `Mcp-Name = taskId`, with Runner-prefixed task identity validated. `subscriptions/listen` taskIds are a separate blocker: current TypeScript SDK support for extension-owned `taskIds` is incomplete. Do not remove the existing route until P8 proves upstream support, deliberately selects a non-subscription/poll policy, or records one narrowly scoped extension adapter. No silent notification loss.
- **MCP Events remain control-plane semantics:** move `events/list` and authenticated subscribe/unsubscribe behind the Control MCP/custom SDK request surface where supported, preserving hashed Access principal, auth expiry, webhook delivery and Runner event-state authority.
- **Activity transport is preserved:** Thin Edge still carries request timing/SHA metadata, strips downstream `Set-Cookie`, records the Runner response receipt and streams long-lived subscription responses without buffering. Use `Mcp-Method` to classify subscription streams rather than generic body parsing where possible.
- **Owner REST parity is classified and enforced:** maintain a manifest/gate classifying every Runner owner route as proxied, composed, internal or not-public. Current source is missing public Edge proxies for both `/components` and `/onboarding`; `/events` and `/activity/receipt` are intentional internal paths. A new Runner owner route may not ship without an explicit Edge classification/test.
- **UI boundary:** internal UI MCP calls use `/r/<slug>` and must remain compatible; owner UI depends directly on Onboarding, Components, Projects, Capabilities, Activity, Execution, Network, Credentials, Learnings, Usage and Workers AI routes. Route cleanup must not merge these owner APIs into public MCP.
- **Security boundary:** Access/JWKS verification happens before routing/forwarding; public client credentials/cookies never become Runner credentials. Edge forwards only Runner service credentials plus approved Origin/tracing/MCP routing headers and strips downstream cookies.
- **Diagnostics/observability:** `manage_runners`, `get_logs`, tunnel health and Activity observability remain available. `diagnose_runner` must stop constructing hand-written MCP discovery bodies and use an official client/SDK protocol probe or another equally strong MCP-health check.
- **Error authority:** Runner/`rmcp` owns Runner protocol validation/errors; Control MCP SDK owns Control protocol errors; Thin Router owns only routing/transport failures. Preserve an exact legacy error shape only when CONTRACT/product evidence requires it; do not keep generic JSON-RPC parsing solely to echo request IDs.
- **Build/package impact:** official MCP SDK runtime dependency and lockfile, Cloudflare browser-target bundle, bundle size/compatibility, `xtask edge-build`, embedded Worker payload/digest, setup metadata/bindings and UI assets are all part of P8 verification.
- **Existing tests migrate, not disappear:** façade-era `edge/tests/mcp-protocol.test.ts` assertions must be re-homed to Control MCP, Runner or router tests according to the new authority. Update xtask architecture/model-comprehension gates rather than weakening them.
- **Mixed-version zero-downtime matrix:** prove old Edge→new Runner, new preview Edge→old Runner, and new Edge→new Runner in addition to baseline. Obsolete body rewrite/static MCP code is removed only after this matrix is green.
- **Deployed/source skew remains a P9 gate:** current production UI/assets are not identical to source authority; P9 must prove the staged Worker + UI + Runner are one coherent candidate before P10.

## P8 completion record — Thin Edge Routing + Multi-Origin / Multi-Runner Isolation

P8 source/package implementation is complete. No live Worker/Runner/Tunnel/Desktop cutover was performed.

Canonical implementation evidence:
- implementation commit: `75bda64b2d56a2aed1eded15394dae9e1a1bf74f`
- implementation tree: `0699db5d17049b0f6ca3218009a5d988810118a4`
- parent P7 closure: `555562cb3f711312710c289f413c2ad282859f9c`
- branch: `p8-thin-edge`
- canonical closure ref created after this HANDOFF update: `refs/heads/rebaseline/p8-thin-edge`

Implemented architecture:
- `CONTRACT.json` is authoritative for public-vs-managed projections; public Runner-selecting tools require `runner` and generate `x-mcp-header: Runner`, while Runner-local/managed schemas keep `runner` optional for mixed-version compatibility.
- `edge/src/control-mcp.ts` is the single official SDK-backed public Control MCP authority using `@modelcontextprotocol/server` / `@modelcontextprotocol/client` v2.4.0 and `StreamableHTTPClientTransport`.
- obsolete hand-written `edge/src/mcp-static.ts` is deleted.
- `edge/src/routing.ts` is a Thin Router: Runner-bound calls route only from standard `Mcp-Method` / `Mcp-Name` / `Mcp-Param-Runner` / `Mcp-Param-Lease` headers and forward request bytes without custom Runner JSON-RPC parsing/synthesis.
- Runner accepts omitted `runner` for old-Edge compatibility; when present, `runner` must equal Runner self slug before native execution.
- `tasks/get|update|cancel` route from Runner-prefixed `Mcp-Name = taskId`. Public non-empty `taskIds` subscriptions/listen are deliberately rejected with `-32602` because the pinned SDK has no provider-native taskIds routing contract; no silent notification loss is accepted.
- MCP Events remain Control-MCP-owned semantics and preserve hashed Access principal/auth expiry while Runner remains event-state authority.
- Activity request SHA/timing, response receipt, streaming classification by `Mcp-Method`, service credentials and downstream `Set-Cookie` stripping are preserved.
- explicit `OWNER_ROUTE_MANIFEST` classifies Runner owner routes; public Edge parity now includes `/components` and `/onboarding`, and `/events` + `/activity/receipt` remain internal.
- `diagnose_runner` now uses the official MCP Client/Streamable HTTP transport instead of hand-built discovery JSON.
- façade-era tests and xtask architecture/model-comprehension/recovery gates were migrated to the new authority split rather than deleted/weakened.

Fresh P8 verification evidence:
- Edge executable suite job `6a8c53004aca4acc812bf8aeec4f9640`: **40/40 PASS**, including raw byte continuity, standard header routing, task routing, explicit task-subscription rejection, Events principal isolation, Activity receipt/streaming, owner Components/Onboarding parity, credentials/security and connection health.
- Edge/UI TypeScript + Vite verification: **PASS**.
- Runner clippy + focused compatibility tests: **PASS**; `native::tests::routed_runner_is_optional_but_must_match_self_when_present` proves absent/matching/foreign Runner behavior.
- mixed-version matrix job `0ca7548b2d3f432cae7b0ed4548ae08f`: P7 baseline old Runner compiles; old Edge→new Runner absent-runner path **PASS**; new Edge→old Runner optional-runner schema **PASS**.
- `cargo xtask model-eval`: **PASS**.
- committed package build job `6dbd74ed02874fe1bf0a2435a71c16f7`: `cargo xtask edge-build` **PASS** with pinned Node `24.18.1` / pnpm `11.21.0`.
- `git diff --check`: **PASS**; source worktree was clean after implementation commit.
- `verify_engineering`: declared proof completeness **PASS** for package claim; it does not certify semantic truth or deployment/live state.

Repo-wide inherited oracle note:
- `cargo xtask check` with the pinned toolchain passes pins, contract, source gates, Edge recovery boundaries and release entrypoints, then reports only `managed execution is not the final per-job multi-handle design`.
- direct P7 baseline comparison proves this is pre-existing: P7 already lacked `host_job::state_dir(repository, job_id)` and `host_job::statuses(repository)` while `Output`, `Stop` and `manage_operation` existed. P8 did not modify the managed-execution subsystem.
- therefore this oracle remains inherited repository debt, not a P8 regression or a reason to expand P8 into P9/other architecture work.

P8 phase boundary:
- no live control-plane mutation/cutover occurred;
- deployed/source skew remains a P9 gate exactly as previously recorded;
- P9 is pending and must begin only in a new explicitly requested turn.

## P9 completion record — Relocation, Thin-Edge Conformance & Integrated Acceptance

P9 source/candidate/package acceptance is complete. No live Worker/Runner/Tunnel/Desktop cutover was performed.

Canonical implementation evidence:
- implementation commit: `7ec0935467ba15ca8505c1254bc7cd77da00d975`
- implementation tree: `9db4a8af9593eeb1297b20a9e6fffc896213c70a`
- packaging EOL hygiene commit: `21b65c29e696f6e171660054f258971d302d0874`
- hygiene tree: `4d256365e1ff894d7738d52037250a82b9f2f128`
- stable generated-contract hash commit: `f1e2cb75737e6fe02f3ca17ecd3b58bd6dcf2864`
- stable-hash tree: `799a73234abb57b41da107b870730964d9ef5d6d`
- parent P8 closure: `cabcf7f8f07271564c41bfa1216bf156a32cec25`
- branch: `p9-integrated-acceptance`
- canonical closure ref created after this HANDOFF update: `refs/heads/rebaseline/p9-integrated-acceptance`

Implemented and reconciled architecture:
- relocation authority now covers `state.jobs`, `state.temp`, `state.workspaces`, ephemeral roots, Runner/internal runtime and independently relocatable component resources through explicit startup/Resolver authority rather than hidden physical-path assumptions;
- automation Chrome profile and Desktop WebView2 profile are separate authorities: `browser.profile` is Resolver-owned automation state and `desktop.webview-profile` is the native WebView2 state root;
- public Runner routing metadata is projected as one SDK-valid top-level `runner` property with `x-mcp-header: Runner`; Runner-local/managed schemas retain compatibility and Thin Edge continues raw standard-header routing without Runner JSON-RPC interpretation;
- Windows imported Skill aliases preserve immutable package identity through the platform-compatible managed pointer path while Unix keeps symlink behavior;
- Plan direct-provider observation handles incomplete JSON only as a watcher-registered transient and remains event-driven/fail-closed for other malformed state;
- canonical contract bytes and all three generated mirrors are explicitly LF on Windows; generated contract SHA-256 is stable at `0002875b8515a67f5e4cc81dcf3ca2f7c02778f4c749532f463ec9ec6a0f4b1a`.

Fresh P9 verification evidence:
- focused gate job `105b2db978b04907acbc86a3beba9d21`: **PASS**, including contract sync, Plan direct-write race, Windows Skill alias/uninstall behavior, Runner/Setup/xtask Clippy with `-D warnings` and diff hygiene;
- authoritative full gate job `8b2f58d5dbcc419bbc8fbe0d50847d13`: **PASS** with pins/contract/source/recovery/release-entrypoint/architecture oracles, model comprehension **18/18**, Runner **233/233**, Setup **18/18**, xtask **7/7**;
- an earlier parallel full run exposed one transient Retrieval failover fixture failure; the exact test then passed once plus **12/12** repetitions in job `633e400d08a14d55b8015c2f5dd8abe8`, and the complete full-suite rerun passed, so no unsupported production failover change was made;
- Edge/UI job `48ee77825fc546c2aadd5b899a423553`: UI production build **PASS** and bundled Edge suite **41/41 PASS**; the job stopped only after those passes because `xtask` had cleaned the ignored temporary candidate harness;
- durable side-by-side candidate job `c8aaec81c39945dbb44029f3c4301f5b`: **PASS** using official MCP Client/StreamableHTTP transport with isolated synthetic Access/JWKS and a separate loopback Runner. It exercised public tools discovery, `manage_runners`, `manage_projects`, `open_repository(runner=...)`, lease-bound `invoke`/`close_repository`, task routing, `events/list`, Components GET/PUT, owner UI and restart after repository relocation;
- Desktop x64 Release job `25ab9e731b1843f1a3fa3b9e99f519c0`: **PASS**;
- post-evidence model/diff job `1302eeed4b1244fbbc70151616aa1a2b`: **PASS**;
- `verify_engineering`: declared proof completeness **PASS** at source scope; this does not certify semantic truth or live deployment;
- fresh-Windows-worktree package job `b1eca7a686aa499fbe8f3ba6d7b4d891`: **PASS** from exact commit `f1e2cb75737e6fe02f3ca17ecd3b58bd6dcf2864`, proving clean-checkout contract reproducibility and `cargo xtask edge-build`. Worker SHA-256: `550ccc2319f792b734e08f600dd11887418c5d987a0bfb66c4fa4436396f2ac8`; setup helper SHA-256: `34a26fd16176001f56e2bbd9df0e328d167bd2599367e72013744eed218ad0bc`.

P9 safety/boundary:
- no live Cloudflare Worker/Tunnel/Runner/Desktop mutation or cutover occurred;
- source/candidate/package acceptance does not claim production deployment;
- unrelated root file `backup.ab` is user work from another task, remains untracked and was never staged/modified by P9; preserve it;
- P10 is the only remaining phase and the only phase allowed to perform final staged migration/atomic live cutover.


### Phase 4 acceptance
Auth matrix must prove:
- app restart without interactive reconnect
- access expiry + silent refresh
- refresh remains usable up to policy lifetime unless revoked
- refresh expiry
- explicit revoke
- new authorization preserves prior grants
- 2 and 3 public origins concurrently
- multiple Runners per origin
- switching Runner without login
- one-host outage isolation
- reauth only broken profile
- concurrent refresh single-flight
- no secret leakage
- token/profile isolation across issuers/resources

---

# SCOPE REGISTRY E — Relocation, integrated conformance, staged deployment and final cutover

## Goal

Prove the complete product satisfies all architecture contracts together and deploy safely without losing D7 control.

## Included work

### 1. Full relocation matrix

Prove Developer still works after independently moving:
- whole installation
- state root
- temp/jobs root
- Runner/internal runtime
- one Developer-managed component
- different components to different roots
- browser binary independently from browser profile
- repository root
- ephemeral workspace root

Restart after each move with no stale-path dependency.

### 2. Full architecture conformance

Verify:
- only one public executable
- Runner internal/supervised
- resolver is sole logical-resource path authority
- no hidden AppData/Temp/install-root fallback
- system-managed components explicit
- Workspace isolation correct
- ephemeral lifecycle/promotion correct
- Activity durability/recovery correct
- ACT-I1 live updates correct
- ACT-I2 UI behavior correct
- auth/multi-host model correct

- Thin Edge conformance correct: standard header routing, no duplicate hand-written Runner MCP semantics in Edge, one Control MCP authority for Edge-native tools, Runner/`rmcp` authoritative for Runner-bound MCP
- Components/Tools owner routing correct, including `/components` GET/PUT

### 3. Full regression/acceptance matrices

Run:
- no-hardcode/static contract matrix
- relocation matrix
- Workspace isolation/promotion matrix
- Activity durability/live matrix
- Auth/multi-host matrix
- focused + broader feasible Runner/Desktop/UI/Edge tests
- compile/build checks appropriate to the coherent baseline

### 4. Side-by-side candidate validation

Before touching live installation:
- build candidate separately
- stage candidate state/config migration if needed
- verify artifacts/version/integrity
- prevalidate rollback
- verify startup and health in isolation where possible

- exercise the candidate/preview with a real MCP client through bootstrap/control, `open_repository(runner=...)`, lease-bound `invoke` / `close_repository`, task/event paths and Components/Tools
- statically verify Edge no longer hand-parses Runner JSON-RPC or carries a second manually maintained Runner public tool/schema authority

### 5. Minimal/atomic live cutover

Only after candidate passes:
- perform atomic/minimal cutover
- restart only what is technically unavoidable
- immediately verify Runner protocol
- verify Cloudflare tunnel
- verify D7 open_repository
- verify Desktop/UI
- verify Activity
- verify remote connection/auth continuity
- rollback immediately if critical health fails

### Phase 5 acceptance

- all five phase acceptance sets are green
- deployed system matches approved architecture
- no stale-path dependency remains
- no unnecessary reconnect behavior remains
- D7/control-plane health is confirmed after cutover
- Shrimp is reconciled and all superseded/legacy tasks are closed or mapped correctly

---

# Shrimp mapping requirement

Shrimp must contain these ten sequential top-level execution phases while retaining completed historical work:

1. **P1 — Finalize Source Rebaseline & Canonical Commit**
2. **P2 — Resolver Core & Resource Registry**
3. **P3 — Single-Entry Startup & Fallback Elimination**
4. **P4 — Workspace Authority & Durable Ephemeral Workspace**
5. **P5 — Activity Journal Durability & Recovery**
6. **P6 — Live Activity Transport & UI Acceptance**
7. **P7 — ConnectionProfile & Silent OAuth Refresh**
8. **P8 — Thin Edge Routing + Multi-Origin / Multi-Runner Isolation**
9. **P9 — Relocation, Thin-Edge Conformance & Integrated Acceptance**
10. **P10 — Staged Migration & Atomic Live Cutover**

Dependencies are strictly sequential P1 → P2 → P3 → P4 → P5 → P6 → P7 → P8 → P9 → P10 unless later verified evidence justifies an explicit dependency change.

Legacy mapping is authoritative as listed in `Complete scope mapping` above. If live evidence proves a mapped subtask already fully implemented and accepted, mark it accordingly; never silently omit it.

# Next-turn rule

At the start of each turn: perform lightweight D7 health/status onboarding, read this HANDOFF plus the active Shrimp task and durable jobs, verify Git/source authority, execute only that phase's explicit next action, verify it, update Shrimp/HANDOFF, and stop. P9 is closed at source/candidate/package scope. P10 is the only pending phase and must begin only in a new explicitly requested turn; no live cutover occurred in P9.

## Short new-chat starter

`[$DeveloperV7] روی runner mcp ریپوی p3b-v7 را باز کن و فقط HANDOFF.md + Shrimp را authority بگیر. P9 بسته شده؛ source authority و ref نهایی را verify کن، فقط P10 را طبق HANDOFF اجرا و verify کن.`
