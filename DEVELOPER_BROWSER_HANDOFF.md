# Developer Browser Runtime Repair Handoff

## Scope

Continue the Developer Browser runtime repair only. Do not restart the investigation from scratch and do not redesign unrelated Developer components.

Repository:
`/var/lib/developer/repositories/remote-repository-runtime-developer`

Branch:
`codex/linux-server`

Current exact source SHA:
`7b045bd87696aaebc9505613f294717b39458f61`

Current repository state:
- local HEAD matches `origin/codex/linux-server`;
- worktree was clean before this handoff file was added;
- production remains the known-good Developer `2.4.19`;
- do not version, build, package, release, deploy, or activate a new Developer version in this task.

## User intent

The Browser must behave like an ordinary coherent headful Google Chrome runtime on a Linux server with no physical display.

Keep:
- real installed Google Chrome;
- headful Chrome + lightweight Xvfb;
- one persistent Chrome profile and Google session;
- one Chrome process tree;
- one virtual display;
- one browser-level CDP endpoint bound only to loopback;
- stable desktop geometry around 1440x900 screen and 1365x768 content viewport;
- stable locale/timezone;
- real Linux UA/platform;
- normal new tabs, popups, OAuth redirects/callbacks;
- fail-closed geometry validation.

Do not add:
- anti-detect or stealth behavior;
- `navigator.webdriver` patches;
- JS overrides for `innerWidth`, `outerWidth`, screen geometry, UA, Canvas, WebGL, etc.;
- randomized fingerprint properties;
- parallel Browser implementations;
- multiple persistent Chrome runtimes;
- arbitrary sleeps/retry loops that hide lifecycle bugs.

## Original defect

Developer Browser previously allowed new tabs/popups/OAuth targets to start with malformed or inconsistent geometry.

Observed historical symptoms included:
- virtual screen as small as 1x1;
- Meta window value such as `wd=168x1`;
- popup/OAuth targets not inheriting the corrected desktop environment;
- page-local CDP corrections not applying coherently to newly created targets;
- WebGL unavailable in some measurements;
- browser timezone previously UTC when network location differed.

The architectural requirement is browser-wide target lifecycle control, not page-local correction.

## Important fixes already established

The current branch already contains the accumulated Browser work. Do not redo these from scratch.

Notable completed fixes include:
- headful Google Chrome + Xvfb architecture;
- persistent profile preservation;
- loopback-only CDP;
- browser-level target supervision;
- window bounds validation;
- stable locale/timezone enforcement;
- popup/navigation response handling;
- top-level root frame tracking;
- removal of `Page.getFrameTree` from a held Fetch navigation response because it deadlocked on the blocked commit;
- removal of `Page.getLayoutMetrics` from held Fetch navigation-response paths for the same reason;
- navigation response handling that reasserts window/metrics without querying commit-dependent renderer state;
- explicit Browser -> Tab -> Page supervision using browser-level Tab auto-attach;
- parent Tab owns top-level startup resume;
- top-level Page `configure()` no longer owns `Runtime.runIfWaitingForDebugger`.

Recent commits, newest first:
- `7b045bd` Let Browser tab own startup resume
- `a0b2cea` Pause Browser tabs before page startup
- `e30eb6b` Configure Browser page before recursive attach
- `2f14363` Calibrate Browser bounds before activation
- `2670175` Calibrate Browser native viewport before resume
- `d0e8d21` Apply Browser popup bounds atomically
- `35c798a` Learn Browser root frame from first document
- `9451c37` Avoid Browser layout query during held navigation

Do not mechanically revert these commits. Inspect the current source and simplify only when exact evidence justifies it.

## Current exact verification state

Latest targeted workflow:
- workflow run: `46366063020`
- job: `141671940844`
- exact SHA: `7b045bd87696aaebc9505613f294717b39458f61`
- scope: `runner/linux_browser`
- result: FAILED
- 13 focused tests passed, 1 integration test failed.
- all setup/cache/browser prerequisites passed;
- release job was skipped;
- no verify-full, canonical build, release, or deployment followed.

Failing test:
`linux_browser::tests::managed_browser_reuses_one_process_and_retains_profile_after_restart`

Current failure:

The Browser guard successfully reaches:
- Browser -> Tab -> Page attachment;
- Page configuration;
- native window lookup;
- native bounds update;
- activation / bring-to-front;
- device metrics;
- locale/timezone;
- page/Fetch enable;
- Browser preflight.

Preflight for already configured pages is correct:
- screen: 1440x900;
- inner: 1365x768;
- outer: 1365x855;
- DPR: 1;
- Linux UA/platform;
- en-US;
- UTC in hosted fixture;
- webdriver=false.

But on a newly created child Page under a paused Tab, the strict native layout validation still fails before completion:

`BROWSER_PREFLIGHT_FAILED: effective layout viewport is 1365x854, expected 1365x768`

The latest log shows this sequence for the failing Page:
1. Tab attaches with `waiting=true`.
2. Tab recursively auto-attaches the child Page.
3. Child Page attaches with `waiting=false`.
4. Browser.getWindowForTarget succeeds.
5. Emulation.clearDeviceMetricsOverride succeeds.
6. Page.getLayoutMetrics succeeds.
7. Browser.getWindowBounds succeeds.
8. Browser.setWindowBounds succeeds.
9. Target.activateTarget succeeds.
10. Page.bringToFront succeeds.
11. Page.getLayoutMetrics still reports native layout 1365x854.
12. strict preflight fails before the parent Tab is released.

This is the exact current blocker.

## Key conclusion from the latest evidence

The current problem is no longer:
- missing popup discovery;
- missing Tab pause;
- root frame identity;
- held-Fetch deadlock;
- locale/timezone;
- callback reuse;
- Page-level premature `Runtime.runIfWaitingForDebugger`.

The remaining issue is narrower:

**While the parent Tab is still paused, native Browser.setWindowBounds / activation does not cause the child Page renderer's native layout viewport to materialize as 1365x768 before the strict pre-resume layout check.**

Do not continue by layering more speculative resize/calibration paths.

The next change should be based on current Chromium/CDP lifecycle semantics for Tab-owned startup and child Page renderer materialization.

## Next exact task

1. Open this repository with @Developer.
2. Read this handoff completely.
3. Inspect current:
   - `git status`
   - `git log -5 --oneline`
   - `runner/src/linux_browser_targets.rs`
   - the latest failed run `46366063020` / job `141671940844`.
4. Do not restart earlier experiments.
5. Identify the smallest supported lifecycle change that allows the child Page's real native layout to become coherent before the first real document is allowed to execute.
6. Keep one Browser -> Tab -> Page path only.
7. Do not spoof JS-visible geometry.
8. Do not weaken `1365x768` validation merely to make the test pass.
9. Do not add arbitrary retries/sleeps.
10. Run `git diff --check`.
11. Publish only the source change to `codex/linux-server`; do not change version metadata.
12. Run only the targeted hosted `runner/linux_browser` verification.
13. If it fails, read only that failed job log and patch only the demonstrated cause.
14. If targeted Browser verification becomes green, perform live Developer Browser acceptance only if requested; do not create a release in this task.

## Definition of Done for the next chat

For the development task:
- one coherent Browser -> Tab -> Page lifecycle;
- `runner/linux_browser` green;
- no malformed first-document geometry;
- repository clean;
- exact final source SHA recorded;
- no version bump;
- no build;
- no package;
- no release;
- no deployment;
- production `2.4.19` untouched.

