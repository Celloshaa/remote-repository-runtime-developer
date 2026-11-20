# Developer 2.4.10 — Unified Immediate Hotfix, Artifact Lifecycle, and Zero-Downtime Release

Work only in:

`\\?\D:\Developer\Repositories\p3b-v7`

This is the single implementation prompt for the next Developer 2.4.10 release.

The goal is to implement exactly **two fixes**, verify them, then ship **Developer 2.4.10** with the already-proven zero-downtime release path:

1. **Durable managed-execution cross-session lifecycle hotfix**
2. **Turn document/artifact lifecycle fix**
   - automatic document registration
   - exact Turn history attribution
   - local-first model/Desktop access
   - online access only by streaming the local Runner file through the existing secure tunnel
   - no Cloudflare artifact persistence
   - safe Turn-end commit/push of persistent repository documents

Then build, validate, activate, install, and live-test 2.4.10.

Do not broaden scope.

---

## 0. Mandatory operating rules

Before mutation:

1. Read the current canonical Handoff fully.
2. Read the active Shrimp plan/tasks.
3. Treat Shrimp as the task-state authority.
4. Reuse existing task `c938b037-46a5-42ed-a0be-56fb451df1df` for the Turn artifact-history work. Do not duplicate it.
5. If a durable-job lifecycle task already exists, reuse it. Otherwise create only the minimum task needed for that fix.
6. Preserve all unrelated dirty work. Do not reset, clean, discard, overwrite, or silently absorb another Turn's changes.

Forbidden:

- `git reset --hard`
- `git clean`
- blind `git add -A`
- force push
- destructive rollback of unrelated work
- Browser ownership redesign
- lease architecture redesign
- dependency upgrades
- component upgrades
- unrelated cleanup/refactor

Current unrelated dirty files must be preserved exactly unless they are already valid approved 2.4.10 release work and must be intentionally integrated.

---

# PART A — Durable job lifecycle hotfix

## 1. Root cause is already confirmed — do not re-research

The current bug is a self-deadlock in the public `manage_execution stop` path.

Current behavior:

```text
durable job running
→ later/new repository session calls manage_execution stop
→ stop is classified as requiring generic repository work ownership
→ host_job::has_running(repository) == true
→ enter_repository_work(...) returns RepositoryWorkBusy
→ ManageExecutionInput::Stop is never dispatched
→ host_job::request_stop(...) never runs
→ the durable job itself permanently keeps the condition true
```

The lower-level `host_job::request_stop` is already correctly scoped by config/repository/job ID and does not require originating session ownership.

The defect is the outer repository-work claim classification.

Relevant source already identified:

- `runner/src/runtime.rs`
- `runner/src/native.rs`
- `runner/src/lease.rs`
- `runner/src/host_job.rs`

Do not change `owner_lease` or redesign `host_job`.

---

## 2. Minimal required patch

Keep the patch small.

For `manage_execution`, these existing-job lifecycle actions must bypass the generic repository work claim:

```text
status
wait
wait_terminal
output
stop
```

Equivalent effective behavior in the current classifier:

```rust
Some("status" | "wait" | "wait_terminal" | "output" | "stop") => Ok(true)
```

Do not refactor the entire concurrency model for this release.

It is acceptable to retain the current helper name even if `stop` is not semantically read-only; add a precise comment explaining that this branch means the existing-job control/observation action bypasses the generic repository-work claim.

Do not change:

- new-job `run` concurrency behavior
- idempotent existing-job recovery semantics
- `owner_lease`
- `host_job::request_stop`
- Browser/session ownership
- `manage_execution update` unless an existing failing test proves a direct requirement

---

## 3. Required durable-job regressions

### A. Public close/reopen stop regression

Use the public Developer path, not direct `host_job::request_stop`.

```text
Lease/Turn A
→ manage_execution run long-running fixture
→ job running
→ close/release A

Lease/Turn B
→ reopen same workspace
→ manage_execution status(job) succeeds
→ manage_execution stop(job) succeeds
→ manage_execution wait_terminal(job) succeeds
→ terminal state reached
```

Must never return `RepositoryWorkBusy` for `stop` or `wait_terminal`.

### B. Job isolation

Two jobs on one workspace:

```text
stop(job A)
```

must stop A only; B remains running.

### C. Workspace isolation

An operation_ref from workspace B must not be controllable through workspace A.

### D. Safety preservation

A real conflicting repository mutation must remain protected by the existing concurrency policy while a durable job is running.

The fix must not globally disable repository mutation serialization.

---

# PART B — Turn document/artifact lifecycle

## 4. Confirmed production evidence — do not re-research prodpro

The issue was already demonstrated in repository history.

A prior Turn produced eight real Markdown documents:

```text
AS_BUILT_ARCHITECTURE.md
CODEBASE_COVERAGE_LEDGER.md
CRITICAL_EXECUTION_PATHS.md
PRODUCT_CAPABILITY_MAP.md
PROVIDER_INVENTORY.md
SOURCE_ONBOARDING_FINDINGS.md
SOURCE_ONBOARDING_REPORT.md
SYSTEM_INVENTORY.md
```

but the Turn recorded:

```text
artifact_count = 0
artifacts = []
```

A later explicit Owner prompt asked to register artifacts and update Handoff, but its Turn still recorded zero artifacts.

Do not open or mutate prodpro for this implementation. The evidence is sufficient.

---

## 5. Confirmed artifact root cause

Current `manage_artifacts` is machine-global.

In `runner/src/native.rs` it effectively calls:

```rust
crate::artifacts::manage(&runner.config_dir, &arguments)
```

with no:

```text
lease
work_session
turn_id
repository
conversation
```

attribution.

Therefore successful Artifact Inventory registration is not linked to the exact repository Turn.

At the same time:

- `RepositoryHistory::append_artifact(...)` already exists
- `artifact_page(...)` already exists
- Turn artifact counts/projection already exist
- `query_history view=artifacts` already exists
- Owner Console already has an `Artifacts · N` section

Do not create a second Turn-artifact database.

The missing bridge is registration → validated Turn history.

---

## 6. Two separate persistence concepts must remain separate

Do not conflate:

```text
Handoff.relevant_artifacts
```

with:

```text
RepositoryHistory Turn.artifacts
```

Semantics:

- **Turn Artifacts** = exhaustive persistent artifacts produced/registered by that Turn.
- **Handoff relevant_artifacts** = bounded subset relevant for continuation.

Handoff remains a current-state continuation document, not chronological history.

---

## 7. Automatic model workflow requirement

The Owner must never need to say "register the artifacts".

Update Developer model-facing instructions/contracts so that normal repository work requires:

> Whenever a Turn creates or materially updates a persistent user-facing document/evidence deliverable, register it as a Developer Artifact before Turn finalization.

Semantic document examples:

- report
- audit
- architecture/design document
- specification
- research/findings document
- evidence report
- decision record
- implementation plan
- release receipt
- persistent Markdown/text/HTML/PDF/Office deliverable

Do not auto-register every modified file.

Normally excluded unless explicitly a deliverable:

- source code
- temporary files
- build/compiler output
- cache
- dependency files
- ordinary logs
- lock files
- generated binaries
- every arbitrary README/source-adjacent edit

This is a required model workflow, not a filesystem watcher.

---

## 8. Repository documents are the primary persistent bytes

For repository work, persistent documents must live in the repository's canonical document/evidence paths whenever appropriate.

Preferred model:

```text
repository document file
→ machine Artifact Inventory metadata
→ exact Turn Artifact reference
→ Handoff reference when continuation-relevant
```

Do not duplicate document bytes into a new Developer artifact store.

Artifact Inventory indexes the local artifact; it does not become the portable source of truth.

Git remains the cross-machine persistence layer for repository documents.

---

## 9. Validated Turn attribution for register

Keep machine-global Artifact Inventory behavior backward-compatible.

For `manage_artifacts action=register`, add optional active repository Turn context using the smallest architecture-consistent contract, such as:

```text
lease
work_session
turn_id
```

When no Turn context is supplied:

```text
register
→ machine Artifact Inventory only
```

No repository history link is created.

When Turn context is supplied, validate before linking:

```text
lease is live
work session is valid if supplied
turn_id is the exact active Turn
turn belongs to the same repository/workspace
repository identity matches the lease
attribution is unambiguous
```

Never guess a Turn or repository.

If machine registration succeeds but Turn attribution is invalid/ambiguous, do not fabricate history linkage; return a precise result showing that inventory registration succeeded but Turn linkage did not.

Only explicit `register` is Turn-linkable.

Do not link these actions:

```text
list
search
remove
index-root
consolidate-export
rebase
rebase-relocate
```

Internal component-download Artifact Inventory entries must not become Turn document artifacts.

---

## 10. Registration success → Turn history

A successful validated registration must append exactly one Turn artifact reference using existing RepositoryHistory mechanisms.

History must reference the registered artifact, not duplicate bytes.

Useful metadata should include only what is needed, such as:

```text
inventory_artifact_id
repository_relative_path
sha256
mime/package type
source turn
commit SHA when published
```

Keep absolute machine-local paths in machine-local inventory/state, not portable Git metadata or remote URLs.

---

## 11. Same stable artifact across multiple Turns

Current history identity must support:

```text
Turn A registers report-X
Turn B later materially updates/registers report-X
```

Both Turns must show their own artifact reference.

Do not let one global history primary key prevent the same stable machine artifact from appearing in later Turns.

Use the smallest correct migration, for example:

```text
(turn_id, inventory_artifact_id)
```

uniqueness, or a Turn-scoped history reference ID plus a separate stable inventory artifact ID.

Required semantics:

```text
same artifact + same Turn retry
→ no duplicate

same artifact + later Turn
→ one new Turn reference
```

Ordinal allocation must be transaction-safe.

---

## 12. Artifact chronology

Successful logical registration must create:

```text
1 Turn artifact reference
1 bounded chronology/log row
```

Example semantic chronology:

```text
Artifact registered: SOURCE_ONBOARDING_REPORT.md
```

Reuse existing chronology/log persistence.

Do not create a parallel logging system.

Retry of the same logical registration in the same Turn must create:

```text
0 additional artifact references
0 additional chronology rows
```

---

# PART C — Local-first access and tunnel-only online serving

## 13. Hard architecture rule

Artifact bytes must remain local/repository-owned.

Cloudflare is transport only.

Allowed:

```text
Online Owner UI
→ existing authenticated Cloudflare edge/tunnel
→ Developer Runner
→ Runner reads registered local file
→ response streamed to Owner
```

Forbidden for this feature:

```text
Cloudflare R2 artifact storage
Cloudflare KV artifact content
Cloudflare D1 artifact blobs/content
Worker artifact blob persistence
artifact CDN upload
independent public artifact URLs
cloud replication of artifact bytes
```

If the Runner is offline, remote artifact content being unavailable is acceptable.

The file remains local.

---

## 14. Model access must be local-first

A model working on the Runner must not fetch its own repository artifact through:

`https://developer.7x0.ir`

The model should resolve:

```text
artifact reference
→ repository-relative/local registered path
→ local filesystem read
```

The tunnel route is not the model's normal read path.

---

## 15. Desktop access must be local-first

Desktop on the same machine must not round-trip through Cloudflare for a local artifact.

Use the existing local/loopback Runner transport.

Preferred unified design:

- same logical artifact-content route
- Desktop/WebView reaches it through the local origin/loopback
- Online Owner UI reaches the same route shape through the existing tunnel

Do not invent a proprietary Desktop-only artifact store.

---

## 16. Minimal safe artifact-content route

The current `/artifacts` route is inventory control and does not provide content opening.

Add the smallest authenticated read-only route needed for artifact content, conceptually:

```text
GET /r/<runner>/artifacts/content/<artifact-reference>
```

Exact route naming may follow current server conventions.

Required behavior:

```text
artifact reference
→ validate against Developer Artifact Inventory / Turn reference
→ resolve canonical registered local file
→ existence/staleness validation
→ stream local bytes
```

Never accept arbitrary filesystem paths from the request.

Forbidden:

```text
?path=D:\...
?file=../../...
raw absolute path URL
```

Reuse current Owner authentication/origin/routing policy.

Security requirements:

- known registered artifact only
- no path traversal
- no arbitrary machine-file read
- missing artifact → 404 or precise equivalent
- stale/missing local file → explicit non-success
- directory must not expose arbitrary tree traversal
- safe MIME handling
- inline response where appropriate
- download response for formats not safely renderable inline

---

## 17. Console open behavior

Current Console only shows label/URI text.

Each Turn artifact row must provide a clear `Open` action.

Display at minimum:

```text
label
repository-relative path or stable reference
state
Open
```

Optional secondary metadata:

- artifact ID
- commit SHA

Do not expose absolute Windows machine paths in the online UI unless explicitly in diagnostics.

Online UI's Open action must use the same-origin tunnel route.

Desktop's Open action must use the local/loopback path to the same Runner-backed content.

No cloud copy is created in either case.

---

# PART D — Turn-end document publication

## 18. Persistent repository documents must be committed/pushed before successful closure

When a Turn creates or materially updates persistent repository documents, the normal successful closure workflow must be:

```text
produce/update document
→ verify document
→ register artifact
→ link exact Turn history
→ update Handoff if continuation-relevant
→ stage only Turn-owned repository files
→ commit
→ push
→ verify remote contains commit
→ finalize/close Turn
```

The Owner must not need to separately ask:

- register the documents
- update Handoff
- commit
- push

Do not generalize this into blindly committing every dirty repository file.

Only Turn-owned/task-owned changes may be staged.

Unrelated dirty work must remain untouched.

Never use blind `git add -A`.

If document publication fails:

- do not delete local work
- do not falsely report portable completion
- record exact blocker in Handoff
- preserve local commit if one exists
- distinguish "local commit exists" from "remote publication verified"

Before successful close, verify:

```text
HEAD exists
expected Turn-owned files are committed
remote tracking branch contains HEAD
persistent documents exist in committed tree
```

Where appropriate, artifact metadata may record the committed revision.

---

## 19. Portability model

Cross-machine continuation should depend primarily on:

```text
Git repository
+ committed/pushed documents
+ repository-relative artifact paths
+ canonical Handoff
+ content/commit identity
```

The machine Artifact Inventory remains machine-local.

A second machine may reconstruct/register repository artifacts after clone/pull.

Do not turn Artifact Inventory into a global cloud database.

---

# PART E — Required artifact regressions

## 20. Backend

### A. Active Turn registration

```text
open repository Turn A
→ manage_artifacts register with validated Turn A context
```

Expected:

```text
machine inventory = registered
Turn A artifact_count = 1
query_history(view=artifacts) returns it
chronology contains exactly one registration row
```

### B. Retry

Repeat same registration in same Turn:

```text
artifact_count remains 1
chronology registration rows remain 1
```

### C. Machine-only compatibility

Register without Turn context:

```text
machine inventory updated
Turn history unchanged
```

### D. Invalid attribution

Invalid/stale/wrong Turn context must never be guessed or cross-linked.

### E. Cross-repository isolation

Repo A artifact must not appear in Repo B history.

### F. Same artifact across two Turns

Each Turn gets its own reference without same-Turn duplicates.

### G. Handoff semantics

History registration must not turn Handoff into chronological storage.

---

## 21. Model-instruction contract test

Generated/model-facing instructions must explicitly require:

```text
persistent document produced or materially updated
→ register before finalization
```

without an Owner reminder.

Also require safe publication of those repository documents before successful Turn closure.

---

## 22. Content-serving tests

Required:

```text
known registered file → 200 / exact bytes
unknown artifact ref → 404
stale/missing file → explicit non-success
raw path request → unsupported
path traversal → rejected
cross-origin/unauthorized request → rejected by existing policy
```

Add an architectural regression/assertion that this feature adds no artifact-content persistence to R2/KV/D1/Worker storage.

---

## 23. UI tests

Fixture with two Turn artifacts:

```text
Artifacts · 2
```

must display both labels and an `Open` action for each.

Verify:

- local/Desktop route opens exact registered local content
- online-style routed endpoint serves the same local bytes
- Turn without artifacts still shows `No artifacts produced in this turn.`

---

## 24. Git publication test

Use a disposable Git fixture:

```text
Turn creates document A
Turn updates document B
unrelated dirty file C already exists
```

Closure/publication logic must stage/commit A+B only.

C must remain untouched/uncommitted.

Verify remote fixture contains the published commit.

---

# PART F — Developer 2.4.10 release

## 25. Version authority

This unified work ships as **Developer 2.4.10**.

`release.toml` remains the version authority.

Current installed baseline before this release was:

- product release: `2.4.9`
- AppX package: `Developer.D8`
- installed package version: `9.0.13.26`

The new package version must be monotonically greater than `9.0.13.26`.

If current approved 2.4.10 work already reserved a package version/revision, preserve that value.

Do not invent or hardcode an arbitrary package revision.

---

## 26. Use the proven 2.4.9 zero-access-loss rollout

Do not experiment with a new rollout order.

The proven sequence was:

1. Build/verify a side-by-side candidate.
2. Activate/commit the new generation first.
3. Preserve live lease/task affinities.
4. Do not kill the generation host.
5. Do not stop the tunnel.
6. Verify public control/API and Online UI on the new generation.
7. Only then converge Desktop/AppX separately.
8. Stop only the old Desktop process if needed.
9. Register exact new sparse identity.
10. Verify AppX state.
11. Launch the new Desktop.
12. Verify final live state.

Do not restart the Runner simply to deploy this release while live unrelated work exists.

---

## 27. Candidate build and verification

Before live activation:

- run focused Rust regressions for both fixes
- run relevant Runner test suites
- run UI tests
- run contract/generated-schema tests
- run packaging/release preparation checks
- run `git diff --check`
- verify version metadata
- verify candidate signatures/package readiness
- verify no unexpected Cloudflare artifact-storage integration was added

Do not rebuild/download unrelated components if the existing core-update path is sufficient.

Create a side-by-side immutable 2.4.10 candidate; do not overwrite the active release in place.

---

## 28. Zero-downtime generation activation

Before activation capture baseline:

- current generation
- active release
- live lease affinities
- live task affinities
- Runner/control readiness
- public endpoint health
- tunnel health
- current Online UI
- current AppX
- current Desktop executable

If live affinities exist:

- do not force-release them
- do not kill the generation host
- do not restart the Runner
- do not stop cloudflared/tunnel

Use canonical generation prepare/commit/activation mechanisms, including the existing official activation helper where appropriate.

After activation verify:

```text
active generation = 2.4.10 candidate
Runner/control healthy
public endpoint healthy
tunnel still healthy
live affinities preserved
```

---

## 29. Verify Online UI before Desktop cutover

With the new generation active and tunnel preserved, verify:

`https://developer.7x0.ir`

Acceptance:

- page loads
- core Owner API routes work
- runner/project/history surfaces work
- public contract reports 2.4.10
- no critical Console/network failures
- Turn Artifact UI renders
- artifact Open route reaches the local Runner through the tunnel
- no artifact is stored in Cloudflare

Do this before touching Desktop/AppX.

---

## 30. Desktop/AppX convergence must be separate steps

Do not combine:

- old Desktop stop
- sparse identity registration
- remote reconciliation
- candidate launch

into one large command.

2.4.9 already demonstrated why late-stage failure makes combined commands ambiguous.

Run each stage and verify actual state before continuing.

### Step 1

If needed, stop only the old `Developer.exe`.

Do not stop:

- generation host
- Runner generation
- tunnel/cloudflared

### Step 2

Register/finalize the new sparse identity through the canonical helper.

Verify:

```powershell
Get-AppxPackage -Name Developer.D8
```

Acceptance:

- `Status = Ok`
- package version is the new monotonic version

### Step 3

Launch the new Desktop candidate.

Verify:

- process path points to the 2.4.10 candidate
- nonzero `MainWindowHandle`
- application reports/uses 2.4.10

If any late stage fails, inspect actual state first and continue only the incomplete step. Do not blindly replay successful activation/registration.

---

# PART G — Live acceptance after 2.4.10 is active

## 31. Durable job live acceptance

Use a disposable test repository/workspace.

```text
Lease A:
  manage_execution run long-running disposable job
  record operation_ref
  close/release

Lease B:
  reopen same workspace
  status(operation_ref)
  stop(operation_ref)
  wait_terminal(operation_ref)
```

Must succeed without `RepositoryWorkBusy`.

Also live-test job isolation and preserve mutation safety.

Do not use unrelated production jobs as test fixtures.

---

## 32. Artifact live acceptance

Use a disposable repository/workspace.

Create at least two persistent documents in one Turn.

Verify all of the following from the installed/live 2.4.10 system:

```text
documents exist locally in repository
automatic Artifact registration occurs
exact Turn artifact_count is correct
query_history(view=artifacts) returns them
chronology contains one event per logical registration
Handoff contains only continuation-relevant subset
same-Turn retry does not duplicate
model can read artifact locally without public URL
Desktop opens local artifact through local Runner transport
Online Owner UI opens same local bytes through tunnel
no Cloudflare persistence exists
Turn-owned documents are committed/pushed
remote contains commit
unrelated dirty file remains untouched
```

Also verify the same stable artifact can appear correctly in a later Turn after a material update.

---

# PART H — Git/release completion

## 33. Commit discipline

Do not use blind staging.

Commit only approved 2.4.10 source/release changes and Turn-owned documents.

Preserve unrelated dirty work.

Push the final approved 2.4.10 commit(s) using the normal safe publication path.

No force push.

Verify remote contains the final release commit.

---

# PART I — Mandatory final Handoff update and audit

## 34. Handoff must be complete before final response

Before finalizing this implementation Turn, update the canonical Handoff so a different model/machine can continue without rediscovery.

The final Handoff must explicitly contain:

### Goal/current state

- Developer 2.4.10 release status
- whether both fixes are source-complete
- whether live rollout is complete
- active generation/release

### Completed

- durable-job lifecycle fix
- artifact Turn-attribution fix
- automatic document-registration workflow
- local-first model/Desktop artifact access
- tunnel-only online artifact serving
- explicit confirmation that no Cloudflare artifact persistence was added
- Turn document commit/push behavior
- UI Open behavior
- version/package/activation/install work actually completed

### Verification

Include exact evidence for:

- focused durable-job regressions
- artifact/history/idempotency regressions
- content-serving security tests
- UI tests
- Git publication tests
- `git diff --check`
- relevant broader Runner/UI/release tests
- active generation
- product version
- AppX package version/status
- Desktop executable/process/window
- public UI/API
- tunnel health
- live durable-job acceptance
- live artifact acceptance
- final commit SHA
- remote publication verification

### Changed areas

List exact source files/migrations/UI/release files changed.

### Relevant artifacts

Include:

- this unified root implementation prompt
- any build/verification receipts
- any release receipts
- any durable acceptance evidence
- any artifact lifecycle acceptance evidence

### Blockers

Only real remaining blockers. Do not retain stale blockers from older unrelated work.

### Next actions

Only genuine remaining work after 2.4.10.

Do not copy raw chronology into Handoff.

---

## 35. Final Handoff self-check

Before closing, explicitly compare the implemented result against every numbered requirement in this file and verify the Handoff contains the final state for every material requirement.

If any requirement is not satisfied:

- do not silently omit it
- record it as incomplete/blocker
- do not claim full completion

The next reviewer will audit Handoff against this file.

---

# PART J — Final acceptance

2.4.10 is complete only when all are true:

```text
durable cross-session stop works
wait_terminal works across session transition
repository mutation safety remains intact

persistent documents auto-register without Owner reminder
exact Turn history lists them
artifact counts are correct
same-Turn retry is idempotent
same artifact can appear in later Turns
Handoff semantics remain bounded/current-state

model reads local artifact locally
Desktop opens local artifact locally
Online UI streams the same local file only through existing tunnel
Cloudflare stores no artifact bytes

Turn-owned persistent documents are safely committed/pushed
remote publication is verified
unrelated dirty work remains untouched

product version = 2.4.10
new package version > 9.0.13.26
new generation active
public UI/API healthy
tunnel uninterrupted
Developer.D8 Status = Ok
Desktop running from new candidate with visible window
live acceptance for both fixes passes

final source/release commit pushed
canonical Handoff fully updated and audited against this prompt
```

Do not declare success based only on source tests or build success.

Success means source + tests + installed/live 2.4.10 + zero-access-loss rollout + live acceptance + remote publication + complete Handoff.

---

# Absolute non-goals for this release

Do not implement:

- Browser page ownership/workspace persistence
- general lease redesign
- general repository concurrency redesign
- Cloudflare artifact storage
- R2/KV/D1 artifact content
- broad Artifact Inventory redesign
- historical prodpro backfill
- dependency/component upgrade work
- unrelated roadmap items
- unrelated code cleanup

Implement exactly the two fixes above, integrate them into 2.4.10, verify them, ship them with the proven zero-downtime path, and leave complete Handoff evidence.
