# Developer Same-Project Multi-Model Branch Workspaces — Implementation Plan

**Baseline repository:** `remote-repository-runtime-developer`
**Baseline branch:** `main`
**Baseline SHA:** `f5cc1a8bada8749cbd0adf9a5d42f1fd5b66a27f`
**Baseline package version:** `2.5.17`
**Purpose:** implement the minimum safe Developer change that lets multiple model sessions work concurrently in one registered Git Project while each live worker owns a different branch, without adding a role system, merge scheduler, duplicate task store, duplicate history system, or repository-specific branching logic.

> Line references in this document are exact for the baseline SHA above. If HEAD has moved before implementation begins, re-locate the referenced code and re-confirm every invariant below before editing. Do not preserve stale line numbers at the expense of preserving the design.

---

## 1. Final decision

Implement exactly three scopes and do not add a fourth orchestration layer:

1. **Project scope** — stable registered repository identity, repository policy, Project registration, and one shared Shrimp task authority.
2. **Branch workspace scope** — one Git branch checked out in one physical Git worktree, one stable Workspace identity, one Turn/Handoff/history scope, and at most one live owner.
3. **Integration policy scope** — repository-owned policy decides which branch may be created from which base and which target receives a merge. Developer does not know what `dev`, `main`, `task/*`, or `hotfix/*` mean.

The required safety invariant is:

```text
one Project
  -> many branch workspaces
  -> one branch per worktree
  -> at most one live Developer owner per branch workspace
```

Different branch workspaces in the same Project execute source/tool work concurrently.

Do **not** implement:
- model roles;
- permissions such as “release manager” or “integrator”;
- automatic branch naming;
- automatic task-to-branch mapping;
- automatic Shrimp scheduling;
- automatic merge/rebase/reset/stash;
- a merge queue;
- semantic conflict prediction;
- automatic deploy authorization;
- a second task database;
- a second history subsystem;
- cross-Runner distributed locking in this change.

An “integrator” is simply a model Turn that the owner explicitly opens on the integration branch. No separate permission concept is needed.

---

## 2. Why this is the minimum safe change

### 2.1 Current repository-wide work claim is too broad

At the baseline SHA, `runner/src/lease.rs:336-405` stores mutable work claims as:

```rust
work_claims: Arc<Mutex<HashMap<PathBuf, RepositoryWorkClaim>>>
```

and `enter_repository_work()` uses `lease.canonical_repository` as the key (`lease.rs:355-405`).

Today one physical repository root therefore serializes all mutable calls.

Once each branch has a separate physical worktree root, this existing mechanism can become workspace-local naturally. Do **not** introduce another source-work lock map if the existing key already becomes the branch worktree path.

### 2.2 One checkout cannot safely represent multiple simultaneous branches

`runner/src/workspace.rs:88-110` currently builds one repository Workspace whose root must equal the registered Project repository.

A single Git working tree has one HEAD/index. Merely changing the work-claim key to include a branch name while keeping one filesystem root is unsafe: a branch switch changes the filesystem state for every session using that root.

Use native Git linked worktrees. Do not clone the repository once per model.

### 2.3 Current history would incorrectly supersede other branch Turns

`runner/src/repository_history.rs:448-575` implements `ensure_turn_identity()`. Lines `519-568` deliberately mark **every active Turn in that history database** as `superseded_unfinalized` when a new repository interaction starts.

The existing regression `continuation_debt_is_exact_and_repository_turn_supersession_is_global` begins at `repository_history.rs:3168` and proves that behavior.

Therefore branch A and branch B must not share the same current history/Handoff database.

Do **not** change the RepositoryHistory schema. Give each branch workspace a stable Workspace ID and therefore a separate existing RepositoryHistory state key.

The canonical Project workspace keeps its current Workspace ID, so existing canonical repository history remains intact.

### 2.4 Shrimp must remain one Project authority

`runner/src/plan.rs:1-38` explicitly reads the existing Shrimp task files and states “No leases, child startup or second task store.”

`plan.rs:14-38` resolves relative Shrimp `DATA_DIR` against the registered Project repository, which is already the desired Project-level read authority.

However Runtime provider processes are built per Workspace/Lease (`runner/src/runtime.rs:1080-1157`). If a branch worktree starts Shrimp with the current relative `.developer/planner`, it would write a branch-local planner copy.

The installed Shrimp persistence implementation performs whole-file read/modify/write with plain `fs.writeFile` and has no file transaction/lock. Therefore independent Shrimp processes pointing at one shared `tasks.json` must also be serialized.

The minimal solution is:
- keep the existing Project planner files as the one task store;
- make branch Runtime instances pass Shrimp an **absolute** DATA_DIR resolved from the canonical Project root;
- serialize all `shrimp__*` calls per Project inside the Runner.

Do not create a new task store or migrate task semantics in this feature.

---

## 3. Target behavior

### 3.1 Generic Developer behavior

Examples are conceptual API calls:

```text
open_repository(repository="ProjectA", branch="task/admin", base_ref="dev")
open_repository(repository="ProjectA", branch="task/content", base_ref="dev")
```

Both may be live and mutate source concurrently because they have different worktree roots.

A second independent conversation requesting:

```text
open_repository(repository="ProjectA", branch="task/admin")
```

must fail with the existing public error code `RepositoryInUse` and a branch-specific message before any Turn is created or source mutation occurs.

Same-conversation/idempotent reopen of the same live branch returns/reuses the existing lease exactly as current reopen behavior does.

### 3.2 Vitreum repository policy

Developer must not hardcode this, but Vitreum policy uses:

```text
normal:
accepted dev -> task/<task> -> explicit integration Turn on dev -> dev
dev accepted -> explicit promotion -> main

hotfix only:
main -> hotfix/<task> -> explicit integration Turn on main -> main
                                          -> sync same fix back to dev
```

Task workers do not merge themselves into `dev`/`main` and do not deploy the shared Development/Production environment.

---

## 4. Exact authority split

| Concern | Authority after change | Notes |
|---|---|---|
| Project registration | canonical registered repository | unchanged |
| Repository policy | canonical Project root | never read policy from a task worktree copy |
| Product/reference docs | branch worktree for source content, policy authority from Project root | normal Git semantics |
| Source editing | branch workspace root | concurrent across branches |
| Git HEAD/index/status | branch workspace root | isolated per worktree |
| Mutable source work claim | branch workspace root | reuse current claim mechanism |
| Same-branch ownership | stable branch Workspace ID | exclusive |
| Different-branch ownership | separate Workspace IDs | concurrent |
| Turn/history/Handoff | stable Workspace ID | existing schema, separate state key |
| Shrimp tasks/dependencies | canonical Project planner | shared like one Jira board |
| Shrimp call concurrency | Project-scoped async guard | serialize all reads/writes |
| Project remove/reassign | Project-wide guard | must account for branch leases/worktrees |
| Merge target / release flow | repository policy + explicit owner instruction | not Developer logic |
| Build/deploy permission | repository CI/policy | not Developer role logic |

---

## 5. Public contract change

### 5.1 Source of truth

Edit `CONTRACT.json`, not generated `runner/src/contract.rs` directly.

At the baseline:
- authoritative node: `publicTools.open_repository`;
- `runtimeOperations.open_repository` is a `$ref`;
- generated Rust input is currently at `runner/src/contract.rs:11198-11213`;
- generated output is currently at `runner/src/contract.rs:11670-11698`;
- hosted generated-source verification is `.github/workflows/developer-delivery.yml:295-307` and runs `cargo +"$RUST_PIN" run --locked -p xtask --bin xtask -- sync`.

### 5.2 Add optional input fields

Add:

```json
"branch": {
  "type": "string",
  "minLength": 1,
  "maxLength": 255,
  "description": "Explicit local Git branch to bind this repository workspace to. When omitted, preserve legacy repository-open behavior."
},
"base_ref": {
  "type": "string",
  "minLength": 1,
  "maxLength": 1024,
  "description": "Explicit Git ref/commit used only to create branch when branch does not yet exist locally. Never inferred or fetched automatically."
}
```

Validation rules:
- `base_ref` without `branch` is invalid.
- Existing local `branch` + supplied `base_ref` is invalid; do not silently reinterpret lineage.
- Missing local `branch` requires `base_ref`.
- Validate branch with `git check-ref-format --branch`; do not reimplement Git ref grammar.
- Do not fetch.
- Do not guess `dev`, `main`, default branch, remote HEAD, or upstream.

### 5.3 Output

Add optional `branch` to `OpenRepositoryOutput`.

Keep:
- `repository` = canonical registered Project repository path;
- `workspace` = actual stable Workspace ID;
- `git.branch` = observed current checked-out branch.

Do not expose a new public `workspace_root` unless implementation proves a consumer requires it. Avoid unnecessary contract surface.

### 5.4 Error reuse

Do **not** add another public error enum unless implementation proves the existing code cannot represent the case.

`RepositoryInUse` already exists in `ToolErrorContentCode` (`runner/src/contract.rs:14098-14107` region) and is appropriate for “requested branch workspace already has a different live owner.”

Use a precise message such as:

```text
branch "task/admin" is already owned by another live repository session; continue that session or close it before opening this branch elsewhere
```

Keep `RepositoryWorkBusy` for invoke-time mutable-call contention/fencing. Do not overload it for branch-open ownership.

---

## 6. Workspace and Git worktree implementation

### 6.1 Extend Workspace, do not create a parallel BranchSession type

Current Workspace is `runner/src/workspace.rs:24-34`.

Add only the identity required by existing layers:

```rust
pub branch: Option<String>,
pub project_repository: Option<PathBuf>,
```

Semantics:
- Ephemeral Workspace: both are `None`.
- Legacy repository Workspace: `branch=None`, `project_repository=Some(registered_root)`, `root=registered_root`.
- Explicit branch Workspace: `branch=Some(name)`, `project_repository=Some(registered_root)`, `root=actual checked-out worktree root`.

Do not create another runtime/session/workspace hierarchy.

### 6.2 Preserve canonical Project workspace identity

Current `repository_workspace_id()` at `workspace.rs:65-74` must remain unchanged for legacy/canonical workspace compatibility.

Add a deterministic branch ID helper, for example:

```text
repository-branch-<sha256(stable-project-workspace-id + NUL + exact-branch-name)>
```

The branch name itself must not become a filesystem path component.

The ID must satisfy current `validate_id()` grammar (`workspace.rs:76-85`).

### 6.3 Managed worktree root

Reuse existing Developer state:

`resource_resolver::Resolver::workspaces_state()` (`runner/src/resource_resolver.rs:119-124`).

Use:

```text
state.workspaces/<branch-workspace-id>/root
```

This mirrors the existing managed workspace layout (`workspace.rs:113-119`) and avoids a new state root.

### 6.4 Worktree selection/materialization algorithm

Implement one bounded helper in/near `workspace.rs`. It must use `std::process::Command` with argument arrays, never shell-concatenated Git commands.

Algorithm:

1. Resolve Project snapshot and canonical registered repository.
2. Validate requested branch with:
   `git check-ref-format --branch <branch>`.
3. Determine current symbolic branch of the canonical Project root.
4. If requested branch is already checked out at the canonical Project root:
   - use canonical root;
   - use the existing canonical Project Workspace ID;
   - mark `Workspace.branch=Some(requested)`;
   - do not create another worktree.
5. Otherwise derive deterministic branch Workspace ID and managed root.
6. Inspect `git worktree list --porcelain` from canonical Project root.
7. If requested branch is already checked out in another worktree:
   - if it is exactly the deterministic managed root and belongs to the same Git common directory, reopen it;
   - otherwise fail closed. Never steal it.
8. If deterministic root exists:
   - verify it belongs to the same Git common directory;
   - verify `symbolic-ref --short HEAD` exactly equals requested branch;
   - otherwise fail closed. Do not reset/repair it automatically.
9. If local branch exists:
   - reject supplied `base_ref`;
   - create missing managed worktree with:
     `git worktree add <root> <branch>`.
10. If local branch does not exist:
    - require explicit `base_ref`;
    - verify `base_ref^{commit}` resolves locally;
    - create with:
      `git worktree add -b <branch> <root> <base_ref>`.
11. Never use:
    - `git worktree add --force`;
    - `git checkout --ignore-other-worktrees`;
    - `git switch --ignore-other-worktrees`;
    - `-B`;
    - implicit reset/rebase/stash/fetch/pull.

If worktree creation fails, return the Git failure cleanly. Do not attempt heuristic repair.

### 6.5 Remote-only branch collision

Before creating a missing local branch, check whether an obvious remote-tracking branch with the same intended name already exists. Do not silently create a divergent local branch from an unrelated base.

The simplest safe rule:
- if branch is absent locally and an equivalent remote-tracking ref is detected, require the caller to supply that remote-tracking ref explicitly as `base_ref`;
- never auto-track or fetch.

### 6.6 Dirty canonical root

Creating a task branch from `base_ref=dev` means from the **Git ref commit**, not from uncommitted files in the canonical worktree.

Do not copy/stash/commit canonical dirty state into a new branch.

This is deliberate and matches “accepted dev” semantics.

---

## 7. Lease and ownership behavior

### 7.1 Keep current work-claim mechanism

Current `Lease::new_with_activity` sets `canonical_repository = workspace.root` at `lease.rs:230-265`.

Preserve the meaning “current execution/workspace root” for this compatibility field.

Add a separate Project-root projection if needed, preferably:

```rust
pub project_repository: Option<PathBuf>
```

derived from `workspace.project_repository`.

Do not globally reinterpret every existing `canonical_repository` use without classification.

Once branch workspaces use different `workspace.root` values, `enter_repository_work()` at `lease.rs:355-405` naturally becomes per-worktree/per-branch without a second claim system.

### 7.2 Make explicit branch workspaces exclusive

Current `insert_repository()` at `lease.rs:467-482` allows different conversations to hold leases for the same workspace.

Change behavior only where branch ownership requires it:

- same Workspace + same conversation owner -> idempotent reuse;
- same branch Workspace + different conversation owner -> `RepositoryInUse`;
- explicit branch Workspace mapped to canonical root must also be exclusive;
- a legacy no-branch lease and an explicit branch lease that map to the same canonical Workspace must not coexist;
- legacy no-branch vs legacy no-branch behavior remains backward-compatible and retains existing work-claim fencing.

Add an atomic insert result for “in use by another owner” if necessary. Do not leak/reuse another conversation’s lease.

### 7.3 Preflight before history side effects

In `open_repository` (`native.rs:1989-2150`), resolve/materialize Workspace first.

Before resolving/starting branch history, inspect live lease ownership by Workspace ID:
- same conversation may reuse;
- incompatible owner returns `RepositoryInUse`.

The final `insert_repository()` must repeat the exclusivity check atomically to close the race between preflight and insertion.

A losing race must:
- close the newly built Runtime;
- return `RepositoryInUse`;
- not create a Turn;
- not mutate source.

### 7.4 Branch invariant check

A model can technically invoke Git itself inside its worktree. Repository policy says it must not switch to another branch, but Developer should detect workspace drift rather than silently continuing with a stale Workspace identity.

For explicit branch workspaces:
- before mutating invocation, verify `symbolic-ref --short HEAD == lease.branch`;
- after mutating invocation, verify it again;
- if it changed, fail closed with an existing suitable invalid-config/session error and tell the caller the branch workspace no longer matches its assigned branch and must be restored/reopened before further mutation.

Do not parse shell command strings to blacklist `git switch`; that would be brittle and create a second permission language.

Git's own worktree protection remains the hard protection against the same branch being checked out in two worktrees.

---

## 8. History and Handoff — reuse the existing system

### 8.1 No new schema

Keep `RepositoryHistory` schema and Turn semantics unchanged.

Current `RepositoryHistory::open()` uses a workspace state key (`repository_history.rs:196-230`). Current Handoff is one singleton **inside that database** (`repository_history.rs:880-900`).

That is correct once each branch has its own Workspace state key.

### 8.2 Teach workspace root resolution about managed branch roots

Current `workspace::id_for_root()` at `workspace.rs:387-407` recognizes:
- registered ephemeral roots;
- registered Project repository roots.

Add recognition for deterministic Developer-managed branch roots under:

```text
state.workspaces/<validated repository-branch-* id>/root
```

Requirements:
- canonicalize the root;
- require exact expected managed path shape;
- validate the parent Workspace ID;
- accept only the dedicated branch-workspace ID prefix/grammar;
- never treat an arbitrary filesystem directory as a managed repository workspace.

Then existing Activity paths that call `workspace::state_key(config_dir, root)` continue to work without a broad Activity refactor.

### 8.3 Open_repository must select history after selecting branch Workspace

Current code at `native.rs:2037-2055` resolves Conversation history from the canonical registered repository before the Lease exists.

Change that to the selected Workspace history scope.

Likewise `activity::restore_conversation` call at `native.rs:2103-2115` must restore using the selected Workspace root/state key.

### 8.4 query_history requires no new selector

`QueryHistoryInput` already requires a live `lease` (`contract.rs:11717-11747`).

`query_history()` at `native.rs:1671-1695` obtains that lease and calls `repository_history(runner, &lease)`.

Therefore do not add a branch/history aggregation API in V1.

Expected behavior:
- query_history on task/admin lease -> task/admin history;
- query_history on task/content lease -> task/content history;
- reopen task/admin -> same stable task/admin history/Handoff;
- canonical/legacy Project workspace -> existing history remains unchanged.

Project-wide cross-branch history aggregation is explicitly deferred.

---

## 9. Shared Shrimp authority (“one Jira board”)

### 9.1 Keep one existing task store

Do not add a second planner/database.

The Project’s configured Shrimp DATA_DIR remains authoritative.

`runner/src/plan.rs:14-38` already resolves Project planner state from the registered Project repository, so `critical_path` and owner plan reads already have the desired Project scope.

### 9.2 Make branch Runtime Shrimp point to the Project planner

Current canonical component configs use a relative `.developer/planner`:
- `runner/src/linux_components.rs:89`;
- `runner/src/windows_release.rs:155-158`.

The installed Shrimp patch supports exact absolute DATA_DIR (`setup/tooling/patch-shrimp-zod4.mjs:91-125`).

In `Runtime::build()` (`runtime.rs:1080-1157`):
- when Workspace is an explicit repository branch workspace;
- clone the existing Shrimp ServerConfig as already done for configured providers;
- if its configured DATA_DIR is relative, resolve it against `Workspace.project_repository`, not `Workspace.root`;
- pass the resulting absolute path to that branch Runtime’s Shrimp provider.

Do not change the configured canonical Project planner location.

Do not change `plan.rs` to read a branch planner.

Do not modify `ops/codex/shrimp-repo-wrapper.sh` as part of this feature unless source tracing proves that wrapper is actually the Developer release runtime launch path. It is an adapter path and must not become a second runtime authority by accident.

### 9.3 Serialize every Shrimp call per Project

Because current Shrimp persistence uses unguarded whole-file read/modify/write, serialize **all** Shrimp calls, including reads. A reader concurrent with a write must not observe partially written JSON.

Add one Project-scoped async coordination map, preferably on an existing Runner/LeaseMap-owned coordination object:

```text
Project identity -> Arc<tokio::sync::Mutex<()>>
```

Rules:
- acquire no std mutex across `.await`;
- copy/clone the Arc first, then await;
- key by stable Project identity, not branch;
- acquire only for `input.tool` whose provider prefix is exactly `shrimp`;
- acquire in the single common `invoke_leased()` path at `native.rs:3248-3298`;
- keep this lock independent of source-work claims;
- release immediately after the Shrimp call.

Do not create a Shrimp scheduler, task lease, or per-task lock.

### 9.4 Existing planner dirty-state behavior

This feature intentionally does **not** migrate Shrimp out of the repository or change its persistence format. That would be a separate task-authority migration.

The important V1 property is that branch workers do not mutate their branch-local `.developer/planner` copies; they all operate on one Project planner authority.

---

## 10. Project vs workspace consumers — audit before editing

Before implementation, re-run the complete `canonical_repository` usage search. Do not use a blanket rename.

Classify each caller:

### Workspace/root scoped — use branch worktree root

These must reflect the actual branch:
- Runtime provider working directory (`runtime.rs:1080+`);
- compact Git context (`native.rs:2563-2574` -> `projects::compact_git_context`);
- Activity/history state for the current branch Workspace;
- source work claim;
- close/finalize “this workspace has active call” checks;
- workspace-local managed execution if it truly operates on branch source.

### Project scoped — use stable registered Project root/identity

These must not silently change to branch root:
- repository policy loading (`native.rs:2472-2477`);
- `repository` field returned to clients;
- Project registration/remove/reassign safety;
- Project Shrimp DATA_DIR;
- Project-level repository/status/publication operations that are explicitly about the registered source;
- any repository management path whose contract names a Project rather than a Workspace.

Add explicit accessors/helpers rather than repeatedly guessing which path a call needs.

---

## 11. Project management safety

Current Project deletion already checks both `holds_repository` and `holds_project` at `runner/src/projects.rs:1153-1168`. Preserve that.

Current `SetWorkingDirs` at `projects.rs:1117-1141` only checks repository paths. Extend it to reject reassignment while the Project has any live branch lease via `holds_project`.

Also audit other Project-wide mutations/publication guards that currently use `repository_has_active_work(project_root)` (examples around `projects.rs:570-597` and `2415-2419`). Once work claims are workspace-root scoped, Project-wide safety checks must not mistakenly conclude “idle” merely because the canonical root has no active call while a branch Workspace is active.

Use:
- `holds_project` for live Project leases;
- explicit project-wide aggregation only where the operation truly requires no live branch work.

Do not globally redefine `repository_has_active_work`; close/finalize still needs a workspace-local active-call check.

### Persistent worktrees after leases close

Branch worktrees intentionally survive lease close so dirty/unpublished work survives.

V1 must not auto-delete worktrees.

When deleting/reassigning a Project, fail closed if managed branch worktrees for that Project still exist. Do not orphan them or silently remove them.

A future explicit cleanup command may be designed separately. No janitor, TTL, timer, or background pruning is part of this change.

---

## 12. Model-facing awareness

When `branch` is present, add concise generic instructions to `open_repository_output()` near the existing instruction composition at `native.rs:2580-2589`:

```text
This lease is bound to Git branch "<branch>" in an isolated repository workspace.
Operate only in this assigned branch workspace. Do not switch to or take over another branch.
Merging or changing another branch is controlled by repository policy and explicit owner instruction.
Completing this Turn does not imply integration or deployment.
```

Do not mention `dev`, `main`, task prefixes, hotfix prefixes, or Vitreum in Developer core.

The repository’s `.developer/PROJECT_POLICY.md` supplies those rules.

---

## 13. Vitreum companion policy and CI

The Vitreum repository policy is a separate repository authority and must not be duplicated inside Developer.

The agreed policy is:
- task branches start from current accepted `dev`;
- one active task branch represents one executable Shrimp workstream;
- workers only own their branch;
- explicit integrator Turn owns `dev`;
- source worker Turn must be stopped/closed before review/integration;
- integrator records source HEAD SHA at review start and rechecks the same SHA immediately before merge;
- task branches never deploy shared Development;
- accepted `dev` promotes to `main`;
- hotfix is the only normal branch created from `main`;
- explicit main integrator merges hotfix;
- accepted hotfix is synchronized back to `dev`;
- no self-merge merely because a task is complete.

### Known Vitreum CI gap

Current Vitreum `.github/workflows/verify.yml`:
- verifies pushes to `dev` and `main`;
- PR verification currently targets `main`;
- canonical build is automatic for `main` push/PR or explicit manual build, not ordinary `dev` push.

Therefore “merge to dev -> Development build/deploy” is **not fully automatic today**.

Do not solve that in Developer. Treat it as a separate Vitreum CI follow-up after Developer branch-workspace support lands.

---

## 14. Integration race and conflict rules

Developer branch isolation does not prove semantic independence of two tasks. Shrimp and repository planning must do that.

Required repository-level workflow:
1. Shrimp dependency/scope decides what may run in parallel.
2. Each worker changes only its own branch.
3. Worker closes/stops before integration.
4. Integrator pins source branch HEAD SHA.
5. Integrator reviews that SHA.
6. Integrator verifies source branch HEAD is unchanged immediately before merge.
7. Integrator merges one branch at a time into current target branch.
8. Conflicts are resolved at integration, not by an automatic Developer scheduler.
9. Hosted integrated verification is the correctness gate for the combined state.

If `dev` moved while a worker was running, do not auto-rebase the task branch. The integrator handles the current target state explicitly.

---

## 15. File-by-file implementation map

### `CONTRACT.json`
**Change**
- add optional `branch`, `base_ref` to `open_repository`;
- add optional output `branch`;
- update open_repository description with branch-workspace semantics and backward compatibility.

**Do not**
- add role/permission fields;
- add merge/deploy fields.

### `runner/src/workspace.rs`
Baseline anchors:
- Workspace fields: `24-34`;
- repository workspace ID: `65-74`;
- repository constructor: `88-110`;
- managed workspace state root pattern: `113-119`;
- root-to-ID mapping: `387-415`;
- tests: `433-482`.

**Change**
- add branch + project root metadata;
- add deterministic branch Workspace ID;
- add managed branch root helper;
- implement safe Git worktree resolution/materialization;
- extend root-to-ID recognition for managed branch roots;
- add focused tests.

### `runner/src/lease.rs`
Baseline anchors:
- Lease fields/new: `184-265`;
- work claims: `336-418`;
- repository lease insertion: `467-482`;
- project/repository ownership helpers: `438-572`.

**Change**
- project root projection if needed;
- branch-aware exclusive insertion semantics;
- Project Shrimp async lock map/helper if this remains the smallest owner location;
- keep work claims workspace-root keyed.

### `runner/src/native.rs`
Baseline anchors:
- query_history lease routing: `1671-1695`;
- open_repository: `1989-2150`;
- open output/history/git/instructions: `2463-2619`;
- mutating work claim: `3186-3203`;
- common invoke path: `3248-3298`;
- existing repository contention regression: `6727+`.

**Change**
- select branch Workspace before history;
- preflight same-branch ownership;
- restore branch-scoped Activity/history;
- use Project root for repository policy;
- use Workspace root for Git context;
- include output branch;
- add model branch instruction;
- add pre/post branch invariant validation;
- acquire Project Shrimp guard in common invoke path;
- change/extend existing concurrency regression rather than duplicate it.

### `runner/src/runtime.rs`
Baseline anchors:
- Runtime fields/build: `1061-1157`;
- provider prefix/read-only routing: `1211-1275`;
- child provider start/env: `3249+`.

**Change**
- for explicit branch Workspace only, resolve Shrimp relative DATA_DIR against Project root and make it absolute before provider creation;
- leave all other repository-bound providers on branch Workspace root unless their existing contract says otherwise.

### `runner/src/repository_history.rs`
**Prefer no schema change.**

Keep global supersession semantics **within one Workspace history DB**.

Do not rewrite the existing global-supersession regression; it remains correct for a single workspace.

Only add helpers if required to open history directly from a Workspace ID.

### `runner/src/plan.rs`
**Prefer no semantic change.**

It already reads one Project planner authority.

Only add/adjust a small helper if implementation needs a single canonical function for Project planner path.

Do not add branch plan state.

### `runner/src/projects.rs`
**Change only proven Project-wide guards**
- `SetWorkingDirs` must block while any Project branch lease is live;
- deletion/reassignment must not orphan managed branch worktrees;
- audit repository-active-work guards so Project-wide operations remain Project-wide after source work claims become worktree-local.

Do not route normal branch merging through manage_projects.

### Generated files
Regenerate from `CONTRACT.json` through the existing xtask authority. Do not manually maintain generated contract projections.

---

## 16. Implementation sequence — fastest safe path

Use these bounded batches. Do not mix unrelated cleanup/refactoring.

### Batch A — contract + Workspace primitive
1. Re-confirm HEAD and current lines.
2. Edit `CONTRACT.json`.
3. Add Workspace branch/project-root fields.
4. Add branch ID and managed path helpers.
5. Add Git worktree materialization/reopen logic.
6. Add Workspace unit coverage.
7. Source/diff sanitation only.

### Batch B — open/lease/history isolation
1. Update open_repository selection order.
2. Add same-branch preflight.
3. Add atomic branch-exclusivity insertion.
4. Route Activity/History through branch Workspace state key.
5. Keep canonical workspace compatibility.
6. Return branch + correct branch Git context.
7. Add branch-specific model instructions.
8. Extend the existing repository concurrency test.

### Batch C — shared Shrimp
1. Resolve Shrimp DATA_DIR to canonical Project planner for branch Runtime.
2. Add one Project-scoped async Shrimp mutex.
3. Acquire it only around `shrimp__*` execution.
4. Test shared task visibility and concurrent mutation serialization.
5. Do not change task schema/store.

### Batch D — Project safety
1. Audit every `canonical_repository` consumer.
2. Convert only Project-level consumers to explicit Project root.
3. Extend Project mutation guards.
4. Add branch invariant pre/post check.
5. Add reopen/dirty-preservation acceptance.

### Batch E — generated source + hosted verification
1. Use the smallest hosted generated/Runner scope that covers the current batch.
2. Apply generated-source patch/output according to repository workflow.
3. Do not rerun already-green overlapping scopes after every small edit.
4. When implementation stabilizes, finalize version once.
5. Freeze exact SHA.
6. Run one full hosted verification on that exact SHA.
7. Build/deploy/release the same accepted candidate through the normal Developer delivery path.

---

## 17. Test plan — no duplicated suites

Every property should have one authoritative regression.

### 17.1 Workspace unit tests — `workspace.rs`

Extend existing identity tests around `433-482` to prove:
- same Project + same branch -> same Workspace ID across reopen;
- same Project + branch A/B -> different Workspace IDs/roots;
- branch ID independent of physical state relocation;
- branch name cannot escape managed state path;
- invalid Git branch rejected by Git validation;
- existing managed root with wrong branch/common Git dir fails closed.

Do not retest Turn behavior here.

### 17.2 Native concurrency acceptance — extend current test family

Use the existing `repository_access_is_nonexclusive_but_work_claim_is_single_and_fenced` test as legacy behavior authority.

Keep one legacy case proving no-branch behavior remains compatible.

Add one branch-mode test covering in one scenario:
1. branch A and branch B open in different conversations;
2. both Turns remain active — neither supersedes the other;
3. workspaces and Git roots differ;
4. mutable call in A can overlap mutable call in B;
5. second conversation opening A gets `RepositoryInUse`;
6. Busy/open failure creates no extra Turn;
7. close A;
8. reopen A in another conversation;
9. same Workspace/history returns and dirty work remains;
10. branch B was unaffected.

Do not create separate tests for each of these if one deterministic fixture proves them together.

### 17.3 History regression

Keep `repository_history.rs:3168+` unchanged as the single-workspace global supersession contract.

Prove branch independence at the native Workspace level rather than adding branch columns/schema tests to RepositoryHistory.

### 17.4 Shrimp shared-authority regression

Extend existing plan/runtime fixtures rather than duplicating plan parsing.

Prove:
- branch A and B expose the same current plan revision/task state;
- branch A Shrimp update is immediately visible to B;
- two concurrent Shrimp mutations cannot lose one another;
- a read concurrent with a write never observes invalid JSON;
- branch-local planner files are not selected as authority.

Use a deterministic test provider/fixture if possible; do not make the unit suite depend on a live external MCP package.

### 17.5 Branch invariant regression

One focused test:
- branch workspace starts on assigned branch;
- simulate branch drift;
- next mutable call fails closed;
- no further source mutation occurs until workspace is corrected/reopened.

### 17.6 Project mutation regression

Extend nearest existing manage_projects guard test to prove:
- live branch lease blocks Project reassignment/delete;
- persisted managed branch worktree prevents destructive Project removal/reassignment if it would orphan work;
- no unrelated Project is blocked.

### 17.7 Generated and hosted gates

Do not add a new CI workflow.

Use existing Developer delivery scopes:
- generated source;
- Runner;
- only other invalidated scopes if implementation touches them;
- one final full verify.

---

## 18. Acceptance criteria

Implementation is complete only when all are true:

1. `open_repository` without branch behaves exactly as before.
2. Explicit branch open reports the actual branch and uses an isolated worktree when needed.
3. Two different branches of one Project can run mutable source calls concurrently.
4. Two independent conversations cannot live-own the same explicit branch.
5. Same-conversation branch reopen is idempotent.
6. Git itself is never bypassed with force/ignore-other-worktrees.
7. Dirty/unpublished branch work survives close/reopen.
8. A branch Turn does not supersede a Turn on another branch.
9. Branch Handoff A cannot overwrite branch Handoff B.
10. query_history on a branch lease returns that branch workspace history.
11. Existing canonical Project history remains available unchanged.
12. All branch workers see one Project Shrimp task authority.
13. Concurrent Shrimp operations cannot lose task updates.
14. Worker source Git status does not include task mutations made through a different branch planner copy.
15. Repository policy is read from the canonical Project root.
16. Git status/context returned to the model reflects its actual branch worktree.
17. A branch workspace that drifted to another branch fails closed.
18. Project deletion/reassignment cannot orphan live or preserved managed branch work.
19. No automatic merge/rebase/reset/stash/fetch/pull is introduced.
20. No Developer code contains Vitreum-specific `dev/main/task/hotfix` policy.
21. Existing Turn idempotency and Busy/retry regressions remain green.
22. One final hosted full verification succeeds on the frozen release SHA.

---

## 19. Edge-case checklist before calling the implementation done

The implementer must explicitly check and report each item:

- [ ] canonical repository currently on the requested branch;
- [ ] requested branch already in deterministic managed worktree;
- [ ] requested branch checked out in a different external worktree;
- [ ] missing branch with no base_ref;
- [ ] missing branch with invalid base_ref;
- [ ] local branch exists but caller also supplied base_ref;
- [ ] branch name with slashes/path-like content;
- [ ] canonical root dirty;
- [ ] branch worktree dirty;
- [ ] same branch concurrent open;
- [ ] different branch concurrent open;
- [ ] same conversation reopen;
- [ ] Runner restart then branch reopen;
- [ ] worktree path exists but is wrong Git repository;
- [ ] worktree path exists on wrong branch;
- [ ] branch drift after open;
- [ ] external source branch moved after integration review began;
- [ ] Project remove/reassign with branch lease live;
- [ ] Project remove/reassign with preserved branch worktree but no lease;
- [ ] concurrent Shrimp reads/writes;
- [ ] legacy no-branch open behavior;
- [ ] explicit branch mapped to canonical root while a legacy lease is live;
- [ ] legacy open attempted while explicit canonical-branch lease is live;
- [ ] finalization/close does not alter Git state;
- [ ] generated contract is synchronized once;
- [ ] no new overlapping CI workflow/test suite.

---

## 20. Explicitly deferred

These are not blockers for this feature:

- cross-Runner/global branch ownership;
- project-wide UI aggregation of all branch histories;
- automatic worktree garbage collection;
- automatic merged-branch deletion;
- merge queue;
- task scheduler;
- automatic task-to-branch creation from Shrimp;
- branch semantic conflict prediction;
- automatic `dev`/`main` promotion;
- changing Shrimp persistence format/location;
- Vitreum Development CI trigger redesign.

If one of these becomes necessary during coding, stop and prove why the acceptance criteria cannot be met without it before expanding scope.

---

## 21. Release/version plan

The baseline is `2.5.17`.

Do not bump version during intermediate edits.

After the implementation and focused hosted gates are stable:
1. inspect the current repository version again;
2. if `2.5.17` is still the latest source version, bump once to `2.5.18`; otherwise increment from the actual current version and do not collide with a release that landed meanwhile;
3. synchronize all repository-owned version projections through the existing authoritative process;
4. publish/freeze the exact source SHA;
5. run one full hosted verification;
6. build once;
7. deploy/promote the same artifact;
8. perform the normal live acceptance;
9. release the same accepted artifact.

Do not rerun a full suite after every repair. Rerun only the smallest failed/invalidated hosted scope until the candidate is stable.

---

## 22. Vitreum operational usage after Developer support lands

Normal worker assignment:

```text
Open Vitreum on task/<shrimp-task> from dev.
Implement only the assigned Shrimp scope.
Commit/publish only this branch.
Do not merge to dev/main and do not deploy the shared environment.
When acceptance for your task branch is satisfied, close the worker Turn and report the exact branch HEAD SHA.
```

Integration assignment:

```text
Open Vitreum explicitly on dev.
Take completed task/<task> at the reported SHA.
Verify the source branch HEAD is unchanged from the reviewed SHA.
Review and merge it into current dev.
Run only the required integrated hosted gates.
Do not perform unrelated task implementation in this dev integration Turn.
```

Production promotion:

```text
After Development acceptance, open the explicit main integration/promotion Turn and promote accepted dev to main according to repository policy.
```

Hotfix:

```text
Open hotfix/<task> from main.
Worker owns only hotfix branch.
Close worker before integration.
Explicit main integrator reviews/pins/merges exact hotfix SHA.
After Production acceptance, synchronize the same fix back into dev.
```

---

# Codex implementation prompt

Use the following prompt verbatim or with only repository-path details adjusted.

```text
You are implementing the approved same-Project multi-model branch-workspace feature directly in the remote-repository-runtime-developer repository.

First read MULTI_MODEL_BRANCH_WORKSPACES_IMPLEMENTATION_PLAN.md in full. Treat it as the implementation specification.

Baseline when the plan was authored:
- repository: remote-repository-runtime-developer
- branch: main
- SHA: f5cc1a8bada8749cbd0adf9a5d42f1fd5b66a27f
- version: 2.5.17

Before editing:
1. Inspect current HEAD, git status, repository policy, CONTRACT.json, and the exact source locations referenced by the plan.
2. If HEAD has moved, re-locate line references and verify the plan invariants against current source. Preserve the invariants; do not blindly apply stale line numbers.
3. Preserve all existing user work. Do not reset, clean, stash, discard, or overwrite unrelated changes.
4. Re-run a complete search of canonical_repository consumers and classify each as Project-scoped or Workspace-scoped before changing path semantics.
5. Confirm the actual Developer Shrimp launch path and do not modify Codex adapter wrappers unless they are proven to be part of the Developer runtime path.

Implement the smallest coherent design in the plan:

- open_repository gets optional branch and base_ref.
- No branch preserves legacy behavior.
- Explicit branch uses one deterministic managed Git worktree under existing state.workspaces.
- One explicit branch workspace has at most one live owner; same-conversation reopen is idempotent.
- Different branches of one Project may execute mutable source work concurrently.
- Never bypass Git worktree exclusivity with --force, -B, or --ignore-other-worktrees.
- Never fetch, pull, rebase, reset, stash, merge, or guess a base automatically.
- Keep the canonical registered Project repository as Project authority.
- Keep the actual branch worktree as source/runtime/Git/work-claim authority.
- Reuse existing RepositoryHistory schema with stable Workspace state keys; do not add a parallel history system.
- Branch A must not supersede or overwrite branch B Turn/Handoff state.
- query_history remains lease-bound; do not add project-wide branch aggregation in this change.
- Shrimp remains one Project task authority, like one Jira board.
- Branch Runtime instances must use the canonical Project Shrimp DATA_DIR rather than a branch-local planner.
- Serialize every shrimp__* call per Project to prevent read/write and write/write races.
- Do not add task scheduling, model roles, permissions, branch naming rules, merge automation, or Vitreum-specific dev/main logic.
- Add branch invariant checks so a lease does not silently continue after its worktree changes away from its assigned branch.
- Preserve dirty/unpublished branch work across close/reopen.
- Do not add automatic worktree cleanup.
- Project deletion/reassignment must not orphan live or preserved managed branch worktrees.

Keep implementation layered into the existing Workspace, LeaseMap, Runtime, RepositoryHistory and open_repository paths. Do not create a second branch-session subsystem.

Testing:
- Extend existing authoritative tests instead of creating overlapping suites.
- Preserve the existing legacy repository contention test.
- Add one branch-mode concurrency acceptance covering two branches, same-branch rejection, no cross-supersession, close/reopen and dirty preservation.
- Keep RepositoryHistory single-workspace supersession behavior unchanged.
- Add one focused shared-Shrimp concurrency regression.
- Add one branch-drift fail-closed regression.
- Extend nearest Project mutation guard tests.
- Do not add another CI workflow.

Verification/delivery:
- Follow the repository's efficient-continuous-delivery policy.
- Do not run local repository builds/tests when a valid hosted GitHub Actions path exists.
- During iteration use only the smallest invalidated hosted scope (normally generated and/or Runner for this change).
- Do not rerun already-green overlapping gates.
- Regenerate contract projections from CONTRACT.json through the authoritative xtask sync path; do not hand-maintain generated contract.rs as source of truth.
- Once stable, finalize the version exactly once. If 2.5.17 is still current, use 2.5.18; otherwise increment from the actual current version.
- Freeze the exact SHA.
- Run one final full hosted verification on that SHA.
- Build/deploy/release the same accepted candidate through the existing Developer delivery path.

Before declaring completion, explicitly walk every acceptance criterion and edge case in the plan. If you discover that an additional layer is required, do not add it automatically: first prove why the stated acceptance criteria cannot be met by extending the existing layer.

Final report must include:
- exact files changed;
- old vs new Workspace/Project/work-claim ownership semantics;
- exact worktree lifecycle;
- same-branch rejection behavior;
- history/Handoff isolation behavior;
- shared Shrimp routing and serialization mechanism;
- Project mutation safeguards;
- tests changed/added and why none overlap;
- hosted workflow run IDs and conclusions;
- frozen source SHA;
- final version;
- artifact/release/deployment evidence if performed;
- every intentionally deferred item from the plan.
```
