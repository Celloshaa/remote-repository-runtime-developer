# HANDOFF CURRENT — Developer 2.4.10 Hotfixes

## Goal

Implement exactly the scope in `IMPLEMENT_DEVELOPER_2.4.10_HOTFIXES.md`:
1. durable managed-execution lifecycle across Turn/lease closure with workspace isolation and repository mutation safety;
2. Turn-scoped document/artifact history with stable artifact reuse, local-first content, Online tunnel Open, and safe publication;
then ship/install Developer 2.4.10 with the proven zero-downtime generation-first rollout, verify Online UI before Desktop convergence, live-test both fixes, and verify final Git publication.

## Final state

- **Status:** COMPLETE / LIVE.
- **Active Developer release:** `2.4.10`.
- **Active generation:** `5`.
- **Pending candidate generation:** none.
- **Sparse AppX:** `Developer.D8 9.0.13.27`, `Status=Ok`.
- **Desktop:** exactly one live r27 Desktop from `D:\DeveloperBuild\windows-release\p3b-v7-r27\package-x64\Developer.exe`, with a non-zero window handle; old r26 Desktop is gone.
- **Public Online UI:** `https://developer.7x0.ir` live, `Online`, `MCP healthy`, hydrated repository history visible.
- **Generation host PID:** `4172`, preserved across rollout.
- **cloudflared PIDs:** `3928,6736`, preserved across rollout.
- **Lease/task affinities during generation cutover:** preserved; observed `5/0`.
- **Runtime/source commit installed:** `1bf79a735489ae60c0fd5be2ed1d4ff165f4be91`.
- **Runtime source branch:** `main`.
- **Runtime source tree:** `0756f32b616b97c7adc880de0cb0d8f2818438a0`.
- **Final contract SHA256:** `b42150842905f84236706b69db7ad3c3c024c348bedfcf3775b9adc1a76ca58d`.
- **Package revision:** `27`; package version `9.0.13.27`.
- **Release candidate root:** `D:\DeveloperBuild\windows-release\p3b-v7-r27\package-x64`.
- **Update receipt:** `D:\DeveloperBuild\release-source-2410\p3b-v7\dist\windows\Developer-2.4.10-V8-update.json`.
- **Identity MSIX:** `D:\DeveloperBuild\release-source-2410\p3b-v7\dist\windows\Developer.Identity-2.4.10-V8-x64.msix`.

## Source commits

The 2.4.10 source/release chain is:

- `1e42d96183778e1a5f1cfbbe5bb45c2e8b374271` — `fix: implement Developer 2.4.10 hotfixes`
- `eb1757a4be75ad263df8966af3c9bc2801d194e7` — `release: prepare Developer 2.4.10`
- `f196fe47a92640d0786f5daf109742b9300bba79` — workspace/core version alignment
- `1bf79a735489ae60c0fd5be2ed1d4ff165f4be91` — `fix: complete Developer 2.4.10 release projections`; installed core/runtime source
- `e4656f68b1995752d51796310e178c0cf6a429be` — `Fix artifact content proxy routing`; post-release Edge/UI routing fix, pushed and deployed without rebuilding Runner/Desktop

The final projection correction was required because the first 2.4.10 build still embedded `contract::RELEASE_VERSION=2.4.9`. Root cause was an incomplete release transition: `package.json` surfaces and `CONTRACT.json` version projections had not all advanced to 2.4.10. The canonical surfaces were corrected, synced, retested, committed, and the final core candidate was rebuilt from clean `main@1bf79a7`. Final build logs explicitly compile `xtask v2.4.10`, `repository-setup v2.4.10`, and `repository-runner v2.4.10`. The later `e4656f6` change is Edge/UI-only and was deployed through the official signed `repository-setup desktop-onboarding reconcile` path.

## Hotfix 1 — durable managed execution

### Implementation

Managed execution is repository-scoped and durable across Turn/lease closure. Long work is keyed by stable `operation_ref`; status/history/output/stop/wait/wait_terminal operate against the repository execution registry rather than ephemeral Turn-local handles. Mutation safety rejects conflicting repository mutations while managed work is active.

### Source regression coverage

The repository-runner suite covers:
- durable managed execution history/status;
- cross-Turn lifecycle;
- stop and `wait_terminal`;
- workspace/repository isolation;
- active-work mutation protection;
- lifecycle/tool-contract generation.

### Live acceptance

Disposable registered workspaces:
- `D:\Developer\Temp\developer-2410-live-acceptance\A`
- `D:\Developer\Temp\developer-2410-live-acceptance\B`

Job A:
`job:9d2986fb3c21eff40193dca42c9fb16d8368c0005a5268f833a80e546141599a`

Job B:
`job:a38898ece3bbd3af96538a21824dfd0dee989769e53c598a6e4823248b490c55`

Acceptance evidence:
- A was started, then its Turn/lease was intentionally closed while the job remained running.
- A reopened in a new Turn; `manage_execution status` still showed the prior job as `running`.
- A conflicting Octofs mutation while A was active was rejected by the active-work / RepositoryWorkBusy protection; the file was not changed.
- From workspace A, attempting to control B's operation_ref was rejected as unknown, proving workspace isolation.
- A was stopped from the new Turn; `wait_terminal` on the same operation_ref returned terminal `cancelled`.
- B remained `running` after A was stopped, proving stop scope/isolation.
- B was then stopped and `wait_terminal` completed for clean teardown.

**Hotfix 1 live acceptance: PASS.**

## Hotfix 2 — Turn artifact/document lifecycle

### Implementation

Machine-global artifact inventory remains the authority for artifact IDs/content metadata, while repository history links artifacts to exact Turns using `lease`, optional `work_session`, and `turn_id`. Artifact identity is Turn-scoped in history, allowing the same stable artifact ID to appear in later Turns. Same-Turn registration retry is idempotent. Artifact content remains local-first; Online Open is an Edge/tunnel proxy to the same local Runner bytes. No Cloudflare R2/KV/D1 artifact persistence was added.

RepositoryHistory schema migration:
- schema v4 → v5 rebuilds artifact identity from a global `artifact_id` primary key to Turn-scoped identity;
- explicit migration regression passed, preserving existing rows and allowing the same stable artifact ID in a later Turn.

### Public schema verification

The final source `CONTRACT.json` publishes optional `lease`, `work_session`, and `turn_id` on `manage_artifacts register`.

This ChatGPT conversation retained a stale pre-rollout connector schema, so installed 2.4.10 was independently queried through the active r27 MCP endpoint. Live `tools/list` reported `manage_artifacts` properties:

`action, runner, id, query, root, path, package_type, version, sha256, provenance, destination, lease, work_session, turn_id`

with only `action` required. This proves the installed 2.4.10 public schema is correct; the stale conversation connector cache is not a source/product defect.

### Live artifact acceptance repository

Official disposable acceptance repo/project:
`developer-2410-artifact-acceptance`

Local path:
`D:\Developer\Repositories\developer-2410-artifact-acceptance`

Work session:
`3f6bde46-5036-4e7a-a7af-323c00a33bd4`

Turn A:
`475d7683-ceef-46f8-a082-aa4f6a0f9d90`

Registered persistent documents:
- `developer-2410-report-a` → `docs/REPORT_A.md`
- `developer-2410-evidence-b` → `docs/EVIDENCE_B.md`

Turn A history returned exactly two artifact rows:
- REPORT_A ordinal 0
- EVIDENCE_B ordinal 1

A same-Turn retry of REPORT_A did not create a third row/event. Stable IDs, relative repository URIs, SHA256 metadata, provenance, and registry paths were preserved.

Later Turn:
`9aa8b7d1-603f-4943-9bac-b6f83f0574db`

REPORT_A was materially updated and re-registered with the **same stable ID** `developer-2410-report-a`, version `1.0.1`, and new SHA256. Later-Turn history returned exactly one artifact row with the same stable ID and new metadata.

Final REPORT_A SHA256:
`17A5E88434E6C3CEA00DAD2C7E74DAB2D6C3EA4C568B26DA5A22A9D53311ED58`

EVIDENCE_B SHA256:
`AEFC528857DD17B1704344C75374B05E6E117492F6217589CF3437385A310EB3`

### Local-first and Online Open

- Octofs read `docs/REPORT_A.md` directly from the local repository and showed both the original Turn A text and the later material-update line.
- Local Runner route:
  `GET http://127.0.0.1:58724/api/artifacts/developer-2410-report-a`
  returned HTTP 200.
- Local file SHA and route SHA matched exactly:
  `17a5e88434e6c3cea00dad2c7e74dab2d6c3ea4c568b26da5a22a9d53311ed58`.
- Public route:
  `https://developer.7x0.ir/api/artifacts/developer-2410-report-a`
  opened successfully in the managed authenticated browser with HTTP 200.
- Edge route `/api/artifacts/{artifactId}` is proxy-only to the local Runner artifact route.
- Source/tests and grep evidence confirm there is no artifact R2/KV/D1 persistence path.

### Safe publication

The acceptance repo deliberately contained unrelated dirty file:
`unrelated-dirty.txt`

Only Turn-owned artifact document paths were staged/committed/pushed.

Artifact repo remote proof:
- initial artifact publication commit: `fdc4658`
- later stable-artifact update commit: `9fe5936e89faf58c5cf1747dec65c24f7b201aeb`
- final `HEAD == origin/main == 9fe5936e89faf58c5cf1747dec65c24f7b201aeb`
- `unrelated-dirty.txt` remained the sole uncommitted file.

**Hotfix 2 live acceptance: PASS.**

## Validation matrix

Final corrected source gates:

- repository-runner full suite: **371/371 PASS**
- repository-setup full suite: **44/44 PASS**
- UI activity-contract suite: **15/15 PASS**
- Edge TypeScript `--noEmit`: **PASS**
- Edge contract-generation + MCP protocol suites via the proven esbuild bundle → `node --test` harness: **12/12 PASS**
- focused server-instruction/document-lifecycle regression: **PASS**
- focused execution-routing contract regression: **PASS**
- model-comprehension gate: **PASS** (20 golden cases / 2 clients)
- explicit RepositoryHistory v4→v5 migration regression: **PASS**
- `git diff --check`: **PASS**
- canonical release/version surfaces contain no stale 2.4.9 projection: **PASS**
- no artifact R2/KV/D1 storage integration: **PASS**
- artifact content Edge proxy-only test: **PASS**
- clean-snapshot `Test-ReleasePreparation.ps1`: **PASS**

Known unrelated pre-existing workspace issue:
`cargo xtask check` proceeds through the release/model-comprehension gates but the later workspace-wide `cargo fmt --all --check` reports formatting drift in:
- `setup/src/access.rs`
- `setup/src/onboarding.rs`
- `setup/src/tunnel.rs`
- `setup/src/worker.rs`

Those files are unrelated to this hotfix/release dirty set and were intentionally not modified. This is **not** a Developer 2.4.10 release blocker.

## Signed build evidence

Final candidate was built side-by-side from clean `main@1bf79a7`, reusing:
- previous install root: r26
- verified 2.4.9 media
- existing offline node/corepack environment
- no live generation/tunnel mutation during build

Signing certificate thumbprint:
`ECB51654AC97D9CD02DC636ECC922320065A8B66`

RFC3161 signed/verified:
- `Developer.exe`
- `repository-runner.exe`
- `repository-setup.exe`
- `Developer.Identity-2.4.10-V8-x64.msix`

Sparse identity version:
`9.0.13.27`

## Zero-downtime rollout evidence

The canonical `Activate-DeveloperRelease.ps1` generation-first path was used.

Observed cutover:
- active generation: 3 / release 2.4.9 → generation 5 / release 2.4.10
- candidate generation prepared privately, then committed
- candidate cleared after commit
- public remote release reconciled to 2.4.10
- contract-readiness after cutover reports release 2.4.10
- lease/task affinities preserved
- generation-host was not restarted
- cloudflared/tunnel was not restarted

Online UI was live-verified **before** Desktop/AppX convergence:
- `https://developer.7x0.ir`
- Connection: Online
- MCP healthy
- p3b-v7 repository history hydrated
- Prompt → Log → Artifacts layout visible

Desktop/AppX convergence then completed:
- sparse identity advanced 9.0.13.26 → 9.0.13.27
- only the old `Developer.exe` process was stopped
- r27 Desktop launched with a visible window
- generation host and tunnel PIDs remained unchanged
- active generation remained 2.4.10 with no candidate

## Final installer media

Both requested final installer folders are complete and comprehensively verified:

- Windows 11: `D:\Developer\Repositories\p3b-v7\dist\windows\Developer-2.4.10-USB-FINAL`
  - Developer `2.4.10`, package/identity `9.0.13.27`
  - minimum Windows `10.0.22000.0`
  - `DeveloperSetup.exe` SHA256 `b955aed266592af8749e350ec4f24f0b2d2b7f1ff7cebb3c51ff44184638a7d6`
  - Setup and identity MSIX Authenticode: Valid
  - all 32 `SHA256.json` entries re-hashed and matched
- Windows 10: `D:\Developer\Repositories\p3b-v7\dist\windows\Developer-2.4.10-WIN10-USB-FINAL`
  - Developer `2.4.10`, package/identity `9.0.13.27`
  - minimum Windows `10.0.19041.0`
  - `DeveloperSetup.exe` SHA256 `0d0d79e920ccfc486fabf2b0d160ad4f986fcf85a041147a8077523d88566e34`
  - Setup and identity MSIX Authenticode: Valid
  - all 32 `SHA256.json` entries re-hashed and matched

Both media stages embed the signed patched `repository-setup.exe` SHA256 `5821cf6429520a4568262cbd1453326e75955e1ef2c6f7a9fdad15520e299154`, carrying Edge fix `e4656f68b1995752d51796310e178c0cf6a429be`. No full Runner/Desktop rebuild was performed for the media refresh.

Credential behavior is intentionally secure:
- existing credentials for this same Windows user/machine are automatically migrated/reused through DPAPI-backed Developer credential storage;
- current live readiness is `CloudflareOwner=true`, `CloudflareApi=true`, `GitHubOwner=true`;
- each final `Install.ps1` waits for and verifies `cloudflare.owner.dpapi`, `cloudflare-api.dpapi`, and `github.owner.dpapi`, so an existing same-user reinstall/upgrade requires no manual token entry;
- no plaintext or plaintext-equivalent Cloudflare/GitHub secrets are embedded in portable media;
- a brand-new PC still requires a secure enrollment channel because current Developer has no safe cross-machine zero-touch credential bootstrap.

Receipt: `target/2410-media-refresh-receipt.json`.

## Git publication

Main source publication is verified. Before the final documentation/artifact commit:

`origin/main == e4656f68b1995752d51796310e178c0cf6a429be`

The following required commits are ancestors of origin/main:
- `1e42d96183778e1a5f1cfbbe5bb45c2e8b374271`
- `eb1757a4be75ad263df8966af3c9bc2801d194e7`
- `f196fe47a92640d0786f5daf109742b9300bba79`
- `1bf79a735489ae60c0fd5be2ed1d4ff165f4be91`
- `e4656f68b1995752d51796310e178c0cf6a429be`

The installed core/runtime remains built from `1bf79a7`; live Edge/UI includes `e4656f6`. The final documentation/artifact commit may therefore be newer than both without changing installed core binaries.

## Preserved unrelated work

The primary p3b-v7 working tree intentionally retains exactly these three unrelated pre-existing changes:

- `desktop/packaging/Build-WindowsRelease.ps1`
- `desktop/packaging/DeveloperSetup.iss.in`
- `desktop/packaging/SparseAppxManifest.xml.in`

They were never reset, cleaned, staged, or included in the 2.4.10 commits.

## Blockers / security boundary

**No blocker for Developer 2.4.10 runtime, artifact workflow, Online UI, Desktop, or the requested Win11/Win10 media.**

Portable brand-new-PC zero-touch Cloudflare/GitHub token provisioning is intentionally **not** implemented by embedding secrets: current Developer has no secure cross-machine enrollment channel. Existing same-user/machine credentials are automatic and verified; a new PC requires secure enrollment.

The unrelated setup rustfmt drift listed above remains outside this hotfix scope and does not block the installed/live release.

## Next actions

No implementation, rollout, acceptance, or installer-media build work remains for Developer 2.4.10.

Optional housekeeping only:
- add a dedicated secure cross-machine credential enrollment feature if true brand-new-PC zero-touch credentials are required;
- delete disposable acceptance repositories/projects/jobs when no longer needed;
- separately address unrelated setup rustfmt drift if desired.
