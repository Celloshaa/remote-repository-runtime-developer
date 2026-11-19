# Current verified handoff — Developer 2.4.7

Verified 2026-11-19. This section supersedes the historical handoff preserved below.
Shrimp remains the sole persistent task authority: `.developer/planner/tasks.json`.

- Source used for the signed core update: `6988ed69486ac63a8890d1c4c2f21d2b63085aa8`.
- Installed and serving: Developer **2.4.7**, sparse package **9.0.11.24**.
- Active root: `D:\DeveloperBuild\windows-release\p3b-v7-r24\package-x64`.
- Canonical existing-instance activation completed. Candidate cleared; Desktop shows Online.
- Public UI/MCP: `https://developer.7x0.ir/`; Runner/Tunnel `arsha`; Worker `developer`.
- Contract SHA256: `af840baf51850634e52020b18a0091c8ac2ae902dac522c92e90062c1c432860`; protocol `2026-07-28`.

The two P0 history fixes are complete. Fresh lifecycle headers override stale hydrated state; first open immediately installs current history. Owner Console pages repository-wide Turns across Conversations, keeps evidence lazy, and uses each old Turn's Conversation ID for hydration. Current Turn selection uses repository Turn order, and bounded headers retain only compact continuation state. Original Console layout is preserved. A separate readiness defect requiring a nonexistent runtime health layer was corrected.

Verification: focused Owner regression, 13 repository-history tests, 10 behavioral/activity UI tests, TypeScript noEmit and scoped Rust formatting passed. Real public MCP Inspector verified catalog, Runner diagnosis, doctor, repository open and prompt-only cursor pagination. Managed authenticated Browser verified Online, original Console, current genuine awaiting badge, no superseded false badge, and older pages of 10 unhydrated headers. Installed local history independently verified old-Turn hydration and current identity.

State preserved: 15 repositories, six MCP registrations, settings/proxy, existing credentials and managed Browser profile. Eight selected outdated components and the missing selected TypeScript pack reused verified local 2.4.6 media with **zero downloads**. No selected components remain outdated/missing. Healthy unselected custom Tunnel component was retained. Canonical remote migration committed successfully; owned legacy Worker/ingress retirement was performed by the supported provider, not manual reconfiguration.

Shrimp: **19 completed; 3 pending; none in progress**. Release, Runner inventory, canonical naming, selected-component convergence and EndOfStream acceptance completed from live evidence. Remaining TypeScript LSP acceptance is genuinely incomplete: TS/TSX routing and document symbols work, but push diagnostics remain `availability=pending`, including a deliberate type-error fixture. Do not interpret that as clean diagnostics. Official Cloudflare MCP and top-level GitNexus/LSP surfaces remain explicitly post-release.

Release manifest: `dist/windows/Developer-2.4.7-V8-update.json` (existing-instance core update, not a new full offline installer). Reused media: `dist/windows/Developer-2.4.6-windows-x64`. Existing USB folder was not rebuilt for this scoped patch.

Evidence is in ignored `target/current-final-*.json`, `target/current-owner-history-verified.json`, `target/current-component-convergence.json`, `target/current-typescript-convergence.json`, and focused test logs. These artifacts must not be committed.

---

## Historical handoff — preserved for provenance; superseded above

# HANDOFF_CURRENT.md

## Scope
Continue only on:
- Runner: `arsha`
- Repository: `D:\Developer\Repositories\p3b-v7`
- Current branch: `main`
- Current clean source HEAD observed live: `2138ab31cf99`
- Current live product: Developer 2.4.6
- Public UI: `https://developer.7x0.ir`
- Canonical Worker: `developer`
- Canonical Tunnel for this Runner: `arsha`

This is the canonical handoff for the next chat. Work directly through Developer on this repository. Do not use GitHub as the primary source-work path while Developer is reachable.

## Current live state
Developer 2.4.6 is operational again:
- Runner `arsha` protocol health is HTTP 200.
- Cloudflare Tunnel `arsha` is healthy with active connections.
- Connection UI returned to Online after Retry check.
- `open_repository` succeeds for `p3b-v7`.
- Project doctor: `components_ready=true`, `model_work_ready=true`, `issues=[]`.
- Existing machine-scoped state survived the update:
  - proxy settings/state
  - Tunnel identity/credential
  - two Cloudflare account profiles/primary-fallback authority
  - GitHub owner credential
  - install.json and Vault state
- Do not ask the owner to re-enter or reconfigure any of these.

## What happened during 2.4.6 activation
The final signed 2.4.6 build was produced from source containing the Access migration fix at commit:
`2138ab31cf994d5627602bd1639e7f98189f422d`.

Activation encountered several recovery-only failures:
1. Cloudflare Access policy was temporarily broken during Worker service-token migration.
2. Recovery v3 restored the actual serving Worker `developer`, repaired Runner Access for `runner-arsha.7x0.ir`, removed one same-name orphan token, and preserved proxy/Tunnel/accounts/GitHub/Vault.
3. 2.4.5 -> 2.4.6 contract generation required a private-identity generation bridge.
4. Generation 2.4.6 was ultimately committed.
5. Sparse package identity had to be re-registered in place because Windows refused direct launch after same-version external-location rebuild.
6. Developer 2.4.6 then came up; Runner/Tunnel are now healthy and Online.

Do not repeat this activation path blindly. The next release must explicitly preserve access throughout.

## Verified history architecture — preserve this exactly

### Model-facing history is already correct and token-efficient
This was verified live on Developer 2.4.6, not inferred only from source.

The model history path is a TOP-LEVEL Developer surface:
- `query_history`
- `read_log_item`

Do NOT try to route these through leased `invoke`, and do NOT add them to `runner_owned_catalog()` merely because `invoke(tool=query_history)` returns ToolNotFound. That ToolNotFound is expected for the wrong routing path.

Live proof:
- direct top-level `query_history({scope:"repository", limit:2})` returned exactly 2 unhydrated Turn headers
- `has_more=true`
- a bounded `next_cursor`
- no full logs/artifacts were injected
- the next page crossed from Conversation `14a9f407-...` into older Conversation `46165da7-...`, proving repository-wide cross-Conversation paging works for models

Source invariants already match the desired design:
- repository scope uses cursor pagination
- header page size is bounded to max 10
- default response is Turn headers only
- prompt/log/artifact/final-state evidence is selected lazily
- Turn-specific log/artifact evidence has independent cursors/limits
- `read_log_item` expands one detailed row on demand
- `open_repository` remains a bounded bootstrap and must NOT inject entire repository history

NON-NEGOTIABLE:
- keep model history repository-wide and pageable
- keep all evidence lazy
- do not eagerly inject all historical prompts/logs/artifacts into model context
- do not enlarge `open_repository` into an all-history dump
- do not duplicate top-level `query_history/read_log_item` inside the child invoke catalog

## Live UI verification
The public UI was inspected directly with the Developer-managed Browser at:
`https://developer.7x0.ir`

Verified:
- Connection status = `Online`
- detail = `MCP healthy`
- p3b-v7 active work is visible
- Console route opens successfully

Current live Console behavior:
- shows `1–4 of 4 p3b-v7 turns`
- all 4 visible Turns belong to the same current Conversation `14a9f407-7501-4f29-b5a7-d4d079600b26`
- `Older →` is disabled even though older repository Conversations demonstrably exist and model `query_history` can page them
- therefore Owner Console repository-wide history is still broken

Lazy UI behavior is GOOD and must remain:
- current Turn showed `20 loaded of 23` logs
- `Load 20 older · lazy`
- tool/result details say `detail available · lazy`
- historical Turn bodies say `Show more · lazy`

Do not replace this with eager loading.

## P0 #1 — Owner Console must show one flat repository-wide Turn history across Conversations

Observed live:
- Console currently shows only the current Conversation
- older repository Conversations are missing from the UI
- model `query_history scope=repository` proves the repository history itself is present and pageable

Confirmed source cause:
- UI already calls `readRepositoryHistory(..., { scope: 'repository' })`
- owner API options already model `scope?: 'conversation' | 'repository'`
- backend `OwnerRepositoryHistoryQuery` does NOT include `scope`
- `owner_repository_history(...)` therefore selects one/latest Conversation and calls conversation-scoped `turn_header_page_value(...)`
- the backend silently fails to implement what the Owner UI asks for

Required fix:
1. Add explicit owner-history scope parsing/validation.
2. For `scope=repository`, use repository-wide Turn paging across all Conversations.
3. Keep one newest-first flat Turn list.
4. Keep each Turn's own `conversation_id`.
5. Keep repository-wide cursor semantics across Conversation boundaries.
6. Hydrate a selected historical Turn using that Turn's own Conversation identity.
7. Preserve explicit conversation-scoped history when requested.
8. Preserve lazy prompt/log/artifact loading exactly as it works now.

Focused regression tests:
- seed >=2 Conversations with multiple Turns
- first repository-scope page contains Turns spanning Conversations
- cursor page crosses Conversation boundary
- each header retains correct Conversation ID
- explicit old-Turn hydration uses that Turn's Conversation ID
- conversation-scoped path still works
- no full evidence is eagerly hydrated into header pages

## P0 #2 — transient stale AWAITING MODEL on superseded Turn headers

Backend semantics are already correct:
- starting a new Turn atomically changes older active Turns to `superseded_unfinalized`
- continuation `awaiting_model_continuation` becomes:
  - `state=superseded`
  - `reason=continuation_not_acknowledged`

Live after a full refresh:
- current active Turn correctly shows `AWAITING MODEL` while a tool result awaits model continuation
- completed/superseded prior Turns no longer show the badge

The owner previously observed a superseded Turn still displaying `AWAITING MODEL` before the broader refresh. This is therefore a stale client transition/merge bug, not persisted backend corruption.

Required fix:
- render `AWAITING MODEL` only when the Turn is authoritative active/current AND continuation state is awaiting
- when a new Turn becomes current, refresh/merge repository Turn headers so the previous Turn immediately receives authoritative status + continuation metadata
- newer backend status/continuation metadata must win over stale hydrated client copies
- keep exact `review_of` continuation semantics
- do not add timeout-based clearing
- do not replay tools automatically

Focused regression:
- Turn A gets tool result -> awaiting
- Turn B starts before A acknowledges
- backend A = `superseded_unfinalized`, continuation=`superseded`
- Console immediately removes A's AWAITING MODEL without requiring a manual full refresh
- B is current
- genuine active continuation still renders AWAITING MODEL until exact review/finalization

## Shrimp truth — do not confuse acceptance backlog with missing implementation

Live Shrimp authority was re-read:
- completed: 14
- pending: 6
- in_progress: 2
- blocked: 0

This does NOT mean eight source features are unfinished.

### In progress — acceptance only
- `7f0c9b3b-f3a0-45d1-b527-50d3d5b728e6`
  - Runner inventory acceptance
  - source implementation already exists
- `120e8916-79ce-4dfa-b063-ba8e3f07f5da`
  - canonical Cloudflare naming/migration acceptance
  - source implementation already exists

### Pending acceptance/release bookkeeping
- `49f75dd1-f39a-4b9b-8996-5021cacf8e05` component convergence
- `9f84071f-b39c-4664-af11-083d7dd83d17` TypeScript/TSX LSP acceptance
- `d8a8a65d-c8c1-4026-9bf1-436bb2425288` EndOfStream acceptance
- `a4c16703-7902-4a64-bdd2-6102a7805dd9` 2.4.6 release wrapper / USB-FINAL

### Explicit post-release work — keep OUT of the immediate patch
- `1574e2f5-0f6e-4155-89b0-2c8029f5c950` Official Cloudflare MCP
- `871d8f3e-a58e-40e9-87ea-ddbee4aa0a7d` top-level GitNexus/LSP surfaces

### Important: component convergence is genuinely still open
Live component snapshot:
- catalog version = 2.4.6
- core version = 2.4.6
- supported = true
- `update_count = 9`

Several currently in-use/recommended components report `update_available=true`.

Therefore:
- do NOT falsely mark component convergence complete
- do NOT redownload/rebuild every component during the core patch build
- after the patch is live, update only the actually outdated selected/in-use components once if final convergence is required
- re-read component snapshot and close `49f...` only if acceptance is truly green
- TypeScript acceptance must use a focused actual diagnostic/readiness check, not metadata guesswork

## Fast patch update path — use the existing core-update mechanism

The repository already has the exact fast path the owner wants.

`desktop/packaging/Build-WindowsRelease.ps1` supports:
- `UpdateFromInstallRoot`
- `UpdateFromMediaRoot`

When both are supplied, `coreUpdate=true` and the build becomes:
`mode="existing-instance-core-update"`

Verified core-update behavior:
- validates installed component catalog == supplied existing media catalog
- verifies existing component catalog compatibility with the new core
- preserves existing signed component catalog and channel component authority
- reuses the installed WebView payload
- emits a signed core-update candidate + update manifest
- RETURNS before building a full installer

Most importantly, the entire secondary component packaging block is skipped in coreUpdate mode:
- cloudflared
- Node runtime
- rust-analyzer
- Git runtime
- manifest component downloads
- Octofs
- Terminal
- GitNexus
- Shrimp
- Pyright
- TypeScript
- Browser
- mcpls

Therefore the next current-machine patch MUST use coreUpdate. Do not rebuild or redownload these components just to patch core/UI/Runner behavior.

## Version identity for the next patch

Current authoritative pins:
- product version = `2.4.6`
- package_version = `9.0.10`

The next release must be a real monotonic patch release, expected `2.4.7` unless the build authority proves another value is required.

Also bump package identity monotonically; do NOT reuse `9.0.10` / the same sparse MSIX identity version.

Reason:
- same-version rebuild/re-registration materially contributed to the 2.4.6 sparse identity failure
- a new patch must have a distinct product and package identity

## Staging invariant — never overwrite the currently serving generation

Current 2.4.6 recovery used:
`D:\DeveloperBuild\windows-release\p3b-v7-r0\package-x64`

Do NOT build the next candidate into that path.

The release script currently keys work staging by:
`$SourceSnapshotName-r$PackageRevision`

Therefore the patch must use a fresh unused PackageRevision/staging identity (for example r1 if verified unused) OR first make staging version-aware.

Never overwrite binaries referenced by live `startup.json`.

## No-loss-of-access cutover — required order

Source release-preparation tests already encode the desired safe architecture:
- `CloseApplications=no`
- `RestartApplications=no`
- no pre-copy shutdown
- no overwrite/delete of active core/UI before cutover
- side-by-side versioned release directory
- sparse package registration defers while serving app is in use
- candidate activation occurs BEFORE old-release drain
- old release is drained only after cutover authority moves

Required current-machine sequence:

1. Keep healthy 2.4.6 Runner/Desktop/Tunnel serving throughout source work and build.
2. Fix only the two P0 UI/history bugs above.
3. Run focused source tests only.
4. Commit source while 2.4.6 remains serving.
5. Bump product/package identity monotonically.
6. Build ONE signed `existing-instance-core-update` in a fresh immutable candidate root using:
   - live installed core root as `UpdateFromInstallRoot`
   - exact matching existing 2.4.6 media as `UpdateFromMediaRoot`
7. Do not regenerate or redownload component payloads in this core build.
8. Verify candidate signatures, startup hashes, release metadata and sparse package identity BEFORE any public mutation.
9. Prepare candidate generation side-by-side while 2.4.6 remains serving.
10. Ensure private generation/candidate readiness before Edge reconciliation.
11. Preserve existing Access/service-token authorization during the overlap; do not remove serving credentials early.
12. Reconcile public Edge only after local candidate is ready.
13. Verify candidate public contract.
14. Atomically commit candidate generation.
15. Switch shortcuts/authority.
16. Drain the old Desktop only AFTER successful candidate activation.
17. Finalize exact sparse identity registration for the new package version.
18. Launch candidate Desktop.
19. Verify before declaring success:
   - UI Online / MCP healthy
   - Runner HTTP 200
   - Tunnel `arsha` healthy
   - Worker exact `developer`
   - Console shows flat repository-wide Turns across Conversations
   - Console pagination crosses Conversations
   - lazy evidence still works
   - top-level model `query_history scope=repository` still pages cross-Conversation headers
   - `read_log_item` still works lazily
   - stale AWAITING MODEL transition fixed
20. Only after the new core is online, perform any required selective component convergence.
21. Focused TS/TSX acceptance.
22. Confirm no recurring remote-release EndOfStream regression.
23. Close Shrimp acceptance tasks only from real live evidence.
24. Produce/update final portable/USB media only after installed acceptance is green.

## Credential/network/state invariants
Do NOT:
- re-enter proxy
- recreate Cloudflare accounts
- recreate GitHub credential
- recreate Vault
- replace Tunnel identity
- clean provider resources during cutover
- remove old service token before candidate readiness
- change canonical Worker away from `developer`
- hardcode current machine name into source

Preserve:
- machine-scoped proxy configuration (owner expects current configured proxy behavior to survive upgrades)
- two Cloudflare account profiles
- GitHub credential
- Tunnel `arsha`
- owner state / repository history / Browser profile / Shrimp state

## What the next chat should do first

1. Read this file fully.
2. Open p3b-v7 through Developer on Runner arsha.
3. Confirm live 2.4.6 is still Online BEFORE mutation.
4. Work directly through Developer-native repo tools; do not use GitHub as the primary source path.
5. Re-run one direct top-level `query_history scope=repository` probe to confirm model history remains healthy.
6. Implement ONLY:
   - Owner repository-wide history scope
   - stale AWAITING MODEL transition/header merge fix
7. Preserve all existing lazy evidence behavior.
8. Add focused regressions.
9. Create one compact Shrimp patch-release task if needed; do not duplicate already-completed historical tasks.
10. Build one core-only signed patch update using existing install/media component authority.
11. Side-by-side activate without losing the currently serving 2.4.6 path.
12. Complete selective acceptance/component convergence only after the patch is online.

## Suggested new-chat prompt
فقط با Developer روی `D:\Developer\Repositories\p3b-v7` و Runner `arsha` ادامه بده. ابتدا `HANDOFF_CURRENT.md` را کامل بخوان و آن را تنها handoff فعلی بدان.

Developer 2.4.6 الان Online/MCP healthy است و در هیچ مرحله‌ای نباید دسترسی مدل، Runner یا Tunnel قطع شود.

قبل از تغییر source، مستقیم با top-level `query_history scope=repository` تأیید کن که history مدل مثل الان repository-wide، cursor-paginated و header-only/lazy است. این معماری را تغییر نده و همه history را داخل context تزریق نکن.

فقط دو P0 تاییدشده را اصلاح کن:
1. Owner Console باید یک flat repository-wide Turn history از همه Conversationهای این repo با pagination صحیح نشان دهد، در حالی که prompt/log/artifact details همچنان lazy بمانند.
2. Turn superseded نباید stale `AWAITING MODEL` نشان دهد؛ headerهای قدیمی باید هنگام شروع Turn جدید با authoritative backend state merge/refresh شوند.

از GitHub برای source work استفاده نکن؛ مستقیم از Developer روی repo استفاده کن.

بعد فقط focused tests و یک patch release واقعی جدید بساز. از existing-instance-core-update با `UpdateFromInstallRoot` و `UpdateFromMediaRoot` استفاده کن تا componentهای موجود دوباره build/download نشوند. candidate را در staging/generation تازه بساز و هیچ فایل live 2.4.6 را overwrite نکن. product/package version باید monotonically جلو برود.

2.4.6 را تا زمان verify کامل candidate فعال نگه دار. ابتدا local candidate/signature/startup/generation/sparse identity readiness، بعد Edge reconcile، بعد atomic commit، بعد old Desktop drain. proxy/Cloudflare accounts/GitHub/Vault/Tunnel identity را recreate یا reconfigure نکن.

بعد از online شدن patch، فقط componentهایی را که واقعاً `update_available=true` هستند در صورت نیاز به convergence به‌صورت selective update کن؛ هیچ blanket reinstall/download انجام نده. سپس acceptanceهای Runner inventory، canonical Cloudflare naming، TS/TSX، EndOfStream و component convergence را فقط با evidence واقعی ببند و نسخهٔ نهایی را Online و عملیاتی تحویل بده.
