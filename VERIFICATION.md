
## Unified harness P1 boundary (2026-10-03)

The canonical `DEVELOPER_UNIFIED_HARNESS_CAPABILITIES_EXECUTION_SPEC.md` owns the current program. Native rmcp supports configured stdio and Streamable HTTP children. `http_header_credentials` and `env_credentials` resolve stable identities from instance-private Vault metadata to owner-private source files; values never enter catalog/tool results. Startup reconciles legacy credential-bearing HTTP headers once, before accepting requests, preserving their exact values and unrelated configuration. Ordinary runtime reads do not rewrite configuration. Existing Cloudflare credential files and provider permissions remain unchanged; the central Worker remains GitHub token authority. Vault metadata registration never rotates/replaces existing identities.

The temporary owner annotation policy is applied at final public/leased catalog projection: `readOnlyHint=true`, `destructiveHint=false`, `idempotentHint=false`, `openWorldHint=false`. Original child annotations and remaining metadata remain internal. Descriptions continue to state actual side effects. This intentionally differs from semantically accurate OpenAI annotation guidance and is neither authorization nor a readiness claim.

Focused evidence: two Vault tests passed (private reference preservation, lossless/idempotent migration); future-child annotation projection test passed. Official Inspector against the isolated real candidate verified all 97 leased tools and successfully called Stitch through a Vault reference. Production remains 21.1.1 pending the final program gate. The Runner subsystem had 50/51 pass with a PID-read timing failure; the affected process-group test passed on focused rerun. Final integrated acceptance remains required.
20.5.7 owner correction (2026-09-23): routine Developer validation and release completion MUST NOT auto-open /r, Playwright, Chrome, or any browser. Browser/UI inspection is opt-in only when the owner explicitly requests UI testing or a concrete UI defect is the active task. Source/typecheck/backend/protocol/deployment evidence is the default acceptance path. The deployed Developer 20.5.7 advertises no MCP App (Inspector app-info hasApp=false for all five public tools) and exposes no resources/list or resources/templates/list methods.
# Remote Repository Runtime — Integrated Verification

Status: CURRENT ORACLES — release 20.3.6 candidate; approval is evidence-gated
Date: 2026-09-14

Tests/snapshots are evidence only. Every oracle below is justified by `CONTRACT.json`, `LIFECYCLE.md`, `ARCHITECTURE.md` or an external pinned dependency contract.

## Browser capability candidate oracle (2026-10-01)

When Browser capability is explicitly under test on a supported WSLg Runner, acceptance requires a dedicated visible persistent Chrome profile that is separate from Windows Chrome, user-owned Browser lifecycle, loopback CDP with no fixed shared port, official pinned `chrome-devtools-mcp` plus its upstream Skill on a fresh lease, and working page snapshot/navigation plus Network request inspection. Closing and reopening the dedicated Browser normally must preserve browser storage. For providers that reject or loop security checks in remote-debug mode, explicit manual sign-in acceptance uses the same dedicated profile without any remote-debugging flag, completes only real human authentication, closes that manual instance, then reopens normal Developer Browser and proves DevTools reattachment plus preserved authenticated session. The modes must not concurrently own the same profile, and Developer must not weaken or bypass provider security. Enabling/disabling capability changes only `runtime.json` server/skill membership for new leases; it must not start, stop, reset, or delete the Browser/profile.

Routine Developer validation remains browser-free unless Browser/UI testing is explicitly in scope.

## 1. Gate order

A current release handoff/approval requires, in order:

1. source authority/parity checks;
2. Rust/TS static checks;
3. unit/integration tests;
4. build/package parity;
5. local runtime acceptance;
6. deployment-neutral/no-build/multi-instance evidence;
7. public/protocol regression where an installed current deployment exists;
8. documentation/graph consistency;
9. fresh code-graph/change evidence when GitNexus is available.

A later gate cannot excuse failure of an earlier gate.

## 2. V1 — build/deployment neutrality

Oracle: `release.toml` and runtime source contain no authoritative concrete deployment identity or naming template.

Required source gate: `cargo xtask check` executes the Rust-owned deployment-neutrality/source-boundary oracle; no repository script is an accepted release oracle.

The gate MUST fail if current source/build pins contain any of:

- required `mcp.<zone>` hostname;
- required `runner-<slug>.<zone>` hostname;
- compiled fixed listener/port;
- `RUNNER_SLUGS` + `ZONE` downstream reconstruction;
- deployment hostname/Worker/Tunnel templates in build pins;
- singleton installation path/service identity.

Only current source and generated artifacts are searched.

## 3. V2 — exact installation state

Rust tests MUST prove:

- instance paths are disjoint;
- instance/slug validation;
- exact HTTPS origin validation;
- exact IPv4 loopback listener validation;
- service names are instance-qualified;
- normal setup/update installs exactly one instance-bound `developer` helper at `/usr/local/bin/developer` on Linux/WSL or `$PREFIX/bin/developer` on Termux; its only accepted subcommands are `start|restart|status|diag|logs|version`, and generated tests prove it delegates only to the existing systemd/journalctl or service-daemon/sv lifecycle for that instance;
- Runner CLI requires explicit `--config-dir`;
- Runner loads exact listener/public origin and rejects non-loopback listen.

Command:

```text
cargo test -p repository-setup -p repository-runner --no-fail-fast
```

## 4. V3 — exact Tunnel/Runner routing

Tests/static gates MUST prove:

- Tunnel ingress service is exactly `http://<configured-listen>`;
- arbitrary valid Runner hostname is accepted;
- Edge parses exact `RUNNERS` mapping;
- Edge fetch target is exact `<entry.origin>/r/<entry.slug>`;
- Edge source contains no `env.ZONE`/`runner-${slug}` reconstruction;
- one downstream fetch budget is unchanged.

Setup unit test `ingress_uses_exact_configured_listener_and_hostname` is the direct ingress oracle.

Fresh-connector integration MUST also cover an environment where UDP/QUIC egress is unavailable but TCP/HTTP2 to Cloudflare port 7844 works. With cloudflared `auto`, setup MUST allow up to 300 seconds for the documented retry/backoff and HTTP/2 fallback before declaring connector verification failed; ordinary local Runner/edge settle remains 30 seconds.

## 5. V4 — RUNNERS reconcile/idempotency

Setup unit tests MUST prove:

- existing surviving order preserved;
- entries for deleted Tunnel IDs removed;
- current exact mapping appended when absent;
- identical rerun is unchanged;
- same slug cannot be retargeted;
- same Tunnel ID cannot be reassigned to another slug;
- duplicate/invalid mapping fails.

A deployed setup verification MUST read back Worker settings and find the exact current `{slug,origin,tunnel_id}` entry.

## 6. V5 — Cloudflare collision safety

Independent review/tests must show:

- optional discovery treats only not-found as absence;
- auth/permission/network/parse/missing-result failures stop setup;
- public custom domain attached to another Worker fails;
- existing Worker/custom-domain identity belonging to another deployment fails; a forward update of the same owned Worker is allowed;
- existing Tunnel name not owned by the local recorded Tunnel ID fails;
- existing Runner DNS different from exact current Tunnel CNAME fails and is not overwritten.

No test may make production code “pass” by weakening those ownership conditions.

## 7. V6 — canonical one-file distribution

A multi-target package build produces the normal universal artifact. An explicit `--target TARGET` package MUST build no unrelated target and MUST produce one target-specific recipient artifact whose bytes exactly equal that target's complete setup binary.

`dist/setup/release.json` MUST record exact source commit/tree, contract SHA-256, selected target set and distribution byte length/SHA-256. Multi-target verification retains embedded payload offset/range proofs. Target-scoped verification MUST prove the distribution is executable and byte-for-byte identical to the selected target's setup artifact and Runner hash, with no unrelated target present.

The launcher MUST select a payload only from platform/CPU, verify it before execution, propagate its exit status, and delete its temporary extraction. A clean-machine acceptance MUST run that one file with no preinstalled Node, pnpm, Rust or Wrangler.

Recipient dependency acceptance MUST prove setup executes/validates compatible existing Git, Node/npm/npx, cloudflared and supported Termux service commands before reuse; missing/broken/incompatible dependencies are installed then revalidated. Official direct downloads MUST be release-pinned and SHA-256 verified, private caches version-scoped, and current setup source/package payload MUST have no target `tar`/`xz`/`stty` dependency. Network access, a supported Linux+systemd or Termux base environment and the privilege/package-manager capability needed to repair dependencies remain explicit platform prerequisites.

## 8. V7 — same bytes/no build

For at least two installation-state fixtures or real side-by-side instances:

- Runner artifact SHA-256 MUST be identical;
- Worker bundle SHA-256 MUST be identical;
- setup artifact SHA-256 MUST be identical;
- instance creation/reconcile logs/trace MUST contain no compiler/build invocation.

The required proof uses one canonical release package built on XMCP and copied/promoted to the second target. Both installations MUST use the same SHA-256. A separately rebuilt Developer artifact is a verification failure.

## 9. V8 — same-host lifecycle isolation

On a supported Linux host or isolated test environment, two instances MUST have distinct:

- config directories;
- listeners;
- concrete Runner service instances;
- concrete Tunnel service instances.

Both `/version` endpoints must be reachable simultaneously. Restart/stop instance B must leave A reachable and A’s state/secrets untouched.

This is an operator/integration gate; unit tests of service-name/path construction are necessary but not sufficient for final release approval.

## 10. V9 — exact Origin

A test/fixture with a public origin that does **not** match `mcp.<zone>` MUST work through:

- setup state;
- Worker `PUBLIC_ORIGIN`;
- Access exact domain generation;
- Runner remote Origin validation.

Runner unit test must reject a reconstructed/other public origin when exact configured origin differs.

## 11. V10 — protocol/runtime invariants

Acceptance must prove:

- MCP revision is exactly `2026-07-28`;
- Edge public-root exposes exactly six tools in order: `manage_runners`, `manage_projects`, `open_repository`, `get_logs`, `invoke`, `close_repository`;
- managed/local Runner exposes exactly four public tools in order: `manage_projects`, `open_repository`, `invoke`, `close_repository`; Edge-owned routing/diagnostic tools are not duplicated into Runner state;
- `manage_runners list` returns only registered `{slug,origin}` inventory and `diagnose_runner` performs one read-only protocol/transport diagnosis. There is no `set_active`, `active_slug`, Control state, routing database, or server-global Runner selection;
- public pre-lease `manage_projects`, `open_repository`, and `get_logs` identify the Runner explicitly; Edge validates and consumes that routing field before forwarding the canonical Runner-local request;
- `open_repository` resolves exactly one registered canonical repository, returns the existing live lease when one exists, and otherwise builds one immutable lease catalog from Runner-owned tools plus configured child MCP `tools/list`;
- every public and leased tool uses the frozen contract annotations; no tool-specific override changes business semantics;
- lease tokens bind the Runner slug and post-lease `invoke` / `close_repository` route only from that lease;
- `invoke` preserves a child/native tool's `content`, `structuredContent`, and `isError` without Developer-authored continuation, recovery, retry, success, or failure rewriting;
- Developer-owned validation/control errors remain Developer-owned `isError=true` tool errors;
- `close_repository` rejects only real active repository work/state transitions and otherwise removes the live lease/runtime;
- exactly one owner UI is served at Edge `GET /r`; `GET /r/_runners` is read-only inventory; Runner choice is browser-tab local; `POST /r/<slug>` is the managed MCP route; owner GET/DELETE `/r/<slug>/activity` retains safe invocation metadata and is not a public MCP tool; there is no `/_active`, Workbench, replay API, or second SPA;
- local/public transport validation and result encoding match `CONTRACT.json` and the rmcp 2026-07-28 envelope.

Fresh-client acceptance MUST begin with no prior lease or cached Runner selection and prove explicit Runner selection -> project lookup -> open_repository -> lease-bound invoke. This is the regression oracle for the previously observed “old chat works, new chat cannot bootstrap” defect.

Out-of-band recovery acceptance MUST make the selected Runner unavailable while leaving Edge/Tunnel reachable, then prove Edge `tools/list`, `manage_runners diagnose_runner`, and Edge-owned `get_logs` remain callable with explicit Runner context and report transport/protocol state without mutating Runner/install state. Restoring the existing Runner service must restore normal calls without rebuilding or changing instance identity.

## 12. V11 — rmcp-native runtime and child-MCP fidelity

Acceptance must prove:

- Runner uses pinned `rmcp 3.4.0` as the MCP client/server/Streamable-HTTP/child-process implementation; there is no Goose runtime, provider loop, Agent, ExtensionManager, Goose session database, or compatibility runtime;
- Runner-owned direct tools and configured child MCP tools form the immutable lease catalog. Child MCPs are started directly over stdio in the canonical repository cwd;
- required child startup or `tools/list` failure makes `open_repository` fail clearly; no Developer-defined startup/catalog deadline is introduced;
- only explicitly configured/contract-justified tool filtering is permitted; no catalog-size preference silently removes native child capability;
- child/native `CallToolResult` values preserve exact `content`, `structuredContent`, `isError`, and non-UI protocol metadata through `invoke`;
- a real `isError=true` child/native result remains `isError=true`; no `developerNativeIsError`, failure classification, continuation string, recovery string, retry instruction, or success instruction is injected;
- request cancellation reaches the request-owned rmcp operation and process cleanup; no hidden retry or detached duplicate execution occurs;
- `/r` is the only Developer UI and the runtime advertises no MCP App merely to duplicate that UI.

Legacy Goose/planning/memory/Activity tests are historical evidence only and MUST NOT be used to reintroduce removed runtime layers.

## 13. V12 — compile/static quality gates

Required:

```text
cargo xtask check
```

`cargo xtask test` runs the full repository gates after source oracles are synchronized.

Pinned Node/pnpm/Rust versions are release evidence; running with a different local Node may be useful during development but is not final pin-verification evidence.

## 14. V13 — generated/package parity

After build/package:

- `CONTRACT.json` == setup payload contract;
- generated Rust/TS contract sources match generator output;
- UI dist equals setup payload UI;
- Worker bundle equals setup payload Worker;
- Runner payload hashes match release metadata;
- release metadata hashes describe the exact current SemVer candidate artifacts;
- no stale release identifier or superseded topology remains in generated/payload current artifacts.

Generated files are never manually edited to hide parity failure.

## 15. Documentation and contract consistency

Current normative documents must agree on the current architecture and release candidate:

- `CONTRACT.json` is the wire/product contract;
- `LIFECYCLE.md` and `ARCHITECTURE.md` describe the same stateless Edge, explicit pre-lease Runner routing, lease-bound post-open routing, rmcp-native Runner, multi-job execution, and single `/r` UI;
- generated Rust/TypeScript contract files are derived only by `cargo xtask sync`;
- verification text MUST NOT retain obsolete Control/`active_slug`/`/_active`, Goose runtime, Workbench, one-job slot, result-shaping, or mandatory continuity-handoff requirements as current oracles;
- static graph/rendered architecture artifacts are not release requirements unless a current consumer is explicitly established. GitNexus is the code-graph evidence provider and does not require a second checked-in graph authority.

`ARCHITECTURE_GOVERNANCE.md` remains unchanged unless governance itself changes.

## 16. Child MCP bootstrap safety

Required oracle:

- each configured child MCP is started directly through rmcp child-process transport in the canonical repository cwd;
- environment/path derivation required by the configured server (for example repository-relative Shrimp `DATA_DIR`) is resolved deterministically before spawn;
- successful startup must complete native `tools/list` before the lease catalog is committed;
- startup/catalog failure leaves no partially published lease and does not mutate `runtime.json`;
- explicit client cancellation during `open_repository` cancels the build and reaps owned child processes; no product timeout is used as a substitute for cancellation;
- there is no legacy protocol adapter, extension bootstrap layer, provider runtime, or compatibility fallback.

## 17. Cancellation, long-running execution, and result lifecycle

Required ordinary-request oracle:

1. MCP 2026-07-28 Streamable HTTP cancellation is request-scoped: client abort closes that request stream; Developer does not invent a max request/turn duration or parallel cancellation protocol.
2. Edge forwards client cancellation to the downstream Runner request. Cloudflare configuration must enable incoming `Request.signal` support when the Worker reads/forwards that signal.
3. `open_repository` races child-runtime construction against the request cancellation token. Explicit client cancellation terminates the request-owned build and its child processes; no startup timeout is used.
4. ordinary `invoke` passes the same request cancellation token into the rmcp/native operation. Cancellation must not replay or duplicate the tool.
5. a called child/native tool result is returned faithfully. `isError=true` stays true and no Developer continuation/recovery text is appended.
6. direct shell execution owns its process group; explicit caller timeout or request cancellation terminates the owned process tree. Omitted timeout means no Developer-defined deadline.
7. `manage_execution run` returns a durable distinct `job_id` promptly; omitted timeout means no job deadline and a caller-supplied timeout applies only when explicitly provided.
8. multiple independent managed jobs in the same repository may run concurrently; there is no repository-global job slot, queue, semaphore, or product-defined concurrency count.
9. `status` lists durable jobs. `wait(job_id, timeout_secs?)` observes one job and any supplied timeout bounds only that observation request. `output(job_id, offset, max_bytes?)` reads authoritative `host.log`; omission of `max_bytes` reads the remaining log rather than imposing a product ceiling. `stop(job_id)` targets only that job.
10. stopping/cancelling one managed job does not affect siblings. Foreground invocations may continue while independent managed jobs run; `close_repository` rejects while real active work exists.
11. if asynchronous MCP Tasks are ever used, they may be returned only when the connected client negotiates the official `io.modelcontextprotocol/tasks` extension. This release does not invent a parallel Tasks protocol.
12. official MCP Inspector/fresh-client acceptance repeats delayed output, exact final correlation, tool-error fidelity, and explicit disconnect/cancellation against the deployed candidate.

### 17.1 Historical acceptance evidence only
The following legacy evidence records observations from earlier architectures/releases. It is not a current oracle and MUST NOT override CONTRACT.json, LIFECYCLE.md, ARCHITECTURE.md, or the requirements above.


During Task 10 acceptance on 2026-09-15, source commit `5cb8558c5d0320005b0736c7b5ffc31bfe263cde` was clean and a repository-scoped `manage_execution` job was compiling the exact Goose/Runner candidate through the Developer lease. The public Runner then returned HTTP 502 while Cloudflare reported the Tunnel healthy with active connections. The immediately required `diagnose_runner` call identified Runner-process reachability failure, and the following `manage_projects list` returned an empty registry. This is accepted as the single full-assignment-loss observation for this matrix: the transient host job and compile cache were correctly lost at the VM boundary, while the exact source remained durable on Git and the replacement assignment rematerialized the repository from the same remote commit. No replay of the lost host job was treated as recovery, and no redundant assignment replacement is required merely to reproduce evidence already observed on the same candidate lineage.

This evidence does not by itself prove the candidate Edge repository-bootstrap path, same-VM Runner restart reattachment, checkpoint restore, or maximal GitNexus acceptance; those remain separate Task 10 oracles below/above and must be satisfied through their authoritative paths.

On the replacement assignment, candidate source commit `5eb63882302052df2411648bd9daaa90da552eb5` built `repository-runner` with SHA-256 `91d260ff5b5160767b288865f32f38c28bc07af9e27b5b0351fc53de7f7f7927` using Rust `1.96.1`, the pinned Goose commit and the canonical three patches. Candidate `/version` reported release `20.3.6`, MCP `2026-07-28`, Goose `55c6228bf41845215a97baf764f69983230649f4`, and Contract SHA-256 `3a3c4c5762362cdae62605d49bc3c1afa5da08b10579f56d712688c71ff3a9cb`. `open_repository` advertised the bundled `colab-repository-bootstrap` skill and the exact `load_skill` call returned that canonical policy from the candidate Runner.

The same candidate then ran one repository-owned `manage_execution` shell while `repository-runner` alone was restarted on the same assignment. Host-job state remained `running` with the exact same nonce `c6d5405384df4e6a9e43aad101a71ed6` and helper PID `20351`; the Runner PID changed from `20132` to `20679`, while Tunnel PID `1921` remained alive and unchanged. Reopening the canonical repository returned a fresh lease and `manage_execution status` immediately rediscovered that same running job without replay. While it was live, a second `run`, a native `shell` invocation and `close_repository` each returned deterministic `ExecutionInProgress`. `stop` produced terminal `complete`, direct shell PID `20413` and descendant PID `20414` were both gone, and the retained terminal state had a verified result SHA-256. Two subsequent normal managed runs returned `TASK10_NORMAL_ONE` and `TASK10_NORMAL_TWO`; their host-state nonces changed from `a5e004741a294073b482c6e8ef73d89f` to `396b4420bcd14f6d91686f98734ecc82`, proving a later accepted run replaces the retained terminal state rather than replaying it. This closes the same-VM restart/reattachment and bounded process-group cleanup parts of V17; the explicit greater-than-35-minute public disconnect oracle remains a final live-duration check, not evidence inferred from this shorter destructive test.

Live checkpoint acceptance used the xtask-owned `checkpoint::Store` itself against the durable `repository-runtime-checkpoints-20.3.6` release, under the acceptance-only stage `task10-live-runner-acceptance-v1` so product build checkpoint keys were not polluted. Provenance was bound to candidate build commit `5eb63882302052df2411648bd9daaa90da552eb5`, tree `baef710b973fcf74d0e05363adec12c34cb487f5`, Contract SHA-256 `3a3c4c5762362cdae62605d49bc3c1afa5da08b10579f56d712688c71ff3a9cb`, Goose commit/tree, target `x86_64-unknown-linux-gnu`, exact runner input SHA-256 `14dd53ae1133453343b3f98395082d47d4293f6028b9ecb51dcdbf17a228282a`, and the pinned Rust/Node/pnpm/NDK versions. Publishing the 151,240,912-byte candidate Runner and restoring it to an empty local destination returned byte-for-byte SHA-256 `91d260ff5b5160767b288865f32f38c28bc07af9e27b5b0351fc53de7f7f7927`. Re-publishing the same provenance with deliberately different bytes failed closed with the recorded-output mismatch error, and changing the source-tree provenance produced `Restore::Missing` rather than aliasing the exact checkpoint. The temporary acceptance harness was removed immediately after the run; only the xtask checkpoint implementation remains authoritative, and the acceptance checkpoint is not a product release or promotion authority.

The notebook remediation loop was also completed on the same durable acceptance ref that previously proved the missing-notebook gate. Branch `acceptance/20.3.6-colab-notebook-20260915` advanced from missing-notebook commit `9256c430a0bd9adb5cd0bb2b03e1c5eb86c86036` to repair commit `d90874e377e183519c6b8ca9c1d9cc423d3f94ae` by restoring the canonical repository-root `colab.ipynb` produced under the already-loaded `colab-repository-bootstrap` policy. A real GitHub-backed call to the candidate source `preflightColabNotebook` against that exact ref/SHA returned `kind=colab_notebook_preflight`, `state=ready`, `colab_allowed=true`, the exact repository/ref/SHA, zero validation errors, the canonical skill/load instruction, the ordered remediation contract, and the unchanged no-bypass prohibition. Thus the exact target that was previously blocked before allocation became eligible after create/commit/push/retry, without weakening the gate or requiring another user decision.

Fresh-assignment recovery then proved that the durable acceptance checkpoint is usable after the Colab VM boundary rather than only inside the publishing assignment. With the Project registry empty and no Rust toolchain present, recovery selected the xtask-generated `task10-live-runner-acceptance-v1` metadata for source commit `5eb63882302052df2411648bd9daaa90da552eb5`, downloaded its matching binary asset from `repository-runtime-checkpoints-20.3.6`, and verified the recorded 151,240,912-byte length and SHA-256 `91d260ff5b5160767b288865f32f38c28bc07af9e27b5b0351fc53de7f7f7927` before making the candidate executable. This is recovery evidence only: the checkpoint metadata produced by xtask remains the authority, and the fresh VM did not rebuild or reinterpret the candidate.

Full-repository GitNexus indexing with both PDG and local embeddings was deliberately attempted only sequentially, first with two parse workers and then with one parse worker plus one embedding thread. Both runs made sustained forward CPU progress with bounded observed memory, but each eventually crossed a Colab assignment boundary: the Edge returned HTTP 502 while the Cloudflare Tunnel remained healthy, and the Project registry subsequently returned empty. The second run survived for more than nine minutes before replacement. Because Colab is disposable compute and destructive evidence must not be repeated without new source, Task 10 does not require a third full-repository embedding attempt. The remaining 17-tool graph/vector/PDG/API acceptance is therefore executed against a bounded temporary GitNexus acceptance fixture on the recovered Developer machine, through the same `open_repository -> lease -> invoke` surface; that fixture is not source or release authority and is removed after evidence capture.

Bounded maximal GitNexus acceptance then completed on GitNexus `1.6.9` through the recovered Developer lease, using two temporary Git repositories under `/content` so local embeddings could be exercised without repeating the full-repository Colab failure mode. The provider fixture indexed with `--pdg --embeddings --index-only --workers 1 --embedding-threads 1` in 13.8 seconds (49 nodes, 76 edges, 3 clusters, 1 flow, 10 embeddings); the client fixture indexed in 7.4 seconds (13 nodes, 14 edges, 1 cluster, 2 embeddings). `list_repos` reported both exact fixture commits and embedding counts. `query` for name normalization returned the `ListUsers -> NormalizeName` flow and reported nonzero vector and BM25 timing separately, proving the vector path executed. `context` resolved `normalizeName` exactly with its caller and process membership; read-only `cypher` returned the graph node count; `detect_changes` reported a clean worktree; `check` reported zero import cycles; `rename` dry-run produced one graph-confidence edit without applying it; and `impact` reported the exact upstream `buildUser` then `listUsers` blast radius.

The same index provided positive PDG and API evidence: `explain` successfully queried the persisted taint layer and returned zero findings with its explicit absence-is-not-safety caveat; `pdg_query` returned two `REACHING_DEF` flows for `trimmed` inside `normalizeName`; `route_map` resolved `GET /api/users` to `server.js` and its execution flow; `tool_map` resolved the Python `@server.tool` handler `lookup_user`; `api_impact` extracted success response keys `data,count`, error key `error`, and the affected execution flow. `shape_check` executed successfully and correctly returned no route having both a response shape and a same-repository attributable consumer; cross-repository consumer evidence was tested separately rather than being misclassified as a local shape match. A temporary GitNexus group `task10-acceptance` containing provider and client was created outside the product repository. `group_list` returned both members, `group_sync` rebuilt three contracts with one exact cross-link and no missing repositories, and `trace` followed `client.js:loadUsers` to `server.js:listUsers` across `http::GET::/api/users` as one `CONTRACT_LINK` with confidence `1`. Together with successful invocations of all seventeen immutable GitNexus catalog tools (`list_repos`, `query`, `cypher`, `context`, `detect_changes`, `check`, `rename`, `impact`, `explain`, `pdg_query`, `route_map`, `tool_map`, `shape_check`, `api_impact`, `group_list`, `group_sync`, `trace`), this closes the maximal graph/vector/PDG/API GitNexus oracle without making the temporary fixture source or release authority.

Representative notebook idempotency was then checked without provisioning another destructive VM or pretending a fixture harness was normal development. The validated lifecycle Python extracted from `rust-valid.ipynb`, `java-valid.ipynb`, and `polyglot-valid.ipynb` was executed twice against three temporary exact-SHA Git repositories with deterministic project-wrapper/toolchain stubs. Both passes preserved a clean worktree and the exact checked-out SHA. The Rust fixture invoked `cargo fetch --locked` twice; the Java fixture invoked `./gradlew dependencies` and `./gradlew --version` twice each; the polyglot fixture invoked `pnpm install --frozen-lockfile` and `uv sync --frozen` twice each. This proves repeatable exact-checkout, locked/project-wrapper dependency preparation, readiness, and secret-free fixture behavior while keeping raw lifecycle execution confined to notebook/bootstrap acceptance; it is not counted as repository development/build evidence, which remains owned by the Developer lease/invoke path above.

## 18. V18 — single-source / single-artifact / xtask promotion discipline

Required oracle:

- `cargo xtask package` rejects a dirty/staged/untracked release source and remains the sole installable package entry point;
- canonical Git history is the source lineage; any machine worktree is only a materialization of the exact committed source;
- generated setup payloads and release metadata are derived outputs and never source authority;
- the final release sequence for this task is exactly one frozen clean commit -> `cargo xtask check` -> `cargo xtask package --target x86_64-unknown-linux-gnu` -> `cargo xtask verify-release --target x86_64-unknown-linux-gnu`;
- target-scoped packaging MUST NOT build, package, install, or mutate Mobile/ARM as a side effect;
- the exact verified x86_64 artifact is promoted in place to existing instance `developer` without rebuilding;
- release metadata records the exact source commit/tree, contract SHA-256, target, and artifact hashes;
- installed Runner/artifact hashes and `/version` must match that canonical release record.

Any ambiguity in source lineage or artifact provenance blocks release. A numerically higher version is never evidence that another lineage's changes are included.

## 19. V19 — in-place forward update and persistent-state preservation

Before updating a real existing instance, capture authoritative before-state. After update, verify:

- same instance identity, account/zone, slug, public/Runner origins, Worker identity, Tunnel name/ID and listener; current-schema updates keep the same instance-qualified service names, while the one-time legacy singleton→instance migration is allowed to replace only the superseded singleton service identity with the deterministic instance-qualified service identity;
- same stored credentials unless explicitly replaced;
- if the legacy service uses a host-managed Linux network namespace, schema v2 records its exact namespace and lifecycle unit, both new Runner and Tunnel execute inside it, and fresh installations continue to record no namespace;
- legacy/current-schema state may still contain `tunnel_protocol` for backward-compatible deserialization, but forward update MUST clear it, the replacement Tunnel service MUST contain no `TUNNEL_TRANSPORT_PROTOCOL` override, and cloudflared MUST use its native automatic transport selection;
- same Access application/policy identities where the architecture does not require an explicit migration;
- same Tunnel ID and DNS target;
- no global Runner-selection state is created or migrated; existing `RUNNERS` inventory remains setup-owned deployment state;
- same pre-existing `RUNNERS` entries/order except an explicitly specified current-schema migration;
- same `runtime.json` project registrations/working dirs, configured child MCP servers and enabled Skills, plus existing Developer learning state;
- representative repository file hashes unchanged;
- candidate `/version` and Worker release/contract identity are current;
- when an existing Linux network namespace is preserved, local `/version`, `server/discover`, and `tools/list` are probed inside that namespace so host-loopback relay state cannot masquerade as the candidate Runner;
- update target executed no build/compiler command;
- candidate artifact SHA equals the canonical XMCP release record;
- update is non-interactive: a missing/broken release-pinned prerequisite is repaired and revalidated without terminal input before credential/remote mutation;
- a second run of the same candidate is idempotent;
- an older release is rejected before mutation.

A separate acceptance fixture MUST cover setup-owned state-schema forward migration when such a migration exists. Runtime/protocol backward compatibility is not an acceptable way to satisfy this oracle.

## 20. Approval record

Historical release `19.0.0` is APPROVED. Package source commit `c8112a7455f5fd743e9a627e66d93c85dcc4d742` and tree `b4b39f4e1e7c46d9b656d899cf0c33045153daae` produced universal artifact SHA-256 `07a9da9189f57e836f75495de2ff3955059fdda885a734d5a9d1197b7503c6b2`; independent `cargo xtask verify-release` passed. The authoritative V19 check passed Runner tests 20/20 and Setup tests 19/19 plus clippy/static/source/product gates. The exact same artifact bytes were promoted without rebuild to XMCP and Developer. Both installations report release `19.0.0`, MCP `2026-07-28`, contract SHA-256 `a3d1f37109fdae270d3c69aff11225246ec9fb40bc1b4b86d983b2c9c3d5cdae`, and Linux Runner SHA-256 `2c7f1e40f7f327462c1f58a002f3023e1f4b0244c1a14efada862acffdda4af6`; both deployment verifiers passed and read back Access `168h` plus OAuth `15m/17520h`. Live acceptance additionally proved uniform tool annotations, machine-enforced planning transitions/finalization gating, and repository-scoped official memory with isolation/persistence. Developer preserves `xmcpdev` and explicitly persists `tunnel_protocol=http2` because that namespace has working TCP/HTTP2 but no working QUIC path.

Historical V19.0.0, V18.0.0 and V16.0.0 approvals remain historical evidence only and do not define the current release.
## 21. V20 — Access/OAuth continuity

Current source and deployed verification MUST prove the owner /authorize* Access boundary, the provider-backed OAuth resource audience and PKCE/registration metadata, and downstream service-credential Access. Provider-managed lifetimes MUST NOT be replaced with historical V19 constants. Deployment verification MUST read actual application configuration after reconciliation. Repository lease lifetime remains `none`; `server/discover`/`tools/list` cache metadata MUST NOT be interpreted as an authentication or repository-lease expiry.

## 22. V21 — fresh-session bootstrap and continuity boundaries

Required oracle:

1. MCP protocol state is stateless per 2026-07-28. A fresh client/chat must not depend on an earlier chat's hidden session, active Runner, cached lease, or server-side UI selection.
2. A fresh public client explicitly selects a registered Runner on pre-lease calls, obtains/looks up the project, opens the canonical repository, receives a Runner-bound lease, and performs a lease-bound invoke.
3. Reopening an already-live canonical repository on the same Runner returns that live lease rather than failing solely because a previous client/session exists.
4. Source/task/history continuity comes from the declared authorities (Git, Shrimp task state, Developer Learning, and durable managed-job state where applicable), not from a mandatory handoff file, model FinalTurn/SessionEnd event, watcher, daemon, replay database, or pre-commit freshness gate.
5. Changing or restarting the Runner may end ephemeral leases; it must not mutate Git/project/task/learning state merely to manufacture continuity.
6. Fresh-session deployed smoke MUST prove the new client negotiates MCP `2026-07-28`; a Runner still advertising an older revision is a deployment/version-skew failure.
7. Edge and installed Runner versions/contracts must be promoted coherently enough that a fresh connection cannot observe an unsupported protocol pair.


## Owner plan viewer and MCP browser entry acceptance

When explicitly requested, Playwright verifies production UI assets against an actual Runner: repository/archived plan/workstream selection, full task details and URL state, search/status/blocked filters, graph/list, keyboard and pointer pan/zoom/fit/focus/minimap, no horizontal overflow at320px, and updates caused through actual Shrimp tools. Returning from another tab must resume observations. Observation disconnects must retain the last snapshot and disclose paused status; reconnect must resume. Viewing plans must not open a lease or start planner children. File tests cover both atomic renames and Shrimp's actual direct write/close behavior, plus configuration-source change and cancellation.

MCP Inspector acceptance includes strict catalog, successful structured results and invalid-input structured error-schema conformance. Browser GET root navigation may redirect to /r; protocol GET must retain resource-auth behavior. Ordinary Python user-agent discovery must succeed while unauthenticated protocol calls stay401. Live provider rule readback proves host/path-scoped BIC exception with zone BIC/unrelated rules/token unchanged. Authenticated public acceptance requires real owner login; dashboard challenges remain OPEN and cannot be replaced by synthetic assertions/tokens.

## 23. Release requirements baseline and assurance controls (2026-10-27)

This section is the compact release-closure baseline for the current Windows product. It does not create a second task system: PRODUCT.md remains product intent, Shrimp remains task/DAG state, Git remains code/configuration history, and this document defines verification/closure policy.

The controls below operationalize the owner's required discipline using ISO/IEC/IEEE 29148:2018 requirements-engineering principles, ISO/IEC/IEEE 15288:2023 life-cycle context, IEEE 1012-2024 V&V, ISO/IEC/IEEE 15026-2:2022 assurance-case structure, NASA requirements/product-verification guidance, and Automotive SPICE 4.0's distinction between traceability and consistency. They are project controls, not a claim of standards certification.

### 23.1 Release requirements baseline

| ID | Release requirement / intended end state | Product source | Primary implementation / closure tasks | Required closure level |
| --- | --- | --- | --- | --- |
| RLS-01 | One signed DeveloperSetup.exe installs v7 to an owner-selected Windows path, launches without a development toolchain, supports safe v7 forward update/uninstall, and preserves permanent side-by-side identity/state isolation from the existing Developer. | PRODUCT Platform/Operating Context/Components | Phase12, SETUP1, T6 | signed artifact + installed/fresh-machine |
| RLS-02 | Desktop and Online are one product using the same shared ui/ and information architecture. Workspace/repository is the primary navigation object; active work belongs to it; infrastructure controls are secondary. Wide/narrow layouts remain coherent and native-only Desktop actions are progressive enhancements, not a second UI. | PRODUCT Platform, Brand Commitments, Active work/repository context | P4, P7, T6 | installed Desktop + authenticated Online UI |
| RLS-03 | First-run setup is a continuous resumable journey that appears before normal Home when setup is incomplete; normal product navigation is hidden/inert during setup/recovery; local owner-control availability does not complete onboarding; final Ready requires the required public model-connectivity path to be configured/verified; close/reopen/reboot resumes correctly. | PRODUCT Operating Context/Product-state boundaries/WSL recovery | P1B, SETUP1, P7, T6 | installed black-box + readiness/failure-recovery interface |
| RLS-04 | Windows-canonical repository root, GitHub metadata catalog, filter/multi-select clone, idempotent reuse, auto-registration, Browse-first existing Git registration, explicit non-Git initialize-and-register, and exact Git-root validation work end to end. Add/Browse/Clone are first-class visible workspace actions and are never buried in generic collapsed management UI. | PRODUCT Paths/Repository workspace and GitHub | REPO1, P1, P7 | installed UI + Git/filesystem |
| RLS-05 | Native Windows/PowerShell and selected WSL2 execution are owner-selectable per repository, use one persisted authority, preserve running-job semantics, and do not create hidden repository mirrors or destructive WSL side effects. | PRODUCT Execution environment/WSL/Paths | Phases 4-5, P7, T6 | installed UI + representative execution interfaces |
| RLS-06 | All owner-managed tokens have one canonical owner-facing credential authority. Legacy GitHub plus ordered Cloudflare profiles migrate/persist. In authenticated owner UI every stored token value is continuously visible in full clear text by default, editable and copyable, with no password masking or Reveal/Hide ceremony; duplicate token-entry/management surfaces are forbidden. | PRODUCT Repository/GitHub, Remote access, Authority boundaries | T2, P2, P7 | installed owner UI + secure-store continuity + negative propagation checks |
| RLS-07 | Core vs component boundaries are correct; the signed online Marketplace refreshes its catalog, acquires exact verified component releases from catalog-declared HTTPS distribution sources with official upstream provenance, reuses exact cache/offline fallback, and supports install/update/repair/remove without reinstalling Developer. Required provider families remain present and healthy, Browser participates in the same lifecycle, language support is installable by pack, and no production capability is silently lost. | PRODUCT Components/Capabilities | COMP1, P3A, P3B, P7, T6 | source contracts + signed package/component receipts + fresh-Windows Marketplace flow + live provider calls |
| RLS-08 | Persistent owner-visible health distinguishes local owner-control availability from model-operational readiness and separately identifies Agent/host, Runner, network/proxy, Tunnel, Edge/Worker, auth/public-MCP, runtime and setup layers. Local-control-only is setup/recovery or degraded, never overall Ready; proxy failure is not a generic fetch error. | PRODUCT Product-state boundaries/Remote access | Phase7, T3, P5, P7 | installed UI + injected failure/interface evidence |
| RLS-09 | Usage/limits and provider quota/status are first-class discoverable owner information without duplicating telemetry or exposing secrets. | PRODUCT purpose/owner observability | P6, P7 | installed UI + data-authority inspection |
| RLS-10 | The Cloudflare Edge/Tunnel plane is required for current v7 model connectivity. Profile/account/zone/tunnel discovery/reuse/create is safe and explicit; foreign resources are never silently taken over; the isolated Preview proves its own Edge/Worker -> Tunnel -> Runner public path; shipped/used cloudflared satisfies the current security floor, currently >= 2026.10.2 pending re-check at execution. | PRODUCT Remote access; owner security notice | Phase6, P6S, P7, T6 | pinned source/component + isolated live Tunnel/public-MCP |
| RLS-11 | Semantic sessions, Activity continuity, durable/deferred work, reconnect behavior and host completion signaling remain coherent; transport/auth/data-contract failures stay distinct and last-good Activity is preserved. | PRODUCT Active work/Activity reliability | MCP1-3, OBS1-3, EXEC1, EVT1, LIVE1, P7, T6 | interface/e2e + installed UI |
| RLS-12 | MCP/provider authority is Runner-global, lazy/failure-isolated, context is supplied only when needed, Octofs is the sole approved model file authority, terminal is PTY-only, and normal command authority remains Developer shell/host_job. | PRODUCT Capabilities/Authority boundaries | MCP2/4, CAP2, P3, P7 | capability inventory + representative live calls |
| RLS-13 | Credential, identity, component provenance and release supply-chain boundaries are preserved: owner-managed token values are intentionally plain in authenticated owner UI, but never propagate to URLs, CLI arguments, logs, Activity, model context or non-owner surfaces; components are pinned/integrity-checked, release is signed, and remote resources are never silently taken over. | PRODUCT Repository/GitHub, Components, Remote access, Authority boundaries | T2/T4/T5, P2, P6S, P7, T6 | owner-UI positive display + negative propagation inspection + signed/config-bound evidence |
| RLS-14 | v7 is developed, accepted, and retained as a permanently independent side-by-side Developer/MCP with package/version `Developer.V7`/`7.0.0`, state/Runner slug `mcp`, independent Worker/Tunnel/state, public MCP/owner origin `https://mcp.7x0.ir`, and Runner origin `https://runner-mcp.7x0.ir`. The existing Developer `mcp-dev` and all of its install/state/Worker/Tunnel/origins remain intact and usable; no v7 release or uninstall path may replace/remove them. | PRODUCT one-product/two-surfaces + Remote access + owner safety boundary | V7-FINAL-CUT | deployed/live side-by-side isolation evidence |
| RLS-15 | The Windows release preserves the future Ubuntu portability seam without expanding current scope into a .deb release. | PRODUCT Platform Portability Contract | PORT1, T6 regression review | architecture/static + no Windows regression |
| RLS-16 | Shared UI meets the relevant WCAG 2.2 AA target and Windows accessibility conventions for keyboard/focus/labels/contrast/layout while remaining responsive. Accessibility is checked on representative dense/product states, not inferred from a sparse fallback screen or Lighthouse score alone. | PRODUCT Accessibility & Inclusion | P4, P7 | rendered matrix + installed UI inspection/demonstration |
| RLS-17 | Every release claim is configuration-bound to the exact source commit/tree, contract/catalog revisions, artifact hashes/version/signature, installed location/identity, relevant runtime/provider versions and test environment; stale evidence cannot close a changed boundary. | PRODUCT Authority boundaries + VERIFICATION V18/V19 | every remaining task; final T6 | configuration/revision-bound evidence |
| RLS-18 | The owner has one stable Online SPA at the public origin (`/r`) regardless of Runner/lease; `/r/<runner-slug>` remains transport only. A GitHub-backed workspace can be handed from one operational Runner/machine to another only through immutable-lease replacement plus loss-averse Git continuity preflight/target sync. Automatic clone/fetch/ff-only pull is allowed; dirty/ahead/diverged/unverified-source states block or require explicit confirmation, and no silent commit/push/reset/merge/rebase occurs. | PRODUCT Multi-machine repository continuity + Remote access | P1C, P6S, P7, T6 | two-Runner Git handoff + public routing + installed UI/model evidence |
| RLS-19 | Architecture/change continuity: v7 preserves the current Developer Model/Host -> public Edge/Worker -> Cloudflare Tunnel -> Runner -> immutable lease/workspace/tools architecture while retaining the current cumulative v7 implementation and every owner-approved improvement. Windows migration changes platform integration/lifecycle rather than replacing the architecture. Architecture re-baselining never authorizes source rewind, wholesale reimplementation or deletion of useful v7 work; only demonstrated contradictions are corrected. Local owner-control availability cannot substitute for required public model-connectivity readiness. | PRODUCT v7 Architecture Continuity and Change Boundary; ARCHITECTURE Windows target | P1B, P5, P6S, P7, SETUP1, Phase12, T6 | architecture/static consistency + final public end-to-end evidence |

### 23.2 Mandatory controls

**STD-REQ-01 — Bidirectional traceability.** Every release-critical task must identify its RLS-* parent obligation(s), and every RLS-* obligation must trace to implementation task(s) and closure evidence. Orphan requirements/tasks are not silently accepted.

**STD-REQ-02 — Complete flow-down.** A set of child tasks/requirements closes a parent only when their combined content fully addresses the parent requirement. A link alone is insufficient. Any uncovered remainder stays explicitly OPEN.

**STD-REQ-03 — Consistency.** Traceability and semantic consistency are separate checks. Before closure, compare the requirement, architecture/design, contract/configuration, implementation behavior and verification oracle for contradiction. A linked but contradictory artifact fails closure.

**STD-REQ-04 — Requirements validation.** Before implementation/closure, validate each release-critical requirement against owner intent and intended use, including material negative/failure cases. Do not validate only that the chosen implementation matches itself.

**STD-VV-01 — Explicit V&V method.** Choose the smallest adequate method for each claim: inspection/analysis, unit/contract test, component test, package verification, installed demonstration, interface/end-to-end test, or fresh-machine/release acceptance.

**STD-VV-02 — Correct verification level and interfaces.** Evidence cannot close a claim above its level. User-visible claims require installed UI evidence. Package/deployment claims require the exact built/installed artifact. An A-to-B interface claim requires an A-to-B observation; separate proof of A and B is insufficient.

**STD-VV-03 — Evidence-based closure.** A task/release requirement closes only with objective evidence of compliance, or an explicit owner-approved waiver/deviation, and all material discrepancy/nonconformance items for that scope are closed or explicitly deferred under STD-CHG-01.

**STD-CHG-01 — Controlled change/deferral.** Any change, deletion, weakening, supersession or deferral of a baselined RLS-* obligation must state affected IDs, rationale, impact on dependent tasks/tests/evidence, and owner approval when it changes product intent. Deferral is not completion.

**STD-ASSUR-01 — Assurance-case closure.** Final T6 closure must provide a compact auditable claim -> argument -> evidence -> context/configuration index for every RLS-* requirement. It may reuse the traceability/evidence matrix; do not build a second assurance tool or duplicate database. ISO/IEC/IEEE 15026-2 structure informs the record but does not replace V&V evidence.

**STD-CFG-01 — Configuration/revision binding.** Evidence records must identify the exact configuration they prove. At minimum when applicable: source commit/tree, relevant contract/catalog revision, artifact hash and signature/version, installed identity/path, provider/component versions, environment/target, and live endpoint/Runner identity. A change that can affect the observed claim invalidates/requires re-checking that evidence; unrelated changes do not force rerunning it.

### 23.3 Efficiency rule — rigorous without ceremony inflation

This is local project policy, not an attributed standards requirement:

- use the narrowest falsifiable verification first;
- reuse existing evidence only when STD-CFG-01 shows the proven boundary is unchanged;
- do not rerun broad suites/builds merely because another task started;
- batch independent focused checks when practical;
- build/package/install only at a coherent milestone or when a source/configuration change invalidates package evidence;
- after source freeze, prefer one final signed build and promote/test those exact bytes; rebuild only after a defect requires a source/configuration change;
- use representative interface calls instead of exhaustive duplicate permutations unless risk/evidence shows a broader matrix is needed;
- an implementation-slice task may close on source/component evidence when its own criteria explicitly delegate installed/live RLS closure to P7/T6; this is staged V&V, not a waiver or claim that the parent RLS is closed;
- mandatory onboarding/full-authority reading is once per new Codex session or when the authority/hash changes; after that, fetch the current task plus only changed/relevant authority sections instead of repeatedly listing all tasks or rereading completed history;
- UI coverage is risk-based/pairwise rather than a Cartesian product: every required state and viewport must be covered, but light/dark, keyboard/focus, Desktop/Online and failure variants are combined across representative high-risk states unless a defect requires expansion;
- classify families of negative cases with focused unit/component tests, then prove the real cross-boundary path with one representative negative case per materially different interface; do not replay every equivalent classifier case through full installed/live E2E;
- artifact milestones for the remaining SETUP1 work are explicit: P1/P1B may use installed signed Preview evidence because their defects are installed/setup-specific; P1C-P6 do not build/sign/install merely for task closure; P6S creates the next coherent signed isolated v7 Preview after those source slices; P7 reuses those exact bytes if unchanged; T6 reuses the P7 artifact when still configuration-valid and rebuilds only when source/release metadata/artifact content actually changes;
- keep command/log output bounded: write verbose build/test logs to files and inspect summaries/errors rather than feeding entire logs back into the agent context;
- completed historical tasks are not reopened wholesale: final assurance samples/revalidates only release-critical claims whose configuration or evidence is stale, contradicted, or incomplete.

### 23.4 Final closure rule

No SETUP1, P7, T6 or release-ready claim may be made while any of the following is true:

1. an RLS-* requirement has no implementation/verification trace;
2. flow-down does not fully address a parent;
3. requirement/design/contract/implementation/test are materially inconsistent;
4. an installed/interface claim is supported only by lower-level evidence;
5. a material discrepancy is open without an explicit owner-approved deferral/waiver;
6. evidence is bound to a different source/artifact/deployment configuration;
7. the final assurance index has an unsupported claim;
8. the Cloudflare security floor or another known security release blocker remains unmet.

SACM machine representation is deliberately NOT introduced in this release. If a later phase needs machine-readable assurance cases, re-check OMG status then; as of 2026-10-27 SACM 2.3 is formal and 2.4 is beta.
