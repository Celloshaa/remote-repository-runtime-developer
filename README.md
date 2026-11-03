# Remote Repository Runtime

Current source release is defined only by `release.toml`; acceptance remains evidence-gated by `VERIFICATION.md`. Release numbers follow Semantic Versioning 2.0.0.

Remote Repository Runtime exposes owner-controlled repositories and configured child MCP tools through a thin Rust Runner and public Cloudflare Edge. `runtime.json` owns project/server/skill configuration; Shrimp owns persisted implementation plans.

## Windows release

The product has one installable release artifact:

```text
dist/windows/DeveloperSetup.exe
```

`desktop/packaging/Build-WindowsRelease.ps1` builds it from one clean committed source snapshot. The installer is signed and installs `Developer.exe`, the sole public executable. Runner, Desktop support files, Browser, Cloudflared and other managed components are internal product resources.

There is no standalone Linux, Termux or Android release, no universal `.run` installer, and no cross-platform promotion command.

## Installation and updates

Run `DeveloperSetup.exe` on Windows. The installer provisions the selected installation/state roots and invokes the internal `repository-setup.exe desktop-bootstrap` helper. Developer Desktop invokes `repository-setup.exe desktop-onboarding` when the owner configures Cloudflare remote access.

`repository-setup.exe` intentionally exposes only those two Windows-owned commands. It is not a second installer or release authority.

Updates are staged and cut over through the Windows product pipeline. Unsupported downgrade/cross-platform migration paths are not retained.

## Windows and WSL execution

WSL can be selected as an execution target from the Windows product. Any Linux-format helper bytes carried under the Windows package exist only to service that Windows WSL capability; they are not a Linux product, installer, release target or deployment authority.

## MCP surface

Connect an OAuth-capable MCP host to the installation's public origin (Developer: `https://mcp.dev.7x0.ir`). Discover `/.well-known/oauth-protected-resource`, then the advertised issuer's `/.well-known/oauth-authorization-server`. Developer's current issuer is the public origin, with `/authorize`, `/oauth/token`, and `/oauth/register`; the official Cloudflare Workers OAuth provider supports CIMD and dynamic registration with PKCE. Cloudflare Access authenticates the owner at `/authorize`, so a subsequent Cloudflare account login is expected.

A connection that starts at `arshamdadvand.cloudflareaccess.com/cdn-cgi/access/oauth/authorization` still selects the former Access Managed OAuth issuer. Its clients belong to that former issuer and cannot be reused at the current issuer. Recreate the host's MCP app/connector against the public origin with fresh OAuth discovery and registration; remove any manually supplied former issuer endpoints or client credentials. For published host apps, follow the host's recreate/republish procedure. If the new connection still selects the former endpoint, inspect the host's saved app configuration and discovery response before changing server authentication. Do not enable root Access Managed OAuth over Developer's current OAuth server: Cloudflare documents that it overrides the server's own authentication challenge.

Successful acceptance requires owner login and consent, a resource-bound PKCE token exchange at the advertised token endpoint, and authenticated tool discovery/calls. Reaching login or returning correct discovery metadata alone does not prove the full connection works.

For ChatGPT's “Authentication succeeded, action discovery failed” error, check the saved **MCP server URL** first: use `https://mcp.dev.7x0.ir`, without `/authorize`, `/oauth/token`, or `/r`. `/authorize` is the browser authorization endpoint; `/r` is the owner UI. Neither is the public MCP tool endpoint. Successful OAuth can therefore coexist with a connection pointed at the wrong endpoint. Repeated `/.well-known/oauth-protected-resource/authorize` lookups followed by no MCP `POST /` are evidence to check that configuration, rather than evidence of a rejected tool schema. After correcting the saved server URL, refresh its tool catalog; if it still fails, inspect the actual MCP request/response before choosing a protocol or schema correction.

The public and managed/local MCP catalogs are generated from the current `CONTRACT.json`; do not rely on copied historical tool counts/order in documentation. Query the actual candidate's `tools/list` / `server/discover` and reconcile against generated contract artifacts. During the active P8 Thin Edge migration, the model-facing flow remains one public origin while Runner-bound protocol authority moves fully to Runner/`rmcp` and genuine Edge-owned capabilities remain under one Control MCP authority.

When the public Edge returns `RunnerUnreachable`/HTTP-downstream failure, call `manage_runners` with `action="diagnose_runner"` for Cloudflare Tunnel/connectivity evidence and exact self-discovering recovery commands. Public/managed `get_logs` is Edge-owned and remains usable while the Runner/device is offline.

Runner project/configuration state is authoritative. Configuration mutation commits that truth directly; live leases keep immutable usable snapshots and later leases see the new configuration. Reopening the same canonical repository resumes the existing live lease. Required child initialization/catalog failure rejects open clearly; no partial lease is published.

Each lease exposes Runner-owned `shell`, `write`, `edit`, `load_skill`, `manage_execution`, `manage_learning`, `manage_credentials`, and `verify_engineering`, plus configured child tools, through `invoke`. Managed jobs are independent durable executions; foreground calls remain request-scoped. Shrimp is the sole planning authority. Every lease receives the compact release-owned Engineering Constitution even with no optional skills; detailed workflow/reference resources are available on demand. `verify_engineering` requires realistic evidenced alternatives, or a justified explanation when none apply; one alternative compares against the separately recorded selection.

`manage_learning record-or-update` requires explicit `scope`: `global` for verified lessons reusable across repositories on this Runner instance; `project` for facts depending on the current repository. Retrieval includes global and current-project records. The mandatory constitution requires a compounding decision after meaningful work: search duplicates, record valuable verified lessons, and skip obvious, temporary, unverified or already encoded information. Existing records/migration are preserved.

The owner UI at `/r` enters repository workspaces with repository titles, Overview/Plan/Executions/Learnings navigation and refreshable `#workspace` links. Global settings and Runner diagnostics remain global. Plan inspection uses persisted Shrimp state without creating a lease or implying agent execution.

## Development and release

Current product acceptance and installable release output are Windows-only. The source/static/unit gate remains Rust `xtask`; signed installable packaging is owned by `desktop/packaging/Build-WindowsRelease.ps1` and currently ships the x64-compatible Windows payload.

```text
cargo xtask version <X.Y.Z>
cargo xtask sync
cargo xtask check
cargo xtask edge-build   # internal helper used by the Windows packaging pipeline
cargo xtask test
```

Standalone Linux/Termux/Android release commands and cross-platform promotion tooling do not exist. Colab is source-check-only and cannot produce a release artifact.

`pnpm` and repository Node scripts are leaf implementation tools used by `xtask` and the Windows packaging script; they are not alternate product release orchestrators. Windows packaging requires one clean committed source snapshot and records exact source/artifact provenance.

Authority order:

```text
CONTRACT.json -> LIFECYCLE.md -> ARCHITECTURE.md
```

`VERIFICATION.md` defines release gates. `EVIDENCE.md` records observations and never overrides architecture. Canonical `main` intentionally contains no active handoff or persisted Shrimp plan; new work starts from the current owner request and the current authorities above.
