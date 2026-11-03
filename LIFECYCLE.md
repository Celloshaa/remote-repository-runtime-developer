# Developer Lifecycle

This document defines the current lifecycle. Historical Linux, Termux, Android, universal-installer, and cross-platform promotion flows are not part of the product contract.

## 1. Platform and release boundary

Developer is a Windows product.

- `Developer.exe` is the sole public executable and startup authority.
- `DeveloperSetup.exe` is the sole installable release artifact.
- The internal Runner is launched and supervised by Developer.
- `repository-setup.exe` is an internal Windows helper, not a second installer.
- There is no standalone Linux, Termux, or Android product, installer, release target, or promotion path.
- WSL 2 is an execution target selected from the Windows product. Linux-format helper bytes carried for WSL are internal Windows resources, not a Linux release.

## 2. Windows installation and update

The release pipeline is `desktop/packaging/Build-WindowsRelease.ps1`.

A candidate is built from one clean committed source snapshot. The signed installer provisions the owner-selected installation/state roots and invokes:

```text
repository-setup.exe desktop-bootstrap --config-dir <dir> --install-root <dir>
```

Desktop invokes:

```text
repository-setup.exe desktop-onboarding --config-dir <dir>
```

No other setup command exists.

Updates are staged side-by-side, validated, and cut over atomically only after the integrated acceptance gates are green. No in-place cross-platform migration, universal artifact promotion, or downgrade compatibility path exists.

## 3. Resource and startup authority

The Installation/Resource/Component Resolver owns Developer-managed physical paths. Startup and runtime consumers resolve logical resources through that authority rather than synthesizing sibling, AppData, Temp, or package-root paths.

System-managed exceptions, such as system Git or Microsoft WebView2 where explicitly configured as system-managed, are not Developer storage authorities.

`startup.json` and package/config metadata carry the concrete startup/resource registration needed by Developer and the internal Runner.

## 4. Execution target lifecycle

Every repository lease resolves one immutable execution target:

- native Windows; or
- one explicit installed WSL 2 distribution.

A lease never silently switches targets. Durable jobs persist the captured target and continue on it even if later settings change.

WSL execution is entered through Windows-owned `wsl.exe` integration. Developer does not install or supervise a standalone Linux Developer daemon or systemd service. Repository path conversion is provider-native; Developer does not synthesize `/mnt/<drive>` paths.

## 5. Cloudflare onboarding and remote access

Desktop onboarding gathers owner-selected Cloudflare account/zone/identity settings and applies them through the Windows helper. The helper provisions the Worker, Tunnel, DNS, Access configuration, and exact Runner mapping while preserving secret boundaries.

Cloudflare Access session state and MCP OAuth grant/token state are separate authorities.

The Windows package builds the pinned Cloudflared source and Developer proxy patch. There is no separate Linux or Termux Cloudflared package.

## 6. Pre-lease and repository lifecycle

Before a repository is opened, the owner can inspect Runner/repository state without creating a lease.

`manage_projects` owns repository registration and repository-level configuration.

`open_repository`:

1. resolves the canonical repository;
2. validates configured providers and required resources;
3. snapshots immutable lease/runtime state;
4. resolves the execution target;
5. publishes the lease only after required initialization succeeds.

A failed open publishes no partial lease.

## 7. Invocation and durable execution

`invoke` routes through the immutable lease snapshot and preserves provider ownership boundaries.

Foreground calls are request-scoped. `manage_execution` creates durable jobs that are repository/job keyed and independently observable. Jobs are not assumed complete because observation stops; workflows that depend on completion observe the same job to a terminal state.

## 8. Workspace, Activity, and plan authority

A Work Session belongs to exactly one Workspace. Repository and durable ephemeral Workspaces own their Activity/Journal/Plan/execution/log/resume state.

Shrimp remains the sole persisted implementation-plan authority.

Activity has one authoritative journal and one live delivery path; no polling mirror, terminal-copy history, or second Activity database is introduced.

## 9. Learning and skills

Learning uses the existing single store with explicit global or project scope. Skills and provider membership are resolved from the current runtime/configuration authority; no setup-time Linux package manager or alternate skill installation path exists.

## 10. Browser capability

Browser is an optional capability of the Windows product. When configured for WSLg, the browser process/profile may live inside the selected WSL environment, but ownership and lifecycle remain a Windows Developer capability. This does not create a Linux product release.

## 11. Colab

Colab is source-check-only. It may materialize exact source and run supported source verification, but it must not build, package, promote, install, or publish a product release.

## 12. Release sequence

The current release sequence is:

1. freeze one clean source commit;
2. run source/static/unit verification;
3. regenerate and verify Contract-derived files;
4. run Windows package preparation and build gates;
5. build the signed Windows candidate with `Build-WindowsRelease.ps1`;
6. validate the candidate side-by-side, including startup, resource relocation, Workspace/Activity/Auth and WSL-as-Windows-capability checks;
7. verify rollback readiness;
8. perform the minimal atomic live cutover only when all required gates are green;
9. immediately reverify Developer, Runner, Tunnel, OAuth, Activity and repository operation.

There is no `cargo xtask package`, `verify-release`, `promote`, or `verify-deployment` lifecycle.
