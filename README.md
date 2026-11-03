# Remote Repository Runtime

Current source release is defined only by `release.toml`; acceptance remains evidence-gated by `VERIFICATION.md`. Release numbers follow Semantic Versioning 2.0.0.

Remote Repository Runtime exposes owner-controlled repositories and configured child MCP tools through a thin Rust Runner and public Cloudflare Edge. `runtime.json` owns project/server/skill configuration; Shrimp owns persisted implementation plans.

## Release artifact

Every release produces one deployment-neutral executable:

```text
dist/release/repository-runtime-<version>.run
```

It is built exactly once from one clean committed XMCP source snapshot. The exact same SHA-256 bytes are promoted to every installation target; Developer/CarbonWSL never rebuilds a promoted release.

The recipient does not need Node, pnpm, Rust, Wrangler or Cloudflare CLI. The universal file selects and verifies its embedded target-native setup payload and setup validates/reuses or installs its pinned runtime prerequisites.

## Fresh install

```text
chmod +x repository-runtime-<version>.run
./repository-runtime-<version>.run
```

Fresh setup asks for Cloudflare account/token and the exact instance deployment identity. Accepted values are persisted as installation state; runtime never reconstructs identity from a hard-coded naming convention.

## Forward update

```text
./repository-runtime-<version>.run update --instance <instance>
```

A newer supported release updates the existing instance in place. It preserves the existing instance/slug/public and Runner origins/Worker/Tunnel/listener/service identity, stored credentials, `RUNNERS`, `runtime.json` projects/server/Skill membership, Developer Learning and owner-managed secret files, and repository files. Only release-owned executable/module/UI bytes and setup-owned current-schema metadata are replaced.

Downgrade is rejected before mutation. Setup-time state migration is forward-only and exists only to move setup-owned installation metadata into the current schema; it does not retain old protocol/runtime execution paths.

For an explicitly Edge-only backward-compatible change, the phone can update only the existing Worker without rebuilding/restarting the Runner:

```text
cargo xtask edge-build
target/release/repository-setup edge-update --instance <instance>
```

`edge-build` requires a clean committed source snapshot and builds no Runner target. By default it builds the updater for the build host; `edge-build --target <supported-target>` builds that same Edge payload into an updater for one supported deployment target, so heavy Edge/UI/Rust work can stay on Colab while a phone only executes the resulting ARMv7 updater. The Edge updater preserves Worker identity, `RUNNERS`, Access/Tunnel/DNS and local services; `install.json.release` remains the local Runner version until a later full update aligns it.

## Instance layout

```text
~/.config/repository-runtime/instances/<instance>/
  install.json
  cloudflare.token
  tunnel.token
  repository-runner
  cloudflared
```

Linux services are instance-qualified:

```text
repository-runner@<instance>.service
repository-tunnel@<instance>.service
```

Different instances have independent state, listeners, secrets and service lifecycle.

## MCP surface

Connect an OAuth-capable MCP host to the installation's public origin (Developer: `https://mcp.dev.7x0.ir`). Discover `/.well-known/oauth-protected-resource`, then the advertised issuer's `/.well-known/oauth-authorization-server`. Developer's current issuer is the public origin, with `/authorize`, `/oauth/token`, and `/oauth/register`; the official Cloudflare Workers OAuth provider supports CIMD and dynamic registration with PKCE. Cloudflare Access authenticates the owner at `/authorize`, so a subsequent Cloudflare account login is expected.

A connection that starts at `arshamdadvand.cloudflareaccess.com/cdn-cgi/access/oauth/authorization` still selects the former Access Managed OAuth issuer. Its clients belong to that former issuer and cannot be reused at the current issuer. Recreate the host's MCP app/connector against the public origin with fresh OAuth discovery and registration; remove any manually supplied former issuer endpoints or client credentials. For published host apps, follow the host's recreate/republish procedure. If the new connection still selects the former endpoint, inspect the host's saved app configuration and discovery response before changing server authentication. Do not enable root Access Managed OAuth over Developer's current OAuth server: Cloudflare documents that it overrides the server's own authentication challenge.

Successful acceptance requires owner login and consent, a resource-bound PKCE token exchange at the advertised token endpoint, and authenticated tool discovery/calls. Reaching login or returning correct discovery metadata alone does not prove the full connection works.

For ChatGPT's “Authentication succeeded, action discovery failed” error, check the saved **MCP server URL** first: use `https://mcp.dev.7x0.ir`, without `/authorize`, `/oauth/token`, or `/r`. `/authorize` is the browser authorization endpoint; `/r` is the owner UI. Neither is the public MCP tool endpoint. Successful OAuth can therefore coexist with a connection pointed at the wrong endpoint. Repeated `/.well-known/oauth-protected-resource/authorize` lookups followed by no MCP `POST /` are evidence to check that configuration, rather than evidence of a rejected tool schema. After correcting the saved server URL, refresh its tool catalog; if it still fails, inspect the actual MCP request/response before choosing a protocol or schema correction.

The public Edge exposes exactly six tools, in order:

1. `manage_runners`
2. `manage_projects`
3. `open_repository`
4. `get_logs`
5. `invoke`
6. `close_repository`

Managed/local Runner `tools/list` contains exactly `manage_projects`, `open_repository`, `invoke`, and `close_repository`.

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

The older `cargo xtask build/package/verify-release/promote/verify-deployment` commands are retained only as legacy Linux/Termux compatibility tooling and do not define current Windows release acceptance. Colab is a source-check utility only and must not produce release artifacts.

`pnpm` and repository Node scripts are leaf implementation tools used by `xtask` and the Windows packaging script; they are not alternate product release orchestrators. Windows packaging requires one clean committed source snapshot and records exact source/artifact provenance.

Authority order:

```text
CONTRACT.json -> LIFECYCLE.md -> ARCHITECTURE.md
```

`VERIFICATION.md` defines release gates. `EVIDENCE.md` records observations and never overrides architecture. Canonical `main` intentionally contains no active handoff or persisted Shrimp plan; new work starts from the current owner request and the current authorities above.
