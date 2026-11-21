---
name: Developer
description: A quiet, native-feeling engineering control surface for repositories, capabilities, and runtime health.
---

<!-- Phase 10 implementation captured from the rendered shared shell on 2026-10-24. Phase 11 may add native WinUI material behavior without changing the shared information architecture. -->

# Design System: Developer

## Overview

**Creative North Star: "The Quiet Native Workbench"**

Developer should feel like a mature Windows productivity product: calm, precise, dense enough for engineering work, but never like an internal admin console. Its visual authority comes from current Windows conventions and Fluent-adjacent restraint, with the clarity and progressive disclosure expected from mature Google/Microsoft desktop products. The Online UI carries the same identity without imitating OS-only chrome or materials.

The product is an Operate surface. Visual expression must improve scanning, orientation, confidence, and recovery before it adds personality. State should be legible at a glance, primary actions should be obvious, and technical evidence should remain available without dominating the page.

The existing UI is an anti-reference for hierarchy. Its flat button navigation, generic bordered-panel composition, debug-first diagnostics, technical-header prominence, and equal-weight controls must not be preserved merely because they already exist.

**Key Characteristics:**
- Fluent-adjacent, not Fluent-cosplay.
- Quiet neutral surfaces with a disciplined accent.
- Strong information hierarchy before decoration.
- Human status first; technical evidence second.
- Shared identity across Online and Desktop, with native Windows shell behavior where appropriate.
- Deliberate density: efficient for experts without presenting every option at once.

## Architecture/UX continuity rule

The commercial redesign is cumulative. It must preserve the current v7 implementation and every approved improvement unless a specific behavior conflicts with the product architecture or owner requirement. “Use current Developer as the architecture baseline” does **not** mean copy its old UI, restore old source, remove Windows-native work, or undo the workspace-first/credential/component/multi-machine improvements.

Owner-control availability and model-operational readiness are separate states. The native Desktop may remain usable for setup, diagnostics and recovery when Edge/Tunnel/Runner connectivity is unavailable. In that condition the UI may say local controls are available, but it must not say Developer is ready for work or that remote/model connectivity is optional.

Ready for the product means the required model-connectivity path has passed: Edge/Worker routing/auth -> Tunnel -> selected Runner -> public MCP end-to-end. Repository-specific work may additionally require repository/execution-target/capability/lease readiness.

## Colors

The palette is role-driven and system-aware rather than a fixed light-only scheme.

### Primary

- **Product Accent:** follows the final Developer/Windows accent strategy selected during implementation. It is reserved for primary action, active navigation, focus/selection, and a small number of high-value interactive cues. Exact value is **[to be resolved during implementation]**.

### Neutral

- **Window Canvas:** system-aware base background for light/dark themes; exact values **[to be resolved during implementation]**.
- **Content Surface:** tonal surface used for grouped settings, details, and contained work; exact values **[to be resolved during implementation]**.
- **Raised/Interactive Surface:** used sparingly for controls or overlays that need depth; exact values **[to be resolved during implementation]**.
- **Primary Text / Secondary Text / Divider:** neutral roles with WCAG 2.2 AA contrast requirements; exact values **[to be resolved during implementation]**.

### Semantic

Success, warning, error, offline, connecting, and informational states use a stable semantic vocabulary. Color is always paired with text and/or icon/shape.

**The One Accent Rule.** Accent is a navigational and action signal, not decoration. A screen should not become a field of equally saturated controls.

**The Status Is More Than Color Rule.** Every operational status remains understandable in monochrome.

## Typography

**Primary UI Font:** Segoe UI Variable on supported Windows environments, with platform/system fallbacks online.
**Machine Text:** a legible system monospace family for paths, commands, IDs, hashes, code, and logs.

**Character:** restrained, contemporary, and highly legible. Type hierarchy should make page title, section title, body explanation, metadata, and machine text distinct without relying on heavy separators.

### Hierarchy

- **Page title:** confident but compact; should not consume dashboard-like vertical space.
- **Section title:** clear grouping signal, lighter than page title.
- **Body:** optimized for dense operational copy and explanations.
- **Label/metadata:** quieter, never all-caps by default merely to manufacture hierarchy.
- **Machine text:** isolated directionally and visually, but not visually louder than human-facing status.

Exact sizes, weights, line heights, and optical sizing are **[to be resolved during implementation and captured from the rendered system]**.

**The Human Language First Rule.** Technical identifiers support the explanation; they do not become the headline.

## Layout

Desktop and Online share one information architecture:

- Home
- Repositories
- Capabilities
- Learnings
- Connection
- Settings
- Help & diagnostics

The standard desktop composition uses a persistent left navigation pane/rail with a clear selected destination and a focused content region. Settings is a dedicated searchable surface rather than another card on a dashboard.

Content follows a single dominant reading path. Common actions stay visible; secondary or destructive actions move into context menus, overflow, expanders, or detail views. A decision point should normally expose no more than one primary action and a small number of secondary actions.

Repository detail navigation is:
- Overview
- Activity
- Plan
- Runs
- Settings

### Active work and repository context

When work is active, Home starts with **Active work** rather than generic machine cards. The user must be able to scan every active semantic session and immediately understand:
- human session title;
- repository;
- execution target;
- current task or next action when known;
- working / waiting / input required / interrupted state;
- last activity;
- active/deferred operations.

Repository context is persistent and obvious. On wide layouts a Current repository selector belongs in the stable shell/context header; on narrow layouts it becomes one accessible selector rather than disappearing into repository management.

Use the successful Codex Desktop mental model as a reference for hierarchy, not as a pixel/brand clone: projects/workspaces are stable first-class objects in the shell, work items/threads belong to those projects, and the focused main pane shows the selected work. For Developer, this becomes **workspace/repository -> active work/session -> Overview/Plan/Activity/Runs**. Technical utilities such as Credentials, Connection, Components, Capabilities, Learnings and Diagnostics support that work and must not outrank it in the primary navigation hierarchy.

On wide layouts, expose a persistent workspace/project section or equivalently direct workspace switcher in the stable shell, including a clearly visible Add workspace action. The primary Repositories surface must put **Add / Browse local / Clone from GitHub** in the page header, command bar or empty-state primary actions. Never hide foundational workspace creation/registration behind a generic collapsed details element such as 'Register or remove repositories'. On narrow layouts, preserve the same conceptual hierarchy in a compact accessible switcher/drawer.

The selector prioritizes active repositories, recent repositories, all local repositories, then the remote GitHub catalog/search. Changing selection changes context; it does not silently start execution.

Runner/machine choice is subordinate to the selected workspace. A lease is immutable and Runner-bound. A user-facing **Switch machine** interaction never mutates the current lease: it performs a guarded handoff from source Runner to target Runner and then creates/reuses a new lease on the target. The stable owner UI origin does not change during this flow.

For GitHub-backed workspaces, guarded handoff performs source-state validation, target clone ensure, authenticated fetch/prune and only a safe fast-forward pull when the target is clean and strictly behind. Dirty/ahead/diverged/no-upstream states are explicit blockers. Source dirty/ahead/diverged state also blocks a continuity claim until the normal Git workflow makes the intended state visible on GitHub. No automatic commit, push, reset, rebase, merge or conflict resolution is introduced by machine switching. If the source Runner is unavailable, the target may be brought to GitHub-visible latest only as an explicitly unverified-source continuation.

The same state vocabulary is visible to the owner and model: **Ready**, **Synchronizing**, or **Blocked**, with a concrete reason and an existing operation reference when a waitable operation already exists. Do not add a synchronization database or background queue solely for this flow.

Once a repository is selected, Overview, Activity, Plan, Runs, and Settings are immediately inspectable. Execution/runtime creation occurs at the action boundary that actually needs execution.

Repository rows use one primary selection affordance. Secondary commands—including model visibility, copy path, remove registration, and diagnostics—belong in an overflow/details/context menu. **Never place Hide from model directly beside the primary Select/Open action.**

### Activity live-state UX

Activity keeps the last known-good timeline visible during transient transport loss. The primary state language distinguishes:
- Live;
- Reconnecting;
- Origin unavailable;
- Sign-in/authorization required;
- Activity data incompatible;
- Recorded history.

A schema/contract problem is never labeled as a network disconnect. A tunnel health badge never substitutes for actual Activity/origin health.

Technical correlation IDs, raw event cursors, payload hashes, and lease identities stay behind progressive diagnostic disclosure.

### Components

Settings includes a first-class **Components** surface for secondary engineering capabilities.

Each component row answers:
- what capability this enables;
- Installed / Provided by system / Update available / Not installed / In use / Incompatible;
- installed and available version;
- source/compatibility details on disclosure;
- one obvious Install or Update action when relevant.

Recommended components are selected by default in first-run onboarding but may be deselected. Optional components may be added or removed later without reinstalling Developer. Update all compatible is a batch convenience action, never an excuse to install incompatible or unverified latest versions.

Responsive behavior changes topology rather than wrapping the desktop layout:
- wide web: expanded sidebar;
- constrained web/tablet: compact rail or collapsed pane;
- narrow web: accessible drawer/navigation pattern with content prioritized into one column.

The web UI is reviewed at 1440px and 390px, and must remain structurally sound across ordinary 1280-1600px desktop widths. Native Desktop adapts to Windows window resizing instead of copying mobile-web composition.

**The One Reading Path Rule.** Do not make the user visually arbitrate between several equal card grids when one ordered task flow is available.

## Elevation & Depth

Developer is flat/tonal by default. Depth communicates a real layer: navigation shell, dialog, flyout, temporary overlay, selected/raised interaction, or platform-native material.

Desktop may use current Windows materials such as Mica where the native shell and platform guidance make them appropriate. Online must not simulate Mica through generic blur/glass effects.

Shadows are structural, subtle, and rare. Exact elevation tokens are **[to be resolved during implementation]**.

**The Flat-by-Default Rule.** A container does not earn a shadow just because it is a rectangle.

### Phase 10 realized tokens

The shared web shell resolves the previously open visual tokens as follows:

- light canvas `#f5f5f7`, content surface `#ffffff`, raised surface `#f0f1f3`, selected surface `#e5f1fb`;
- dark canvas `#202020`, content surface `#292929`, raised surface `#323232`, selected surface `#183b58`;
- product accent `#0f6cbd` in light mode and `#60a5e8` in dark mode, reserved for primary action, active navigation, selection, and focus-adjacent cues;
- primary text `#202124` light / `#f3f3f3` dark, secondary text `#666b73` light / `#c3c3c3` dark;
- divider/border `#d9dadd` light / `#414141` dark;
- radius scale 6px, 10px, 14px; structural flyout/dialog shadow only;
- Segoe UI Variable Text / Segoe UI Variable / Segoe UI stack, with Cascadia Code/Cascadia Mono for machine text;
- persistent desktop navigation width 264px, top bar 52px, focused content width 1120px.

These are shared Online tokens. Native Desktop may substitute current Windows system materials/accent integration in Phase 11 where platform guidance requires it, while preserving the same hierarchy, spacing intent, semantics, and state vocabulary.

### Phase 11 native Desktop realization

Phase 11 keeps the Phase 10 information architecture and visual system intact inside a native Windows host rather than inventing a second Desktop UI:

- WinUI owns the actual window, caption/title-bar integration, system backdrop, activation, tray, notifications, native folder picker and lifecycle behavior. The shared Phase 10 navigation and page hierarchy remain inside the packaged WebView2 content;
- Mica is used only as a native structural backdrop. The embedded owner UI remains flat/tonal and does not add simulated glass or blur;
- the shared UI can follow System, Light or Dark. On Desktop the selected theme is also synchronized to WinUI so native chrome and WebView content stay coherent;
- closing the window hides it to the tray. This is a shell lifecycle action only: it does not stop the Developer Agent, Tunnel or durable jobs;
- native destructive/lifecycle actions remain deliberate. Agent restart is a two-step action with explicit consequences; ordinary close and Tunnel reconnect do not masquerade as application restarts;
- the native FolderPicker preserves the selected Windows or WSL UNC path. WSL namespace/distribution context is shown to the user, while provider-native Runner path translation remains outside the presentation layer;
- WebView2 uses one per-instance profile under Developer state. It is not shared with the automation browser or a personal browser profile;
- Desktop-only capabilities appear contextually inside the same shared Settings/Help/Repository surfaces. There is no parallel native sidebar, settings tree or diagnostics hierarchy.

Phase 11 source is designed for ordinary Windows resizing rather than a mobile-Web emulation of Desktop. The same accessibility semantics, status vocabulary, RTL/LTR handling and human-language-first rules remain binding.

## Setup & First-Run Provisioning

The Windows release presents one continuous setup journey while keeping installation mechanics and secret-bearing product configuration as separate internal authorities.

The signed `DeveloperSetup.exe` owns only machine installation concerns:
- destination folder on an owner-selected suitable local drive;
- architecture/payload selection;
- shortcuts/startup integration where appropriate;
- sparse/external package identity registration where required;
- repair/update/uninstall registration;
- launch into Developer onboarding when installation completes.

The shared ui/ source owns onboarding. It renders identically in Desktop WebView2 and Online where the same state is relevant; there is no second installer-specific settings implementation. Desktop-only capabilities such as the native folder picker are progressive enhancements inside the same information architecture, not a second product.

The Online deployment has a single owner SPA at exact `<public-origin>`, and the same exact origin is the MCP URL. `/r/<runner-slug>` is internal managed Runner transport, never a second SPA or a user-configured MCP address. Public navigation may remember selected Runner/workspace in client state or non-authoritative URL state, but it must not manufacture per-lease/per-Runner public origins.

For v7 development, the Preview remote plane is isolated from the existing Developer: separate Preview install/state plus separate Runner identity/origin, Worker, Tunnel and temporary public origin. The accepted v7 release remains side-by-side permanently rather than cutting over the existing Developer. It uses the independent Windows package identity `Developer.V7`, semantic version `7.0.0`, state/Runner identity `mcp`, final shared owner UI/MCP origin `https://mcp.7x0.ir`, internal Runner origin `https://runner-mcp.7x0.ir`, and v7-owned Worker/Tunnel resources. No v7 lifecycle action may uninstall, replace, or repoint the existing Developer. Every successor acceptance/release namespace (for example D8) must also be side-by-side and must not reuse the D7 package identity, install/state root, transport slug or preferred port; its slug-derived default public origin, Runner origin, Worker and Tunnel identities must therefore remain distinct from D7 as well.

The Preview remote plane is not a secondary optional feature. It is the isolated acceptance instance of the same required model-connectivity architecture as current Developer. Local Desktop/control availability before that plane is configured is a setup/recovery condition, not product readiness.

While onboarding is incomplete or in setup recovery, normal product navigation is hidden or inert except for safe setup/help/recovery actions. The owner must not see a full normal Home/Repositories/Capabilities shell that suggests the workspace is ready while setup is still blocked.

Credential presentation is intentionally owner-transparent. There is exactly one canonical owner credential surface. Every stored owner-managed token is shown in full clear text by default and remains directly editable/copyable; password masking and Reveal/Hide controls are forbidden for these token values. Other workflows may consume or link to this authority, but must not create duplicate token-entry/management surfaces. Security applies to storage and propagation boundaries (no token in logs, CLI, URLs, Activity, model context or non-owner surfaces), not to hiding the value from the authenticated owner.

The first-run flow follows one reading path with a visible stepper and resumable progress:

1. **Network** — choose System, Direct or Manual application networking first. On this release machine the owner-selected Manual HTTP proxy is `127.0.0.1:10808`; loopback remains bypassed. Network reachability and authentication are separate states, and application HTTP proxying must not be misrepresented as automatic Cloudflare Tunnel proxying.
2. **Cloudflare** — add/validate the Cloudflare owner credential, choose account/zone, then explicitly provision or safely reuse the v7-owned Worker/Tunnel/Access resources. Both a valid credential and completed remote provisioning are required; stale remote configuration never unlocks later steps after the credential is removed.
3. **GitHub** — enter/validate the GitHub credential, show the authenticated repository catalog, and optionally select repositories to clone. Listing does not clone. GitHub remains locked until Cloudflare credential + remote provisioning are both ready.
4. **Workspace** — choose the canonical Windows repository root with a native folder picker and choose Windows or WSL 2 execution. This step remains locked until GitHub is validated.
5. **Components** — show Recommended and Optional capabilities only after the workspace/root is valid. Reuse a compatible system install or exact verified cache before any network download; download only a missing/incompatible selected artifact and verify it before activation.
6. **Review & Verify** — show the chosen install path, network mode, repository root, execution target, non-secret GitHub/Cloudflare identity, component readiness and public endpoint. Verify the protected Edge/Worker -> Tunnel -> Runner -> public MCP path. A 401/403 authentication challenge is not an Offline network state.
7. **Ready** — enter the same main Developer UI only after required model connectivity is verified. While blocked, setup tasks that depend on unfinished prerequisites are visibly **Cannot start yet** and are not actionable; Network, Help and Recovery remain available.

Setup pages use the existing Quiet Native Workbench visual language rather than a generic legacy installer aesthetic: restrained hierarchy, one primary action per step, inline validation, human-language errors, progressive disclosure of advanced details, keyboard/focus accessibility, System/Light/Dark coherence, and no raw provider payloads as the default experience.

Secrets are never placed in installer command lines, install logs, URLs, repository remotes, or plain-text resume state. If setup is interrupted by app close, WSL install/reboot, network loss, or authentication failure, the journey resumes from persisted non-secret progress and secure credential authorities instead of starting over.

Repository catalog rows communicate remote/local state without excessive badges. A repository may be:
- available remotely;
- cloning;
- local and registered;
- local with remote updates available;
- unavailable due to credential/permission state.

The model and owner see the same repository identity. A remote repository does not become a local Project until an explicit UI or model action materializes it.

## Shapes

The form language is softly geometric and Windows-compatible. Use a small coherent radius scale rather than one radius on every element.

- Navigation selection, settings rows, controls, menus, and dialogs should feel related.
- Status pills/chips are used only when compact status is genuinely useful; they are not the default representation for every metadata field.
- Borders are quiet separators, not the primary visual architecture.
- Touch/click targets follow platform expectations even when visual chrome is compact.

Exact radius and stroke values are **[to be resolved during implementation]**.

## Do's and Don'ts

### Do:
- **Do** make the current location and current system state immediately obvious.
- **Do** present Connection as a human-readable path before exposing provider details.
- **Do** make Settings searchable, grouped, single-column, and progressively disclosed.
- **Do** show the effective execution environment when it changes how repository work runs.
- **Do** make execution-environment controls capability-driven by host platform: Windows may show Native Windows/PowerShell and WSL distributions; a future Ubuntu build initially shows only Native Linux and must not display dead PowerShell/WSL controls.
- **Do** let an owner-requested model action change the current repository's execution environment through the same state authority as the UI, and surface the resulting target/reopen state clearly.
- **Do** keep Desktop and Online recognizably the same product while respecting host-native behaviors.
- **Do** make Active work and Current repository immediately visible when they matter; the user should not reconstruct session-to-repository mapping from diagnostics.
- **Do** preserve last-good Activity during reconnect and distinguish transport failure from incompatible data.
- **Do** keep rare or potentially disruptive repository commands in secondary commanding surfaces rather than beside the primary selection action.
- **Do** present components as understandable capabilities with install/update state, not as a raw dependency/package list.
- **Do** support system/light/dark themes, reduced motion, RTL/LTR, keyboard navigation, and visible focus from the beginning.
- **Do** use empty, loading, error, success, and recovery states as designed product states rather than fallback text.

### Don't:
- **Don't** port the current flat top-button navigation into Desktop.
- **Don't** place release version, MCP revision, lease tokens, hashes, or raw provider payloads in the main visual hierarchy.
- **Don't** use raw JSON or log output as the first diagnostic experience.
- **Don't** make every piece of data a bordered card or badge.
- **Don't** use a generic admin-dashboard visual language.
- **Don't** couple owner navigation to model visibility.
- **Don't** imply a full application restart when only one repository runtime must reopen.
- **Don't** silently change Windows/WSL target, WSL distribution, or failure fallback.
- **Don't** require a runtime/lease-opening ceremony merely to inspect a repository's Activity, Plan, Runs, or Settings.
- **Don't** place `Hide from model` next to the primary repository Select/Open action.
- **Don't** clear useful Activity content merely because its live transport is reconnecting.
- **Don't** maintain separate Desktop and Online implementations of Active work, repositories, Activity, Components, or onboarding.
