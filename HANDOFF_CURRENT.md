# HANDOFF CURRENT — Developer 2.4.15 Direct Tunnel Repair and In-Place Upgrade

Status: Installed Developer 2.4.15 / AppX 9.0.17.2 is Online in preserved Manual mode. Zero-proxy DNS now passes live, but Direct HTTP/2 edge TLS and QUIC dial both time out on this network. Final media awaits Direct registration and recovery acceptance.

The installed candidate is `C:\Program Files\Developer D8\releases\2.4.15-r2`, source `b4313eb125186dbdd0c307cec4f4024087132862`. Public MCP returned HTTP 200 in Manual mode after both Direct trials. Both Cloudflare tokens and GitHub validated and the installed state fingerprint matched, including all 263 jobs. See the latest 2.4.15 zero-proxy discovery and live transport checkpoint in `EVIDENCE.md`. The pre-upgrade baseline and original execution instructions below are retained for context.

## 1. Single current objective

Ship Developer 2.4.15 as the smallest production repair that makes the Developer Cloudflare Tunnel operate directly, without the saved Manual proxy, while preserving the complete installed owner state and producing one final portable Windows 10 installer-media folder.

Completion means source + focused verification + one canonical Windows build + in-place upgrade of the currently installed Developer + Direct-mode live acceptance + final media.

Do not create another implementation plan. This file is the current execution handoff.

## 2. Source and installed baseline

- Canonical repository: `C:\Users\Arsham\Developer\Repositories\developer`
- Branch: `main`
- Current clean source HEAD before 2.4.15 implementation: `d3b615a470e8c234cecf7afde8af58a3efa98ad4`
- Current installed product: Developer `2.4.14`
- Current installed AppX: `Developer.D8 9.0.16.2`, Status=Ok
- Source commit represented by installed/final 2.4.14 media: `22e66340bef1ac02d5fd4c2d960f3893086f4491`
- Current 2.4.14 final media: `C:\Users\Arsham\Developer\Artifacts\Developer-2.4.14-WIN10-USB-FINAL`
- Current installed Developer is Online and must remain the rollback baseline until 2.4.15 is proven.

Only documentation changed between installed source `22e6634` and current HEAD `d3b615a`; current product source behavior is therefore the verified 2.4.14 behavior described below.

## 3. Verified network facts — do not rediscover

The current installed cloudflared is intentionally running through the saved Manual proxy and currently has established connections to `127.0.0.1:10809`.

Direct connectivity from this Windows machine has already been verified manually without using any proxy:

- DoH SRV query to `https://1.1.1.1/dns-query` for `_v2-origintunneld._tcp.argotunnel.com` returned `Status=0` and both Cloudflare regions on port 7844.
- Direct DoH A queries for `region1.v2.argotunnel.com` and `region2.v2.argotunnel.com` returned the current IPv4 edge sets.
- Direct DoH AAAA queries for both regions returned the current IPv6 edge sets.
- Direct raw TCP connections to multiple Cloudflare edge IPv4 addresses on port `7844` succeeded.

The problem is therefore not direct reachability to Cloudflare edge transport.

## 4. Confirmed root cause in current source

Relevant source:

- `runner/src/agent_lifecycle.rs`
- `runner/src/network.rs`
- `patches/cloudflared-edge-proxy.patch`

Current behavior:

1. `network::client_builder` already implements the correct network policy:
   - System -> normal system client;
   - Direct -> `reqwest::ClientBuilder::no_proxy()`;
   - Manual -> explicit saved proxy.
2. `tunnel_edge_proxy()` returns a proxy only for Manual mode.
3. `discover_proxy_edges()` in `agent_lifecycle.rs` immediately returns an empty edge list when `tunnel_edge_proxy()` is None.
4. Therefore Direct/System start cloudflared without explicit `--edge` arguments.
5. The patched cloudflared edge dialer uses `TUNNEL_EDGE_PROXY` only when that variable is explicitly present; otherwise edge transport is direct.
6. Without explicit edges, Direct mode falls back to cloudflared native SRV/DoT discovery.
7. This exact native discovery path is already proven unreliable on this machine: the installed Agent previously logged cloudflared exit after SRV discovery timed out for `_v2-origintunneld._tcp.argotunnel.com`.
8. Manual mode works because Developer performs SRV/A/AAAA discovery over HTTPS DoH itself, then supplies explicit `--edge` values.

## 5. Required minimal source repair

Do not redesign networking.

Generalize the existing explicit edge-discovery path so it supports Direct mode as well as Manual mode.

Required behavior:

### Manual mode — preserve current behavior

- Resolve current Cloudflare SRV + A/AAAA records through the existing Developer HTTP client using the saved Manual proxy.
- Supply the resulting validated socket addresses to cloudflared with repeated `--edge` arguments.
- Set `TUNNEL_EDGE_PROXY` to the saved Manual proxy.
- Manual Auto continues to resolve to HTTP/2 exactly as today.

### Direct mode — new repaired behavior

- Resolve the same live SRV + A/AAAA records through the existing Developer HTTP client in Direct/no-proxy mode.
- Use the current `https://1.1.1.1/dns-query` JSON DoH mechanism already implemented in `agent_lifecycle.rs`; do not add another DNS library or resolver service.
- Validate the same SRV target/port and IP parsing rules already used by Manual discovery.
- Supply the resulting live addresses to cloudflared with repeated `--edge` arguments.
- Do NOT set `TUNNEL_EDGE_PROXY`.
- Do NOT hardcode Cloudflare edge IPs.
- Do NOT persist discovered edge IPs as product state.
- Edge transport must therefore be direct TCP/QUIC according to the existing selected Tunnel protocol.

### System mode

Do not broaden this release unnecessarily. Preserve current System-mode semantics unless a required shared helper refactor makes the same explicit discovery unavoidable and focused tests prove no regression.

## 6. Implementation shape

Prefer the smallest coherent change.

Expected primary file: `runner/src/agent_lifecycle.rs`.

`runner/src/network.rs` should be changed only if a small reusable mode/query helper is genuinely required. Existing `client_builder()` and `tunnel_edge_proxy()` semantics are already correct and should be reused.

Recommended shape:

- replace the Manual-only `discover_proxy_edges` decision with one explicit-edge discovery function that knows whether explicit discovery is required for Manual or Direct;
- use `network::client_builder(config_dir)` so Direct automatically uses `no_proxy()` and Manual automatically uses the saved proxy;
- keep `TUNNEL_EDGE_PROXY` emission exactly Manual-only;
- keep cloudflared token handling, process ownership and the singleton Tunnel owner unchanged.

No second Tunnel manager, resolver daemon, watchdog service, proxy process, scheduled task or alternate remote-access architecture is allowed.

## 7. Recovery behavior — production requirement

The existing Agent-owned Tunnel supervisor remains the only recovery authority.

Recoverable failures must continue retrying automatically with bounded backoff. Preserve the existing fast-recovery-to-maximum-one-minute cadence rather than introducing aggressive polling.

Recoverable examples include:

- Direct DoH SRV/A/AAAA timeout/connectivity failure;
- temporary edge transport failure;
- cloudflared recoverable exit;
- temporary public-path unavailability.

Permanent configuration/credential rejection may pause automatic relaunch to avoid spin, but the exact actionable cause must be shown to the owner and manual retry/reconnect must remain available.

Successful recovery must reset transient failure state and the existing connection observer must move the UI back to Online without restarting Developer.

## 8. Exact diagnostics requirement — not only `Degraded`

Do not add a parallel diagnostics system. Extend the existing Tunnel snapshot / connection-health layers / messages.

The owner-facing Connection UI must make the current failing stage and cause obvious.

At minimum distinguish these stages in the existing messages/layers:

- edge discovery;
- connector start;
- connector running / waiting for Cloudflare registration;
- Cloudflare Tunnel/provider connectivity;
- public MCP verification;
- permanent credential/configuration rejection;
- automatic retry/recovery.

Examples of acceptable concise messages:

- `Direct edge discovery failed: SRV DoH request timed out. Automatic retry is active.`
- `Direct edge discovery succeeded; starting Cloudflare Tunnel.`
- `Cloudflare Tunnel exited: <sanitized bounded cloudflared error>. Automatic retry is active.`
- `Tunnel configuration was rejected: <sanitized actionable reason>. Reconnect after correcting the configuration.`

Do not expose token values, Authorization headers, credential file contents, raw secret-bearing URLs or unbounded stderr.

`tunnel-error.log` remains the durable local error evidence. Add only the smallest bounded/sanitized extraction needed so the existing Tunnel layer/summary can report the actual connector failure instead of only `cloudflared exited with ...`.

## 9. UI/UX scope

Relevant existing surfaces:

- `ui/src/features/machine/ConnectionHealthPanel.tsx`
- `ui/src/features/machine/NetworkProxyPanel.tsx`
- `ui/src/api/connection.ts`
- `ui/src/api/connectionObserver.ts`

Keep the existing professional Connection panel and layered health model.

Required UX behavior:

- `Degraded` may remain a high-level state label, but it must never be the only useful information.
- The current exact failing stage/reason must be prominent directly under/next to the status summary.
- Existing per-layer details remain available.
- If automatic recovery is active, say so clearly.
- Existing `Retry check`, `Reconnect Tunnel`, `Diagnostics`, and restart controls remain contextual; do not add duplicate actions.
- When Network settings are saved and Tunnel reconnect fails, do not swallow the exception and show only a generic notice. Surface the exact safe reconnect error returned by the Agent.
- On automatic recovery, UI must return to Online through the existing bounded observer with no app restart.

No broad visual redesign is required.

## 10. Focused regression tests

Add focused tests at the changed boundaries before broad verification.

Runner tests must prove:

1. Direct explicit edge discovery uses the Direct/no-proxy HTTP client.
2. Direct successful discovery produces explicit current `--edge` arguments.
3. Direct cloudflared launch does not set `TUNNEL_EDGE_PROXY`.
4. Manual behavior remains unchanged: explicit discovery uses Manual proxy and cloudflared receives `TUNNEL_EDGE_PROXY`.
5. Invalid/truncated/empty SRV/A/AAAA answers fail safely with an exact stage-specific reason.
6. A recoverable discovery failure remains retryable and a later success starts the Tunnel.
7. A recoverable cloudflared exit records a bounded/sanitized cause and remains under automatic recovery.
8. Permanent credential/configuration rejection does not spin and remains actionable.
9. No second Tunnel owner/process is introduced.

UI tests must prove:

- exact connection failure detail is visible, not only the state label;
- Network save/reconnect failure shows the safe Agent error;
- automatic recovery observation still transitions to Online;
- no overlapping health polling is introduced.

Reuse existing tests where they already prove a contract; do not duplicate equivalent test coverage.

## 11. Development cadence — optimize for time and cost

Do not build or run broad suites after every edit.

Use this cadence:

1. structural/source impact check only where needed;
2. implement the complete bounded Direct/diagnostics change;
3. run changed-scope sanitation;
4. run only focused Runner tests for lifecycle/network behavior;
5. run only focused UI tests for connection/network UX;
6. fix demonstrated failures and rerun only invalidated gates;
7. when source is complete, run the repository-owned consolidated gate once (`cargo xtask check` and required release-preparation checks);
8. build the canonical Windows release once;
9. install/promote that exact artifact without rebuilding unchanged source.

Reuse the existing pinned toolchain, caches, `node_modules`, component payloads and cloudflared build. Do not upgrade/download unrelated components.

## 12. Version authority

`release.toml` remains the single release pin authority.

For this release:

- `release.version = 2.4.15`
- `release.package_version = 9.0.17`

Version progression is verified and monotonic:

- 2.4.11 -> 9.0.13
- 2.4.12 -> 9.0.14
- 2.4.13 -> 9.0.15
- 2.4.14 -> 9.0.16
- 2.4.15 -> 9.0.17

Do not change the pinned cloudflared release/toolchain/component versions for this repair.

Use existing generation/release tooling for derived Contract/version data and the sparse AppX revision. The final installed AppX version must be greater than the current `9.0.16.2`; do not invent a random revision by hand.

## 13. Windows release/build authority

Authoritative pipeline:

- source/static/unit authority: Rust `xtask` and repository-owned UI tests;
- installable Windows builder: `desktop/packaging/Build-WindowsRelease.ps1`;
- personal/final media flow: existing `Build-WindowsPersonalInstaller.ps1` / `Finalize-DeveloperPersonalMedia.ps1` / `Install-DeveloperPersonal.ps1` path as appropriate to the current release flow.

Do not create a second installer path.

Final media directory must be:

`C:\Users\Arsham\Developer\Artifacts\Developer-2.4.15-WIN10-USB-FINAL`

It must keep the same final-media layout as 2.4.14:

- `DeveloperSetup.exe`
- `release.json`
- `component-catalog.json`
- `components\`
- `artifacts\`
- `evidence\`

All signatures, component hashes, release metadata and preparation gates must be green.

Because no component upgrade is requested, reuse unchanged verified component payloads where the existing release pipeline permits exact reuse. Do not rebuild/download unchanged third-party components merely because the product version changed.

## 14. In-place upgrade contract — mandatory

The currently installed Developer must be upgraded, not wiped/re-onboarded.

Do NOT:

- uninstall Developer first;
- delete `C:\Users\Arsham\AppData\Local\DeveloperD8\instance`;
- recreate the Tunnel identity;
- rotate/re-enter Cloudflare tokens;
- rotate/re-enter the GitHub token;
- clear registered repositories/workspaces/jobs/browser profile/components;
- run fresh personal credential seeding over an existing complete identity.

The existing installer already supports the required path.

`desktop/packaging/Install-DeveloperPersonal.ps1` treats an existing complete identity as an upgrade when these markers exist:

- `install.json`
- `startup.json`
- `tunnel-token.dpapi`

On that path it requires and preserves:

- `vault.json`
- `workers-ai.json`
- `cloudflare-api.dpapi`
- `credentials\cloudflare.owner.dpapi`
- `credentials\github.owner.dpapi`

and skips personal-media Seed.

The existing two configured Cloudflare account/token records and the existing GitHub token must remain present and usable.

Before installation, fingerprint state without printing secret contents:

- hashes of all credential/DPAPI files above;
- `vault.json` structure/credential IDs, not token values;
- Cloudflare account/profile count and IDs/labels only;
- Workers AI metadata;
- current network settings;
- repository/workspace registration identities and paths;
- current active jobs/history counts;
- browser profile/resource roots;
- installed component receipts.

After upgrade, compare the same state.

Credential bytes and durable owner state must remain unchanged unless an existing release mechanism necessarily updates only release/startup pointers. Any unexpected credential/token/account/repository change is a release blocker.

`install.json` is not required to be rewritten to the new product version; current architecture already treats `startup.json` / active release state as runtime authority. Do not rewrite identity metadata merely for cosmetic version consistency.

Keep the existing 2.4.14 release available for rollback until 2.4.15 live acceptance is green.

## 15. Upgrade execution order

Use the existing safe side-by-side release/activation mechanism.

Required order:

1. capture current installed baseline and secret-free fingerprints;
2. complete source + focused tests;
3. freeze one source commit/candidate;
4. run consolidated verification once;
5. build/sign the canonical 2.4.15 Windows artifact once;
6. create/finalize `Developer-2.4.15-WIN10-USB-FINAL`;
7. run the final media installer on the existing Windows user;
8. confirm the installer reports that existing target credentials/owner state were retained and seed was skipped;
9. activate 2.4.15 using the existing activation path;
10. verify 2.4.15 starts and reaches Online while the existing Manual network setting is still intact;
11. only after the upgraded runtime is proven, change Developer Network mode to Direct and select HTTP/2 for the first live Direct acceptance;
12. let the existing reconnect action restart only the Developer-owned Tunnel;
13. verify Direct live acceptance below;
14. verify preserved state/fingerprints;
15. update final evidence/handoff.

Do not switch the old 2.4.14 runtime to Direct before the repaired 2.4.15 code is installed.

## 16. Direct live acceptance

Initial live Direct acceptance uses `Direct connection + HTTP/2` to minimize variables because direct TCP 7844 is already proven on this machine.

Pass criteria:

- Developer network mode is Direct;
- application HTTP diagnostics use Direct/no-proxy mode;
- cloudflared command line contains current explicit `--edge` addresses resolved at runtime;
- cloudflared has no dependency on `127.0.0.1:10809`;
- `TUNNEL_EDGE_PROXY` is not supplied to cloudflared;
- cloudflared establishes direct edge connections on port 7844;
- Tunnel/provider evidence becomes ready;
- public MCP returns HTTP 200;
- Connection UI becomes Online;
- UI shows exact stage/cause if any intermediate step fails;
- no Cloudflare credential/token or Tunnel identity is recreated.

After stable Direct Online is proven, Auto/QUIC remain existing owner-selectable behavior and are not required to be redesigned by this repair.

## 17. Recovery live acceptance

Once Direct mode is Online, validate the existing supervisor behavior with the smallest safe controlled recovery test.

Pass:

- one controlled recoverable cloudflared exit/failure does not require Developer restart;
- Agent retries automatically with bounded backoff;
- the UI shows the actual failing/retry stage rather than only `Degraded`;
- cloudflared reconnects using Direct explicit edges;
- public MCP returns to HTTP 200;
- UI returns to Online automatically;
- only one cloudflared owner/process exists after recovery.

If performing a live connector exit would jeopardize the current execution channel, use the installed/local control path and complete this acceptance only when the same artifact can be observed safely. Do not fake a live-pass claim.

## 18. Repository/state preservation acceptance

After in-place upgrade and Direct-mode activation, verify:

- both existing Cloudflare account/token records still exist and validate;
- GitHub token still validates;
- Tunnel ID/token is unchanged;
- repository/workspace registrations are unchanged;
- jobs/history are unchanged except for legitimate new acceptance activity;
- browser profile remains the same persistent profile;
- installed components remain valid;
- existing owner settings are retained except the intentional network-mode change to Direct/HTTP2;
- normal Start-menu launch uses 2.4.15.

## 19. Final media acceptance

`C:\Users\Arsham\Developer\Artifacts\Developer-2.4.15-WIN10-USB-FINAL` must be the exact media used for the installed acceptance, or must be byte-identical to the accepted canonical installer/components.

Record at minimum:

- final source commit/tree;
- product version 2.4.15;
- final AppX package version/status;
- installer SHA-256;
- Authenticode status/signer;
- component catalog count, missing count and hash-mismatch count;
- installed release path;
- Direct-mode Tunnel/public MCP acceptance;
- state-preservation result;
- final media path.

Do not rebuild after live acceptance if source/artifact bytes did not change.

Do not delete the 2.4.14 final media until 2.4.15 installation + Direct + recovery + state-preservation acceptance are green. After that, follow the existing single-final-media cleanup policy if applicable.

## 20. Expected changed source areas

Keep the change set narrow. Expected files are primarily:

- `release.toml`
- `runner/src/agent_lifecycle.rs`
- focused Runner tests in the same module / directly related test modules
- `ui/src/features/machine/ConnectionHealthPanel.tsx` only if needed for clearer issue/recovery prominence
- `ui/src/features/machine/NetworkProxyPanel.tsx` to stop swallowing reconnect errors
- focused UI tests (`connection-observer`, `operational-health`, network/UX contract tests as applicable)
- generated release/contract files only through existing repository tooling
- `EVIDENCE.md` and this `HANDOFF_CURRENT.md` after verified completion.

Do not refactor unrelated runtime, repository, task, browser, credentials, onboarding, component, Worker or packaging architecture.

## 21. Definition of Done

Do not declare 2.4.15 complete until all are true:

- Direct-mode explicit DoH edge discovery is implemented and focused tests pass;
- Direct cloudflared launch uses explicit live edges and no `TUNNEL_EDGE_PROXY`;
- recoverable failures continue automatic bounded retry;
- exact safe connection failure/recovery information is visible in the existing Connection UX;
- release.toml is 2.4.15 / 9.0.17 and generated release data is coherent;
- consolidated repository verification is green;
- one canonical signed Windows build is produced;
- final media folder `Developer-2.4.15-WIN10-USB-FINAL` is complete;
- current installed 2.4.14 is upgraded in place to 2.4.15 without fresh onboarding;
- two Cloudflare account/token records, GitHub token, Tunnel identity, repositories/workspaces and durable state are preserved;
- installed 2.4.15 is Online in Direct + HTTP/2 with direct edge connections and public MCP HTTP 200;
- automatic recovery is proven or truthfully recorded as the only remaining live blocker;
- exact accepted installer/media hashes and final state are recorded in EVIDENCE/HANDOFF.

## 22. Explicit non-goals

Do not add:

- a second Tunnel;
- a new proxy;
- a VM/testing architecture;
- a new DNS daemon/resolver;
- a new retry/watchdog subsystem;
- new Cloudflare or GitHub credentials;
- credential rotation;
- Tunnel recreation;
- component/dependency upgrades;
- broad UI redesign;
- unrelated cleanup/refactor;
- alternate installer/update infrastructure.

Use the existing product architecture and release pipeline. The goal is a small 2.4.15 repair, a safe in-place update, and a proven Direct production connection.
