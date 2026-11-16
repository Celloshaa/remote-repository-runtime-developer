# PERF-R1 — Systemic model-throughput, MCP core & Edge architecture audit

**Date:** 2026-11-16  
**Status:** Accepted research decision  
**Scope:** Post-PERF-R0 measurement and architecture decision only. No production rewrite, release build, package, install, or alternate runtime was performed in this phase.

## 1. Decision

Keep the Rust Runner/core and refactor it incrementally.

Do **not** rewrite the Developer core in Java/JVM, Go, .NET, TypeScript/Node, or another runtime on the current evidence. The measured residual bottlenecks are not Rust CPU bottlenecks. They are primarily:

1. lazy child-provider cold start / discovery,
2. downstream child-call tail latency near the current 30 s child timeout,
3. MCP 2026-07-28 Edge routing/streaming completeness gaps,
4. a public round-trip floor visible even for trivial native/file calls,
5. a single-generation kill-first core update lifecycle.

The first implementation step should rebase the current patched `rmcp 3.5.0` integration onto current upstream `rmcp 3.6.x` (or the exact latest compatible stable release at implementation time), then retain only local protocol deltas that upstream still does not provide.

The current Cloudflare Worker/Tunnel architecture remains thin and stateless. Do not move repository state, task state, provider state, queues, leases, or semantic history into Edge.

Zero-downtime core updates should reuse the existing candidate staging, `startup.json` authority, Desktop/SCM process ownership and post-cutover drain. The missing capability is **generation-aware live handoff**, not another updater.

## 2. Optimization objective

Primary objective:

> Maximize correct model work completed per wall-clock minute while preserving failure visibility, task/cancellation correctness, repository ownership safety, credential isolation and the single-authority architecture.

This deliberately rejects microbenchmark wins that do not reduce end-to-end model/tool latency or that add retry loops, hidden caches, duplicate schedulers, alternate transports or semantic state copies.

## 3. Baseline carried from PERF-R0

PERF-R0 removed the verified ~125 s/524 serving-path incident:

- routine connection health no longer runs deep `/execution` diagnostics,
- owner-change publication is domain precise,
- provider initialization is shared single-flight,
- slow component preparation is outside the global transition writer,
- persisted Cloudflare telemetry after the fix showed no 524 / >=100 s events.

PERF-R1 did not reproduce the old incident.

## 4. Benchmark method

Measurements were taken through the real installed Developer public path on Runner `arsha`, using the current repository and current Cloudflare Worker/Tunnel.

No synthetic load generator, release build, package install, provider reinstall or alternate transport was introduced.

Small-sample p99 values are intentionally not claimed when the sample does not support them.

## 5. Benchmark matrix

| Surface | Sample | Result | Interpretation |
|---|---:|---:|---|
| GitNexus lazy discovery, cold | 1 | **18.797 s** | Dominant one-time provider startup cost |
| GitNexus discovery, immediate warm repeat | 1 | **3.376 s** | Cold-start penalty is material |
| Native exact `discover_tools` warm | 12 | min 0.537 s, p50 **0.797 s**, p95 **1.537 s** | Public/Runner round-trip floor exists before child work |
| Octofs tiny warm read | 12 | min 0.575 s, p50 **0.835 s**, p95 **1.473 s** | File-provider logic adds little above round-trip floor |
| GitNexus bounded warm query | 8 | min 0.670 s, p50 **0.903 s**, max/p95 2.973 s | Warm provider path is generally sub-3 s; n too small for p99 |
| 5 concurrent warm GitNexus queries | 5 | **1.605 s total**, 5/5 success | No 5x FIFO serialization |
| 5 GitNexus + 5 Octofs concurrent | 10 | **1.951 s total**, 10/10 success | No 10x global provider serialization |
| Managed execution: start 500 ms job | 1 | start RTT **0.999 s**, terminal **2.132 s** | Durable job control is not dominant |
| Managed execution: start then stop 10 s sleep | 1 | start 0.741 s, stop RTT 1.094 s, terminal **2.618 s** | Cancellation is asynchronous/cooperative but bounded |
| Cloudflare `open_repository` | 56 | p50 **0.412 s**, p95 **1.245 s**, p99/max 1.812 s | Repository open transport is healthy |
| Cloudflare `connection-machine` | 136 | p50 **0.343 s**, p95 **1.097 s**, p99 1.606 s, max 1.826 s | PERF-R0 health path remains healthy |
| Cloudflare `invoke` | 296 (295 timed) | p50 **0.585 s**, p95 **11.239 s**, p99 **30.394 s**, max 30.822 s | Residual tail is downstream/tool work |
| Cloudflare 524 / >=100 s | 500-event window | **0 / 0** | Old incident remains closed |

For long `invoke` events the Worker CPU was only ~1–16 ms while wall time was 10–30 s. This excludes Worker CPU as the primary cause of the remaining tail.

## 6. Critical path

### 6.1 Normal public tool call

```
model/host
  -> Cloudflare Worker auth + header routing
  -> Tunnel
  -> Runner HTTP
  -> native invoke / lease execution permit
  -> provider ensure/start if needed
  -> child MCP call
  -> child result
  -> Runner result
  -> Edge response / bounded Activity receipt
  -> host
```

Current important bounds:

- Edge downstream request timeout: **40 s**.
- Runner `child_call_timeout_secs`: **30 s**.
- The same child-call timeout is currently also used around provider cold initialization.
- Child Task polling defaults to 2 s and honors downstream `pollInterval`, clamped to 250 ms–30 s.

The observed `invoke` p99 near 30 s is strongly correlated with the configured child-call bound, but telemetry alone does **not** prove every ~30 s event is a timeout. Follow-up instrumentation must attribute spawn/discovery/tool-call/task-poll phases explicitly before changing defaults.

### 6.2 Provider startup

PERF-R0 already changed provider state to short state transitions plus shared `ProviderStart` completion. Exactly one caller performs `start_child/tools-list` outside the state lock and concurrent callers await the same flight.

The remaining problem is not serialization; it is the cost inside the single flight. GitNexus cold discovery measured ~18.8 s.

### 6.3 Tasks

Runner supports child Task bridging:

- initial immediate `tasks/get`,
- persisted bridge state,
- bounded polling,
- `tasks/update`,
- cooperative `tasks/cancel`,
- `manage_execution bridge:...` continuation.

The bridge intentionally marks downstream child Tasks interrupted on Runner restart rather than replaying them. That is correct fail-closed behavior but matters for zero-downtime generation drain.

## 7. Protocol-completeness audit

### 7.1 Current Rust SDK position

Repository authority currently pins `rmcp = 3.5.0` and patches it from `patches/rmcp-3.5.0` because the repository needed additional 2026-07-28 Task/subscription behavior.

Current official upstream evidence checked on 2026-11-16:

- Rust RMCP is an official SDK implementing stable MCP 2026-07-28.
- Its date-versioned 2026-07-28 client/server conformance is reported 100%.
- `rmcp-v3.6.0` was released 2026-10-20 and adds, among other things, cancellation of abandoned client calls and additional 2026-07-28 fixes.
- Tasks are an extension and must still be audited separately from date-versioned core conformance.

Therefore the local 3.5.0 fork should not be treated as permanent architecture. Rebase/diff against current stable upstream first; keep only demonstrably missing deltas.

### 7.2 Verified Edge gaps

Two real protocol gaps remain in current Edge routing:

1. **Direct Task methods are not Runner-routed.**  
   `routePublicMcp` only Runner-routes selected `tools/call` operations. Other methods fall through to Control MCP. A correctly headed `tasks/get` request therefore produced 404 instead of being forwarded to the Runner owning the task.

2. **Generic Runner forwarding buffers response bodies.**  
   `forward()` executes `await downstream.arrayBuffer()` before returning. This is correct for finite JSON responses but breaks transport-neutral long-lived `subscriptions/listen` streaming because the Edge does not return the stream until it closes.

Existing mixed Edge tests also include stale 2026-07-28 fixtures that omit required per-request `_meta`; those failures must be corrected as test fixtures, not converted into compatibility behavior.

The protocol follow-up must:

- route `tasks/get`, `tasks/update`, `tasks/cancel` by standard headers and task affinity,
- route `subscriptions/listen` to the selected/owning Runner,
- preserve SSE/body streaming without Edge buffering,
- keep finite JSON Activity receipt evidence without forcing stream buffering,
- keep Edge stateless and avoid parsing Runner business payloads for routing when standard headers suffice.

## 8. Cloudflare / Edge decision

Keep the current thin Edge model.

Evidence:

- routine health is fast after PERF-R0,
- no 524 / >=100 s event remained in the measured window,
- Worker CPU is tiny during long invokes,
- connection health no longer calls `/execution`,
- deep Cloudflare/tunnel diagnostics remain explicit,
- business state remains Runner-authoritative.

Do not add Durable Objects, KV, D1, R2, an Edge queue, a semantic cache, or a second task router to solve measured Runner/provider latency.

The Edge changes justified by PERF-R1 are protocol correctness and streaming, not state migration.

## 9. Keep / refactor / replace comparison

Scores are a decision heuristic from 1 (poor) to 5 (strong), not cross-language performance benchmarks. Alternative-runtime performance is intentionally neutral where it was not measured.

Weights:

- MCP 2026-07-28 + Tasks/subscription readiness: 20%
- fit to measured latency problem: 20%
- migration/correctness risk: 20%
- Windows lifecycle/security/credential integration: 15%
- deployment/operational footprint: 10%
- concurrency/cancellation model: 10%
- ecosystem/maintainability: 5%

| Option | Protocol | Measured fit | Migration safety | Windows fit | Ops | Concurrency | Maintainability | Weighted decision |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Keep Rust + upstream rebase/refactor** | 5 | 4 | 5 | 5 | 5 | 5 | 4 | **4.70 / 5** |
| C#/.NET rewrite | 5 | 3 | 1 | 5 | 4 | 4 | 4 | **3.35 / 5** |
| Go rewrite | 5 | 3 | 1 | 3 | 5 | 5 | 4 | **3.25 / 5** |
| TypeScript/Node rewrite | 5 | 3 | 1 | 3 | 2 | 4 | 5 | **2.95 / 5** |
| Java/JVM rewrite now | 2 | 3 | 1 | 3 | 2 | 4 | 4 | **2.35 / 5** |

### External SDK state checked 2026-11-16

- **Rust:** stable 2026-07-28, official Tier-1, current stable 3.6.0; best match to existing code and measured problem.
- **Go:** official SDK v1.7+ supports 2026-07-28; v1.8 hardens transport lifecycle. Credible technical alternative, but no measured Developer-specific benefit offsets a full rewrite.
- **C#/.NET:** v2.0 is aligned with 2026-07-28 and has a dedicated Tasks extension package. Strong Windows integration, but replacing the existing Rust core adds migration risk without evidence of throughput gain.
- **TypeScript:** v2 stable implements 2026-07-28. Strong SDK velocity, but moving the native Runner to Node adds runtime/deployment migration and has no measured benefit for the current bottlenecks.
- **Java/JVM:** latest stable line remains on the older revision; 2026-07-28 modern support is still milestone/preview and the published modern server preview explicitly lacks modern client, Tasks and custom standard-header support. It is not a complete replacement candidate for Developer today.

### Decision consequence

A rewrite would spend engineering time replacing working Windows process control, DPAPI/credential boundaries, filesystem authority, component lifecycle, lease safety and existing MCP integration while leaving the measured child-provider and public transport costs largely untouched.

A Rust refactor can attack the measured bottlenecks directly and incrementally.

## 10. Zero-downtime core update ADR

### 10.1 Existing authority to preserve

The current release path already has the right staging skeleton:

1. candidate is installed side-by-side,
2. `desktop-readiness` runs before activation,
3. `desktop-bootstrap` atomically updates `startup.json`,
4. startup authority can roll back,
5. installer does not close applications during staging,
6. only after cutover does `Drain-DeveloperForUpdate.ps1` drain exact old Developer/Runner executables,
7. force termination is a bounded post-cutover fallback.

Do not replace this updater.

### 10.2 Current zero-downtime blockers

- `AgentProcessHost.EnsureStarted` is kill-first: it calls `ShutdownOwnedAgent` before starting the configured Runner.
- one Runner generation owns the canonical listener,
- live leases are process-local and deliberately disappear on Runner restart,
- lease grammar is frozen as `<windows-user>:<uuid-v4>`; generation cannot be embedded without breaking the contract,
- bridged downstream MCP Tasks are deliberately failed after Runner restart rather than replayed.

### 10.3 Proposed minimal architecture

Introduce **generation-aware hosting at the existing Desktop/SCM ownership boundary**, not a new semantic supervisor.

The host owns:

- the stable canonical local listener used by Tunnel/Desktop,
- a current active generation pointer,
- child Runner generation processes bound to private generation-specific loopback endpoints,
- an **ephemeral affinity table** mapping opaque live lease/task handles to the generation that issued them.

The affinity table is transport routing metadata only:

- it contains no repository content, task result, prompt, semantic history or credential material,
- it is not persisted as a second authority,
- it exists only while overlapping generations are alive,
- the owning Runner remains the sole authority for lease/task semantics.

### 10.4 Cutover algorithm

1. Stage candidate exactly as today.
2. Launch candidate on a private generation endpoint while old generation continues serving.
3. Candidate performs readiness: config/resource validation, loopback MCP protocol probe, provider-independent core readiness.
4. If readiness fails: terminate candidate; old generation remains active; do not touch startup authority.
5. Atomically commit `startup.json` candidate authority.
6. Flip host **new-work generation** to candidate.
7. New pre-lease/open requests go to candidate.
8. Requests carrying an old live lease or old Task handle stay affinity-routed to old generation.
9. Existing in-flight old requests finish on old generation.
10. Old generation enters drain mode: no new repository opens; existing lease/task/job continuations remain accepted.
11. When old foreground work + durable jobs + affinity handles reach zero, close it gracefully.
12. If drain exceeds the existing bounded policy, surface the blocker; force termination remains the existing explicit last resort, never an invisible retry.
13. After old exits, remove its ephemeral affinity entries.

### 10.5 Rollback

- Before step 6: rollback is trivial; candidate never receives new work.
- After step 6 but before candidate owns durable work: flip new-work pointer back to old and restore startup authority.
- Once candidate owns new durable work, do not silently rollback by replaying or duplicating that work. Surface an explicit failed cutover/recovery state and preserve both generations until safe resolution.

### 10.6 Service mode

The same generation model must work when SCM is the process owner. Desktop mode may implement the host in the visible Desktop process; service mode must implement the equivalent ownership inside the SCM-controlled host boundary. The semantic Runner core remains the same.

### 10.7 Acceptance

A zero-downtime implementation is accepted only if focused tests prove:

- candidate can become ready while old core serves,
- an in-flight old call is not dropped at cutover,
- an old lease continues on old generation,
- a new repository open after cutover goes to candidate,
- Task/subscription affinity remains correct,
- failed candidate readiness leaves old generation untouched,
- drain never replays or duplicates work,
- no semantic registry/store is introduced,
- existing startup authority, signature/hash checks and exact-process drain safety remain intact.

## 11. Ranked residual bottlenecks

1. **P0 — MCP Task/subscription Edge correctness:** direct Task methods are misrouted; streaming is buffered.
2. **P1 — child-provider cold start:** measured GitNexus cold discovery ~18.8 s.
3. **P1 — 30 s child-call/startup timeout coupling:** public invoke p99 ~30.4 s; startup and normal child call share one policy.
4. **P1 — single-generation update lifecycle:** candidate staging is safe, live core cutover is not zero-downtime.
5. **P2 — public round-trip floor:** trivial native/file calls p50 ~0.8 s. Attribute further before optimization; do not assume Worker CPU.
6. **P3 — managed execution control overhead:** ~1 s command RTT exists but durable jobs/cancellation are bounded and are not a dominant stall.

## 12. Follow-up implementation sequence

Use one simple critical path; no parallel architecture:

1. **PERF-R2 — MCP 2026 protocol/Edge correctness + rmcp upstream rebase**
2. **PERF-R3 — provider cold-start and tail-latency attribution/optimization**
3. **PERF-R4 — zero-downtime core generation handoff**

After PERF-R4, resume R7C/R7D. Keep **R7E as the one canonical broad build/package/install gate**; do not create a duplicate PERF release gate.

## 13. Evidence provenance

Repository evidence:

- `runner/src/runtime.rs` — provider single-flight, child Tasks, child timeout use
- `runner/src/runtime_config.rs` — task/child timeout policy
- `runner/src/native.rs` — managed execution, bridged Task update/cancel
- `runner/src/task_bridge.rs` — external Task IDs and restart behavior
- `runner/src/lease.rs` — process-local leases and frozen lease grammar
- `edge/src/routing.ts` — routing, 40 s downstream timeout, response buffering
- `runner/src/agent_lifecycle.rs` — current restart blockers
- `desktop/Developer.Desktop/AgentProcessHost.cs` — Desktop-owned single-generation Agent
- `desktop/Developer.Desktop/DesktopLifecycle.cs` — exact-process kill behavior
- `desktop/packaging/Activate-DeveloperRelease.ps1` — candidate/startup authority activation and rollback
- `desktop/packaging/Drain-DeveloperForUpdate.ps1` — bounded post-cutover drain
- persisted Cloudflare Worker/Tunnel telemetry via Developer `get_logs`

External evidence checked 2026-11-16:

- official `modelcontextprotocol/rust-sdk` README, roadmap and `rmcp-v3.6.0` release notes,
- official MCP 2026-07-28 specification/conformance materials,
- official Go SDK compatibility/releases,
- official C# SDK v2 / Tasks documentation,
- official TypeScript SDK v2 documentation,
- official Java SDK releases/roadmap.

## 14. Non-decisions

PERF-R1 does **not** authorize:

- a Java/JVM, Go, .NET or Node core rewrite,
- eager startup of every child provider,
- a new semantic cache,
- a second task scheduler,
- an Edge state store,
- retry loops that hide failures,
- replay of interrupted work after core failure,
- a second broad build/install gate.
