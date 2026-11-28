# HANDOFF CURRENT — Developer Linux / GitHub Hosted Delivery

## Start here

This is the single root continuation handoff for the current Developer work.

Canonical task authority:
- Shrimp task: `7352cae4-7525-4dc1-ae88-e4d692c61531`
- Task name: `Finalize Linux Browser and Developer hosted delivery architecture`
- Status: `in_progress`

At the start of the next chat:
1. Open project `developer`.
2. Read this file completely.
3. Read the full Shrimp task above.
4. Inspect current git status/upstream and preserve the dirty worktree exactly.
5. Do not create another plan or another handoff.
6. Do not run local/server executable verification, build, package, or release work.

## Owner intent — non-negotiable

The desired Developer workflow is professional but deliberately simple.

There is no human code review, PR approval, or manual release approval stage.

For every current and future repository, regardless of language/framework/stack:

- source editing happens on the Developer host;
- every source-changing Turn publishes to one canonical development branch;
- publication is commit + push only and is separate from CI;
- every executable repository verification/build/package/release operation uses GitHub Actions when a hosted path exists;
- use minimum sufficient evidence: every gate must prove a distinct necessary property, and already-valid evidence is reused instead of rerun;
- every hosted executable gate has a finite repository-appropriate budget, but the timeout is only a hard backstop: if a gate materially exceeds its normal/comparable duration or remains on the same step across one meaningful observation with no progress evidence, diagnose immediately instead of repeatedly polling; inspect the active step/log/process/cache/comparable run, and never raise a timeout merely to make unexplained slowness pass;
- local/server work is limited to editing, inspection/navigation, Git/source-state operations, and non-compiling sanitation;
- target runtime activation is the one explicit non-CI runtime primitive: the canonical updater consumes the already-built artifact, verifies it at the target trust boundary, activates/health-checks it, and rolls back if needed; it never compiles/tests/builds/packages source;
- do not describe the rule using technology-specific test/build examples;
- do not classify work as “heavy” vs “light”; the operation class decides where it runs;
- GitHub MCP must be fully available to the model;
- main is release-only;
- release reuses the exact verified artifact and never rebuilds it on the server.

No parallel CI/CD path, no fallback build path, no server build, no human review branch flow.

## Current repository state

Repository:
`/var/lib/developer/repositories/remote-repository-runtime-developer`

GitHub:
`Celloshaa/remote-repository-runtime-developer`

Current development branch:
`codex/linux-server`

Tracking branch:
`origin/codex/linux-server`

Current base HEAD before the accumulated source batch:
`9d2051213d61c519e5f78f1902ebc20c7b8e3b6f`

The worktree is intentionally dirty and must be preserved.

Before this handoff rewrite there were 15 intended modified files:
- `CONTRACT.json`
- `desktop/packaging/linux/build-components.py`
- `desktop/packaging/linux/install.sh`
- `edge/src/preview.ts`
- `release.toml`
- `runner/src/linux_browser.rs`
- `runner/src/linux_components.rs`
- `runner/src/preview-browser.html`
- `runner/src/preview.rs`
- `runner/src/runtime.rs`
- `runner/src/server.rs`
- `ui/src/app/store.ts`
- `ui/src/features/activity/ConsolePanel.tsx`
- `ui/src/features/activity/PreviewPanel.tsx`
- `ui/src/features/activity/observability.css`

This handoff file is now also intentionally modified.

Current live Linux runtime was not replaced during these source batches. It remains the previously verified `9d205...` release. Preserve the working connector/runtime until an exact new candidate is built, installed side-by-side, health-checked, and model access is proven.

Windows is frozen and must remain untouched unless the owner explicitly reopens Windows work.

## Source batches already implemented locally

### A. Linux Browser/resource batch

Implemented in source, not yet executable-verified:
- one Runner-owned persistent Chrome/profile;
- no second browser/profile/control stack;
- Google-safe displayless launch using Ozone headless platform rather than Chrome `--headless=new`;
- explicit private nonzero loopback CDP port;
- model viewport path targeting 390x844 CSS px, DPR=1, mobile=false;
- owner Browser preview uses the same exact page/target/profile;
- touch/phone keyboard/IME/paste/wheel interaction improved;
- screencast remains owner-demand-driven and resource bounded;
- Chrome Memory Saver is configured through Linux policy;
- no Xvfb/VNC/Kasm/Selkies/Playwright Browser/browserless service.

Historical A/B evidence is already proven and should not be rerun unless invalidated. Browser C/live acceptance remains deferred.

### B. Unified Preview lifecycle batch

Implemented in source, not yet executable-verified:
- one existing preview registry;
- stable logical preview identity;
- explicit public sharing state `open|closed`;
- repeated discovery reuses the same preview ID/link;
- owner UI can Close preview / Reopen preview;
- closing public preview does not kill the underlying app/tab;
- reopen only works while the exact underlying target is still alive;
- dead targets reconcile away;
- model `get_preview` receives stable id/state/job/target identity;
- no DB/scheduler/second lifecycle/target respawn.

### C. Turn Console lifecycle/UI batch

Implemented in source, not yet executable-verified:
- current active Turn observer remains active even when the card is collapsed;
- one immediate authoritative refresh occurs when observation connects;
- subsequent updates remain event-driven, not timer polling;
- terminal Turn auto-collapses and must stop rendering CURRENT/LIVE;
- manual Close performs one authoritative refresh before interrupting;
- an already-terminal Turn is not overwritten with interrupted;
- close conflicts/errors are visible in Console;
- mobile Turn header/status/action layout was corrected.

### D. Official GitHub MCP integration

Implemented in source, not yet built/deployed:
- official `github/github-mcp-server`;
- pinned version `v2.3.0`;
- upstream commit `c6b62954c062b3ad779f4e208716e09cb4a723e0`;
- Linux x86_64 release SHA256:
  `c420926e6a59bf29b18eb80c36f0f48fafb733c3c008bb1d487c294f4d3c6fd7`;
- packaged through Developer’s existing immutable `linux-components` path;
- release-owned, host-scoped, stdio provider;
- provider args: `stdio --toolsets=all`;
- token injected from Developer vault credential `github.owner`;
- no plaintext token in runtime config;
- no Docker/Go/gh/external ChatGPT connector dependency on the target host.

Do not install/activate a second ad-hoc copy. Permanent activation must come from the verified Developer artifact.

## Canonical branch model

Exactly two persistent branch roles.

### Development branch

Every source-changing Turn publishes here.

Current repo:
`codex/linux-server`

This is the daily agent-development line.

There are no mandatory per-task branches and no human PR/review step.

For future repos, the canonical development branch is a repository property chosen once during onboarding/configuration. It must not be guessed or reselected every Turn.

### main

`main` is release-only.

Development verification/build does NOT require moving source to main.

main advances only during release, to the exact accepted development candidate.

Meaning:
- development SHA = latest published source;
- verified SHA = exact candidate with hosted verification evidence;
- artifact SHA/ID/digest = exact canonical build output;
- main/released SHA = exact candidate accepted for release;
- deployed SHA = exact artifact active on target.

These identities must never be conflated.

## Per-Turn source publication contract

Normal future state must be:

`edit -> sanitation -> model-authored commit -> backend metadata -> push development -> remote proof -> Turn terminal`

Requirements:
1. If a Turn changed source, the model writes the human commit subject/body.
2. Backend appends machine-readable trailers, at minimum:
   - `Developer-Turn-ID`
   - `Developer-Conversation-ID`
   - `Developer-Publication: source`
   - future backend metadata as needed.
3. Backend uses Developer’s credential-aware Git path.
4. Push target is the configured canonical development branch only.
5. Remote ancestry/publication is verified before normal terminal finalization succeeds.
6. Publication must not automatically start executable CI.
7. Routine Turn publication and hosted verification are separate concepts.
8. A new normal Turn should start from a published clean baseline so file ownership is unambiguous.
9. If ownership is ambiguous, block instead of guessing.

Manual owner Close must not invent commit prose or silently discard unpublished Turn-owned source. If unpublished source exists, publication/resolution must happen before terminal close.

### Current dirty batch is a migration exception

The current accumulated source batch predates this invariant and spans multiple source-producing Turns.

Relevant contributing Turn IDs include:
- `62f9ed7a-d7c1-4dfc-82d6-e18592db615b` — Linux Browser/resource source
- `f5d003af-9b23-4a8c-adb5-ed300e790f1a` — Preview lifecycle
- `86b8a50a-f842-44d1-82f1-b427ed716aca` — Turn Console lifecycle/UI
- `57d54871-1ee9-4f7a-9d19-9ebc8f7b788e` — GitHub MCP integration/research
- `856e2e8b-41f1-42d8-826e-bc4a1691580f` — full GitHub MCP toolset/branch model
- `9abb74f7-b377-4131-9d0f-071610d25c15` — canonical plan/root handoff update

Conversation ID:
`843de1ae-4da3-49f4-b54f-d7a71faecdc5`

Do not fabricate individual historical commits for those Turns. After publication infrastructure is ready, publish the accumulated batch once with truthful model-authored bootstrap commit prose and backend metadata recording the contributing Turn IDs/Conversation ID.

## Global hosted-execution invariant

This rule is Developer-wide and stack-agnostic.

For every repository with a valid GitHub Actions path:

> every executable repository verification, build, packaging, or release operation runs in GitHub Actions.

Do not define the rule with language/framework/tool examples.
Do not decide based on “heavy” or “light”.

Local/server is limited to:
- source editing;
- inspection/navigation;
- diff/repository review;
- non-compiling/non-executable sanitation required to prepare a candidate.

If an operation would perform executable repository verification, invoke a compiler/toolchain, produce a build/package/artifact, or perform repository release, use the hosted workflow instead. Target activation is not a second delivery pipeline: exactly one canonical updater may consume the already-built artifact on the target, verify bytes/provenance once at that consumption boundary, activate, health-check, and roll back.

Every check must have a distinct necessary purpose. Do not rerun a green exact-SHA suite at build, do not redownload/rehash the same artifact at release, and do not repeat live acceptance that hosted/static evidence already proves.

This rule must be encoded in the Developer delivery Skill/contract, not merely remembered conversationally.

## Canonical GitHub Actions interface

Every repo should expose one stable Developer-facing workflow interface:

`.github/workflows/developer-delivery.yml`

It must be present on default branch `main` so `workflow_dispatch` is available.

Model-facing inputs:
- `mode`: `verify | build | release`
- `source_sha`: required exact published development commit

The workflow may be dispatched for the canonical development ref, but `source_sha` is the candidate identity and must be checked out/validated exactly.

Routine development push must not automatically execute repository verification/build/release.

Existing push-triggered executable workflows must be removed, converted, or made internal so publication stays cheap.

Supporting repo-specific internals may differ by stack, but the Developer-facing interface and semantics remain the same.

## Hosted modes

### verify

Purpose:
- run the repository-owned executable verification for exactly `source_sha`;
- produce authoritative run/job/log evidence;
- never require main promotion.

The model uses full GitHub MCP to dispatch/observe, read logs, classify failures, and rerun only invalidated hosted gates.

### build

Purpose:
- operate on the exact candidate SHA;
- require and consume valid exact-SHA verification evidence without rerunning the verification suite;
- produce the canonical artifact once per true build target;
- upload it as the GitHub Actions artifact;
- record exact source SHA, run ID, artifact ID and digest;
- reuse valid exact-SHA evidence/artifacts rather than repeating unchanged work unnecessarily.

No server/local build.

### release

Purpose:
- accept only the exact candidate/artifact identity from a successful canonical build;
- never rebuild or reverify unchanged artifact bytes at the release boundary;
- advance main to that exact accepted candidate only when safe;
- publish release metadata only; the same GitHub Actions artifact is consumed by the target updater;
- keep released/deployed identity explicit.

No unrelated merge commit, no rebuild-on-main, no separate release artifact store solely for deployment.

## Full GitHub MCP role

The model must have the complete official GitHub MCP surface through Developer.

No custom wrapper is wanted.

Use the MCP directly for:
- repositories/branches;
- workflows;
- runs/jobs;
- logs;
- artifacts;
- rerun/cancel;
- GitHub operations needed by the canonical workflow.

However, “full capability” does not change the canonical process:
- source publication target is the configured development branch;
- hosted executable work uses the canonical delivery workflow;
- main is release-only.

The workflow/branch contract provides discipline; the MCP remains fully capable.

## Canonical artifact and deployment

One canonical GitHub Actions artifact per true build target.

Required identity:
- source SHA;
- workflow run;
- artifact ID;
- artifact digest.

Do not duplicate the same candidate into a parallel GitHub Release asset store merely for deployment.

Production/server never compiles/builds/packages repository source.

For Developer Linux, the target host only consumes the exact already-built artifact.

Existing install layout:
- `/opt/developer/releases/<source_sha>`
- `/opt/developer/current`

The installer already validates/stages initial exact releases but does not implement a real active-release update path.

Implement exactly one canonical release-update primitive:
1. receive exact artifact identity/download authority + source SHA + digest;
2. download exact artifact;
3. verify GitHub artifact digest;
4. verify internal `release.json`, source SHA and file checksums;
5. stage side-by-side under `/opt/developer/releases/<sha>`;
6. keep the current working release/connector alive until candidate readiness is proven;
7. activate safely/atomically;
8. health-check the candidate and model access;
9. retain previous release for rollback;
10. never build on the server.

Do not add a self-hosted Actions runner, SSH-from-Actions deployment path, second updater, or duplicate artifact path.

## Bootstrap caveat

The currently installed `9d205...` runtime does not yet contain the bundled GitHub MCP.

Do not solve this by borrowing the ChatGPT GitHub connector or permanently installing a second ad-hoc MCP.

If an initial hosted bootstrap is required before the new MCP can be used, use the least-invasive existing repository-owned hosted path exactly once and explicitly mark it as migration-only. After the verified candidate containing the permanent GitHub MCP is active, the steady state must be the canonical full-MCP + explicit-dispatch workflow above.

Do not let a temporary bootstrap path survive as a second permanent architecture.

## Implementation order for the next chat

### 1. Onboard and preserve
- read this file and full Shrimp task;
- inspect exact git status/upstream;
- preserve every dirty change;
- check GitNexus readiness; if unavailable, record and use source/dependency fallback;
- no local executable verification/build.

### 2. Finish source-publication infrastructure
- update Turn finalize schema/runtime;
- require model-authored commit prose for source-changing Turns;
- append backend Turn/Conversation metadata;
- publish only to configured development branch;
- verify remote publication before terminal finalization;
- make manual Close safe around unpublished source;
- update Developer delivery Skill wording to the stack-agnostic hosted rule.

Likely authorities:
- `CONTRACT.json`
- `runner/src/native.rs`
- `runner/src/repository_history.rs`
- `runner/src/projects.rs`
- `skills/efficient-continuous-delivery/SKILL.md`

### 3. Implement one hosted delivery workflow
- create/normalize `.github/workflows/developer-delivery.yml`;
- support `verify|build|release` + exact `source_sha`;
- eliminate routine push-triggered executable verification/build/release;
- preserve repo-specific workflow internals only as internal/reusable implementation details;
- keep full GitHub MCP as direct model interface.

### 4. Implement one Linux release-update path
- reuse existing side-by-side release layout;
- exact artifact/source/digest verification;
- safe activation/health/rollback;
- no server build;
- no alternate deploy mechanism.

### 5. Publish the accumulated batch
Only after source-publication infrastructure is ready:
- create one truthful bootstrap commit;
- append all relevant Turn/Conversation metadata;
- push to `codex/linux-server`;
- routine publication itself must not automatically execute hosted verification.

### 6. Hosted verification
Using the canonical GitHub Actions path and exact published SHA:
- dispatch `verify`;
- inspect run/job/log evidence through full GitHub MCP;
- if failure occurs, patch only the demonstrated cause;
- finalize/publish the fix Turn;
- rerun only invalidated hosted evidence.

### 7. Hosted build
After exact candidate is accepted:
- dispatch `build`;
- consume prior exact-SHA verification evidence; do not rerun `verify`;
- produce one canonical artifact;
- record run/artifact/digest/source identities;
- no local/server build.

### 8. Release
- dispatch `release` for the exact accepted SHA/artifact identity;
- promote main to that exact candidate without rebuild or duplicate artifact byte verification;
- activate the same Actions artifact through the single canonical target updater, which performs the byte/provenance verification at consumption;
- preserve old runtime until candidate health/model access are proven.

### 9. Final live acceptance
For the deployed exact artifact, run only live behavior checks that hosted/static evidence cannot prove:
- full bundled GitHub MCP works on a fresh-host assumption;
- Browser C acceptance passes;
- Preview stable identity/open-close-reopen semantics pass;
- Turn terminal/close/mobile UI behavior passes;
- resource constraints remain acceptable;
- Windows remains untouched.

### 10. Close
Record in Shrimp and this handoff:
- development published SHA;
- hosted verification run(s);
- artifact ID/digest/source SHA;
- main/released SHA;
- deployed SHA;
- live acceptance evidence.

Only then mark the canonical task complete.

## What NOT to do

- Do not create another plan.
- Do not create another root handoff.
- Do not reset/clean/rebase the current dirty worktree.
- Do not push the accumulated batch before publication semantics are intentionally handled.
- Do not use stack-specific examples to define the global hosted rule.
- Do not decide local-vs-hosted based on “heavy/light”.
- Do not run executable verification/build/package/release locally when hosted Actions exists.
- Do not require source to be on main before development verification.
- Do not auto-run CI merely because a Turn pushed source.
- Do not add human PR/review/approval gates.
- Do not create per-task branch sprawl.
- Do not build on production server.
- Do not rebuild a verified artifact for release.
- Do not add a custom GitHub wrapper; use the official bundled full MCP.
- Do not use ChatGPT’s GitHub connector as part of the product architecture.
- Do not add a second deployment updater/artifact store.
- Do not touch Windows.

## Immediate next action

Implement the remaining infrastructure in this order:

`Turn source publication -> canonical developer-delivery workflow -> Linux release-update -> bootstrap publish -> hosted verify -> hosted build -> release/deploy -> live acceptance`

Keep Shrimp task `7352cae4-7525-4dc1-ae88-e4d692c61531` authoritative throughout.
