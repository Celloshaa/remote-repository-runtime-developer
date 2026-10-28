# Codex Agile, User-Centered UX, Activity Reliability, and Component Lifecycle Research — 2026-10-24

## Binding decisions

1. Codex uses change-scoped incremental verification continuously. It does not postpone all testing to the end, and it does not rebuild/retest the whole product after every small edit.
2. Broad builds, full protocol matrices, installer rebuilds, fresh-machine tests, and end-to-end acceptance run only at coherent milestones or T6, unless an exact change invalidates prior evidence.
3. The product UI is organized around user context: Active work / sessions and repositories. Internal runtime-opening mechanics are not the user's navigation model.
4. The owner must immediately see which active semantic session/chat is working on which repository, its execution target, current task/state, and last activity.
5. Repository selection is context/navigation. Inspecting Overview, Activity, Plan, Runs, or Settings must not require a separate runtime-open ceremony.
6. Secondary/privacy actions such as Hide from model must not sit beside the primary repository selection action.
7. Activity transport failure and Activity schema/data-contract failure are different product states.
8. Cloudflare cannot guarantee any client connection remains open forever. Developer must provide provider-native HA plus graceful reconnect/resume.
9. The selected live Activity transport is SSE/EventSource over the existing Activity authority, with revision/event cursor resume and JSON snapshot recovery. No duplicate event database.
10. The final Setup EXE carries only true Developer core. Secondary capabilities are versioned components/workloads, installable during onboarding and later installable/updateable/removable from the same shared UI.
11. Recommended components are selected by default in onboarding; optional selections can be deselected.
12. Component updates use a signed/versioned compatibility catalog with exact versions and integrity. Never install arbitrary unpinned latest versions.

## 1. Agile verification ladder

The repository engineering-workflow is binding: evidence before mutation, smallest complete change, focused verification, and broader gates only at coherent milestones.

External references:
- Microsoft Azure Well-Architected testing: https://learn.microsoft.com/en-us/azure/well-architected/operational-excellence/testing
- Microsoft Azure testing design guide: https://learn.microsoft.com/en-us/azure/well-architected/design-guides/testing
- Playwright best practices: https://playwright.dev/docs/best-practices

Verification levels:

### Level A — after a small code slice
- run only the narrow formatter/linter/type/contract/unit checks that directly protect the changed boundary;
- use focused Rust/module tests, TypeScript typecheck, LSP diagnostics, or git diff --check as applicable;
- do not run full workspace build, installer build, or unrelated suites.

### Level B — at one Shrimp task boundary
- run focused integration tests crossing the changed task boundary;
- exercise the task's explicit failure/recovery criteria;
- for UI changes, render and operate the changed real user flow.

### Level C — coherent milestone
- broader integration/package checks only when connected tasks form a stable milestone or a high-fan-in contract changed;
- MCP Inspector only for protocol surfaces actually changed;
- UI regression only for affected critical journeys.

### Level D — T6 final release gate
- one final production-like build/package;
- signed DeveloperSetup.exe;
- alternate-drive installation;
- onboarding and remote path;
- representative PowerShell/WSL, Browser and MCP capabilities;
- Activity disconnect/recovery;
- component install/update;
- user-centered UI journeys.

Anti-waste rules:
- never rerun a passed broad test when its covered source/contract has not changed;
- never rebuild installer to validate a local UI-only change;
- never redownload a verified artifact/cache unnecessarily;
- avoid overlapping tests when one stronger focused test already proves the same unchanged boundary;
- inspect interrupted/unknown work before retrying;
- do not rerun completed T1–T4 or completed phases without exact invalidating evidence.

## 2. User-centered information architecture

Current source evidence: ui/src/pages/ManagePage.tsx puts Hide from model / Show to model directly beside primary Open on each repository row. This command hierarchy is too easy to misclick and exposes secondary model-visibility state as a peer of primary navigation.

Professional reference patterns:
- GitHub Desktop keeps Current Repository as a persistent first-class selector: https://docs.github.com/en/desktop/overview/creating-your-first-repository-using-github-desktop
- Windows command-bar guidance separates primary and secondary commands: https://learn.microsoft.com/en-ca/windows/apps/design/controls/command-bar
- Windows contextual commanding guidance: https://learn.microsoft.com/en-us/windows/uwp/design/controls-and-patterns/commanding

Target global shell:
- Home / Active work
- Repositories
- Capabilities
- Connection
- Settings
- Help & diagnostics

### Active work

Home begins with Active sessions when any exist.
Each active semantic session row shows:
- human session title;
- repository name;
- execution target (Native Windows/PowerShell, exact WSL distro, future Native Linux);
- known client/host type;
- current task / next action when available;
- working / waiting / input required / recently completed / interrupted state;
- last activity time;
- running/deferred operation indicator.

With three active ChatGPT conversations, the owner must be able to identify the repository for all three immediately without opening each repository.

Selecting an active session navigates directly to its Activity/detail context. Opaque lease/session identifiers remain diagnostics only.

### Repository selector

A persistent repository selector belongs in the shell/context header on wide layouts and as one obvious selector on narrow layouts.
Order:
1. active/currently used repositories;
2. recent repositories;
3. all local repositories;
4. remote GitHub catalog;
5. search.

Selecting a repository is enough to inspect:
- Overview;
- Activity;
- Plan;
- Runs;
- Settings.

Read-only inspection does not require opening a runtime. Runtime/session creation/reuse occurs only when an action actually requires execution.

### Repository command hierarchy

Primary: select/open repository context.
Secondary actions move to overflow/details/context menu:
- Hide from model / Show to model;
- copy path;
- remove registration;
- advanced diagnostics;
- other uncommon repository actions.

Hide from model must never be adjacent to the primary select/enter action.

## 3. Current Activity failure evidence

Current frontend ui/src/api/activity.ts manually validates ActivitySnapshot and throws the exact owner-observed error: Malformed or mismatched repository Activity response.

It performs strict equality checks between requested repository strings and returned repository/span/checkpoint repository strings, and exact selected-session equality checks.

Current ui/src/app/store.ts loadActivity():
1. reads a JSON snapshot;
2. repeatedly issues a long request with after=revision;
3. maps any exception — network, HTTP, schema mismatch, parse error — to activityConnection=disconnected;
4. recovery is currently only browser online event or manual Refresh.

Therefore the current UI can present a data-contract mismatch as if Cloudflare/network disconnected. This is a product bug.

Current runner/src/activity.rs already has good event-driven primitives: directory events, job events and revision-based long observation. Do not replace that authority.

## 4. Cloudflare reliability and live Activity transport

Official Cloudflare references:
- Tunnel configuration / four connections and HA: https://developers.cloudflare.com/tunnel/configuration/
- Tunnel availability and replicas: https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/configure-tunnels/tunnel-availability/
- TCP connection behavior: https://developers.cloudflare.com/fundamentals/reference/tcp-connections/
- Workers EventSource: https://developers.cloudflare.com/workers/runtime-apis/eventsource/
- Workers streaming: https://developers.cloudflare.com/workers/runtime-apis/streams/

Cloudflare Tunnel already creates four outbound connections across at least two data centers. A single connection/server/data-center loss should not take down the tunnel.

Cloudflare explicitly says it cannot guarantee a connection remains open forever; capacity balancing, maintenance, node restarts and other events can disconnect clients. Developer must gracefully recover rather than promise an impossible permanent connection.

### Selected Activity live design

Use Server-Sent Events / EventSource because Activity is primarily one-way server-to-owner UI.

Architecture:
1. keep a normal typed JSON snapshot endpoint as bootstrap/recovery;
2. add a live text/event-stream endpoint through Edge;
3. stream Activity events/projections from the same Activity authority;
4. every event carries stable event/revision identity;
5. client resumes from last applied revision/event ID after disconnect;
6. if incremental replay is unavailable/stale, fetch one fresh snapshot and continue;
7. keep last known-good Activity visible while reconnecting;
8. distinguish states: live, reconnecting, origin unavailable, unauthorized, data incompatible, history;
9. no second event database;
10. no custom retry scheduler when EventSource native reconnect is enough;
11. add heartbeat only if measured deployed idle behavior demonstrates the need.

Do not add another cloudflared replica by default to hide an application contract bug. Provider-native four-connection HA is already present; replicas require a real higher-availability requirement.

## 5. Activity contract hardening

Do not use raw repository display/path spelling as primary cross-layer identity. The NEW semantic project/session references are the identity; repository paths are context/display metadata.

Use one typed/versioned response contract shared/generated through existing contract tooling where practical. The UI must not maintain a second stricter handwritten schema that can drift silently.

On malformed/incompatible Activity data:
- keep last known-good Activity;
- report data incompatible / refresh required;
- preserve diagnostics;
- do not label transport as disconnected unless transport evidence says it is.

Regression coverage must include the exact current owner-visible failure and plan-unavailable-with-Activity-evidence behavior.

## 6. Functional UI acceptance

Playwright tests must exercise user-visible behavior with roles/labels, not CSS/implementation details.

Required journeys:

### Active work
- Home immediately shows active sessions and their repository association;
- distinguish three simultaneous semantic sessions by title/repo/target/state;
- enter one session, then switch to another.

### Repository context
- select/search a repository without starting execution merely to inspect;
- move Overview -> Activity -> Plan -> Runs -> Settings without another open ceremony;
- switch repository using persistent selector;
- return to active session.

### Command safety
- primary repository select is visually dominant;
- model-visibility action is not adjacent to primary action;
- secondary commands remain discoverable via overflow/details;
- keyboard/focus path works.

### Activity
- live update arrives;
- forced disconnect preserves last-good state and reconnects/resumes;
- resume has no duplicate/gap within supported cursor semantics;
- malformed data shows data-contract state, not fake network disconnect;
- plan failure does not erase Activity evidence.

### Accessibility/responsive
- keyboard-only operation;
- visible focus;
- correct roles/names;
- 1440px and 390px web widths;
- resizable Desktop WebView;
- same shared UI source.

Use one bounded rendered defect pass, batch fixes, then at most one confirmation pass unless a material defect remains.

## 7. Current dependency packaging evidence

Current desktop/packaging/Build-WindowsRelease.ps1 packages Node, Chrome for Testing, MinGit, patched cloudflared, and runtime/node-tools into the Windows artifact.

runtime/node-tools is created with npm ci and currently includes GitNexus 1.6.12, Shrimp task manager, Pyright/LSP, Chrome DevTools MCP and tree-sitter prebuilds.

The current package script explicitly treats capability parity as a package gate. That deterministic proof was useful for T4, but it conflicts with the owner's final commercial requirement for independently updateable secondary capabilities.

## 8. Commercial component/workload lifecycle

Reference pattern: Visual Studio Installer separates workloads and individual components, supports install-while-downloading, Modify later, and Update later.
Official references:
- https://learn.microsoft.com/en-us/visualstudio/install/modify-visual-studio
- https://learn.microsoft.com/en-us/visualstudio/install/install-visual-studio
- https://learn.microsoft.com/en-us/visualstudio/install/use-command-line-parameters-to-install-visual-studio

### Core stays in DeveloperSetup.exe

Bundle only what is genuinely required to launch a functional Developer core and its component/bootstrap experience:
- Desktop host;
- Agent/Runner/core MCP server;
- shared UI;
- secure settings/credential/component manager;
- installer/update/uninstall integration;
- core protocol/local management;
- only runtimes genuinely required by these core binaries.

Do not bundle a runtime merely because an optional capability needs it.

### Recommended components

Onboarding contains a clean Components / Capabilities step. Recommended components are selected by default but can be deselected.

Initial component/workload candidates:
- Repository & Git: reuse compatible system Git, otherwise verified Developer-managed Git;
- Browser automation: controlled Chrome/Chrome for Testing + Chrome DevTools MCP;
- Code intelligence: GitNexus + LSP/Pyright/language adapters;
- Tasks: Shrimp provider;
- Files: Octofs;
- Interactive terminal: mcp-shell-server/node-pty;
- Remote access: cloudflared only when Cloudflare remote access is selected.

Shared dependencies such as Node are installed once when at least one selected component needs them.

### Component acquisition order

1. detect compatible system installation when safe to reuse;
2. else reuse verified Developer cache;
3. else download from authoritative source;
4. verify exact version/hash/signature/integrity;
5. install to a Developer-managed versioned component directory;
6. health-check before activation.

Never overwrite system-managed tools.

### Component catalog authority

One signed/versioned Developer component catalog records:
- component ID and human name;
- workload/category;
- version;
- platform/architecture;
- Developer/protocol compatibility range;
- authoritative source;
- SHA-256/integrity/signature policy;
- dependencies;
- core/recommended/optional classification.

Never use arbitrary package@latest or equivalent in product update logic.

### Settings > Components

Show:
- Installed;
- Update available;
- Provided by system;
- Not installed;
- In use;
- Incompatible/out of support.

Actions:
- Install;
- Update;
- Update all compatible;
- Remove optional;
- view version/source/compatibility;
- where supported, choose system vs Developer-managed implementation.

Updates are staged/versioned and health-checked before activation. Do not replace an active provider process in place. New sessions may use the new component version after activation while already-running provider instances finish on the captured version when safe.

Do not create a general package-manager history database unless a demonstrated rollback invariant requires it.

## 9. Shared UI invariant

All Active work, Repository selector, Activity, Components, Settings and onboarding UI is implemented once under ui/.
Desktop WinUI/WebView2 hosts the same shared build. Online uses the same source/product logic.
No parallel Desktop-only Activity/Repository/Session/Components pages.

## 10. T6 additions

Final acceptance additionally proves:
- active sessions globally visible with repository association;
- three simultaneous semantic sessions distinguishable by title/repo/target;
- no repeated runtime-open ceremony for read-only repository inspection;
- Hide from model not adjacent to primary repository action;
- exact malformed/mismatched Activity regression fixed;
- forced live transport disconnect reconnects/resumes without losing last-good UI state;
- tunnel health and origin/Activity health are correctly distinguished;
- recommended component defaults are owner-editable;
- one optional component is skipped during onboarding and installed later from UI;
- one component update is detected, staged, verified and activated without full app reinstall;
- component system reuses compatible system tools/caches and downloads only missing/incompatible components;
- UI acceptance uses user-visible behavior, accessibility and responsive checks.

## 11. Codex direct implementation evidence — T5 and QA1

The initial independent `.shrimp/tasks.json` was verified byte-for-byte against
SHA256 `95435B5704920BBDBD0C97197140F9244615ED450457BF113AEC19FE3846E6DC`:
36 tasks, 15 completed, 1 in progress, 20 pending. All pre-existing tracked and
untracked files were retained. No production Developer transport was used.

### Release payload audit (T5)

Source: `desktop/packaging/Build-WindowsRelease.ps1`, Desktop project and
WebView2 bootstrapper, `release.toml`, `setup/tooling/package-lock.json`, and
`xtask/src/cloudflared.rs`. This classifies the current payload; it does not
claim the historical MSIX script already implements the final core-only EXE.

| Current payload | Final classification | Acquisition, integrity and reuse boundary |
| --- | --- | --- |
| Desktop host, Agent/Runner, shared `wwwroot`, channel metadata | Core | Build the exact release source; sign owned binaries. Online and Desktop consume `ui/`; no second page tree. |
| Self-contained .NET/Windows App SDK dependencies | Core | Desktop project pins Windows App SDK; restored through normal NuGet mechanisms. Do not substitute arbitrary system DLLs. |
| WebView2 SDK | Build dependency | Pinned project reference; not a second browser installation. |
| WebView2 Evergreen runtime/bootstrapper | Core prerequisite | Existing `EnsureAvailableAsync` detects the system runtime first. Only a missing runtime invokes the Microsoft-signed bootstrapper. Preserve Evergreen servicing semantics. |
| `repository-setup.exe` | Core provisioning helper | Existing provider implementation, with built shared UI/Worker resources. No duplicate Cloudflare engine. |
| Node (Windows and WSL) | Shared component dependency | `release.toml` exact version and nodejs.org versioned archives/SHA256 manifest. COMP1 must detect a supported compatible system Node or reuse the verified cache; one managed version per platform/architecture, shared by selected dependent components. WSL Node is only needed by selected target-dependent providers. |
| MinGit | Recommended: Repository & Git | Exact Git-for-Windows release URL and pinned SHA256. COMP1 may reuse compatible native Windows Git after version/health checks; never overwrite it. Product Git stays host-native for Windows storage. |
| Chrome for Testing | Recommended: Browser | Exact Google versioned archive and pinned SHA256. Preserve a dedicated controlled browser/profile; a personal browser installation/profile is not an interchangeable managed runtime. |
| Chrome DevTools MCP | Browser component | Exact npm package and lockfile integrity; depends on shared Node and the controlled browser. |
| GitNexus | Recommended: Code intelligence | Exact npm package/lockfile integrity, including its native dependencies. System reuse requires matching supported runtime/native ABI and a health check. |
| Pyright, mcpls and language adapters | Recommended: Language intelligence | Pyright npm lockfile; mcpls versioned upstream release assets and checksum. WSL adapter binaries are conditional execution components, not a Linux product release. |
| Shrimp | Recommended: Tasks | Exact npm lockfile integrity plus the existing tracked Zod compatibility patch. Task store remains the existing Shrimp authority. |
| Skills | Capability content | Existing repository-owned content; no separate runtime. Bind selected component requirements without making optional providers core prerequisites. |
| Patched cloudflared | Conditional: Remote access | Existing pinned upstream commit + patch hash + Go version cache key. Stock system cloudflared is not equivalent when Manual proxy requires the reviewed patch. Keep this explicit exception; no proxy daemon or second tunnel engine. |
| Octofs, interactive PTY/node-pty | Optional components (not in current release payload) | CAP2/COMP1 must establish exact supported artifacts and integrity before acquisition. No invented version/source or unpinned `latest`. Native Windows Octofs and target-bound PTY retain separate binding semantics. |
| Windows SDK makeappx/signtool | Build dependencies | Existing system Windows SDK first; otherwise exact NuGet SDK build-tools package. Microsoft Authenticode validation remains. No need to ship build tools to owners. |
| Rust, .NET SDK, Go, pnpm/npm | Build dependencies | Existing pinned toolchain/package mechanisms and caches. They are not installed as owner core requirements merely to build Developer. |
| Manifest/assets/MSIX/AppInstaller/release receipt | Historical packaging outputs | Preserve T4 evidence. SETUP1 supersedes the final artifact with signed `DeveloperSetup.exe` and required external identity; no MSIX-owned custom install location claim. |

`Build-WindowsRelease.ps1 -BuildRoot` (or `DEVELOPER_BUILD_ROOT`) now controls
future release staging, MSBuild intermediates, download, Chrome and SDK caches.
Default is `D:\DeveloperBuild` when D: exists, otherwise the established local
build root. Existing legacy download/Chrome/SDK caches remain readable; no
cache/state/WindowsApps relocation occurs. The historical cloudflared builder
still owns its existing keyed cache; changing that independent builder is not
required to reuse its already-built pinned artifact. Cargo/NuGet/npm retain
their standard cache controls. The historical script defaults to x64 only.

Downloads with a known hash validate staged/cache/downloaded bytes before use;
the existing per-component version, checksum and signer gates remain in place.
Cache corruption fails explicitly and retains evidence. It does not silently
trigger a replacement download. COMP1 still owns the single signed component
catalog, installed receipts, system detection and staged activation; this audit
does not introduce a second catalog or claim those features are implemented.

Focused direct verification:

```powershell
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File desktop/packaging/Test-ReleasePreparation.ps1
```

PASS on Windows PowerShell 5.1: actual release script parses; one missing
artifact acquisition; repeated preparation with valid staged, persistent and
legacy cache causes no further download; corrupt cached and downloaded bytes
are rejected before activation. The test extracts actual helper ASTs, uses
isolated temporary fixtures and intercepts curl: zero network, signing or build.
This is helper-boundary proof, not final package/install acceptance.

GitNexus `impact` for Download/Chrome-For-Testing/Sdk-Tool returned UNKNOWN
(PowerShell helpers absent from the index). Direct source search confirmed
their callers in the release script. This is an explicit graph coverage gap,
not evidence of zero risk.

### Change-scoped verification matrix (QA1)

| Boundary changed | Level A | Level B / milestone escalation |
| --- | --- | --- |
| Release cache/path helpers (T5) | PowerShell parser + helper behavior test above | Acquisition, repeated cache reuse, corruption; no package rebuild |
| Semantic sessions/target mutation (MCP1) | Focused contract, stale-ref and target-persistence tests | Direct standalone MCP initialize/list/call and target-transition boundary; preserve captured jobs |
| Provider lifecycle/deferred work | Focused lazy-start, isolation, captured-version and cancellation tests | Only affected MCP Tasks/provider integration scenarios |
| Activity capture/bootstrap/live transport | Focused schema/identity/cursor and transport-state tests | Render live update, disconnect/resume, malformed update and Plan-unavailable journeys |
| Repository/shared UI (UX1/REPO1) | UI typecheck plus affected behavior tests | One bounded rendered pass at 1440px/390px, batch fixes, one confirmation unless a real defect remains |
| Component acquisition (COMP1) | Catalog/integrity/dependency/activation tests | Skip then install one optional component; stage/activate a compatible update via shared UI |
| Installer (SETUP1) | Script/compiler checks at installer boundary | Focused destination/identity/update/uninstall checks; coherent final package at T6 |
| Final release (T6) | Reuse valid prerequisite evidence | One complete signed EXE/fresh-machine/alternate-drive/protocol/browser/PowerShell/WSL/UI acceptance; then Phase 12 closure |

Before an expensive check, record which source/contract changed since its last
pass and whether that invalidates the evidence. Inspect existing process/output
before resuming interrupted work. Reuse verified artifacts and standard caches.
Do not rerun overlapping gates that protect unchanged boundaries.

For T5, the full Rust/Edge/UI suites, Desktop compilation, T1–T4, MSIX packaging,
installer rebuild and fresh-machine acceptance were explicitly skipped: only
the release preparation helper boundary changed. No provider, protocol, UI,
installed runtime or credential source changed. Final core-only packaging and
live acceptance remain OPEN under COMP1/SETUP1/T6.

### Portable transport fast path (NET1)

Routine `/connection` and authenticated Desktop `/connection-machine` refreshes
now probe the actual Runner path without Cloudflare control-plane requests.
`?diagnostics=tunnel` explicitly opts into the existing provider diagnostic;
existing `diagnose_runner`/`get_logs` continue to own deep diagnosis. No health
cache, new service, retry scheduler, heartbeat or replica was added.

The ordinary MCP forward preserves raw request/response bodies, MCP extension
parameter headers, trace context and request correlation headers. Access service
authentication remains the downstream boundary; public bearer credentials and
provider cookies are not relayed. The existing JSON-RPC request ID is captured
from rmcp's request context into the existing Activity span/journal, alongside
its existing session/span identities. Task-local scoping lasts only for the
dispatch future and separates concurrent calls; it is not a second session or
event store. Legacy journal records have no request ID and remain readable.

Focused evidence:

- `connection-boundary.test.ts` + `connection-health.test.ts`: 10 passed.
  Instrumented three ordinary calls produce exactly three Runner forwards and
  zero other fetches, preserving body/extension/correlation bytes. Routine owner
  and machine health refreshes produce zero Cloudflare API calls. Explicit deep
  diagnosis observes two provider reads and correctly reports unhealthy MCP on
  HTTP 502 even when the tunnel is Healthy.
- Edge `tsc --noEmit`: passed using installed dependencies, zero downloads.
- `cargo test -p repository-runner activity::correlation_tests --offline`:
  4 passed; concurrent request-ID separation and legacy record decoding covered.
  An initial test compile failed because rmcp RequestId is an explicit enum,
  not From<&str>; corrected to the SDK's String variant before the passing run.
- `activity::tests::private_replay_terminal_and_redaction`: 1 passed, protecting
  the changed journal serialization boundary separately from request scoping.
- The copied local GitNexus index identifies another checkout, and its update
  correctly refused with storage state `foreign`. It was preserved. Standard
  external index storage under `/tmp/developer-214-runtime-efficiency-gitnexus`
  now binds alias `developer-214-runtime-efficiency` to this exact checkout.
  Direct GitNexus `detect_changes(scope=all)` reports 742 changed symbols across
  63 tracked files, 381 affected processes, CRITICAL aggregate risk,
  `partial=false`, `truncated=false`. This includes the owner's pre-existing
  program changes; it does not attribute them all to NET1 or call the tree low
  risk. Raw structured evidence: `/tmp/developer-net1-graph-result.json`.
- Manual proxy's existing source boundary remains unchanged:
  `network::tunnel_edge_proxy` returns None unless Manual mode is selected;
  Agent sets `TUNNEL_EDGE_PROXY` only for Some(proxy). No proxy/provider rebuild
  is justified for these unchanged sources.

Decision: keep the existing portable HTTPS Edge-to-Runner path. The owner
requires multiple MCP hosts and no extra cloud dependency is necessary to meet
the tested forwarding boundary. Secure MCP Tunnel and Workers VPC are not
added: no measured benefit justifies another integration in this release.
[Cloudflare's current VPC overview](https://developers.cloudflare.com/workers-vpc/)
marks the product Beta and describes bindings to private services/networks.
[Cloudflare Tunnel configuration](https://developers.cloudflare.com/tunnel/configuration/)
documents provider-native multiple connections; that availability does not
establish origin application health. These are provider architecture facts,
not evidence that this checkout is deployed or ready for release.

No production endpoint, credential or infrastructure was invoked or changed.
Installed Desktop/public-path/live Activity acceptance remains under T6.

### MCP1 implementation boundary — semantic work sessions

The public generated contract now exposes `start_session`, `find_capabilities`, `call_session_tool`, `set_execution_environment`, and `end_session`; the three old repository/lease entrypoints are absent from public discovery. Internal runtime reuse and project execution settings remain the existing authorities. Concurrent titled contexts share their repository runtime but journal independently in Activity. Target mutation requires explicit owner intent, invalidates prior repository contexts, returns a replacement reference and leaves durable jobs running. All four owner-fixed annotation values remain unchanged. Desktop and Online use the shared UI client and session-reference header.

Focused evidence: semantic-session integration 2/2; Activity correlation 4/4; SDK catalog/Tasks 7/7; Edge protocol/connection boundary 14/14 plus final protocol 9/9 including unknown-Runner mismatch; Edge/UI TypeScript checks; generated contract sync; diff whitespace. Real cached Inspector 2.11.0 against an isolated newly built debug Runner passed public catalog plus eight lifecycle calls (start/find/report/target transition/stale rejection/replacement/end/closed rejection). Rendered shared UI behavior passed at 1440px and 390px using cached Chromium and fixture owner transport. Logs: `/tmp/developer-mcp1-session-tests.log`, `/tmp/developer-mcp1-mcp-tests.log`, `/tmp/developer-mcp1-edge-tests.log`, `/tmp/developer-mcp1-edge-final-tests.log`, `/tmp/developer-mcp1-inspector-tools.json`, `/tmp/developer-mcp1-inspector-call-{1..8}.json`, `/tmp/developer-mcp1-inspector-test.log`, `/tmp/developer-mcp1-ui-test.log`. Both managed verification servers were stopped.

Limits: generic-host/native isolated acceptance is observed; fresh ChatGPT, Windows PowerShell/WSL transitions and Desktop host build remain final T6 acceptance. Provider startup isolation is MCP2, active-session presentation is OBS/UX, and the rendered existing repository flow still has runtime-first wording until UX1. No installer, production runtime, deployment or completed T1–T4 gate was rerun. Inspector CLI flag-validation failures and its expected nonzero tool-error exit were preserved separately before correcting the harness. Final Edge fixture failures (missing tsx, RUNNERS shape and wrong error-envelope expectation) are preserved; the corrected test uses the existing esbuild toolchain and asserts the actual semantic mismatch result.

### MCP2 implementation boundary — lazy, isolated provider activation

Runtime construction now retains native capabilities and a configured provider directory without invoking child MCPs or GitNexus/readiness probes. Directory search reads compact provider cards. Exact provider selection/tool use initializes only that provider through the existing stdio/HTTP transport; a provider-local lock deduplicates startup. Startup/list-tools and missing configured-tool failures mark that provider unavailable without closing siblings. Request cancellation interrupts startup/lock waiting and leaves the provider unstarted; no retry scheduler, supervisor, arbitrary production timeout or new database was added. Instances remain repository-bound until MCP4 removes membership semantics; one global definition with internal contextual instances is its next boundary.

Evidence: `cargo test --offline -p repository-runner core::` passed 30 tests and `semantic_session::tests` passed 2, logs `/tmp/developer-mcp2-runtime-boundary.log` and `/tmp/developer-mcp2-session-boundary.log`. New tests use real isolated stdio MCP fixture processes: no startup on directory/native discovery, exact provider only, provider reuse, missing executable, malformed tools/list, healthy siblings after failure, and cancellation of a hanging initialization while native/another provider finish. Existing compact/exact-schema discovery and shell cancellation contracts pass. The wider core boundary caught missing durable-job instructions introduced by MCP1; those instructions were restored in CONTRACT and regenerated, rather than weakening the test. Raw initial compile and instruction-regression outputs were retained separately. No GUI code, Windows package or production deployment changed; no installer/Inspector rerun was needed for this internal provider slice.

### MCP4 implementation boundary — Runner-global provider definitions

Removed ProjectConfig.servers, default_servers, public manage_projects.set_server and the owner/UI set-default-mcp operation. Each definition now owns one Runner-wide enabled flag. The explicit one-time migration unions historical repository/default membership, preserves explicit enabled flags, definitions, arguments, credential references, repository settings and targets, and atomically persists only after validation. Invalid legacy input remains untouched. Recovery consumes the same migration; explicit reset still preserves parseable repository registrations. Release reconciliation preserves captured provider enablement. No separate registry/database was introduced. Repository-bound process instances remain internal to the existing runtime and receive the corresponding canonical repository and existing execution target.

Owner inventory and provider add/edit/enable/disable/remove work without selecting or starting a repository; explicit live tests require repository context. Routine inventory now reports configured/not-probed and does not automatically run GitNexus/provider readiness probes. Shared UI clearly states Runner scope, removes repository/default MCP controls, supports empty-repository configuration, and preserves independent Skill applicability. Active contexts retain captured provider instances; applying changed provider settings to the same repository currently requires ending its active work contexts before creating the replacement runtime. UI states that boundary rather than claiming immediate replacement.

Focused evidence: 30 core tests; 2 global-provider tests (migration integrity/idempotence/error preservation and real stdio working-directory isolation for two repositories with one definition); 4 owner lifecycle/redaction tests; 1 repository-free owner inventory/configuration contract test; 2 semantic-session tests; 1 SDK public catalog/annotation test. Logs `/tmp/developer-mcp4-{core-tests,global-provider-tests,lifecycle-tests,inventory-tests,session-tests,public-catalog-tests}.log`. Runner cargo check, shared UI/Edge TypeScript checks, generated contract sync and diff whitespace pass. Cached Playwright/Chromium exercised Runner-wide disable via keyboard, enable, add without repository, and missing-context test feedback at 1440px/390px. One batched inspection and one confirmation pass; final screenshots `/tmp/developer-mcp4-ui-{1440,390}.png`, log `/tmp/developer-mcp4-ui-test.log`. Managed UI server stopped. Schema-related initial fixture compile errors were retained at `/tmp/developer-mcp4-test-schema-compile-errors.log`.

Current graph milestone: copied index preserved; external current-checkout index has 7,982 nodes/18,951 edges. All pre-edit HIGH/CRITICAL warnings were reported, UNKNOWN constructor/test references were confirmed in current source. detect_changes(scope=all) covers the entire dirty baseline, including owner work: 1,278 changed symbols, 68 tracked files, 439 processes, aggregate critical risk. The standard 1,000-symbol listing truncated; a read-only rerun removed only that listing window in memory, preserving installed tool/index/diff/risk logic, yielding all 1,278 symbols with partial=false and truncated=false. Tool source SHA256 c421d9cfd6af419ee3ad210a27f1158385a35f73f22cd2aeafc49ca3cd3ec506. Full results `/tmp/developer-mcp4-graph-result-complete.json`; provenance `/tmp/developer-mcp4-graph-summary-complete.log`. This is impact coverage, not release acceptance or a clean-worktree claim. All 270 initially inventoried files still exist; only the authorized implementation files and task/evidence records changed since that snapshot.

Windows/WSL live execution, actual Desktop host UI, fresh external client and signed installer remain T6. No installer/package rebuild, production endpoint, Cloudflare credential or completed historical Phase/T1–T4 gate was used.
