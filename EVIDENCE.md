# Evidence — Remote Repository Runtime

## 2026-11-21 Local Agent operational corrections — source acceptance

The configured listener `127.0.0.1:58724` was absent while Desktop remained running. Its latest
readiness failure was `OperationCanceledException`; the subsequent owner stream repeatedly
reported connection refused. Directly starting the exact installed generation host restored the
listener and existing public MCP/Tunnel without restarting Desktop. The original child's exit
reason was not retained by the previous launcher and cannot be inferred from these logs.

Confirmed source defects: the named-pipe connection deadline escaped as cancellation rather
than participating in the existing startup window; startup could replace its own initializing
child; readiness checked only the control pipe; and early child exit was not inspected.
The correction retains one initializing child, requires the generation listener and control status,
distinguishes caller cancellation from the pipe's own deadline, and reports early child PID,
executable and exit code. Host output remains independent of Desktop-owned pipes so release
handoff does not depend on the departing Desktop's readers. The existing 15-second window,
150-ms interval and 750-ms
listener probe budget are unchanged. Generation and lease semantics are unchanged.

The migration's PowerShell error identifies `Unable to stop previous Developer Desktop (12428)`.
The installer ran drain as the original user despite the existing full-access Desktop being
elevated. Drain now uses installer privileges and its exact-PID fallback omits `/T`, preserving
Agent/Tunnel descendants. Identity registration and candidate Desktop launch remain user-scoped.

`install.json` still records 2.4.12. Existing bootstrap deliberately preserves that field (including
a regression asserting preservation); Desktop resolves its running release from `startup.json`.
It is not the localhost refusal's cause, so no metadata or identity rewrite is justified here.

One process snapshot found one Desktop and one WebView2 browser with six subprocesses: 146.5 MiB
aggregate private bytes and 408.3 MiB aggregate working set (shared pages can be counted more than
once). Desktop itself used 35.1 MiB private bytes. There was no duplicate Agent or WebView instance
and no demonstrated memory leak. No memory-specific optimization or service removal was made.

Source verification: Desktop incremental build passed with zero warnings/errors. The linked-source
bootstrap regression passed startup authority/integrity, delayed listener startup, duplicate-start
prevention, internal pipe timeout recovery, caller cancellation, normal shutdown/reopen and early
child failure diagnostics. Its old fixture was updated to include the required WebView state
resource. PowerShell drain parsing passed. GitNexus individual startup impacts were LOW; combined
change review was HIGH (nine flows), disclosed before proceeding. No protocol behavior changed.

The canonical version tool advances the patch to 2.4.14 / 9.0.16.0 for a signed side-by-side update;
this record establishes source acceptance, not installed acceptance. Durable snapshot, logs and
later release/runtime receipts live in
`C:\Users\Arsham\Developer\Artifacts\operational-fixes-2413-20261121-151337` and the existing Shrimp
task `7dde1d39-3d5b-43a6-864e-9f22b2d1e00c`. The historical original lease was lost during the earlier
interruption; it was not restored or recreated.

Status: V20.6.0 WINDOWS/WSL BROWSER-CAPABLE RELEASE COMPLETE AND VERIFIED. This file records observations only; `CONTRACT.json`, `LIFECYCLE.md`, `ARCHITECTURE.md`, and `ARCHITECTURE_GOVERNANCE.md` remain authoritative. The release source and artifact identities below are frozen facts; later evidence-only commits are not release-source authority.


## P9 relocation and Thin-Edge integrated acceptance — 2026-11-03

P9 is source/candidate acceptance only. It does not claim deployment, live cutover, or production readiness; those remain P10-owned.

```engineering-evidence
{
  "decision": "P9 closes relocation and Thin-Edge integrated conformance by making Developer-managed state/profile roots explicit Resolver-backed startup resources and publishing SDK-valid top-level Runner routing metadata while keeping Runner/rmcp the sole Runner-bound MCP authority.",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "P9 must prove relocation, side-by-side candidate interoperability, rollback readiness, and leave the live D7/Runner/Cloudflare control plane unchanged; final cutover belongs only to P10.",
      "evidence": "HANDOFF.md Scope Registry E and authoritative Shrimp P9 e409253f-41c5-4a8c-997e-6e13ccfa9fc4."
    },
    {
      "kind": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "statement": "Developer-managed physical roots are deployment facts, not architectural contracts; jobs/temp/workspaces/browser/WebView and Runner resources must resolve through explicit startup/component authority without OS TEMP/AppData fallback.",
      "evidence": "HANDOFF.md architecture lock plus runner/src/resource_resolver.rs and setup/src/desktop_bootstrap.rs relocation implementation and focused tests."
    },
    {
      "kind": "STANDARD_REQUIREMENT",
      "statement": "The public MCP catalog and routing metadata must be consumable by the pinned official MCP SDK while Runner-bound JSON-RPC semantics remain owned by Runner/rmcp and the Edge Thin Router routes only from standard mirrored headers.",
      "evidence": "Pinned @modelcontextprotocol/client/server 2.4.0; real-client P9 candidate exposed nested x-mcp-header rejection; edge protocol regression verifies top-level projection and raw forwarding."
    }
  ],
  "provider_reconnaissance": "Pinned official MCP SDK client/server 2.4.0 was exercised through Client + StreamableHTTPClientTransport. Real candidate discovery showed the SDK excludes tools when x-mcp-header is nested under oneOf, while top-level properties.runner is accepted. Windows Runner/Setup/Desktop artifacts and current Octofs component executable were exercised only in an isolated candidate; Cloudflare Access/JWKS and Runner origin were synthetic/local and live provider state was not mutated.",
  "alternatives": [
    {
      "approach": "Keep jobs/temp/workspaces/browser paths synthesized from config_dir and rely on tests only.",
      "tradeoff": "Smaller change but violates the explicit no-physical-path and independent-relocation contracts and leaves browser automation bypassing Resolver.",
      "evidence": "P9 audit found host_job/workspace/browser path synthesis and HANDOFF requires independent relocation/restart."
    },
    {
      "approach": "Keep x-mcp-header inside each oneOf branch for manage_projects/manage_workspaces.",
      "tradeoff": "Preserves the earlier generator shape but the pinned official SDK excludes those tools from the usable catalog.",
      "evidence": "Side-by-side official-client candidate failed before open_repository with SDK catalog exclusion; generator fix plus 41/41 Edge regression resolved it."
    },
    {
      "approach": "Project one top-level Runner header property, retain branch validation without nested header annotations, and use explicit Resolver-backed startup resources for relocatable state/profile roots.",
      "tradeoff": "Requires contract/codegen and bootstrap/resolver changes but keeps one routing authority, supports old startup compatibility, and satisfies real-client relocation acceptance.",
      "evidence": "xtask/src/contract_codegen.rs, setup/src/desktop_bootstrap.rs, runner/src/resource_resolver.rs, windows_release.rs, DesktopConfiguration.cs and candidate job c8aaec81c39945dbb44029f3c4301f5b."
    }
  ],
  "quality_attributes": [
    "correctness",
    "interoperability",
    "relocatability",
    "security boundary preservation",
    "operability",
    "backward compatibility",
    "maintainability"
  ],
  "selection": "Use explicit startup-registry state resources for jobs/temp/workspaces/automation-browser/WebView profiles, preserve legacy explicit-config-dir compatibility only for old startup registries, route Browser through Resolver, generate one SDK-valid top-level public Runner header projection, and prove the result in an isolated side-by-side candidate before P10.",
  "disconfirming_evidence": "P9 candidate uses synthetic local Access/JWKS and a copied non-secret Octofs executable, so it does not establish production Cloudflare deployment or final cutover readiness. The official SDK does not itself synthesize Mcp-Param-* headers from x-mcp-header; the host-side acceptance adapter mirrors standard routing headers. Successful synthetic missing-task routing proves Edge ownership routing, not successful lookup of a nonexistent task.",
  "constraints": [
    {
      "subject": "Final live cutover",
      "value": "Forbidden in P9; P10 only",
      "provenance": "EXPLICIT_PRODUCT_REQUIREMENT",
      "evidence": "HANDOFF.md Scope Registry E/F and Shrimp dependency P9 -> P10",
      "necessity": "Prevents candidate verification from mutating or risking the live control plane before integrated acceptance closes."
    },
    {
      "subject": "Developer-managed physical state roots",
      "value": "Resolved from explicit startup/component authority, with no OS TEMP/AppData runtime fallback",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "evidence": "HANDOFF architecture lock; startup registry and Resolver implementation/tests",
      "necessity": "Independent relocation must not silently redirect durable state or profiles to unrelated implicit locations."
    },
    {
      "subject": "Public Runner routing metadata",
      "value": "x-mcp-header Runner appears only on a top-level public input property; branch schemas keep validation but no nested header annotation",
      "provenance": "STANDARD_REQUIREMENT",
      "evidence": "Pinned MCP SDK 2.4.0 real-client behavior and edge/tests/mcp-protocol.test.ts regression",
      "necessity": "Keeps the public catalog consumable by the official client while preserving Thin Router header routing."
    }
  ],
  "claim": "source",
  "verification": {
    "source": "Focused P9 gate 105b2db978b04907acbc86a3beba9d21 exits 0 with contract sync, relocation/Plan/Windows Skill regressions, warning-free Runner/Setup/xtask Clippy and diff hygiene. Full authoritative cargo xtask check job 8b2f58d5dbcc419bbc8fbe0d50847d13 exits 0: architecture oracles and 18 model-comprehension golden cases pass, followed by Runner 233/233, Setup 18/18 and xtask 7/7 tests. A preceding parallel run exposed one nondeterministic Retrieval failover fixture failure; the exact failover test then passed once plus 12/12 repetitions and the complete full-suite rerun passed, so no production failover classification change was made. Current bundled Edge regression in job 48ee77825fc546c2aadd5b899a423553 passes 41/41 and UI production build passes before that job stops only because xtask had cleaned the ignored temporary candidate harness. Durable side-by-side candidate job c8aaec81c39945dbb44029f3c4301f5b exits 0 with tools/open/invoke/close/events/task routing/Components/UI/restart-after-repository-relocation all passing. Live D7 diagnosis remained HTTP 200 and tunnel healthy; no live mutation occurred. Fresh-Windows-checkout package job b1eca7a686aa499fbe8f3ba6d7b4d891 exits 0 at hygiene commit f1e2cb75737e6fe02f3ca17ecd3b58bd6dcf2864 after fixing contract-byte reproducibility: CONTRACT.json and its three generated mirrors are pinned LF, the stable generated contract SHA-256 is 0002875b8515a67f5e4cc81dcf3ca2f7c02778f4c749532f463ec9ec6a0f4b1a, and cargo xtask edge-build reports worker SHA-256 550ccc2319f792b734e08f600dd11887418c5d987a0bfb66c4fa4436396f2ac8 plus helper SHA-256 34a26fd16176001f56e2bbd9df0e328d167bd2599367e72013744eed218ad0bc."
  }
}
```

## V20.6.0 Browser capability release evidence — 2026-10-01

- Exact release source commit: `5e65548beb949a68b124c645ee5e41d78379251b`; exact release source tree: `8e3adb5632bc35abbf973fda7263c7b9980cb4b6`; Contract SHA-256: `5ecde520ff4c17775cd0772d9fc390614d0aa842a79ccb88dea0e109fb667430`.
- Source pins official `chrome-devtools-mcp` `1.10.1` at upstream commit `e52c6b59b476c5e04d8dd9fd4bd017ba3b3d65df`; vendored `SKILL.md` and `LICENSE` matched that upstream commit byte-for-byte.
- The authoritative `cargo xtask check` passed on the clean pushed release source: pins/Contract/source/release/product gates, Runner tests `26/26`, Setup tests `21/21`, and xtask tests `2/2`.
- Exactly one accepted package command was run for this release: `cargo xtask package --target x86_64-unknown-linux-gnu`. It produced only `dist/release/repository-runtime-20.6.0-linux-x86_64.run`; no ARM/mobile build, test, package, install, or mutation occurred.
- Exact x86_64 artifact SHA-256: `e588a4381d27feda0e88a879df36e99f6de34358a95ee58a9d04485f20a6cf57`; Runner SHA-256: `76e8bd8245afe7c7f25850391160d63ac04f6add2e33bc8f6991a185ea025cba`; Setup SHA-256: `e588a4381d27feda0e88a879df36e99f6de34358a95ee58a9d04485f20a6cf57`. Package-internal verification and a separate `cargo xtask verify-release --target x86_64-unknown-linux-gnu` both passed without rebuilding the artifact.
- Promotion ran from Developer on the exact artifact. The update unit `repository-runtime-update-20-6-0.service` completed with exit status `0`; `cargo xtask verify-deployment --instance developer` then verified release `20.6.0`, installed Runner bytes, cached artifact bytes, Contract SHA, MCP revision, and provider-managed Access.
- The expected restart briefly made the primary Runner unreachable. Carbon recovery context itself returned its pre-existing `INVALID_ARGUMENT`, but no Carbon mutation was needed: a direct Developer diagnosis immediately reported HTTP `200`, healthy Cloudflare Tunnel, and active connections, after which all work returned to Developer.
- Copula WSLg Browser uses `/home/arsha/.local/share/repository-runtime/browser/developer/chrome-profile`, owned by desktop user `arsha`; the launcher uses Google Chrome `151.0.7922.169`, `--no-first-run`, loopback remote debugging, and `--remote-debugging-port=0`. No fixed CDP port, allocator, Browser daemon, extension, `--no-sandbox`, or Windows Chrome profile is part of the feature.
- Persistent Browser acceptance passed before and after promotion. Normal close/reopen preserved `localStorage['developer-browser-acceptance'] == 'persistent-v1'`; the final fresh 20.6.0 lease loaded the official `chrome-devtools` Skill and full Chrome DevTools tool catalog; navigation and live Network request inspection (`list_network_requests` and `get_network_request`) succeeded against IANA.
- Deployed `manage_projects tools/list` contains `set_browser` and Browser status metadata. A direct deployed-protocol `enabled true -> false -> true` test changed only runtime membership: Browser remained supported and the dedicated Chrome PID stayed exactly `20970` across the toggle. An already-open ChatGPT connector session retained the pre-upgrade `manage_projects` input schema, so that client requires refresh/reconnect to expose the new action; the deployed Runner schema itself is correct.
- Runtime configuration survived promotion: Browser server/skill membership remained enabled in defaults and both existing Projects; installed Browser MCP reports `1.10.1`, the installed Skill records upstream commit `e52c6b59...`, and the persistent Browser profile/process remained intact.
- Post-release sanity passed: Learning Store read/write, GitNexus `detect_changes` (`0` source changes), Rust LSP diagnostics (`0`), Edge Runner diagnosis, Browser catalog, and Browser persistence/network inspection.

## V20.4.0 completed release evidence

- Exact release source commit: `9386cd4f2e503a5a183ffc4fc2812a23518834f6`.
- Exact release source tree: `213ec96006ffd67a1c67f7b9cde3f19f5dbb0951`.
- Contract SHA-256: `5e9527ae98bcb3be23d19cce1a810888bfc7c9613dca62e1dff395b5b15cad90`; public Runner tool count remains exactly `5`.
- Release pins verified on the Windows/WSL release machine: Node `24.18.1`, pnpm `11.21.0`, Rust `1.96.1`, Android NDK `26.3.11579264`, Goose commit `55c6228bf41845215a97baf764f69983230649f4`.
- Mandatory concurrency-first guidance is delivered through standard existing surfaces: MCP `server/discover.instructions`, the `manage_execution` catalog description, `AGENT_ENTRYPOINT.md`, and native Goose Project instructions returned by `open_repository`. The guidance tells every Agent to start suitable long-running work with `manage_execution` and immediately continue semantically independent foreground work instead of idle/repeated polling; the agent owns semantic independence and the runtime enforces only the documented real conflicts.
- Focused source oracles passed: host-job plan-guard persistence/legacy compatibility, live concurrency matrix, and continuity/open_repository instruction delivery.
- The authoritative `cargo xtask check` passed on the exact release source with pins, Contract/codegen, pinned Goose, source/recovery/release/product oracles, formatting/clippy/checks, Runner tests `37/37`, Setup tests `24/24`, and xtask tests `2/2`.
- Exactly one accepted `cargo xtask package` was run for 20.4.0. It built both supported targets and produced the universal artifact `dist/release/repository-runtime-20.4.0.run`.
- Universal artifact SHA-256: `5ad1b3aab83f512ec985c9682979710a2ccc0fe78665eaa63b0fc7a2866bf443`.
- x86_64 Runner SHA-256: `92bb387342a954e20bf96b6ee28c81f6a6507c792088676662a0c789151e572d`.
- ARMv7 Runner SHA-256: `c620c192fe642b82c672b618bf7908c45afbec2e07e42339425c820fc61123b3`.
- x86_64 Setup SHA-256: `23c5e89bdd796f6f29d8453954ec56b1dc24ee4fe03c2d93800f0131de5b0b1a`.
- ARMv7 Setup SHA-256: `c7f8b2cefbed1a6b906258b2ad15cf1b75bb2e8b2c343336df6a9569b7a6de05`.
- Package-internal `verify_release` passed, then a separate `cargo xtask verify-release` passed again on the exact same artifact and source metadata. No rebuild occurred between packaging, verification, or promotion.
- Carbon fallback was re-proven immediately before promotion by independently hashing the exact artifact on Copula and obtaining the same SHA-256 with exit code `0`.
- Promotion ran from Carbon, not through the restarting Developer transport: `cargo +1.96.1 xtask promote --artifact /root/developer-20.3.6/dist/release/repository-runtime-20.4.0.run --instance developer`. The update unit completed successfully with exit code `0` and reported `promoted version=20.4.0` with the exact artifact SHA above.
- Independent `cargo xtask verify-deployment --instance developer` passed: instance `developer`, slug `mcp-dev`, listener `127.0.0.1:27600`, release `20.4.0`, MCP revision `2026-07-28`, pinned Goose commit, Contract SHA above, installed Runner hash OK, cached release artifact hash OK, Access session `168h`, OAuth `15m/17520h`.
- After update, Edge diagnosis reported Runner protocol and Cloudflare transport healthy with HTTP `200`; Tunnel `repository-runtime-8db45476-mcp-dev` was healthy and the Project/repository registry remained `7/7`. The pre-update active Runner selection `mcp-dev` and the seven real Goose Projects were preserved.
- Live deployment acceptance on a fresh 20.4.0 lease used a non-gated repository (`plan_present=false`). A managed `sleep 30` job returned `running`; while it remained running, an ordinary foreground native shell on the same lease succeeded with exit code `0` and returned release-source HEAD `9386cd4...`. A duplicate managed `run` was rejected, `status` remained responsive, and `close_repository` was rejected while the host job ran. `stop` produced terminal `complete`, and normal `close_repository` then succeeded.
- The fresh post-update `open_repository` response itself contained the mandatory concurrency-first Project instruction, and the deployed `manage_execution` description instructed the Agent to continue semantically independent foreground work while a managed job runs.
- Carbon recovery remained healthy after deployment. Its Runner/Tunnel systemd services use automatic restart; Windows Startup launches `CarbonGitNexusRecovery.ps1`, whose loop repairs both services. A controlled Carbon Runner restart re-handshook successfully, Carbon executed tracked Git commands with exit code `0`, and a final post-deployment Carbon command returned `active\nactive` for both Carbon services plus the clean remote-matched release workspace branch.
- No new WSL distro, Developer instance, Worker, Tunnel, public endpoint, credential authority, queue, scheduler, retry framework, second executor, or public MCP schema was introduced. No credential was rotated or exposed.

## V20.3.6 completed predecessor evidence

- The durable completed Shrimp release record identifies canonical 20.3.6 source `ec3870fd8dfa66f354d8dc6680a164b1f952e5f4` and canonical universal artifact SHA-256 `c9f06d14d612522029244f1e3eba6b519027b505ff7b9dd74200ac5d60339cd5`.
- The existing Windows/WSL instance `developer` was updated in place from 20.3.6 to 20.4.0; 20.3.6 remains the historical predecessor only.
- Historical 20.3.6 long-duration disconnect/process-lifetime and same-VM reattachment evidence remains reusable because 20.4.0 did not alter those ownership/cancellation mechanisms.

The Windows/WSL 20.4.0 release task has no remaining release, package, promotion, deployment, concurrency, or Carbon-recovery evidence gap. Any later phone/Colab/ARMv7 delivery work is a separate Shrimp task and must consume the already-built canonical artifact if it requires this release; it must not rebuild 20.4.0.

## Historical V20.1 source verification

- Version: `20.1.0`.
- Contract SHA-256: `67def3346d63cc18c94e68fbff70b098ead28a3c60e4679b126c92232633f709`.
- MCP revision: `2026-07-28`.
- Toolchain pins verified: Node `24.18.1`, pnpm `11.21.0`, Rust `1.96.1`.
- Public Edge catalog remains exactly six tools: `manage_runners` plus the five Runner tools. Managed Runner catalog remains exactly five tools.
- Exactly one owner UI exists at Edge `GET /r`; `/r/<slug>` is managed MCP transport only and no Runner embeds/serves a UI.
- Browser Runner inventory/selection is `GET|PUT /r/_active`; it reads/writes the same `Control.active_slug` used by model-visible `manage_runners`. `_active` cannot collide with the Runner slug grammar.
- Runner is the parent UI context; Projects, Repository, Skills, Extensions, Plugins, Hooks, Tool Runner, and Activity operate on the selected Runner.
- Playwright acceptance: pass. In-place `mcp-dev -> mcp-mobile` switch preserved URL `/r`, reloaded Runner-owned Projects, exposed no per-Runner UI links, passed UI-001..UI-007 regressions, had zero unexpected console/page errors, and no horizontal overflow at 320 px.
- Extension quoting acceptance sent exact `args=["--label","hello world"]`.
- Contract drift in hook semantics was corrected: hooks are non-vetoing notifications/side effects; stale `HookBlocked` generated/runtime semantics were removed.
- `cargo xtask sync`: pass.
- Edge/UI TypeScript `tsc --noEmit`: pass.
- Vite production UI build: pass.
- `cargo xtask check`: pass after reconciling the stale local-UI Origin test.
- `cargo xtask test`: pass; Runner `20/20`, Setup `19/19`, zero failures.
- GitNexus `detect_changes` mapped the wide shared-UI/store blast radius; targeted `handleRunnerControl` upstream impact is LOW with one direct Worker caller. Route/tool extractors do not recognize the custom dispatcher/generated tool arrays, so `xtask` generated-contract gates remain the authority for those surfaces.
- No 20.1.0 package, artifact hash, promotion, or live deployment claim is made yet.

The remaining sections record the deployed V19 baseline and are historical; they are not V20.3.6 deployment evidence.

## Release identity

- Version: `19.0.0`.
- Package source commit: `c8112a7455f5fd743e9a627e66d93c85dcc4d742`.
- Package source tree: `b4b39f4e1e7c46d9b656d899cf0c33045153daae`.
- Contract SHA-256: `a3d1f37109fdae270d3c69aff11225246ec9fb40bc1b4b86d983b2c9c3d5cdae`.
- Pinned Goose commit: `55c6228bf41845215a97baf764f69983230649f4`.
- MCP revision: `2026-07-28`.
- Supported release targets remain exactly `x86_64-unknown-linux-gnu` and `aarch64-linux-android`.

## One build, two installations

The canonical source/build authority was only `/root/xmcp/remote_repository_runtime` on Ubuntu-Clean. `cargo xtask package` was the single release build for this source snapshot. No build was run on CarbonWSL and no independent Developer artifact was created.

- Universal artifact: `dist/release/repository-runtime-19.0.0.run`.
- Universal artifact SHA-256: `07a9da9189f57e836f75495de2ff3955059fdda885a734d5a9d1197b7503c6b2`.
- Linux x86_64 Runner SHA-256: `2c7f1e40f7f327462c1f58a002f3023e1f4b0244c1a14efada862acffdda4af6`.
- Android/Termux aarch64 Runner SHA-256: `6474dbff09cb9f9cd96900ad7ab6ac7fb3774b54c63f648688cc53c3e709f417`.
- Linux x86_64 Setup SHA-256: `617447e1bc48bd224f453567b189836423d541c6c4092cb5a5671d94662e9b08`.
- Android/Termux aarch64 Setup SHA-256: `05b2e6817148665b4a5119f6223d26b3026fb2686735334746b5b47864eaa048`.
- `cargo xtask package` completed and its internal release verification passed.
- A later independent `cargo xtask verify-release` passed for the same commit/tree/artifact and exactly two targets, without rebuilding.

The exact same universal artifact SHA was promoted to:

1. Ubuntu-Clean instance `xmcp`, slug `linux-phpw`, public origin `https://mcp.7x0.ir`.
2. CarbonWSL instance `developer`, slug `mcp-dev`, public origin `https://mcp.dev.7x0.ir`.

Both installed Linux Runner files read back as SHA-256 `2c7f1e40f7f327462c1f58a002f3023e1f4b0244c1a14efada862acffdda4af6`.

## Static and regression gates

The final package source passed the authoritative `cargo xtask check` gate:

- Runner tests: 20/20.
- Setup tests: 19/19.
- Clippy, formatting, UI/Edge TypeScript/static gates: pass.
- Goose/source-boundary/release-entrypoint/product-oracle gates: pass.
- Tool count remains exactly five public tools.
- Release pins: Node `24.18.1`, pnpm `11.21.0`, Rust `1.96.1`.

Planning regression coverage includes valid/diamond DAGs, duplicate/missing/self dependencies, cycle rejection, transition ordering, ungated compatibility, compact context, and restoration of out-of-band edits to a gated `task_plan.md`.

The business annotation invariant is release-gated and unit-tested. Every public and leased tool is exposed with exactly:

- `readOnlyHint=true`;
- `destructiveHint=false`;
- `idempotentHint=false`;
- `openWorldHint=false`.

Live `open_repository` output on both XMCP and Developer V19 confirmed this invariant for native Goose tools, extension tools, `load_skill`, `manage_config`, and `manage_plan`.

## Machine-enforced repository planning

V19 adds Runner-owned inner tool `manage_plan` under the existing public `invoke`; no sixth public MCP tool was added. Repository `task_plan.md` remains the only persistent planning truth.

Verified behavior:

- `DependsOn` is parsed as an executable DAG;
- ready/blocked state is derived deterministically;
- at most one task is `in_progress`;
- invalid/cyclic graphs and illegal task transitions are rejected;
- an incomplete gated plan without an active task blocks ordinary `invoke` work;
- ordinary tools cannot persist an out-of-band edit/deletion of gated `task_plan.md`; the prior bytes are atomically restored and `PlanBlocked` is returned;
- `open_repository` includes a compact active/ready/blocked plan summary;
- `PreToolUse` `HookDecision::Deny` is a hard Runner veto;
- normal `close_repository` is rejected while a gated plan is incomplete.

Live V19 acceptance used `manage_plan` to advance the release plan itself. An intentional `close_repository` attempt while task P9 was `in_progress` returned `PlanBlocked` and left the lease live, proving finalization cannot silently bypass the active DAG.

The external MCP client still owns whether another model turn is generated; V19 hard-enforces all boundaries owned by the Runner rather than representing a soft prompt as a host continuation primitive.

## Repository-scoped official memory

The official `@modelcontextprotocol/server-memory@2026.7.4` remains the memory implementation. Its global extension configuration now derives storage from each lease process working directory:

`<repo>/.goose/memory/project-memory.jsonl`

The extension creates `<repo>/.goose/memory/` automatically. There is no product memory database and no per-repository manual mapping.

Acceptance evidence:

- pre-release two-repository acceptance proved isolation: distinct sentinels in two repositories never cross-read;
- close/reopen preserved the repository's memory graph;
- post-release XMCP V19 wrote its probe only to `/root/xmcp/remote_repository_runtime/.goose/memory/project-memory.jsonl`; the shared `/root/.goose/memory/project-memory.jsonl` path was absent;
- post-release Developer V19 wrote its probe to `/tmp/.goose/memory/project-memory.jsonl`, survived close/reopen, and was then deleted;
- Developer's old shared `/root/.goose/memory/project-memory.jsonl` remained zero bytes with its earlier timestamp during the scoped probe;
- all acceptance sentinels and temporary memory files were removed after verification.

## XMCP deployment

`cargo xtask promote --artifact dist/release/repository-runtime-19.0.0.run --instance xmcp` installed the universal artifact without rebuilding.

`cargo xtask verify-deployment --instance xmcp` passed and read back:

- release `19.0.0`;
- artifact SHA-256 `07a9da9189f57e836f75495de2ff3955059fdda885a734d5a9d1197b7503c6b2`;
- installed Runner SHA-256 `2c7f1e40f7f327462c1f58a002f3023e1f4b0244c1a14efada862acffdda4af6`;
- Contract SHA-256 `a3d1f37109fdae270d3c69aff11225246ec9fb40bc1b4b86d983b2c9c3d5cdae`;
- Access application session `168h`;
- managed OAuth access-token lifetime `15m` and grant/session duration `17520h`.

The connector route was available again after promotion and live V19 project/open/invoke/planning/memory operations succeeded.

## Developer deployment

The same universal artifact was promoted with `--instance developer --wsl CarbonWSL`; the cached artifact on CarbonWSL verified with the same SHA before update.

`cargo xtask verify-deployment --instance developer --wsl CarbonWSL` passed and read back the same release, artifact SHA, Runner SHA, Contract SHA, Access `168h`, and OAuth `15m/17520h` values.

The existing Developer identity was preserved, including slug `mcp-dev`, listener `127.0.0.1:27600`, and network namespace `xmcpdev`.

CarbonWSL cannot currently establish outbound QUIC to the Cloudflare Tunnel edge but its TCP/HTTP2 connectivity is healthy. The first V19 update therefore reached the Cloudflare Tunnel through cloudflared's automatic HTTP/2 fallback and completed successfully. The supported persisted instance field was then set to `tunnel_protocol="http2"` and the same V19 artifact was applied idempotently, without rebuilding. The generated Tunnel unit now carries `TUNNEL_TRANSPORT_PROTOCOL=http2`; cloudflared logs `Initial protocol http2` and registers its connections directly with `protocol=http2`. The temporary pre-change metadata backup was removed after verification.

## Cleanup and final-state rules

- The temporary Developer project registration used only for acceptance was removed.
- Memory acceptance probes/files were removed.
- No Developer source tree was used for development or build.
- Release provenance remains the committed canonical package source `c8112a7455f5fd743e9a627e66d93c85dcc4d742`; later evidence-only commits do not change the artifact source identity.
- A build/test/deployment result is evidence only for the exact source, artifact, and installed state identified above.

## Current engineering proof record

```engineering-evidence
{
  "decision": "Unconditional release-owned engineering core, shared declared-proof checker and provider-native OAuth",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "Every future lease receives compact mandatory engineering core without optional skills; proof obligations reject declared arbitrary constraints",
      "evidence": "Current owner request sections 3-8 and success criteria 1-5"
    },
    {
      "kind": "STANDARD_REQUIREMENT",
      "statement": "Current MCP resource-bound OAuth, PKCE and discovery interoperability",
      "evidence": "https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization"
    }
  ],
  "provider_reconnaissance": "rmcp 3.5.0 Streamable HTTP and installed official MCP Inspector 2.7; Cloudflare workers-oauth-provider 1.2.1 owns PKCE, consent, resource validation, registration/CIMD and KV grant state. https://github.com/cloudflare/workers-oauth-provider; current official MCP 2026-07-28 schema; OpenAI https://developers.openai.com/plugins/deploy/app-review",
  "alternatives": [
    {
      "approach": "Repair optional project skill membership",
      "tradeoff": "Smaller but leaves a removable installation/config dependency and misses existing projects",
      "evidence": "Existing native open path read only lease.skills"
    },
    {
      "approach": "Embed compact core and on-demand resources in Runner; share pure checker with xtask",
      "tradeoff": "One release-owned authority, no planning/state service, mandatory availability; semantic compliance remains an agent obligation",
      "evidence": "runner/src/engineering.rs, native.rs, runtime_config.rs and xtask gates"
    },
    {
      "approach": "Add policy service or regex architecture classifier",
      "tradeoff": "New state/dependency and no reliable semantic oracle; unnecessary",
      "evidence": "Existing invocation and xtask boundaries support deterministic record completeness directly"
    }
  ],
  "quality_attributes": [
    "correctness",
    "interoperability",
    "maintainability",
    "operability",
    "complexity",
    "context cost"
  ],
  "selection": "Embedded core on every open, universal on-demand references, shared pure proof checker, provider-native OAuth and preserved child annotations",
  "disconfirming_evidence": "Instruction availability cannot guarantee semantic agent behavior or detect undeclared arbitrary constraints; checker validates declarations, not truth. No claim of semantic certification. Official SDK OAuth avoids a local state machine; KV is required provider auth state rather than repository routing state. Avoid new session/SSE/compatibility layers not required by stateless current MCP.",
  "constraints": [
    {
      "subject": "OAuth grant storage",
      "value": "Official provider OAUTH_KV binding",
      "provenance": "PROVIDER_CONTRACT",
      "evidence": "workers-oauth-provider 1.2.1 KV requirement",
      "necessity": "Provider owns revocable client/grant/token lifecycle"
    },
    {
      "subject": "Release target",
      "value": "x86_64-unknown-linux-gnu only",
      "provenance": "EXPLICIT_PRODUCT_REQUIREMENT",
      "evidence": "Current owner release boundary section15",
      "necessity": "Owner forbids mobile/ARM"
    },
    {
      "subject": "Timeout and output window",
      "value": "Only supplied caller-selected timeout_secs/max_bytes",
      "provenance": "CALLER_SELECTED_BOUNDARY",
      "evidence": "CONTRACT executionSemantics",
      "necessity": "Explicit caller observation/execution boundary; no omitted-value local cap"
    }
  ],
  "claim": "source",
  "verification": {
    "source": "Affected Runner/Setup/xtask cargo check and Edge TypeScript check passed; Edge MCP regression suite 8/8 passed. Subsequent final acceptance recorded separately below."
  }
}
```

Current constraint audit: MCP discovery ttlMs=0 is required current-schema cache metadata (not lease/auth TTL). Explicit timeout_secs and max_bytes are caller boundaries; omitted values create no deadline/window. Directory read buffers derive from Linux inotify_event + NAME_MAX and do not cap results. Runtime 10ms TCP, 100ms cancellation and 1s managed-wait polling were replaced with Linux epoll/inotify/pidfd events (https://man7.org/linux/man-pages/man7/inotify.7.html, https://man7.org/linux/man-pages/man2/pidfd_open.2.html, https://man7.org/linux/man-pages/man2/epoll_ctl.2.html). First-page discovery was replaced with Cloudflare result_info pagination (https://developers.cloudflare.com/api/resources/kv/subresources/namespaces/methods/list/ and https://developers.cloudflare.com/api/resources/zero_trust/subresources/access/subresources/applications/methods/list). Permission probes intentionally inspect one provider page, never use it as inventory. Existing Termux-only supervise polling is outside the explicitly authorized x86 scope and was not changed. Test-only timeouts/polling are test watchdogs, not production caps.

Linux systemd readiness uses the pinned cloudflared native READY notification, documented in https://github.com/cloudflare/cloudflared/blob/2026.8.1/cmd/cloudflared/linux_service.go and cmd/cloudflared/tunnel/cmd.go. Runner signals only after successful socket bind; setup no longer retries unexpected auth responses or readiness checks behind an arbitrary 500ms interval. Existing Rust/xtask machinery is used; no governance database/daemon or policy dependency was added.

20.7.0 final source acceptance: cargo xtask check passed (Runner35/35, Setup21/21, xtask5/5; TypeScript UI/Edge, fmt, clippy -D warnings and source/product/engineering gates). Focused Edge protocol8/8 and OAuth-boundary3/3 passed. Node OAuth tests use only a WorkerEntrypoint base-class test shim; actual deployed provider/Workers behavior remains a separate live oracle. GitNexus reindexed current dirty source (2747 nodes/6369 edges/237 flows); detect_changes reports171 changed symbols,84 affected flows,critical breadth. One existing core.rs/lease.rs cycle retained; graph extraction reports lower-bound metadata and cannot certify all callers. LSP runtime diagnostics returned empty; compiler/test gates supply additional semantic evidence.

Removed the Linux-only RestartSec=2s override because no value provenance exists; native systemd restart policy owns restart timing and rate controls. Termux lifecycle remains untouched. The initial compilation was stopped before any release artifact was created when this final constraint audit found the override; cached dependency compilation is reused for the sole final packaged artifact.

Live MCP acceptance found the SDK-owned default4MiB input ceiling and malformed-JSON415 response. Official rmcp3.5.0 adds duplicate-header rejection, numeric result fidelity and explicit-null structuredContent preservation; its published source still emits415 for body-deserialization failures. Developer uses its existing HTTP boundary to parse exact media types and classify only SDK error responses as JSON-RPC ParseError/InvalidRequest. Valid JSON-RPC processing stays SDK-owned. Retaining request Bytes for this error-only classification adds input retention because rmcp internally copies into BytesMut; it avoids an SDK fork/vendor/parser replacement or body parsing on the valid path. No proven product/provider/security boundary supports the4MiB cap, so max_request_body_bytes is set to addressability, not an application quota. Official source: https://github.com/modelcontextprotocol/rust-sdk/releases/tag/rmcp-v3.5.0 and https://www.jsonrpc.org/specification . Focused integration covers5MiB valid requests (test boundary only), syntax, shape, exact MIME and duplicate headers. The live-found defect requires corrective20.7.1 release; each final artifact is verified and promoted without rebuilding.

20.7.1 source acceptance: the broad xtask source/product/engineering, UI/Edge TypeScript, formatting and clippy gates passed. Workspace tests initially reported one timeout fixture startup failure (child.pid absent); isolated retry passed and the affected workspace-test stage passed Runner38/38, Setup21/21, xtask5/5 without repeating the earlier gates. Existing mcpls with a temporary repository-root configuration returned real Rust document symbols and empty diagnostics for server.rs. Official Inspector2.7.0 live durable execution, concurrent foreground command, disconnect-preserves-job, explicit stop/event wait all passed on20.7.0 before the corrective HTTP-only changes; final deployed artifact acceptance follows. Public OAuth owner authentication encountered Cloudflare login/challenge, so successful public PKCE token/tool acceptance remains OPEN rather than inferred from local or source results.


20.7.1 final deployment and MCP acceptance (2026-10-02):
- Official x86 package/verify/promote succeeded from source commit7b83adb1ba2e4b43e24b22db6f64c7de16164416, tree9ace7b341caed147b179790a262996895b1f419d. Exact artifact SHA256 ecd2d54ec27412300615b648ae812b0c17039132522da59682952c8a5246cefa; installed Runner ecac08e04292f89cd1b466eab925be5b0c70fa4897a5cb9382d898ff7317165b. No rebuild between verification and promotion. Corrective20.7.1 cycle followed material defects found in20.7.0 live acceptance. No ARM/mobile build/test/package/promotion. Release GitHub checkpoints were disabled by the supported lifecycle because GITHUB_TOKEN is unavailable.
- Installed release20.7.1, MCP2026-07-28, contract ada95f6d3211f91e1b4d09c03cb7d128daa0ef03f2c7a37969ce720cb98493ed. Runner/Tunnel active; official xtask verify-deployment passed exact binary/cache hashes, local endpoint version, Access boundaries and live public PRM/AS/PKCE metadata. Final verifier now follows provider total_pages or total_count, with empty-page inconsistency rejection; this repository-only verifier fix is not an installed Runner/Edge change.
- Official MCP Inspector2.7.0 final strict modern tools/list exit0, no stderr warnings/errors. server/discover reports developer20.7.1/currentfinal protocol. Real manage_projects/list, open/close_repository, invoke/load_skill, verify_engineering, write, invalid shell and manage_execution calls passed. Exact installed binary on a no-server/no-skill registered project always emits core and supports embedded references. Valid evidence passes; preference-based constraint declaration returns expected isError; invalid native timeout is rejected before mutation; empty writes work. Durable execution, concurrent foreground, disconnected wait preserving the job, explicit stop and event-driven completion all passed. Repeated independent Inspector clients exercise repeat/reconnect behavior.
- Live SDK boundary checks passed: unknown tool -32602, unknown method -32601, unsupported matched protocol -32022 with supported/requested revisions, malformed JSON -32700/HTTP400, exact MIME415 for application/jsonp, case-insensitive valid media200, valid5MiB input200 above removed4MiB SDK default. Public missing/invalid token401 with challenge, metadata200, hostile Origin403.
- Public Inspector stored-auth-only exits3 auth_required/HTTP401, expected for missing OAuth token. Successful public OAuth PKCE exchange and authenticated Edge-to-Runner tool calls remain OPEN: diagnostic DCR registration succeeded but the existing owner browser reached Cloudflare login/challenge and no usable owner OAuth session was available. No token was fabricated, access weakened, or owner API credential changed. Positive local/native acceptance does not establish authenticated public interoperability or production readiness. Temporary diagnostic authorization tab/callback and isolated fixture were cleaned up; real repositories were retained.
- Existing official MCP Conformance framework was not found, so it was not run or installed. Inspector acceptance is not claimed as an exhaustive Conformance certification. Full normative semantics, optional capabilities, and provider SDK behavior are bounded by the evidence and product requirements recorded above.
- Final GitNexus source graph3111nodes/7462edges/93clusters/270reportedflows. Current release source was up-to-date; compare against original b976633 reports51files/348symbols/78affectedflows, critical breadth. mcp_post upstream impact5symbols; route/handler context reviewed with LSP/compiler. Complete import-cycle enumeration reports only the existing core.rs/lease.rs cycle. Analyzer explicitly warns that flows/callable inference are incomplete; no claim of complete caller coverage. Final verifier-only delta receives a final refresh/check. Original user work is integrated/preserved and original unrelated Shrimp tasks remain.

Enforcement boundary: every open_repository response mechanically prepends release-embedded CORE regardless of optional project skills/files; detailed workflow and five references are embedded and universally available on demand. Native mutation input/schema checks, protocol/OAuth boundaries, and shared proof checker/xtask release gates are deterministic. The checker rejects unsupported declared requirement/constraint provenance and missing proof/claim-specific evidence. Provider reconnaissance, truth/completeness of evidence, semantic architectural quality and undisclosed constraints remain instruction/proof/review obligations; neither regex nor the proof checker certifies those judgments. No governance service/database/framework was added.


## Current owner connection and plan viewer corrections (2026-10-02)

Requirement: canonical public MCP connection URL and a complete persisted Shrimp plan viewer, preserving shared Cloudflare credentials and unrelated apps. Current live PRM and AS metadata already advertise https://mcp.dev.7x0.ir and /authorize. The reported /cdn-cgi/access/oauth/authorization path is not reproduced by present discovery; old host connector configuration remains a possibility, not an established diagnosis. Cloudflare Access owner login is distinct from the resource's OAuth issuer. The existing owner browser reaches a dash.cloudflare.com security challenge; authenticated public completion remains OPEN.

Measured interoperability defect: Python-urllib/3.11 received Cloudflare1010/403 for public metadata while curl succeeded. Official BIC documentation permits scoped Configuration Rules (https://developers.cloudflare.com/waf/tools/browser-integrity-check/ and https://developers.cloudflare.com/rules/configuration-rules/create-api/). A native set_config/bic=false rule is restricted to the exact public hostname and protocol discovery/registration/token/root POST paths; it does not include /r, /authorize, other hosts or other WAF settings. Live provider readback confirms zone BIC remains on, unrelated rulesets preserved; Python metadata now200 and unauthenticated root POST401. Setup and Edge-only reconciliation maintain only their own named rule. The shared token is unchanged.

Alternatives: primary polling would repeat JSON/HTTP work without needing a new event source; a task mirror/database would duplicate Shrimp authority; a second React graph framework would duplicate Solid. Selected: manage_projects plan reads configured DATA_DIR, current tasks and provider-native memory archives; after-revision waits reuse Linux inotify plus existing HTTP cancellation. Solid/SVG and Dagre provide layout, pan/zoom, minimap, outline, filters, workstreams and full record inspection. React Flow's official Dagre reference (https://reactflow.dev/examples/layout/dagre) informs interaction affordances, not a framework migration. Disconfirming evidence: file-backed statuses describe declared Shrimp task progress, not model thoughts; disconnected observations pause visibly and preserve the last snapshot. Native Shrimp archives support persisted past plans, while connected components are derived workstreams, not new persisted plans.

Constraint provenance: registered projects/configured Shrimp source and canonical in-directory regular files are correctness/owner-access invariants. No task/result limit, observer deadline, automatic polling/retry budget, additional task store or observer lease was added. Zoom bounds and layout dimensions are presentation controls and never reduce available records. Linux buffers derive from inotify_event plus NAME_MAX. Browser root redirect applies only to HTML/navigation, preserving protocol GET and POST boundaries. GitHub credentials are fetched only after explicit owner-settings disclosure rather than on every UI load.

Focused verification: five Rust plan tests cover current/history/no mutation, absent/malformed/path escape, cancellation/atomic updates, real direct-write/close/archive events, and runtime configuration source switching. Generated plan inputs are validated before observation. Edge protocol/browser-entry/OAuth12 tests pass; UI/Edge TypeScript checks pass. Playwright uses the installed runtime directly because the Browser plugin is not available; production UI assets and actual Runner MCP are exercised, with only Edge inventory/auth boundaries supplied by the isolated fixture. Public owner Access behavior is separately checked without synthetic JWTs.


Official Inspector additionally found invalid tool-input responses excluded from the declared output schema: existing ToolErrorContent(code,message,details) was emitted as structuredContent, while descriptors advertised success only. Current MCP Tools requires structured results to conform whenever outputSchema exists (https://modelcontextprotocol.io/specification/2026-07-28/server/tools). The shared contract generator now publishes the exact existing error schema alongside each declared success schema and reuses one schema constructor for typed errors and descriptors. invoke has no outputSchema and continues exact child passthrough. No error masking or new envelope was introduced. Broad source gates passed Runner43/43, Setup21/21, xtask5/5; subsequent focused schema/Inspector and final artifact/deployment acceptance are recorded separately.


Pre-package acceptance20.8.0: official Inspector2.7 validates invalid after as the expected isError/InvalidConfig (exit5), replacing the former schema-validation failure. Production UI Playwright basic and advanced runs pass with zero application errors, including full source-repository graph, real native archive navigation, live updates and tab resumption; screenshots were visually reviewed. UI fallback backend restart disclosed paused updates and kept the last snapshot. LSP plan.rs diagnostics empty. GitNexus indexed3258nodes/7906edges/98clusters/283flows; change detection33files/142symbols/79affectedflows reports critical shared breadth. Complete import-cycle enumeration finds only the pre-existing core.rs/lease.rs cycle. Analyzer warns that process/callable inference omits flows; no complete-call coverage claim. All71 pre-existing Shrimp task records remain byte-equivalent as JSON; five new owner-task records appended. No mobile/ARM artifact or source was touched.


20.8.0 final acceptance: source0a02b2c0c47332e571cb3c532d3c1c3f38d3e4b5, x86 artifact dist/release/repository-runtime-20.8.0-linux-x86_64.run SHA256 da4ddfacc832a287bcb1e43035a108e997a42b1f7aff1b76971ba7bf545c3b4b, Runner f145f5d66b03dc4a23823f98cb784d250d7c34983e107a9e135f2e64854ae4b1. Package verified and that exact artifact promoted without rebuild. Official verify-deployment PASS, Runner/Tunnel active, installed20.8.0/MCP2026-07-28/contract65403819ed55e067f2bbc08c408ea3381c099afb748d08462e124a5e57576708. Worker exact release/config and OAuth boundaries verified; native BIC rule remains version1, zoneBIC on and unrelated rulesets preserved.

Official Inspector2.7 final strict installed tools/list and modern initialize/discover exit0 with zero stderr warnings. Real installed manage_projects plan returns all76 source tasks; invalid after exits5 expected tool_is_error/InvalidConfig with valid structured schema. Exact installed binary in isolated no-skill fixture passes mandatory-core, on-demand reference, proof rejection, write and invalid native input. Long-running durable job, independent foreground, disconnected wait preserving job, explicit stop and event-driven completion pass. Final live JSONRPC unknown tool/method, unsupported version, malformed JSON, exact media and valid5MiB above former cap pass. Public metadata200/missing-or-invalid token401/hostileOrigin403 pass. Browser root GET302 to /r; protocol GET401.

Final production-asset Playwright basic/advanced/error runs PASS with zero application errors: repo/full76-node source graph, native archive/current/workstream selection, task details/URL, search/filter/blocked, graph/list, keyboard/pointer/minimap,320px responsive, real Shrimp live updates/tab return, paused last-snapshot retention/reconnect, all tabs and no automatic credential fetch. Backend is the real Runner; Edge inventory/auth is isolated fixture wiring, not a synthetic public login. Actual public owner browser still reaches dash.cloudflare.com/login security challenge. Public Inspector exits3 auth_required/HTTP401. Authenticated public OAuth exchange and deployed owner UI interactions remain OPEN. No official Conformance installation was available, so none was run or installed; no exhaustive certification/readiness claim.

Final GitNexus committed graph3259nodes7907edges98clusters283flows; compare90be8bd→release37files188symbols79affectedflows, critical shared breadth. Only existing core.rs/lease.rs cycle; analyzer coverage limits retained. LSP diagnostics empty. All71 prior Shrimp task records preserved exactly; five appended owner tasks completed, original unrelated/open tasks retained. Mobile/ARM untouched.

## OAuth connection follow-up (2026-10-02)

The owner-reported tenant Managed OAuth authorization request with its former client ID reproduces HTTP400 invalid_target / No Access application found for oauth resource. Current live public PRM200 advertises only https://mcp.dev.7x0.ir; AS200 advertises the same issuer, public /authorize, /oauth/token, /oauth/register, S256, CIMD and issuer identification. Python, browser and OpenAI user-agent checks agree. Current Access inventory confirms the former root application is now /authorize* with Managed OAuth disabled; commit8e5deeb deliberately performed that migration. No current metadata path examined advertises the former issuer. This establishes obsolete issuer selection, but does not distinguish retained metadata from manually configured host settings without access to that host app.

Fresh real public DCR returned201 for a public client. Playwright in the existing owner browser followed fresh PKCE/resource authorization via public /authorize to dash.cloudflare.com/login, with no invalid_target. Cloudflare displayed its security verification challenge; no owner login, consent, token exchange or authenticated public tool call was completed. Official Inspector2.7.0 public strict modern tools/list with stored-auth-only returned auth_required HTTP401 (expected absent authorized credentials, not a passing authenticated diagnostic). Current anonymous/invalid authentication remains fail-closed.

Provider evidence: https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/managed-oauth/ explicitly warns not to enable Managed OAuth over a server's own WWW-Authenticate; https://developers.openai.com/plugins/build/auth describes PRM/issuer discovery, per-issuer client registration, PKCE and resource validation. MCP current final authorization specification is the protocol authority; OpenAI client behavior adds no server host restriction. Smallest supported correction is fresh host app configuration/registration against the current issuer, not a cross-issuer bridge or restoration of competing root OAuth. README now records the migration procedure.

OPEN external acceptance: the reported ChatGPT app needs fresh current-issuer configuration and interactive owner authentication. No authenticated ChatGPT management session is available in the existing browser/tool environment. The Cloudflare account-login security challenge blocks automated owner authentication; no bypass, manufactured identity, or trust weakening attempted. Developer remains20.8.0; no runtime change or release justified by this diagnosis. Shared API credential, its permissions, other Access applications and mobile/ARM unchanged. GitNexus index was fresh at cfcc865; context and impact covered ensure_application and setup/update callers; existing LSP returned actual access.rs semantic symbols. Independent reviewer confirmed the issuer mismatch and rejected conflicting Managed OAuth restoration.

## Authenticated action discovery follow-up (2026-10-02)

Owner reports successful OAuth but absent ChatGPT tools. A caller-selected recent Cloudflare telemetry query established GET/authorize200, POST/authorize302 and POST/oauth/token200, followed by repeated GET/.well-known/oauth-protected-resource/authorize404, root PRM200, AS200 and OIDC404. No subsequent MCP POST/ appeared in the examined recent invocations. Sanitized diagnostics exposed only URL path, request method, protocol/media headers and status; no token/assertion/query values. Path-derived PRM discovery is consistent with a saved endpoint containing /authorize, but the exact saved ChatGPT app URL has not been observed or confirmed. The endpoint mismatch remains a strongly supported hypothesis, not a proven host configuration fact.

Current root PRM/AS canonical issuer rechecked200; path-derived /authorize PRM404 reproduced. Official Inspector2.7.0 strict modern catalog against the actual installed Runner exited0 with empty stderr and the four canonical Runner tools. Representative manage_projects/list exited0, isErrorfalse, showing developer-2036 and goose-video-studio. This proves installed Runner discovery/call behavior, not public authenticated host acceptance. Independent reviewer found all six public schemas valid Draft202012, valid names/rootinputobjects/header annotations, and no supported tool-schema defect explaining the recorded traffic. OpenAI's official https://developers.openai.com/plugins/build/mcp-server documents tool metadata/Inspector verification; current MCP versioning https://raw.githubusercontent.com/modelcontextprotocol/modelcontextprotocol/main/docs/specification/2026-07-28/basic/versioning.mdx distinguishes modern and initialization-based clients. Legacy examples alone do not prove this host made a legacy request.

No runtime modification, extra endpoint alias or speculative protocol compatibility adapter justified before observing a failing MCP request. README now explicitly distinguishes public MCP origin, browser authorization and owner UI URLs. OPEN: exact saved app URL and corrected-endpoint authenticated discovery. Existing tools expose no working authenticated app-configuration interface (attempted installed Developer diagnostic connector reports Unknown tool); no host configuration was silently changed. Current Developer20.8.0 retained; no release or Worker deployment required for documentation. Shared API credential/permissions and mobile/ARM unchanged. GitNexus refreshed via index-only and inspected routePublicMcp callers/processes; actual LSP semantic server.rs navigation requested.

Owner follow-up confirms supplied connection URL https://mcp.dev.7x0.ir/authorize and admin refresh-actions502 at2026-10-03T01:55:14Z. This matches the recorded /authorize-derived PRM discovery rather than MCP root traffic. Required correction is the host MCP server URL to https://mcp.dev.7x0.ir; /authorize remains the advertised OAuth endpoint. No server release justified for this configuration correction. Exact corrected host discovery/token/tool acceptance remains OPEN; admin configuration cannot be modified from this environment because the attempted authenticated read returned Cloudflare security challenge403. No supplied session credentials persisted in repository/planning/evidence.

## Repository workspace and compounding correction (21.0.0)

Rust previously required inapplicability whenever fewer than two array entries existed, despite the selected approach already having its own selection field. The corrected proof accepts one or more nonempty, evidence-bearing alternatives without inapplicability; an empty array requires a nonempty explanation. Malformed entries and blank evidence still fail. Schema, embedded reference and generated public descriptors agree.

Global learning remains instance-owned and visible across projects; project aliases normalize to the registered project name and remain isolated. Explicit scope is now required on writes, preserving existing data and legacy migration. This breaking input contract warrants SemVer21.0.0. Mandatory core adds a completion compounding decision, duplicate search and noise exclusions; detailed standards remain on demand. No learning entry is recorded for these changes because their lessons are encoded in current code/tests/docs/policy.

GitNexus core.rs→lease.rs→core.rs cycle retained after independent source/process review: CoreRuntime takes a borrowed LeaseMap for mutation guards; Lease owns immutable CoreRuntime→Runtime with no stored LeaseMap. No recursive ownership, initialization dependency or runtime call cycle was established. Both belong to the same Runner component; no authority requires an acyclic Rust file graph. Compiler checks pass; LSP symbols/diagnostics supplied semantic evidence, while requested cross-file definition locations were empty and are not treated as proof of absent references.

```engineering-evidence
{
  "decision": "Coherent alternatives proof, deliberate learning scope and repository workspace navigation",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "Fix alternatives semantics, explicit global/project compounding and repository-owned navigation while preserving mandatory core and existing authorities",
      "evidence": "Current owner task sections 1-6"
    }
  ],
  "provider_reconnaissance": "Existing Solid store/hash history, Runner project inventory, Linux event-driven plan observation and instance learning JSON already provide required boundaries; MCP current final 2026-07-28 Tools and OpenAI plugins/build/mcp-server and plugins/build/auth reviewed. No new integration/state framework required.",
  "alternatives": [
    {
      "approach": "Require two alternatives, implicit global writes and global dropdown navigation",
      "tradeoff": "Preserves old behavior but contradicts selected-approach comparison, deliberate scope and repository ownership requirements",
      "evidence": "runner engineering verify previously alternatives.len()<2; learning missing scope defaultglobal; prior UI tabs global"
    }
  ],
  "quality_attributes": [
    "correctness",
    "interoperability",
    "maintainability",
    "operability",
    "complexity",
    "context cost"
  ],
  "selection": "One or more actual alternatives compared with selection, otherwise justified inapplicability; explicit write scope and existing isolated retrieval; compact completion decision; existing store and hash workspace navigation.",
  "disconfirming_evidence": "No evidence that Rust core/lease file import cycle creates recursive runtime ownership or call flow: core borrows registry for mutation guards, lease owns immutable CoreRuntime. Extracting interfaces solely to erase graph cycle adds indirection. Existing global learning visibility already works; no migration, cross-instance database or auto-injection is required. Scope/proof validators cannot determine semantic truth.",
  "constraints": [
    {
      "subject": "Learning write scope",
      "value": "Explicit global or current project",
      "provenance": "EXPLICIT_PRODUCT_REQUIREMENT",
      "evidence": "Owner task section4 scope classification",
      "necessity": "Prevent accidental global promotion of project facts while preserving cross-repository reuse"
    },
    {
      "subject": "Repository view and lease matching",
      "value": "Registered repository path and matching current lease",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "evidence": "Authoritative Runner project list and lease repository ownership",
      "necessity": "Do not display or mutate repository A state as repository B"
    }
  ],
  "claim": "source",
  "verification": {
    "source": "Focused engineering4/4 and learning4/4 tests; UI TypeScript passes; coherent Playwright workspace A/B, refresh/history, global settings, missing repository and390px acceptance pass with zero page errors. Final broad and exact artifact/live evidence recorded separately."
  }
}
```

21.0.0 pre-package acceptance: final cargo xtask check PASS (Runner45/45, Setup21/21, xtask6/6; UI/Edge TypeScript, fmt, clippy and source/contract/product/proof gates). Earlier existing process-timeout test under host memory pressure missed its PID file; focused rerun passed and the clean final gate passed all tests. Playwright workspace and lease-race checks pass with zero application errors; Runner selection/refresh and same-mounted task history pass. Review corrected lease ownership and kept read-only plan state independent of lease lifecycle. GitNexus3276nodes8005edges99clusters285flows; diff25files65symbols57affectedflows reports critical shared breadth with explicit analyzer coverage limitations. Complete cycle enumeration finds only the retained core/lease cycle. Changed Rust LSP diagnostics empty; definitions that returned no locations are not absence evidence. All76 prior committed task records unchanged and prior dirty OAuth/documentation work preserved. Public DCR succeeds; actual owner browser remains blocked at Cloudflare account-login security challenge. No Conformance installation is available. Final exact artifact/live acceptance remains separate.

21.0.0 exact artifact/live acceptance: frozen source01ab716bbdbbea3d636aa297e8cc853607519658; x86 artifact dist/release/repository-runtime-21.0.0-linux-x86_64.run SHA256 a34f0afca1ad9e4e834f29084528344be96138da8210f8a457aead38cfc621a6; Runner e1a705c7f63dd93e458bfac3d3435c018cd36960382569222c9df6428914e4bf; contract5770f571e9f9da0bc4cd52346748a9f74342c091ca087b5616ef6a18fb1da3a2. One package was verified and exactly promoted, without rebuild. Official verify-deployment passes installed21.0.0/MCP2026-07-28, Worker release/config/auth boundaries, exact installed binary/artifact and active Runner/Tunnel. Identity, runtime.json, learning and credential file bytes are preserved; token permissions were never mutated. No mobile/ARM artifact, runtime or source was touched.

Official MCP Inspector2.7.0: real installed modern initialize/discovery, strict four-tool catalog, projects and actual source plan calls exit0 with empty stderr. Exact verified binary running real isolated fixture MCP passes two independent zero-optional-skill leases, mandatory core/compounding, progressively loaded reference, all four alternatives acceptance cases, explicit scope and global/project isolation, write/edit, invalid native/outer inputs, unknown tool, repeated discovery and both lease closes. Successful calls have zero warnings; expected negative cases emit tool_is_error/exit5 with structured error results. Raw live checks pass unknown method-32601, unsupported revision400, malformed JSON-32700,5MiB above former cap and foreground disconnect process termination. Official Inspector durable execution checks pass concurrent foreground, disconnected wait preserving job, explicit stop and event-driven completion.

Final production-asset Playwright workspace acceptance passes A/B titles, scoped tabs, refresh, back/forward, global settings, missing repository, no stale nodes and390px layout, with zero application errors. The browser uses real exact-binary Runner state; only inventory/auth wiring is isolated fixture configuration. Earlier focused review/race acceptance also passes late-open ownership, second-lease guard, lease close, Runner selection/refresh and same-view task history. Packaged screenshots /tmp/developer-21.0.0-workspace-a.png, workspace-b.png and workspace-narrow.png were produced. Public protected owner UI remains separately OPEN.

Current OpenAI plugins/build/mcp-server and plugins/build/auth and MCP2026-07-28 Tools guidance were reviewed for actual annotations, tool responsibilities, object inputs, structured schema/error consistency, canonical resource metadata, PKCE and host independence. No further supported transport or annotation defect was found. Inner tool schema descriptions now make deliberate learning scope and alternatives explicit. No company-knowledge search/fetch surface, host-specific alias, speculative protocol compatibility path, limiter or framework was added.

OPEN external acceptance: fresh public DCR201 and advertised S256/resource issuer are correct, but the owner browser stops at dash.cloudflare.com/login security verification. Public official Inspector strict catalog returns exit3/auth_required HTTP401, not a passing authenticated diagnostic. Final PRM/AS200, missing/invalid bearer401 and hostileOrigin403 pass; authenticated six-tool public discovery/calls and owner protected UI cannot be claimed verified. The saved host URL must be https://mcp.dev.7x0.ir, not /authorize. No working host-admin login is available to change that saved configuration. Official Conformance is not installed, so no suite was run or installed. The final Shrimp live-acceptance task remains open with this blocker rather than being marked complete.

## Unified harness P1/P2 evidence — 2026-10-03

Source/candidate evidence only; active production remains21.1.1. Existing86Shrimp tasks retained and12 genuinely missing canonical units appended. Product Design remains OPEN under exact workspace admin policy; no plan/region/client problem inferred. Raw-secret host rejection cannot be conclusively attributed from an absent host trace: Developer has no credential-value rejection rule in shell schema; Vault reuse removes the need for raw argument transport without claiming a host-policy bypass.

```engineering-evidence
{
  "decision": "Use private-file Vault references, a single final annotation projection, immutable intact Skill imports, official GitNexus readiness and deterministic compact learning retrieval",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "Canonical unified specification VAULT/ANN/CAP/ACC; preserve dirty user work, credentials, full GitNexus and Shrimp task authority",
      "evidence": "DEVELOPER_UNIFIED_HARNESS_CAPABILITIES_EXECUTION_SPEC.md \u00a7\u00a77\u201311 and current AGENTS.md"
    },
    {
      "kind": "STANDARD_REQUIREMENT",
      "statement": "Agent Skills package preserves SKILL.md and optional nested scripts/references/assets; MCP descriptors preserve output schema and documented behavior",
      "evidence": "https://agentskills.io/specification and current MCP2026-07-28 Tool contract"
    }
  ],
  "provider_reconnaissance": "rmcp3.5.0 native remote HTTPS reqwest feature matches deployed21.1.1; Stitch list_projects works. Official GitNexus1.6.12 npm gitHead matches annotated upstream tag c4ecf398de637cf779ab2238e69958cfd5d601ce; official CLI status --json includes content/analyzer freshness. Impeccable official compiled package e103efe779e2dd01274dabae83531fef00bf2563 supports local intact import and detector CLI. Product Design plugin/list reports WORKSPACE_SETTING DISABLED_BY_ADMIN; account plan unknown, no apps, no bypass.",
  "alternatives": [
    {
      "approach": "Keep runtime literal headers and use project-specific wrappers / a new secret DB",
      "tradeoff": "Duplicates credential responsibility and repeatedly exposes values; existing owner-private files already form the trust boundary",
      "evidence": "Current runtime literal Stitch header; Goose SecretBox private encrypted provider state; existing cloudflare.token and central Worker GitHub authority"
    },
    {
      "approach": "Build a marketplace, custom graph-freshness algorithm, or vector learning database",
      "tradeoff": "Adds state/dependencies without a demonstrated requirement; official directories and GitNexus status plus deterministic lexical queries satisfy current scope",
      "evidence": "Real candidate Skill import/support-file/update/membership acceptance; official status receipts; compact query745bytes versus broad full32328bytes"
    }
  ],
  "quality_attributes": [
    "security",
    "compatibility/interoperability",
    "maintainability",
    "operability",
    "complexity",
    "context efficiency"
  ],
  "selection": "Use existing instance-private file boundary and native Rust/xtask projection; import intact versioned packages into existing Skill directory with stable lease paths; upgrade pinned GitNexus to official1.6.12 without tool filtering; expose official status and retain full-record learning retrieval.",
  "disconfirming_evidence": "Literal-header rejection alone would break existing Stitch; implemented lossless startup migration before concurrent requests instead. Configured GitNexus1.6.9 lacks --json although global1.6.12 supports it; reconciled pins rather than adding a compatibility parser. All17GitNexus tools preserved; rename now binds repo explicitly and retired skipEmbeddings was documented upstream as same as default. No semantic accuracy claim is made for owner-forced annotation hints. Private files do not protect secrets from authorized shell execution.",
  "constraints": [
    {
      "subject": "Vault file permissions",
      "value": "owner-only Unix files; metadata source must be absolute regular private file",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "evidence": "Existing private instance credential boundary, source confidentiality and native-consumer integrity",
      "necessity": "Keep values out of ordinary model-visible tool results/logs and preserve immutable existing Cloudflare source"
    },
    {
      "subject": "Skill resource paths and update targets",
      "value": "Resolve within package root; reject directory link cycles and preserve unmanaged/core directories",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "evidence": "Nested reference and immutable-lease unit acceptance with escape/cycle rejection",
      "necessity": "Prevent resource escape or updates silently replacing unrelated user capabilities"
    },
    {
      "subject": "Learning limit/snippet threshold",
      "value": "Only caller-selected positive result/snippet boundaries and optional minimum score; no hidden maxima",
      "provenance": "CALLER_SELECTED_BOUNDARY",
      "evidence": "Updated manage_learning input/output schema and focused long-content/full-get test",
      "necessity": "Caller controls useful response/context without losing complete record access"
    }
  ],
  "claim": "source",
  "verification": {
    "source": "Vault2tests, future-child projection, intact import/update/scope test, selective learning test and candidate protocol/readiness/learning checks passed. Inspector candidate97policytools and Stitch Vault read PASS. Mandatory core/resources verified on projects with no optional skills. Final broader gates, production migration and exact release remain pending."
  }
}
```

## Unified harness composition and non-destructive freeze evidence (2026-10-03)

Official candidate packages: 35 imported, 27 selected workflows enabled; intact BMAD/Spec Kit/Stitch/UIUX support resources load after reopen. Impeccable remains the primary interaction methodology; BMAD supplies discovery, Spec Kit slice-quality lenses, Stitch design generation, native Browser/axe rendered evidence. No ticket/sprint/task subsystem was enabled. Five pure engineering tests and the folded-description test pass; Rust LSP returned no diagnostics for engineering.rs. Native Browser evaluates an isolated rendered fixture with axe-core 4.13.0: 0 violations, 19 passes; this is tooling evidence, not product accessibility certification. Owner's dedicated manual-login browser session is preserved; a separate dedicated Linux automation profile is used.

The read-only Vitreum sweep reproduces PILOT-GAP-A..I and PILOT-EXPAND-1..4 against the actual GAP-001..037 register. Customer demand and outcome evidence, identity lifecycle versus AI tool authorization, commercial support versus conversation escalation and supplier-wide exit governance remain distinct. No original gaps were changed or closed. Proportionality audit: trivial deterministic maintenance uses focused verification; bounded features use relevant state/quality lenses; new/cross-cutting capabilities add multidisciplinary coverage; high-risk provider/security/AI changes add contract, data/threat/evaluation and recovery evidence. Penpot is conditional and unnecessary for this established design-system extension. Product Design remains OPEN with exact WORKSPACE_SETTING / DISABLED_BY_ADMIN installation-policy evidence; no plan/region/client inference or bypass.

```engineering-evidence
{"decision": "Compose compact universal UX/discovery routing with intact official workflows and declared proof gates, retaining existing authorities", "requirements": [{"kind": "EXPLICIT_PRODUCT_REQUIREMENT", "statement": "UXH/PDH/EU3/EU4 in canonical unified spec; one concern authority, non-destructive Vitreum fixture, proportional work", "evidence": "DEVELOPER_UNIFIED_HARNESS_CAPABILITIES_EXECUTION_SPEC.md sections12,13,22,23"}], "provider_reconnaissance": "Official BMAD3cae711 and SpecKit ae5ade7 support isolated setup and resources; Stitch0337446 official Skills load with working native MCP. Impeccable e103efe intact package and local detector. ProductDesign current workspace policy DISABLED_BY_ADMIN exact external blocker. Official axe4.13 and existing nativeChrome DevTools work in dedicated Linux automation profile; owner manual-login profile remains untouched.", "alternatives": [{"approach": "Always load all upstream methodologies and use their ticket/spec stores", "tradeoff": "Duplicates task/product truth and increases context; mandatory role separation requires on-demand selected workflows", "evidence": "Existing Shrimp authority, immutable nativeSkill mechanism and upstream task support contracts"}, {"approach": "Only optional Skills without universal gap/UX routing", "tradeoff": "Agents may omit unnamed human-facing and multidisciplinary concerns", "evidence": "Canonical UXH001 PDH007 and Vitreum pilot gaps not explicitlyfirstclass in existing37GAP register"}], "quality_attributes": ["security", "compatibility/interoperability", "maintainability", "operability", "complexity", "context efficiency"], "selection": "Release-owned compact core routes risk-proportional on-demand references. BMAD owns discovery lenses, Impeccable interaction discipline, SpecKit slice quality, Stitch design generation, Browser/axe rendered evidence; Shrimp alone owns task state.", "disconfirming_evidence": "More always-on method text would increase context and duplicate authorities; only routing rules injected. Upstream SpecKit tasks and BMAD tickets would duplicate Shrimp, so omitted. BMAD UX does not supersede Impeccable; Stitch does not own methodology. Penpot adds infrastructure without durable-canvas need for the current established UI extension, so deferred conditionally. ProductDesign absence does not block OSS harness. No user research was performed; pilot findings are expert analysis, not validated market demand.", "constraints": [], "claim": "source", "verification": {"source": "Engineering5tests PASS, folded-description focused test PASS, LSP0diagnostics, candidate official35 imports27 enabled immutable loads/resources PASS; BMAD/SpecKit support scripts and nativeBrowser axe fixture operational. Actual Vitreum37GAP authority read without mutation; nine missing categories and four expansions reproduced as explicit unknowns rather than assigned feature tasks."}, "user_experience": {"task_flow": "Future agent notices human-facing impact -> loads UX guidance -> applies project design system -> verifies render/accessibility", "states": "Loading,empty,error,recovery,keyboard,focus,responsive and live updates evaluated in proportion to scope", "accessibility": "Current WCAG2.2/APG plus nativeBrowser axe4.13 fixture and manual responsibility; no certification claim", "rendered_verification": "Dedicated nativeChrome DevTools evaluates rendered fixture and axe; Activity actualrender acceptance remains subsequenthardgate", "research_basis": "Explicit owner requirements and expert review; no user interviews/analytics inferred"}, "discovery": {"coverage": [{"discipline": "business", "status": "open", "evidence": "OPEN: customer demand evidence and explicit commercial success baseline absent as first-class existingGAP (pilotA,B); no invented market assumptions"}, {"discipline": "product", "status": "open", "evidence": "OPEN: outcome/activation contract pilotB; existing GAP023 attribution and GAP028029 economics do not define success"}, {"discipline": "domain/user evidence", "status": "open", "evidence": "OPEN: pilotA observed versus stated demand/currentworkarounds; preserve existing productthesis as OWNER_DECISION"}, {"discipline": "UX research", "status": "open", "evidence": "OPEN: pilotC task research/usability acceptance distinct from GAP032 readiness"}, {"discipline": "UX/UI", "status": "relevant", "evidence": "RELEVANT: nativeBrowser/axe plusmanual contract; Impeccable primary BMADdiscovery lens"}, {"discipline": "requirements", "status": "open", "evidence": "OPEN: pilotD stable trace/change/assumption control, existing IDs retained"}, {"discipline": "architecture", "status": "relevant", "evidence": "RELEVANT: pilotExpand4 quality baseline; keep Vitreum existingarchitecturetruth; no newlayer inferred"}, {"discipline": "AI/data", "status": "relevant", "evidence": "RELEVANT: existing GAP001002013018033034 already explicitlycover representation/runtime/eval/confidence/learning; notrenameasnewgap"}, {"discipline": "security", "status": "open", "evidence": "OPEN: pilotE identity lifecycle differs from GAP020AIToolpolicy/GAP022tenantisolation; pilotF supply-chain/secureSDLC expands beyond GAP021promptinjection"}, {"discipline": "privacy", "status": "open", "evidence": "OPEN: Expand1 governance inventory/purpose/roles/residency expands GAP027retention/GAP031rights"}, {"discipline": "QA/evaluation", "status": "relevant", "evidence": "RELEVANT: GAP018AIeval plus crossquality/usability gates, notsecondAIevalfeature"}, {"discipline": "operations/reliability", "status": "open", "evidence": "OPEN: pilotGrelease/migration/rollback and pilotHcommercialsupport distinct from GAP006conversationescalation; Expand2 incident/DR expands GAP019025030"}, {"discipline": "cost/viability", "status": "open", "evidence": "OPEN: Expand3unit economics/sensitivity expands GAP023028029 without inventedmargin/quotas"}, {"discipline": "implementation", "status": "relevant", "evidence": "RELEVANT: optionalBMAD/SpecKit quality support, nativeDeveloperexecution and Shrimp-onlytaskstate"}, {"discipline": "traceability", "status": "open", "evidence": "OPEN: pilotD owner/evidence/requirement/ADR/task/test lineage; exact existingIDs retained; supplierpilotI crossdependencyexit register not merely renamingproviderGAP014019"}], "facts": [{"kind": "OWNER_DECISION", "statement": "Shrimp alone owns live task state; Impeccable ownsUX methodology", "evidence": "Current explicit authority ADR-U01/UXH002"}, {"kind": "PROJECT_FACT", "statement": "Vitreum existingGAP001..037 remainOPEN and unchanged", "evidence": "Read-only full register and before/after SHA receipt"}, {"kind": "DERIVED_ANALYSIS", "statement": "Nine missing first-class concerns and four cross-cutting expansions are discovery unknowns, not newDeveloper featuretickets", "evidence": "Independentdiscipline sweep against actualGAP text and pilotsections12/13"}, {"kind": "OPEN_QUESTION", "statement": "ProductDesign cannotinstall until workspace admin policy permits", "evidence": "Officialplugin/list WORKSPACE_SETTING DISABLED_BY_ADMIN"}, {"kind": "NOT_APPLICABLE", "statement": "Penpot persistentcanvas setup deferred for this existingDesignsystem extension", "evidence": "No materialdurablecanvasneed; codeprototype andStitch canresolvepresentlayoutuncertainty"}], "traceability": "Owner automaticqualityneed -> UXH001/PDH007 -> ADR-U01U08 authorityroles -> U3facb7b3f/U433ab632d -> engineering.rs/CORE/on-demandreferences -> engineeringdeclaredproof test + candidateSkill/browserfixtures -> finalrelease/outcome pendingU8U9"}}
```

### Activity prototype direction contract

THESIS: Immediate honest call awareness, with chronological execution separate from Plan structure. OWN-WORLD: inherit Developer's existing dark operational tokens, system sans, compact controls and restrained status colors. STORY: identify current repository, actual running calls, last call, precise times, overlap and exact Plan association; inspect safe details and return to context. FIRST VIEWPORT: repository title and scoped tabs above Activity status; session/status/task controls; flat chronological list with time, tool/Persian summary, task link and labeled outcome; explicit scroll-follow and connection controls. FORM: extend the existing workspace with a timeline and native side drawer/mobile sheet; no new visual identity or router. FINISH: render desktop/mobile, keyboard/focus, long content, empty/error/history/reconnect and follow states; record observed acceptance without user-research or accessibility-certification claims. Canonical ACT-028..030 governs the autonomous prototype gate.

Stitch design evidence: private project 8889120793361960594, design system assets/17615228812983358312, screen 40f07cf4d75c44208a3f50747cc76047 generated through the existing Vault-backed native MCP. Its timeline, parallel-state orientation and drawer organization informed the prototype. Generated unsupported WebSocket labels, fake paths/runner telemetry, extra search/density controls and keyboard promises were rejected; provider output is design evidence, not product authority. Existing native build/render workflow implements the actual contract. The local detector found one pre-existing banner border styling warning; it is advisory, not an operational failure or semantic certification. No extra method/framework was introduced for that warning.

### Activity prototype hard gate: PASS (candidate, before backend)

ACT-029 coverage: empty/no history; idle current session; running/success/failed/cancelled calls; overlapping calls; exact/no association; completed task; disconnected/reconnecting/resumed; append at bottom/scroll-up; previous session; repository switching; Activity-to-Plan and filtered return; mobile/desktop; long tool and Persian content; sanitized detail and no raw payload. The existing native Browser opens and captures the rendered prototype. One coherent Playwright session attached to that dedicated Chrome verified22 grouped checks, zero console errors and zero desktop/mobile axe violations; affected follow-up verifies resumed connection, overlap labels and sticky sheet close. Native dialog Escape/focus return passes; scroll-up preserves position and reports newcalls, Jump to latest resumes. Exact ISOtimestamps appear in details; labels never infer model thinking. Desktop/mobile screenshots were visually inspected against existing tokens and Stitch evidence; unsupported generated controls were omitted. TypeScript is green. Interval sweep matches an exact1000-interval oracle including running and zero-duration calls; no task/event cap. Manual orientation review covers ACT-030: current repository, runningtools, toolintent/name/time/status/duration/failure/overlap/tasklinks/history/details/follow/connection are explicit. Prototype data is prominently illustrative, excluded from the owner build entry. Final actualbackend routing/refresh/reconnection acceptance remains U7/U8. No Activitybackend instrumentation existed when this gate was passed.

### Activity backend milestone (U6 candidate acceptance)

{"decision": "Record owner Activity once at native invoke with private allowlisted per-session append journals and existing directory-event revision delivery", "requirements": [{"kind": "EXPLICIT_PRODUCT_REQUIREMENT", "statement": "ACT-001..031 and EU6 exact safe owner Activity, preserved concurrency, no public tool, fail-open observation", "evidence": "Canonical unified spec sections14 and25; P5 hard gate verified in Shrimp8895b4f7"}], "provider_reconnaissance": "Existing DirectoryEvents and Plan revision-observer support register-before-read and caller cancellation. Cloudflare official configuration documentation explicitly says path /api forwards /api/users; installed regex /r/<slug> therefore covers Activity subpath unchanged. Existing browser Access plus service-auth tunnel protects owner requests; OAuth bearer alone is rejected. No host trace parent exists, so parent is null.", "alternatives": [{"approach": "Add SSE delivery and reconnection state beside existing revision observer", "tradeoff": "A second one-way transport and serialization path without missing product capability; existing observer resumes from durable revisions", "evidence": "plan.rs and host_job.rs event-based observer already deployed; new actual candidate observer acceptance passes"}, {"approach": "Add async writer queue or database immediately", "tradeoff": "Extra state/lifecycle/operational dependencies; no measured append or concurrency deficit", "evidence": "Candidate overlapping bounded calls315.9ms vs baseline341.0ms; direct sample43.8ms vs baseline116.4ms, limited samples rather than statistical throughput proof"}], "quality_attributes": ["security", "reliability", "recoverability", "operability", "maintainability", "complexity", "performance efficiency"], "selection": "Private append journal and existing revision observer, a short registration/append mutex never held across tool execution, exact verified task activation captured at start, hash instead of bearer lease, typed cancellation internally with unchanged MCP response, honest unknown unfinished history.", "constraints": [{"evidence": "ACT013 redaction before persistence; owned secret-bearing projection tests and real persisted-file checks", "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT", "subject": "Private0700directory/0600journal and no raw payload", "value": "private owner boundary", "necessity": "ACT013 redaction before persistence; owned secret-bearing projection tests and real persisted-file checks"}, {"evidence": "Prevent deleting an actively written invocation journal; owner export/delete never modifies tool/task authority", "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT", "subject": "Delete running session is refused", "value": "refuse deletion while live session has running observations", "necessity": "Prevent deleting an actively written invocation journal; owner export/delete never modifies tool/task authority"}], "disconfirming_evidence": "Instruction-only or host labels cannot provide independent durable live status. An in-memory timeline loses history and UI-reconnect continuity. Synchronous append could harm latency; sampled direct/parallel workload shows no material regression but broader integrated acceptance remains. Inferring old in-progress Shrimp tasks would falsely associate calls, so explicit successful activation plus authoritative exact status is required. No task/output copy or LLM per event.", "verification": {"source": "Focused Rust5/5, Edge2/2, real candidate9/9 and LSPactivity.rs0 diagnostics; actual persisted secrets absent, overlappingcalls preserved, disconnect cancels, recording failure does not block. Final product release/live acceptance remains U8U9."}, "claim": "source"}

Candidate real tool acceptance passes9checks; five focused Rust tests and two Edge boundary tests pass. LSP activity.rs returns no diagnostics. Journal eightspans10,178bytes; no retention is invented. Allowlist excludes all arguments/results, credentialclasses, commands and rawprovidererrorstrings before persistence; unknown tool/action cannot inject secretpayload. Lease is a hash, not bearer token. Real caller disconnect records cancellation and child cleanup; wait cancellation preserves independently managed job lifecycle. Failed diskrecording leaves execution successful and exposes degraded metadata. Exact `shrimp__execute_task` activation is authoritative; completed/noactivetask calls are unassociated. File events resume observer without polling, writer queue, database, new tunnel or public MCPtool. Sampled direct43.8ms/parallel315.9ms vs116.4ms/341.0ms baseline shows no observedmaterialregression, not statisticalcapacityproof. Cloudflare path forwarding evidence: https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/local-management/configuration-file/ . P7/P8 real UI/auth/release acceptance remains. Node Workers import seam warning about CIMD is not a deployed failure: both Wrangler and official setup already enable global_fetch_strictly_public.

### Activity integration milestone (U7 candidate acceptance)

Existing repository navigation/store now owns Activity as a sibling view. URL is published before mounting a view, fixing observed exact-task substitution by Plan's first in-progress task. Exact historical task lookup searches only existing native Shrimp documents; an isolated registered native-format fixture proves archive resolution without touching actual repository task files. Missing task identity remains explicit. Reactive option selection preserves an unavailable historical task filter. Detail state tracks span identity and actual terminal updates. Manual registration refresh uses existing manage_projects authority, with no new registry/polling. Global settings remain outside repository context. Header exposes runtime-lease presence without printing its bearer token. Owner session export is safe JSON; confirmation gates deletion and active calls prevent deletion.

One coherent existing Chrome/Playwright acceptance passes15checks: real event updates/exactassociation, terminal detail, bidirectional tasklinks, refresh/back/forward, repository B isolation, missingrepository, globalsettings, deliberate disconnect/reconnect, safe export/delete-cancel, desktop/mobile renderedreflow and axe (0violations), no unexpectedapplicationerrors. Five affected history/archive checks pass; closedlease history and owner-confirmed deletion were observed before the archive fixture step. Newlease call is unassociated until explicit activation even with an existing in-progress task. Screenshots `/tmp/developer-p7-desktop.png` and `/tmp/developer-p7-mobile.png` visually reviewed against existing tokens. Download fixture initially could not write a root-owned700directory; assigning only that ownedfixture directory to Chrome's existing arsha identity resolves it, not a product download defect. Scope includes a harmless local Node import seam for Edge tests, not an OAuth/runtime replacement. No new router/store/framework/mobile or ARM changes. Final package/live acceptance remains U8U9.

## Unified U8 integrated contract review

The GitNexus complete import-cycle enumeration still reports exactly the previously evidence-reviewed core/lease Rust type relationship. No new cycle was reported. The graph is supplementary evidence: its analyzer reports limited flow enumeration and cross-language resolution gaps. Existing LSP/source and focused runtime tests supply the corresponding semantic checks. AGENT_ENTRYPOINT and verification wording now distinguish private owner Activity metadata from the removed Workbench/task/output subsystem.

Official OpenAI Plugins reference requires declared schemas for structured results. Stable Developer-owned write/edit/Vault/Skills/readiness outputs now declare success shapes; native message-bearing validation errors have an explicit alternate shape. Provider child descriptors/results remain intact. The canonical owner-required temporary annotation projection is retained; it intentionally differs from OpenAI’s semantic read-only guidance and does not change authorization. This is an explicit product exception, not a claim of universal guidance compliance.

```engineering-evidence
{
  "decision": "Unified owner Activity backend and repository UI integrated contract",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "ACT-001..031 and EU6 exact safe owner Activity, preserved concurrency, no public tool, fail-open observation",
      "evidence": "Canonical unified spec sections14 and25; P5 hard gate verified in Shrimp8895b4f7"
    }
  ],
  "provider_reconnaissance": "Existing DirectoryEvents and Plan revision-observer support register-before-read and caller cancellation. Cloudflare official configuration documentation explicitly says path /api forwards /api/users; installed regex /r/<slug> therefore covers Activity subpath unchanged. Existing browser Access plus service-auth tunnel protects owner requests; OAuth bearer alone is rejected. No host trace parent exists, so parent is null.",
  "alternatives": [
    {
      "approach": "Add SSE delivery and reconnection state beside existing revision observer",
      "tradeoff": "A second one-way transport and serialization path without missing product capability; existing observer resumes from durable revisions",
      "evidence": "plan.rs and host_job.rs event-based observer already deployed; new actual candidate observer acceptance passes"
    },
    {
      "approach": "Add async writer queue or database immediately",
      "tradeoff": "Extra state/lifecycle/operational dependencies; no measured append or concurrency deficit",
      "evidence": "Candidate overlapping bounded calls315.9ms vs baseline341.0ms; direct sample43.8ms vs baseline116.4ms, limited samples rather than statistical throughput proof"
    }
  ],
  "quality_attributes": [
    "security",
    "reliability",
    "recoverability",
    "operability",
    "maintainability",
    "complexity",
    "performance efficiency"
  ],
  "selection": "Private append journal and existing revision observer, a short registration/append mutex never held across tool execution, exact verified task activation captured at start, hash instead of bearer lease, typed cancellation internally with unchanged MCP response, honest unknown unfinished history.",
  "constraints": [
    {
      "evidence": "ACT013 redaction before persistence; owned secret-bearing projection tests and real persisted-file checks",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "subject": "Private0700directory/0600journal and no raw payload",
      "value": "private owner boundary",
      "necessity": "ACT013 redaction before persistence; owned secret-bearing projection tests and real persisted-file checks"
    },
    {
      "evidence": "Prevent deleting an actively written invocation journal; owner export/delete never modifies tool/task authority",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "subject": "Delete running session is refused",
      "value": "refuse deletion while live session has running observations",
      "necessity": "Prevent deleting an actively written invocation journal; owner export/delete never modifies tool/task authority"
    }
  ],
  "disconfirming_evidence": "Instruction-only or host labels cannot provide independent durable live status. An in-memory timeline loses history and UI-reconnect continuity. Synchronous append could harm latency; sampled direct/parallel workload shows no material regression but broader integrated acceptance remains. Inferring old in-progress Shrimp tasks would falsely associate calls, so explicit successful activation plus authoritative exact status is required. No task/output copy or LLM per event.",
  "verification": {
    "source": "Focused Rust5/5, Edge2/2, real candidate9/9 and LSPactivity.rs0 diagnostics; actual persisted secrets absent, overlappingcalls preserved, disconnect cancels, recording failure does not block. Final product release/live acceptance remains U8U9. U7 real UI15cases plus5history/archive/delete edge cases pass; desktop/mobile axe0, TypeScriptgreen, affected Edge14tests pass. GitNexus refreshed4484nodes9972edges110clusters393flows; complete cycle enumeration only existing core/lease cycle. Native structured-output schemas added from observed stable return shapes and existing native message-bearing errors, following official OpenAI Plugins reference without new dependency."
  },
  "claim": "source"
}
```

U8 candidate protocol milestone: official Inspector2.7.0 modern initialize/strict tools-list and17representative calls passed with zero Inspector warnings. Two real no-optional-skill leases receive the compact constitution and universally load embedded details. Four alternatives cases, explicit Learning scope and cross-project isolation, safe fixture write/edit, invalid inputs, unknown tools and reconnect pass. Raw live protocol tests pass malformed JSON, unknown methods, unsupported revision, a5MiBrequest above the removed former cap, and foreground disconnect cancellation. Inspector-managed execution tests pass independent long job, overlapping foreground call, disconnected wait preserving job, stop and event-driven completion. Existing official SDK compiles all99leased input schemas; its warnings about provider uint/uint32 annotation formats are retained as upstream descriptor metadata, not local validation failure. No official Conformance installation was found in the existing global/build-tools environment. Inspector stored-auth inventory is empty; public OAuth interactive Inspector acceptance is still external-owner-consent dependent. Authenticated Developer host diagnostics successfully reach the actual current Runner/tunnel. Product Design remains workspace-admin-disabled as recorded, not installed or bypassed.

U8 live Access correction: unauthenticated `/r`, `/r/`, `/r/_runners` and `/authorize` returned Worker403 without an Access challenge. Existing applications use `/r*` and `/authorize*`. Current Cloudflare application-path documentation states wildcard paths exclude their parent, while non-wildcard public destinations inherit subpaths. Setup now updates those exact prior applications in place to `/r` and `/authorize`, explicitly supplying current `destinations` as well as display domain. The former root authorization migration remains supported. Existing IDs/audiences/policies and owner API token permissions are preserved; broader apex protection would interfere with the OAuth resource/discovery endpoints. Official evidence: https://developers.cloudflare.com/cloudflare-one/access-controls/policies/app-paths/ and https://developers.cloudflare.com/api/resources/zero_trust/subresources/access/subresources/applications/ . Actual postpromotion challenge/login acceptance is required; this source correction is not itself live proof.

The integrated gate exposed a pre-existing process-group test race: its1second caller deadline could expire before the Bash login process wrote a child PID under parallel load. The test now uses the existing directory-event observer for actual child readiness before cancellation; it accepts only absent or exited-zombie child status, separating process termination from init reaping. A separate explicit1second timeout assertion retains deadline coverage. No production deadline/retry/polling change. Other final-gate corrections are lint-only: borrowed input, function/test ordering and documented single-record enum allocation choice.

Unified U8 final recovery acceptance (2026-10-04): the complete `cargo xtask check` passed after the process-test correction: Runner59/59, Setup22/22, xtask8/8; contract/source/Edge recovery/product boundaries, generated parity, TypeScript, formatting and workspace clippy passed. Native LSP returned empty diagnostics for runtime.rs, activity.rs, native.rs and setup/access.rs. GitNexus incremental refresh completed in75.3seconds, 4488nodes/9979edges/110clusters/393reportedflows; complete cycle enumeration reports only the reviewed core.rs/lease.rs type dependency. Provider reports incomplete flow/cross-language inference, so absence is not proof of no dependency. The tracked-change analysis found177symbols/115affected/45files; new untracked files are additionally covered by the refreshed graph, compiler/tests and semantic checks.

The environment reboot removed temporary acceptance fixtures, not source or Shrimp state. Official pinned BMAD3cae711 and SpecKit ae5ade7 sources were reacquired into private persistent acceptance cache; official SpecKit CLI regenerated the isolated Python/Codex/assess fixture. Installed official Stitch0337446, Impeccable e103efe and UIUX2.13 packages remain intact. No project was initialized with another planning system. All98Shrimp tasks remain; unrelated state is preserved. The native catalog authority list now names all10already-implemented Runner-owned tools, with no runtime behavior change. Source scan found no matching private-key/JWT/GitHub-token material in changed/new files. Compounding decision: the verifier/test/Access lessons are already encoded in code, tests, contracts and this evidence, so no duplicate Learning records are added. Final frozen-source gate, exact x86 artifact and postpromotion live acceptance remain U9; workspace-admin Product Design and interactive owner consent are explicitly external OPEN boundaries.

U9 live promotion acceptance (2026-10-04): source35209855e8f680df5fa256debea9677b1841e3ea was frozen, checked and packaged once for x86_64-unknown-linux-gnu. Exact repository-runtime-21.2.0-linux-x86_64.run SHA256 dd2b69cec692f88827f2a68a0cc1ab23af728ad25935178bcdef0506946b85b0 was verified and promoted unchanged. Recoverable provider TLS failures were retried using the same artifact; no rebuilt release or new runtime retry policy. Official verify-deployment passed actual installed21.2.0, exact Runner/artifact hashes, contract acaad2362b72e5e7a83756620ee41a4116a299f590e9ea3c7dd4f4adea275cc0, services and provider-managed OAuth. The postpackage xtask verifier now expects the canonical nonwildcard Access /r and /authorize paths; this verification-only correction is outside the shipped artifact.

Official authenticated public MCP Inspector2.7.0 modern final acceptance passed25operations: handshake, strict discovery, all6public annotations,99leased tools,34Skills, real Vault/Skills/readiness/Learning/Stitch calls, detailed references, four alternatives cases, safe fixture write/edit, structured invalid-input/unknown-tool errors, independent managed execution, overlapping foreground execution, stop/wait and reconnect. Every public and leased tool has readOnlyHint=true and destructiveHint/idempotentHint/openWorldHint=false as the explicit ANN business rule. Official SDK compiled99input and23output schemas; upstream uint/uint32 format annotations produce SDK warnings without schema failure. Conformance is unavailable in the existing installation. Public OAuth is now proven through the official Inspector's owner-approved login, superseding the earlier pending-consent note. Credential values and auth grants stay private outside the repository.

One coherent production-browser session passed15checks: repository navigation/title/URL,98task graph and node details, refresh, Activity live/reconnect/details/Escape, desktop/mobile axe zero violations, clean repository switching/empty state, global settings, browser back/forward, unsupported repository, direct link and no new console/page/network errors. Private persistent receipts and screenshots are under /root/.cache/developer-unified-acceptance/.38official optional packages were imported intact,30enabled plus the original4Skills; Goose memberships/defaults and existing providers remain unchanged. Vault migration preserved Stitch credential bytes and original encrypted Goose sources; existing Cloudflare owner credential remains immutable. Product Design remains workspace-admin DISABLED_BY_ADMIN/NOT_AVAILABLE, explicitly OPEN on the roadmap.

Current owner follow-up: light UI is an explicit product requirement. Minimal correction remaps existing semantic tokens and existing Plan/Activity hard-coded colors only; layout, routing, capabilities and annotations remain unchanged. README's supported clean-source x86 edge-build/edge-update is the simplest complete publication path; no Runner rebuild/restart or new theme/state framework is required. Acceptance will inspect actual light Activity/Plan rendering and contrast after this Edge-only update.

The first light-theme Edge-only build exposed an existing path-specific build omission: esbuild attempted to resolve the platform-native cloudflare:workers module, whereas the Worker runtime supplies WorkerEntrypoint. The supported Edge builder now marks that exact built-in module external. This is build-tool correctness, not an added application abstraction or Runner change; the failed attempt produced no deployable Edge updater.

The first light Edge-only updater was applied successfully from source7c3e24057837f46ea66e06a9e45b7bbcdbd2ed93, helper SHA25662b85aae370e38dfd1f0df3d6e37fb93e0f063f1d183ab852f2449d72bf051db and Worker SHA25626dd258b5d49748baa972e51eb19eb57fd0341b0bbbae7bd8c6e51f8d5bff2cf. Existing Runner/services remain21.2.0. Owner follow-up requires accessible mobile scrolling and popup dismissal. Actual graph handlers consumed every wheel event and touch-action:none prevented vertical page gestures; Activity native dialog lacked outside-backdrop handling. Minimal UI correction permits normal wheel/vertical touch scrolling, retains horizontal drag and explicit/modifier zoom, dismisses only clicks outside the dialog rectangle, and makes narrow content, drawer safe areas and touch controls reachable. No new state/router/browser stack or Runner change.

Final GitNexus refresh succeeded127.5seconds,4488nodes9979edges110clusters393reportedflows, full cycle enumeration still exactly the reviewed benign core.rs/lease.rs cycle. Comparison against original HEAD reports1188changed symbols,154affected and72files including preserved owner documents; provider partial-flow warnings limit graph absence claims. Native LSP engineering.rs diagnostics are empty; xtask's cross-crate #[path] inclusion is reported by rust-analyzer as unresolved although the file exists, the same verifier compiles and all xtask tests passed. This semantic-tool diagnostic remains explicitly OPEN rather than changing sound source or adding a shared crate merely to silence the tool.

Final owner UI follow-up acceptance (2026-10-04): the exact x86 Edge-only helper built from6fa8149e7fc1882d126d81e8bfa28bcc5a64bad8 (SHA256 d344c7b1206ed49e353b9c19b893c4b7d2d63cc306262c344afa1e45650a1faf) updated the existing Worker successfully. Worker module SHA25626dd258b5d49748baa972e51eb19eb57fd0341b0bbbae7bd8c6e51f8d5bff2cf is unchanged between the theme and interaction updates; only UI assets differ. Installed Runner remains21.2.0 with SHA25682c46d80f2ac3cd298e3c8f2b936a2b285c61787394d2d03014cde455be4d921 and the original exact full artifact remains unchanged. No Runner rebuild/restart or mobile/ARM artifact was required for these UI follow-ups.

The final actual production-browser session passed10focused checks: real390px light workspace; complete Plan footer/page scrolling without horizontal overflow; native vertical touch over the graph moves page scroll1288→1430; ordinary wheel scroll works; dialog inside interaction stays open; native backdrop tap dismisses; Escape and visible Close dismiss; portrait390x844 and landscape844x390 Activity bottoms reachable with zero axe violations. No page errors. Existing browser/Playwright/CDP were reused, with no automation-stack installation. UI TypeScript check passed. Receipt: /root/.cache/developer-unified-acceptance/mobile-ui-live.json. Actual transient connection failures and explicit reconnect behavior were observed during diagnosis; these tests are not a universal availability claim.

The official Inspector diagnostic grant was renewed using standard refresh_token flow after expiry, with no new owner authorization/credential-permission change. Post-Edge strict live discovery passed with zero warnings, all6public exact ANN values; installed immutable lease99tools retain exact ANN values. The full25operation public Inspector pass remains valid for unchanged MCP behavior. Both U9 and the previously deployed native Stitch task were reconciled as complete through Shrimp, preserving all98task IDs and unrelated tasks. Credential/encrypted-source/Learning bytes, server names/defaults and Goose membership match the prepromotion preservation receipt. Product Design admin policy and rust-analyzer's cross-crate module diagnostic remain the explicit external/tooling OPEN items; no Conformance installation is available. No new learning record was added for lessons already encoded in tests, source or authority.

## Vitreum readiness repair decision (2026-10-04)

```engineering-evidence
{
  "decision": "Vitreum readiness repair: approved baseline and immutable sibling resolution",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "Automatically expose approved installed methodology, preserve every Project and credential, truthful provider readiness, immutable on-demand bodies.",
      "evidence": "DEVELOPER_VITREUM_READINESS_BLOCKERS.md sections3-11 and current owner invariants."
    }
  ],
  "provider_reconnaissance": "Existing runtime.json default_skills already owns new Project membership. Official Stitch bodies declare sibling SKILL.md references; existing imported source_url/version metadata identifies their release. Official GitNexus status includes invoked artifact identity, which differs between global and packaged CLI despite matching1.6.12 version. Chrome DevToolsActivePort owns dynamic CDP endpoint. Penpot official help requires authenticated focused design file and active plugin; observed owner profile is logged out.",
  "alternatives": [
    {
      "approach": "Enable every installed package or inject every Skill body",
      "tradeoff": "Includes unapproved workflows and context cost; misses dependency truth and opt-outs.",
      "evidence": "Handoff explicitly excludes optional Remotion/build-loop/stack-specific Skills and mandates progressive disclosure."
    },
    {
      "approach": "Repackage all imports as a mutable sibling tree or rewrite upstream bodies",
      "tradeoff": "Adds migration and risks upstream immutability; deterministic native load_skill resolver reuses immutable lease paths and provenance.",
      "evidence": "Only selected Stitch code-to-design currently declares sibling SKILL.md paths; existing snapshot/read boundary already owns resource resolution."
    },
    {
      "approach": "Reindex healthy graph or start permanent browser/Penpot supervisor",
      "tradeoff": "Hides provider identity defect or adds unsupported lifecycle state.",
      "evidence": "Different official GitNexus artifact identities are observed; existing browser launcher and official on-demand Penpot service suffice."
    }
  ],
  "quality_attributes": [
    "correctness",
    "maintainability",
    "interoperability",
    "operability",
    "complexity",
    "security"
  ],
  "selection": "Explicit batch baseline over existing defaults and additive Project memberships, persistent per-project opt-outs, exact upstream sibling resolution and closure validation at lease build, read-only preflight projection, retain chosen official GitNexus artifact during update, Vault metadata reference to existing Git owner file.",
  "constraints": [
    {
      "subject": "Dependency readiness",
      "value": "required upstream sibling must be enabled from matching official source and version",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "necessity": "A parent cannot truthfully be ready with inaccessible or foreign-release dependencies.",
      "evidence": "Handoff section4; immutable resolver and focused closure tests."
    }
  ],
  "disconfirming_evidence": "Existing defaults obviate another capability registry. Baseline is explicit approval, not import/load side effect; unrelated memberships and disabled dependencies are preserved. Configured services are not claimed live from tools/list. Penpot login page prevents operational canvas proof; no readiness assertion beyond observed endpoint behavior.",
  "verification": {
    "source": "Initial coherent Runner subsystem62/62 passed. Final focused Skill3/3 passed including no optional Skill directory and real new-Project catalog inheritance; installed official Stitch4 sibling references independently resolve by source/version. Source/Rust check and corrected clippy pass. Final workspace acceptance and graph refresh in progress; build/package/deployment/live updated-Runner acceptance deferred by owner instruction."
  },
  "claim": "source"
}
```

Owner release boundary (2026-10-04): complete source repair and verification, then stop before product build/package/release/deployment. Additional owner tasks will precede the final release. Release metadata is prepared for21.2.1; installed Runner remains21.2.0. Fresh updated-Runner Vitreum lease and exact-artifact/live acceptance are intentionally deferred. The Vitreum repository has not been opened or modified during this repair.

Pre-release observed preservation: all four original Projects, their canonical paths/instructions/server memberships and unrelated Skill entries remain intact; all105 original Shrimp records remain byte-equivalent as parsed records, with four appended readiness tasks only. GitHub original credential digest and0600 arsha ownership remain unchanged; ordinary private Git ls-remote succeeded. Metadata now references the existing file without copying it. Global official GitNexus1.6.12 is selected in runtime to match the index producer; no healthy reindex was performed. Four official Stitch sibling references resolve uniquely to enabled packages of the same upstream source/version. Initial62Runner tests and final focused3Skill checks passed; final workspace gate follows corrected clippy. Penpot logged-out owner profile remains the genuine external canvas-proof blocker.

Compounding decision: duplicate-search completed against visible global/current-project Learning. The verified package/provenance, baseline and CLI-identity lessons are already encoded in this repair source/tests/authority; no redundant learning noise was added. Final installed baseline and protocol/browser/Vitreum acceptance remain deferred with the build/release, not implicitly passed from source tests.

## Activity narrative evolution decision (2026-10-04)

```engineering-evidence
{
  "decision": "Activity per-invoke narrative and truthful live workspace",
  "requirements": [
    {
      "kind": "EXPLICIT_PRODUCT_REQUIREMENT",
      "statement": "Preserve exact Activity evidence while adding per-call meaningful reports, newest-first/live/focused UX and authoritative plan progress. Final x86 release authorized after verification.",
      "evidence": "Current owner Activity request and subsequent explicit per-invoke schema/release steering."
    }
  ],
  "provider_reconnaissance": "Current MCP tools inputSchema contract and official OpenAI function-calling guidance support structured fields/descriptions, not semantic certification. Existing native invoke owns the only instrumentation point. Shrimp file observer, lease ownership and host JobEvents provide factual signals; no host can guarantee future model activity from an idle lease.",
  "alternatives": [
    {
      "approach": "Deterministic labels alone",
      "tradeoff": "Fast/private but cannot reconstruct why results matter because raw results are deliberately excluded.",
      "evidence": "Existing allowlisted Activity journal and owner reporting examples."
    },
    {
      "approach": "Separate checkpoint tool or background model synthesis",
      "tradeoff": "Adds round trips or model cost/failure state and duplicates reporting ceremony.",
      "evidence": "Owner chose simpler fields on every invoke; no paid narration dependency is authorized."
    }
  ],
  "quality_attributes": [
    "correctness",
    "maintainability",
    "interoperability",
    "operability",
    "complexity",
    "security"
  ],
  "selection": "Required compact agent-authored update attached to existing span; deterministic exact call outcome underneath; compact historical Shrimp snapshot, existing observer/job signals, newest-first focused Solid workspace.",
  "constraints": [
    {
      "subject": "Narrative safe projection",
      "value": "Reject known sensitive transport/credential/code forms before persistence; omit report and flag degraded observation without blocking tool execution.",
      "provenance": "SECURITY_OR_CORRECTNESS_INVARIANT",
      "necessity": "Activity must preserve private owner-only redaction and never automatically copy raw arguments/results.",
      "evidence": "Current owner security invariant, private journal boundary and focused synthetic credential tests."
    }
  ],
  "disconfirming_evidence": "A schema cannot establish that prose is true or identify every arbitrary secret. Reports are explicitly agent-authored owner-safe publication, not private reasoning or captured outputs, and semantic truth remains reviewable against referenced exact calls. Historical idle sessions do not prove model thinking/completion. Stale current-plan counts are labeled last-observed.",
  "verification": {
    "source": "Activity/progress focused7 tests passed, TypeScript passed; desktop/narrow rendered10 checks and axe zero violations. Review found label-in-name, credential-form false positives/gaps and stale-plan labeling; owning fixes implemented, affected verification follows. Final broad/live acceptance pending."
  },
  "claim": "source"
}
```

Latest owner direction supersedes the earlier release hold: after Activity and readiness acceptance, create/promote one exact verified x86 release. Previously accepted source/verification receipts are retained. No ARM/mobile or Vitreum product changes are authorized.


### Activity 21.3.0 frozen-source acceptance (2026-10-04)

The final authoritative xtask check passed: 66 Runner, 22 setup and 8 xtask tests; UI/Edge TypeScript, formatting, Clippy, source/contract/release/product gates passed. Activity replay test retains the original failed tool span and replays an explicit completed_open ending from the same private journal. Native LSP diagnostics for activity.rs and plan.rs are empty. One coherent rendered acceptance session passed 11 checks: contextual finding/significance/changed understanding/hypothesis/next action, historical progress distinction, safe evidence drawer, focused workspace and keyboard restoration, reverse chronological scroll anchoring, explicit newer-update navigation, truthful execution/terminal/disconnect states, stale-plan freshness, desktop and narrow axe zero violations, responsive reflow/backdrop dismissal, and no page/console errors. This is fixture/render evidence; real deployed workflow acceptance follows promotion.

A warm-read benchmark over the current representative 112-task size measured 100 paired local reads: existing task-status median 868 microseconds versus compact authoritative progress median 1029 microseconds. These measurements are environment observations, not production limits or latency guarantees. No paid narration model, extra tool round trip, second journal/task authority, timer-driven checkpoint, polling loop or retention policy was introduced. Report syntax is mechanically enforced; narrative truth remains agent responsibility and reports are explicitly labeled. Credential-looking prose is omitted before persistence without blocking execution; arbitrary prose cannot be certified secret-free by string recognition.

Current official OpenAI Plugins tools guidance requires behavior-accurate annotations; the owner-required ANN business rule is preserved deliberately and is not represented as semantic compliance with that guidance. MCP 2026-07-28 tool input schemas support JSON Schema 2020-12; authored progress is now decoupled from invoke and exposed only through the one-field `report_progress` leased capability in the canonical generated Rust/Edge/UI contract. Product Design workspace-admin denial and Penpot authenticated-canvas/plugin proof remain existing external OPEN boundaries. Latest owner instruction requires release 20.5 and verified runtime plus Worker deployment after source acceptance; ARM/mobile remains untouched.

Final GitNexus source refresh succeeded in70.4seconds:4713nodes,10447edges,112clusters and413reportedflows. Change impact reports248changed symbols,99affected across34files including preserved readiness work. Complete import-cycle enumeration remains exactly the previously reviewed benign core.rs/lease.rs cycle; no new cycle. Provider callable-value-flow and process-budget warnings mean absence of a graph edge/flow is not proof of absence. Original105Shrimp records remain unchanged with112total after seven authorized appends; all four owner Projects retain paths/instructions and their original memberships.

Post-freeze review found a real multi-job observation defect: existing host_job supports multiple independent jobs, but Activity initially subscribed only to the first running job. The unfinished package invocation was stopped before an installable artifact was produced. Activity now registers existing JobEvents for every currently running job and wakes on any event using native Future polling (waker-driven, not interval polling); observer registration failures surface truthfully. A regression publishes cancellation only to the second job while the first remains running. All9affected Activity/progress tests and affected Clippy passed; the final authoritative gate is rerun because this new backend fix can invalidate its prior result. No completed artifact was promoted or rebuilt between verification and promotion.


### Activity and capability repair — deployed acceptance 21.3.0

Final source b27ab864be1d9aec4d51f7c074b1ffd55958d4be passed authoritative gate67Runner+22setup+8xtask tests, TypeScript, formatting and Clippy. The exact x86 artifact SHA25636bd77d46fd804af7fab8f5b7eb245b41f4f862f1f53fa6bb22377d6f17fe851 was verified and promoted without rebuilding; installed Runner bytes match its payload, install metadata and live public initialization report21.3.0 and protocol2026-07-28. Worker/UI was updated by the same official lifecycle. Initial promotion stopped before Worker deployment because a stale instance protocol.conf forced HTTP/2 on a network where official cloudflared prechecks proved QUIC succeeds and HTTP/2 fails. Preserving its private original and removing only the forced protocol restored provider-native auto/QUIC. Repeating official promotion with the SAME verified artifact succeeded. No token value/permission changed, no new recovery framework or timeout was added.

Official Inspector2.7.0 live acceptance passed30authenticated public operations, zero warnings for successful operations: initialization, strict6public and99leased tool catalogs/schema and exact owner ANN values, representative reads and safe private-fixture write/edit, invalid inputs/unknown tool/engineering alternatives/report contracts, actual Stitch call, managed execution/stop/wait, and repeat discovery. HTTP probes passed invalid auth401, malformedJSON400, unsupported revision400, and correct protected-resource metadata. Standard refresh of the Inspector's existing own OAuth grant succeeded; no new owner credentials were created. Official Conformance is not installed, so no Conformance pass is claimed. Existing owner-required annotations deliberately differ from behavior-accurate OpenAI guidance; descriptions retain actual side effects.

Production Playwright passed15checks: repository context/navigation/deep links,112task graph, refresh/back-forward, real Activity/reconnect/details, desktop/narrow axe0, clean repository switching, global settings, unsupported repository and no application console/page/network errors. One initial fresh-tab console404 was traced to the pre-existing missing /favicon.ico; clean affected rerun passed without changing product source or repackaging for that cosmetic browser request. Real managed workflow passed6lifecycle checks: two simultaneous jobs, second completion waking Activity while first remained running, cancellation returning to a live idle lease, real Inspector finding plus authoritative snapshots, completed_open persistence retaining all tool spans, and subsequent fresh lease. A later real grounded finding correlates to Shrimp task112 and explains findings/significance/changed understanding/open questions/next action. Fixture acceptance additionally covers waiting/blocked/interrupted/disconnected/unknown states without inventing model thinking or silence deadlines. Runner loss/supersession cannot be distinguished reliably by present observation signals; transport failure is labeled completion unknown.

Fresh read-only Vitreum acceptance loaded all34approved Skills and four exact declared upstream Stitch sibling resources from immutable packages. Existing four Projects reconciled additively to34approved defaults, Developer retains its project-local rust-engineering Skill. All original Project paths/instructions/server memberships and unrelated entries remain. GitNexus native ready agrees with official CLI up-to-date in both repositories; Browser preflight is ready and actual list_pages works. Original Cloudflare/Tunnel/Git credential and existing Learning bytes remain unchanged; authenticated private Git succeeded. Vitreum dirty state is unchanged; no product/source/docs were edited. New-project baseline inheritance is proven by the isolated runtime fixture test, avoiding an unnecessary permanent test Project under the no-delete invariant. Original105Shrimp records remain unchanged, all112IDs preserved, and all seven appended readiness/Activity tasks are completed.

Final GitNexus source graph has4714nodes,10466edges,110clusters and413reportedflows. Complete import-cycle enumeration remains only the reviewed benign core.rs/lease.rs cycle; provider flow/call-resolution warnings preclude whole-graph completeness claims. Native activity.rs/plan.rs LSP diagnostics are empty. The existing xtask cross-crate path diagnostic from rust-analyzer remains a tooling limitation despite compiler/tests passing; no shared crate was added merely to silence it. Product Design workspace-admin NOT_AVAILABLE/DISABLED_BY_ADMIN and Penpot authenticated-canvas/plugin operational proof remain external OPEN; no Penpot permanent infrastructure or Figma was introduced. Compounding decision: these lessons are encoded in source/tests/contracts/evidence, so no duplicate low-value Learning record was added. No ARM/mobile work occurred.


### SETUP1-P1B installed bootstrap/readiness correction (2026-10-27)

RLS-03/08/17/19: corrected the existing shared UI in place. Incomplete onboarding and local-service recovery precede Home; the normal shell is absent until completed onboarding and the selected Runner's configured, online public Edge/Tunnel/auth/MCP path are ready. Local controls never imply final model readiness. Legacy local completion returns to Review. Saved steps and restart-required WSL gating remain intact. No new connectivity plane or backend readiness authority was introduced.

Configuration: canonical WSL dirty work preserved; cumulative isolated packaging snapshot commit `bdf5604514abccbaa6a7a6602a3a4dcb4f16d58f`, tree `4d59535339afc1dc6fcd5a2f5d44870766815452`. One coherent signed x64 Preview revision 7 build, installer SHA256 `f07141606a3ea93e211b0c44a4b11f3015bd50767b2702daa9ce98a3e71a1fbf`; installed `Developer.Preview` 20.5.3.7 at `D:/DeveloperBuild/setup1-acceptance/Developer`; installer/Desktop Authenticode Valid. Receipt: `/mnt/d/DeveloperBuild/setup1-p1/p1b-r7-installed-configuration.json`. A pre-compilation dirty-source preflight rejection is retained separately; no iterative compiled rebuild occurred.

Focused verification: UI TypeScript passed; setup-first-run/setup-contract tests 11/11 passed (`/tmp/p1b-{tsc,tests}.log`). Rendered component regression covers missing/wrong/failed health, required layers, positive public-ready completion and WSL restart-required blocking. This positive fixture proves state behavior, not live public connectivity. Pre-edit GitNexus impact included HIGH shared Cloudflare risk; scoped complete change analysis reported CRITICAL (8 files, 184 symbols, 88 processes), not a clean/zero-impact claim. Raw graph logs: `/tmp/p1b-impact-*.log`, `/tmp/p1b-snapshot-graph.log`.

Installed black-box sequence on actual WebView 151.0.4129.107 passed: unconfigured public path kept Finish disabled and normal navigation absent; UI Back saved incomplete Cloudflare; normal close/reopen resumed that exact step; stopping only the Preview-owned Agent showed setup recovery while Desktop `/r/_runners` remained 200; restoring the bundled Agent and clicking Retry resumed the saved step; advancing to Review still refused final Ready without public connectivity. All state mutations used UI controls. JSON/read-only discovery observations and screenshots: `/mnt/d/DeveloperBuild/setup1-p1/p1b-r7-{before-close,after-reopen,agent-unavailable,installed-acceptance}.json` and corresponding PNGs, plus `p1b-r7-{public-blocked,service-recovered,recovered-public-blocked}.png`. Observed page errors during recovery: none. Temporary Preview-only CDP policy removed; port 9223 closed; Preview relaunched normally with one Desktop-owned Agent.

P1 evidence remains unchanged (SHA256 `2f515f7050990714a09e9b2fba239f0678ace075552542acc5a8c419e3a86ddc`); r6 artifacts retained in `artifacts-r6`. Production services remained active on their pre-existing 09:41/09:43 PDT starts, listener 27600 preserved. No credential or infrastructure mutation, no ARM/mobile build. Actual successful isolated public connectivity and RLS live closure remain P6S/P7 obligations; P1B does not claim them.


### SETUP1-P1C sync-safe machine handoff implementation (2026-10-27)

RLS-04/11/18/17 implementation slice: added one read-only `manage_projects.repository_sync_status` projection, keyed by an explicit project or canonical GitHub origin. It reports branch/upstream, dirty/ahead/behind, conflicting work and lease ownership; malformed/unknown/unsafe state blocks. The shared workspace UI uses existing Runner registry and clone/fetch/ff-only pull/session primitives. It verifies source state, closes the source session at the existing safe boundary, confirms its lease was released, prepares/verifies the matching target, then opens a new target-prefixed session. No lease rebinding, sync database, new service, background queue, automatic commit/push/reset/rebase/merge/discard, or per-lease UI URL. Live/other-session targets, ambiguous or unregistered matching clones, and branch/upstream mismatches block with explicit action needed. Source-unavailable continuation requires previously observed canonical identity plus an explicit owner decision and remains labeled source-unverified, including unknown source closure. In-flight handoff prevents competing store requests.

Configuration-bound evidence: `/tmp/p1c-two-runner-exk095o7/configuration.json` binds the cumulative dirty source files, generated contract outputs and tested debug Runner SHA256 `ae8debae0a96dfafda76f59f73abf4eb256750dc2d1c6e5d636aaf053c69efcc`. Contract-derived Rust/Edge/UI types were synchronized. UI TypeScript passed; 17 focused setup/handoff tests passed; 11 affected Rust project tests passed (`/tmp/p1c-{tsc,ui-tests,project-tests}.log`). Classifier tests cover source/target dirty, ahead, diverged, missing upstream/canonical origin, detached/unverified branch, active-operation conflict, unavailable source and explicit continuation, without emitting forbidden Git actions. Read-only status uses Git's no-optional-locks mode for worktree inspection.

One two-Runner HTTP/MCP happy path and one dirty-target blocked path passed using separate config directories/repository roots, ports 57810/58242, and the existing owner-controlled GitHub repository `Celloshaa/newOne`. Source HEAD `f6bfdbe765e074e94bb5b226c9543d0bd1c37449`; target initially `28e9835fffc71633a33e2a5090f94ede4f9fe862`; target advanced only by ff-only pull to source/GitHub HEAD after source lease closure, then a distinct target-prefixed session opened. Dirty target returned Blocked; its HEAD and exact owner-change file remained unchanged. Raw ordered calls/results: `/tmp/p1c-two-runner-exk095o7/acceptance.json`, `/tmp/p1c-integration.log`. Initial legacy WSL credential-reference probe failed authentication and was left unchanged; integration reused the existing validated Preview GitHub credential only for read-only GitHub access. Original owner Vault index remained byte-identical; fixture credential copies/references were removed and both task-owned Runners stopped.

Rendered shared UI fixture proof `/tmp/p1c-browser.json` plus `/tmp/p1c-{source-unverified,dirty-source}-ui.png` shows explicit source-unverified decision, no automatic continuation, actionable dirty-source blocking and retained source session. No observed page errors. This is rendered fixture evidence, separate from local real-Runner integration, not installed/public Preview acceptance. Source routing remains one `/r` owner SPA (worker.ts) with `/r/<slug>` POST-only transport; no routing source changed. Pre-edit shared dispatcher CRITICAL/workspace HIGH warnings were reviewed; complete scoped graph result (7 selected cumulative files, 186 indexed symbols, 68 flows, CRITICAL, partial=false/truncated=false) retained in `/tmp/p1c-graph/changes.json`; new symbol/index limitations are not represented as a zero-impact all-clear.

No standalone signed P1C build/install/deployment occurred. Production `mcp-dev`, its infrastructure, P1 completion/evidence and P1B signed revision 7 remain preserved. Real isolated Preview public A → GitHub → B and source-unverified live repetition, plus installed/live RLS-18 closure, remain OPEN for P7 as assigned.

### SETUP1-P2 canonical owner credentials — implementation slice (2026-10-27)

RLS-06/13/17: the shared Desktop/Online UI now has one Owner credentials dialog, available from contextual launchers in setup, repositories, Settings and remote setup. GitHub, ordered Cloudflare API/Tunnel profiles, Workers AI primary/backup and future integration values are continuously unmasked, editable and copyable there. Long values wrap and expand when the viewport changes. Other surfaces contain status, metadata, saved-credential selection and launchers. Retired the competing Worker GitHub setter/machine endpoint, repository token setter and unused UI clients; new setup no longer provisions that obsolete bypass. No existing Access application, production resource or old installation was removed. The remaining Connection “optional” sentence is superseded with required public-connectivity wording.

The canonical owner endpoint delegates to the existing Runner Vault and Agent remote-profile transaction. Existing Windows DPAPI protection and Unix private-file protection remain. Workers AI JSON now stores account/order/activation metadata and Vault references instead of token literals. Explicit legacy import preflights identity/value/profile conflicts, preserves source files and profile order, is idempotent, and imports remote profiles inactive until isolated provisioning; it cannot activate the source installation's remote plane. Explicit owner replacement preserves migrated metadata/source files while the existing strict local-setting writer remains strict. Native Desktop credential operations use this same Runner endpoint; ordinary status reads metadata only. The contract and its generated mirrors describe the same authority.

Configuration-bound evidence: `D:/DeveloperBuild/setup1-p2/configuration.json`, SHA256 `793c14c8c3c9b618a53a08d3deeb8136ac3ec7ad314ebbc69dff5d32aa59c9fd`, binds 33 selected source paths (including retired files), artifacts and unchanged canonical HEAD `bc741587fb97c4ad8ab944203a71c0b126bd3f09`. Focused Rust credential tests 7/7, Vault 3/3, retrieval 11/11 and actual loopback owner-HTTP boundary 1/1 pass (overlapping cases are not added together). The migration fixture invokes actual import code for formatted legacy GitHub, Workers AI primary/backup, reverse-alphabetic Cloudflare profiles, retained source, idempotence and conflict rejection. Portable test-only profile encryption is an identity codec for synthetic bytes; it is not Windows DPAPI runtime evidence. UI/Edge TypeScript and affected Setup check pass. Native Windows Runner `cargo check` passes against a hash-bound current-source copy; native C# test compiles the actual credential client/control client and proves metadata/read/write route identity against an isolated synthetic local service. No signed Preview build/install was performed.

Rendered Chromium controlled-state proof (`p2-browser.json`, screenshots/scripts/logs in the same directory) passes for six token types shown in full by default, a long Tunnel value, focus-preserving edit, exact clipboard copy, canonical-only save, automatic catalog refresh, returning to the same setup step, Settings and Connection without duplicate forms, and no page errors. A focused 390px resize check caught and fixed clipped long-token height; the field now expands from 136px to 538px, covering its 540px scroll box within borders. This is rendered shared-UI fixture evidence, not installed WebView/public acceptance.

Negative boundary evidence: four Edge tests exercise signed owner assertions, rejection before forwarding for missing owner/cross-origin/unregistered Runner, no redirects, no upstream cookie/internal-header relay and no-store responses. Actual Runner HTTP rejects foreign-origin reads/writes, retired repository token writes and Workers AI token injection; invalid operations return generic errors without fixture values. Existing credential/Activity tests retain metadata-only/model-visible and persistence boundaries. Source inspection keeps credential bodies outside MCP dispatch/Activity, uses ordinary Git credential-helper input/output rather than token CLI arguments/env/URLs/remotes, and removes the former non-owner machine-token response. Only synthetic values were used in new tests/screenshots; production credential metadata was read only. This does not claim local loopback is independently authenticated: it retains the existing Desktop/local-owner trust boundary; remote owner access uses the existing Access/Tunnel authority.

Pre-edit HIGH/CRITICAL risks were reported. Complete scoped graph analysis covers 30 cumulative selected source files, 881 indexed symbols and 172 processes, CRITICAL risk, `partial=false`, `truncated=false`; generated contract mirrors are excluded from graph counting and checked by sync/typechecks. New/unindexed symbols remain UNKNOWN in the stale index and are covered by direct caller inspection and focused tests, not a false zero-impact claim. Scoped whitespace checks pass; unrelated pre-existing CRLF whitespace in `edge/src/mcp-static.ts` was retained. Production services are active (Runner PID340, Tunnel PID383, pre-existing 11:45/11:46 PDT starts); no production restart/deployment/configuration mutation occurred. Dirty cumulative work and P1/P1B artifacts/evidence remain preserved. Installed legacy migration/display and live release closure remain OPEN for P7 on the final signed isolated Preview.

### SETUP1-P3 required file authority and unified provider lifecycle (2026-10-27)

RLS-07/12/13/17 implementation slice: required Host file tools/Octofs now initialize and prove all four approved tools before Core issues a model runtime/lease. Missing, disabled, unhealthy or incomplete file providers fail with Components remediation. Runtime filtering enforces exactly `view`, `text_editor`, `batch_edit`, `extract_lines`, including when configuration omits filtering or contains extra Octofs tools. Native model `write`/`edit` descriptors, dispatch, implementations and Activity labels were removed after an actual pinned Octofs replacement proof. Developer shell/durable managed jobs remain normal command authority; PTY filtering allows only `terminal_operate`, `terminal_list`, `terminal_get_info`, `terminal_close`, including when the raw provider advertises shell/background controls. Host file tools and controlled Browser stay host-native across WSL target selection; terminal stays lease-target-bound. A remote-URL Browser definition is rejected visibly. Existing `manage_operation`/`read_continuity` and newer asynchronous job semantics are preserved, not reverted to stale test expectations.

Windows package catalog source marks baseline Browser/Chrome DevTools, GitNexus, LSP, Shrimp, required Octofs, PTY and their Node dependency Core. Core selection cannot be bypassed by old deselection records or removed through component actions. Setup cannot advance with missing/incompatible required components, and no longer calls that step optional/core-only. Required-incomplete status supersedes a misleading Components-current badge. Browser status is Runner-global, independent of project skill membership; its separate Runner toggle, store action and `set_browser` contract/dispatch are retired. Components/Capabilities own lifecycle. Missing release receipts preserve existing provider descriptors for visible failure/repair instead of silently dropping a family. A same-version older cached catalog cannot override the package's Core classifications; only a strictly newer verified catalog takes precedence. Contract/generated mirrors and model guidance agree. This source pass also documents P2's existing canonical credential endpoint and metadata-only Workers AI endpoint; credential runtime behavior is unchanged.

Configuration: `D:/DeveloperBuild/setup1-p3/configuration.json`, SHA256 `dbda32e7ef0c092e4324cb56f6440cf76c556e1d0e220f1b03c96a17e1db4373`, binds 20 selected source files, exact native Windows checked source, evidence and pinned Octofs bytes. Reused existing Octofs 0.20.0 Windows archive SHA256 `70534901b8564b8c87220ba8a13ca46fed377bfadd183d2a51a70763496b5a2c`, matching release.toml. A real isolated native provider exercised create, exact replacement, search, hash-addressed batch replacement and line extraction; independent final file/line-content oracles passed. Provider tools/list exposes six raw tools; the Runtime component test proves only the approved four reach the model. Initial fixture mistakes (numeric batch target instead of observed line ID; assuming extraction preserves a trailing newline) were corrected to provider-observed addressing and the required line-content oracle, not product workarounds.

Focused checks pass: Runtime 16/16 (actual Core file-readiness positive/negative, forbidden calls, optional-provider isolation, binding, cancellation and native catalog), Components 7/7 (signatures, selection, cache precedence, side-by-side activation), durable-job fixture 5/5, skill baseline 1/1 and Browser global status 1/1. Unrelated native/skill component fixtures construct component runtimes explicitly; actual model readiness is tested through Core in the new acceptance case. The skill fixture was updated to satisfy the already-required Git-root registration contract. UI/Edge TypeScript, native Windows Runner check, scoped whitespace and contract generation pass. Native PowerShell AST/package-source checks prove required component classes, exact baseline provider-family mappings and PTY label without packaging or signing. Existing package/install and live provider acceptance are not inferred from these checks.

Rendered shared App proof (`p3-browser.json`, script/log/screenshot in the same directory) shows all seven required component rows, no deselection checkboxes, disabled Continue while missing, enabled Continue after a controlled install response, no separate Browser toggle in setup/Runner settings, and no page errors. Screenshot was visually reviewed. This is controlled rendered/component evidence, not installed WebView or live public proof. Scoped complete graph: 17 cumulative selected non-generated source files, 652 indexed symbols, 198 processes, CRITICAL risk, `partial=false`, `truncated=false`; pre-edit HIGH/CRITICAL risks reported, new/stale graph coverage bounded by direct inspection and tests. Production Runner/Tunnel remain active with the same pre-existing PID340/PID383 starts. No production/infrastructure mutation, signed Preview build/install, mobile/ARM action or repeated P1 acceptance. Installed default-provider inventory and one safe call per family remain OPEN for P7 on the exact final signed Preview.

### SETUP1-P4 workspace-first shared UI and responsive density (2026-10-27)

The existing cumulative shell now lists workspaces directly, with human-titled active work nested beneath its workspace. Selection remains inspection-only; Add opens/focuses the existing workspace form. Workspace context precedes the current view in the header; machine identity is subordinate and no longer has an unconditional green status dot. Narrow navigation contains focus, supports Escape/restore, and makes the background inert. Settings uses searchable native disclosures for setup details, retaining the single canonical owner credential dialog with full editable values. Shared headings, spacing and Plan density are reduced; theme tokens replace Plan's fixed light selection backgrounds. Setup actions use normal flow to avoid covering content. P1C's immutable-lease handoff implementation and controls remain unchanged.

Rendered pairwise fixtures cover setup/recovery, zero/multiple workspaces, active work, Overview/Plan/Activity/Runs, credentials, healthy connection, degraded tunnel/proxy failure, and Usage across 1280×800, 1024×650, 800×600 and 390×844, with representative light/dark states. Screenshots/DOM and interactions demonstrate selection without start_session, current work navigation, settings filtering/disclosure, drawer keyboard loop/Escape, dense desktop traversal, narrow Add focus, full unmasked long tokens without textarea clipping, and no horizontal page overflow/clipped header actions. Degraded public connectivity correctly routes to recovery and exposes the proxy error. No runtime page errors. TypeScript and 17 focused active-work/setup/handoff regressions pass. GitNexus pre-edit shell/Settings impacts LOW; PlanPanel HIGH was warned before its presentation-only change. Complete selected-source change analysis: 7 files, 69 indexed symbols, 47 affected processes, cumulative CRITICAL; no partial/truncation flags. New/unindexed JSX/CSS behavior is bounded by direct source review and rendered checks, not inferred from graph zeros.

Configuration-bound raw evidence: `D:/DeveloperBuild/setup1-p4/configuration.json`, SHA256 `be0f3a4c97c88e5cbfc37e7c087d7574b7796167f77369b5337d8e71e3e22b07`; source hashes, scripts, screenshots, DOM, interaction JSON, test and impact logs included. This proves the shared-UI implementation using synthetic owner API fixtures, not installed/WebView/authenticated Online parity or public readiness. Those remain OPEN for P7/P6S on the final coherent artifact. No signed build/install, production restart, infrastructure change or canonical commit. Production Runner PID340 and Tunnel PID383 remain active with their original 11:45:54/11:46:01 PDT start times.

### SETUP1-P5 persistent operational health and proxy diagnosis (2026-10-27)

One shared footer now exposes Ready/Connecting/Degraded/Offline/Needs setup-attention across workspace views and recovery. Its modal drills into local Agent/host control, Runner protocol/process evidence, network, Tunnel, Edge, authentication, public MCP, runtime targets and existing Desktop credential presence. Ready requires the public path plus runtime readiness; local-only control is recovery, never overall Ready. Unknown local host/process evidence remains unknown. The former panel-owned 30-second/visibility/focus observer moved to the shell; no additional retry scheduler or cadence was introduced. Network-test failures appear immediately in persistent status. Modal Escape/focus restoration and drawer background inertness are rendered-tested.

The existing application HTTP probe and remote MCP error path now share typed, secret-free transport diagnostics (layer, failure kind, configured proxy mode, bounded fixed message). HTTP 407 is explicit proxy authentication evidence; a connection failure does not assert an unproven proxy root cause. rmcp typed initialize/transport wrappers are traversed without changing rmcp. The model tool-error formatter projects this classification instead of raw causes, URLs or credentials; ordinary provider/protocol errors retain their existing classification. A failed local Agent health request returns recovery evidence with unverified remote layers, not false remote success.

Focused evidence: 8 network tests including an actual controlled local HTTP 407 through the MCP client/wrappers and model formatter; 1 local-health projection test; 1 existing MCP result regression; 4 Edge normalized-health tests; 3 UI health/observer tests; 6 setup readiness regressions; UI/Edge TypeScript and Windows-native Runner cargo check pass. Rendered Chromium uses the actual shared App with synthetic owner APIs: persistent Overview/Plan/recovery, immediate proxy failure, layer drill-down, narrow dark layout, dialog Escape/focus restore, inert drawer background, no horizontal overflow or runtime page errors. Source change analysis covers 11 selected files, 266 indexed symbols, 34 processes, cumulative CRITICAL with no partial/truncation flags. HIGH HTTP-probe/health-panel and CRITICAL common error formatter risks were warned and bounded by focused checks; unindexed readiness code used direct caller/source validation, not a graph-zero inference.

Raw configuration-bound evidence: `D:/DeveloperBuild/setup1-p5/configuration.json`, SHA256 `d72723c971213331f7fb716a0e2298b03275b2249c0ce4d4a32ad8884737bc22`. Contains source/dependency hashes, screenshots/DOM, interaction JSON, HTTP/component test logs, Windows compile log and graph evidence. Shared implementation-slice closure only; final installed cross-boundary classification/Online/WebView parity remains OPEN for P7. No standalone signed build/install, production/infrastructure mutation or canonical commit.

### SETUP1-P6 first-class Usage & limits (2026-10-27)

Usage is directly reachable from the product navigation, Home actions and searchable Settings. One dedicated shared page reuses UsagePanel and the existing `/r/<runner>/usage` authority; Help links there rather than mounting another telemetry reader. Compact summaries distinguish credential/role counts, Developer-observed AI requests/prompt tokens/Neurons, and provider quota windows. Missing AI metering renders Unavailable instead of fabricated zero. Account-wide unsupported totals remain explicitly unavailable; failed refreshes identify retained last-successful data. Provider details use disclosures. Credential status links to the single P2 owner credential dialog, with no second token form.

Source/API/render evidence: existing backend usage tests 3/3 (credential/account deduplication, non-secret hint, unsupported account total), focused usage API tests 2/2 (existing same-origin GET authority, unavailable values retained and errors rejected), active-work/shared-UI regressions 5/5 and TypeScript pass. Actual App with synthetic owner API fixtures renders available counts/quotas and unavailable values at 1280×800/light and 390×844/dark, direct Home/Settings navigation, provider details, and canonical full-token credential launch. No page errors or horizontal overflow. Rendered review found the wide sidebar covered P5's footer label; the shell now positions the wide footer beside the sidebar and keeps narrow/recovery full width. A browser hit-test proves the status label is visible. P5 backend/test evidence remains valid; the current P6 manifest supersedes earlier shell/CSS hashes for this correction. Complete selected-source GitNexus review: 6 files, 70 indexed symbols, 45 processes, cumulative CRITICAL; UsagePanel HIGH warned before editing. No second telemetry store or provider-wide live sweep.

Configuration-bound raw evidence: `D:/DeveloperBuild/setup1-p6/configuration.json`, SHA256 `445a3a327d7f145b81a83d6d2fbb3307cd224c2a658abd97408f38b0f2039c00`; source/dependency hashes, screenshots/DOM, interaction JSON, focused test logs and impact evidence. Shared implementation closure only. Final installed/live provider-value observation remains OPEN for P7. No standalone signed build/install or production/infrastructure mutation.

### SETUP1-P6S preparation — OPEN, delivery destination decision pending (2026-10-27)

P6S is in progress, not verified. Managed Windows/Linux cloudflared pins now select 2026.10.3 / commit `de6376c5af4a67cbc65258682e5a01781827643d` with Go 1.27.3. CONTRACT constants and generated hash mirrors are synchronized (`3d01baa0c60a23db161e833605ee23512ad1398a152c29eafbd7af381492fb27`); pin/mirror checks and UI/Edge TypeScript pass. No mobile/ARM work; historical Termux metadata remains outside this Windows v7 artifact. Authoritative provenance: [Cloudflare release](https://github.com/cloudflare/cloudflared/releases/tag/2026.10.3), [upstream Go requirement](https://raw.githubusercontent.com/cloudflare/cloudflared/2026.10.3/go.mod), [Cloudflare security context](https://developers.cloudflare.com/changelog/post/2026-10-22-emudhra-certificates/), and [Go security release](https://go.dev/doc/devel/release#go1.27.3). The existing proxy/liveness patch applies cleanly to that verified tag.

Official Go toolchain binary endpoints returned 403/404. Following [Go's source build procedure](https://go.dev/doc/install/source), Go 1.27.3 was built from release commit `2aae1000ea1d4b28923b96db28acf4e3b99d6aff`, verified against both canonical Go and GitHub refs, using the existing compatible 1.26.8 bootstrap. cloudflared 2026.10.3 no longer ships a vendor tree, so its managed build now uses `-mod=readonly` and the upstream go.mod/go.sum; no fallback or dependency rewrite. One blocked module download was acquired directly from its pinned upstream via Go's checksum verification. All six existing Developer edge proxy/H2-liveness tests pass on the new tag/toolchain; the xtask helper compiles. GitNexus package_for HIGH was warned before the build-flag edit; complete selected-source analysis covers three files/two indexed functions. Pin/CONTRACT file graph impact remains UNKNOWN, resolved only by direct consumer/generator checks. Generated type bodies are unchanged beyond contract digests.

The single updated Windows x64 cloudflared component is cached for the future coherent signed Preview: `C:/Users/arsha/AppData/Local/DeveloperBuild/cloudflared/cf-de6376c5af4a-go1.27.3-windows-amd64-461b272d6edc/cloudflared.exe`; SHA256 `2ba9c75e6bb807881dabfe6757fd01d5415220d4f56da0f56877a33ef67e82de`. Native Windows --version reports `2026.10.3+developer.proxy1`; build metadata proves Go 1.27.3 / windows / amd64. This is a prerequisite component, not a signed Preview build/install or live Tunnel proof.

Read-only provider preflight verifies permissions for isolated `https://v7-preview.7x0.ir`, Runner origin `https://runner-v7-preview.7x0.ir`, Worker `repository-runtime-edge-v7-preview-8db45476`, Tunnel `repository-runtime-v7-preview-desktop`, retaining the existing isolated local Preview identity `desktop` / 127.0.0.1:29133. New Worker names also isolate the existing helper's OAuth KV and service-token names. No provisioning has run. Current production remains mcp-dev / Worker `repository-runtime-edge-dev-8db45476` / Tunnel `2a45d8a2-b125-4423-8a0e-1588e891e69f`, with unchanged local identity/binary hashes and original PID340/PID383 start times.

Canonical cutover preparation is read-only: `mcp.7x0.ir` is an existing proxied AAAA `100::` record (`88611f94966c839daebf33393b269b03`), custom-domain binding `a9fdf35fdcb3406d7a2b713ff9b8a47aecf50bd7` to Worker `repository-runtime-edge-8db45476`, with existing Access applications `70b2ff46-2b79-4ef8-9173-b7ccff28353b` and `70fb3459-5152-4111-b282-d973b589e8f5`. T6 must preserve these prior bindings/policies for rollback, configure the accepted target's canonical origin/issuer coherently, then change only approved routing after final acceptance and explicit owner approval; no old resources/data are removed. No cutover or production mutation occurred.

Blocking owner configuration: `Build-WindowsRelease.ps1` requires ComponentBaseUri; the previous test-only artifact used `components.invalid`. The owner has been asked to choose an existing HTTPS component host or isolated Preview Cloudflare hosting. Do not freeze/sign an artifact with a known placeholder address. Single signed Preview, isolated live public path, and P7 exact-byte acceptance remain OPEN. Durable preparation evidence: `D:/DeveloperBuild/setup1-p6s/configuration.json`, SHA256 `aa1159a9d90d30adc89a53a6b868eb627349db0a40107d6ec6ecc5f22c30fad1`.


### SETUP1-P6S owner correction — local offline components (2026-10-28)

The owner explicitly rejects a hosted component catalog/HTTP component download or automatic updater. This supersedes the earlier component-hosting question: it is not an unresolved owner decision. Existing runtime architecture remains Model -> public Edge/Worker -> Tunnel -> local Runner/workspace/tools. Components stay local; additional plugins/MCPs are installed by the owner or explicitly requested through the model.

Windows packaging now emits signed local-file component manifests and independent offline bundles, retaining a small core, compatible system-install reuse, exact SHA-256 verification, receipts, explicit component activation and immutable existing lease paths. Owners place archives in the instance `components/bundles` folder; neither catalog refresh nor installation makes HTTP requests. Bundle-content SHA is included in component version build metadata so an older same-release component cannot hide the cloudflared security update or overwrite a captured lease version. Existing owner credentials/state and production are untouched.

Focused validation: seven Runner component tests pass, including missing/tampered offline bundles, exact cache reuse and old activation byte preservation; four component API/package regression checks pass; UI TypeScript passes. Rendered actual shared App/Settings evidence with synthetic owner APIs: `/tmp/p6s-offline-components.png`, `/tmp/p6s-offline-browser.json`; local inventory refresh issues GET only and no update controls are shown. HIGH GitNexus impact covers component inventory/install/setup callers; PowerShell graph UNKNOWN confirmed through the existing direct build-script invocation. Full signed Preview build/install and isolated public-path proof remain OPEN; P6S is not complete.


### SETUP1-P6S installed r8 failure and recovery correction — OPEN (2026-10-28)

Signed Preview20.5.3.8 installer SHA256 `d4f43c71b75d1702716e19dae6207470006c6dd70c321bbcf04fdcd2574ecbb5` installed successfully with valid signatures. All350 pre-existing Preview state files remained byte-identical after install. All9 offline bundle SHA values and exact new cloudflared bytes verified. C: had only360MB free; Preview-only component storage was copied/hash-checked to D:/DeveloperBuild/setup1-p6s/component-state, the original directory retained as components.pre-p6s-storage, and the canonical C: component path preserved through an NTFS junction. Credentials and production were not moved.

Actual installed UI Install selected returned HTTP503 after Desktop LocalOwnerTransport's hard-coded30-second HttpClient timeout while local component extraction continued and receipts appeared. This is a real installed failure, not an acceptance pass. Evidence: D:/DeveloperBuild/setup1-p6s/install-offline-components.log and r8-installed-timeout.png; r8 signed core/catalog/receipt preserved under artifact-r8. Corrected Desktop transport to use the Agent-owned operation lifetime, removing that false deadline rather than adding another arbitrary cap. Class graph riskLOW/directMainWindowcaller; focused installed long-operation recovery and a coherent replacement signed artifact are required before P6S can close.


### SETUP1-P6S signed r9 / offline recovery PASS, live Tunnel OPEN (2026-10-28)

Owner correction implemented: no component HTTP host/catalog download/automatic updater. Signed independent local bundles and local owner-managed installation retain version/integrity checks, system reuse and immutable activation. Exact r9 source freeze `f9e787f2fcb744850ffa74af64d311c8bf4dcba1`, tree `1c153e60edafe827ed2474b9dabe7346732ab0a4`. Preview20.5.3.9 installer SHA256 `2a4af993c3413901e3aa0802a3eddf32281d110a2733701855403f1c96f81c86`, signatures Valid, package Ok. The real r8 Desktop30sec timeout defect required the single coherent r9 replacement; unchanged Runner compile/evidence reused. Actual installed explicit LSP plus Node-dependency local installation completed after52546ms with HTTP200, zero downloads, no page errors/alerts. Other compatible unchanged pinned components reused from r8; existing captured component paths retained. Nine r9 archive hashes verified; new cloudflared binary remains exact `2ba9c75e6bb807881dabfe6757fd01d5415220d4f56da0f56877a33ef67e82de`.

Isolated plane provisioned/applied: public https://v7-preview.7x0.ir, Runner https://runner-v7-preview.7x0.ir, Worker repository-runtime-edge-v7-preview-8db45476, Tunnel repository-runtime-v7-preview-desktop / f0cd6495-27b4-493e-9c71-764e615e03f2, isolated Windows identitydesktop:29133. Worker public metadata responds200; deployed Worker SHA64b66ea030a3fc9d62a9e6cfc6a1337fa7aea7764193b47f6232e1dc0843b04a matches r9 embedded bytes, so no duplicate deployment. Existing defaultSystem path did not register; Preview-only Manual http://127.0.0.1:10808 reuses the existing proxy endpoint and explicit Tunnel reconnect. Preview still has0 connections; controlled native connector diagnostics report TLS handshake with edge error:EOF. Feature-DNS timeout was also observed but is nonfatal fallback, not claimed as the established cause. No protocol/security downgrade, global DNS/proxy reconfiguration, unsupported hidden edge override or production change was made. Public authenticated MCP/owner Online SPA proof remains OPEN; local process availability is not Ready.

Production remains healthy4connections, PIDs340/383 and localidentity/binary hashes preserved; canonical mcp.7x0.ir and mcp.dev.7x0.ir Worker mappings unchanged. Existing Preview credential files byte-identical. The installer preserved all350 pre-existing state files; subsequent normal Agent/component initialization changed runtime.json, so post-start runtime-file byte identity is not claimed. Preview component storage is D:-backed through the preserved C: path junction with original cache retained; no credential relocation. Temporary Preview DevTools policy removed and normal signed Preview left available for recovery. Current configuration-bound ledger: D:/DeveloperBuild/setup1-p6s/configuration-r9.json. P6S remains in_progress/unverified, P7 unstarted; final cutover/removal still require explicit owner approval.

### SETUP1-P3A owner correction — restore signed online Marketplace acquisition (2026-10-28)

The current owner requirement supersedes the earlier offline-only component correction above. Offline bundles remain a verified recovery fallback, but are no longer the primary acquisition model. The existing COMP1 component authority is retained: one signed catalog, exact versions, SHA-256 verification, cache reuse, dependency resolution, side-by-side staging, health checks, receipts and immutable activation. No second marketplace database or MCP lifecycle is introduced.

Source implementation now restores a channel-declared HTTPS catalog URI and catalog-declared HTTPS release assets using the existing application HTTP/proxy authority. The default official Developer distribution origin is the versioned GitHub Release for `Celloshaa/remote-repository-runtime-developer`; component metadata separately records the official upstream origins used to assemble each workload. Remote HTTP MCP catalog entries can register their official HTTPS endpoint without downloading a local binary. Exact local bundles remain accepted as fallback through the same hash verification.

Provider configuration remains in `runtime.json`: release-managed endpoints/commands/bindings stay catalog-owned, while supported arguments/environment/Vault references/tool exposure are owner-configurable. Octofs/Terminal tool allowlists remain release-owned only where they protect the single file/command authority boundary. LSP is split into `lsp-core` plus installable Python/Rust language packs; native Rust uses a managed rust-analyzer materialized from the exact official Rust toolchain so a clean Windows machine does not rely on PATH. Consolidated native Windows marketplace acceptance remains P3B and is not claimed by this source phase.


## R7F canonical contract generation correction - 2026-11-17

```engineering-evidence
{
    "alternatives":  [
                         {
                             "approach":  "Accept old/new input schemas indefinitely or reactivate the stale candidate.",
                             "evidence":  "Owner explicitly rejects compatibility hacks and stale preR7 candidate reuse.",
                             "tradeoff":  "Conceals version drift and preserves independently evolving schemas."
                         },
                         {
                             "approach":  "Introduce a separate schema registry, metadata database, or custom MCP discovery implementation.",
                             "evidence":  "Existing generated SHA256, SDK extensions, machine endpoint, and PERF-R4 host already provide the required mechanisms.",
                             "tradeoff":  "Adds another authority or duplicates SDK protocol behavior without necessity."
                         }
                     ],
    "provider_reconnaissance":  "Inspected source-current Runner/native dispatch, generated catalogs, generation prepare/commit/rollback, signed activation and pinned SDK behavior. SDK HTTP entry replaces custom discovery handlers, so Edge publishes identity through capability extensions. Cloudflare version_metadata supplies immutable deployed Worker build identity; Runner /version supplies cached executable SHA256 and generation-host headers.",
    "selection":  "Retain canonical exact user_prompt ingress required by active TurnBundle plan; generate Edge and Runner from the same definitions. RuntimeOperations and openRepositoryResult are references only and generation rejects duplicate semantic schemas. Reuse one normalized CONTRACT.json digest implementation across codegen/packaging. Edge authenticates /version before forwarding and pins digest in an internal header; Runner rejects mismatches before body parsing. Candidate CLI checks live Edge identity, generation host checks prepare/commit/rollback, activation checks before authority update and commit. Hidden Runner control catalog resolves Edge restart delegation from the same canonical definition.",
    "quality_attributes":  [
                               "correctness",
                               "maintainability",
                               "interoperability",
                               "rollback safety",
                               "operability",
                               "low iteration cost"
                           ],
    "constraints":  [
                        {
                            "subject":  "Contract identity",
                            "necessity":  "One deterministic identity across existing release infrastructure without a second digest authority.",
                            "provenance":  "SECURITY_OR_CORRECTNESS_INVARIANT",
                            "evidence":  "Existing codegen and release payload digest pipeline; owner compatibility invariant",
                            "value":  "SHA256 of compact CONTRACT.json JSON with sorted keys; release and MCP revision must also match"
                        },
                        {
                            "subject":  "Runtime checks",
                            "necessity":  "Avoid unproven staleness windows; internal digest pin also protects cutover between readiness and dispatch.",
                            "provenance":  "EXPLICIT_PRODUCT_REQUIREMENT",
                            "evidence":  "Repository policy and owner low-cost/simple architecture requirements",
                            "value":  "No new cache TTL, timeout, retry budget, or fallback"
                        }
                    ],
    "requirements":  [
                         {
                             "evidence":  "Owner Developer D8 takeover instruction, 2026-11-17; Shrimp R7F e5bc9c7f-c59b-4629-86b6-7511f11a66b8 prerequisite of R7E.",
                             "statement":  "CONTRACT.json is the single build-time contract authority; Edge may project routing fields only; mismatches must fail before repository work or candidate cutover.",
                             "kind":  "EXPLICIT_PRODUCT_REQUIREMENT"
                         },
                         {
                             "evidence":  "Existing PERF-R4 generation host/activation transaction and reproduced catalog/user_prompt/hidden restart inconsistencies.",
                             "statement":  "Public dispatch must target a compatible immutable generation, and failed preparation/commit/rollback must preserve serving authority.",
                             "kind":  "SECURITY_OR_CORRECTNESS_INVARIANT"
                         },
                         {
                             "evidence":  "Official MCP 2026-07-28 discover/transports specifications; pinned TypeScript SDK 2.4.0 installModernOnlyHandlers and rmcp 3.10.0 ServerHandler; official Cloudflare version_metadata binding documentation.",
                             "statement":  "MCP discovery and transport remain SDK-owned; version identity uses supported namespaced discovery extensions and the existing authenticated machine endpoint.",
                             "kind":  "STANDARD_REQUIREMENT"
                         }
                     ],
    "decision":  "Collapse duplicate runtime schemas into references to the canonical Runner-consumed publicTools definitions and enforce contract generation compatibility before dispatch and transactional cutover.",
    "disconfirming_evidence":  "Source/focused evidence only at this phase. No claim that old deployed Edge or staged candidate matches current source. Fresh canonical build, actual deployment/activation and public/local MCP plus managed browser acceptance remain R7E/P7 obligations. Existing SDK protocol test had stale pre-prompt and public Tasks-extension expectations; corrected against active contract/plan.",
    "claim":  "source",
    "verification":  {
                         "source":  "Generator tests 4/4, Edge protocol/compatibility tests 12/12, Runner pre-deserialization mismatch test, Edge typecheck, and zero-build release-preparation checks passed. Focused Runner contract tests 6/6 passed; source boundary, architecture, model-comprehension and incremental static gates passed with managed Node 24.18.1; 8.4.0 regenerated source verified: Runner 337/337, Setup 32/32 and xtask 11/11 pass in target/release-8.4-workspace-final.log; Edge 12/12 passes. Canonical Windows packaging now supports an existing-instance core update: unchanged signed component catalog/media are reused only within their declared core compatibility range; no secondary-runtime acquisition or installer build is performed in that mode. Owner requires model-supplied user_prompt, preserved repositories/providers/components and post-acceptance activity cleanup. Installed/online acceptance remains pending."
                     }
}
```

R7E installed-upgrade proof (2026-11-17): the signed 8.4 candidate was refused before cutover because startup_registry applied the serving release check to shared state directories. State-directory resolution now preserves one explicit relocatable instance authority across prepared/draining generations, while executable and asset lookups retain exact-release and SHA-256 checks. Focused resource-resolver tests pass 8/8, including acceptance of shared state and rejection of another release's core. Only Runner requires rebuilding; existing 8.4 Desktop/UI/Worker/setup bytes are retained. Public Worker identity is verified at release 8.4.0, digest 1d325e0a81e236cb3a66f316bace00e810b8f325fb5c35e78d886884a87be5e3. No installed-readiness claim until activation/online acceptance completes.

Live 8.4 preparation correction: the tunnel exposes MCP /r/arsha rather than /version; Edge compatibility now uses the pinned SDK discover handshake. Focused Edge tests: 12 passed. Stable-host commit now validates startup resources against the prepared candidate release, preserving SHA-256 checks; resolver regression tests: 8 passed. The already-running 8.2 host requires one bounded migration restart; installed acceptance remains pending.


## Hosted Conversation/Turn and managed Browser correction - 2026-11-18

Source acceptance for the 2.2.1 patch; installed/public/real-host acceptance remains pending. This supersedes historical lease-derived chat identity and isolated default proxied-page behavior.

```engineering-evidence
{
  "decision": "Anchor repository Conversations to durable host metadata bindings, separate recorded Turn finalization from lease ownership, and use the persistent managed Browser profile with verified Runner proxy configuration.",
  "provider_reconnaissance": "Inspected local 2.2.0 source at 98c3fc1, Activity ended-session filtering, native open/invoke/close, SDK request metadata, SQLite history migrations, owner HTTP/UI history, generated canonical contracts, Browser isolated proxy contexts and managed Chrome launch. Checked current official OpenAI Plugin reference/server/UI/testing docs, Chrome DevTools Target protocol and Chromium proxy documentation. The installed inventory is 15 registered repositories, six configured MCP servers and 125 component activation records.",
  "requirements": [
    {"kind":"EXPLICIT_PRODUCT_REQUIREMENT","statement":"One host chat maps durably to one Conversation per repository across lease closure/restarts; exact model-supplied prompts and ordered idempotent Turns have immutable final state and lazy independent evidence.","evidence":"Owner's November 18 Developer 2.2 hosted-conversation/browser report and acceptance matrix."},
    {"kind":"STANDARD_REQUIREMENT","statement":"Use openai/session, subject and organization only for correlation; widget instances and execution leases are not chat identity. Remote MCP receives no guaranteed complete transcript or final-answer callback.","evidence":"https://developers.openai.com/plugins/reference and https://developers.openai.com/plugins/concepts/mcp-server, consulted November 18."},
    {"kind":"SECURITY_OR_CORRECTNESS_INVARIANT","statement":"Preserve existing repositories/components and contract-generation compatibility; Browser proxy/profile mismatches must fail before navigation, never silently use direct networking.","evidence":"Current owner preservation/low-cost instructions, CONTRACT.json compatibility invariant, existing signed generation activation workflow."}
  ],
  "quality_attributes":["correctness","durability","interoperability","bounded context","operability","low iteration cost"],
  "alternatives":[
    {"approach":"Continue inferring chats from live leases, most recent sessions or prompt similarity.","tradeoff":"Loses closed-chat continuity and merges distinct identical requests.","evidence":"Source ended-session exclusion and observed same-chat rotation; retry regression tests."},
    {"approach":"Add another history/metadata database, duplicate history tools or copy authenticated cookies into temporary Browser contexts.","tradeoff":"Creates another authority or transfers credentials without solving persistent Chrome identity.","evidence":"Existing repository SQLite, query_history, owner HTTP viewer, canonical code generation and persistent Chrome profile already supply the needed boundaries."}
  ],
  "selection":"Use one compound privacy-safe host hash partitioned by verified Edge subject and persist only the binding in the existing repository database. Generic hosts explicitly resume by Conversation ID. Atomic Turn insertion supersedes unfinished predecessors; exact interaction IDs alone identify retries; finalize_turn stores immutable semantic final state without releasing the lease. Extend query_history/owner history with descriptor pages and independent evidence views, compact headers and a thin Conversation selector. Remove exact structured/text JSON duplication at the serving boundary and require explicit client Handoff hashes for body omission. Ship a release-owned workflow Skill. Managed Chrome uses the selected persistent profile and configured proxy; explicit direct pages remain isolated, attach checks actual process arguments, and Browser errors distinguish child/page/navigation failure.",
  "constraints":[
    {"subject":"Authority and privacy","value":"Existing repository SQLite schema v4 plus canonical CONTRACT.json generation; no raw host identifiers in durable correlation or transport evidence.","necessity":"Durable, restart-safe chat mapping without a competing database/schema authority.","provenance":"SECURITY_OR_CORRECTNESS_INVARIANT","evidence":"Existing repository-scoped history and authenticated Edge forwarding; OpenAI metadata is correlation, not authorization."},
    {"subject":"Response bounds","value":"Reuse existing ten-header/conversation pages, twenty-item evidence pages and 240-character prompt previews; final summary reuses the 2400-character Handoff state bound.","necessity":"Keep initial context independent of total historical evidence without adding arbitrary budgets.","provenance":"EXPLICIT_PRODUCT_REQUIREMENT","evidence":"Existing canonical history/Handoff limits and owner lazy/bounded-history requirement; 100-Turn/10000-log/1MiB artifact regression."},
    {"subject":"Iteration and update","value":"Focused cached checks during source work; one canonical final Windows core update reusing existing signed component media.","necessity":"Preserve installed state and avoid redundant downloads/installations.","provenance":"EXPLICIT_PRODUCT_REQUIREMENT","evidence":"Owner fast/agile instructions and repository AGENTS.md; current product 2.2.0/package9.0.2 advances to patch2.2.1/package9.0.3."}
  ],
  "disconfirming_evidence":"Synthetic host metadata and Inspector cannot prove real ChatGPT host behavior or automatically record uninvoked messages. Real separate-chat A/B/return-A testing remains an external acceptance gate. Browser source tests cannot prove Google/FedCM completion; installed managed-profile/page/restart acceptance remains required. Recovery uses explicit lifecycle evidence; no arbitrary stale-turn TTL is introduced.",
  "claim":"source",
  "verification":{"source":"P0/P1 affected Runner integration349/349; Edge/UI focused17/17; Edge/UI noEmit; Browser focused19/19; post-tool review4/4; bootstrap8/8; targeted finalization/retry/Handoff-cache and exact payload-dedup tests passed. Zero-build PowerShell release-preparation gate passed. Final integrated source gate, signed update, Inspector/public and real-host acceptance are pending; no installed-ready claim."}
}

```

Follow-up source acceptance (November 18): MCP definitions, Skill/plugin packages and optional components were verified as Runner-global in existing configuration/lifecycle/UI authorities; project records contain no membership fields. Repository-wide selected evidence pages and SQLite projections now avoid unrelated heavy prompt/metadata hydration. Console loads only selected tabs, signals loading, preserves requested evidence across header refreshes, and subscribes to live logs only while requested. Finalization retains bounded before/after Git state/diff statistics. `cargo xtask check` and all 398 workspace tests passed (Runner 353, Setup 32, xtask 13); focused Edge/UI 18/18 passed. The 100-Turn/10000-log/1MiB artifact fixture opens in 5588 bytes; exact result dedup measured 24996 to 10163 bytes with review metadata retained. Cached MCP Inspector reached the existing authenticated public endpoint. These are source/baseline proofs; source-current signed update, installed Browser/UI/public acceptance and actual ChatGPT chat-correlation acceptance are still separate pending gates.

Final management-boundary source correction: the earlier global persistence/UI audit missed model entry points. Skill management is now canonical public manage_skills without lease/Project requirements, and manage_components shares the existing owner HTTP backend. The leased Skill mutation/preflight dispatcher was removed. Global handler regression proves local Skill install/update/enable/disable with zero Projects/leases and verifies component requests reach their real startup/catalog authority rather than a fabricated fixture. cargo xtask check passed; all399workspace tests passed (354Runner/32Setup/13xtask), Edge/UI18/18 and final UI noEmit/6tests passed. The signed but unactivated r4 candidate is superseded; only the corrected r5 is eligible for final installed acceptance. No component installation/download was used for these tests.

Installed activation exposed a cross-version orchestration defect: candidate startup release2.2.1 was rejected by the still-serving2.2.0 Agent's strict setup-resource resolver during remote reconciliation; the transaction correctly aborted candidate5 and preserved active generation4. Canonical activation now launches its already signature/hash-verified candidate setup provider directly, using the existing current-user DPAPI credential over stdin. It accepts only confirmation of the existing remote identity, preserves the candidate once remote mutation may have started, and retains post-reconcile contract readiness before generation commit. Focused PowerShell release-preparation checks cover response acceptance/rejection, credential transport, transaction ordering and rollback/recovery. No Runner/Edge contract semantics changed and no Rust rebuild is required for this orchestration fix.

## Developer 2.4.14 boot and Tunnel lifecycle — 2026-11-22

Verified requirement: normal Desktop launch must establish the existing local runtime and recover configured remote access without a Scheduled Task or manual reconnect; public failure must not invalidate proven local health. The installed Agent attempted cloudflared once and discarded stderr. Error-only logging through normal Desktop launch demonstrated exit code 1 after SRV discovery timed out for `_v2-origintunneld._tcp.argotunnel.com`. The saved manual proxy can query those same live records over HTTPS, while cloudflared's native discovery bypasses its patched edge proxy.

The existing singleton generation-host Agent remains the only Tunnel owner. It asynchronously discovers live SRV/A/AAAA records through the saved application proxy and supplies cloudflared's existing explicit-edge input; no edge addresses, new credentials, or alternate Tunnel are persisted. Native discovery remains unchanged without an explicit proxy. Process recovery backs off from the existing two-second remote retry delay to at most one attempt per minute, as required for non-aggressive recovery. Recognized permanent credential/configuration rejection pauses relaunch; intentional shutdown cancels supervision and releases the owned process job. Desktop health combines authenticated local control and an actual active-core probe with separate public-path evidence.

Provenance: pinned upstream `cloudflare/cloudflared` tag `2026.10.3`, `edgediscovery/allregions/discovery.go`, `cmd/cloudflared/tunnel/configuration.go` (EdgeAddrs), and `cmd/cloudflared/flags/flags.go` (explicit Edge input); Cloudflare's DNS JSON API documentation at https://developers.cloudflare.com/1.1.1.1/encryption/dns-over-https/make-api-requests/dns-json/. The upstream Edge flag is hidden/internal; this version-pinned use must pass installed end-to-end acceptance rather than being inferred from its presence alone.

Source evidence: pinned Rust 1.96.1 scoped Runner check passed; focused Agent lifecycle tests passed 6/6, including DNS record rejection, independent local health during public failure, and cancelled supervision. Git diff whitespace check passed. The obsolete `Developer2413ScopedActivate` task was removed; the optional FullAccess launcher task was disabled, leaving the existing normal Desktop login shortcut. Seven existing credential/settings state files were fingerprinted without reading secrets for installed preservation checks. Signed package/live acceptance remain separate gates. The owner will perform reboot acceptance manually; no reboot is authorized in this session.

Installed revision 1 acceptance proved local Agent/core ready, one cloudflared, public MCP HTTP 200, preserved state, and automatic recovery after one controlled cloudflared exit. Normal packaged Start launch exposed stale UI Degraded after actual recovery to Online: the owner stream observes configuration/jobs, not external connectivity transitions. UI now supplements it with cancellable sequential health refresh using the existing Agent supervisor two-second to one-minute recovery bounds, checking once per minute while healthy. External transitions have no configuration event; this bounded observation never launches/reconnects a Tunnel. A shared in-flight guard prevents overlapping health reads. Focused fake-clock tests cover recovery/backoff, continued healthy observation, no overlap and cleanup during an outstanding probe. Only UI assets and their embedding helper need rebuilding; accepted Runner/Desktop/secondary components are reused. Duplicate file shortcuts and old installed releases were recycled; only the packaged Developer D8 Start entry remains. Reboot remains delegated to the owner.

### Developer 2.4.14 final media, online reconciliation, and cleanup - 2026-11-22

Post-hotfix installed state is Developer `2.4.14` / sparse AppX `9.0.16.2`, source commit `22e66340bef1ac02d5fd4c2d960f3893086f4491`. Live health was independently rechecked after the Tunnel/UI repair: Local Agent ready, Runner/core ready, network ready, Tunnel ready, overall Online, and Public MCP HTTP 200. The obsolete `Developer2413ScopedActivate` task is absent; `DeveloperMcp-FullAccess-Arsham` remains registered but Disabled and is not required for normal startup.

Official Agent `reconcile_remote_release` returned `Online Developer UI already matches the installed Desktop release.` Fresh onboarding source was inspected: packaged setup requires the embedded Edge payload, ensures Access, creates/ensures the machine-specific Tunnel, then `worker::ensure` uploads the embedded canonical Worker/UI. The Worker is shared while each machine retains its own Runner/Tunnel identity. No `edge/` source files changed between stale-media source `7721dbc` and `22e6634`; the recent repair changed Runner lifecycle, UI observation, and packaged setup/runtime surfaces.

The stale portable folder `C:\Users\Arsham\Developer\Artifacts\Developer-2.4.14-WIN10-USB-FINAL` originally contained AppX `9.0.16.0` from source `7721dbc`. It was replaced in place by the verified current candidate and revalidated from the final path. Final media identity: Developer `2.4.14`, AppX `9.0.16.2`, source commit `22e66340bef1ac02d5fd4c2d960f3893086f4491`, source tree `f63ea0afb125e276fdd79277b75e1ca07fe8369a`, `DeveloperSetup.exe` SHA256 `8ee8fa3368803898e6e4179807136145769a9f6baf9c58bd9dd5d9dae8a419b3`, Authenticode Valid / `CN=Developer`. All 20 offline component payloads exist and match `artifacts/manifest.json`; prior evidence was preserved. The sparse identity MSIX is staged under `Identity/Developer.Identity.msix` and recursively embedded by Inno Setup, so no separate MSIX beside the portable installer is required.

After final-media verification, repository `dist` (~0.655 GiB) and `target` (~4.9 GiB) were removed. Artifacts root now contains only `Developer-2.4.14-WIN10-USB-FINAL`. Program Files contains only installed release `2.4.14`. Source, `.git`, `node_modules`, `.gitnexus`, extracted pinned toolchain `C:\DeveloperToolchain-2.4.11`, and backup toolchain ZIP were preserved. A later read-only disk audit found no old release/build accumulation; optional nonessential storage remains component cache ~0.518 GiB, one stale staging residue ~13.1 MiB, and the backup toolchain ZIP ~3.196 GiB. None was deleted.

Known integrity caveat: remote release reconciliation trusts `DEVELOPER_RELEASE_DIGEST` and Runner mapping rather than independently hashing the deployed Worker module bytes. A hypothetical out-of-band Worker edit that preserves the expected digest binding could evade drift detection; no current drift evidence exists. Byte-level provider verification is optional future hardening, not a 2.4.14 blocker.

The only remaining product acceptance is one owner-performed cold reboot: after Windows login, launch Developer normally from Start with no manual PowerShell/Scheduled Task/reconnect action, then verify Agent ready, one generation-host and active core, cloudflared automatic start, Tunnel ready, Public MCP HTTP 200, and visible Online state.

## Developer 2.4.15 installed acceptance checkpoint ? 2026-11-26

Developer 2.4.15 is activated in place at `C:\Program Files\Developer D8\releases\2.4.15-r1`. The registered Start-menu identity launched this Desktop and its corrected Agent. Sparse AppX `Developer.D8 9.0.17.1` reports `Ok`. Corrected source commit `2ee0c6d744e0b644dca9c1a3c5fce0a1e78e86e4` and tree `dafb50a16b4ac2da072d1ff96647b21316234b9a` passed the consolidated source check. Seven focused Windows lifecycle tests passed, including a live no-proxy DoH test. Eight focused Connection UI tests and the release-preparation check passed.

The first signed candidate reached Online in Manual mode but failed installed Direct DoH. A focused reqwest reproduction received HTTP 200 for SRV over HTTP/2 and timed out on later address queries. Forcing HTTP/1.1 on the same client returned HTTP 200 for SRV and both regions' A and AAAA queries. The correction selects HTTP/1.1 for Direct DoH and retains the selected cloudflared edge protocol. The first candidate was excluded from final media. The corrected release compiled once. The original timestamp service was unreachable, so signing resumed from the existing compiled payload using the repository's DigiCert timestamp endpoint. Signing verified `CN=Developer` and the installed candidate files matched the signed stage. Runner SHA-256 `1565045a1b19bb6b0ab81f9d235a2996badea77cabb1d5e151885c1667c95d2e`, sparse identity SHA-256 `5ff41b8cfb48073047a3ff8eb9b61275a3caf76e2a100dfebd9ce9ea3e767a54`.

The installer confirmed existing credentials and owner state were retained and personal-media seed was skipped. Its post-activation wrapper hit a missing onboarding-completion helper. The core installer, package registration and verified activation had succeeded. No onboarding-completion mutation was run. Before the corrected Direct check, the corrected Agent proved Manual Online with public MCP HTTP 200. Direct + HTTP/2 then saved and the Agent reported `Direct edge discovery failed: SRV DoH connection failed. Automatic recovery uses bounded backoff.` Independent Windows curl with proxy bypass repeatedly returned exit 35, connection reset, HTTP 000 and TLS handshake time 0 against `https://1.1.1.1/dns-query`. The same reqwest HTTP/1.1 probe reported connect failures. No Direct connector was launched and Direct recovery acceptance remains open.

Restored Manual settings match the pre-install SHA-256 exactly. Corrected Agent PID 2140, connector PID 7612, five established proxy connections, Tunnel ready by end-to-end evidence, Online, public MCP HTTP 200. Both Cloudflare tokens and the GitHub token independently verified with HTTP 200 through the retained proxy. Compared credential bytes, vault records, Tunnel identity, owner settings, seven projects, eight workspaces, repository history, 263 jobs, browser profile directory identity and 20 component receipts. All checked fields match, with zero lost jobs. Receipts are in `target/2.4.15-receipts`.

The canonical corrected build is paused after signing and before Inno Setup. The final USB folder does not exist. Release completion requires the direct TLS path to the configured DoH endpoint to work again, followed by installed Direct and controlled recovery acceptance before installer creation.

## Developer 2.4.15 zero-proxy discovery and live transport checkpoint ? 2026-11-26

The corrected Agent can now perform no-proxy discovery on the current network. The existing bundled Node runtime queried the same `1.1.1.1` DoH endpoint using a certificate-validated TLS 1.2 profile and returned both SRV records, 20 A records and 20 AAAA records in three live rounds. Direct TCP reached both edge regions on port `7844`. The Rust client's no-proxy public Worker request completed TLS and returned the expected unauthenticated HTTP 403. The Agent uses bundled Node only when the Direct HTTP client times out or fails to connect to the configured DoH endpoint. Seven focused lifecycle tests, including live discovery using the existing Node receipt, and the consolidated source check passed.

Source commit `b4313eb125186dbdd0c307cec4f4024087132862`, tree `4f610af4b12ed4a1071825c498a3b76d0cb96e79`. The signed candidate was activated in place at `C:\Program Files\Developer D8\releases\2.4.15-r2`. Start-menu launch selected the corrected Desktop and Agent. Sparse AppX `Developer.D8 9.0.17.2` reports `Ok`. Runner SHA-256 `10fd01c4e2feeecd68a26a2e63b089f017f34f32db41747fb551e70f35a4ed7a`, Authenticode `Valid`, signer `CN=Developer`. The installed signed payload matches the prepared canonical payload.

The installed Agent proved Manual Online with public MCP HTTP 200 before switching. Both live Direct trials then discovered 40 addresses and launched the Developer-owned connector with explicit edges and zero connections to the Manual proxy. HTTP/2 reached TCP but logged edge TLS handshake and I/O timeouts. Public MCP remained HTTP 502 or 530. Under QUIC the connector logged dial timeouts with no recent network activity. Public MCP remained degraded. No Tunnel registration or Direct recovery pass was claimed. No Cloudflare account or Tunnel settings were changed.

Restored Manual settings are byte-identical to pre-install. Developer is Online again with public MCP HTTP 200, Agent PID 2256, connector PID 11280 and five established proxy connections. Both Cloudflare tokens and the GitHub token verified with HTTP 200. Identity, credential bytes, seven projects, eight workspaces, history, all 263 jobs, browser profile and all 20 component receipts matched the pre-install baseline. No jobs were added or lost. Relevant receipts are in `target/2.4.15-receipts`, including `bundled-direct.json`, `bundled-quic-health.json`, `bundled-quic-error-categories.txt`, `bundled-manual-final.json` and `bundled-state-comparison.json`.

The revised canonical build remains paused after signing and before installer creation. Final media does not exist. This network must allow the actual Cloudflare Tunnel handshake on port `7844` for zero-proxy acceptance. The signed installed bits are available for retest without another compile.
