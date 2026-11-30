# Developer Browser Repair — Codex Handoff

## Objective

Finish the Developer Browser repair quickly and keep the implementation simple.

The final runtime should behave like an ordinary desktop Google Chrome on this Linux server:

- real installed Google Chrome;
- normal headful Chrome on lightweight Xvfb;
- one persistent Chrome profile and existing Google session;
- one Chrome runtime/profile;
- one loopback-only CDP endpoint;
- normal tabs, popups, OAuth windows, redirects and callbacks;
- coherent desktop geometry;
- stable locale/timezone;
- real Linux UA/platform;
- no stealth, anti-detect or fingerprint spoofing.

The user has independent root SSH access to the server.

**Do not spend engineering effort preserving the live Developer connection while working.**
If diagnosis or testing is simpler with Developer Browser/Runner/services stopped or restarted, do that. SSH is the recovery path.

The priority is: fix the Browser correctly, in the shortest reasonable path.

## Repository

Repository:
`/var/lib/developer/repositories/remote-repository-runtime-developer`

Branch:
`codex/linux-server`

Read the current repository HEAD with `git rev-parse HEAD`; documentation-only handoff commits may advance it. The current Browser source baseline is:
`7b045bd87696aaebc9505613f294717b39458f61`

Production remains Developer `2.4.19` until the repaired candidate completes the canonical delivery flow.

When the Browser fix is stable, Codex should finish the release lifecycle itself through the canonical GitHub Actions/updater path: finalize version metadata, one exact-SHA full verify, one canonical build, deploy/promote that same artifact, one live acceptance, then release the accepted artifact.

## Current blocker

Latest targeted Browser verification:

- run: `46366063020`
- job: `141671940844`
- source SHA: `7b045bd87696aaebc9505613f294717b39458f61`
- scope: `runner/linux_browser`
- result: 13 focused tests passed, 1 integration test failed.

Failing test:

`linux_browser::tests::managed_browser_reuses_one_process_and_retains_profile_after_restart`

Current failure:

`BROWSER_PREFLIGHT_FAILED: effective layout viewport is 1365x854, expected 1365x768`

The current lifecycle already reaches Browser -> Tab -> Page attachment, page configuration, window bounds, activation/bring-to-front, metrics, locale/timezone and preflight.

Already-configured pages report a normal environment:
- screen 1440x900;
- inner 1365x768;
- DPR 1;
- real Linux UA/platform;
- webdriver reported, not modified.

The remaining issue is a newly created child Page under a paused Tab whose native renderer layout still reports 1365x854 at the strict pre-resume check.

## Work already done

Do not restart these investigations unless current evidence proves they are wrong.

The branch already contains:
- headful Chrome + Xvfb;
- persistent profile preservation;
- loopback CDP;
- browser-level target supervision;
- locale/timezone handling;
- root-frame tracking;
- popup/navigation response handling;
- fixes for held-Fetch deadlocks caused by `Page.getFrameTree`;
- fixes for held-Fetch deadlocks caused by `Page.getLayoutMetrics`;
- Browser -> Tab -> Page supervision;
- parent Tab owning top-level startup resume;
- Page `configure()` no longer owning top-level `Runtime.runIfWaitingForDebugger`.

Recent Browser commits:
- `7b045bd` Let Browser tab own startup resume
- `a0b2cea` Pause Browser tabs before page startup
- `e30eb6b` Configure Browser page before recursive attach
- `2f14363` Calibrate Browser bounds before activation
- `2670175` Calibrate Browser native viewport before resume
- `d0e8d21` Apply Browser popup bounds atomically
- `35c798a` Learn Browser root frame from first document
- `9451c37` Avoid Browser layout query during held navigation

Do not mechanically revert them. Simplify current code if a cleaner single solution exists.

## What “normal Browser” means

Do not overfit the implementation to one exact synthetic geometry number.

The goal is an ordinary usable Chrome desktop environment.

Natural Chrome/X11 differences between:
- outer window size;
- browser chrome/toolbars;
- content viewport;
- popup decorations;

are acceptable if they are coherent and usable.

Do not treat a healthy ordinary Chrome window as broken merely because `outerHeight` and `innerHeight` differ.

What is not acceptable:
- 1x1;
- 168x1;
- zero-sized windows;
- unusable popup geometry;
- popups escaping the normal desktop environment;
- initial documents starting in malformed geometry.

If the existing strict `1365x768` native pre-resume assertion is stricter than what ordinary headful Chrome naturally guarantees, simplify the invariant to validate **sane/coherent desktop geometry**, while keeping the canonical content viewport where it is actually controlled by CDP.

Do not “fix” this with JS spoofing.

## One implementation path only

Keep one runtime:

`Xvfb -> headful Chrome -> persistent profile -> browser-level CDP -> normal tabs/popups`

Do not add:
- second browser runtimes;
- popup-specific alternate architectures;
- separate OAuth browsers;
- JS patches to window/screen values;
- UA/platform spoofing;
- Canvas/WebGL noise;
- random dimensions;
- stealth plugins;
- sleep/retry loops hiding lifecycle defects.

## Fast execution rules for Codex

Do not write another large plan.

Start from the current source and latest failure.

Use two phases.

### Phase 1 — fast iteration
1. Read this handoff.
2. Inspect only the current source/state and the latest failing Browser evidence.
3. Decide whether the remaining failure is a real Browser defect or an over-strict assumption compared with ordinary headful Chrome.
4. Make one bounded fix.
5. Run cheap local sanitation such as `git diff --check` only.
6. Publish the source change.
7. Run **one targeted `runner/linux_browser` verification** through `.github/workflows/developer-delivery.yml` with `mode=verify`, exact `source_sha`, `verify_scope=runner`, and the narrowest useful `runner_test_filter`.
8. If it fails, inspect only that failed job/log, patch only the demonstrated cause, and rerun only the invalidated targeted scope.
9. Reuse already-green evidence until a relevant source change invalidates it.

### Phase 2 — one final delivery pass
Once the Browser implementation and targeted evidence are stable:
1. Finalize release/version metadata before freezing the candidate.
2. Publish the exact final SHA.
3. Run exactly one `mode=verify`, `verify_scope=full` for that SHA.
4. If full verify is green, run exactly one `mode=build` on the same SHA. Do not rebuild.
5. Record the successful full-verify run, build run, artifact id and artifact digest.
6. Deploy/stage/promote that exact artifact through the canonical updater; do not compile or package on the server.
7. Run one concise live acceptance on the deployed artifact.
8. When accepted, run `mode=release` with that exact `accepted_artifact_id`, `accepted_artifact_digest`, and `accepted_build_run_id` so release/main/tag metadata points to the already accepted bytes.

Do not spend time on broad documentation, unrelated refactors, repeated source rereads, repeated full verification, repeated builds, or broad test matrices. Use GitNexus only when the change is genuinely graph-sensitive.

## SSH/runtime freedom

Because the user has root SSH access, Codex may directly inspect and restart runtime components when useful.

It is acceptable to:
- stop/restart Developer Browser;
- stop/restart Chrome/Xvfb;
- stop/restart Developer Runner/services;
- inspect systemd/processes/CDP directly;
- temporarily lose the Developer MCP connection.

Preserve:
- repository data;
- credentials;
- persistent Chrome profile.

Do not design around keeping the current Developer connection alive.

## GitHub access and verification discipline

Use the configured GitHub MCP for Actions, runs, jobs, logs, artifacts and releases. Its wrapper is:
`/var/lib/developer/instance/codex-mcp-adapter/github-mcp-wrapper.sh`

The credential source is:
`/var/lib/developer/instance/credentials/github.owner`

Never print, paste, duplicate or log the token. The wrapper already exports it for the GitHub MCP. Use direct `gh` only as a fallback when MCP is unavailable, loading the credential into process-local `GH_TOKEN` without echoing it.

During implementation, use cheap source inspection and `git diff --check`, then only the narrow hosted `runner/linux_browser` test after a meaningful source change. Failure-localize from that job only. Do not run full verify or build during ordinary fix iterations.

After targeted Browser verification is stable, the final delivery pass is mandatory and runs once on the frozen versioned SHA:
- one `verify_scope=full`;
- one canonical `mode=build`;
- deploy/promote the same artifact with the canonical updater;
- one concise live acceptance;
- one `mode=release` consuming the accepted artifact/build identity.

Live acceptance should cover only:
1. initial normal page;
2. normal new tab;
3. `window.open()` popup;
4. popup -> redirect -> callback / local mock OAuth;
5. normal usable geometry from the first real document;
6. stable locale/timezone/UA;
7. persistent profile survives restart;
8. one Chrome runtime/profile/CDP endpoint.

Do not turn acceptance into a large matrix.

## Secondary task — make Developer's generic delivery flow unmistakable to every model

After the Browser fix/release is stable, audit and improve Developer's **generic model-facing delivery guidance** so the same workflow is automatically understood for every repository and every technology stack, not only this Developer repository.

The architecture already exists and should be preserved:
- `skills/efficient-continuous-delivery/SKILL.md` is a system Skill;
- `runner/src/skills.rs` keeps it mandatory/always enabled;
- `runner/src/engineering.rs::bootstrap_instructions` injects it into repository/workspace instructions;
- `runner/src/native.rs` includes that bootstrap in `open_repository`/workspace responses;
- Developer server instructions already state that repository verify/build/package/release with a valid GitHub Actions path must use GitHub MCP/Actions rather than Runner execution.

Do **not** create another delivery framework or repo-specific duplication. Improve the existing authority so models see one concise state machine:

`inspect/edit -> cheap local sanitation -> smallest invalidated hosted gate -> repeat only that gate on failure -> finalize version/release metadata -> freeze exact SHA -> one full hosted verify -> one canonical build -> deploy/promote the same artifact -> one live acceptance -> release the same accepted artifact`

The policy must remain stack-agnostic. A repository may map the generic states to Rust, Node, Python, mobile, desktop, services, etc., but the evidence lifecycle stays the same.

Clarify these invariants in the system Skill/model-facing guidance:
- local/Runner work is source editing, inspection, Git state, non-compiling sanitation, runtime operations and canonical target activation only;
- when a valid GitHub Actions path exists, executable repository tests/typechecks/builds/packages/releases run there;
- iteration uses only the smallest invalidated hosted scope/test filter;
- green evidence is reused until a relevant source change invalidates it;
- full verify is not an iteration loop; it runs once on the frozen final candidate;
- build runs once after successful full verify;
- deployment/release consume that exact artifact instead of rebuilding;
- live acceptance runs once for properties CI cannot prove;
- deployment-only changes do not invalidate an unchanged build artifact;
- graph tooling is conditional on graph-sensitive work, not every edit;
- models use GitHub MCP first for GitHub operations and never need the user to remind them of this flow.

Keep the bootstrap compact. Prefer one authoritative detailed Skill plus short server/bootstrap routing text rather than duplicating the full policy in multiple prompts.

Add/adjust focused Developer tests proving at minimum:
1. the mandatory delivery Skill remains system-owned and cannot be disabled;
2. repository/workspace open instructions include the mandatory delivery policy;
3. server/model-facing instructions clearly route hosted repository verification/build/package/release to GitHub MCP/Actions;
4. the policy is generic and does not depend on the Developer repo's Rust/Node-specific scopes;
5. no new eager tool catalog/context bloat is introduced.

Treat generated contract outputs as generated artifacts: change their authoritative source/generator, not generated files by hand, then let the canonical hosted generated-source gate verify them.

For this secondary task, follow the same optimized delivery cadence: targeted hosted gates while iterating, then one final full verify/build/deploy/acceptance/release only after the combined candidate is stable.

## Definition of Done

Stop when:
- Browser behaves like normal headful desktop Chrome;
- normal tab works;
- popup works from first real document;
- redirect/callback works;
- no malformed 1x1 / 168x1 / zero geometry;
- persistent profile survives restart;
- targeted `runner/linux_browser` is green;
- Developer's generic model-facing delivery state machine is clear, stack-agnostic, mandatory and covered by focused tests;
- final exact-SHA `verify-full` is green;
- exactly one canonical build exists for that SHA;
- that exact artifact is deployed and passes one live acceptance;
- release/main/tag metadata references the accepted artifact and build;
- repository is clean;
- exact final source SHA, version, verify run, build run, artifact id/digest and release tag are reported.

