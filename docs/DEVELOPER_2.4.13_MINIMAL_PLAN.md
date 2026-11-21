# Developer 2.4.13 Minimal Repair and Release Plan

Status: implementation and verification complete through the 2.4.13 source candidate. The five-record Runs repair is complete; GitNexus readiness, Terminal cwd, personal-media credential/version fixes and focused regressions are implemented; release identity is 2.4.13 / package 9.0.15; focused Rust tests, personal-media release-preparation checks, cargo check, cargo xtask check and post-edit GitNexus impact are green. The next step is exactly one canonical Windows 10 x64 release build; activation/update and live acceptance have not started.

## Goal

Deliver Developer 2.4.13 with the smallest source change set, focused Rust verification at the change points, one consolidated repository gate, one canonical Windows 10 x64 release build, and one live activation/acceptance path.

## One-time state repair: managed execution after repository relocation

The current project was moved from `C:\Users\Arsham\Desktop\developer\source` to the canonical `C:\Users\Arsham\Developer\Repositories\developer`. The workspace/project ID is intentionally path-independent, so the same `jobs_state` directory remains in use while five existing `state.json` records still contain the old canonical path. `runner/src/host_job.rs::validate_state` rejects those records because `state.repository` does not equal the current canonical repository path.

Verified current inventory:

- exactly five job records in the current workspace state directory;
- all five have `state=complete` and the old Desktop repository path;
- all five `result.json` files exist and their SHA-256 values match `state.result_sha256`;
- all five `awareness.pending` markers and `.pending` index entries exist;
- `.active` is empty and `.history-v1` contains all five job IDs;
- no `mcp-events/subscriptions.json` exists for this instance.

Required one-time repair:

- update only the `repository` field in those five `state.json` files to the current canonical repository path `\\?\C:\Users\Arsham\Developer\Repositories\developer`;
- perform each update under that job's exclusive lock and use an atomic temporary-file replacement;
- preserve every other state field and all job IDs;
- preserve `result.json`, `host.log`, `tool-correlation.json`, `executor`, `awareness.pending`, `.pending`, `.history-v1`, and `.active` exactly as they are;
- do not delete Runs history, job records, result payloads, logs, or pending delivery obligations;
- do not alter `runner/src/host_job.rs` for this one-time current-instance repair.

Stop if any record is not complete, has a mismatching result hash, has an unexpected repository path, or a new active job appears. Do not migrate that record automatically. After the batch, the consolidated verification pass must prove Runs listing, status, output retrieval and pending-terminal visibility work for all five records.

## Mandatory source changes

### 1. GitNexus readiness cancellation

File: `runner/src/readiness.rs`

Current ownership boundary: the `tokio::select!` around lines 91-94 that races `cancellation.cancelled()` against `process.output()`.

Current behavior:

```rust
let output = tokio::select! {
    _ = cancellation.cancelled() =>
        return json!({"state":"unknown", ... "Readiness was cancelled; repeat the read-only query."}),
    output = process.output() => output,
};
```

Required semantic transformation:

- keep the official GitNexus `status --json` subprocess and receipt mapping unchanged;
- keep explicit request cancellation supported;
- change only the selection/lifetime behavior so a normal short-lived status process cannot be reported as cancelled spuriously;
- process completion must win when the status result is already available, while true cancellation still terminates a still-pending status process;
- do not change shared rmcp/native/core cancellation behavior;
- do not add retry loops, polling, cached readiness state, arbitrary sleeps/timeouts or a second readiness authority.

Implementation is chosen by one focused regression at this exact boundary, not by trial-and-error edits.

Focused tests:

- normal status subprocess returns a receipt without cancellation;
- explicit cancellation still produces the documented cancelled/unknown result;
- simultaneous/near-simultaneous process completion and cancellation prefers a completed process result;
- existing stale/missing/indexing-required/error receipt mapping remains unchanged.

### 2. Terminal new-PTY Windows cwd normalization

File: `runner/src/runtime.rs`

Current code:

```rust
adapted.insert(
    "working_directory".into(),
    Value::String(execution.repository_path(repository)),
);
```

Required transformation:

- introduce one Terminal-provider-boundary normalization helper;
- only for a new Terminal PTY on Native Windows:
  - `\\?\C:\path` -> `C:\path`;
- ordinary drive paths remain unchanged;
- true UNC/extended-UNC paths remain unchanged;
- WSL mapping remains unchanged;
- existing PTY calls remain unchanged;
- do not change `ExecutionTarget::repository_path` globally.

Conceptually:

```rust
let working_directory = terminal_working_directory(execution, repository);
adapted.insert(
    "working_directory".into(),
    Value::String(working_directory),
);
```

Focused tests:

- exact canonical `\\?\C:\...` input becomes ordinary `C:\...`;
- ordinary drive path remains unchanged;
- true UNC/WSL cases remain unchanged;
- existing terminal id is never rebound;
- explicit shell_type remains unchanged.

### 3. Personal media version authority: mandatory

Files:

- `desktop/packaging/Finalize-DeveloperPersonalMedia.ps1`
- `desktop/packaging/Install-DeveloperPersonal.ps1` (copied to media as `Install.ps1`)
- `desktop/packaging/Seed-DeveloperPersonalCredentials.ps1`

Current defect: all three parts of the clean-install path still contain release-specific `2.4.12` literals. These affect seed validation, Inno AppName/AppVersion/VersionInfoVersion, log names, README, installed `releases\\2.4.12` path, generation active-release checks, contract version checks, and the GitHub User-Agent. A 2.4.13 core alone would therefore produce a broken or falsely versioned clean-install USB.

Single authority:

- `release.json.version` is the product/core release version (for example `2.4.13`);
- `release.json.package_version` is the four-part installer file version (for example `9.0.15.0`).

Required transformation:

- finalizer reads and validates those two fields from media `release.json` once, then uses them for seed.release, Inno AppName/AppVersion/VersionInfoVersion, launcher/log names and README;
- seed script reads the same media `release.json` and accepts only `seed.release == release.json.version`; mismatched or missing version metadata fails closed;
- Install-DeveloperPersonal.ps1 reads the same release.json at startup and derives all log names, user-facing version text, install release paths, generation active_release checks, contract release_version checks and User-Agent from that value;
- preserve the existing credential set, target-user DPAPI protection, Vault merge, Workers AI restoration and fresh-target provisioning flow unchanged;
- before calling Seed, Install-DeveloperPersonal.ps1 must detect existing identity markers (`install.json`, `startup.json`, `tunnel-token.dpapi`); when all exist, the install slug matches the normalized current Windows username and tunnel_id is non-empty, skip Seed entirely, preserve all credential/network/Workers AI files, and load the current GitHub owner token from its existing Vault DPAPI source for the API check;
- if only some identity markers exist or the complete identity does not match the current Windows user, fail closed before any seed write or identity replacement;
- only a fresh target with no existing identity markers runs Seed and imports the media credential set under target-user DPAPI; keep the Inno bootstrap existing-install early return unchanged;
- do not copy host Runner/Tunnel identity into personal media;
- do not create a second version authority or duplicate release constants.

Focused tests:

- finalizer emits matching 2.4.13 / 9.0.15.0 metadata in seed, launcher, log names and README;
- seed accepts the matching release and rejects a mismatched release;
- Install.ps1 resolves `releases\\2.4.13`, checks generation and contract against 2.4.13, and does not contain 2.4.12 literals;
- Cloudflare/GitHub/account/network credential contents and target-user DPAPI protection remain unchanged for fresh-target media seeding;
- a complete existing identity skips Seed entirely, validates GitHub with the current Vault DPAPI token, and leaves credentials, Vault, Workers AI and network settings byte-for-byte untouched;
- partial or mismatched existing identity markers fail closed before any seed write; the existing Inno bootstrap early return remains intact.

### 4. Terminal guarded input: conditional only

No additional Terminal source edit is authorized initially.

After cwd normalization, reproduce guarded input once against:

- `@mako10k/mcp-shell-server 2.8.1`
- `node-pty 1.0.0`

If guarded input works, stop.

If it still fails:

- prove whether the Developer adapter sends the wrong guard identity or the pinned upstream Windows provider is defective;
- if adapter-owned, change only `runner/src/runtime.rs`;
- if upstream-owned, patch only exact pinned source through the existing fail-closed pattern in `desktop/packaging/Build-WindowsRelease.ps1`;
- any upstream patch must assert exact package version/source shape and refuse unknown upstream bytes;
- never disable the guard and never use wildcard `*` as the normal/default guard.

## One bounded implementation batch

Future implementation:

1. ensure GitNexus index is current once, only if stale;
2. make the two mandatory Runner changes;
3. make the mandatory personal-media version-authority change without altering credential semantics;
4. run the one guarded-input reproduction and patch only if still failing;
5. advance release identity with `cargo xtask version 2.4.13`; package_version advances from 9.0.14 to 9.0.15 unless explicitly overridden;
6. no unrelated refactor or provider upgrade.

## Rust verification: no release build yet

Activate:

`C:\DeveloperToolchain-2.4.11\Activate-Toolchain.ps1`

Target:

`x86_64-pc-windows-msvc`

Run only changed-scope/cheap gates:

1. `cargo fmt --package repository-runner -- --check`
2. focused readiness tests in `repository-runner`
3. focused Terminal adapter tests in `repository-runner`
4. focused personal-media finalizer/seed tests proving version authority and credential preservation
5. guarded-input packaged-runtime test only if the conditional Terminal guard fix was required
6. `cargo check --locked -p repository-runner --target x86_64-pc-windows-msvc`
7. one `cargo xtask check` after the 2.4.13 version/generated-contract update
8. one GitNexus detect-changes/impact pass after the complete edit batch

Do not run a full Windows release build while editing.

Do not clean Cargo/MSBuild caches unless a concrete cache-corruption failure proves it necessary.

## Compile/build matrix

### During development

Compile/check `repository-runner` for the two mandatory Runner fixes. The personal-media version-authority change is PowerShell packaging logic and must be verified with focused script/package tests; it does not justify compiling Desktop, setup, Worker/UI, cloudflared or secondary components during development.

Do not compile unrelated binaries merely to test the packaging-script change.

### Final 2.4.13 release

Run exactly one canonical Windows 10 x64 release build through:

`desktop/packaging/Build-WindowsRelease.ps1`

The canonical script legitimately performs one release-owned build/publish of:

- Edge/Worker + `repository-setup.exe` through `cargo xtask edge-build`;
- Desktop through one incremental `dotnet publish`;
- `repository-runner.exe` through one release Cargo build.

This one final build is justified because 2.4.13 release identity/contract/generated metadata must be coherent across the signed release-owned payload.

Use core-update mode from installed/media 2.4.12:

- installed base: `C:\Program Files\Developer D8\releases\2.4.12`
- existing media: verified 2.4.12 personal USB media
- reuse the existing signed component catalog and 20 secondary components;
- reuse existing WebView media;
- preserve `C:\DeveloperBuild-2.4.12` caches/MSBuild intermediates.

Do not rebuild unchanged secondary components.

## 2.4.13 personal installer media

Prepared staging folder:

`C:\Users\Arsham\Developer\Artifacts\Developer-2.4.13-WIN10-USB-PREP`

Only proven reusable 2.4.12 inputs may be pre-staged:

- `components\`
- `component-catalog.json`
- `prerequisites\`
- `Install.cmd`
- `Developer-Publisher.cer`

The following must be produced/finalized from the actual 2.4.13 canonical release:

- `DeveloperSetup.exe`
- `DeveloperCoreSetup.exe`
- `Developer.Identity-2.4.13-*.msix`
- `release.json`
- `Install.ps1`
- `bootstrap\*`
- `personal-bootstrap.json`
- `README.txt`
- `SHA256.json`
- `SHA256.txt`

Before finalizing personal media, the finalizer/seed scripts must first use the canonical release authority instead of literal 2.4.12 metadata. After that focused fix is verified, merge the one canonical 2.4.13 build's release-specific media into the prepared folder, run the corrected personal-media finalizer once, regenerate SHA256 manifests once, and then promote/rename the folder to:

`Developer-2.4.13-WIN10-USB-FINAL`

## Activation / no planned MCP downtime

Use the existing canonical transaction only:

1. prepare candidate generation privately;
2. atomically bootstrap startup authority;
3. prepare sparse identity;
4. reconcile Edge;
5. converge/commit candidate generation;
6. hand off and drain only the old Desktop process;
7. finalize sparse identity and launch candidate Desktop;
8. open a fresh repository lease on 2.4.13 while the existing lease remains affinity-routed to the old generation;
9. only after the new lease passes acceptance, close/release old affinity and allow generation_host to drain it.

Never kill the Tunnel or generation host as an update step.

## Explicitly out of scope

- architecture refactor;
- global path normalization;
- shared cancellation rewrite;
- unrelated provider upgrades;
- secondary component rebuild when pins are unchanged;
- repeated release builds;
- cache cleanup without evidence;
- source-code edits during the preparation phase that created this document.
