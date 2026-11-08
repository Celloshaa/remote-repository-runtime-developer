# HANDOFF_CURRENT_2026-11-08 — Finalize Developer V8 8.0.3

## Authority
Continue only from the current repository state.

Canonical repo:
`D:\Developer\Repositories\p3b-v7`

Use:
- **DeveloperV7 only** unless the owner explicitly changes that.
- Runner/project: `mcp` / `p3b-v7-finalfix`.
- Shrimp is task-state authority.

Current Shrimp task:
- ID: `af26a6e3-8c99-4356-b8eb-5bf4d75cf79f`
- Name: **Final V8 8.0.3 — Cloudflare, optimization/resilience and release**
- Status: `in_progress`

## Current source state
Branch: `main`

Starting HEAD for this final 8.0.3 work:
- `9f3e0cfc3d05bd71d001e295d63414021ba45f46`
- `feat: finalize v8 owner experience`

Release identity is synchronized to **8.0.3** across Cargo/package/contract/generated mirrors.

The final 8.0.3 signed build has **not** started yet.

## Completed Gate 1 — Cloudflare accounts and network UX
The frozen owner plan is implemented:

- Setup and Tokens & proxy reuse one `CloudflareAccountsPanel`; no duplicate credential form.
- Each Cloudflare entry is one Account ID + API token pair.
- Exactly one Primary:
  - backs active Developer Worker/Tunnel remote access,
  - is also Workers AI primary.
- Remaining entries are ordered Workers AI fallbacks.
- Entries support add/edit/remove/Make primary.
- Primary replacement reuses the existing verify/preview/provision/activate flow.
- Previous Primary remains authoritative until successful activation.
- Successful promotion retains the previous Primary as fallback until explicitly removed.
- Failed promotion restores the previous Workers AI settings and existing remote-access rollback remains authoritative.
- Tokens remain in protected credential storage; Account IDs remain in the existing non-secret Workers AI settings authority.
- Connection has no duplicate Account ID/token editor.
- Workers AI has no duplicate Account ID/token editor.

Network:
- Existing `NetworkProxyPanel` remains the single Setup/Settings network editor.
- Tunnel protocol is owner-selectable: Auto / HTTP2 / QUIC.
- Manual proxy rejects QUIC and Auto resolves to HTTP2.
- cloudflared internal lifecycle/security flags remain product-managed.

Focused verification passed:
- UI TypeScript.
- UX product-alignment tests.
- rustfmt.
- Primary/Fallback/Vault promotion test.
- Tunnel protocol test.
- Desktop Release compile.

## Completed Gate 2 — optimization/resilience audit
The full codebase was audited across dependency graph, Rust Runner, Activity/continuity, Desktop/WebView transport, UI lifecycle, Edge/Worker, managed execution, files/logs, network and process ownership.

Evidence-backed changes retained:

1. **HTTP dependency convergence**
   - Removed duplicate reqwest 0.12/0.13 generations.
   - Workspace/Runner/Setup/rmcp now converge on reqwest 0.13.5 where applicable.
   - `cargo tree -d` no longer reports duplicate reqwest.
   - Runner + Setup compile passed.

2. **Activity journal memory**
   - `journal_records` now parses JSONL with BufReader line-by-line instead of `read_to_end`.
   - Incomplete-tail quarantine/truncation and corruption semantics are preserved.
   - Owner snapshot no longer parses the same journal twice.
   - Continuity keeps `max_observed_sequence` instead of retaining historical `Vec<Span>` for every session.
   - Full-fidelity journal remains on disk.
   - All journal recovery and revision-pinned continuity tests pass.

3. **Desktop bridge lifecycle**
   - Page teardown best-effort unsubscribes activity/owner streams before clearing local maps.
   - Pending bridge requests are rejected/cleared on page teardown.
   - No arbitrary deadline was added to legitimate long-running Desktop operations.

4. **Desktop response buffering / live streams**
   - Finite owner responses use `ResponseHeadersRead` and one MemoryStream instead of ResponseContentRead + byte[] + another WinRT copy.
   - LocalOwnerTransport explicitly rejects `text/event-stream`; live streams must use the dedicated trusted streaming bridge.
   - Regression tests enforce this boundary.

5. **Owner body bounds**
   - Workers AI and Activity settings PUT routes now reuse the existing `OWNER_CAPABILITY_BODY_LIMIT` instead of unbounded `collect()`.
   - Integration test verifies oversized requests return 413.

Items audited and intentionally left unchanged because they were already bounded/correct:
- retrieval cache has stable scopes and no revision-key growth;
- UI timers/listeners have cleanup;
- Edge routes stream and bounded key cache is replaced rather than accumulated;
- managed execution output is disk-backed and chunked;
- Desktop diagnostic logs are small;
- Activity payloads have session/workspace lifecycle cleanup;
- fixed local stream reconnect interval was not slowed without evidence;
- current V8 Agent-owned cloudflared already uses kill-on-close child ownership.

## Root cause evidence for the earlier host exhaustion
Windows Resource-Exhaustion Event 2004 showed legacy V7 `Developer.Desktop.exe` consuming about **16.6 GB committed virtual memory** during the earlier incident.

The Rust validation process was not the dominant consumer; repository-runner test compilation measured about **1.5 GB Private Bytes**. When Windows had only about 1.05 GB free commit, rustc became the final allocation failure.

Current validation discipline:
- heavy Rust checks run serially;
- reuse warm target cache;
- check Windows commit headroom before heavy validation;
- do not stop V7/V8 runtime merely to free memory.

Legacy V7 also has an old orphan cloudflared from its older lifecycle implementation. Do not kill or mutate it under this task. Current V8 cloudflared child ownership already prevents that orphan class.

## Broad verification — PASSED
Engineering evidence checker:
- `verify_engineering` passed for a **source** claim.
- Package/deployment/live claims remain intentionally pending until the final build/install.

Full gate:
- `cargo xtask check` passed with pinned:
  - Node 24.18.1
  - pnpm 11.21.0
  - Rust 1.96.1
- Contract/source/architecture/model-comprehension gates passed.
- Runner: **274 passed, 0 failed**.
- Setup: **28 passed, 0 failed**.
- xtask: **8 passed, 0 failed**.

GitNexus:
- index refreshed and current;
- `detect_changes` ran and classified the cross-cutting working-tree impact as critical, as expected for credential/network/runtime/Activity/Desktop changes;
- source/focused/broad tests cover the changed high-risk paths.

## Installed state before final 8.0.3 build
Current installed V8 remains final **8.0.2**:
- AppX 8.0.2.0
- install: `C:\Program Files\Developer D8`
- shortcut: `Developer 8.lnk`
- prior installed core hashes matched staging.

V7 remains installed/running.
**Do not uninstall, close, or mutate V7 or its Cloudflare resources.**
The owner will close V7 after V8 is proven good.

## Exact remaining sequence
1. Review final diff and `git diff --check`.
2. Commit the final 8.0.3 source and confirm clean worktree.
3. Confirm no final signed 8.0.3 release build exists yet.
4. Memory preflight.
5. Perform **exactly one** final signed Windows x64 8.0.3 build with the official packaging entrypoint.
6. Install it with `Start-Process -Wait` and the existing `C:\Program Files\Developer D8` destination.
7. Keep V7 installed/open during acceptance.
8. Verify:
   - AppX 8.0.3.0 and status Ok;
   - installed core hashes match release staging;
   - final shortcut is correct;
   - V8 Runner/Tunnel/public MCP healthy;
   - startup `reconcile_remote_release` updates the stable Developer Worker to the installed release digest;
   - Online and Desktop use the same shared UI build;
   - Cloudflare Primary/Fallback UX is present;
   - Connection has no duplicate credential setup;
   - Workers AI has no account/token editor;
   - Network protocol behavior is correct;
   - final 8.0.3 media is indexed in Artifact Inventory;
   - no abnormal Desktop/Runner commit-memory growth during live acceptance.
9. Mark Shrimp complete only after real live acceptance.

## Safety/invariants
- Do not delete/uninstall/mutate V7.
- Do not touch V7 Cloudflare resources.
- Stable Developer Worker identity must be reused; do not create a version-numbered Worker per point release.
- Do not leave Online UI on an older release digest.
- Do not create duplicate Cloudflare credential/account state.
- Token values stay only in protected credential storage.
- Account IDs stay non-secret in existing Workers AI settings.
- Desktop and Online use the same shared UI source/build.
- Windows-only final release; do not add Linux/WSL payload.
- Do not claim 8.0.3 final until the signed build is installed and accepted live.
