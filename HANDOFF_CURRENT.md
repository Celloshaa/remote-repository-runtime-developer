# HANDOFF CURRENT — Developer 2.4.14

## Goal

Keep the canonical Windows Developer release operational, reproducible, portable to a fresh Windows 10 machine, and represented by one verified installer-media folder.

Current product target:

- Developer `2.4.14`
- Sparse AppX revision `9.0.16.2`
- Windows x64, minimum Windows `10.0.19041.0`
- shared Cloudflare Worker with one independent Tunnel per Runner/machine
- normal Start-menu launch must recover the complete runtime without manual PowerShell, Scheduled Task starts, or manual Tunnel reconnects

## Current verified state

- **Installed release:** Developer `2.4.14`
- **Installed AppX:** `Developer.D8 9.0.16.2`, `Status=Ok`
- **Source commit represented by the installed/final media:** `22e66340bef1ac02d5fd4c2d960f3893086f4491`
- **Repository branch:** `main`
- **Repository worktree before this documentation update:** clean
- **Local Agent:** ready
- **Runner/core:** ready
- **Network:** ready
- **Tunnel:** ready
- **Public MCP:** HTTP `200`
- **Overall connection state:** Online
- **Current process model:** one Desktop, one generation-host, one active serve-core, one cloudflared. The generation-host and serve-core are separate Runner processes and are not duplicates.
- **Stale task:** `Developer2413ScopedActivate` removed
- **Legacy FullAccess task:** `DeveloperMcp-FullAccess-Arsham` remains registered but Disabled and is not required for normal startup

## 2.4.14 boot/Tunnel repair

Observed failure after reboot on the pre-fix 2.4.14 installation:

- Desktop, generation-host, serve-core and Local Agent started successfully.
- Public MCP returned HTTP 530.
- cloudflared was absent after startup.
- the saved manual proxy was valid, but cloudflared DNS/SRV discovery bypassed it, failed, exited, and the Agent attempted Tunnel startup only once.
- after the Tunnel later recovered, the UI could retain its initial Degraded snapshot.

Root cause and corrections:

1. **Proxy-aware edge discovery**
   - Agent-owned Tunnel startup resolves the required Cloudflare edge records through the saved application proxy when that proxy is configured.
   - The resulting explicit edge addresses are supplied to the existing cloudflared launch path.
   - No alternate Tunnel identity or hard-coded provider edge is persisted.

2. **Agent-owned Tunnel supervision**
   - the existing generation-host/Agent lifecycle remains the single Tunnel owner;
   - recoverable cloudflared exits are retried with bounded backoff;
   - recognized permanent credential/configuration failures do not spin;
   - intentional shutdown cancels supervision and does not relaunch cloudflared;
   - duplicate Tunnel owners/processes are not introduced.

3. **Accurate local/public health separation**
   - local Agent/core health remains independently reportable when the public path is unavailable;
   - public MCP/Tunnel failure no longer implies that the Local Agent itself is failed.

4. **Automatic UI connection refresh**
   - the UI observes connection health with cancellable sequential refresh;
   - failed health reads back off from the short recovery interval to at most one attempt per minute;
   - healthy state is checked once per minute;
   - overlapping probes are prevented;
   - Tunnel recovery can move the visible UI from Degraded to Online without restarting Developer.

Repair commits already in source history:

- `a8f4015` — Agent-owned proxy-aware Tunnel discovery, supervision and local/public health separation
- `22e6634` — automatic UI connection-health refresh and focused tests

Focused acceptance already completed:

- Agent lifecycle focused tests: 6/6 PASS
- controlled cloudflared termination recovered automatically
- Local Agent remained healthy while public connectivity was unavailable
- UI fake-clock recovery/backoff/no-overlap/cleanup coverage passed
- normal Start-menu launch reached visible Online
- Public MCP returned HTTP 200

## Worker / Runner release authority

Canonical architecture:

- shared Worker script: `developer`
- public Worker origin: `https://developer.<zone>`
- each machine has its own Runner origin and Cloudflare Tunnel
- current machine slug: `arsham`
- Tunnel identity/token remain machine-specific and were preserved

Fresh Windows onboarding is self-contained in the packaged setup path:

1. Desktop/setup loads the packaged Edge payload.
2. Access configuration is ensured.
3. a machine-specific Tunnel is created/ensured.
4. `worker::ensure` deploys the embedded canonical Worker/UI to Cloudflare.
5. local install/runtime state is saved.

The setup binary embeds the Worker module, Edge metadata and UI assets at build time. It does not depend on Wrangler being installed on the target laptop or on an external Worker source tree.

Official installed reconciliation was run through `windows-control reconcile-remote-release` and returned:

`Online Developer UI already matches the installed Desktop release.`

No `edge/` source files changed between the old 9.0.16.0 media source commit `7721dbc` and `22e6634`; the recent hotfixes changed Runner lifecycle, UI observation and packaged setup/runtime surfaces.

### Known Worker-integrity caveat

Current remote release reconciliation trusts the deployed `DEVELOPER_RELEASE_DIGEST` binding plus Runner mapping. It does **not** independently download and cryptographically compare the actual deployed Worker module bytes to the canonical embedded Worker bytes.

Therefore a hypothetical out-of-band Worker edit that also preserves the expected digest binding could evade the current drift check. No evidence of such drift exists in the current deployment. Byte-level provider-side Worker verification is optional future hardening and is not a blocker for 2.4.14.

## Final portable Windows 10 media

Canonical final folder:

`C:\Users\Arsham\Developer\Artifacts\Developer-2.4.14-WIN10-USB-FINAL`

Verified release metadata:

- Developer: `2.4.14`
- AppX package revision: `9.0.16.2`
- source commit: `22e66340bef1ac02d5fd4c2d960f3893086f4491`
- source tree: `f63ea0afb125e276fdd79277b75e1ca07fe8369a`
- installer SHA256: `8ee8fa3368803898e6e4179807136145769a9f6baf9c58bd9dd5d9dae8a419b3`
- Authenticode: Valid, signer `CN=Developer`
- offline component payloads: 20
- missing payloads: 0
- hash mismatches: 0
- prior evidence directory: preserved

The signed sparse identity MSIX is staged under `Identity/Developer.Identity.msix` and recursively embedded in `DeveloperSetup.exe`; a separate MSIX beside the portable installer is not required.

This folder supersedes the earlier stale `9.0.16.0 / 7721dbc` media and is the only folder remaining under `C:\Users\Arsham\Developer\Artifacts`.

## Cleanup and preserved development state

Completed cleanup:

- repository `target` removed after final-media promotion and verification
- repository `dist` removed after final-media promotion and verification
- old installed release directories removed; Program Files contains only `2.4.14`
- stale 2.4.13 activation task removed
- obsolete incomplete Shrimp migration tasks removed while completed audit history was preserved
- no duplicate final-media folders remain

Preserved intentionally:

- canonical source repository
- `.git` history
- `node_modules`
- `.gitnexus` index
- extracted pinned toolchain: `C:\DeveloperToolchain-2.4.11`
- backup toolchain ZIP: `C:\Users\Arsham\Desktop\developer\Developer-2.4.11-Windows-Toolchain.zip`
- current Developer instance state, credentials, jobs, browser profile and installed components
- final portable installer media and historical evidence

Latest disk audit found no old release/build artifact accumulation. Optional space-only candidates remain:

- instance component cache: about 0.518 GiB
- stale component staging residue: about 13.1 MiB
- toolchain ZIP backup: about 3.196 GiB

They were intentionally **not** removed.

## Remaining acceptance

Only one product acceptance item remains:

1. owner performs one real Windows reboot;
2. after login, launch Developer normally from Start;
3. do not run PowerShell, Scheduled Tasks, cloudflared or repository-runner manually;
4. verify:
   - AppX/current release starts normally;
   - Local Agent ready;
   - one generation-host and one active core;
   - cloudflared starts automatically;
   - Tunnel becomes ready;
   - Public MCP returns HTTP 200;
   - UI becomes Online.

No reboot is authorized for the agent; the owner will perform it manually.

## Next actions

1. **Required:** after the owner's reboot, record the final cold-boot acceptance result.
2. **Optional hardening:** add provider-side byte-level Worker module integrity verification.
3. No further build, installer regeneration, cleanup, credential rotation, Tunnel recreation, or architecture work is currently required.

## Authority

For future work, use this order:

`release.toml / CONTRACT.json / LIFECYCLE.md / ARCHITECTURE.md / VERIFICATION.md` define product/release behavior.

`EVIDENCE.md` records observations and acceptance evidence.

This file is the concise current operational handoff and must be refreshed whenever the verified installed release, final media, blocking acceptance state, or next required action changes.
