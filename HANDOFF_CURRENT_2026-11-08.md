# HANDOFF_CURRENT_2026-11-08 — Developer 8.0.1 three-phase baseline

## Authority

This file is the repository-local continuation authority for the next chat. Read it together with live Shrimp before making changes.

Canonical repository:
`D:\Developer\Repositories\p3b-v7`

GitHub:
`Celloshaa/remote-repository-runtime-developer`

Product:
`Developer`

Release line currently prepared in source:
`8.0.1`

MCP revision:
`2026-07-28`

Canonical Windows Runner identity:
`arsha`
This is the exact Windows username and must remain the machine/Runner routing identity. Do not reintroduce `d8`, `v8`, release numbers, generated aliases, hashes, or composite names as stable machine identity.

Shrimp is the task-state authority. There are exactly three new unfinished phases after this baseline. Completed historical Shrimp tasks are preserved as history.

## Git baseline and branch policy

Functional source baseline before this handoff-only commit:
`7c961194f4aa276a267c7a9dac78beec0382fa5b`
message:
`fix: make Developer release Windows-only`

Immediately preceding corrective commit:
`5a8391fc431abfddb4258ca21d26b5148cd18234`
message:
`fix: finalize Developer browser and stable transport identity`

The active local branch has been renamed from `d8-final` to `main`.

Required final branch topology after this handoff-preparation turn:
- local branch: `main` only
- remote branch: `main` only
- no `d8-final`
- no `release-v8-recovery`
- no `v7-final`

The prior GitHub `main` was an unrelated historical 20.x/21.x line at:
`bc741587fb97c4ad8ab944203a71c0b126bd3f09`

That prior history is preserved in a non-branch archive tag:
`archive/pre-baseline-main-20261108`

The archive tag is intentional. Do not recreate historical branches from it unless the owner explicitly asks.

`release-v8-recovery` and `v7-final` were verified to be ancestors of the current functional baseline, so deleting those branch refs loses no code needed by the current baseline.

The old root `HANDOFF.md` is obsolete and must be removed. This file replaces it.

After branch/handoff consolidation, begin the next chat by checking:
`git status --short`
`git branch -a`
`git ls-remote --heads origin`
Expected: clean worktree and only `main` as a branch.

## Build/release status — important

There is NO final accepted 8.0.1 signed release yet.

Do not claim 8.0.1 production-ready from source-only evidence.

Two 8.0.1 build attempts were intentionally cancelled:
1. job `1256d43aa1a702e8218832dba7383d82d6ab21ebcbc6b1aa7a43cde15617e93a`
   - cancelled because the old Windows release pipeline entered WSL/Linux runtime staging.
2. job `0a591332bb298727439ae5220ae3f212ca80373d84c46533c5a206d14427dd20`
   - Windows-only source was already in place and build was progressing, but it was cancelled because the owner added three new release-blocking requirements described below. Any partial artifacts from this job are non-authoritative.

Do not restart a final signed build until all three new phases are complete. Use focused verification during development and one final Windows-only signed build/deploy/live-acceptance after Phase 3.

## Installed/live state at handoff

The new ChatGPT `Developer` connector is connected and usable.

Stable public Developer origin:
`https://developer.7x0.ir`

Stable Worker:
`repository-runtime-edge-8db45476-developer`

Exact Runner returned by live connector:
`arsha`

Installed Runner executable:
`C:\Program Files\Developer D8\repository-runner.exe`

Installed state root:
`C:\Users\arsha\AppData\Local\DeveloperD8\instance`

Current installed release is still the prior 8.0.0/R18 generation, not the new 8.0.1 source.

Current installed per-machine transport still carries legacy version-derived names:
- Runner origin: `https://runner-d8.7x0.ir`
- Tunnel name: `repository-runtime-8db45476-d8`
- Tunnel ID: `479f14e6-3c16-4126-8f9b-97cea833181f`

Source 8.0.1 contains an ownership-checked migration that normalizes the same owned Tunnel in place to username-derived identity, preserving Tunnel ID/token:
- desired Runner origin: `https://runner-arsha.7x0.ir`
- desired Tunnel name: `repository-runtime-8db45476-arsha`

Do not manually rename Cloudflare resources outside the product migration. Do not touch V7 Cloudflare resources.

GitHub credential continuity is live and works. `manage_projects list_remote_repositories` successfully listed private repositories for the owner.

V7 remains installed as a fallback product installation. Its Git branch is being removed from this repository because the owner requires one branch only; that does NOT mean uninstall or mutate the V7 product. Do not remove or alter the installed V7 fallback unless explicitly requested.

## Source changes already completed before the new three phases

### A. Developer Browser architecture

The source-level browser fix is implemented but not yet installed.

Previous installed behavior launched Chrome with command-line remote debugging and then performed an EOF-dependent DevTools endpoint probe. Live acceptance proved two problems:
1. Google sign-in produced:
   `This browser or app may not be secure`
2. `chrome-devtools` health could falsely fail even though `/json/version` was healthy, because the probe used `read_to_end` with a 500ms socket timeout and incorrectly required fast EOF.

Source correction:
- launch normal Google Chrome Stable with the existing dedicated persistent Developer profile
- no `--remote-debugging-port`
- no `--remote-debugging-address`
- no `--enable-automation`
- no `--disable-sync`
- chrome-devtools-mcp attaches using its official `--autoConnect` flow with `--userDataDir=<Developer profile>`
- same persistent Developer browser profile is preserved
- readiness guidance tells the owner to enable Chrome Remote Debugging once through Chrome's own `chrome://inspect/#remote-debugging` consent flow if needed
- the old manual endpoint health/probe lifecycle was removed from the release launcher

Pinned installed chrome-devtools-mcp 1.12.0 supports `--autoConnect`.

Do not add anti-detection hacks or spoof Google. The goal is genuine normal Chrome + user-consented DevTools attachment.

### B. Stable Developer transport identity

Source contract now forbids release/build identity in Runner origin and Tunnel name.

The known legacy Phase-4 `runner-d8` / d8 Tunnel pair is migration input only. Migration:
- verifies exact locally-owned Tunnel ID/name/config/DNS
- renames the same Tunnel in place
- moves Worker RUNNERS mapping to exact username origin
- creates/reconciles exact stable Access/DNS resources
- retires only ownership-verified d8 DNS/Access remnants after stable activation
- never targets V7 resources

Stable Worker/public origin remain:
- `https://developer.7x0.ir`
- `repository-runtime-edge-8db45476-developer`

### C. Managed-execution acknowledgement semantics

A prior continuity test found a completed managed job reappearing as `acknowledgement=pending` after the terminal output had already been explicitly read.

Source correction:
- durable completion debt is retained when delivery is uncertain
- an explicit terminal `manage_execution output` read that reaches end-of-log marks that completion delivered
- reconnect should not replay completion debt after confirmed terminal output retrieval
- host_job remains truth

This does NOT yet prove zero-poll push delivery. That is explicitly Phase 3 below.

### D. Windows-only release packaging

The owner explicitly requires only a Windows build.

Source baseline `7c96119` converts release packaging to Windows-only:
- no WSL/Linux Node runtime packaging
- no Linux mcpls packaging
- no WSL terminal payload packaging
- Windows terminal bundle only
- GitNexus release validation requires Windows prebuilds only
- Developer-managed built-in components execute host-native on Windows
- WSL may still exist as a repository shell/process execution target; WSL is not removed as a product execution option
- Windows installer must not build or package Linux/WSL runtime payloads

Focused release-preparation gate was updated accordingly and passed.

Full:
`cargo xtask check`
passed on this Windows-only source using the pinned local toolchain before the handoff.

Do not reintroduce Linux/WSL payload construction into the Windows release.

## Useful local build/tool caches — reuse, do not download duplicates

Pinned local Node:
`D:\Developer\Tools\CodexWindows\node-v24.18.1-win-x64`

Node version:
`v24.18.1`

Pinned pnpm:
`11.21.0`

Corepack cache:
`C:\Users\arsha\AppData\Local\node\corepack`

D8 build helper path:
`D:\Developer\Deployments\d8\tools`

Component catalog signing key:
`D:\Developer\Deployments\d8\secrets\component-catalog-signing-key.pem`
Never print its contents or add it to Git.

Windows signing certificate thumbprint:
`1E4F8EFDE02EB10977332966907C88A1BF25BB7E`
subject:
`CN=Developer Preview`

Exact SHA-pinned cached Windows terminal bundle:
`D:\DeveloperBuild\v7-final\terminal-7.0.0-windows-x64-secure.tar.gz`
SHA-256:
`8a4fabfaa9ee023329240105a02199ba1bcba47f9641b89c3cab195639ec943a`

This cache was successfully verified against the release pin and can be reused by the final Windows build. It is a Windows terminal bundle; do not rebuild Linux/WSL terminal payloads.

Pyright remains installed. The owner currently needs Rust LSP; do not remove Pyright just because it is not in active use.

## New authoritative three-phase plan

The previous unfinished Phase 6 task was replaced. Completed historical Shrimp tasks remain preserved.

### Phase 1 — Live Runs output dialog
Shrimp ID:
`f935eff6-5255-487a-b864-a065899b986a`

Goal:
Every Run row's Output opens in a dedicated modal/popup. The popup shows authoritative `host.log` output live, rather than rendering output at the bottom of the Runs page.

Current code evidence:
- `ui/src/features/executions/ExecutionsPanel.tsx` currently renders `state.executionOutput` inline below the list.
- existing API `ui/src/api/execution.ts::readRunOutput` already supports incremental `offset`, `next_offset`, and `done`.

Required behavior:
- clicking Output opens the dialog immediately
- selected job identity is explicit
- read from offset 0, append only new bytes, advance offset
- while dialog is open and `done=false`, refresh only that job
- no duplicate bytes
- closing dialog cancels/stops refresh immediately
- dialog remains scrollable/copyable for large output
- Runs page itself remains usable and is not globally blocked by the live output loop
- no second job/log authority; `host_job/host.log` remains canonical
- focused UI tests + normal gates

Do not solve this by dumping output below the page again.

### Phase 2 — Portable machine Artifact Inventory and standard install media
Shrimp ID:
`17d3c6f0-b4a6-41d9-85e5-8ea633a65985`

Depends on Phase 1.

Goal:
Make every reusable machine artifact visible to the model before any download decision, and make the entire artifact/component set portable between machines. Final Windows release media must be one movable folder containing the Developer installer plus standard component packages and inventory/catalog metadata.

Required public tool:
`manage_artifacts`

Required actions include:
- `list`
- `search`
- `register`
- `remove`
- `index-root` / import
- `consolidate` / export
- `rebase` / relocate

Required record metadata includes:
- stable id/name
- kind
- current absolute path
- version
- source/provenance
- digest where available
- management/type
- notes
- last-seen / stale state
- compatibility/package identity when relevant

Portable library/media behavior:
- user can say: "put all reusable artifacts under D:\\Artifacts" and Developer copies/consolidates them there by default without moving/breaking live installed files
- portable root contains a deterministic relative-path manifest, so the whole folder can be copied to another machine
- on another machine the user can say: "all artifacts are here" and `index-root` validates that root, resolves relative paths to the new absolute root, and rebuilds the machine registry
- registry paths can be rebased/edited without mutating artifact bytes
- exact duplicate content is deduplicated by digest/identity
- secrets/credentials are never indexed or exported
- no whole-disk automatic crawler and no guessed artifact identity/linkage

Standard installation media requirement:
- final Windows release should be a folder such as `Developer-<version>-windows-x64/`
- folder contains `DeveloperSetup.exe`, signed media/component catalog metadata, selected component packages, and artifact manifest
- installer/bootstrap auto-discovers valid `components/` / `artifacts/` adjacent to the installer by default
- if adjacent media is missing, UI/setup must let the owner choose another component/artifact folder or package path and persist/index that source
- local MCP servers should use ecosystem-standard MCPB (`.mcpb`) bundles when distributed as portable local MCP servers; preserve standard MCP/server package metadata (`manifest.json` / `server.json` as applicable)
- non-MCP runtimes such as Node, Git, rust-analyzer and cloudflared use explicit standard upstream artifact types or clearly typed Developer runtime packages with exact version/digest/provenance; do not pretend they are MCP packages
- Developer signed catalog remains the trust/compatibility authority for built-in components

Artifact-first acquisition invariant:
- works before `open_repository`
- owner/model can register an existing absolute file or directory such as Android NDK
- missing/relative path registration fails closed
- Developer-managed component receipts/cache/system probes and portable roots are projected automatically
- resolution order must be: healthy installed receipt/system probe -> exact Artifact Inventory/portable root -> exact Developer cache -> adjacent/selected offline media -> network
- current source is NOT compliant yet: `download_artifact` checks exact cache first, then tries network, and only after network failure falls back to `<instance>/components/bundles`
- Phase 2 must reverse that behavior so offline/inventory artifacts are preferred before network
- if the exact requested version/digest already exists and is healthy, Developer-owned acquisition must not open network at all
- every real download that does occur is registered automatically afterward
- model-facing guidance must require artifact resolution before any network acquisition; do not rely only on model memory

Current component format before Phase 2:
- built-in component assets are Developer-specific `*.tar.gz` bundles
- signed `component-catalog.json` binds version, OS/arch, dependencies/providers/resources, SHA-256 and ECDSA catalog signature
- `OFFLINE-INSTALL.txt` currently tells the owner to manually copy exact `*.tar.gz` bundles into the internal `components/bundles` directory
- Components UI supports marketplace browse/select/install/update/repair/remove, but has no local package/folder picker
- installer does not currently auto-index an adjacent media folder

Contract/codegen/Edge ordering/native dispatch/UI/tests must all be updated coherently.

### Phase 3 — Zero-poll terminal completion delivery
Shrimp ID:
`29ccfc35-da19-4b99-8412-d279a8bde002`

Depends on Phase 2.

Goal:
Prove and, if needed, fix standards-native terminal awareness so a long managed job can settle and the client/model is notified without any polling and without needing to know Developer's custom job mechanism.

Important distinction:
Existing `poll_interval_ms=2000` in task projection is NOT proof of push delivery.

Acceptance must include a true zero-poll test:
1. Tasks-capable MCP client starts a deferred managed execution.
2. After task creation it sends no `tasks/get`, no `manage_execution status`, no `wait`, no `output`, and no equivalent polling.
3. Job reaches completed/failed/cancelled.
4. Client/model receives standards-native terminal notification/result awareness from the MCP Tasks/RPC path.
5. Authoritative durable host_job result remains correct.
6. Disconnect/reconnect does not lose result truth.
7. Non-Tasks clients keep durable acknowledgement-debt/continuity fallback; do not pretend push exists where client protocol cannot receive it.

Inspect at minimum:
- `runner/src/mcp_server.rs`
- patched rmcp task manager
- streamable HTTP server/session notification routing
- Thin Edge pass-through
- host_job terminal state and acknowledgement semantics

Do not mark Phase 3 complete based only on polling tests.

After all three phases:
- run one final broad `cargo xtask check`
- build exactly one final signed Windows-only 8.0.1 candidate
- deploy/install it
- let product migration normalize `runner-d8` / d8 Tunnel safely
- live-test Developer connector
- live-test Browser model control + Google sign-in compatibility
- live-test Artifact Inventory
- live-test zero-poll terminal delivery
- verify repo remains clean and main-only

## Browser/Google acceptance requirement

The owner still cannot sign into Google using the currently installed browser because installed 8.0.0 predates the source fix.

Do not judge the source fix by the current installed browser until a new release containing it is installed.

Final browser acceptance requires both:
1. user can sign into Google in the persistent Developer Chrome profile without the `browser or app may not be secure` block caused by automation/debug launch behavior
2. model can still control/inspect the same browser through chrome-devtools-mcp official attach/autoConnect flow

Do not use the user's default Chrome profile.

## Current connector/provider acceptance already known

The new Developer connector works through:
ChatGPT -> stable Developer Worker -> exact Runner `arsha` -> repository lease -> child MCP.

Previously passed live provider tests:
- LSP
- Octofs
- Terminal
- GitNexus
- Shrimp

Browser provider on the installed 8.0.0 failed because of the old launcher/probe lifecycle. Source 8.0.1 changes this but is not yet installed.

WSL commands themselves previously worked:
- `wsl.exe -d DeveloperWSL --exec uname -s` -> Linux
- `wsl.exe -d DeveloperWSL --exec id -un` -> arsha

This does not authorize WSL/Linux release payload builds. WSL is only an optional execution target.

## Execution and verification policy

Use the Developer connector, not DeveloperV7, unless Developer itself is unavailable.

Before repository work:
- `manage_projects list runner=arsha`
- open `p3b-v7`
- discover tools
- echo the exact lease/work_session on every invoke
- close the lease explicitly at the end

Use:
- Octofs for file reads/edits
- `manage_execution` for builds/tests/packages/long commands
- shell only for short bounded checks
- Shrimp for task authority

Development policy:
- focused tests while implementing
- do not run full signed builds after each edit/phase
- no duplicate downloads if a verified local artifact exists
- Phase 2 is specifically intended to make reuse machine-visible to the model
- one final broad build/install/live gate after Phase 3 only
- do not reduce scope to save time
- do not claim acceptance that was not actually observed

## Repository and runtime safety invariants

- Do not remove installed V7 fallback.
- Do not touch V7 Cloudflare resources.
- Do not resurrect `https://d8.7x0.ir` as stable public identity.
- Product public origin remains `https://developer.7x0.ir`.
- Worker remains product-owned stable Developer identity.
- exact username `arsha` is Runner identity.
- no version-derived Runner/Tunnel names after migration.
- no guessed username aliases.
- no duplicate execution authority.
- host_job remains durable execution truth.
- no second browser authority.
- no second output/log database.
- no secret material in logs, handoff, artifact inventory, or Git.
- no Linux/WSL payload inside Windows release.
- leave Pyright installed.
- current active need is Rust LSP.
- do not start a signed release build until all three new phases pass.

## Start of next chat

1. Read this file.
2. Read live Shrimp and confirm the three task IDs above.
3. Verify `main` is the only local/remote branch and worktree is clean.
4. Start Phase 1 only from current `main`.
5. Complete/verify Phase 1, then Phase 2, then Phase 3 in order.
6. Only after Phase 3 perform the single final Windows-only signed 8.0.1 build/deploy/live acceptance.
