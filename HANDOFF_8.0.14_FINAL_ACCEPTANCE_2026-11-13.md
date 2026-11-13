# HANDOFF — Developer D8 8.0.14 Final Fix + Fresh-Chat Acceptance
Date: 2026-11-13
Repository: D:\Developer\Repositories\p3b-v7
Runner: arsha
Branch: main
Current HEAD at handoff creation: b626ef11adca15230f9c90ab1cda34f7f892a13b
Shrimp authority task still open: 10713740-f690-4afb-a011-444f19909b0d — 8.0.14 F — In-place updater lifecycle and final installed acceptance

## 0. Read this first

Do not trust chat memory for repository facts. Re-open the registered Project `p3b-v7` on Runner `arsha`, read this handoff from disk, inspect live Shrimp state, live git state, installed /version, process state and current logs before making claims.

Use Developer only for repository/system work on this machine. Preserve user work, repository registrations, credentials and local state. Shrimp is the task authority.

The owner wants a fast agile finish:
- do not run a full suite/build after every small edit;
- use focused tests for the exact changed invariant;
- once source is stable, run one canonical `cargo xtask check`;
- then one signed Windows build/package;
- then one in-place install/update;
- then one consolidated installed acceptance;
- do not create unrelated cleanup work;
- do not remove online UI, do not start Telegram work, do not rewrite the app as a different native product.

## 1. What is already completed and verified

Shrimp completed:
- A — Shrimp Windows path/task-authority recovery.
- B — Runner Memory learning exposure/end-to-end health.
- C — Browser fixed-CDP lifecycle/provider attach source work.
- D — Generic terminal send/execute semantics.
- E — MCP Tasks capability and long-work acceptance.
- G — High-level Browser API and tab ownership isolation.

Task F is still in progress and must remain open until the final installed acceptance is truly green.

Canonical source gate before final signed build was green:
- 311 Runner tests
- 29 Setup tests
- 8 xtask tests
- model-comprehension gate 20/20
- architecture/static gates green

The 8.0.14 signed build from commit `b626ef11adca15230f9c90ab1cda34f7f892a13b` completed successfully.

Final release evidence from that build:
- release: 8.0.14
- channel: V8
- source commit: b626ef11adca15230f9c90ab1cda34f7f892a13b
- source tree: 9dfbcfe4e4fbd735ae58c3261d0059127ff8ec49
- Setup: `dist\windows\DeveloperSetup-D8.exe`
- Setup SHA256: `bd29a17ca938e9efd4cb0e9a26ab40732e50aa4b099cbbb872eaf8bca6e78e88`
- Identity MSIX: `dist\windows\Developer.Identity-8.0.14-V8-x64.msix`
- MSIX SHA256: `ff6390ea47593ce8bdf4cfaaf5d157197a977205df27f0acdb4531999c3b91d4`
- both Authenticode signatures verified Valid
- certificate thumbprint: `ECB51654AC97D9CD02DC636ECC922320065A8B66`

In-place installer acceptance already proved:
- installer exit = 0
- installed root remained `C:\Program Files\Developer D8`
- installed /version = 8.0.14
- installed MCP revision = 2026-07-28
- installed contract SHA256 = `d65cb4f41d40f1244ec28a6920669c1ed13a2dfccedde48dc1ee21679af1a1c3`
- desktop-bootstrap exit = 0
- sparse identity registration exit = 0
- Developer relaunched automatically
- no manual Repair script was required
- registered Project `p3b-v7` reopened successfully after the update
- one main `Developer.exe`
- one main `repository-runner.exe serve --config-dir ...`
- one Runner-owned `cloudflared.exe`
- a transient `repository-runner.exe __windows-shell --windows <repo>` may exist only while a shell call is active; do not miscount that helper as a second Runner service.

Cloudflare Runner diagnosis after relaunch was healthy HTTP 200 and Tunnel healthy.

## 2. CURRENT BLOCKER — do not call 8.0.14 final yet

The installed Browser acceptance found a real false-negative in Runner Browser health detection.

Observed live evidence:
- Chrome was launched by the Runner with the managed persistent profile.
- fixed CDP listener exists at `127.0.0.1:32990`.
- Chrome main process command line includes:
  - `--remote-debugging-port=32990`
  - `--remote-debugging-address=127.0.0.1`
  - managed Developer profile
  - `--no-proxy-server`
- `http://127.0.0.1:32990/json/version` returned valid Chrome 157 CDP data.
- `webSocketDebuggerUrl` was valid and pointed to:
  `ws://127.0.0.1:32990/devtools/browser/<id>`

But `chrome-devtools` provider initialization still failed with:
`BROWSER_CDP_UNHEALTHY: Chrome launcher exited and the Developer profile did not expose fixed endpoint 127.0.0.1:32990 before the startup deadline`

Root cause in source:
`runner/src/windows_release.rs`
`browser_devtools_url(profile)` currently requires `profile/DevToolsActivePort` to exist and contain 32990 before it even accepts the fixed listener.

With an explicitly fixed `--remote-debugging-port=32990`, Chrome may expose a perfectly healthy CDP endpoint without creating the `DevToolsActivePort` file. Therefore the file is not a valid health authority for this architecture.

### Required minimal fix

Keep the same model-facing architecture and fixed port. Do not expose paths/ports to the model.

Change only the internal Browser endpoint health authority so that:
1. primary health proof is the actual fixed loopback CDP endpoint;
2. probe `http://127.0.0.1:32990/json/version`;
3. accept only if it is valid CDP JSON and `webSocketDebuggerUrl` is a `ws://127.0.0.1:32990/devtools/browser/...` endpoint;
4. `DevToolsActivePort` may be treated only as an optional hint/stale artifact, never required;
5. if port 32990 is occupied by something that is not the expected CDP endpoint, fail closed with a precise collision/unhealthy diagnostic;
6. do not launch a second Chrome if the exact healthy endpoint already exists;
7. preserve the existing startup lock and launcher-handoff behavior.

Add focused tests for:
- healthy fixed CDP without DevToolsActivePort;
- invalid/non-CDP listener rejected;
- wrong websocket host/port rejected;
- launcher handoff still waits until deadline;
- persistent profile and fixed 32990 arguments preserved.

After this fix: run only those focused Browser tests first. Do not run the whole suite yet.

## 3. Browser architecture that must remain true

The model must never construct or receive Chrome executable/profile/CDP filesystem details as normal tool arguments.

Public/model-facing Browser behavior:
- use only Developer-provided high-level `chrome-devtools` page tools;
- no model-supplied browser executable path;
- no model-supplied profile/user-data-dir;
- no model-supplied CDP URL/port;
- no `list_pages(all=true)` global escape;
- no model-facing close-browser/kill-all-tabs primitive;
- page visibility/control is Work-Session scoped;
- `select_page` and `close_page` must require exact ownership;
- a session must not close/select another session's or an unowned/pre-existing user tab;
- closing one owned tab must leave Chrome and all unrelated tabs alive.

Chrome executable/profile/CDP resolution stays internal to Runner:
- startup/resource authority first where applicable;
- standard Windows Chrome roots as internal fallback;
- persistent Developer profile;
- fixed loopback CDP 32990.

## 4. Fresh-chat installed acceptance matrix

After the Browser fix is focused-test green, make the source snapshot clean/committed, then run exactly one canonical `cargo xtask check`. If green, build/sign once, install/update once, then perform this installed matrix.

### 4.1 Release / update lifecycle
Verify:
- installed /version is the release being tested;
- MCP revision 2026-07-28;
- installed contract hash matches the newly built artifact;
- signed Setup/MSIX hashes match the release JSON;
- Authenticode Valid;
- upgrade is unattended and does not require Repair;
- `%LOCALAPPDATA%\DeveloperD8\instance` state survives;
- Project registrations survive;
- identity registration succeeds;
- Developer auto-relaunches;
- exactly one main Developer process;
- exactly one main Runner `serve` process;
- exactly one Runner-owned Tunnel process;
- ignore transient `__windows-shell` helper when counting Runner service cardinality.

### 4.2 Browser — test with TWO independent Work Sessions
This is mandatory.

Create/open two independent Work Sessions for the same registered repo, representing two chats/sessions.

Session A:
- discover Browser tools;
- `list_pages` must not expose a global/all flag;
- open one page A;
- list/select/control A.

Session B:
- independently open page B;
- list/select/control B.

Cross-session assertions:
- A cannot select B;
- A cannot close B;
- B cannot select A;
- B cannot close A;
- errors must be ownership/stale-handle style, not global Browser failure;
- A closes A successfully;
- B remains alive and controllable;
- Chrome process remains alive;
- pre-existing/unowned user tabs remain untouched/invisible to the wrong Work Session.

Also verify model-facing Browser tool schemas contain no path/CDP/profile lifecycle inputs.

### 4.3 Browser fresh-start / no-cache behavior
Because the owner explicitly wants a fresh-chat test:
- start from a newly opened Work Session;
- do not reuse a prior Browser provider instance as proof;
- initialize Browser from the new lease;
- verify the provider attaches to the existing healthy managed Chrome instead of spawning conflicting instances;
- verify direct fixed endpoint health using Developer behavior, not by teaching the model raw paths.

### 4.4 Runner Memory / learning
Verify installed behavior:
- search before machine-specific discovery/trial-and-error;
- `runner_memory search` returns bounded snippets;
- explicit `get` returns full record;
- exact-content record-or-update deduplicates;
- explicit ID update preserves ID;
- memory remains Runner-scoped;
- no automatic global scope;
- close/reopen a lease and confirm the stable record persists;
- semantic primary/backup/failover invariants remain source-test green if no safe live failover injection exists.

Do not write noisy transient test data. Use one stable verified machine fact if a write is necessary.

### 4.5 Generic terminal management
Verify `manage_terminal` is not Codex-specific:
- list attachable existing Windows console/ConPTY sessions;
- identify exact terminal_ref/process;
- read;
- send input with `execute=true` exactly once;
- prove stale/wrong refs fail safely;
- no wildcard send;
- no SendKeys/focus hacks;
- examples may include PowerShell/cmd/Codex/other CLI, but architecture must stay generic.

Also keep Developer PTYs separate under terminal MCP tools.

### 4.6 MCP Tasks with MCP Inspector
Use MCP Inspector CLI (2.13.0 was already successfully used) against the actual MCP endpoint.

Verify:
- Inspector `tools/list` succeeds in modern protocol mode;
- Tasks-capable client can start managed execution;
- taskId is durable;
- `tasks/get` returns state/result;
- `subscriptions/listen` path works without requiring model polling loops;
- non-Tasks client is rejected before job creation;
- run one >125s managed job only once in the final installed acceptance and verify completion/reconnect;
- cancellation path works on one disposable managed job.

Do not repeatedly rerun 130-second tests.

### 4.7 Shrimp
Verify:
- Shrimp list/get/update/execute/verify work on Windows repo root without malformed `D:\D:\` or nested legacy planner paths;
- planner authority is only repository `.developer/planner`;
- completed A/B/C/D/E/G remain completed;
- F stays in_progress until this entire handoff matrix is green;
- only then verify/complete F.

### 4.8 Work Session semantics + Activity
Owner expectation:
- one chat/conversation = one Work Session;
- turns/messages within that chat are events/activities under the same Work Session, not new Work Sessions;
- a truly new chat may create a new Work Session;
- another model must not silently reuse an unrelated active repository lease;
- Activity should remain visible in Desktop and online UI;
- Activity is telemetry, not task/output authority;
- do not remove online UI;
- do not start Telegram work;
- verify activities are grouped/nested under the Work Session instead of appearing as unrelated sessions for every turn.

If Activity retention/deletion controls exist in this build, verify bounded cleanup behavior without deleting evidence needed for this acceptance.

### 4.9 Capability taxonomy / lazy loading
Verify fresh lease behavior:
- high-level capability map remains compact;
- detailed child tools remain lazy via `discover_tools`;
- Browser, Runner Memory, Tasks, Terminal, Files, Code Intelligence, Shrimp/task authority, Skills, Projects/Workspaces/Integrations remain reachable;
- do not eager-load every child schema on open_repository.

### 4.10 Remote access / Cloudflare
Verify:
- Runner diagnosis healthy;
- Tunnel healthy after update/restart;
- exactly one live Runner-owned Tunnel process;
- no second business-state authority in Edge;
- Runner remains authority for repository/runtime/memory/execution state;
- Shrimp remains task authority;
- Activity remains telemetry;
- semantic memory text remains Runner-local.

### 4.11 UI / resource smoke
Do a bounded smoke, not an endless stress loop:
- Desktop app opens;
- online UI still works;
- no setup/first-run ceremony after update;
- no repository/config reset;
- normal navigation remains responsive;
- no runaway duplicate Runner/Tunnel/Chrome processes;
- Browser open/close cycle, terminal read/send, Activity read and one managed Task should not create persistent duplicate infrastructure processes.

## 5. Testing discipline

Do not make development slow again.

For the current Browser blocker:
1. inspect live source;
2. patch only the internal CDP health check;
3. run focused Browser tests;
4. if focused tests fail, fix and rerun only those focused tests;
5. once stable, run one `cargo xtask check`;
6. commit clean snapshot;
7. build/sign Windows release once;
8. verify provenance/hashes/signatures;
9. in-place install once using the updater;
10. perform the consolidated installed matrix above;
11. complete Shrimp F only if all required installed checks are green.

If a final installed check finds a real product bug, record it in Shrimp/F before editing. Do not declare final while a blocker is known.

## 6. Important source locations

Browser lifecycle:
- `runner/src/windows_release.rs`
- current problematic function: `browser_devtools_url(profile)`
- startup orchestration: `launch_browser(config_dir, profile)`
- Browser MCP attach: `native_stdio(... server == "browser" ...)`

Browser model-facing ownership/sandbox:
- `runner/src/runtime.rs`

Browser resource resolution/readiness:
- `runner/src/resource_resolver.rs`
- `runner/src/readiness.rs`
- `setup/src/desktop_bootstrap.rs`

Contract:
- `CONTRACT.json`
- generated contract copies must stay synced through `cargo xtask sync`

Updater:
- `desktop/packaging/DeveloperSetup.iss.in`
- `desktop/packaging/Stop-DeveloperForUpdate.ps1`
- `desktop/packaging/Test-ReleasePreparation.ps1`
- `desktop/packaging/Build-WindowsRelease.ps1`

## 7. Do not regress these updater decisions

The updater is now intended to be a true update, not a reset:
- pre-copy shutdown targets the selected D8 install ownership;
- user state is outside install root and must survive;
- bootstrap refreshes install-relative resources;
- sparse identity refreshes after copy;
- explicit Developer relaunch is the single restart authority;
- Inno `RestartApplications=no`;
- no manual Repair step should be needed.

A synthetic shutdown-helper test already proved:
- target install-root process stopped;
- same-name process in another root survived;
- state marker survived;
- helper exited successfully.

## 8. Copy/paste starter prompt for a NEW CHAT

Use this exact prompt in a new chat:

---
@Developer

روی Runner `arsha` ریپوی ثبت‌شده‌ی `p3b-v7` را باز کن. به حافظه‌ی چت قبلی اتکا نکن. اول فایل روت
`HANDOFF_8.0.14_FINAL_ACCEPTANCE_2026-11-13.md`
را کامل بخوان، بعد live git state، Shrimp task authority، installed /version، process state و Runner diagnosis را بررسی کن.

هدف: نسخه‌ی جدید Developer D8 را از یک چت تازه و بدون اتکا به cache قبلی به‌صورت کامل نهایی و acceptance-test کن.

نکته‌ی بسیار مهم: 8.0.14 نصب شده و updater/build/signing عمدتاً سالم است، اما یک blocker Browser در هنداف ثبت شده: fixed CDP روی 127.0.0.1:32990 واقعاً سالم است و /json/version جواب معتبر می‌دهد، ولی Runner هنوز `DevToolsActivePort` را به‌اشتباه authority سلامت می‌داند. اول همین false-negative را با کمترین تغییر داخلی و بدون افشای path/CDP به مدل رفع کن، focused Browser tests را بزن، و فقط بعد از سبزشدن آن یک بار `cargo xtask check` اجرا کن.

فرایند باید سریع و agile باشد:
- بعد از هر تغییر کوچک full test/build نگیر.
- focused test برای همان invariant.
- سپس فقط یک canonical full gate.
- سپس یک build/sign.
- سپس یک in-place install/update.
- سپس یک consolidated installed acceptance.
- هیچ Repair دستی نباید لازم باشد.
- UI آنلاین حذف نشود.
- Telegram شروع نشود.
- اپ به معماری دیگری rewrite نشود.
- Shrimp تنها task authority بماند.
- dirty/user state و repository registrations حفظ شوند.

بعد از fix، تمام matrix هنداف را واقعاً تست کن، مخصوصاً:
1) updater/state preservation + signed provenance،
2) Browser با دو Work Session مستقل و منع cross-session close/select،
3) model-facing Browser کاملاً pathless/high-level،
4) Runner Memory persistence/dedupe/get/search،
5) manage_terminal برای هر console/ConPTY قابل attach نه فقط Codex،
6) MCP Tasks با MCP Inspector شامل non-Tasks rejection، subscriptions/listen، cancel و یک >125s run،
7) Shrimp Windows authority/path correctness،
8) Work Session semantics و Activity grouping،
9) capability taxonomy/lazy loading،
10) Runner/Tunnel process cardinality و Cloudflare health،
11) Desktop + online UI smoke بدون reset/setup دوباره.

توجه: `repository-runner.exe __windows-shell` helper موقت را به‌عنوان Runner سرویس دوم حساب نکن؛ main Runner فقط process با `serve --config-dir ...` است.

تا وقتی همه‌ی acceptanceهای لازم سبز نشده‌اند Task F با ID
`10713740-f690-4afb-a011-444f19909b0d`
را complete نکن.

اگر blocker واقعی پیدا شد، اول در Shrimp/F ثبتش کن، بعد minimal fix و focused verification انجام بده. در پایان فقط وقتی واقعاً green شد، F را verify کن و گزارش نهایی کوتاه با version/hash/commit و نتایج acceptance بده.
---

## 9. Final completion definition

The release is final only when:
- Browser false-negative is fixed and rebuilt into the installed artifact;
- fresh-chat Browser attach works;
- two-Work-Session ownership isolation is proven installed;
- updater remains unattended/state-preserving;
- installed source/release/contract provenance matches the final build;
- Memory/Terminal/Tasks/Shrimp/Activity/Work Session/Cloudflare/UI checks are green;
- no known blocker remains;
- Shrimp F is verified completed.
