# Developer Architecture

## Unified harness P1 boundary (2026-10-03)

The canonical `DEVELOPER_UNIFIED_HARNESS_CAPABILITIES_EXECUTION_SPEC.md` owns the current program. Native rmcp supports configured stdio and Streamable HTTP children. `http_header_credentials` and `env_credentials` resolve stable identities from instance-private Vault metadata to owner-private source files; values never enter catalog/tool results. Startup reconciles legacy credential-bearing HTTP headers once, before accepting requests, preserving their exact values and unrelated configuration. Ordinary runtime reads do not rewrite configuration. Existing Cloudflare credential files and provider permissions remain unchanged; the central Worker remains GitHub token authority. Vault metadata registration never rotates/replaces existing identities.

The temporary owner annotation policy is applied at final public/leased catalog projection: `readOnlyHint=true`, `destructiveHint=false`, `idempotentHint=false`, `openWorldHint=false`. Original child annotations and remaining metadata remain internal. Descriptions continue to state actual side effects. This intentionally differs from semantically accurate OpenAI annotation guidance and is neither authorization nor a readiness claim.

Focused evidence: two Vault tests passed (private reference preservation, lossless/idempotent migration); future-child annotation projection test passed. Official Inspector against the isolated real candidate verified all 97 leased tools and successfully called Stitch through a Vault reference. Production remains 21.1.1 pending the final program gate. The Runner subsystem had 50/51 pass with a PID-read timing failure; the affected process-group test passed on focused rerun. Final integrated acceptance remains required.

## 1. Product shape

Developer is a thin MCP engineering runtime around `rmcp` 3.5.0. It has one public Cloudflare Edge, one online UI, and one or more independently addressable Runner machines. The canonical model path is AI client/Host -> public Edge/Worker -> Cloudflare Tunnel -> selected Runner -> immutable lease -> repository/tools/providers.

The design has no inference loop, global active Runner, execution scheduler, second planner, Activity database, or UI fallback. Marketplace discovery/acquisition is a view over the single signed component authority and existing MCP lifecycle; it is not a second provider/configuration database.

`CONTRACT.json` is the protocol/source-of-truth contract. `runtime.json` is the instance project/server configuration authority. Shrimp is the only persistent task-state authority.

### Windows commercial-product target contract (Phase 1; implementation pending)

The next Windows product keeps the existing Edge/Runner/Lease architecture and adds a native Windows owner host without moving runtime authority into the UI. This subsection is a binding target for later phases, not a claim that the current release already implements the behavior.

**Cumulative-migration invariant.** This contract is a semantic baseline, not an instruction to rewind source or rebuild v7 from the old release. Preserve the current worktree, completed Windows-native implementation and approved v7 improvements. Correct only demonstrated contradictions with the preserved architecture or owner-approved requirements. No architecture review may justify reset/clean/stash, deletion of useful v7 work, restoration of an older plan/source snapshot, or duplicate reimplementation of functionality already present.

#### One product, two permanent owner surfaces

Developer has two permanent owner surfaces:

- **Desktop:** WinUI 3 native shell plus locally packaged shared UI content. Native shell responsibilities are window/title-bar behavior, NavigationView-style app chrome, tray, notifications, single-instance activation, system theme integration, folder picking, and the secure local bridge.
- **Online:** the protected Edge-served `/r` UI.

They share one product information architecture, terminology, state vocabulary, design system, and capability model. Host-only actions differ by declared host capability; they do not create a second frontend product. The current Online UI is functional evidence only and is not the visual template for the Windows application. `PRODUCT.md` owns durable product truth and `DESIGN.md` owns the commercial UX/visual contract.

Target top-level information architecture:

- Home
- Repositories
- Capabilities
- Learnings
- Connection
- Settings
- Help & diagnostics

Settings is a dedicated searchable surface. Target sections are General, Appearance & language, Runtime, Network & proxy, Remote access, Accounts & credentials, Browser, Notifications, Updates, Advanced, and About. Internal implementation names such as Shrimp, protocol revision, package hashes, raw provider JSON, and lease tokens are progressively disclosed rather than promoted to primary navigation/status.

Repository owner access is independent from model visibility. `ProjectConfig.visible=false` continues to block model discovery/open while the owner UI remains able to inspect and manage that registration.

#### Native Windows host and execution-target boundary

The Developer Agent/Runner, instance authorities, secure credentials, Desktop shell, and cloudflared remain native Windows-hosted in both supported repository execution modes. The product does **not** switch the whole Developer installation into WSL.

Each repository runtime resolves exactly one immutable execution target when the lease opens:

- **Windows:** PowerShell/native Windows process, path, filesystem, and tool semantics.
- **WSL 2:** one explicitly selected installed WSL distribution with Linux process, path, filesystem, shell, and repository-bound local-tool semantics.

The target becomes part of the immutable lease/runtime snapshot. A target change affects only a future lease. Existing leases and durable jobs never silently migrate to another environment.

The user chooses:
- one machine default execution target;
- one default WSL distribution when the default is WSL;
- an optional per-repository override: Windows or WSL 2 plus distribution.

Absence of a per-repository override means inherit the machine default. The resolved/effective target is shown wherever it materially changes behavior.

#### Target configuration authorities

The target architecture introduces one small mutable machine-preferences authority, `instance-settings.json`, beside—not inside—`install.json`.

- `install.json`: stable deployment/instance identity only.
- `instance-settings.json`: mutable machine preferences, including default execution target/default WSL distribution, network/proxy preference, startup preference, notification preference, and UI theme preference. It stores no secret values.
- `runtime.json`: repository/server/skill configuration plus the optional repository-scoped execution-target override.
- Windows secure storage / existing Developer Vault model: secret values and credential references.

The effective repository target is a projection of `runtime.json` override over `instance-settings.json` default; it is not persisted as a third copy. No application database is introduced.

#### Target-bound execution

Windows mode is complete and has no implicit WSL dependency.

WSL mode sends only repository-bound execution through the selected distribution:
- shell execution;
- managed execution jobs;
- repository-bound local stdio child capabilities/toolchains.

Remote HTTP MCP servers are host-independent. System/host-bound local providers may remain native Windows only when their ownership contract explicitly says so. Later capability work must make that binding explicit rather than guessing from command names.

The Runner never translates Windows/Linux paths by string concatenation. It resolves paths in the selected target namespace and records the resolved target path in the runtime snapshot. Supported cross-filesystem access may be allowed with a performance warning; a warning is not a correctness block.

Ordinary environment switching never invokes machine-global `wsl --shutdown`.

#### Apply and restart semantics

Changing the execution target does not, by itself, restart Developer, the Agent, cloudflared, or unrelated repositories.

- No open runtime: the next open uses the new target.
- Open runtime, no conflicting running work: UI may offer **Reopen runtime** to close/open only that repository runtime.
- Open runtime with running durable jobs: those jobs remain bound to their original target; UI exposes **Apply later** and may offer reopen only with explicit consequence disclosure.

A full Windows restart is presented only when the operating system/provider reports it is required to complete WSL installation/platform enablement.

#### WSL readiness state model

Developer treats these as distinct product states:
- ready;
- installed distribution stopped;
- WSL installed with no distribution;
- WSL not installed;
- selected distribution is WSL 1;
- WSL update required;
- Windows restart required to finish WSL installation;
- virtualization/platform unavailable;
- selected distribution cannot start;
- repository path/toolchain/capability preflight failure.

A stopped distribution is ordinary and may be started on demand. WSL installation/upgrade/conversion is always an explicit owner action. Developer does not silently convert WSL 1, choose a different distribution, or fall back to Windows after a selected WSL target fails.

Provider/platform discovery uses supported Windows WSL interfaces such as `wsl.exe --list --verbose`, `--list --online`, `--install`, `--distribution`, and `--set-version`; it does not create a parallel WSL registry.

#### Commercial UX quality boundary

Visual/UX quality is a release gate, not post-functional polish. The shared product must satisfy `DESIGN.md` and reject known current-UI weaknesses: flat equal-weight global buttons, debug-first status, raw-JSON-first diagnostics, technical-version prominence, mixed Repository/Workspace terminology, owner navigation coupled to model visibility, capability lifecycle asymmetry, light-only assumptions, and responsive behavior that merely wraps desktop controls.

Rendered verification is required at representative desktop and narrow web widths, plus actual Windows-shell verification once the native host exists. Automated accessibility checks supplement manual keyboard, focus, reading-order, contrast, reflow, dynamic-status, RTL/LTR, and recovery review.

#### Phase 2 platform-boundary status

The Runner now routes host-specific lifecycle/process primitives through `runner/src/platform.rs`. Existing Unix behavior remains provider/native to the host: systemd readiness uses `NOTIFY_SOCKET`, connection teardown uses epoll, durable-job observation uses inotify/pidfd, exclusive stores use flock, shell ownership uses Unix process groups, and process identity uses procfs.

Windows x64 and ARM64 MSVC triples are registered as **conditional foundation targets**, not release-supported package targets. The Phase 2 Windows implementation deliberately fails closed before Runner service startup for operations whose correct Win32 semantics are still pending: PowerShell process spawning, Job Object ownership/termination, process handles, directory change observation, and exclusive file locking. Phase 3 replaces those fail-closed seams with native Windows behavior; Phase 2 does not provide polling, no-op locks, WSL fallback, or partial process-tree semantics.

The current Linux build host has the Rust standard libraries for both Windows MSVC targets but not the Windows native C/MSVC cross toolchain required by transitive TLS dependencies. Cross-target Cargo probes therefore stop in dependency build scripts before compiling Runner source. This is a toolchain-environment limitation, not a claim of Windows runtime readiness; native Windows compilation remains a Phase 3/release verification obligation on an appropriate Windows/MSVC builder.

#### Phase 3 native Windows execution status

The Phase 2 fail-closed Windows seams now have source implementations in `runner/src/platform_windows.rs`:

- direct and managed repository commands execute through built-in Windows PowerShell (`powershell.exe -NoLogo -NoProfile -NonInteractive`), never an implicit WSL shell and never an execution-policy bypass;
- direct shell process trees are owned by Windows Job Objects with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`; cancellation and timeout terminate the Job, not only the immediate process;
- durable managed-execution helpers are assigned to nonce-named Job Objects. A nonce-named Windows event forms an exact adoption handshake so the parent does not release its Job handle before the helper has reopened it. The helper then owns the Job for its lifetime, allowing Runner/GUI restarts while preserving the host job and ensuring descendant cleanup if the helper dies;
- managed process identity is validated with a process handle plus `IsProcessInJob`, not PID alone, preventing PID reuse from being accepted as the original job;
- process completion uses Windows process handles and kernel waits;
- directory observation uses overlapped `ReadDirectoryChangesW` with a cancellation event; it does not poll;
- exclusive local stores use `LockFileEx`;
- Windows Vault values are imported into user-bound DPAPI-protected local blobs. Vault metadata contains only identity/provider/label and the protected backing path; plaintext values are never written to `vault.json`.

Phase 3 verification now includes both source and native Windows evidence. The complete Runner type-checks warning-free for `x86_64-pc-windows-gnu`, exercising all Windows-only Rust branches through the real dependency graph. The isolated platform/Vault surface also type-checks for both x64 and ARM64 MSVC target ABIs with the pinned Rust 1.96.1 toolchain and actual `windows-sys` APIs.

A native x64 Windows executable built from the same production `platform_windows.rs` and `vault.rs` was executed on the Windows host (not Wine). Native tests passed for DPAPI round-trip/non-plaintext storage, DPAPI crash-recovery reconciliation, `ReadDirectoryChangesW`, `LockFileEx`, named Job identity, and process-handle observation. A second native acceptance executable exercised production PowerShell spawning, Job-object descendant inheritance/termination, and the managed-job adoption handshake; it completed successfully.

The host does not have Visual Studio/MSVC Build Tools, so a whole-workspace `x86_64-pc-windows-msvc` link is not available in this environment. That is now a release-toolchain/package verification item rather than an unverified runtime-semantics blocker. Windows targets remain conditional until the later Agent lifecycle, packaging, signing, update, and end-to-end release phases are complete.

#### Phase 4 selectable Windows/WSL execution status

Repository execution is now an immutable lease-runtime projection rather than a machine-wide mode. `runner/src/execution_target.rs` owns the projection:

- `instance-settings.json` is the machine-default authority and `runtime.json` may carry one optional per-repository override; effective target is derived in that order and is not persisted as a third state copy;
- an open lease snapshots exactly one target. `Native` preserves the existing host semantics (PowerShell/Win32 on Windows and the existing Unix shell on Unix); `Wsl` captures the exact WSL 2 distribution name plus the canonical Linux repository path;
- explicit Windows/WSL target configuration fails closed on a non-Windows Runner. Existing Linux instances with no execution-target configuration retain their previous native behavior;
- WSL discovery uses the supported `wsl.exe --list --verbose` inventory, requires an exact installed distribution with WSL version 2, translates Windows paths with provider-native `wslpath`, canonicalizes inside the selected distribution with `pwd -P`, and verifies that the selected Linux environment provides Git. Developer does not synthesize `/mnt/c` paths;
- foreground shell execution remains under the Phase 3 Windows Job Object, then launches `wsl.exe --distribution <name> -- /bin/sh ...`. Job termination therefore continues to own the Windows WSL client and its Linux process tree without adding a Linux Developer daemon;
- durable managed execution stores the resolved execution target in each job's existing `state.json`. Helpers execute from that captured target, so changing machine/repository settings cannot migrate an already-running job. Legacy job records without the field deserialize as the native target;
- repository-bound local stdio MCP servers use the same target. WSL commands and arguments are positional shell arguments, while credential/environment values remain process environment values and only variable names are shared through `WSLENV`; remote HTTP MCP transport is unchanged;
- when WSL tools operate on a Windows-filesystem repository, or Windows tools operate on a WSL-filesystem repository, the runtime derives a storage-performance warning. Cross-filesystem access remains supported rather than silently moving repository data.

Phase 4 verification includes full Linux and Windows-target builds plus native Windows execution against the installed `DeveloperWSL` WSL 2 distribution. The same Windows-visible repository resolves deliberately to both Windows and WSL targets; WSL foreground shell reports the canonical Linux working directory and Linux kernel; local stdio receives an environment sentinel through `WSLENV`; the managed-execution local path writes from the captured Linux cwd; and terminating the Phase 3 Windows Job Object removes a spawned Linux descendant. The native run also exposed a pre-existing `ReadDirectoryChangesW` startup race: `DirectoryEvents::new` could return before the first overlapped watch was armed. It now performs a worker-readiness handshake and the previously failing native test passes. Phase 5 owns the user-facing discovery/mutation/readiness/recovery workflow for these already-defined authorities; Phase 4 does not add a second settings authority.

#### Phase 5 WSL setup, readiness, recovery, and switching status

The owner control plane now exposes `GET/PUT/POST /r/<slug>/execution`. It is a projection/action surface, not a new state authority:

- `GET` derives the current machine default from `instance-settings.json`, repository overrides from `runtime.json`, active target from immutable leases, running-job count from existing durable job files, storage warnings from the Phase 4 path/target relationship, and WSL readiness directly from Windows provider state;
- `PUT` changes only the machine default or one registered repository override under the existing project-transition boundary. It never mutates an active lease or an already-running job;
- `POST` is reserved for explicit owner-requested provider actions: start one selected distribution, install WSL, install one distribution, update WSL, convert one WSL 1 distribution to WSL 2, open one distribution for first-launch/dependency repair, or open Windows Features;
- provider observation never wakes a stopped distribution. Installed-but-stopped is a first-class healthy-recoverable state rather than an error;
- long install/update/conversion operations remain visible provider-owned Windows processes. Developer does not mirror them into a queue, polling task, database row, or progress fiction; the owner refreshes the authoritative snapshot after the provider operation finishes;
- WSL installation is explicit and elevated. Developer never silently reboots Windows, never calls `wsl --shutdown` during ordinary switching, and never restarts the Developer app, Agent, cloudflared, or unrelated repository runtimes merely because a target setting changed;
- a changed target with an open immutable lease is reported as `requires_reopen`. The shared UI offers **Reopen runtime now** only when that lease has no running managed jobs; otherwise it offers **Apply later** until those jobs finish. Running managed jobs continue on the execution target captured in their existing job state;
- the readiness vocabulary is explicit: ready, stopped, distribution missing, WSL 1, WSL not installed, Windows restart required, WSL update required, virtualization unavailable, dependency failure, unavailable, or unsupported on the current host;
- WSL 1 conversion is never silent. The owner gets a confirmation that conversion may take time/fail and should back up important work first;
- model visibility and owner control are independent: a repository hidden from model discovery remains enterable/manageable by the owner.

The Phase 5 shared UI uses the existing visual vocabulary pending the Phase 10 commercial shell redesign. Developer Settings owns the machine default and provider readiness/recovery. Repository Settings owns inherit/Windows/WSL override, effective target, active runtime target, storage warning, running-job consequence copy, and reopen/apply-later actions. Repository Overview exposes only a compact execution summary. Rendered verification covers desktop and a 390×844 mobile-emulated viewport with no horizontal overflow, semantic labels for all controls/statuses, and text labels in addition to color.

#### Phase 6 native Windows Agent lifecycle status

The Windows Runner is now also the native **Developer Agent** host. Phase 6 adds lifecycle around the existing repository runtime; it does not move repository execution or durable-job authority:

- ordinary Windows operation is per-user. The Agent exposes an explicit `windows-startup` lifecycle command that installs/removes/inspects the current instance under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, so sign-in startup requires no administrator rights and never defaults to LocalSystem;
- local Desktop-to-Agent control uses a per-instance Windows named pipe. The server rejects remote named-pipe clients, and every request additionally carries a random bearer stored only as DPAPI CurrentUser-protected bytes under the instance config. The plaintext token is never persisted;
- the local control vocabulary is deliberately narrow: status, Tunnel reconnect, and Agent restart. It is host lifecycle only and cannot change a repository execution target;
- native `cloudflared.exe` is an Agent-owned child started with the existing pinned Tunnel contract (`tunnel --no-autoupdate --metrics 127.0.0.1:0 run --token-file ...`). It has its own kill-on-close Windows Job Object. If Tunnel material is absent or cloudflared cannot start, the Agent and local Desktop control remain available instead of failing the local product;
- **Reconnect Tunnel** replaces only the cloudflared process tree. It does not mutate or close `LeaseMap`, does not touch managed-job state, and does not restart the Agent;
- **Restart Agent** is explicit. In per-user mode a short same-binary helper waits for the old Agent PID to exit before launching the replacement, avoiding listener races. Dropping the old Agent naturally drops its in-memory leases; durable managed-execution helpers remain independent in their existing per-job Windows Job Objects and continue on their captured Windows/WSL targets;
- closing/reopening the Desktop UI has no Agent lifecycle effect because the GUI is not the Agent parent/supervisor. The future WinUI shell connects through this local bridge rather than owning the runtime process lifetime;
- an optional Windows Service host is implemented through the native Service Control Manager entrypoint and stop/shutdown controls. The service executable does **not** self-register a LocalSystem service. Phase 12 installation owns SCM registration and must choose an explicit account compatible with the instance's per-user state/DPAPI boundary;
- when SCM owns the Agent, the local `restart_agent` action refuses to bypass SCM and directs restart ownership back to Service Control Manager;
- execution-environment changes from Phases 4–5 still do not restart Agent, cloudflared, or the Desktop app. Lifecycle mode is independent of the Windows-vs-WSL repository target.

The startup command and service/Tunnel binaries are installation materialization concerns, so the final signed paths, service registration, shortcuts, and upgrade choreography remain Phase 12. Phase 6 supplies the runtime primitives and lifecycle contract those packaging steps consume.

#### Phase 7 shared connection health and diagnostics status

Connection health is now a read-only projection over existing authorities rather than a new health registry or retry engine:

- the normalized owner vocabulary is **Online**, **Connecting**, **Reconnecting**, **Degraded**, **Local only**, **Offline**, **Needs attention**, and **Not configured**;
- health keeps Agent, Cloudflare Tunnel, Edge, end-to-end MCP, Runner service authentication, provider network, and repository runtime-target context as separate layers. A WSL/runtime readiness failure is visible in diagnostics but never changes the remote-connection state by itself;
- the protected Online owner route `GET /r/<slug>/connection` combines Cloudflare's provider-owned Tunnel state/connections, an authenticated end-to-end MCP `server/discover` probe, and the existing Runner execution-environment snapshot. It returns `Cache-Control: no-store`, stores nothing, and remains readable when Cloudflare observability or the Runner is unavailable by projecting that missing evidence instead of returning a health-registry failure;
- the shared UI consumes one normalized schema. Developer Settings shows only the human-readable connection summary, while Runner diagnostics progressively discloses the individual layers and repository runtime context. Phase 10 remains responsible for the commercial navigation/visual redesign;
- Retry in the current shared UI means **repeat the read-only health check**. Developer adds no polling loop, backoff scheduler, retry queue, or cached health authority. Cloudflare/cloudflared/client retry behavior remains provider-owned;
- **Reconnect Tunnel** is a host capability, not an unconditional Online action. The normalized projection can advertise it only when the caller has a local Agent bridge capable of executing the Phase 6 reconnect primitive. The current protected Online route therefore exposes diagnose/recheck semantics but does not pretend it can restart a local cloudflared process;
- Cloudflare Tunnel lifecycle derives from current provider status (`inactive`, `degraded`, `healthy`, `down`) and active/inactive history plus end-to-end evidence. Developer does not use Cloudflare's deprecated `is_pending_reconnect` field as a reconnect signal;
- no secrets, client/session identifiers, IP addresses, Access service credentials, or observability bearer values are returned by the owner projection. Existing sanitized Cloudflare evidence remains the provider diagnostics boundary;
- the future WinUI shell consumes the same normalized state vocabulary through the Phase 6 local Agent bridge when remote Edge evidence is unavailable. Phase 11 owns that shell/bridge wiring; Phase 7 owns the semantics and read-only projection contract, not a second Desktop-specific state machine.

Connection health does not own repository execution configuration, Agent lifecycle, Tunnel lifecycle, or network/proxy configuration. Those remain the authorities established in Phases 4-6 and the later Phase 9 networking work.

#### Phase 8 MCP and Skill capability lifecycle status

Owner capability management now gives MCP servers lifecycle parity without creating a second registry:

- `runtime.json.servers` remains the only MCP definition authority. Each definition may carry lifecycle ownership (`release`, `owner`, or legacy `unmanaged`) plus an explicit execution binding. Project membership remains `runtime.json.projects[*].servers`; `default_servers` affects only future registrations;
- owner-created MCP definitions support add, edit, live test, per-repository enable/disable, future defaults, credential references, and remove. Release-managed and legacy unmanaged definitions may be enabled, disabled, tested, or made defaults, but Developer will not silently take ownership of their definition and therefore will not edit/remove them;
- local stdio servers declare either `repository` or `host` binding. Repository-bound servers follow the immutable Windows/selected-WSL target captured by each future lease. Host-bound servers always execute natively on the Agent host and do not require WSL readiness. Remote HTTP servers declare `remote` and are independent of repository execution target readiness;
- legacy definitions without lifecycle/binding metadata remain backward-compatible: local stdio keeps the prior repository-bound behavior and remote HTTP remains remote. Newly managed definitions must be explicit;
- owner-managed remote MCP URLs must be HTTP(S) and cannot embed userinfo, query credentials, or fragments. Legacy unmanaged URLs remain load-compatible, but their owner inventory is sanitized to origin/path so historical URL credentials/query material is never reflected. Credential-bearing process environment and HTTP headers use existing Vault reference IDs. The owner inventory exposes only safe names/reference IDs and never returns literal environment/header values;
- `test-mcp` initializes the real configured transport, resolves referenced Vault credentials, obtains the live provider tool list, then closes the test client. It persists no readiness/health record and does not mutate an open lease;
- definition and membership changes preserve immutable leases. Existing initialized MCP children remain the active truth until close/reopen when the changed definition or membership affects that lease;
- the shared owner Capabilities surface uses the same existing project-transition boundary as Skills. Marketplace browse/install/update is backed by the existing signed component catalog/cache/receipt/activation authority and existing MCP lifecycle; it adds no second capability database, background monitor, scheduler, or lifecycle authority.

#### Phase 9 network and proxy settings status

Developer network configuration now separates three paths instead of treating "network" as one switch:

- `instance-settings.json.network` is the machine preference authority for Developer **application HTTP**. It supports `system`, `direct`, and `manual` modes. `system` uses the Windows/user proxy information available to the HTTP client, `direct` explicitly disables proxy routing, and `manual` uses one explicit HTTP(S) proxy plus owner-provided bypass entries. Loopback destinations are always bypassed;
- a manual proxy username is non-secret configuration, but the password never belongs in `instance-settings.json`. Developer stores that password under the fixed `network.proxy.password` identity in the existing Vault; Windows uses the existing DPAPI-at-rest path. Owner snapshots expose only whether authentication is configured, never the username/password pair or raw credential value;
- this policy is consumed by Developer-owned outbound HTTP/control-plane clients, including Cloudflare API/usage probes, the GitHub machine-credential request, Workers AI calls, and remote HTTP MCP transports. Existing initialized remote MCP clients inside an open repository lease are not recreated by a settings change; the new policy applies when a new client/runtime is created;
- **Cloudflare Tunnel is a separate transport authority.** Phase 9 does not claim that an application HTTP proxy routes `cloudflared`, does not write generic proxy variables into the Tunnel process, and exposes no invented "Tunnel through proxy" switch. Provider-supported Tunnel status/reconnect remains in the Phase 6/7 Connection boundary;
- **WSL networking is also separate.** Developer does not inject Windows proxy settings into a distribution or create a proxy tunnel into WSL. The network diagnostic may run a read-only DNS check inside the selected WSL distribution so Windows application HTTP failure and WSL network failure remain distinguishable;
- Online owner access is deliberately read-only for the lockout-sensitive preference: `GET /r/<slug>/network` shows a secret-free snapshot and `POST /r/<slug>/network/test` runs a read-only layered diagnostic. No Online mutation verb exists. Desktop/local control uses the authenticated Phase 6 named-pipe boundary; the `windows-network ... apply` helper reads its mutation JSON from stdin so a proxy password is never placed on a command line;
- applying a network preference does not restart the Agent, reconnect Tunnel, close repository leases, stop durable jobs, or mutate WSL. The shared Settings UI explains this boundary and keeps actual mutation for the Desktop host surface. Phase 10 remains responsible for the final commercial visual redesign.

#### Phase 10 shared commercial UI and information architecture status

The shared owner UI now implements the commercial **Quiet Native Workbench** shell without creating a second runtime or configuration authority:

- Online and the future native Desktop shell share one product information architecture: **Home, Repositories, Capabilities, Learnings, Connection, Settings, Help & diagnostics**. Repository detail remains **Overview, Plan, Activity, Runs, Settings**. Phase 10 changes presentation and navigation only; repository, capability, connection, network, execution-target, Vault, Agent, and Tunnel authorities remain the same sources established in earlier phases;
- wide layouts use one persistent left navigation pane and a quiet top bar. Narrow layouts replace that pane with an accessible drawer rather than wrapping the desktop navigation. The drawer is removed from the accessibility/focus tree while closed, focuses the active destination when opened, closes on Escape, and returns focus to the menu trigger;
- Home is an ordered system-status surface rather than a dashboard-card grid. It keeps connection, effective machine execution environment, and repository context legible while preserving one obvious primary action;
- Repositories presents registered workspaces as a compact task list. Registration/removal is progressively disclosed, repository visibility remains independent from owner navigation, and opening a repository page does not imply that an Agent/runtime is executing work;
- Settings is a dedicated searchable, single-column surface grouped by Runtime, Network, Appearance & language, Integrations, and Advanced. Runtime keeps Windows/WSL semantics and future-lease behavior from Phases 4-5. Network retains the Phase 9 application-HTTP/Tunnel/WSL separation. Credentials and machine-level advanced controls remain available under progressive disclosure rather than dominating the page;
- Connection presents the normalized Phase 7 state path in human language first; lower-level provider/runtime evidence remains available without becoming the primary hierarchy. Help & diagnostics similarly prioritizes recovery paths and progressively discloses technical diagnostics/logs and product version metadata;
- system light/dark theme, reduced-motion handling, LTR/RTL direction, left-to-right machine text, text-labelled status, responsive reflow, and keyboard-visible focus are part of the shared shell contract. Online uses flat/tonal surfaces and does not simulate Windows Mica or generic glass effects;
- the shared shell is UI-only. It adds no background polling authority, cache, status registry, duplicate settings store, runtime supervisor, or Desktop-specific state machine. Phase 11 consumes this same UI/state vocabulary when wiring the native WinUI host/bridge.

Rendered Phase 10 verification covers 1440×1000 desktop and exact 390×844 mobile emulation, with no horizontal overflow, mobile drawer focus/Escape behavior, settings search, repository-detail orientation, RTL/LTR, system dark mode, and text-labelled statuses. Mobile Lighthouse accessibility and best-practices checks score 100; a direct Chrome performance trace observed LCP around 224 ms and CLS 0.00 on the local QA build.

#### Phase 11 native WinUI Desktop shell and bridge status

Phase 11 adds the native Windows owner shell without creating a second Developer backend or state authority:

- `desktop/Developer.Desktop` is an unpackaged WinUI 3 shell source project. It pins the current stable Windows App SDK **2.5.1** and the documented stable WebView2 SDK **1.0.4258.31**. Phase 11 intentionally leaves installer/MSIX identity, signing, framework/runtime materialization, upgrade, uninstall, service registration and final cutover to Phase 12;
- the shell uses native WinUI window behavior, a custom Windows title bar, Mica system backdrop, x64/ARM64 project targets, AppInstance single-instance activation keyed by Developer instance slug, native app notifications, a tray icon, close-to-tray behavior, system/light/dark theme synchronization, and a native FolderPicker;
- the packaged Phase 10 UI is loaded from an app-local WebView2 virtual host (`https://developer.invalid`) with an explicit per-instance profile at `<config-dir>/desktop/webview2`. The `.invalid` special-use name avoids the `.local` navigation-delay caveat documented by WebView2 while keeping an origin that can never be a real public site. This profile is separate from Developer Browser automation and from personal browser profiles;
- shared owner HTTP/MCP calls keep their existing `/r/...` contract. A narrow Desktop relay intercepts only `/r/_runners`, the central GitHub credential sentinel, and `/r/<this exact slug>...`, then forwards allowed request methods and the explicit MCP routing headers to the already-configured loopback Runner listener. Static `/r/_assets` remain packaged WebView resources and are not intercepted. The relay accepts only a loopback `install.json.listen`; it does not create another HTTP server, cache, session or settings authority;
- native-only capabilities use versioned `window.chrome.webview` messages with a fixed allowlist and exact `https://developer.invalid` source validation. No generic WebView host object is exposed. Agent lifecycle and network mutation continue through the existing Phase 6 per-instance named pipe, 16 KiB frame contract and DPAPI CurrentUser-protected `agent-control.dpapi` bearer;
- the native bridge exposes only explicit host capabilities: Desktop context, repository folder picking, Agent status/restart, Tunnel reconnect, application-network mutation, native notifications, window activation and theme synchronization. The shared UI feature-detects that bridge; Online remains on its existing protected routes;
- Desktop connection health uses the Phase 7 normalized vocabulary and local Agent/runtime evidence when provider/Edge evidence is unavailable. It is a read-only projection, not a second health registry. A locally running `cloudflared` process is shown as connecting when provider/end-to-end evidence is unavailable rather than falsely claimed Online;
- native folder picking returns the selected Windows/UNC path plus namespace context. `\\wsl.localhost\<distro>\...` and `\\wsl$\<distro>\...` selections are labelled with their WSL distribution, but Desktop does not convert them. The existing Runner execution-target resolver remains the authority that invokes provider-native `wslpath`/canonicalization and applies storage mismatch warnings;
- application proxy mutation is now usable from Desktop through the existing Agent authority. A backward-compatible `preserve_manual` mutation flag lets System/Direct/Manual mode changes retain a private saved manual profile, including its non-reflected username and Vault password, without exposing those values in owner snapshots. Replacing a manual profile still sends any password only over authenticated local IPC and keeps the password out of `instance-settings.json`;
- the central GitHub Worker secret deliberately remains Online-owned. Desktop identifies that capability difference rather than copying the token into a second local secret store;
- closing the Desktop window hides it to the tray and never stops/restarts Agent, Tunnel or durable jobs. Explicit Agent restart retains the settled Phase 6 consequence: in-memory leases drop, durable managed jobs continue on their captured execution targets.

The native project cannot be compiled or rendered in the current Linux/WSL repository execution environment because no Windows/.NET/MSBuild/WinUI toolchain or Windows interop executable is available there. Phase 11 therefore verifies the native source boundary with pinned-provider documentation, XML/source oracles, shared-UI rendered bridge simulation, Runner tests and architecture gates. A real signed/package/native Windows build and installation is a Phase 12 acceptance requirement and must not be inferred from Phase 11 source verification.

#### Side-by-side Windows preview deployment invariant

Until final Phase 12 acceptance and explicit cutover, the corrected Windows build is a **preview installation**, not an in-place upgrade of the currently available Developer installation:

- the existing Developer process/service/configuration must never be stopped, reset, overwritten, cleaned, migrated, or re-registered merely to install or update the preview;
- preview binaries, instance configuration, local listener, named-pipe slug, startup identity, cloudflared material, service name, shortcuts, and update channel must use a distinct preview identity;
- preview deployment must not reuse the production Tunnel token/domain or production listener. A preview without its own network material may remain locally controllable for setup/diagnostics, but it is **not model-operational and cannot satisfy Preview/release acceptance** until its own isolated Edge/Tunnel/Runner/public-MCP path is configured and verified;
- preview updates replace only files inside the preview installation root. They do not mutate production `runtime.json`, `install.json`, `instance-settings.json`, Vault, startup registration, service registration, or shortcuts;
- final replacement of Developer is a separate Phase 12 cutover operation with explicit migration/rollback semantics. Side-by-side preview existence is never evidence that cutover has occurred.

## 2. Components

### Cloudflare Edge

The Worker is stateless application routing.

- `POST /`: public MCP endpoint.
- `GET /r`: the only Developer SPA.
- `GET /r/_runners`: read-only RUNNERS inventory for the browser.
- GitHub credential endpoints: protected owner controls when private repository materialization needs them.
- `POST /r/<slug>`: managed Runner MCP proxy.

There is no repository-routing database, D1, R2, routing Durable Object, `active_slug`, `/_active`, or `/_config`. The official Workers OAuth provider alone owns OAUTH_KV client/grant/token state, required for resource-bound OAuth; it does not route repositories.

### Runner

The Runner owns:

- public tool implementation for project/open/invoke/close;
- one canonical live lease per repository;
- immutable per-lease tool catalog;
- Runner-owned tools: `shell`, `write`, `edit`, `load_skill`, `manage_execution`, `manage_learning`;
- configured child MCP servers over stdio through rmcp;
- optional Colab offload implementation.

The Runner does not serve SPA assets.

### runtime.json

Each instance has one `runtime.json`:

- `servers`: child MCP command/args/env and an optional explicitly justified tool filter;
- `default_servers`: servers assigned to newly registered/materialized projects;
- `default_skills`: explicitly approved Skill baseline assigned to new projects; `manage_skills baseline` additively reconciles existing Projects while preserving explicit `disabled_skills` opt-outs and unrelated memberships;
- `projects`: one canonical repository, owner-controlled `visible` flag, instructions, servers and skills per project.

Setup reconciles the core server definitions but preserves projects and additional configured servers. Project visibility is a model-discovery boundary, not a deletion state: owner routes always retain and list every registration, while model-facing `manage_projects list` and `open_repository` omit/reject projects whose `visible` flag is false. Restoring visibility reuses the same registration and repository bytes.

Core defaults are GitNexus, Shrimp and LSP. The release-owned engineering constitution is unconditional for every lease; detailed engineering-workflow resources are universally available through load_skill.

Owner Learning and Capabilities are Runner-global views, separate from model-facing repository leases. Learning uses the existing single Learning store and exposes each record's exact scope (`global` or one registered project name). Capabilities aggregates the existing `runtime.json` project memberships and immutable live-lease memberships, exposing exact repository applicability without copying capability state. Capability mutations remain explicitly repository-scoped.

### Browser capability

Browser is an optional per-Runner capability implemented through existing primitives, not a new subsystem. On supported WSLg instances, Setup packages the pinned official `chrome-devtools-mcp`, vendors its official Skill unchanged, and registers `chrome-devtools` as a child MCP server. `manage_projects set_browser` changes only `runtime.json` server/skill membership. Developer owns only the narrow launch/attach boundary needed to share one persistent browser safely across leases; there is no separate Browser database, daemon, scheduler, or supervisor.

The visible Chrome process is user-owned and uses a persistent per-instance Linux profile that is independent from ordinary Windows Chrome. The generated launcher starts that browser on demand with loopback-only remote debugging and an OS-selected port (`--remote-debugging-port=0`). Chrome writes the current endpoint to `DevToolsActivePort`; every lease-local `chrome-devtools-mcp` process attaches to the same live browser through the provider's official `--auto-connect` path. When no live process owns the profile, stale endpoint metadata is deleted before a new browser starts. The launcher drops Chrome from the root Runner to the WSL desktop/profile owner and rejects profile/debugging overrides. There is no fixed port, endpoint cache, allocator, registry, daemon, scheduler, supervisor, or Browser database.

For explicit user-assisted authentication when a provider rejects or repeatedly challenges an automated browser, the desktop launcher opens that same persistent profile without automation. Manual and automated use remain mutually exclusive through Chrome's own profile lock: a live profile with no automation endpoint is reported as manual mode rather than killed or silently replaced. After the user closes manual mode, the next Browser tool call discards the now-stale endpoint metadata if necessary and starts the official provider against the same profile, retaining cookies/session/storage. Developer does not bypass provider security or fall back to the owner's ordinary Windows Chrome.

Browser enablement affects only newly opened immutable leases. Closing a lease closes only that lease's MCP attachment; the dedicated automation Chrome remains available to other and later leases until the user closes it or the process exits. The persistent profile preserves cookies, sessions, history, IndexedDB, logins, and other profile state across those attachments and restarts.

## 3. Runner selection and multi-client isolation

Before a lease exists, the public Edge request names the target Runner explicitly. Edge validates that slug against `RUNNERS`, consumes/removes the routing field, and forwards the canonical Runner-local MCP request.

After `open_repository`, the lease token contains the Runner slug. `invoke` and `close_repository` route only from that lease.

Browser Runner selection is local to the browser tab. It writes no Cloudflare/server state.

Therefore simultaneous chats on different devices can select different Runner machines without overwriting, rerouting or superseding each other.

## 4. Lease/runtime model

`open_repository` resolves exactly one registered canonical repository, builds the configured child MCP servers and catalog, and returns an immutable lease snapshot.

Child MCP capability defaults to the server's full native `tools/list`. Developer does not reduce GitNexus/LSP capability for catalog-size preference. Shrimp is intentionally filtered to task-state operations so it cannot become a second planner. Its documented `DATA_DIR` is resolved to an absolute repository-specific path before spawn; Developer does not advertise deprecated MCP Roots.

The compact release-owned engineering constitution is injected automatically on every open, independently of project skill membership or filesystem skill installation. Detailed engineering resources remain on-demand. The pure verify_engineering checker validates declared proof completeness and binding constraint provenance; it does not certify semantic truth. xtask release gates validate the same evidence records.

Independent calls may overlap. No lease-wide mutex is held across tool execution.

## 5. Engineering methodology

For nontrivial code work:

1. search relevant operational learnings;
2. use GitNexus graph evidence before mutation;
3. use impact/context for shared or high-fanout changes;
4. use LSP semantic evidence when useful;
5. make the smallest complete change;
6. run focused verification;
7. run GitNexus detect_changes once before completion.

Trivial/mechanical work skips unnecessary ceremony.

Shrimp stores task/DAG state only. The model plans. Developer Learning stores reusable operational lessons only. Records have an explicit scope: `global` is reusable across repositories on this Runner instance; `project` resolves to the current registered project. Retrieval includes global and current-project records, never unrelated projects. Writing requires deliberate scope selection. The mandatory constitution requires a meaningful-work compounding decision and duplicate search, while excluding obvious, temporary, unverified or already code/test/doc/policy-encoded information. This is an agent proof obligation, not a claim that the storage layer can judge semantic reusability.

## 6. Long-running execution

`manage_execution run` always allocates a distinct job ID and job directory under the canonical repository identity.

Each job owns:

- `state.json`;
- `result.json`;
- cancellation marker;
- exact `host.log`.

Multiple independent jobs in the same repository may overlap. Ordinary foreground tools and child MCP calls may also continue while jobs run.

There is no repository-global job slot, scheduler, queue, semaphore or Developer-defined concurrency count.

`wait`, `output` and `stop` target one exact `job_id`. `status` enumerates durable repository jobs. Observation windows/chunks never limit the underlying job or stored log.

## 7. Repository history and UI

Owner Activity records safe invocation metadata under the unified execution authority. Developer has no Workbench subsystem or duplicate task/execution-output authority.

Repository history uses existing authorities directly:

- Git for code history;
- Shrimp for persistent task/decision progress;
- `manage_learning` for reusable operational lessons;
- `manage_execution status/output` and each job `host.log` for managed execution state and output.

The online UI is a static client of those existing authorities. It retains only:

- client-local Runner selection;
- Workspace/repository controls;
- read-only current and archived Shrimp plans with a dependency graph, outline and task inspector;
- direct managed Executions/host.log inspection;
- simplified Learnings;
- deployment diagnostics;
- GitHub credential control when required.

Opening a registered repository enters a workspace whose title, breadcrumb and Overview/Plan/Activity/Executions/Learnings navigation belong to that repository. The existing Solid store owns ephemeral navigation; `#workspace` links encode Runner, repository path and view for refresh and browser history. Repository paths resolve against authoritative Runner projects; missing paths never silently select another repository. Plan inspection needs no lease. Executions and learning operations require the lease matching the opened repository. Switching context cancels plan observation and clears repository-derived views; late invocation results and errors from a previous context are discarded. Global settings, Runner diagnostics and repository registration remain outside the workspace. Entering a workspace does not imply agent activity.

The plan viewer derives workstreams, blocked state and Dagre layouts in the existing Solid client. It reads the configured Shrimp DATA_DIR through manage_projects plan without creating a lease or starting children. Native archives remain owned by Shrimp. An after-revision request waits on existing Linux directory notifications (including configuration changes); the browser aborts its observer on selection changes/unmount. No polling schedule, local task quota or copied task authority exists. Dagre supplies only dependency layout; SVG supplies rendering and navigation.

Owner Activity has a private metadata journal and revision observer; there is no WebSocket observation transport, replay store, terminal mirror, or second history database. Browser navigation at the public root redirects to the protected /r UI; protocol requests retain the OAuth resource boundary. A host-scoped Cloudflare Configuration Rule disables only Browser Integrity Check on MCP discovery/token/registration and root POST paths because ordinary non-browser clients otherwise receive error1010. Access, OAuth and other WAF checks remain enabled, and unrelated rules/token permissions are preserved.

## 8. Persistent state

Persistent authorities are intentionally small:

- `install.json`: deployment/instance identity;
- `runtime.json`: project/server/skill configuration;
- `.developer/planner/tasks.json`: Shrimp task state inside a repository;
- instance learning JSON: operational lessons;
- per-job managed execution files;
- private per-session owner Activity metadata journals;
- Cloudflare `RUNNERS` binding and required secrets.

There is no application database.

The Phase 1 Windows target contract adds `instance-settings.json` as the single mutable machine-preferences authority described in the Windows commercial-product target section. It does not exist in the current implementation yet; later implementation must add it without moving deployment identity out of `install.json` or repository/server/skill authority out of `runtime.json`.

## 9. Colab

Colab support is retained.

For the current release, Windows/WSL local execution is the default and no automatic policy sends work to Colab.

Future work may promote Colab to first-class explicit lifecycle/execution tools (for example open/status/execute/close). Routing will be per call/execution, selected by explicit owner instruction or a separately defined policy—not shared Edge state.

## 10. Release scope

The current release builds, packages, verifies and promotes Windows/WSL only.

Mobile/ARM is not rebuilt, packaged, installed or mutated in this release. Edge routing changes consume public Runner metadata before forwarding, so the existing mobile Runner does not need to understand the new selection field.

## Unified capability readiness (2026-10-03)

The generic `manage_skills` leased tool imports an intact official-installer/source directory, records credential-free source URL and exact version/commit, and preserves nested references/scripts/assets in immutable package directories. Project membership remains in `runtime.json`; changes require close/reopen, and open leases retain their package paths. Existing unmanaged and release-owned core Skills are preserved. No marketplace or second task authority exists.

GitNexus is pinned to official 1.6.12 because its native JSON status assesses content and analyzer freshness; 1.6.9 lacks this capability. All 17 original tools remain exposed, without a Developer filter. `open_repository` records readiness at lease creation; `gitnexus_readiness` returns current ready/missing/stale/indexing-required/unknown states with explicit supported remediation. Opening never reindexes. Healthy, edited/stale and unindexed fixtures passed; LSP remains complementary.

Learning search defaults to compact metadata with all informative terms, exact phrases/tags ranked first. `match=any`, full content, limit/offset/min_score and optional Unicode snippet length are caller-controlled. `get` retrieves the complete visible record. The store/scope/migration remain unchanged; no hidden record/result cap or vector service was added. The coherent Runner subsystem milestone passed 53/53 tests. Production remains21.1.1 until the final gate.

### Owner Activity (unified execution authority ACT-001..031)

Owner Activity extends the earlier direct-authority UI boundary: safe per-lease invocation metadata is observed once at native invoke, independently of Shrimp task state and managed execution output. Private append journals support owner history/export/delete. The existing DirectoryEvents revision observer serves `/r/<slug>/activity` through browser Access and the existing service-auth tunnel; it is outside public MCP discovery. No embedded UI, Workbench state, WebSocket, queue, database, transport daemon or arbitrary retention is introduced. A lease identifier in Activity is a non-secret hash, never the bearer lease. Failed observations cannot block execution. Unfinished historical calls remain completion-unknown.

## Approved capability readiness

The existing runtime configuration is the sole membership authority. Import and load do not approve a baseline. Explicit batch baseline approval reconciles only selected installed Skills and required upstream siblings, preserving every existing Project, repository mapping, instruction, server and unrelated membership. Project disable records an opt-out; a required dependency cannot be disabled while its parent remains enabled. No new registry or task authority exists.

Skill snapshots remain immutable. Official sibling SKILL.md references resolve through load_skill against the same lease and upstream source/version, without editing upstream content. Lease creation validates enabled dependency closure. Full bodies, scripts and assets stay on demand. Open returns compact configured/live provider truth; manage_skills preflight refreshes the detailed projection. Chrome readiness verifies its dynamic CDP browser identity once; Git helper configuration is distinguished from a real authenticated remote operation. GitNexus receipts expose exact configured/index artifact identity, and Setup preserves an explicitly selected existing GitNexus provider rather than replacing it with a different installation.

### Activity work narrative (owner-directed evolution)

Authored task progress is independent from invocation telemetry. The leased `report_progress` capability accepts exactly one owner-safe text field and records a standalone checkpoint only when the original request or exact active task materially changes. Routine reads, retries, polling, waiting and tool mechanics remain execution evidence rather than authored progress. Sensitive-looking prose is rejected from checkpoint persistence, while automatic raw argument/result capture remains forbidden. No paid synthesis, model call, queue, scheduler or second task authority is introduced.

At call start, one existing Shrimp document read supplies exact-task validation and compact historical completed/total, active/remaining/dependency-blocked counts and task position; no task document is copied into Activity. Percentage is completed tasks divided by all tasks in that authoritative document, not elapsed time or dependency-adjusted estimates. The UI observes the existing current plan and labels retained counts last-observed after disconnection. Legacy spans use explicitly labeled current progress, never fabricated historical snapshots.

Newest spans render first. The live head reflects known lease ownership, foreground calls and existing managed-job process/file signals. No model-thinking or silence timeout is inferred. Explicit close outcome is agent-reported; release without outcome, restart and transport loss remain completion-unknown. Focused Activity reuses the same component/state, makes surrounding UI inert, and restores focus/selection/scroll. The evidence drawer retains precise safe identifiers, timestamps and original summaries.
