# Local Windows Build Environment (arsham)

This document records the verified local build environment for the Developer repository on this machine. It is machine-local operational documentation; release/version authority remains `release.toml`.

## Official repository location

Target repository path after relocation:

`C:\Users\Arsham\Developer\Repositories\developer`

Previous path:

`C:\Users\Arsham\Desktop\developer\source`

## Self-contained toolchain

Activation script:

`C:\DeveloperToolchain-2.4.11\Activate-Toolchain.ps1`

Verified x64 tools after activation:

- Rust toolchain: `1.96.1-x86_64-pc-windows-msvc`
- rustc: `C:\DeveloperToolchain-2.4.11\toolchain\rustup-home\toolchains\1.96.1-x86_64-pc-windows-msvc\bin\rustc.exe`
- cargo: `C:\DeveloperToolchain-2.4.11\toolchain\rustup-home\toolchains\1.96.1-x86_64-pc-windows-msvc\bin\cargo.exe`
- rustup: `C:\DeveloperToolchain-2.4.11\bin\rustup.exe`
- Node: `C:\DeveloperToolchain-2.4.11\toolchain\node\node.exe`
- pnpm: `C:\DeveloperToolchain-2.4.11\bin\pnpm.cmd`
- dotnet: `C:\DeveloperToolchain-2.4.11\toolchain\dotnet\dotnet.exe`
- Git: `C:\DeveloperToolchain-2.4.11\toolchain\git\cmd\git.exe`
- MSVC cl: `C:\DeveloperToolchain-2.4.11\toolchain\vs-buildtools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\cl.exe`
- MSVC link: `C:\DeveloperToolchain-2.4.11\toolchain\vs-buildtools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\link.exe`
- makeappx: `C:\DeveloperToolchain-2.4.11\toolchain\windows-kits-10\bin\10.0.26100.0\x64\makeappx.exe`
- signtool: `C:\DeveloperToolchain-2.4.11\toolchain\windows-kits-10\bin\10.0.26100.0\x64\signtool.exe`
- Inno Setup: `C:\DeveloperToolchain-2.4.11\toolchain\inno-7.1.0\ISCC.exe`
- Windows SDK environment: `10.0.26100.0`
- Windows SDK BuildTools package: `10.0.28000.2705`
- MSVC toolset: `14.44.35207`

The repository authority currently pins Rust 1.96.1, Node 24.18.1, pnpm 11.21.0, Windows SDK BuildTools 10.0.28000.2705 and Inno Setup 7.1.0 in `release.toml`.

## Existing reusable build cache

Previous verified release cache/build root:

`C:\DeveloperBuild-2.4.12`

It currently contains:

- `tools\`
- `windows-sdk-buildtools\`
- `windows-release\`
- `windows-release-msbuild\`

For 2.4.13, reuse this cache/root unless a failed gate proves cache corruption. Do not clean it speculatively. The release script itself keeps MSBuild intermediates and invalidates changed inputs incrementally.

## Current 2.4.12 personal media

`C:\Users\Arsham\Desktop\developer\Developer-2.4.12-WIN10-USB-FINAL`

The signed component catalog accepts core releases from 2.0.0 inclusive to 3.0.0 exclusive, so 2.4.13 may reuse its 20 secondary components if component pins remain unchanged.

Reusable unchanged media inputs:

- `components\`
- `component-catalog.json`
- `prerequisites\`
- `Install.cmd`
- `Developer-Publisher.cer`

Do not reuse these 2.4.12 release-specific files as final 2.4.13 bytes:

- `DeveloperSetup.exe`
- `DeveloperCoreSetup.exe`
- `Developer.Identity-2.4.12-*.msix`
- `release.json`
- `Install.ps1`
- `bootstrap\*`
- `personal-bootstrap.json`
- `README.txt`
- `SHA256.json`
- `SHA256.txt`

Those must come from the 2.4.13 canonical release/finalization path.

Before clean-install media can be considered complete, `Finalize-DeveloperPersonalMedia.ps1`, `Install-DeveloperPersonal.ps1`, and `Seed-DeveloperPersonalCredentials.ps1` must stop hardcoding `2.4.12` and consume the single media authority `release.json.version` plus `release.json.package_version`. This must cover launcher metadata, seed validation, install paths, generation/contract checks, logs, README and User-Agent while preserving the existing Cloudflare/GitHub/account/network credential payload, Vault merge, Workers AI state and target-user DPAPI behavior exactly. Existing-machine update must continue to skip fresh-target credential seeding.

## Build discipline for 2.4.13

During development, compile/check only the changed Rust package `repository-runner`. Verify the personal-media version-authority change with focused PowerShell/package tests; it does not justify compiling unrelated binaries.

Do not repeatedly run `Build-WindowsRelease.ps1` while editing.

After source and focused tests are complete:

1. run one consolidated Rust/repository verification pass;
2. advance version with the repository-owned `cargo xtask version 2.4.13` command (package epoch advances from 9.0.14 to 9.0.15 unless explicitly overridden);
3. rerun only version/generated-file gates invalidated by that version operation;
4. perform exactly one canonical signed Windows 10 x64 release build;
5. use core-update mode with the 2.4.12 installed/media catalog so unchanged secondary components and WebView media are reused;
6. promote the exact built bytes through activation and live acceptance without rebuilding.

