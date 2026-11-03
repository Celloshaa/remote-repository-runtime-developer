# Developer Architecture

This document describes the current product architecture. Historical standalone Linux, Termux, Android, universal-installer, and cross-platform promotion architectures are not supported and are not retained.

## 1. Product boundary

Developer is one Windows product.

- `Developer.exe` is the sole public executable and startup authority.
- `DeveloperSetup.exe` is the sole installable release artifact.
- Runner is an internal supervised component.
- Desktop is part of the Windows product and owns user-facing local control.
- Edge is the public Cloudflare boundary.
- `repository-setup.exe` is an internal Windows bootstrap/onboarding helper with exactly two commands.
- There is no Linux, Termux, or Android product variant.

WSL 2 is an execution environment selected from the Windows product. It does not create a second product/runtime authority.

## 2. Single resource authority

Developer-managed physical paths are resolved by one Installation/Resource/Component Resolver.

Each resolved resource carries:

- logical identity;
- management class;
- concrete physical path;
- optional version/integrity/compatibility metadata;
- explicit authority metadata.

Developer, Desktop, Runner, Browser, Cloudflared, Shrimp, Node, GitNexus, managed jobs and components do not independently synthesize physical paths.

System-managed resources are explicit exceptions, not fallbacks.

## 3. Startup architecture

Installer/bootstrap writes explicit package/config/startup authority.

`Developer.exe`:

1. resolves the active installation/resources;
2. validates required release/integrity metadata;
3. starts Desktop/product services;
4. launches and supervises the internal Runner;
5. provides recovery/restart through the product control plane.

Runner does not independently discover itself from executable siblings, AppData, Temp, Run keys, or package-root guesses.

## 4. Repository and lease architecture

Repository registration is owner-controlled.

Opening a repository resolves one canonical repository and creates one immutable lease snapshot. The snapshot contains the exact:

- repository identity/path;
- execution target;
- provider/catalog configuration;
- resource bindings;
- relevant runtime configuration.

Required initialization failure rejects the open. No partial lease is published.

A live lease does not mutate when later settings change; a later lease sees the new state.

## 5. Execution target architecture

A repository lease selects exactly one execution target:

- native Windows; or
- one explicit WSL 2 distribution.

Native Windows uses Windows process/path/filesystem semantics.

WSL execution is launched through Windows-owned `wsl.exe` integration. The selected distribution is exact and must be installed as WSL 2. Paths are translated with provider-native mechanisms such as `wslpath`; Developer does not synthesize mount paths.

Durable jobs persist the resolved target. Changing settings cannot migrate a running job.

WSL helper bytes packaged under the Windows installation are internal component resources. They are not a Linux release artifact and have no independent installation lifecycle.

## 6. Platform primitives

Host process, job, filesystem-observation, locking and shell ownership semantics are implemented by the host platform layer.

On Windows this includes native Windows process ownership, Job Objects, directory observation and locking primitives.

WSL child execution remains owned from the Windows side and must not require a persistent Linux Developer daemon or systemd service.

## 7. Workspace architecture

Workspace is the semantic execution boundary.

A Work Session belongs to exactly one Workspace:

- Repository Workspace; or
- durable Ephemeral Workspace.

Workspace-owned state includes:

- Activity;
- Journal;
- Plan projection;
- executions;
- logs;
- resume/continuity state.

Workspace promotion is explicit, owner-authorized and transactional. Failed promotion leaves the original Workspace intact.

No last-repository fallback, fake Project, or automatic Git initialization is allowed.

## 8. Activity architecture

Activity has one authoritative journal and one live transport.

The Runner owns Activity production/journaling. Live delivery flows through the existing Edge/Desktop trust boundaries without polling and without a second history authority.

Revision-based resume must not duplicate snapshots/events.

Recovery may repair only provably incomplete trailing journal records. Interior corruption remains visible/detectable.

## 9. Planning and learning authority

Shrimp is the sole persisted implementation-plan authority.

Learning uses one store with explicit global/project scope. Neither UI nor setup creates a second planning or learning database.

## 10. Provider architecture

The Runner owns provider discovery/execution for repository work.

Local provider execution is bound explicitly to either:

- repository execution target; or
- host/system target where the provider contract requires it.

Remote HTTP providers are host-independent.

Provider configuration, credentials and membership are separate authorities. Secret values do not enter ordinary runtime snapshots, Activity, logs, or non-secret config files.

## 11. Remote access architecture

Cloudflare Edge is stateless with respect to repository execution authority.

Cloudflare onboarding provisions:

- Worker;
- exact public origin;
- Tunnel;
- DNS;
- Access configuration;
- exact Runner mappings.

Cloudflare Access authorization/session behavior is separate from MCP OAuth grant/token lifecycle.

ConnectionProfile identity is exact across issuer, resource/public origin and OAuth client identity. A failure/revocation for one profile does not invalidate unrelated profiles.

## 12. Browser architecture

Browser is an optional Windows-product capability.

Developer owns only the narrow browser launch/attach/resource boundary. The browser profile is persistent and separate from the user's ordinary browser profile.

When WSLg is selected, Browser resources/processes may be inside the selected WSL environment while remaining a Windows Developer capability. This does not create a Linux product/runtime authority.

## 13. Desktop and UI architecture

Desktop is the native Windows owner-control surface.

The web/owner UI and Desktop project the same authoritative product state; they do not persist a second copy of repository, plan, Activity, execution or connection authority.

Repository workspace navigation is explicit. Switching context clears/invalidates stale repository-derived projections and late responses from a previous context.

## 14. Build and release architecture

Rust `xtask` owns source/Contract/static verification and the Windows Edge/onboarding helper build.

`desktop/packaging/Build-WindowsRelease.ps1` is the sole installable-package builder.

There is no universal package builder and no release target matrix spanning Linux/Android.

Current Windows target authority:

```text
x86_64-pc-windows-msvc
```

Additional Windows MSVC targets may be conditional/future product targets, but unsupported platforms cannot be smuggled in as compatibility targets.

Colab is source-check-only.

## 15. Deployment architecture

A candidate is staged side-by-side and validated before cutover.

Relocation tests independently vary Developer-managed roots to prove no stale physical-path authority.

Final deployment is a minimal atomic switch with prevalidated rollback. Source verification, package verification and live/production acceptance are separate claims.
