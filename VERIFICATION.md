# Developer Verification

This file defines current acceptance gates. Historical Linux, Termux, Android, universal-installer, and cross-platform promotion approvals are not current verification authority.

## 1. Source and authority gate

A release candidate must be one clean committed source snapshot with an exact commit and tree.

Required current authorities must agree:

```text
CONTRACT.json
LIFECYCLE.md
ARCHITECTURE.md
release.toml
rust-toolchain.toml
desktop/packaging/Build-WindowsRelease.ps1
```

Generated Contract bindings must match `CONTRACT.json`.

## 2. Windows-only negative contract

Acceptance must prove all of the following:

- no Android NDK pin or discovery path exists;
- no Android/Termux/Linux standalone release target exists;
- no universal `.run` installer exists;
- no `cargo xtask build/package/verify-release/promote/verify-deployment` command exists;
- no setup fresh-install/update/systemd/Termux command path exists;
- `repository-setup.exe` accepts only `desktop-bootstrap` and `desktop-onboarding`;
- Runner diagnosis exposes Windows recovery only;
- Colab cannot produce a product release.

Linux-format files required only for the Windows WSL execution capability are permitted when they are packaged under the Windows product and have no independent install/release authority.

## 3. Toolchain and source gates

Use the exact pinned Windows toolchain.

Required:

- Rust version matches `release.toml`;
- Node build version matches `release.toml`;
- pnpm build version matches `release.toml`;
- Windows release target is `x86_64-pc-windows-msvc`;
- any conditional Rust target is Windows MSVC only;
- Cloudflared commit and Go pins are exact;
- `cargo fmt --all` passes;
- relevant Clippy runs with `-D warnings`;
- focused Rust tests pass;
- `git diff --check` passes.

No Android NDK environment is required.

## 4. Contract and generated-code parity

Run `cargo xtask sync` from the frozen source and verify deterministic generated output.

The following must match the Contract:

- Runner Rust contract types;
- Edge TypeScript contract types;
- UI TypeScript contract types.

No removed platform key, including Termux/systemd recovery authority, may reappear through generation.

## 5. Windows setup helper gate

Build and test `repository-setup` on Windows.

Acceptance must prove:

- only `desktop-bootstrap` and `desktop-onboarding` are accepted;
- bootstrap writes the expected startup/resource authority;
- onboarding validates canonical identity/origin/listener values;
- Cloudflare mutations preserve collision/secret boundaries;
- no deleted installer/service/update module is compiled;
- no dead-code warning is suppressed to retain removed compatibility.

## 6. Windows packaging gate

`desktop/packaging/Build-WindowsRelease.ps1` is the only installable-package authority.

Acceptance must prove:

- the source snapshot is clean;
- package pins and downloaded dependencies are verified;
- only the Windows product payload is assembled;
- `Developer.exe` is the sole public executable;
- Runner is internal;
- `DeveloperSetup.exe` is produced and signed;
- installer/bootstrap paths resolve through the current resource authority;
- no legacy cache path is required;
- package metadata records exact source/artifact identity.

If signing credentials are unavailable, package/signing PASS must not be claimed.

## 7. WSL-as-Windows-capability gate

WSL verification does not create a Linux release acceptance axis.

On a Windows host with an installed WSL 2 distribution, verify:

- explicit WSL selection resolves one exact distribution;
- the lease snapshots that target immutably;
- Windows repository paths are translated provider-natively;
- foreground shell and repository-bound local providers execute in the selected WSL environment;
- durable jobs retain the captured target;
- terminating the Windows-owned job/process boundary does not leave an uncontrolled execution descendant;
- changing target settings affects only future leases.

No Linux Developer daemon, systemd service, Linux installer, or Linux product artifact is permitted.

## 8. Resolver and relocation gate

Independently relocate and restart with changed:

- installation root;
- state root;
- jobs root;
- temp root;
- Runner resource;
- component root;
- browser profile/root;
- repository root;
- ephemeral Workspace root.

No stale path, executable-sibling lookup, AppData fallback, Temp authority, or duplicate physical-path authority may survive.

## 9. Workspace and Activity gate

Verify:

- one Work Session has exactly one Workspace;
- repository and ephemeral Workspace state are isolated;
- restart/resume is deterministic;
- promotion is explicit, transactional and owner-authorized;
- Activity trailing corruption recovery is bounded;
- interior corruption remains detectable;
- live Activity arrives without polling or manual refresh;
- reconnect/resume does not duplicate snapshots/events.

## 10. Remote access and OAuth gate

Verify independently for each ConnectionProfile:

- exact issuer/resource/client identity;
- restart without unnecessary interactive login;
- silent access-token refresh;
- refresh-token expiry/revocation handling;
- single-flight concurrent refresh;
- per-profile invalidation/reauth;
- multiple origins and multiple Runners concurrently;
- Cloudflare Access outage/session behavior remains separate from MCP OAuth grant lifecycle;
- no credential appears in logs, files, Activity, or diagnostics outside the secure credential authority.

## 11. Desktop and UI gate

Verify native Windows behavior:

- startup through `Developer.exe`;
- Runner supervision/restart;
- owner UI repository/workspace navigation;
- Activity live updates;
- RTL/LTR and display-path rules where applicable;
- Browser capability and persistent profile behavior;
- keyboard/focus/reflow/accessibility at representative desktop/narrow widths.

Source/static UI tests do not substitute for native Windows acceptance where native behavior is required.

## 12. Integrated conformance gate

Before cutover, all prior required gates must be green on the same candidate lineage.

Run:

- source/Contract parity;
- Windows-only negative scan;
- Rust/TypeScript focused tests;
- Windows package preparation;
- relocation matrix;
- Workspace/Activity/Auth matrices;
- side-by-side startup and rollback validation.

Any unresolved material failure means the candidate is not accepted.

## 13. Safe cutover gate

Live cutover is allowed only after integrated conformance is green.

The cutover must:

1. stage the candidate separately;
2. validate version/integrity/startup/rollback;
3. switch the minimum required live authority atomically;
4. restart only technically unavoidable processes;
5. immediately verify Runner protocol, Tunnel, D7 repository open/invoke/close, Desktop/UI, Activity and OAuth continuity;
6. rollback on any critical health failure.

A source PASS, package PASS, and live/production PASS are distinct claims and must not be conflated.
