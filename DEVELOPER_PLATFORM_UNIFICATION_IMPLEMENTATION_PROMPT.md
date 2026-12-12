# Developer Platform Unification — Implementation Prompt

You are the programmer responsible for Developer itself. This is a source-backed repair request for the Developer platform, not for any product repository that uses Developer.

## Mission

Make Developer coherent around one logical Repository/Project authority without adding another history store, task store, evidence ledger, branch registry, CI orchestrator, cleanup daemon, or provider pool.

The owner wants the smallest possible repair that makes the current architecture consistent and predictable across every repository using Developer.

**Exact minimum scope: four workstreams. Do not expand this into additional top-level subsystems unless you can prove from current source that one of these four cannot satisfy the requirement.**

Before editing, onboard against the current HEAD and revalidate every source claim below. The evidence was gathered on Developer 2.5.21 / main around commit `00f805a8d322`; line numbers may move, but the functions and invariants must be checked again.

Work on the branch you are explicitly assigned. **Do not create or switch to another branch unless the owner explicitly instructs you to do so.** Do not auto-name branches. Do not perform implicit merge/rebase/reset/stash/integration.

Use live Shrimp as the semantic task authority. Preserve the existing efficient-delivery model: targeted hosted verification during iteration, then one final full verify, one build, promote the exact built artifact, one live acceptance, and release the same accepted artifact.

## Owner model — non-negotiable

Repository is the absolute center of work and history.

- One registered Project/Repository appears once in owner Active work, even if several branch Workspaces and models are active concurrently.
- Repository history is **one unified all-branch Turn history**.
- The default repository Turn list is newest-first across every validated Workspace/branch and every Conversation.
- Every Turn carries branch identity as metadata.
- Branch is an **optional filter**, not a separate history silo.
- “last 10 Turns for repository X” means the newest 10 across all branches.
- “last 10 Turns for branch Y” means filter the same unified repository authority by branch **before pagination**, then return the newest 10 matching Turns.
- Opening one Turn must still route actions/logs/Guidance/delete/close to the exact Workspace that owns it.
- A model assigned to a branch stays assigned to that branch. It must not create/switch/reassign branches unless the owner explicitly authorized that branch change.
- Multiple branch Workspaces are implementation isolation beneath one logical repository, not multiple repositories in owner UI.

This is intentionally closer to “one repository with linked worktrees/branches” than “one repository card per worktree”. Git itself defines linked worktrees as multiple working trees attached to one repository: https://git-scm.com/docs/git-worktree

---

# Verified current-state evidence

## A. Active Boards duplicates are caused by physical Workspace identity leaking into logical Repository identity

Current owner UI:

- `ui/src/api/projects.ts` defines flat `OwnerActiveSession` records with project/repository/session identity but no first-class branch/workspace identity.
- `ui/src/pages/ManagePage.tsx` tells the owner Developer shows at most one active context per repository, but renders every active-session element.
- `runner/src/server.rs` injects `activity::active_sessions(...)` directly into the owner projects response.

Current backend:

- `runner/src/activity.rs::active_sessions` iterates live leases/sessions and ultimately deduplicates by the emitted `repository` string.
- That `repository` comes from `lease.canonical_repository`.
- `runner/src/lease.rs::Lease::new_with_activity` sets `canonical_repository = workspace.root`.
- Branch Workspaces have different linked-worktree roots.
- Therefore one logical Project with N branch Workspaces can appear as N different “repositories” in Active work.

The same Lease already has a first-class `Workspace`, and `Lease::project_repository()` already exposes logical project repository identity.

`runner/src/workspace.rs::Workspace` already contains the identities needed to fix this without a new store:
- `id`
- `root`
- `branch`
- `project_repository`
- `project`
- `source_identity`

## B. Project-wide all-branch Turn history already exists and must be preserved

Do **not** build another branch history registry/database.

Relevant delivered history:
- `68fa81c` — same-Project branch Workspaces / Developer 2.5.18
- `897f7d5` — “expose Project branch Turns and route owner actions to their Workspaces”
- `97d1a2f` / later 2.5.20 release
- current 2.5.21 contains the implementation.

Current source:
- `runner/src/native.rs::owner_project_turn_page` walks `workspace::project_roots(...)`, reads each Workspace RepositoryHistory, merges Turn headers project-wide, and annotates `metadata.git_branch`.
- `owner_history_repository(...)` resolves a selected Conversation/Turn back to the exact Workspace and rejects ambiguous identities.
- `ui/src/features/activity/ConsolePanel.tsx` already says “all branches” and shows a branch badge for `metadata.git_branch`.

Direct model-facing acceptance was tested:
- `query_history(scope=repository, limit=10)` returned Turn headers across multiple Conversations in the repository with prompt previews and log counts.
- selecting a prior Turn using its `conversation_id + turn_id` returned the full original user prompt and real Turn logs.

Missing capability:
- `ui/src/api/history.ts::OwnerRepositoryHistoryOptions` has no `branch`.
- `readRepositoryHistory` sends view/scope/conversation/cursors/tool/kind/status/limit but no branch.
- model-facing `query_history` has no branch input either.

So the repair is: preserve one repository history authority, add branch metadata/filtering and better owner projection. Do not split history by branch.

## C. Branch Workspace safety exists, but cross-Turn branch assignment is not runtime-sticky

Current `open_repository` contract already supports:
- optional `branch`
- `base_ref` for missing branch creation
- stable exclusive linked-worktree Workspaces
- `take_over` for explicit ownership transfer.

Current runtime correctly fails closed on branch drift **inside one Workspace/lease**.

But current `runner/src/native.rs` open flow chooses/materializes the Workspace from caller `input.branch` first and only then resolves the Conversation inside `repository_history_for_repository(workspace.root)`.

Therefore a later Turn/model can request another branch and land in another Workspace/Conversation. The system instructions discourage this, but the Project does not enforce a prior branch assignment before workspace choice.

Do not overload `take_over`; takeover is lease ownership, not branch reassignment.

## D. Canonical task authority can be left stale after delivered work

During this audit Shrimp showed exactly one stale in-progress task:
`e1d9556e-1e62-4b2f-8ca9-095ac1d884c1 — Fix Turn idempotency and ship Developer 2.5.14`.

Source/host evidence showed it was already completed:
- commit `2a8a263 Fix Turn idempotency for Developer 2.5.14`
- current regression still present
- required `.developer/PROJECT_POLICY.md` cleanup policy present
- forbidden host housekeeping files absent
- later releases through 2.5.21 include that implementation.

The task was formally reconciled during this audit; Shrimp is now 0 pending / 0 in_progress / 10 completed.

Do **not** solve this by auto-completing Shrimp tasks from Git. Shrimp remains semantic authority. Fix the terminal workflow so a successful task-tracked Turn/release cannot silently leave the known current task in-progress.

## E. Handoff already provides the reusable verification authority

Do not add a new “gate ledger”.

Current Activity/Handoff already has:
- repository singleton Handoff
- `handoff_delta.verification[]`
- a Verification journal kind
- Turn-scoped evidence/logs
- GitHub Actions run/job/artifact identities available through existing provider tooling.

Use this existing authority for accepted verification evidence/invalidation notes.

## F. `EVIDENCE.md` is obsolete but stale references remain

`EVIDENCE.md` was intentionally deleted in commit:
`73abe2a Remove obsolete EVIDENCE.md`

Current source still has stale references:
- `AGENT_ENTRYPOINT.md`
- `README.md`
- `xtask/src/gates.rs::verify_engineering_evidence` reads root `EVIDENCE.md`
- `xtask/src/main.rs::check()` calls that gate.

Current `.github/workflows/developer-delivery.yml` does not call `xtask check`; it uses `xtask sync` plus explicit hosted gates. So this is dormant authority/dead-gate debt, not a reason to restore a large mutable EVIDENCE file.

If `cargo xtask engineering-review <evidence.json>` remains useful as an explicit validator, it may remain. The obsolete implicit root-file authority must not.

## G. Resource observability is centralized; provider ownership attribution is missing

Current:
- `runner/src/mcp_server.rs` reconciles resources and attaches a process snapshot after tool results.
- `runner/src/turn_resources.rs` captures PID/name/RSS/CPU/service and reconciles managed jobs/browser targets.
- `runner/src/runtime.rs` lazily creates child providers, single-flights provider creation within a Runtime, and `Runtime::close` closes/reaps children with regression tests.

Therefore do **not** add a second monitor daemon, periodic cleanup timer, provider pool, or generic process killer.

Observed gap:
- process owner correlation is strong for managed jobs, but child MCP/provider processes are not clearly attributed in the resource snapshot to provider + lease + Workspace + Project + branch + Turn.
- several concurrent `github-mcp-serv`, `octofs`, `MainThread`, browser processes can therefore be seen, but the owner cannot distinguish intentional per-lease children from an orphan from the snapshot alone.

Extend the existing ownership/reconcile authority.

## H. Delivery architecture is already strong; do not build another CI orchestrator

Current mandatory `skills/efficient-continuous-delivery/SKILL.md` already requires:
inspect/edit → cheap sanitation → smallest invalidated hosted gate → failure-localized rerun → freeze exact SHA → one full hosted verify → one build → deploy/promote same artifact → one live acceptance → release same accepted artifact.

`.github/workflows/developer-delivery.yml` already supports:
- exact `source_sha`
- `mode=verify|build|release`
- focused verify scopes
- focused Runner test filter
- build requiring accepted full-verify evidence
- exact artifact ID/digest/build-run release identity.

This matches current delivery practice and supply-chain provenance principles. SLSA describes build provenance as verifiable information tying outputs to source/build process: https://slsa.dev/spec/v1.2/build-provenance

DORA emphasizes fast feedback, reliable automated tests, smaller batches, continuous integration, deployment automation, and comprehensive observability:
- https://dora.dev/capabilities/continuous-delivery/
- https://dora.dev/capabilities/working-in-small-batches/

Do not add a generic stack-specific compiler/preflight engine to Developer. Product repositories must expose their own cheap targeted hosted scopes. Developer’s job is to make evidence/invalidation use explicit and observable through existing Handoff/Actions authorities.

---

# Exact minimum implementation: FOUR workstreams

## Workstream 1 — Make Repository the single owner/UI/history center

Repair logical identity and presentation using existing Project/Workspace/history authorities.

Requirements:

1. Active work/home:
   - exactly one active card/row per logical Project/Repository;
   - never one row per linked-worktree root;
   - use stable Project/logical repository identity, not `canonical_repository/workspace.root`, for grouping;
   - show compact active Turn/branch summary under that one repository entry.

2. Activity/session projection:
   - expose enough existing identity to diagnose/rout work: logical project repository, Workspace id, branch, physical workspace root only as technical detail;
   - do not redefine `canonical_repository` globally if compatibility consumers still need the physical root.

3. Repository Console/history:
   - default is unified newest-first Turn history across all validated Project Workspaces/branches/Conversations;
   - preserve exact Workspace routing for selected Turn actions;
   - every Turn exposes branch metadata;
   - no duplicate Turn when aggregating roots.

4. Add optional first-class `branch` filtering over the same unified history authority:
   - owner `/history` API/query parsing;
   - native project Turn aggregation;
   - generated/public contract where applicable;
   - model-facing `query_history`;
   - `ui/src/api/history.ts::OwnerRepositoryHistoryOptions`;
   - Console filter UI.
   - filtering happens **before limit/pagination**, so “last 10 branch X” means the actual newest 10 for that branch.

5. Preserve repository-wide default:
   - no branch filter = all branches;
   - branch filter must never become an implicit branch-specific history silo.

Acceptance examples:
- Project with branches A/B/C and 12 Turns shows one Active work repository entry.
- Repository history limit=10 returns newest 10 across A/B/C.
- branch=B, limit=10 returns newest 10 B Turns.
- selected B Turn logs/Guidance/close/delete route to B Workspace.
- model `query_history` supports both repository-wide and branch-filtered retrieval.
- historical full `user_prompt` and logs still hydrate with Conversation + Turn identity.

## Workstream 2 — Enforce sticky branch assignment and explicit owner-authorized branch change

Use existing Project Workspace histories; do not add a parallel branch registry if existing histories can determine the assignment.

Before selecting/materializing a requested Workspace:
1. search validated Project Workspace histories for the current trusted host Conversation / explicit Developer conversation identity;
2. if exactly one prior Workspace/branch owns that Conversation, treat it as the existing assignment;
3. omitted `branch` resumes that assigned branch;
4. requesting a different branch is rejected unless **one explicit owner-authorized branch-change input** is present;
5. creating a missing branch with `base_ref` also requires that explicit owner authorization;
6. multiple conflicting matches fail closed rather than guess;
7. `take_over` remains only live-lease ownership transfer and must not authorize branch reassignment;
8. no automatic branch naming or implicit fetch/integration.

Choose the smallest clear contract field for branch change/create authorization. Do not invent multiple overlapping booleans. The field description must say the calling model may set it only when the current owner request explicitly authorizes creating/switching/reassigning the branch.

Update CONTRACT/generated types/model instructions/tests so this is runtime behavior, not only prose.

Acceptance:
- continuing chat on branch A + no branch input → A;
- continuing chat assigned A + branch B without owner authorization → explicit error, no Workspace creation/switch;
- same with owner-authorized branch change → B only after validation;
- missing B + base_ref but no authorization → reject;
- owner-authorized creation + valid Git rules/base_ref → create deterministic linked worktree;
- branch drift inside Workspace remains fail-closed.

## Workstream 3 — Make semantic/delivery authorities close cleanly; remove obsolete evidence authority

Keep exactly these authorities:
- Shrimp = semantic task status/dependencies;
- repository Handoff = evolving continuity + verification/invalidation evidence;
- Activity Turn history = prompts/logs/actions/final state;
- Git/GitHub Actions = source/run/artifact identity;
- VERIFICATION.md = durable gate definitions.

Required repair:

1. Terminal task reconciliation:
   - if the active work has a known/captured Shrimp task and a model tries to finalize as successful while it is still in-progress, surface a fail-closed reconciliation requirement or equivalent strong terminal guard;
   - model must update/verify the semantic task explicitly;
   - never infer “completed” merely from a Git commit;
   - do not make Shrimp mandatory for repositories that do not configure/use it.

2. Efficient-delivery evidence and test/development flow:
   - treat this as a first-class acceptance requirement, not documentation cleanup;
   - strengthen the existing mandatory delivery skill/instructions, not a new tool, so **before every hosted dispatch** the model records:
     - the exact property/risk invalidated by the current diff;
     - which source area invalidated it;
     - the cheapest trusted hosted scope that proves that property;
     - which previously green gates remain valid and therefore must not be rerun;
   - after a gate, record accepted source SHA + scope/run/result in existing Handoff `verification`;
   - reuse green evidence until a relevant source change invalidates it;
   - after a failed gate and a localized fix, rerun only the failed/invalidated property unless the fix crossed another gate boundary;
   - do not run a full verify during normal iteration when a focused trusted gate exists;
   - after the source is frozen, run exactly one final full verify, one build, deploy/promote that exact artifact, one live acceptance, and release that same accepted artifact;
   - final full/build/deploy/release identities remain GitHub Actions/artifact truth;
   - add regression/contract coverage for the delivery skill/instructions so this invalidation/evidence-reuse sequence cannot silently regress into repeated broad checks.

   Measurable acceptance for one representative multi-file change:
   - the Handoff shows the invalidation decision before the first hosted dispatch;
   - targeted gate run count is explainable from source changes;
   - no already-green unrelated gate is rerun;
   - a failure-localized fix causes only the necessary rerun;
   - there is exactly one final full verify after freeze;
   - there is exactly one canonical build artifact and the accepted deployment/release uses that exact artifact identity.

3. Retire stale `EVIDENCE.md` authority:
   - remove obsolete docs that call it a repository authority;
   - remove/replace the implicit `verify_engineering_evidence(root)` root-file gate from `xtask check`;
   - keep explicit `engineering-review <evidence.json>` only if it has a live intentional use;
   - **do not restore EVIDENCE.md** and do not create a replacement mutable ledger.

4. Add regression(s) that would have caught the stale 2.5.14 Shrimp state at terminal success without auto-completing it.

Acceptance:
- no stale root EVIDENCE.md references remain;
- successful task-tracked terminal flow cannot silently leave the known current Shrimp task in-progress;
- no Git→Shrimp automatic completion inference;
- Handoff verification is the only Developer continuity record for gate evidence;
- hosted delivery remains the existing exact-SHA/exact-artifact workflow.

## Workstream 4 — Attribute and reclaim resources through the existing Developer lifecycle

Extend existing `turn_resources`, Lease, Runtime/ChildProvider, RepositoryHistory browser ownership and Linux Browser lifecycle. Do not create a second resource manager.

Required fields for Developer-owned provider/job processes where available:
- PID
- process
- RSS / CPU
- service/cgroup
- ownership kind (managed job, provider child, browser target/service, product service where applicable)
- provider name
- lease
- logical Project/Repository
- Workspace id
- branch
- Conversation/Turn when available.

Source-backed defect to fix:
- explicit `finalize_turn` / `close_repository` / owner takeover already close owned browser targets and `Runtime::close()` already drains proxy contexts and bounded-closes provider children;
- `turn_resources::reconcile` currently runs after MCP results/errors and once at Runner startup;
- `lease.rs` explicitly has no TTL/renewal/reaper;
- therefore if a model disappears and no later tool/finalize/restart event occurs, an active lease/Turn can retain Developer-owned browser targets and child providers indefinitely;
- reboot clears those resources, proving the shutdown mechanism works but the fail-safe trigger is missing.

Requirements:
1. register child-provider process ownership at creation using existing Runtime/ChildProvider lifecycle and expose enough ownership metadata to attribute provider children to lease/Project/Workspace/branch/Turn;
2. remove/reconcile ownership at provider/Runtime close;
3. keep normal explicit finalization cleanup immediate;
4. add the **smallest Runner-owned in-process fail-safe liveness/reclamation path** for silent abandonment. Prefer reusing an existing Runner lifecycle/observer loop if it can satisfy this cleanly; do not add a standalone daemon/service;
5. the fail-safe must operate only when there is no active foreground invocation and must use Developer ownership facts, never process-name guessing;
6. after a bounded inactivity grace, reclaim/quiesce only heavy Developer-owned resources that are safe to recreate: close that Turn/lease's owned Browser targets and drain/restartable Runtime child providers/proxy contexts through the existing close mechanisms;
7. do not infer semantic task completion from inactivity. Preserve repository source, dirty work, branch identity, Conversation/history and the persistent Chrome profile/service. Browser tabs and Preview registrations are disposable working state: do not restore/replay them after cleanup or Runner restart; if future work needs a page, the model opens it again.
8. do not kill unrelated system/product services, user/unowned Browser tabs, or durable jobs whose lifetime is intentionally not Turn-scoped;
9. snapshot output must make intentional concurrent providers distinguishable from orphaned processes and add compact aggregate counts/RSS by logical Project + branch + provider where useful;
10. startup reconciliation remains a recovery boundary, but correctness must no longer require reboot or a later model tool call.

Acceptance:
- two active branch leases can legitimately show two provider children with distinct lease/branch ownership;
- normal `finalize_turn` closes that Turn's Developer-owned Browser tabs immediately while preserving unrelated/user-owned tabs and the persistent Chrome profile;
- simulate a model that opens Browser/provider resources and then performs **no finalize/close and no further tool call**: after the bounded fail-safe grace, its owned tabs/provider children are reclaimed without reboot;
- after cleanup, the same Conversation/Workspace remains semantically resumable, but no Browser tab/Preview restoration is required; future work simply opens whatever resources it needs;
- a live foreground invocation is never reclaimed;
- durable non-Turn-scoped work and persistent services survive the fail-safe;
- after lease/runtime close, no provider process remains attributed to that closed/quiesced owner;
- resource table/metadata is sufficient to answer “is this duplicate process expected or orphaned?” without shell forensics.

OpenTelemetry’s process-metrics conventions are useful naming/measurement guidance, but do not add OpenTelemetry as a dependency merely for this repair:
https://opentelemetry.io/docs/specs/semconv/system/process-metrics/

---

# Non-goals / architecture guardrails

Do not:
- create another repository/branch/history database or registry;
- create a separate history authority per branch;
- make branch selection mandatory to view repository Turns;
- add automatic branch naming/switch/merge/rebase/reset/stash;
- overload `take_over` as branch reassignment;
- create another task store or infer Shrimp completion from Git;
- restore the deleted 1190-line `EVIDENCE.md` or create a replacement gate ledger;
- add a second CI/delivery orchestrator;
- add a generic compiler for arbitrary product stacks;
- add a standalone cleanup daemon/service, generic process killer, or heuristic process-name reaper; the one bounded Runner-owned inactivity fail-safe required by Workstream 4 is allowed only because silent-abandonment is now a demonstrated defect;
- rewrite provider lifecycle/pooling beyond the minimum needed for ownership attribution and safe cleanup;
- hard-code any product-specific repository conventions into Developer;
- change unrelated product repositories as part of this implementation.

If a proposed design requires a fifth top-level subsystem, stop and prove why the existing Project, Workspace, RepositoryHistory, Handoff, Shrimp, Runtime, turn_resources, GitHub Actions, and Git rules authorities cannot satisfy it.

## Cross-cutting owner route — artifacts and explicit Preview

Do not add another artifact hosting path. Registered file artifacts already have Developer-native `local_url` / `online_url` and require no Browser tab or managed Preview process.

Required routing invariant:
- normal owner outputs are registered with the existing artifact inventory and their direct `online_url` is the default way to share/open them remotely;
- `get_preview(path)` is only for an explicitly requested **interactive** static HTML/site preview when inline/sibling HTML/CSS/JS assets need to render;
- Browser Preview is explicit UI state, separate from the Browser tab. Browser tabs are visible in Browser inventory; Preview is opened on demand. Closing Preview removes only Preview/share state; Close Tab is separate;
- do not persist or restore Browser Preview open/closed state across Runner restart. A new Preview can be created from a live tab when requested;
- closing a temporary static Preview must stop its existing static-view managed job; ordinary artifact URLs create no job to clean up;
- do not provision Cloudflare Workers/Pages, tunnels, object storage, ad-hoc HTTP servers, or another deployment path merely to share a registered artifact.

Acceptance:
- a fresh model asked to create an ordinary owner artifact, put it online or provide a link registers it and returns the existing artifact `online_url` without starting a Preview job or external hosting;
- a fresh model uses `get_preview(path)` only when the owner explicitly asks for an interactive HTML/site preview;
- Browser UI shows live Developer-owned tabs independently of Preview; Preview UI shows only active Browser previews; Close Preview removes the preview while the tab remains; Close Tab removes the tab;
- no `browser-previews.json` or equivalent Preview restore registry remains.

---

# Operational proof — prove the workflow is simpler in real use

Tests and architecture review are not enough. Accept the candidate only if real use shows **no added normal-path owner/model friction**.

Do not add a telemetry store, benchmark service, feature-flag system, or permanent experiment framework. Use existing Activity/Turn history, Handoff verification, GitHub Actions runs, owner UI, resource snapshots, and updater rollback.

## Baseline and comparison

Before behavior changes, capture one baseline example for each affected path from current real history/runtime:
1. repository home/history;
2. continuing work on an existing branch and an explicit branch change;
3. task finalization with no Shrimp task and with a real unresolved task;
4. one representative targeted-verify/fix/final-build delivery path;
5. provider/browser ownership under normal close **and under silent abandonment with no further model call**;
6. one ordinary artifact online/share request and one explicit interactive HTML/site Preview request.

For each path record only:
- owner/model actions that were actually required;
- avoidable Developer-caused recovery: extra prompts, ambiguity, forced reopen, retry loops, redundant green-gate reruns, stale task state, unexplained resource retention, or unnecessary external hosting;
- exact Turn/run/resource evidence.

Do **not** use raw tool-call count or wall-clock time across unrelated tasks as an optimization score; task complexity varies too much.

## Hard friction budget

The candidate fails if a normal path gains a required step.

Normal behavior must stay automatic:
- existing repository Conversation resumes its assigned branch without a new branch input or owner question;
- repository history shows all branches without requiring a branch choice; branch filter stays optional;
- no-Shrimp repositories and already-reconciled tasks finalize without new ceremony;
- delivery evidence/invalidation bookkeeping stays internal to model/Handoff and does not ask the owner to manage it;
- still-valid green hosted evidence is reused;
- resource ownership attribution and fail-safe heavy-resource reclamation are automatic;
- registered artifacts use their direct Developer-native online_url without starting a Preview process; Preview is explicit and temporary.

Extra explicit control is allowed only for an exceptional state change such as branch create/change or existing takeover semantics.

## Black-box acceptance

After focused hosted tests, use one **fresh model Conversation** that has not been taught the implementation. Give it normal repository instructions only.

It must prove these six paths without confusion:
1. one multi-branch Project appears once and repository history is complete by default; optional branch filtering returns the correct subset;
2. existing-branch continuation is automatic; unauthorized branch change fails once with no side effect; explicit owner-authorized change/create succeeds;
3. normal finalization adds no step, while a genuinely unresolved tracked task gets one actionable reconciliation guard;
4. a representative code fix uses only the invalidated hosted gate during iteration, then one final full verify and one build;
5. two branch leases have attributable provider children; explicit close reclaims one owner immediately; a fixture that then abandons an active Turn with no finalize and no further call is autonomously quiesced after the bounded grace without reboot, while live foreground work, unrelated tabs/services and durable non-Turn work survive;
6. given an ordinary artifact share/link request, the fresh model registers the output and returns its Developer-native online_url without Preview/Cloudflare; given an explicit interactive HTML/site preview request, it uses get_preview(path) and the Preview disappears/stops its temporary job when closed.

For each path compare baseline vs candidate. Candidate must be at least as correct, require no more normal-path owner/model actions, and add no new recovery loop.

## Bounded live dogfood and rollback

Do not build canary infrastructure for this repair. Use an existing isolated acceptance environment if one already exists; otherwise use the existing updater/rollback path for one bounded live dogfood on Developer plus a disposable/non-critical fixture Project. **Do not use Vitreum as the first experimental subject.** Run one candidate at a time.

Rollback/reject immediately on any of:
- new mandatory normal-path input/decision;
- wrong branch resume or unintended branch mutation;
- incomplete default repository history;
- new Developer-caused guidance/retry loop;
- redundant broad hosted checks;
- irrelevant/completed task blocked by reconciliation;
- unexplained provider ownership after lease close or silent abandonment;
- an abandoned no-finalize/no-further-call fixture retaining Developer-owned Browser/provider resources beyond the bounded grace;
- ordinary registered artifact sharing starting a Preview job or external-hosting path instead of using its Developer-native online_url;
- a new parallel authority/store required to make the design work.

Google SRE’s canary principle applies: use the simplest representative real-world check, one bounded candidate at a time, and preserve rollback:
https://sre.google/workbook/canarying-releases/

## Ship rule

Do not ship because the code matches this prompt. Ship only when focused correctness tests, the fresh-model black-box pass, paired before/after evidence, and bounded live dogfood all show no added normal-path friction.

If evidence is mixed, **remove or narrow the ambiguous behavior instead of adding more policy**. If a simpler implementation preserves the same observable invariants with fewer decision points, prefer it.

---

# Verification and release plan

Use Developer’s existing delivery model.

During implementation:
- source inspection and cheap non-executable sanitation locally;
- smallest relevant hosted verification scope after each coherent batch;
- failure-localized rerun only;
- no repeated full verify/build during iteration.

Focused regression coverage must include:
1. Active work one logical repository across multiple branch Workspaces.
2. Unified repository Turn ordering/pagination across branches.
3. branch filter applied before limit/cursor pagination.
4. `query_history` repository-wide vs branch-filtered behavior.
5. exact historical prompt/log hydration remains intact.
6. exact Workspace routing for branch Turn actions.
7. branch-sticky reopen and owner-authorized branch change/create cases.
8. terminal Shrimp reconciliation without Git inference.
9. obsolete EVIDENCE root-file gate/references removed.
10. provider/browser resource ownership, normal close and orphan attribution.
11. silent-abandonment fixture: no finalize/close and no further model call; bounded fail-safe reclaims only Developer-owned heavy resources, does not touch live foreground/durable/unrelated/source/history state, and does not attempt Browser tab/Preview restoration afterward.
12. artifact/Preview routing: ordinary registered artifacts return direct online_url with no Preview job; explicit interactive HTML/site Preview is temporary; Browser Close Preview and Close Tab are distinct; no Browser Preview restore registry remains.

Final delivery:
1. freeze final release/version metadata;
2. publish exact candidate SHA;
3. exactly one full hosted verify;
4. exactly one build on that same SHA;
5. deploy/promote that exact artifact;
6. one live owner acceptance pass covering all four workstreams;
7. release the same accepted artifact.

Do not claim completion from tests alone. Verify the actual deployed owner UI, model-facing history query, branch enforcement, task reconciliation, and resource ownership behavior.

## Required final report to owner

Return:
- exact final SHA/version;
- exact hosted targeted/full/build run IDs;
- exact artifact ID/digest deployed/released;
- before/after Active work cardinality for a multi-branch Project;
- repository-wide and branch-filtered history acceptance evidence;
- branch-stickiness rejection/authorized-change evidence;
- Shrimp terminal reconciliation evidence;
- resource ownership before/after explicit lease close and after silent abandonment with no later model call, including the bounded grace, what was reclaimed, what was preserved, and confirmation that no Browser tab/Preview restoration layer is required;
- paired baseline vs candidate evidence for the six operational paths, including whether owner/model required actions increased, decreased, or stayed equal;
- fresh-model black-box acceptance result showing whether any unnecessary question, ambiguity, retry loop, recovery step, or unnecessary external-hosting detour appeared;
- artifact/Preview acceptance showing ordinary outputs use direct Developer online_url with no live Preview process, while explicit interactive Preview is temporary and cleaned up on close;
- bounded dogfood result and whether rollback criteria were triggered;
- confirmation that no new history/task/evidence/resource/delivery subsystem was added.
