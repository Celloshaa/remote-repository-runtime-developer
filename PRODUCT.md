# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

Developer is one product with two permanent owner surfaces: the protected Online UI and the native Windows desktop application. They share product concepts, information architecture, terminology, design tokens, components where practical, and state semantics. Windows may add native shell integrations without creating a second product.

## Users

The primary user is a software owner/developer operating one or more repositories through AI coding clients such as ChatGPT or Codex. The user needs a local engineering runtime that is understandable and controllable without requiring routine terminal administration.

The product must support both expert operation and first-run setup. Expert detail remains available, but routine tasks must be expressed in product language before implementation language.

## Product Purpose

Developer provides a thin, owner-controlled engineering runtime around MCP:

- register and manage repositories;
- expose repository-scoped engineering capabilities to supported AI clients;
- run foreground and durable work locally;
- inspect plans, activity, runs, learnings, capabilities, connection health, and diagnostics;
- provide AI-client/model connectivity and protected Online owner access through the existing Cloudflare Edge/Tunnel path;
- let Windows users choose whether repository work executes natively on Windows or inside WSL 2.

Success means the owner can install Developer, understand whether it is healthy, add a repository, choose its execution environment, manage capabilities, and recover from common failures without editing internal configuration files or learning the implementation topology.

## Positioning

Developer is not an Agent OS and does not introduce a parallel inference, planner, scheduler, or state database. It is a thin engineering/runtime product that exposes existing authorities through a professional owner experience while keeping repository leases immutable and execution evidence exact.

A distinguishing requirement is that Windows and WSL are selectable execution targets for repository work while the Developer Agent, UI authority, credentials, Cloudflare connectivity, and instance state remain native Windows-hosted. Changing execution target does not turn the whole application into a different installation.

## v7 Architecture Continuity and Change Boundary

v7 is a **cumulative Windows-native evolution of the current Developer**, not a rewrite, restart, clean-room reimplementation, or return to an older source snapshot. The current dirty worktree, completed v7 implementation, accepted evidence, and owner-approved improvements are preserved. Re-baselining architecture authorizes only the smallest changes needed to correct a demonstrated contradiction; it never authorizes deleting/rebuilding working v7 functionality merely because the current Developer is the architectural reference.

The change boundary has exactly three classes:

**Preserve from current Developer by default**
- the public MCP/Cloudflare Edge-Worker routing plane;
- Cloudflare Tunnel connectivity to independently addressable Runner machines;
- Runner execution authority and Runner-global capability/provider ownership;
- immutable Runner-bound leases and explicit Runner routing;
- repository/workspace, session, Activity, durable-work and capability semantics;
- the single Online owner SPA/public product plane and existing protocol/authority boundaries.

**Port to Windows-native implementation**
- installation/update/uninstall and process/service lifecycle;
- canonical host paths and repository roots;
- secure credential storage and OS integration;
- Desktop/WinUI/WebView host behavior, native folder picking, notifications and startup;
- native Windows Git/PowerShell execution plus optional per-repository WSL execution;
- Windows-hosted cloudflared/Runner/Agent lifecycle and diagnostics.

**Keep the owner-approved v7 improvements**
- one shared Desktop/Online UI and workspace-first IA;
- GitHub catalog, direct Browse/Add/Clone, idempotent materialization and explicit Initialize Git;
- one canonical credential authority with full clear-text owner token visibility;
- component/capability lifecycle and required provider parity;
- layered health/proxy diagnostics and usage/provider observability;
- semantic session/Activity continuity;
- safe multi-machine Git-backed workspace handoff using immutable lease replacement;
- responsive/accessibility improvements;
- permanently independent v7 deployment beside the existing Developer, configuration-bound evidence, and no destructive cutover/removal of the existing Developer.

Any proposed difference outside the Windows-port class or the owner-approved improvement class is a regression/architecture deviation unless it is explicitly approved under the requirements-change process. Existing implementation is not discarded to make the code resemble an older release; the current implementation is retained and corrected in place only where it conflicts with this boundary.

## Platform Portability Contract

The current commercial release target is Windows 11, delivered as `DeveloperSetup.exe`. The core MCP/session/repository/UI architecture must remain host-portable so a future Ubuntu edition can be delivered as a standard `.deb` without redesigning the product mental model.

Platform-specific responsibilities stay behind host/package seams:
- Windows: WinUI/WebView2 shell, DPAPI/Windows credential integration, Inno/Windows installer, Windows browser payload, optional WSL execution provider.
- Future Ubuntu: native Linux desktop/local shared-UI host, Linux secure credential backend, native Linux browser payload, system service/lifecycle integration, and Debian package metadata/scripts.

The shared `ui/`, semantic Developer session contract, Runner-global provider model, Activity continuity, GitHub repository catalog, repository-root concept, and MCP tool contracts are platform-independent.

A future Ubuntu package initially exposes only native Linux execution. It does not emulate PowerShell and does not expose WSL setup controls. Repositories are stored in a native Linux path selected by the owner. The current Windows release continues to use Windows-canonical repository storage.

## Operating Context

- Windows 11 is the primary desktop environment.
- The Online UI remains permanently supported for remote owner access.
- The Windows desktop app remains useful when remote access is unavailable.
- Developer may run multiple registered repositories on one Runner.
- One owner plane may register multiple Runners/machines. Runner/machine selection is an execution target under the selected workspace, not a second product, second workspace namespace, or second owner UI URL.
- A lease is an opaque, immutable, Runner-bound runtime handle. Moving work to another machine closes/releases the source lease at a safe boundary and opens a new lease on the target after repository continuity checks; the lease itself is never mutated or rebound across machines.
- Different repositories may intentionally use different execution environments.
- The user may have no WSL installation, one WSL distribution, or multiple WSL distributions.
- The Cloudflare Edge/Tunnel/Runner path is required for **model-operational readiness** in the current v7 architecture. The native Desktop/local owner-control path may remain available for setup, inspection and recovery during connectivity loss, but local-control-only is not a healthy/model-ready/release-ready product state.
- The Windows release is delivered through one signed `DeveloperSetup.exe`. Binary installation and credential-bearing product onboarding remain separate internal lifecycles/authorities, but the owner experiences one continuous, resumable setup journey.
- Existing durable jobs may continue while the GUI is closed or remote connectivity is interrupted.

## Capabilities and Constraints

### Product-state boundaries

The product distinguishes at least:

1. software installed;
2. local owner-control/host runtime available;
3. public model-connectivity plane configured (Edge/Worker, Tunnel and Runner registration/routing);
4. **model operational**: authentication/routing plus the public MCP path reaches the selected Runner end to end;
5. **workspace work ready**: model-operational machine plus repository, execution target, required capabilities and lease prerequisites for the selected work.

These states are not collapsed into one success/failure flag. Local owner-control availability is intentionally useful for setup/repair when the public path is unavailable, but it never substitutes for model-operational readiness and must not be labeled simply Ready.

### Execution environment

Developer exposes **Settings > Runtime > Execution environment**.

Machine default:
- native host execution on every supported host;
- on Windows only, WSL 2 with an explicitly selected installed distribution is an additional target.

The current Windows UI labels the native target as Windows and uses PowerShell/native Windows tools. A future Ubuntu package labels the same semantic target as Linux and initially exposes no WSL or PowerShell target.

Repository override:
- inherit the Developer default;
- native host execution;
- on Windows only: WSL 2 with an explicitly selected distribution.

On the current Windows edition, native host execution means PowerShell/native Windows tools. The owner can change this per repository from UI, and the model must be able to make the same per-repository change when the owner explicitly asks. The mutation uses the same persisted execution-environment authority; it is not a second model-only setting. Existing running jobs keep the target they captured when started, while subsequent work uses the newly selected target after the repository runtime/session transition.

The effective environment is always visible where it materially affects an operation.

Changing the default or repository override applies to newly opened repository runtimes. An already-open immutable lease and its running jobs remain on the environment they captured. The user may choose to apply later or explicitly reopen that repository runtime. Changing execution environment does not require restarting the entire Developer app, Agent, or cloudflared.

Native-host mode is the first-class baseline and has no implicit WSL dependency. On Windows, native-host mode is Windows/PowerShell. On a future Ubuntu edition, native-host mode is the Ubuntu/Linux shell and there is no PowerShell or WSL selector unless that platform later gains an explicit additional execution provider.

WSL mode routes shell commands, durable jobs, Linux toolchain operations, interactive PTY, and only those local stdio capabilities whose semantics actually depend on the Linux execution environment into the selected WSL 2 distribution. Storage-bound operations against Windows-canonical repositories—such as product Git lifecycle and the default Octofs file/search/edit provider—remain native Windows and use the canonical Windows path. The Developer Agent, instance configuration, secrets, Cloudflare transport, desktop shell, Browser, and owner state remain native Windows responsibilities.

Developer never silently calls machine-global destructive/disruptive WSL operations such as `wsl --shutdown` as part of ordinary switching.

### WSL readiness and recovery

The owner experience distinguishes:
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

A stopped distribution may be started on demand without reboot. Installing WSL may require elevation and a Windows restart; onboarding resumes afterward rather than starting over. A WSL 1 distribution is not silently converted.

### Paths

Windows and Linux paths are different namespaces. Developer performs explicit typed path resolution and never treats path conversion as string concatenation.

The repository-root concept is host-native. The NEW Windows product defaults to one owner-selected **canonical Windows repository root** on any suitable local drive/folder (for example `D:\Developer\Repositories`). Repository ownership/location is independent of shell choice. Selecting WSL translates that exact Windows path with the platform path resolver (normally `/mnt/<drive>/...`) and never silently creates a mirror, second clone, or mandatory Linux copy. Existing repositories may also be registered from arbitrary Windows folders. A future Ubuntu package uses an owner-selected absolute native Linux root instead of introducing a Windows-path compatibility layer.

Cross-filesystem access is supported but must be transparent: when Linux tools run in WSL against a Windows-hosted repository, the UI shows the documented performance note instead of overriding the owner's storage choice. Product-owned clone/fetch/pull/materialization uses host-native Git lifecycle operations: packaged/native Windows Git on the Windows edition and native Linux Git on a future Ubuntu package. Arbitrary WSL shell commands still operate against the translated same Windows repository.

### Repository workspace and GitHub

The machine repository-root setting is selectable during first-run onboarding and later Settings. A GitHub credential can be added and validated without cloning anything. Developer exposes a paginated metadata-only catalog of repositories accessible to that credential. The owner can choose repositories to clone from the UI, or explicitly ask the model to clone/materialize or work on a named repository. A request to work on a remote repository may ensure a local clone exists and then start/continue a Developer session, but cloning is never triggered merely by listing/discovery.

On the current Windows edition, GitHub credentials remain in Windows secure storage and are injected into Git operations without embedding secrets in remote URLs, command lines, git config, logs, Activity, model context, or non-owner surfaces. **The authenticated owner UI is intentionally different:** every stored owner-managed token value must be plainly visible in full by default, directly editable and copyable, with no masking, password-field treatment, or Reveal/Hide ceremony. This clear-text owner presentation applies consistently to GitHub, Cloudflare API/Tunnel, Workers AI, and future token-backed integrations. Secure storage protects the value at rest; it must not make the owner UI opaque. Credential access is behind the platform Vault seam so a future Ubuntu package can use a Linux secure credential backend without changing GitHub/catalog/session contracts. The configured host repository root remains canonical; on Windows it stays Windows-canonical even when repository execution uses WSL.

### Multi-machine repository continuity

For a GitHub-backed workspace, the canonical cross-machine identity is its canonical GitHub HTTPS origin plus the active branch/upstream relationship needed for the current work; a local path or display/project name alone is never enough to claim that two machine-local clones are the same continuity target.

Moving work between machines is a product-level handoff flow built on existing Runner selection, Git lifecycle operations, and immutable leases. The UI/model may present this as **Switch machine**, but the implementation sequence is: finish or wait for conflicting source operations; inspect the known source repository state; close/release the source lease; prepare/synchronize the target clone; then open a new target lease. No live lease is rewritten to point at another Runner.

Automatic Git synchronization is deliberately loss-averse:
- Developer may automatically clone a missing target repository from its canonical GitHub origin, fetch/prune origin, and fast-forward pull a clean branch that is only behind its configured upstream.
- Developer never silently creates commits, pushes unreviewed local commits, resets, rebases, merges, discards dirty files, or resolves conflicts as part of machine switching.
- If the known source clone is dirty, ahead/unpushed, diverged, actively executing incompatible work, or otherwise cannot prove that GitHub contains the intended handoff state, the handoff is blocked with a structured actionable reason. The owner/model completes the normal Git commit/push/conflict workflow explicitly, then retries.
- If a target clone is dirty, ahead, diverged, or lacks the required upstream relationship, automatic continuation is blocked rather than overwriting it.
- If the source machine is unavailable, Developer may prepare the target to the latest GitHub-visible state but must label source continuity as unverified; continuing from that state requires an explicit owner/model decision and must not claim that unpushed source-machine work was preserved.
- Repositories without a canonical GitHub origin do not receive automatic cross-machine synchronization; they require an explicit publish/register path before safe machine handoff.

Owner UI and model-facing tool responses expose repository handoff state as ready, synchronizing, or blocked with a concrete reason; if an existing durable-operation mechanism is used, its operation reference may be returned so the caller can wait. This requirement does not justify a second synchronization database, queue, or hidden repository mirror.

### Active work and repository context

The owner's primary operational question is not "which runtime is open?" but "what is working now, on which repository, and where will the next action run?"

The shared Home surface therefore treats **Active work** as a first-class concept. Every active semantic Developer session exposes a human title, repository, effective execution target, known client/host context, current task/next action when available, meaningful state, last activity, and running/deferred work indicator. Technical lease/session identifiers are diagnostics only.

Repository/workspace is a primary navigation object, not a settings detail or execution ceremony. On wide layouts the stable shell keeps the current workspace obvious and provides a persistent project/workspace list or equally direct switcher; on narrow layouts the same hierarchy collapses into one accessible workspace switcher/drawer. The owner must be able to add a workspace, Browse an existing local Git repository, or clone from the GitHub catalog directly from the primary Repositories/Workspace surface. These entry actions are foundational and must never be hidden behind a generic collapsed details/management disclosure. Selecting a repository immediately makes its Overview, Activity, Plan, Runs, and Settings inspectable without requiring a live execution runtime. Developer starts/reuses execution state only when an action actually needs execution.

The product hierarchy is **workspace/repository -> active work/session -> Overview/Plan/Activity/Runs**, while credentials, connection, components, capabilities, diagnostics and other infrastructure remain supporting controls. Repository lists prioritize the common select/enter action. Secondary or potentially disruptive commands such as model visibility, remove registration, copy path, and diagnostics live in overflow/details/context command surfaces rather than competing beside the primary action.

### Activity reliability

Activity is both continuity evidence and the owner-visible live work history. The product distinguishes:
- live;
- reconnecting;
- origin unavailable;
- unauthorized;
- data/contract incompatible;
- recorded history.

A network/transport interruption never masquerades as a schema/data error, and a data-contract mismatch never claims that Cloudflare disconnected.

The UI preserves the last known-good Activity while reconnecting or reporting an incompatible update. Live Activity uses a resumable server-to-client stream derived from the existing Activity authority, with revision/event identity and normal snapshot reconciliation. No second Activity/event database is introduced.

Remote connectivity is designed for graceful recovery rather than an impossible promise that one HTTP connection remains open forever.

### Local components

The signed Setup EXE contains the true Developer core needed to launch the product, its Agent/Runner, shared UI, secure settings/credentials, and component manager. Secondary engineering capabilities are managed as versioned components/workloads rather than being permanently frozen inside the Setup EXE.

First-run onboarding presents recommended components selected by default while allowing optional deselection. The product prefers a safe compatible system installation where appropriate, then an exact verified Developer cache, then the signed catalog's HTTPS distribution source. Owner-supplied offline bundles remain a recovery/fallback path, not the primary installation model. Every Developer-managed component is activated only after identity/version/integrity/compatibility verification and a successful health check.

The component catalog is the single signed, versioned release authority for component identity, publisher, upstream provenance, compatible version, platform/architecture, HTTPS distribution URL, SHA/integrity/signature policy, dependencies, provider mapping, and core/recommended/optional classification. The signed baseline ships with Developer; Settings can refresh a newer signed catalog using the channel's `component_catalog_uri`. Composite Developer workloads are distributed from the official Developer release origin while retaining the exact official upstream sources used to assemble them. Remote HTTP MCP entries carry their official HTTPS endpoint and require no local binary. Exact release archives may also be placed in the instance's `components/bundles` directory for offline recovery.

The same shared UI is the Marketplace/Components surface: browse/search, installed and updates views, install, update-all, repair and remove. Provider configuration/test/enable/disable continues to use the existing MCP lifecycle and `runtime.json` authority rather than a second marketplace state database. Updates are staged side-by-side and new leases capture the newly activated bytes while existing leases retain their captured version.

### Remote access and networking

For the current Developer/v7 architecture, the model execution path is **AI client / Host -> public Edge/Worker -> Cloudflare routing/Tunnel -> selected Runner -> immutable lease -> repository/tools/providers**. Cloudflare is therefore part of the required model-connectivity plane, not an optional convenience feature. A local Desktop/control path can remain available during setup or an outage so the owner can inspect and repair the machine, but model work is unavailable until the public path is healthy again.

Cloudflare transport and application HTTP/proxy settings are distinct concerns. The product must not claim that a generic HTTP proxy automatically proxies Cloudflare Tunnel transport.

Cloudflare credentials are collected in the Developer onboarding/settings stage launched immediately by `DeveloperSetup.exe`, not by the raw installer engine or installer command line/logging. Onboarding supports multiple named Cloudflare credential profiles. Each profile can validate/discover an account identity; the active profile selects an account, lists eligible zones, lists existing tunnels, and offers safe explicit reuse of a compatible/Developer-owned or empty tunnel or creation of a new tunnel. Existing foreign resources are never silently taken over. Additional profiles remain securely stored for later switching/recovery rather than becoming simultaneous network authorities.

The Online product has one owner-facing public origin and one SPA at `<public-origin>/r`. Runner slugs and lease IDs are routing/runtime identities, not public product URLs. Managed `/r/<runner-slug>` paths remain transport endpoints only and must never become alternate owner UI entry points.

v7 is a permanently independent Developer/MCP product beside the existing Developer. Its final Windows identity/version is `Developer.V7` / `7.0.0`, with its own state root, Runner slug/origin, Worker, Tunnel, and public MCP/owner origin. The final v7 Runner/state slug is `mcp`, the final shared owner UI/MCP origin is `https://mcp.7x0.ir`, and the final internal Runner origin is `https://runner-mcp.7x0.ir`. These v7 identities are independent from the existing Developer/mcp-dev installation and resources even though the final public hostname no longer carries a `-v7` suffix. The existing Developer and its Worker/Tunnel/origins remain installed and operational permanently; v7 installation, update, uninstall, or acceptance must never uninstall, overwrite, repoint, or take over the existing Developer.


### Capabilities

Skills and MCP servers are product-managed capability concepts. In the NEW version every MCP provider definition/configuration/enabled state is Runner-global, lazy-started, and failure-isolated; projects/repositories do not own or duplicate provider membership. Repository/session context is supplied only when a provider operation needs a workspace or Windows/WSL execution binding. Owner-managed MCP servers must support add/test/edit/enable/disable/remove behavior where ownership permits.

### Authority boundaries

- `CONTRACT.json`: external protocol/source-of-truth contract.
- `runtime.json`: new-version project registration, Runner-global provider/Skill configuration, and repository-scoped execution override; no per-project MCP membership authority.
- instance mutable settings: machine preferences such as install/onboarding state, canonical Windows repository root, default execution environment, active Cloudflare profile identity, network/proxy preference, startup, notifications, and theme.
- Developer component catalog + installed-component receipts: the versioned/integrity-checked authority for optional/recommended component acquisition and activation; never a second repository/session/runtime authority.
- Windows secure storage / Developer Vault: user-bound DPAPI-protected credential authority at rest. Authenticated owner UI reads stored owner-managed token values back and shows them plainly in full by default; logs, CLI arguments, URLs, Activity, model context and non-owner surfaces must not receive those values.
- Shrimp: task/DAG state only.
- Git: code history.
- per-job files: durable managed execution.
- Activity journal: owner invocation observation.
- Cloudflare provider state: provider-owned remote connectivity state.

No new application database is introduced for these concerns.

## Brand Commitments

Product name: **Developer**.

The owner requires a professional commercial-product standard comparable in maturity to established Microsoft and Google desktop products. The interface must not look like a generic admin panel, developer debug page, or internal control surface.

The visual language is Windows-native and Fluent-adjacent without copying another product's branding. The Online UI and Desktop UI must clearly read as the same product.

The existing UI is behavioral evidence and an anti-reference for hierarchy; its current flat navigation, debug-first diagnostics, technical-header prominence, inconsistent capability lifecycle, and generic panel styling are not visual requirements.

## Evidence on Hand

Repository evidence:
- current SolidJS Online UI under `ui/`;
- current architecture authority in `ARCHITECTURE.md`;
- current runtime/project authority in `runner/src/runtime_config.rs`;
- immutable lease model in Runner;
- durable managed-execution files and process lifecycle;
- existing owner Capabilities and Activity routes.

External reference evidence used for the product contract:
- OpenAI Codex on Windows supports WSL distribution selection;
- Microsoft WSL exposes install, installed-distribution state/version, distribution selection, and WSL 1/2 conversion through supported `wsl.exe` commands;
- Microsoft WinUI 3 recommends NavigationView for modern desktop app structure and dedicated Settings patterns for infrequently changed preferences.

No customer testimonials, commercial benchmarks, or usage analytics are claimed.

## Product Principles

1. **Product truth before implementation detail.** Human-facing status and actions come first; logs, hashes, protocol revisions, and raw provider evidence are progressively disclosed.
2. **One product, two owner surfaces.** Desktop and Online share IA, language, state semantics, and visual identity; host-specific abilities are explicit capability differences.
3. **No hidden lifecycle transitions.** Installation, configuration, lease changes, execution-target changes, remote connectivity, and recovery states are visible and reversible where technically possible.
4. **One authority per kind of state.** UI convenience never creates a shadow database or competing runtime truth.
5. **Professional defaults, expert depth.** Common paths are simple and guided; precise diagnostics and technical evidence remain available without dominating the primary experience.
6. **Active work before internal machinery.** The owner sees sessions, repositories, targets, task state, and next actions before leases, process IDs, or runtime lifecycle details.
7. **Graceful recovery is normal operation.** Live connections may break; last-good state, explicit reconnecting/error distinctions, and resumable continuity are product behavior, not exceptional debug flows.
8. **Core stays small; capabilities evolve.** Secondary tools are reusable/updateable components with exact compatibility and integrity, not permanently frozen copies inside every application installer.

## Accessibility & Inclusion

The product targets WCAG 2.2 AA for the web/shared interface and follows Windows accessibility conventions in the native shell.

Required qualities include:
- keyboard-complete operation;
- visible focus;
- semantic names and state announcements;
- no status conveyed by color alone;
- sufficient contrast in light and dark/system themes;
- 200% zoom/reflow tolerance for web surfaces;
- RTL/LTR support with code, hashes, paths, URLs, and identifiers isolated in the correct direction;
- reduced-motion support for nonessential motion.
