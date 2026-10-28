# CODEX Windows Setup / Repository Storage Research — 2026-10-24

## Decision summary

This document records the owner-approved final direction for the NEW Developer Windows product and the evidence behind it.

1. The final user-facing Windows distribution is **one signed `DeveloperSetup.exe`**.
2. The owner can choose the application installation folder on any suitable local Windows drive.
3. The owner can choose one **canonical Windows repository root** (for example `D:\Developer\Repositories`).
4. Repositories remain physically on Windows even when the default shell/execution target is WSL 2.
5. WSL sees the exact same repository through Windows/WSL path translation (normally `/mnt/<drive>/...`); Developer must not create a hidden WSL mirror or mandatory second clone.
6. Product-owned repository lifecycle operations (clone/fetch/pull/materialize) should use packaged/native Windows Git for Windows-hosted repositories. Storage-bound file/search/edit operations such as Octofs should also remain native Windows against the canonical Windows path. Only shell/toolchain/interactive PTY work crosses into WSL and uses the translated path.
7. GitHub authentication exposes a repository catalog first. Listing is metadata-only and never clones automatically.
8. A repo is cloned/materialized only from explicit UI action or explicit model intent such as "clone repo X" or "work on repo X" when it is not local.
9. First-run setup is one continuous professional user journey, but installation mechanics and secret-bearing product onboarding remain separate internal authorities.
10. Cloudflare supports multiple named credential profiles; exactly one selected profile/network identity is active for a Runner at a time unless a future explicit architecture says otherwise.
11. Online UI and Desktop UI/onboarding come from the same `ui/` source. The current Windows GUI visual language is retained.

## 1. Windows repository storage with WSL shell

### Official Microsoft evidence

Microsoft WSL documentation explicitly supports Windows drives under WSL, for example:

- `C:\...` -> `/mnt/c/...`
- `D:\...` -> `/mnt/d/...`

Microsoft also explicitly recommends keeping files on the same OS filesystem as the tools that perform heavy I/O. Linux tools operating on Windows-mounted files can be materially slower, especially Git/build/package-manager workloads.

Sources:
- https://learn.microsoft.com/en-us/windows/dev-environment/wsl-interop
- https://learn.microsoft.com/en-us/windows/wsl/interop
- https://learn.microsoft.com/en-us/windows/wsl/setup/environment
- https://learn.microsoft.com/en-gb/windows/wsl/filesystems

### Product conclusion

The owner's preference for Windows-native repository storage is valid and supported. It is a product/UX choice, not a correctness problem.

Developer therefore:
- keeps the Windows path canonical;
- translates it when WSL executes;
- displays a concise performance note for WSL-on-NTFS;
- never silently relocates or duplicates repositories;
- allows advanced users to register a WSL-native repository if they deliberately choose one, but does not make that the default.

This avoids two authorities for one repository and preserves Explorer/native tooling access.

### Existing source evidence

`runner/src/execution_target.rs` already implements this model:
- `resolve_wsl_repository` calls `wslpath -u` against the canonical host repository;
- `StorageWarning::WslToolsOnWindowsFilesystem` already exists;
- WSL command execution receives the translated Linux path;
- Windows/WSL target selection does not change the host repository identity.

REPO1 should finish the product contract instead of inventing a new mirror system.

## 2. GitHub repository catalog and cloning

### Official GitHub evidence

GitHub REST API `GET /user/repos` lists repositories the authenticated user has explicit permission to access. Fine-grained PATs can use repository Metadata:read for the listing endpoint.

Source:
- https://docs.github.com/en/rest/repos/repos

GitHub Desktop uses the successful commercial UX pattern the owner wants:
- authenticate;
- show available repositories;
- choose a repository;
- choose an explicit **Local Path**;
- clone locally.

Sources:
- https://docs.github.com/en/desktop/adding-and-cloning-repositories/cloning-and-forking-repositories-from-github-desktop
- https://docs.github.com/en/desktop/overview/creating-your-first-repository-using-github-desktop
- https://docs.github.com/en/repositories/creating-and-managing-repositories/cloning-a-repository

### Product conclusion

Developer should have two separate concepts:

**Remote repository catalog**
- metadata only;
- paginated/filterable;
- visible to UI and model;
- does not mutate disk.

**Local Developer Projects**
- real local Git worktrees;
- canonical Windows path;
- registered only after an explicit add/clone/materialize action.

The model should be able to:
- list accessible remote repositories;
- clone a named repository on explicit user intent;
- if told "work on repo X", resolve local clone -> clone if explicitly implied and absent -> register -> start/continue session;
- fetch/pull an already-local repository without changing its local root.

The token must not be embedded in:
- origin URL;
- command line;
- Git config;
- Activity/log payloads.

Use secure credential injection (existing Windows secure credential authority plus a credential helper/askpass style mechanism) and packaged/native Windows Git.

## 3. Single Setup EXE with owner-selected installation directory

### Why full MSIX is no longer the final surface

The previous T4 proof chose MSIXBundle + AppInstaller because there was no hard single-EXE/custom-folder requirement at that point.

The owner has now explicitly imposed both requirements:
- one Setup EXE;
- selectable installation directory.

T4 remains valuable evidence for:
- payload completeness;
- packaged Browser/Node/Git/cloudflared;
- first launch;
- fresh-user behavior;
- PowerShell/WSL compatibility.

Its artifact-selection conclusion is now historical and superseded for the final release.

### Official Microsoft path

Microsoft documents **packaging with external location** (sparse package identity) for desktop apps that:
- retain their own installer;
- keep binaries outside the MSIX package;
- need package identity;
- need to control where binaries are installed.

Sources:
- https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps-overview
- https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/grant-identity-to-nonpackaged-apps
- https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/choose-distribution-path
- https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/packaging
- https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/deploy-unpackaged-apps

Current Developer source is already favorable:
`desktop/Developer.Desktop/Developer.Desktop.csproj` has:
- `WindowsPackageType=None`
- `WindowsAppSDKSelfContained=true`
- shared `ui/dist` content embedded into Desktop.

Therefore SETUP1 is an installer/distribution evolution, not a rewrite of the Desktop UI.

## 4. Installer engine choice

### Preferred default: Inno Setup

Use a mature external installer instead of implementing a custom installation engine.

Inno Setup 7.x provides:
- one EXE output;
- x64 and Arm64 support;
- per-user/per-machine modes;
- selectable destination folder;
- uninstall;
- signing support;
- dark/custom wizard styling;
- silent install;
- small bootstrap overhead.

Its official documentation states it is used by products including Visual Studio Code and Git for Windows.

Sources:
- https://jrsoftware.org/ishelp/topic_whatisinnosetup.htm
- https://jrsoftware.org/isinfo.php
- https://jrsoftware.org/ishelp/topic_setup_signeduninstaller.htm

### Why not default to custom WiX/Burn

WiX Burn is powerful and standard for chained prerequisite bundles and fully custom bootstrapper applications:
- https://docs.firegiant.com/wix/tools/burn/
- https://docs.firegiant.com/wix/whatsnew/oopbas/
- https://docs.firegiant.com/wix/

Use WiX/Burn only if focused evidence proves a requirement Inno cannot satisfy cleanly. Do not add a custom bootstrapper architecture for prestige.

### Product UX split

`DeveloperSetup.exe` should remain intentionally small in responsibility:
1. choose/install destination;
2. install payloads and Windows identity;
3. register uninstall/update metadata;
4. launch Developer in onboarding mode.

The polished product configuration then happens inside the actual Developer shared UI. This preserves the "one setup experience" while preventing credentials from leaking through installer arguments/logging.

## 5. Professional onboarding reference patterns

### Visual Studio Installer

Visual Studio exposes installation locations during initial installation and treats install/cache/shared paths as first-class setup decisions.

Sources:
- https://learn.microsoft.com/en-us/visualstudio/install/install-visual-studio
- https://learn.microsoft.com/en-us/visualstudio/install/change-installation-locations
- https://learn.microsoft.com/en-us/visualstudio/install/use-command-line-parameters-to-install-visual-studio

Use the pattern, not the visual appearance:
- location choice early;
- clear storage impact;
- resumable/repairable setup;
- advanced details progressive, not noisy.

### GitHub Desktop

GitHub Desktop is the UX reference for:
- authenticated repo catalog;
- local-path choice;
- cloning only after explicit selection.

Sources listed above.

### Developer onboarding flow

Recommended shared-UI flow:

**Step 1 — Workspace**
- Install path shown as read-only result of installer.
- Choose Windows repository root with native folder picker.
- Choose default execution: Windows PowerShell or WSL 2.
- If WSL, choose distro.
- Show concise performance note if Windows repo root + WSL.
- Never auto-move repositories.

**Step 2 — GitHub**
- Enter token.
- Validate identity and permissions.
- Store securely.
- Load accessible repository catalog.
- Search/filter.
- Optional multi-select initial clone.
- Show target local paths before mutation.

**Step 3 — Cloudflare**
- Add/select named credential profile.
- Token + account identity/discovery.
- Validate.
- List accounts if token supports it or verify entered account ID.
- List active zones.
- Select zone.
- List active tunnels.
- If a known Developer-owned/compatible/empty tunnel exists: offer explicit reuse.
- Otherwise recommend/create a new tunnel.
- Never silently take over a foreign tunnel/configuration.
- Configure ingress/DNS/Access/Worker through existing authorities.

**Step 4 — Review & Verify**
- Install location.
- Repository root.
- Execution environment.
- GitHub identity/repository clone plan.
- Cloudflare account/zone/tunnel non-secret identities.
- Local and remote health.
- Clear distinction between Online and valid Local-only.

**Step 5 — Ready**
- Enter main UI.
- Setup can later be reopened from Settings for repair/reconfiguration.

## 6. Cloudflare evidence

Cloudflare official APIs support:
- listing accounts;
- listing zones;
- listing tunnels;
- creating a remotely-managed tunnel;
- fetching a tunnel token;
- configuring tunnel ingress;
- creating the DNS record to `<UUID>.cfargotunnel.com`.

Sources:
- https://developers.cloudflare.com/api/resources/accounts/methods/list/
- https://developers.cloudflare.com/api/resources/zones/methods/list/
- https://developers.cloudflare.com/api/resources/zero_trust/subresources/tunnels/subresources/cloudflared/methods/list/
- https://developers.cloudflare.com/tunnel/get-started/
- https://developers.cloudflare.com/tunnel/reference/tunnel-tokens/
- https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/routing-to-tunnel/dns/

Existing Developer setup code already:
- lists active zones;
- chooses a zone;
- detects DNS collisions;
- discovers tunnels by name;
- creates tunnels;
- configures ingress;
- creates DNS;
- fetches tunnel token.

SETUP1 should reuse and expose these provider-native operations through the professional shared UI. Do not create a parallel Cloudflare provisioning engine.

## 7. Multiple Cloudflare tokens/profiles

Owner requirement: allow two or more Cloudflare credentials/profiles.

Model:
- multiple securely stored named credential profiles are allowed;
- each profile has non-secret metadata such as label/account ID/account name;
- one profile is selected as the active remote-access authority for the Runner;
- other profiles are available for explicit switching/recovery/future setup;
- a single Runner must not accidentally run several unrelated tunnel identities simultaneously;
- changing active profile is explicit and verified.

Other AI/provider credentials remain normal capability credentials and should not be conflated with Cloudflare transport authority.

## 8. Online/Desktop UI parity

The shared `ui/` tree remains the sole product UI source.

Desktop:
- WinUI owns window/chrome/tray/native picker/secure bridge;
- WebView2 hosts the same built shared UI.

Online:
- serves the same shared product UI semantics.

No duplicated onboarding page tree is allowed.

A setup/onboarding change should normally be implemented once in `ui/` and appear in both surfaces where applicable.

## 9. Per-repository execution target and model-requested switching

Current source already supports the owner's required persistence model:
- machine default execution target lives in instance settings;
- each registered project has its own optional `execution_target` override;
- the owner UI writes `SettingsMutation::SetProject { project, target }`;
- active/running jobs snapshot the target they started with.

The missing piece is model-facing semantics, not state architecture.

Final contract:
- execution target is a per-repository property;
- UI and model use the same underlying authority;
- the model changes it only from explicit owner intent;
- examples: "switch this repo to WSL Ubuntu-24.04", "use PowerShell for this repo", "return this repo to the default";
- changing one repo does not affect other repos;
- future commands after the transition use the new effective target;
- already-running jobs continue on their captured old target and are not restarted.

MCP1 owns the focused model-facing mutation and safe session/runtime transition.

## 10. Future Ubuntu / Debian edition

The current release remains Windows-only. Do not build or release a Linux package as part of current T6.

However, the owner explicitly intends to ship an Ubuntu equivalent later as a standard `.deb`.

Official Ubuntu packaging guidance:
- Ubuntu is Debian-based and supports `.deb` packages managed by APT;
- current official documentation describes building binary packages with Debian packaging metadata under `debian/`, using tools such as `dpkg-buildpackage` and `debhelper`;
- a later vendor distribution can be provided directly or through a PPA/apt repository.

Sources:
- https://ubuntu.com/developers/docs/explanation/packaging/
- https://ubuntu.com/hardware/docs/image-cookbook/howto/packaging/package/
- https://ubuntu.com/server/docs/how-to/software/package-management/

Architecture consequence now:
- public/core execution semantics should use **native host** rather than permanently equating native execution with Windows;
- Windows host capabilities: native Windows/PowerShell plus optional WSL2 per repository;
- future Ubuntu host capabilities: native Linux shell only initially;
- Ubuntu UI must not show PowerShell/WSL controls;
- canonical repository root on Ubuntu is a native Linux path chosen by the owner;
- Octofs and Browser are host-native Linux builds;
- secure credentials use a Linux host credential backend instead of DPAPI;
- Windows WinUI/Inno/sparse identity stay Windows-only host/package code;
- the shared `ui/`, MCP/session contracts, Activity, GitHub catalog, provider model, task semantics and repository-root concept remain unchanged.

PORT1 verifies this seam only. It does not add a Linux release to current scope.

## 11. Acceptance implications

Final T6 must prove, on a clean compatible Windows machine:

- one signed `DeveloperSetup.exe`;
- choose installation on C: and another drive such as D:;
- launch from exact chosen installation path;
- sparse/external identity or equivalent required Windows identity works;
- choose Windows repository root;
- GitHub token -> repo list with zero implicit clone;
- UI multi-clone into chosen Windows root;
- model explicit clone/work-on-repo flow;
- WSL shell operates on translated same Windows clone;
- no hidden WSL mirror;
- PowerShell mode remains first-class;
- packaged Windows Browser remains Windows-hosted;
- add at least two Cloudflare profiles;
- select account/zone;
- discover existing tunnels;
- safely reuse a compatible one or create a new one;
- connection health works;
- shared UI parity between Desktop and Online;
- install/update/uninstall do not delete repositories;
- production `mcp-dev` stays untouched until explicit cutover.

## 12. Non-negotiable unrelated invariant

`CONTRACT.json` tool annotation projection remains exactly:

```json
{
  "destructiveHint": false,
  "idempotentHint": false,
  "openWorldHint": false,
  "readOnlyHint": true
}
```

Do not change it as part of setup, repository, model-comprehension, or protocol work.
