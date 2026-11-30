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

Current repository HEAD contains this handoff:
`0600fa73b34efbdce01e3e7db9f0f289bde46f97`

Current Browser source candidate below the handoff commit:
`7b045bd87696aaebc9505613f294717b39458f61`

Production remains Developer `2.4.19`.

Do not create a new version/release/deployment in this task unless the user explicitly asks later.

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

Use this loop:

1. Read this handoff.
2. Inspect only:
   - `git status`
   - recent Browser commits
   - `runner/src/linux_browser_targets.rs`
   - latest failing Browser log.
3. Decide whether the remaining failure is:
   - a real Browser defect, or
   - an over-strict test/preflight assumption compared with normal headful Chrome.
4. Make one bounded fix.
5. Run `git diff --check`.
6. Publish the source change only.
7. Run **one targeted `runner/linux_browser` verification**.
8. If it fails, inspect only that failed job/log and patch only the demonstrated cause.
9. Do not rerun already-green evidence without a source change.
10. Once targeted Browser verification is green, stop the CI loop.

Do not spend time on:
- GitNexus unless genuinely necessary;
- broad documentation;
- unrelated refactors;
- repeated source rereads;
- full verification;
- repeated full builds;
- broad test matrices.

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

## Verification — minimum sufficient

During implementation:
- use cheap source inspection and `git diff --check`;
- run only the narrow `runner/linux_browser` hosted test after a meaningful source change;
- failure-localize from that job only.

Do **not** run:
- verify-full;
- unrelated test scopes;
- canonical build;
- packaging;
- version bump;
- release;
- deployment.

After `runner/linux_browser` becomes green, do one concise live acceptance on the server:

1. initial normal page;
2. normal new tab;
3. `window.open()` popup;
4. popup -> redirect -> callback / local mock OAuth;
5. normal usable geometry from the first real document;
6. stable locale/timezone/UA;
7. persistent profile survives restart;
8. one Chrome runtime/profile/CDP endpoint.

Do not turn this into a large matrix.

## Definition of Done

Stop when:

- Browser behaves like normal headful desktop Chrome;
- normal tab works;
- popup works from first real document;
- redirect/callback works;
- no malformed 1x1 / 168x1 / zero geometry;
- persistent profile survives restart;
- targeted `runner/linux_browser` is green;
- one concise live Browser acceptance is green;
- repository is clean;
- exact final source SHA is reported;
- no version/release/deployment was created.

