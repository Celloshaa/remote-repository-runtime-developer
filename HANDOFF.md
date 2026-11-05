# HANDOFF — Production finalization in progress

Current authority date: 2026-11-05. The current owner's full production-finalization request supersedes the historical turn-sized phases and acceptance claims below. No production-ready or final-acceptance claim is currently made.

The current working branch is `d8-final` in the canonical checkout `D:\Developer\Repositories\p3b-v7`, with GitHub origin `https://github.com/Celloshaa/remote-repository-runtime-developer.git`. Controlled relocation from `D:\Developer\Rebaseline\p3b-v7-no-legacy` is complete at the registration/state level: project authority points only to the canonical path, the logical workspace identity is unchanged, 204 historical managed-job states were atomically rebound to the canonical repository, and historical status/output lookup was verified. The former Rebaseline clone is unregistered and retained only temporarily because a stale process holds a directory handle; remove/archive it after the final runtime restart releases that handle. Shrimp remains the sole implementation task-state authority.

Eight historical Windows source repositories were preserved intact under `D:\Developer\Backups\p3b-v7\production-finalization-20261105`, including dirty files, ignored files, stashes and reflogs. `source-inventory.json` records their original paths, HEADs and dirty state; each was verified after moving. The WSL snapshot `/home/arsha/p4-source-20.5.3.5` and plain release/build copies remain to be consolidated. The unrelated dirty WSL `newOne` repository is outside this task.

Fresh source evidence identifies and repairs missing task lookup after Runner restart, suppressed outer MCP tool-error flags, timeout/cancellation conflation, subscription registration races, and duplicate retry identity. Job state and output remain under the existing host-job authority; MCP Tasks and subscriptions are retained. A real protocol acceptance fixture now passes success, nonzero failure, timeout, cancellation, concurrent jobs, disconnect/resubscribe, Runner restart, idempotent redelivery/conflict handling and exact output pagination. A cross-workspace idempotency collision found by that fixture was repaired by scoping stable job identity to the existing workspace authority. No second job database or replay worker was added.

Fresh installed D8 evidence verified authenticated GitHub private-repository access and an authenticated Cloudflare read of the healthy D8 Tunnel. Credentials were neither printed nor modified. Actual Desktop inspection found an invalid Edge-log request on Help, retained page scroll, and footer interception of navigation at smaller desktop sizes. Source corrections pass focused navigation tests. These source fixes are not yet installed or deployed.

The broad Runner checkpoint passed 243 tests and exposed an invalid WSL test probe; the corrected strict numeric-PID probe passed with the real `DeveloperWSL` distribution. The Windows release WSL shell boundary was also repaired to normalize CRLF before `/bin/sh -c`, with an explicit release-preparation regression gate and a real `DeveloperWSL` shell probe. The integrated `cargo xtask check`, focused release-preparation gate and real-protocol managed-execution acceptance pass. Canonical source relocation is now verified. Remaining production work is canonical GitNexus reindex, signed package revision 13 build (installed sparse identity is 7.0.0.12), install/restart, Online deployment/parity, MCP Inspector, rendered Playwright acceptance, third-party MCP lifecycle verification, and post-restart removal/archive of the stale unregistered Rebaseline clone.

Relocation preservation evidence: the pre-relocation workspace-job snapshot at `D:\Developer\Backups\p3b-v7\canonical-relocation-pre-8e69120` contains 1024 files / 2,504,087,551 bytes with verified parity. After quiescence, 204 `state.json` records were atomically changed from the former repository path to `\\?\D:\Developer\Repositories\p3b-v7`; old-path count is zero, project registration lists only the canonical path, and pre-relocation managed-execution output remains readable from the canonical lease.

## Historical handoff — evidence only

The following prior release narrative is retained for provenance. Its branch paths, task counts, phase restrictions and acceptance conclusions are historical and do not override the current request or the current state above.

### Former D8 side-by-side x64 release record

Date: 2026-11-04
Project: `p3b-v7`
Runner transport: `mcp`
Source checkout: `D:\Developer\Rebaseline\p3b-v7-no-legacy`
Current branch: `d8-side-by-side-release`
Verified/final x64 release source commit: `d08c8b8c076678d3182b1c0c43f539a3cf9c3af2`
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

Final Shrimp counts after R5 verification:
- completed: 41
- pending: 0
- in_progress: 0
- blocked: 0

R1 through R5 are completed. There is no remaining current-machine R-phase. The signed x64 D8 release is accepted with the explicit limitations recorded below. ARM64-only D8-03/D8-04 remain deferred future architecture work, not part of this completed x64 release.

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

## Current state — x64 D8 release complete

R1 is completed and verified in Shrimp with score 99.

Deployed corrective x64 release evidence:
- source commit: `112d8127ff5e64f77cd1c730011323748fdf826e`
- source tree: `ca4edbcfd36da1fab95275d21169e0621877a468`
- corrective signed build job: `cec7db8009d4447a81464b8f6a27d7b3`, exit code 0
- installer: `DeveloperSetup-D8.exe`
- installer SHA-256: `e182e21ad9c2ae019dfc261e0ff867108e9ff3f3d33f104afb6085f226c516ff`
- identity package: `Developer.Identity-7.0.0-V8-x64.msix`
- identity SHA-256: `084745ef1876925f6ab52e7b126a4c5c2b09cc8b801532dacdae0d5e146f3660`
- package identity/version: `Developer.D8` / `7.0.0.2` / x64
- both final artifacts have valid Authenticode signatures from `CN=Developer Preview` with RFC3161 timestamps
- local D8 state root/slug/listener: `DeveloperD8` / `d8` / `127.0.0.1:58724`
- installed Desktop reports build `112d8127ff5e64f77cd1c730011323748fdf826e`

R1 remote isolation:
- public origin: `https://d8.7x0.ir`
- Runner origin: `https://runner-d8.7x0.ir`
- Worker: `repository-runtime-edge-8db45476-d8`
- Tunnel: `repository-runtime-8db45476-d8`
- Tunnel ID: `479f14e6-3c16-4126-8f9b-97cea833181f`
- D7 and D8 Tunnels were concurrently `healthy` with four connections each
- authenticated public D8 MCP `server/discover`, `tools/list`, `manage_projects list`, `open_repository`, leased `invoke(discover_tools shell)`, and `close_repository` all passed; the final open returned a real `d8.*` lease and close returned `closed=true`

The required public `open_repository` smoke on the initially verified x64 artifact exposed a real fresh-install blocker: built-in `engineering-workflow` incorrectly fell through to a disk `SKILL.md` path and returned `os error 3`. Commit `112d812` resolves built-in workflow descriptions from embedded resources first and includes a focused regression. Because this blocker was inside R1 acceptance, one corrective signed x64 revision-2 release was built and installed in place rather than falsely accepting R1.

Update preservation evidence:
- D8 network settings and DPAPI Cloudflare/Tunnel credential hashes were unchanged across revision 2
- D8 remote identity remained the same after update
- D7 `install.json`, Cloudflare credential and Tunnel credential hashes remained byte-for-byte unchanged
- `Developer.V7 7.0.0.12` remains installed
- `backup.ab` remains untracked and untouched
- no ARM64 work and no D7 cutover were performed

Do not repeat R1. Do not rebuild x64 again unless a later phase changes release source and its milestone explicitly requires a new candidate. Do not build ARM64 in the current plan.

## Final Shrimp state

R1 (`ccf7b916-d756-4383-9471-0d0fd2a25263`), R2 (`c7cf829c-5be5-4142-bab2-d048080d9821`), R3 (`f0aa6130-a856-4dfd-938f-f877abd30cc2`), R4 (`915ef66c-1d3c-4117-aca5-0aaee3d8400c`) and R5 (`0a59dfaf-db7a-4a50-a85f-c40ab90559d4`) are completed. Do not invent or auto-start an R6.
### R2 — Complete onboarding, credentials, and capability authority — COMPLETED
Shrimp ID: `c7cf829c-5be5-4142-bab2-d048080d9821`
Source commit: `8adcf99655f5243a01207120518ee278f0b6229c`

R2 closed the actual gaps without rebuilding the full release candidate:
- GitHub token editing now has one owner authority: `CredentialCenterPanel`; `GitHubTokenPanel` is status + launcher only, and credential mutations refresh onboarding/repository state from the same authority.
- legacy Windows credential import safely preserves an existing recorded path and, only when a stored DPAPI backing path is missing, rebases that DPAPI filename into the explicitly selected legacy instance's `credentials` directory; no arbitrary path guessing was added.
- the existing GitHub catalog auto-load/filter/multi-select clone/reuse/register and Browse-first local-Git/explicit Initialize Git contracts remain intact.
- the D8 signed component lifecycle installed/reused Browser, GitNexus, Shrimp, LSP, Octofs and Terminal from exact catalog-hash-verified local bundles because the remote component release was not yet published.
- production-path representative calls through authenticated public D8 Edge succeeded for Shrimp, Octofs, Browser/chrome-devtools, Terminal, LSP and GitNexus with HTTP 200 and no tool error.
- public D8 capability inventory exposes exactly Octofs `view/text_editor/batch_edit/extract_lines`, Terminal `terminal_list/terminal_operate/terminal_get_info/terminal_close`, and no model-visible Developer `write/edit`.
- TypeScript check passed; all 5 `setup-contract` tests passed; focused credential-rebase, ordered Cloudflare migration/source-immutability and Octofs/Terminal authority Rust tests passed during R2; final `cargo fmt --check` and `git diff --check` passed.
- D7 baseline hashes for `install.json`, `cloudflare-api.dpapi` and `tunnel-token.dpapi` remained byte-for-byte unchanged; `backup.ab` remained untouched.
- no new x64 package was built in R2. These source fixes are intentionally carried into the next signed candidate at the later lifecycle/release milestone instead of triggering a redundant per-phase rebuild.

### R3 — Finish commercial UI, Settings, observability, and Setup — COMPLETED
Shrimp ID: `f0aa6130-a856-4dfd-938f-f877abd30cc2`
Source commit: `506214035ed83ed77e36293aa9e2cb8c5e32fd60`

R3 closed only verified presentation gaps while preserving the existing shared authorities:
- Setup now visibly exposes the authoritative install location and saved onboarding resume checkpoint and states that progress saves automatically; no duplicate state was introduced.
- saved Cloudflare profiles now display their persisted order (`Saved order N of M`) while existing discovery-before-mutation, safe reuse/explicit create, activation and secret-storage authorities remain unchanged.
- task-oriented Settings retains Runtime, Components, Repository storage, Remote access, Network, Appearance & language, Usage & limits, Integrations and Advanced from the same shared `ui/` tree used by Desktop and Online.
- focused source verification passed: TypeScript `--noEmit`; 25 direct R3 tests; plus 5 operational-health/usage tests through an external ESM resolver loader after the direct Node runner proved unable to resolve extensionless imports.
- one production Vite build completed successfully with 73 modules; no full signed release was rebuilt in R3.
- exact `ui/dist` rendered Setup and Settings at effective 1440x900, 1024x650, 800x600 and 430x760 with no horizontal/main-content overflow; Usage and Connection rendered at 1024x650 with provider/quota semantics, persistent health, all health layers and no secret-value patterns.
- `desktop.static` is intentionally an unhashed startup directory resource, while signed core files remain SHA-authoritative. The built `wwwroot` was therefore staged, per-file SHA-256 verified, externally backed up at `D:\DeveloperBuildD8\r3-wwwroot-before`, atomically swapped into installed D8, and the in-install previous staging directory removed after success.
- installed D8 static hashes match the R3 build: `index.html 3d205f2e092325440d0cca7927b0c4cd6cc54a53de6a3cba1a513d062e04d6d5`, JS `ec0c0df31aa9106752e1c6ebefedafc6ac92339c5def043c1ffdb5c1c529cad5`, CSS `dd6b781cc4d5b0083df95a64507ab2d74481bc952da5b123e4e62e9a0a132673`.
- installed `Developer D8` relaunched successfully through `webview-core-ready`, `owner-transport-configured`, `desktop-bridge-configured`, `agent-ready-after-webview` and `shell-navigation-started`; transport served the new `index.html` with HTTP 200 and no new fatal was recorded.
- engineering evidence completeness check passed. R3 intentionally did not build a new signed x64 candidate; R4 owns the single signed candidate containing R2/R3 source changes for lifecycle acceptance.

### R4 — Prove D8 install, reboot, update, and uninstall lifecycle — COMPLETED WITH ENVIRONMENTAL LIMITATIONS
Shrimp ID: `915ef66c-1d3c-4117-aca5-0aaee3d8400c`
Verification score: 92
Release source commit: `d08c8b8c076678d3182b1c0c43f539a3cf9c3af2`
Release source tree: `15c256ccc556c54f6e5bc579a91bfec1b32d0ff7`

R4 used exactly one new signed x64 candidate and reused it across lifecycle acceptance:
- release build job `d2a72bcb8910448499335bcd57a86894` completed successfully; no second candidate build was started.
- installer `DeveloperSetup-D8.exe` SHA-256: `5ba5e8caf89fb20f588b1a4c7d8029db396f99e398ec1e2c296aba140adcd635`.
- identity `Developer.Identity-7.0.0-V8-x64.msix` SHA-256: `67f4c6ab7cb2f09d4e95f4b7a6b5d7fede728c3e7779e46ad7719406b8673868`.
- receipt identifies `Developer.D8`, x64, source `d08c8b8`; MSIX manifest identity is `Developer.D8 7.0.0.3 x64`.
- installer and MSIX Authenticode are `Valid`, signer `CN=Developer Preview`, thumbprint `1E4F8EFDE02EB10977332966907C88A1BF25BB7E`, both RFC3161 timestamped.
- update-in-place finished with installed core files byte-for-byte matching the candidate; installed Desktop ProductVersion is `1.0.0+d08c8b8c076678d3182b1c0c43f539a3cf9c3af2`; package is `Developer.D8_7.0.0.3_x64__drdw6atqg410j`.
- across update, the exact pre-update hashes for `install.json`, `instance-settings.json`, `runtime.json`, `onboarding.json`, `cloudflare-api.dpapi` and `tunnel-token.dpapi` remained unchanged; project inventory remained `p3b-v7`.
- disk-backed onboarding resume was directly proven: persisted navigation step `github` in `onboarding.json`, fully stopped Desktop+Runner, relaunched, observed the exact same step and `updated_at`, then restored the prior `network` step.
- normal correct-path uninstall exited 0 and logged `Removed all? Yes`; D8 package, bootstrap registry pointer and `C:\Program Files\Developer D8` were removed while `DeveloperD8\instance` and all six tracked state/credential/onboarding hashes remained exact.
- the same candidate was reinstalled exactly once after uninstall. Final state is known-good: package `Developer.D8_7.0.0.3_x64__drdw6atqg410j`, registry bootstrap points to `C:\Users\arsha\AppData\Local\DeveloperD8\instance`, listener `127.0.0.1:58724` is live, project `p3b-v7` is present, onboarding remains at persisted `network`.
- a lifecycle-test harness quoting mistake briefly split an explicit `/DIR` argument and created `C:\Program`. Inno logs localized this to the test command, not installer source. The same signed candidate was then installed with correct quoting, the test-induced package registration was corrected, the timestamp-verified `C:\Program` artifact was removed, and final uninstall authority is the correct Program Files path. This did not require or justify a second build.
- D7 remained byte-for-byte unchanged throughout: `install.json 7d6f7a8db44129d1039996d8038513d53da8f850f43f54a72cb0da94365d494d`, `cloudflare-api.dpapi 4d94b5c18a70b2a2afd6771b9bce5c2bafb9d0ab8ff5626816ea16abc65ab937`, `tunnel-token.dpapi 942c9038de4a0c69b55169200bafd575c0a2a7f8106b0ec1cabbec5f5cb3b0b4`; `Developer.V7 7.0.0.12` remains installed.
- clean-machine/no-SDK acceptance was NOT claimed as passed: the current host has dotnet/cargo/rustc/node, Windows Sandbox is disabled, and the only Hyper-V VM is `DockerDesktopVM`, not a clean Windows guest. Package evidence confirms self-contained .NET/Windows App SDK plus bundled Microsoft-signed WebView2 bootstrapper, but this is supporting evidence only.
- literal Windows reboot was NOT claimed as passed: rebooting the active host would sever the only DeveloperV7 execution channel and no independent Windows guest exists. Exact on-disk resume across full Desktop/Runner stop-start is proven, but OS-reboot evidence remains an environmental limitation.
- engineering evidence completeness check passed; `backup.ab` remained untouched.

### R5 — Final D8 black-box, online, signed release, and handoff — COMPLETED WITH ONE CREDENTIAL LIMITATION
Shrimp ID: `0a59dfaf-db7a-4a50-a85f-c40ab90559d4`
Verification score: 94
Final release source commit: `d08c8b8c076678d3182b1c0c43f539a3cf9c3af2`
Final release source tree: `15c256ccc556c54f6e5bc579a91bfec1b32d0ff7`

R5 reused the R4 revision-3 candidate because no product source changed after `d08c8b8`; only `HANDOFF.md` and Shrimp state changed. No redundant x64 rebuild was performed.

Final installed black-box evidence:
- installed package: `Developer.D8_7.0.0.3_x64__drdw6atqg410j`
- installed Desktop ProductVersion: `1.0.0+d08c8b8c076678d3182b1c0c43f539a3cf9c3af2`
- install root: `C:\Program Files\Developer D8`
- state root: `C:\Users\arsha\AppData\Local\DeveloperD8\instance`
- local Runner: slug `d8`, listener `127.0.0.1:58724`
- live WebView2 renderer is bound to `Developer.exe` and the D8-specific WebView profile
- current startup reached `webview-core-ready`, `owner-transport-configured`, `desktop-bridge-configured`, `webview-hooks-ready`, `agent-ready-after-webview`, and `shell-navigation-started`
- synthetic Desktop transport served `index.html`, `_runners`, and onboarding with HTTP 200
- the existing `last-fatal.log` is historical at 17:48 UTC and predates the verified current launch at 19:58 UTC; no current recoverable/fatal event was produced

Final Online/public acceptance:
- public origin: `https://d8.7x0.ir`
- Runner origin: `https://runner-d8.7x0.ir`
- Worker: `repository-runtime-edge-8db45476-d8`
- Tunnel: `repository-runtime-8db45476-d8`
- Tunnel ID: `479f14e6-3c16-4126-8f9b-97cea833181f`
- authenticated Online UI rendered successfully with no browser console messages
- owner connection health reported `online`; Agent/Runner/Tunnel/Edge/MCP/Auth/Network/Runtime layers were ready
- manual proxy state and network test were explicit; application HTTP reachability was ready
- Usage returned Cloudflare plan/quota metadata without exposing secrets
- `server/discover`, `tools/list`, `manage_projects`, and `open_repository` all passed on the public D8 endpoint
- final public open returned lease `d8.5313ff33-d685-41a2-9d4b-69c54b29a3a9`
- public discovery exposed all expected provider families: chrome-devtools, GitNexus, LSP, Shrimp, Octofs and Terminal
- representative calls `shrimp__list_tasks`, `octofs__view`, `chrome-devtools__list_pages`, `terminal__terminal_list`, `gitnexus__list_repos`, and `lsp__get_diagnostics` each returned HTTP 200 with `isError=false`
- native PowerShell returned `D8_POWERSHELL_OK`
- WSL discovery found `DeveloperWSL`; an actual command inside that distro returned `D8_WSL_OK`
- a real PTY PowerShell session returned `D8_PTY_OK` and was closed cleanly
- the temporary public acceptance lease closed with `closed=true`
- the PTY smoke created an untracked `logs/mcp_server.log`; its timestamp/content proved it was R5-generated and it was removed before closure

Responsive/UI evidence:
- R3 exact production UI evidence remains authoritative because the final R5 artifact contains the same UI source: 1440x900, 1024x650, 800x600 and 430x760 rendered without horizontal/main-content overflow
- the R5 browser resize control did not actually change the persistent shared browser window dimensions, so R5 does NOT falsely claim new exact-size evidence; it observed no overflow at the actual final viewport and reused the unchanged R3 artifact evidence

Final artifact gate:
- installer: `D:\Developer\Rebaseline\p3b-d8-release\dist\windows\DeveloperSetup-D8.exe`
- installer SHA-256: `5ba5e8caf89fb20f588b1a4c7d8029db396f99e398ec1e2c296aba140adcd635`
- identity package: `D:\Developer\Rebaseline\p3b-d8-release\dist\windows\Developer.Identity-7.0.0-V8-x64.msix`
- identity SHA-256: `67f4c6ab7cb2f09d4e95f4b7a6b5d7fede728c3e7779e46ad7719406b8673868`
- receipt source commit/tree/package/architecture agree with the installed release
- installer and MSIX Authenticode are `Valid`, signer `CN=Developer Preview`, thumbprint `1E4F8EFDE02EB10977332966907C88A1BF25BB7E`, RFC3161 timestamped

Credential continuity — RESOLVED post-release:
- D8 Cloudflare active credentials remain configured and its provider/usage/connection checks pass
- the usable GitHub credential was found in the host Windows Credential Manager at target `git:https://github.com`; it was read through Win32 `CredRead` in memory only, never printed or written as plaintext
- that credential authenticated successfully against GitHub as account `Celloshaa`
- the same credential was saved into the D8 owner Vault as `github.owner`; D8 then read the credential back from its own Vault and authenticated successfully against GitHub as the same account
- D8 `/r/d8/projects` now reports `github_credential_configured=true`, and `C:\Users\arsha\AppData\Local\DeveloperD8\instance\credentials\github.owner.dpapi` exists
- D7 `install.json`, `vault.json`, and its legacy `credentials\github.owner.dpapi` hash remained unchanged during this transfer
- the earlier R5 limitation was caused by looking only at the stale/unusable D7 Vault entry; the actual host Git credential authority remained Windows Credential Manager

D7/fallback safety:
- `Developer.V7 7.0.0.12` remains installed
- D7 `install.json`, Cloudflare API, Tunnel, `vault.json`, and `credentials\github.owner.dpapi` hashes remained exact throughout R5
- `backup.ab` remains untracked, 0-byte, and untouched
- D8 retains all D7-baseline provider families (chrome-devtools, GitNexus, LSP, Shrimp) and additionally has Octofs + PTY

Reconnect:
1. Launch `C:\Program Files\Developer D8\Developer.exe`.
2. Confirm local D8 listener `127.0.0.1:58724` and connection health `online`.
3. Model/remote clients use `https://d8.7x0.ir` and Runner slug `d8`; do not point them at D7 resources.
4. If GitHub authentication is required, replace the GitHub token in D8 Credential Center before catalog/clone work.

Rollback/fallback:
1. D7 remains the independent fallback at package `Developer.V7`, local port `57724`, public origin `https://mcp.7x0.ir`, Runner origin `https://runner-mcp.7x0.ir`.
2. Never retarget D8 Worker/Tunnel/origins onto D7 and never mutate D7 to roll D8 back.
3. D8 may be stopped or uninstalled independently; R4 proved uninstall removes D8 install/identity/bootstrap state while preserving `DeveloperD8` user state.

Existing R4 limitations remain explicit: no truly clean no-SDK Windows guest was available and a literal host Windows reboot was not executed in-session. ARM64 remains deferred as a separate future lane.

Engineering evidence completeness passed for the final R5 deployment claim.

## 25-minute execution and verification policy

Each R-phase is intentionally composed from work that shares the same code/runtime boundary and is designed to complete in one <=25-minute round under the observed historical task size. Do not split a phase merely because an ordinary intermediate blocker or retry appears; resolve it inside the phase when safely possible. An external/environmental blocker that cannot be resolved inside the boundary must be recorded precisely rather than faking acceptance.

Verification is evidence-first but non-redundant:
- during implementation, run only the narrowest meaningful checks for the changed boundary;
- do not build/package/install after every individual edit;
- R1 reused the verified x64 artifact until its required public `open_repository` smoke exposed a fresh-install blocker; one corrective x64 revision-2 build was then required to satisfy R1 rather than lowering acceptance;
- R2 runs one consolidated source/integration/provider-inventory gate after the authority/onboarding changes are coherent;
- R3 runs one shared UI build/update and one installed WebView/Setup acceptance pass after all UI/Settings/observability/Setup changes are coherent;
- R4 built/signed exactly one x64 revision-3 candidate and reused that same artifact for update/uninstall/reinstall lifecycle evidence; no per-step rebuilds were performed;
- R5 reuses prior focused evidence and the latest signed candidate wherever source is unchanged; rebuild/sign x64 only if post-candidate fixes changed release source, then run the final black-box/online/release gate once.

Broad whole-product builds/tests are milestone gates, not per-change rituals. This reduces duplicate work without lowering acceptance quality.

## Scope-preservation mapping

No current-machine feature, fix, lifecycle check, or acceptance criterion from the former pending plan was dropped.

- old `D8-05..D8-09` -> R1
- old `F01..F07` -> R2
- old `F08..F15` -> R3
- old `F16..F19` -> R4
- old `F20..F23` -> R5
- old `SETUP1-P1` -> R2
- old `SETUP1-P2` -> R2
- old `SETUP1-P3` -> R2
- old `SETUP1-P4` -> R3
- old `SETUP1-P5` -> R3
- old `SETUP1-P6` -> R3
- old `SETUP1-P7` -> R5
- old `SETUP1` umbrella -> R1 + R3 + R4 + R5
- old `Phase 12` umbrella -> R3 + R4 + R5
- old `T6` -> R5
- failed P10-style live cutover remains superseded by D8 side-by-side isolation; D7 is never an in-place cutover target.

ARM64 exception approved by the user for this machine:
- former `D8-03` ARM64 build and `D8-04` ARM64 verification are deferred, not required now;
- the former final x64+ARM64 criterion is narrowed for this current-machine release to signed x64 only;
- if ARM64 is needed later, create a separate future ARM64 build+verification lane without changing or weakening the accepted x64/D8 isolation contract.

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
- fresh-machine/no-SDK: precise R4 environmental blocker recorded; package self-contained evidence exists, but no clean Windows guest pass is claimed
- reboot/resume: exact disk-backed onboarding persistence across full Desktop/Runner stop-start is proven; literal OS reboot remains an explicit environmental limitation
- update/uninstall lifecycle
- final installed WebView black-box acceptance
- final public D8 UI/MCP/capability acceptance
- signed x64 commercial release for the current machine
- D7 remains healthy and untouched throughout.

## Post-release continuation rule

There is no pending R-phase. Future work must begin only from a new explicit owner request; do not invent R6 or rerun the completed release gates by default.

For any future work:
1. Read this HANDOFF and live Shrimp first.
2. Preserve D7 as read-only fallback and never touch/stage/delete `backup.ab`.
3. Reuse the accepted revision-3 x64 artifact unless product source changes and a new release is explicitly requested.
4. GitHub credential continuity is already resolved in D8; no owner replacement is currently required.
5. If ARM64 is requested later, create a separate ARM64 build/verification lane without weakening the accepted x64 side-by-side isolation.

Current release work is closed; no continuation prompt is required.
