# HANDOFF — Deterministic Developer Browser remediation and 8.0.13 release

Date: 2026-11-13
Repository: D:\Developer\Repositories\p3b-v7
Task authority: Shrimp only. This file is onboarding/evidence, not a second planning authority.

## 1. Required onboarding for the next chat

Use Developer only and inspect live state. Do not rely on memory or this handoff alone.

1. Open this exact repository on the current Runner.
2. Read this handoff fully.
3. Read the current Shrimp dashboard/details. The new Browser plan is the only active plan.
4. Verify `git status`, `HEAD`, `release.toml`, installed D8 identity and Browser/runtime live state before mutation.
5. GitNexus was stale at handoff time; refresh it before architecture decisions, then query the Browser launch/provider paths and inspect impact before shared edits.
6. Reproduce/double-check the owner-reported Browser failures and current live profile/process/network state before implementation.
7. Update Shrimp evidence as findings change. Do not create another plan/TODO/handoff authority.
8. Only after the Browser acceptance matrix is fully green may release version move from immutable 8.0.12 to 8.0.13.
9. Build/package/install exactly once through the canonical managed release path, then create `D:\Developer-8.0.13-USB-FINAL` in the same proven offline layout semantics as 8.0.12.

## 2. Current source/release state at handoff creation

Live evidence collected through Developer:
- Git branch/status: `main...origin/main [ahead 1]`, clean working tree before this handoff cleanup.
- HEAD: `a62ef5723a7455b57fdad82ba5a3da5c7134c0c4`
- Commit: `a62ef57 perf: bound retained history and observer work`
- `release.toml`: `version = "8.0.12"`
- 8.0.12 is already an immutable completed release. Do not rebuild/reissue different 8.0.12 bits.
- Chrome DevTools MCP release pin in source: `1.10.1`.
- GitNexus readiness at handoff time: stale; indexed commit `bf320ea...`, current HEAD `a62ef57...`. Refresh before architecture conclusions.

The two old root handoffs were deliberately deleted:
- `HANDOFF_CURRENT.md`
- `HANDOFF_PERFORMANCE_ARCHITECTURE_AUDIT_2026-11-11.md`

This file is now the only root handoff.

## 3. Confirmed current Browser implementation facts from source

These are current-source facts, not desired design:

### Browser binary selection
`runner/src/windows_release.rs::chrome_stable_path()` searches standard system locations under:
- `PROGRAMFILES`
- `PROGRAMFILES(X86)`
- `LOCALAPPDATA`

and picks the first existing `Google\Chrome\Application\chrome.exe`.

Therefore the current source does not yet expose one explicit canonical Browser binary authority; it discovers Chrome Stable from multiple locations.

### Persistent profile
`runner/src/resource_resolver.rs::browser_profile()` resolves Developer-managed state:
- logical id: `browser.profile`
- default relative state: `browser/chrome-profile`

This existing profile authority should be preserved unless Phase 0 proves the owner's real logged-in Developer Browser uses another profile. If migration is required, back up first and never silently replace login state.

### CDP endpoint
`runner/src/windows_release.rs::browser_chrome_arguments()` currently passes:
- `--user-data-dir=<Developer profile>`
- `--remote-debugging-port=0`
- `--remote-debugging-address=127.0.0.1`
- `--no-first-run`
- `--no-default-browser-check`

`browser_devtools_url()` then reads `DevToolsActivePort` from the profile, parses the dynamically selected port, probes it and constructs `http://127.0.0.1:<dynamic-port>`.

This directly conflicts with the owner's requirement for a fixed canonical endpoint and explains why model-side/provider port mismatch can occur when another path assumes a different port.

### Browser lifecycle path
`launch_browser()`:
- creates the profile,
- takes `browser-startup.lock`,
- reuses a healthy endpoint if `DevToolsActivePort` resolves,
- deletes stale endpoint metadata,
- discovers Chrome Stable,
- directly `spawn()`s Chrome,
- waits up to 10 seconds for `DevToolsActivePort`.

`native_stdio(... server == "browser")` calls `launch_browser(profile)` and passes the resulting browser URL to `chrome-devtools-mcp` through `--browser-url=<url>`.

This is already more integrated than a shell workaround, but it still has dynamic endpoint and binary-discovery behavior that must be redesigned carefully rather than bypassed.

### Readiness contract
`runner/src/readiness.rs` describes Browser as a Developer-owned persistent Chrome profile and expects the first Chrome DevTools call to reuse/start it. Preserve that product intent, but make implementation deterministic.

## 4. Owner requirements that are binding

The Browser must become Developer-owned infrastructure with these invariants:

- exactly one dedicated persistent visible Chrome for Developer;
- exactly one persistent Developer profile retaining the owner's Google/service login;
- exactly one stable loopback CDP endpoint shared by all model sessions;
- no personal Chrome, Edge, temporary browser, incognito profile or per-agent Chrome;
- no per-model/per-session DevTools port;
- no model-side discovery of executable, profile, port, PID, DevTools endpoint, proxy or Scheduled Task;
- normal model flow should use Chrome DevTools tools directly;
- Browser lifecycle must not depend on a transient shell or `manage_execution` job;
- Chrome crash/close should be recovered by Developer using the same profile and endpoint;
- default Browser networking must be explicitly DIRECT, not accidental inheritance of the broken local proxy `127.0.0.1:10809`;
- concurrent agents should use separate managed pages/targets in the same Chrome;
- agents must not accidentally navigate/click each other's managed pages;
- global start/stop/restart/repair must be serialized;
- raw CDP target/page IDs must not be treated as durable across Browser restart;
- errors should be typed/actionable rather than generic `Could not connect to Chrome`;
- no parallel Browser managers, duplicate Scheduled Tasks or workaround-on-workaround architecture.

Important: the owner explicitly wants one Chrome + one profile + one port, with per-agent page ownership, not one port/browser per agent.

## 5. Regression cases from the real agent experience

The next chat must treat all of these as acceptance cases, not anecdotes:

1. Port mismatch: Browser was on one port while provider expected another, causing `ECONNREFUSED`.
2. Chrome started from a short shell appeared healthy briefly, then died with the shell.
3. `manage_execution` is not an acceptable Browser daemon owner.
4. Multiple Chrome binaries (bundled/system) entered troubleshooting and created ambiguity.
5. Wrong profile lost the already-established Google login.
6. Local proxy `127.0.0.1:10809` returned fake/incorrect Colab 404 while explicit DIRECT returned HTTP 200.
7. DNS was temporarily blamed; explicit DIRECT-vs-PROXY testing proved proxy was the actual cause.
8. Headless was temporarily blamed; it was not the root cause. Owner prefers visible persistent Browser for login/2FA/passkeys.
9. Browser restart invalidated raw page IDs.
10. Restored old tabs created ambiguity and agents could see too many unrelated pages.

Required live acceptance after implementation:
- fresh session: direct `chrome-devtools__new_page` works without discovery;
- login persistence across Developer restart;
- two concurrent sessions on one Chrome/endpoint with independent pages;
- forced Browser termination recovers automatically;
- no alternate Chrome/profile/Edge is created;
- endpoint remains stable across Developer restarts;
- Colab opens as real Google Colab over explicit DIRECT policy;
- repeated tabs/navigation/close/reconnect/concurrency/restart stress has no port/profile/provider conflict.

## 6. Architecture constraints for the next model

Do not blindly implement the owner's suggested class names. First verify provider-native capabilities and the current graph. Then choose the smallest architecture that satisfies the invariants.

Preferred direction:
- one Developer Browser authority inside existing Runner/instance lifecycle;
- one canonical config/resource authority for executable/profile/CDP host+port/network/visibility;
- one global lifecycle lock;
- bounded health/repair;
- existing persistent profile reused;
- official `chrome-devtools-mcp` retained where it can meet requirements;
- Developer-side broker/session namespace only if page ownership/reconnect cannot be achieved provider-natively.

Do not add:
- a second daemon if the existing Developer lifecycle can own Chrome;
- a second state store;
- queue/polling/retry loops without evidence;
- compatibility paths for obsolete launch methods;
- fallback to personal/system alternative browsers;
- dynamic port allocation when fixed endpoint is the accepted requirement.

The fixed endpoint value itself should be selected/confirmed in Phase 0 based on collision/lifecycle evidence and then made a single source of truth. Do not hardcode the same port independently in two components.

Default network policy must be explicit DIRECT. If task-specific proxying is retained/added, prove how it can be scoped safely in a single shared Browser; do not silently mutate global Browser proxy state for one agent.

## 7. Shrimp plan authority created in this chat

All prior Shrimp plan state was cleared/backed up with `clearAllTasks`. The only current plan is:

1. `4ccd0918-14f6-45a0-bdaf-1f807dc87a3e`
   Phase 0 — live re-onboard and Browser architecture double-check

2. `8dd4d9e4-2586-4820-9fcc-da1b2f9827dd`
   Phase 1 — deterministic Developer Browser manager and single authority

3. `4fea759e-bb00-4e0b-87ca-a9739a4d890b`
   Phase 2 — model-facing Browser contract, page ownership and reconnect semantics

4. `40160710-c7e4-4383-9c08-75d102f6a2d4`
   Phase 3 — Browser regression matrix and whole-product acceptance

5. `beab6c4b-c373-46ad-8219-d01cc0ba4487`
   Phase 4 — immutable 8.0.13 release, install and new USB-final folder

Follow dependency order. Do not jump to release work while earlier acceptance is not green.

## 8. Release/installer rule

When source acceptance is fully green:
- bump to immutable 8.0.13;
- canonical signed Windows D8 build/package exactly once;
- install exactly once;
- verify installed `/version` and contract/source identity;
- preserve V7 isolation;
- create `D:\Developer-8.0.13-USB-FINAL`;
- mirror the proven 8.0.12 offline-media structure/semantics: canonical release tree, `DeveloperSetup.exe`, `DeveloperSetup-D8.exe`, identity MSIX, release metadata, component catalog/components, offline instructions/manifest and `SHA256.txt`;
- verify copy hashes and Authenticode before declaring final.

Do not overwrite `D:\Developer-8.0.12-USB-FINAL` and do not create multiple candidate installer folders unless a failed candidate must be retained for explicit forensic evidence.

## 9. Stop conditions

Do not claim success until:
- original live failure scenarios are fail→pass or disproven with current evidence;
- Browser/profile/endpoint/network/lifecycle authorities are singular and inspectable;
- concurrent agent behavior is verified;
- crash/restart recovery is verified;
- login persistence is verified;
- no obsolete competing launch/Scheduled Task workaround remains;
- source quality gates and live stress are green;
- 8.0.13 installed identity and final USB media are verified.

If any release gate fails, remain on source work and do not package/install a new patch.
