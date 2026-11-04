# HANDOFF — D8 side-by-side continuation with phase-complete task boundaries

Date: 2026-11-04
Project: `p3b-v7`
Runner transport: `mcp`
Source checkout: `D:\Developer\Rebaseline\p3b-v7-no-legacy`
Current branch: `d8-side-by-side-release`
Verified D8 x64 release source commit: `c02a95724a6e16d59832b763234dfc43091c6d4b`
Shrimp is the task-state authority. This file is the repository-local handoff authority.

## Mandatory execution rule

The user explicitly requires:
- complete exactly ONE current Shrimp phase/task per chat turn before stopping;
- do not stop merely because an intermediate blocker, retry, cache seed, or bounded build step is encountered when it can be resolved within the same phase;
- continue the current phase through implementation and focused verification to its acceptance criteria;
- never start the next dependent task/phase automatically after the current phase completes;
- no reduction in feature/fix scope or acceptance coverage;
- focused verification per phase; broad gates only when the active phase explicitly requires them.

The previous unfinished plan was not acceptable: it had 3 simultaneous in-progress umbrella tasks and multiple cross-domain tasks. It has been replaced in Shrimp. Completed historical tasks were preserved.

Current Shrimp counts after D8-02:
- completed: 36
- pending: 30
- in_progress: 0
- blocked: 0

The new sequence is strictly dependency chained from `D8-01` through `F23`. Do not recreate old unfinished umbrella tasks.

## Live safety baseline: D7 must remain untouched

D7 is currently the working control plane after rollback of the failed P10-style cutover.

Verified machine identity:
- Windows username / Machine identity: `arsha`
- host: `COPULA`
- `mcp` is a transport Runner slug only; it is not the Machine identity.

Stable D7 remote baseline:
- public origin: `https://mcp.7x0.ir`
- Runner origin: `https://runner-mcp.7x0.ir`
- Worker script: `repository-runtime-edge-8db45476`
- Tunnel: `repository-runtime-8db45476-mcp`
- rolled-back healthy Worker version: `7dfc2321-9dd5-4a1f-baad-d13f24535882`

The earlier failed cutover changed remote Worker first while local candidate failed, producing `RunnerNotRegistered`. Rolling the Worker back restored D7 immediately. Therefore D8 is now a permanent side-by-side namespace. Do NOT upgrade D7 in place and do NOT reuse D7 package/state/slug/port/Worker/Tunnel/origins.

Never touch/stage/delete the unrelated root file `backup.ab`.

## D8 namespace already implemented in source

Commit:
`a62d9e04e8b88482e2b284c5ad723342f80fc3d3`
message: `release: add isolated D8 Windows channel`

Source changes already committed:
- `desktop/packaging/channel.v8.json`
- V8 channel support in Windows release packaging
- V8 support in component-catalog build
- D8-specific installer artifact naming
- release-preparation isolation gates
- DESIGN side-by-side successor invariant

D8 identities:
- package: `Developer.D8`
- display/install identity: `Developer D8`
- state root: `DeveloperD8`
- transport slug: `d8`
- preferred port: `58724`
- installer artifact: `DeveloperSetup-D8.exe`

D7 comparison:
- package: `Developer.V7`
- state root: `DeveloperV7`
- transport slug: `mcp`
- preferred port: `57724`

Release tooling now fails closed if D8 collides with D7 on state_root, slug, or preferred_port.

## D8 build staging already prepared

Clean detached release worktree:
`D:\Developer\Rebaseline\p3b-d8-release`
at commit:
`a62d9e04e8b88482e2b284c5ad723342f80fc3d3`

Build root:
`D:\DeveloperBuildD8`

D8 component catalog has an independent ECDSA P-256 signing key stored outside Git:
`D:\Developer\Deployments\d8\secrets\component-catalog-signing-key.pem`
ACL was restricted to the current user. Never print key contents or add it to Git.

Windows signing certificate exists:
- subject: `CN=Developer Preview`
- thumbprint: `1E4F8EFDE02EB10977332966907C88A1BF25BB7E`
- private key available.

D8 pnpm shim:
`D:\Developer\Deployments\d8\tools\pnpm.cmd`
It delegates to the pinned D7 node component's Corepack only for build tooling; it does not mutate D7.
Verified:
- pnpm 11.21.0
- node v24.18.1

WebView2 download cache was seeded from the existing Microsoft-signed D7 bootstrapper after Authenticode verification.
Cached SHA-256:
`f414de01c4680f0bb0694d1ea7803c6968f3a81bf6bad01b89bfc65dce14c2a2`

Pinned patched cloudflared cache for D8 was seeded read-only from the live D7 component after version verification:
- version: `2026.10.3+developer.proxy1`
- SHA-256: `2ba9c75e6bb807881dabfe6757fd01d5415220d4f56da0f56877a33ef67e82de`
- D8 cache root uses `D:\DeveloperBuildD8\cloudflared`
No live D7 file was modified.

## Current state — D8-02 complete; next task D8-03

D8-02 is completed and verified in Shrimp.

Verified x64 release evidence:
- clean release source commit: `c02a95724a6e16d59832b763234dfc43091c6d4b`
- final signed build job: `08cd38c7b49f4ddf98ed23182f82cb42`, exit code 0
- installer: `DeveloperSetup-D8.exe`
- installer SHA-256: `3f24661ba0063ab2fc1327682e36fb0f6d8618ab000f08925fd2370ba6e0a4af`
- identity package: `Developer.Identity-7.0.0-V8-x64.msix`
- identity SHA-256: `801ee4e5603ef88dbbb724c2c3ef0b864dfb5860a55471eea5660dd5bfaf7c7d`
- both final artifacts have valid Authenticode signatures from `CN=Developer Preview` with RFC3161 timestamps
- release receipt `Developer-7.0.0-V8-release.json` matches both artifact hashes and records `package_name=Developer.D8`, channel V8, x64, and the exact source commit
- final package `channel.json` records `state_root=DeveloperD8`, `slug=d8`, `preferred_port=58724`, `display_name=Developer D8`
- final MSIX manifest records `Identity Name=Developer.D8`, publisher `CN=Developer Preview`, architecture x64, and display name `Developer D8`
- final receipt/channel contain no `Developer.V7`, `DeveloperV7`, D7 slug, or port 57724
- Chrome for Testing acquisition was made deterministic by seeding the D8-owned build cache from a preserved archive whose SHA-256 exactly matched the pinned official release hash
- terminal assembly was made deterministic by using a D8-owned copy of the preserved terminal bundle whose SHA-256 exactly matched the pinned release hash
- GitNexus/tooling audit blockers were fixed without bypass by pinning patched dependency overrides; focused npm audit reports zero vulnerabilities
- focused release-preparation verification passes
- D7 was not mutated and `backup.ab` remains untracked and untouched

Do not rebuild x64 and do not repeat D8-02.

This is the only next action when the user asks to continue:
`D8-03 — Start isolated ARM64 D8 package build`
Shrimp ID:
`23c6ea06-71ff-4dd8-8446-c94fe22e2698`

For D8-03, continue the full phase through its own acceptance boundary according to the current execution rule. Do not install D8 or provision remote resources unless a later task explicitly authorizes it.

## New Shrimp execution sequence

### D8 release-isolation lane
1. D8-01 fix release blocker + start x64 package
2. D8-02 verify signed x64 isolation
3. D8-03 start ARM64 package
4. D8-04 verify ARM64 artifact/manifest
5. D8-05 install D8 locally side-by-side
6. D8-06 local bootstrap/Runner smoke
7. D8-07 validate isolated D8 remote names, no mutation
8. D8-08 provision only D8 remote resources
9. D8-09 public D8 MCP smoke

### Preserved feature/remediation lane
10. F01 GitHub catalog auto-load + multi-select clone/reuse/register
11. F02 Browse-first local Git + explicit Initialize Git
12. F03 one canonical credential-management UI
13. F04 secure GitHub + two ordered Cloudflare profile migration
14. F05 Octofs required/core + remove model-visible Developer write/edit
15. F06 PTY-only terminal + unified Browser component lifecycle
16. F07 full MCP provider/tool parity against D7 baseline
17. F08 commercial density/card hierarchy
18. F09 task-oriented Settings IA/progressive disclosure
19. F10 responsive installed Desktop at maximized/1024x650/800x600/narrow
20. F11 persistent global health status
21. F12 proxy-specific UI/model diagnostics
22. F13 first-class Usage/provider observability
23. F14 unified Setup workspace/execution/components flow
24. F15 two-profile Cloudflare discovery/reuse/create acceptance
25. F16 fresh-machine/no-development-SDK install acceptance
26. F17 reboot/resume onboarding acceptance on isolated D8 target
27. F18 D8 update-in-place lifecycle
28. F19 D8 uninstall/preservation lifecycle
29. F20 final installed D8 black-box UI acceptance
30. F21 final D8 Online UI/MCP capability acceptance
31. F22 final signed commercial D8 release gate
32. F23 publish final D8 handoff; D7 remains independent fallback

## Scope-preservation mapping from old unfinished tasks

No unfinished requirement was intentionally dropped.

- old `SETUP1-P1` -> F01 + F02
- old `SETUP1-P2` -> F03 + F04
- old `SETUP1-P3` -> F05 + F06 + F07
- old `SETUP1-P4` -> F08 + F09 + F10
- old `SETUP1-P5` -> F11 + F12
- old `SETUP1-P6` -> F13
- old `SETUP1-P7` -> F20 + F21 + F23
- old `SETUP1` umbrella -> D8-01..D8-09 + F14..F21
- old `Phase 12` umbrella -> F14..F22
- old `T6` -> F22
- failed P10-style live cutover is superseded by D8 side-by-side release isolation; D7 is not an in-place cutover target.

Important preserved acceptance details:
- GitHub accessible catalog, filter/multi-select, clone/reuse/register, no duplicate clones
- Browse-first existing Git flow; derived name; exact Git root; non-Git rejection; explicit Initialize Git
- one owner credential authority; no duplicate token-entry forms
- existing GitHub credential plus both ordered Cloudflare profiles/tokens preserved securely
- Octofs four approved model tools only; Developer write/edit absent
- Developer shell/host_job remain sole noninteractive execution authority
- terminal is PTY-only; no shell_execute/process/background duplicate authority
- Browser/chrome-devtools participate in Components/Capabilities lifecycle
- no loss versus D7 baseline provider families: chrome-devtools, GitNexus, LSP, Shrimp; D8 additionally requires Octofs + PTY
- shared Desktop/Online UI only; no fork
- commercial density, responsive layout, task-oriented Settings
- persistent health and explicit proxy diagnosis
- first-class usage/quota observability
- selected install directory, repository root, Windows/WSL/distro, optional WSL guidance/resume
- recommended components default selected
- two Cloudflare profiles, discovery before mutation, safe tunnel reuse/create
- fresh-machine/no-SDK acceptance
- reboot/resume acceptance
- update/uninstall lifecycle
- final installed WebView black-box acceptance
- final public D8 UI/MCP/capability acceptance
- signed x64 and ARM64 commercial release
- D7 remains healthy and untouched throughout.

## Per-turn onboarding

At the start of every new turn:
1. D7 lightweight health check only.
2. Open `p3b-v7`.
3. Read this HANDOFF and live Shrimp.
4. Check current Git branch/HEAD/status and durable job list.
5. Execute only the first pending Shrimp task whose dependencies are satisfied.
6. Focused verification only.
7. Update Shrimp/HANDOFF if state materially changes.
8. STOP. Never begin the next task in the same turn.

## Short starter

`[$DeveloperV7] روی runner mcp ریپوی p3b-v7 را باز کن؛ HANDOFF.md و Shrimp تنها authority باشند. فقط اولین task pending با dependencyهای کامل را حداکثر در یک نوبت 25 دقیقه‌ای اجرا/verify کن و بعد stop؛ D7 و backup.ab را دست نزن.`
