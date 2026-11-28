# Linux server implementation evidence — 2026-11-27

Shrimp is the sole plan authority. This file records observations, not a second plan.

## Existing state preserved

The existing Windows installation, running processes, credentials, proxy settings,
Tunnel and production Worker were not changed during this checkpoint.
Pre-existing changes to EVIDENCE.md, HANDOFF_CURRENT.md and deleted historical
documents were excluded from the private implementation branch.

## Authorized server inventory

Authenticated SSH used the owner-supplied desktop/server.txt and the existing
local SOCKS proxy. No password or token was printed. Host: Debian12 x86_64,
glibc2.36, systemd,3915MiB RAM,35GiB available disk. Only SSH22 was listening.
No pre-existing Developer, nginx, Caddy, Node or Chromium installation was found.
Inventory is not installation acceptance.

Cloudflare read-only API checks confirmed an active certificate covering
developer.7x0.ir and *.developer.7x0.ir. Preview-origin authentication and TLS
have not yet been proven on a deployed preview route.

## Source changes and hosted verification

Private branch: codex/linux-server.
Verified source commit: e8c727f78e0815e8c185d5fe27d9092773718227.
Successful run:
https://github.com/Celloshaa/remote-repository-runtime-developer/actions/runs/46054269492

- Added Linux-only init/diagnose/version entry points, private local configuration,
  identity-overwrite refusal and direct network default.
- Added Linux SIGTERM/interrupt cancellation through the existing shutdown path.
- Added a systemd notify unit; no service was installed or started.
- Added a hosted Ubuntu22.04 native source-check workflow, reading Rust from
  release.toml. Older glibc build baseline is intentional for Debian12 deployment.
- Fixed an unguarded Windows module reference in provider startup.
- Corrected Linux browser endpoint type inference without claiming browser support.
- Updated Unix test fixtures to the existing Workspace-based runtime API.
- Guarded a Windows-only regression wrapper consistently with its called fixture.

Initial run46052318707 failed with E0433/E0277/E0061/E0425 and exit101.
The successful replacement run passed the pinned compiler installation,
cargo check --locked -p repository-runner -p xtask --all-targets,
and cargo test --locked -p repository-runner cli_requires_one_explicit_config_dir.
This targeted test verifies the existing serve argument contract; it does not
prove all new init/diagnose behavior or installed service lifecycle.

GitNexus index was refreshed using index-only mode. Impact for CLI run and serve
was LOW; browser_cdp_connect was CRITICAL because of its callers. The browser edit
was limited to the non-Windows diverging-expression type annotation. Graph change
analysis included existing unrelated documentation changes, which were not published.
Focused git diff --check passed.

## Acceptance not yet achieved

At the original source checkpoint no Linux release package was built, installed or publicly registered. Public MCP,
automatic preview, hosted CI facade, native browser/profile migration and live
connector schema refresh are not accepted. No Shrimp task was marked complete.
There is no claim that a Windows browser session was migrated or that historical
lease continuity was restored.

Final owner-approved boundaries are recorded in Shrimp: Runner owns product tools
and schemas; Cloudflare owns Access/UI/explicit transport and its own diagnostics;
GitHub owns hosted CI/release execution. Live app previews use Developer only,
with no Pages/Codespaces/GitHub-App hosting or implicit fallback.

## Subsequent native runtime and transport proof

The explicitly scoped smallest-executable proof was built once on hosted Actions
run46054990207 at e0ca7f2a80876bcd105e1ccf3fca737454ec52bb. This is a debug Runner
for transport/service proof, not the final release package. Artifact15226186428:
sha256:4871450cd2caf955773aab696b4f9903b3886bc898b479f4e3c06f17e9082115.
Executable SHA256:7b722c5e7883b909065043e917012f5e536cb387ecafc19c1d62c1f1895305e0.

Verified bytes now run as unprivileged developer via developer@instance.service,
with protected /var/lib/developer/instance state and loopback58724. Stop/start
closed and reopened the listener, changed PID and preserved install/runtime/network
hashes. Repeated init preserved state and conflicting identity was refused. Only
one Developer process was present. Config directory700, config files600.

Direct transport origin runner-server.7x0.ir uses a DNS-only A record and dedicated
developer-ingress Caddy service. TLS verification succeeded; anonymous/version401,
scoped authenticated/version200, authenticated MCP server/discover200 with protocol
2026-07-28. A version-incompatible Caddy persist_config option was diagnosed and
removed before endpoint proof. New transport secret never appeared in evidence.

One idle cgroup observation: Runner1683456bytes/3tasks, ingress25321472bytes/8tasks.
This is not browser/app workload acceptance. No compiler/self-hosted CI runner was
installed on the server. Windows credential source fingerprints for cloudflare.owner,
github.owner and workers_ai.backup matched the previously supplied fingerprints.

Hosted ingress run46057231895 at270a3fc42636a0d7a1ee3c69bb3a4fcb344bd57e passed
typecheck and targeted17 ownership/transport/contract tests and produced
artifact15227426529, archive digest
sha256:1619669fbc0d7d81e1c4f040af4eac67f9736263c2ab00ddb40af1abb60fd46a.
The installed Linux code and existing Windows code share the unchanged contract
0292175755050b2028a3dba0478d821d9d11c03d714561fe2ea99aa0ed570605.

New script developer-server-router and only its new-machine path were staged.
Public developer.7x0.ir/r/developer/connection-machine returned200/online/MCPhealthy;
Windows arsham retained200/online. A narrowly scoped legacy-health Route test then
returned503 when using same-zone global fetch. That exact temporary Route was
removed immediately and Windows health returned200. The unpublished fix uses the
explicit existing-Worker service binding instead of same-zone HTTP; it requires
hosted verification and a repeated narrow live proof before full ingress cutover.

The existing connection-boundary suite produced5passes/8failures on unmodified HEAD
and the same8 failures after the transport change. These are existing contract-probe
fixture assumptions, not a passing legacy suite. Independent new transport/inventory/
contract tests passed13/13 locally before hosted17-test acceptance.

Preview, sole runtime schema authority, CI facade, primary browser migration and
final release/connector acceptance remain incomplete; no task completion is claimed.

## Attachment-governed resume

Owner attachment46a327a3-5940-4f8b-bef6-1d4fca0397b8/Pasted text.txt was read
and existing Shrimp tasks updated in place. Valid WIP and deployed identities were
preserved. Both public machine health endpoints again returned200/online.

The previous dirty preview batch passed post-edit Edge/UI type checking and focused
tests. Native candidate4446a6bdf4e152525e03a31b0d38f489f8d41cae failed hosted
run46063835776 with E0277 at the bounded response-body collector; corrected using
anyhow::Error::from_boxed. The same candidate's Edge run46063835697 passed.
Local cross-target cargo check hit the missing x86_64-linux-gnu-gcc prerequisite;
no compiler was installed on Debian and that cross-check was not called a pass.

Source now uses random UUID preview IDs bound to exact job/PID-start/socket identity,
under p-<id>.preview.developer.7x0.ir. No per-preview DNS/database was added.
Derived in-memory mappings invalidate stale owners on access and restart. Edge
resolves owner via canonical live Runner preview directories before one app forward;
this still requires live latency/lifecycle acceptance, not a claimed optimal final
directory implementation. Added stale-ID/port-reuse tests and a liveRevision-driven
UI PreviewPanel with no new polling loop.

Selected Server discovery and future product-tool calls now forward byte-for-byte;
Server readiness checks MCP revision rather than product catalog digest. Legacy
Windows remains explicitly delegated to unchanged Worker. Preselection Edge catalog
contains manage_runners/get_logs only. Removed the unused generated PUBLIC_TOOLS
product catalog from the Edge codegen output; UI and Runner descriptors remain.
Shared generated source digest is now
513dc48eba8c94a5098eb22d7ea5ca968c93d350c66815f14d6a3b19556e3b67.

Focused resumed tests passed24/24 before adding one more stale-ID regression;
the changed preview suite then passed5/5, selected transport suite9/9, and the
new catalog-ownership regression1/1. These are source evidence, not live acceptance.

Candidate d0312617ef8b6127cb47789508bb6282181a6189 was published via a task-private
Git index after the large Git tree API request timed out through the saved proxy.
User branch/index/WIP were preserved. Hosted ingress/UI run46064768289 passed;
native46064768255 passed source check and was still running tests at this checkpoint.
Later codegen-only changes are not covered by that hosted commit yet.

Follow-up: native46064768255 completed successfully, including the CLI and
preview::tests regressions. No new installed/live preview acceptance is implied.
Owner permits the required wildcard certificate configuration only if it adds no
cost. That constraint is preserved; no purchase or existing certificate removal.

TLS inventory: existing wildcard*.developer.7x0.ir does not cover the required
*.preview.developer.7x0.ir. Cloudflare quota returned advanced allocated0/used1;
the zone subscription reports Free Plan. Owner permits configuration only without
extra cost. No certificate purchased/deleted, no per-preview DNS, and no new preview
origin declared ready. Cloudflare docs require replacement certificate packs for
adding hosts: https://developers.cloudflare.com/ssl/reference/certificate-rotation/ .

Long-term deployment ownership is Developer fetch/verify/promote/restart/health/
rollback of GitHub-produced artifacts. SSH here remains authorized bootstrap only.

## Interruption audit and resumed checks

Compared the local worktree with six new GitHub commits up to 7f34443.
The interruption work added component packaging, Linux release packaging, hosted
browser tests, version PR automation, and release publishing. Local release
dry-run edits were preserved and excluded from the scoped publication.

GitHub package 46076586962 passed at b20dcb4, and hosted browser smoke
46078408327 passed. Version run 46079257112 generated the version and pushed
automation/developer-2.4.16. GitHub blocked its PR with createPullRequest because
the repository does not permit Actions to create or approve PRs. No repository
permission was changed.

Owner approved the short, opaque p-<id>.developer.7x0.ir preview hostname that
the active certificate already covers. Scoped source 639606c72bc0ac12477696a1a88e16013c7734c8
passed hosted ingress/UI 46121237420, native 46121237576 and component preparation
46121237587. The exact candidate package was dispatched as 46121438563.
The ingress artifact 15253677071 was independently checked against GitHub
digest and source SHA. The preview Access application uses the existing
account-member policy. Wildcard DNS and Worker traffic activation remain pending.

Authenticated public health showed Linux MCP HTTP 200 on the previous runtime
proof and Windows downstream HTTP 530. No Developer, Runner, cloudflared or
58724 listener was present on Windows. DeveloperMcp-FullAccess-Arsham was
Disabled. Tunnel logs recorded Cloudflare discovery DNS timeout and Access JWKS
fetch EOF. Windows runtime and saved proxy settings were not changed.

Supported browser APIs transferred cookies, localStorage in 11 origins, and
IndexedDB in 6 origins. The destination retained imported cookies after restart.
After the owner logged in on the canonical Windows source, Google account home
was reached on the source, but Linux still redirected to the public account
page after supported cookie import. Authentication acceptance remains open.

Candidate package 46121438563 finished successfully, artifact 15253608291
with GitHub ZIP digest sha256:fa3a95f74af6a1aa4452624d983f7b302cfb71d7b2c81dc1b42d4f5132e93ed2.
The owner UI build at 4f7b8ab passed in run 46122250212. GitHub artifact
15253804657, its Worker bundle and all three UI file checksums verified.
Only Edge and workflow files changed after the accepted native package source.

Configured the one proxied wildcard DNS placeholder, using the existing
certificate and the existing account-member Access policy. An HTTPS request
to a sample wildcard hostname passed certificate verification and received
the Access login redirect. No billing change or new certificate order.

Debian package transfer lost its SSH session. Subsequent authenticated-path
attempts over the saved SOCKS proxy closed before the SSH banner. A direct
TCP connection returned an OpenSSH banner, but direct native and Paramiko
clients timed out before authentication during key exchange. Cutover remains
pending, with the production symlink and Worker deployment preserved.

## Debian reinstall and direct-only installer

The owner selected direct HTTPS for Linux and Cloudflare Tunnel for Windows.
SSH over the saved SOCKS route reached Debian 12 x86-64. The saved password worked
and the server presented the recorded post-reinstall Ed25519 fingerprint. Only
the task-specific trust entry for this host was changed. Initial inventory found
no active Developer release. The existing origin DNS record already matched the
reinstalled server. The machine retains the `developer` slug.

Source `71b87c54a21e71d091612ed2b20205fe10455c06` adds a direct-only installer,
private stdin credential import, and installer provenance. GitHub Actions
native run `46128651891`, component run `46128653463`, and package run
`46128860906` succeeded. Package artifact `15257455407` has ZIP SHA-256
`66f729f95f96230483c538739e2a44351267104f71845cc9234906ba0ca3de72`.
The server download closed its SSH channel after receiving the complete file.
The downloaded size and SHA-256 matched GitHub and the verified file was reused.
There was no local WSL build or test.

Installed Developer 2.4.15 from the verified archive with GitHub and both saved
Workers AI accounts supplied through private stdin. Both systemd units are active
and enabled. The repeat install preserved the configuration and credential
fingerprints and both service PIDs. Caddy obtained a trusted certificate. The
origin returned HTTP 401 without the scoped machine token and HTTP 200 with it.
The Runner returned HTTP 200 for `server/discover` and `tools/list`, with 15 tools.

Activated the verified ingress and UI artifact from run `46122250212` on
`developer-server-router`. The `developer` machine reported online and negotiated
MCP over direct HTTPS with HTTP 200. Edge and Runner reported contract SHA-256
`490a028e2cd43f6d85f6172961a9932182a44d09bfd6588cf5278e58e7c7310c`.
The wildcard preview route is active, its TLS check passed, and unauthenticated
navigation was redirected to Cloudflare Access. An authenticated interactive
preview session has yet to be exercised on this reinstall.

Opened the existing Windows Desktop through its registered launch entry.
The `arsham` machine reported the Tunnel and MCP ready and HTTP 200. The
Windows vault, Workers AI, instance settings, and protected Cloudflare file
fingerprints matched the pre-launch snapshot. The installed AppX remained
`9.0.17.2`. The old in-memory lease was never restored.

The saved owner-side controller on this Windows machine is
`%TEMP%\developer-direct-install.py`. It used package run `46128860906` and the
pinned SSH entry. When an OS reinstall erases the machine channel token, the
same new token must also replace that machine's Worker binding. The GitHub and
Cloudflare owner credentials were reused without rotation.

## Online setup recovery and refresh changes

The installed Linux Runner returned `completed: false` at the workspace step.
The repository root was unset and the other setup prerequisites were ready.
Created a private Developer-owned `/var/lib/developer/repositories` directory and
registered it through the canonical owner projects API. The canonical onboarding
API then saved the ready state. The Linux installer now performs the same setup
after local readiness and preserves an already configured repository root.

Source `f8f842912aa1df159bb2cc0897dde6aab9d25d73` passed hosted ingress/UI
`46134167325`, Linux native `46134168152`, and component preparation `46134171421`.
The matching UI/Worker artifact `15259290997` was verified and deployed.
Refresh batches now combine incoming change domains while earlier work is in
flight. The Linux log view uses existing bounded history pages to catch up when
its newest page no longer overlaps known entries. The machine-qualified endpoint
rejects conflicting machine headers and leases. The handoff UI checks the
colon-delimited Runner lease format. Durable cross-connection machine ownership
and automatic GitHub commits/pushes remain open in Shrimp.

After deployment both public machine probes returned MCP HTTP 200. Linux was
online over direct HTTPS and Windows was online over its existing Tunnel. Windows
AppX remained `9.0.17.2` and protected state fingerprints matched the baseline.
The owner confirmed the refreshed signed-in UI opens for the Linux machine.
A busy live log reconnect still needs acceptance.

GitHub Actions package run `46134427576` succeeded for the same source. Its
`developer-linux-release-x86_64` artifact is `15258898790` with ZIP SHA-256
`0170912bf57e2b2e469124484795a8ddda64e2ccb719ce177a2b4713238eb2c7`.
The final release tag still awaits the remaining machine ownership, GitHub sync,
and live log acceptance checks.

## Machine continuity audit

Before and after the scoped ingress change, authenticated machine health reported
downstream MCP HTTP 200 for `arsham` through its Tunnel and `developer` over
direct HTTPS. The earlier Access 403 did not reproduce. The UI retains its
selection in the workspace URL state. Its one-minute healthy probe reads
connection health and does not change the selected machine.

The legacy root Worker returned control discovery for Windows-qualified requests.
The adapter now dispatches qualified product discovery and calls through the
existing authenticated managed Runner path. Source
`eab66779fabaa925d0a113aa08c27e936d1a67ef` passed hosted run `46135998180` and
ingress artifact `15259533539` was verified and deployed. The routing suite
passed 8 tests. The health-observer and handoff suites passed 9 tests.

Windows loopback MCP discovery, list, repository open, capabilities and lazy
discovery through `invoke` returned HTTP 200 with a Runner-owned `arsham`
lease. The simple close probe was rejected by the turn review requirements.
Linux initially failed to open a workspace because the system skill was missing.
Restored the tracked built-in skill files and verified discovery, list, workspace
open, capabilities and close on `developer`. Future packages include that skill.
Neither installed binary was rebuilt. A real ChatGPT OAuth reconnect and
machine switch remain unverified. The unqualified control surface still exposes
MCP URLs for initial connector setup.

## Shared connector owner selection

Owner-confirmed ChatGPT acceptance: refreshing the existing unqualified connector
now exposes `select_runner`, `open_repository`, `invoke`, and the broader Runner
surface. This confirms that the model is no longer trapped in control discovery.

Shared discovery obtains product descriptors from the selected Runner and appends
the small routing/control contract. The selected Runner is stored by a hash of the
authenticated Access subject in D1. Primary-session reads keep selection changes
consistent. UI and MCP use that same record, with `developer` as the initial default.
Lease ownership continues to take precedence over later default selection changes.
Windows named diagnostics dispatch to its existing authority with working Access
credentials. The new gateway had an empty Windows service-secret binding, while
the existing Windows Worker retained the working authentication path.

Final deployed source `ce523de4043890f8675a3298af73d55885f434a7` passed hosted
run `46137856115`. Artifact `15259749482` had verified ZIP SHA-256
`0322d9366ebc628d64e37f94d03ed42850ee6e6be8b6b6a4e2d44a4b8d83c97a`.
Focused regression keeps one endpoint across fresh clients, uses logical Runner
selection, checks persisted selection and retains separate leases after switching.
Its authentication and Runner transports are test fixtures. This evidence is
distinct from the owner's authenticated ChatGPT catalog confirmation.

Real loopback Runner checks on both machines opened a repository, called
capabilities, invoked lazy discovery twice on one lease, and closed successfully
with the required semantic review. The Linux check cloned and registered the
existing `Celloshaa/codex-global-policy` repository for the read-only proof.
The remaining live acceptance is an authenticated shared-connector operation,
reconnect and intentional switch in the owner's ChatGPT session. Those credentials
are not available to this Codex process. No installed binaries were rebuilt.

## Owner live acceptance and ephemeral Turn correction

The owner tested the same authenticated shared connector. Logical selection of
both machines succeeded. Windows diagnosis returned reachable=true, no failed
layer and authenticated MCP HTTP 200. Windows repository opening and closing
also succeeded. The owner restored the selected Runner to `developer`.

The owner reproduced an executable-workspace defect on Linux. Workspace opening
returned a lease and advertised discovery, but had never created the Turn required
by invoke. The correction uses the existing access-session and request-Turn
lifecycle. The canonical workspace input now requires exact `user_prompt` and
accepts the existing interaction ID. Its output includes conversation, work
session and Turn IDs. Descriptions and errors explain reopening either kind of
work context. There is no bypass of Turn/review enforcement.

Canonical types were generated by GitHub Actions through xtask. Linux source
`eab03435293b880a9a1ec5a65ad6f301c6e5a95b` passed native verification
`46139674662`. The focused regression opens an ephemeral workspace, discovers and
invokes a fixture child file tool, invokes preview discovery, reopens idempotently,
and closes with semantic review. Package and installed acceptance follow.
