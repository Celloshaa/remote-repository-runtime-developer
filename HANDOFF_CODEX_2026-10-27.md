# HANDOFF - Codex continuation for Developer v7

Date: 2026-10-27
Repository: /root/developer-21.4-runtime-efficiency
Codex Shrimp DATA_DIR: /root/.local/share/codex-shrimp-data
Codex plan SHA256: 56a0de807b29f185d853d123a26169be9506efceb6d269d0e00b5a5cb6c43ee0
Task count: 47
Status: 35 completed, 2 in_progress umbrella/context tasks, 10 pending
Completed concrete task: SETUP1-P1
Next concrete task: SETUP1-P1B
P1B ID: 5d7f2f3a-2b57-4e2f-9a4d-1e98c2b7a641

Shrimp UUID compatibility blocker is RESOLVED. Three pending tasks that had been created with UUID v5 were migrated in place to UUID v4, with every dependency/reference updated atomically and no task meaning/status/evidence change:
- P1B: 834f6052-9bcb-5b2c-9cd1-3efb9021c03a -> 5d7f2f3a-2b57-4e2f-9a4d-1e98c2b7a641
- P1C: 9ce495fe-0942-55b3-813c-e5bb3c58af63 -> c41e8b2d-7a63-4f15-8c29-54b0d6e9f372
- P6S: bf2266c8-8a6d-5583-87e9-2282648bac50 -> e63a9d14-5c27-4b80-a1f6-7d3e92c4b518

Do not patch Shrimp's UUID validator and do not remap these IDs again.

This is the single current HANDOFF. There is intentionally no repository-local .shrimp authority.

## 0. Mandatory execution rules

- Work directly in the WSL repository with Codex local tools.
- Do not use Developer MCP as the development execution layer.
- Use only the configured Codex Shrimp MCP for task/DAG state.
- Preserve the dirty worktree. Never reset, clean, stash, discard, restore an older snapshot, or reconstruct v7 from an earlier release.
- Do not rebuild the Shrimp plan from scratch. Patch the current accepted graph only when new evidence requires it.
- PRODUCT.md, ARCHITECTURE.md, DESIGN.md and VERIFICATION.md section 23 are binding.
- On a new Codex session, read this HANDOFF and VERIFICATION.md section 23 fully and confirm the plan hash/task count. Within the same session, do not repeatedly reread completed history unless authority/hash changed or specific evidence is needed.
- The old stop-after-one-SETUP1-phase rule is superseded. Complete/verify each dependency-ready task in Shrimp and continue to the next dependency-ready task.
- Stop only for a genuine blocker, material owner-intent decision, explicit final mcp.7x0.ir cutover approval, or approval before removal of the old Developer.

## 1. Cumulative migration invariant

v7 is the current cumulative codebase, not a rewrite.

Using current Developer as the architecture baseline means preserve established architecture/semantics while keeping all useful v7 work, accepted evidence and approved improvements. Correct only demonstrated contradictions.

It does NOT mean restoring Linux/WSL source, deleting Windows-native work, copying the old UI, reverting completed tasks, removing new repository/credential/UI/component/multi-machine capabilities, or creating a clean-room v7.

Every remaining task modifies the current cumulative codebase in place.

## 2. Preserved architecture

Canonical model path:

AI client / Host
-> public Cloudflare Edge/Worker
-> Cloudflare Tunnel/routing
-> selected Runner on the machine
-> immutable Runner-bound lease
-> repository/workspace
-> tools/providers

Windows migration changes host/platform implementation and lifecycle, not this fundamental routing/execution model.

Preserve:
- public MCP and stateless Edge/Worker routing;
- Cloudflare Tunnel connectivity;
- independently addressable Runners;
- immutable Runner-bound leases;
- repository/workspace authority;
- semantic sessions, Activity, durable work and provider/tool semantics;
- one Online owner SPA at <public-origin>/r;
- /r/<runner-slug> as managed transport only, never a second SPA or per-lease product URL.

## 3. Windows-native port boundary

Port the current product to native Windows ownership:
- signed DeveloperSetup.exe/update/repair/uninstall;
- Windows Agent/Runner/cloudflared/service/process lifecycle;
- Windows canonical install/state/repository paths;
- Windows secure credential storage;
- WinUI/WebView Desktop shell, tray, notifications and native folder picker;
- native Windows Git/PowerShell;
- optional WSL2 as a per-repository execution target, not the Developer installation authority.

Already-built Windows and WSL execution-target work remains valid.

## 4. Approved v7 improvements - preserve all

Required improvements remain:
- shared Desktop + Online UI/IA;
- workspace/repository-first hierarchy and Active work;
- direct Add/Browse/Clone;
- GitHub catalog/filter/multi-select clone;
- idempotent clone/reuse and auto-registration;
- explicit Initialize Git & register;
- Windows/optional-WSL execution without hidden mirrors;
- one canonical owner credential authority;
- full clear-text owner-managed tokens by default in authenticated owner UI;
- no duplicate credential forms;
- component/capability lifecycle;
- capability parity: chrome-devtools, GitNexus, LSP, Shrimp plus required Octofs and PTY terminal semantics;
- layered health/proxy diagnosis;
- usage/provider observability;
- Activity/session/reconnect continuity;
- safe multi-machine Git-backed handoff;
- immutable lease replacement, never lease rebinding;
- responsive/accessibility redesign;
- isolated v7 Preview;
- configuration-bound evidence and explicit final cutover.

Architecture continuity is never a reason to remove one of these improvements.

## 5. Correct readiness semantics

Do not conflate local owner/control availability, Windows/WSL execution target, and model connectivity.

Desktop/local owner control may remain available for setup, diagnostics and repair while the public path is unavailable. That state is not overall Developer Ready and is not a final Local-only v7 operating mode.

Model-operational readiness requires:
- Edge/Worker routing/auth ready;
- Tunnel connected;
- selected Runner registered/reachable;
- public MCP end-to-end reaches that Runner.

Workspace work readiness additionally requires repository, execution-target, capability and lease prerequisites.

Current source language such as Developer is ready for local work, Remote access is optional, or Local only as a final healthy/readiness state is a defect, not authority.

Known source locations:
- ui/src/pages/ManagePage.tsx
- ui/src/features/onboarding/SetupWizard.tsx
- ui/src/features/machine/ConnectionHealthPanel.tsx
- ui/src/features/machine/CloudflareOnboardingPanel.tsx

P1B owns onboarding/readiness gating/copy. P5 owns persistent health-state terminology. Fix in place without unrelated redesign.

## 6. Current task flow

Dependency-driven continuation:

1. P1 COMPLETE.
2. P1B - setup/bootstrap/recovery and corrected readiness.
3. P1C - safe cross-machine handoff.
4. P2 - canonical credential authority/migration.
5. P3 - provider/capability parity.
6. P4 - workspace-first shared UI/responsive/accessibility.
7. P5 and P6 according to DAG readiness.
8. P6S - cloudflared security floor plus required isolated v7 Edge/Worker/Tunnel/Runner/public plane.
9. P7 - one integrated installed/Online/public-MCP acceptance.
10. SETUP1/Phase12 aggregate only.
11. T6 final assurance and owner-approved cutover.

Do not implement dependency-later work early, but do not stop merely because one task completed.

## 7. P1 remains complete

P1 installed acceptance and its Add/Browse/Clone, GitHub catalog, idempotent reuse, native Browse and Initialize Git evidence remain valid unless a later relevant change invalidates a specific observation.

Do not reopen or reimplement P1 because of this re-baseline.

## 8. P1B - next concrete task

Fix the current setup/readiness contradiction in place:
- preserve existing wizard/local owner transport;
- incomplete setup remains dominant over normal Home;
- local Agent/Runner availability alone is not final Ready;
- missing/unready Edge/Tunnel/public-MCP remains setup/recovery with specific diagnosis/retry;
- normal ready workspace UI appears only after required readiness is satisfied;
- remove/supersede misleading local-ready/remote-optional copy;
- preserve close/reopen/restart-required resumability.

Proof budget:
- focused state/source regression;
- one installed black-box setup/failure/recovery path;
- do not provision final isolated Cloudflare Preview plane in P1B; P6S/P7 own live proof.

## 9. Multi-machine / lease semantics

P1C is an approved v7 improvement.

Workspace remains primary; Runner/machine is subordinate execution target. A lease is immutable and Runner-bound.

Switch machine:
source preflight -> safe source lease close -> target repository prepare/sync -> new target lease.

Automatic Git is limited to safe clone, fetch/prune and clean ff-only pull. Never auto-commit/push/reset/rebase/merge/discard dirty files/resolve conflicts.

A repository without canonical GitHub origin is a repository-sync classification, not a product-wide Local-only readiness mode.

## 10. Credential/UI authority

One canonical owner credential surface. Authenticated owner UI shows stored owner-managed tokens fully in clear text by default with direct copy/edit/replace/validate.

Applies to GitHub, Cloudflare API/Tunnel, Workers AI and future token-backed owner integrations.

No masking/Reveal-Hide and no duplicate token forms. Values remain protected at rest and absent from URLs, CLI args, logs, Activity, model context and non-owner surfaces.

UI hierarchy remains workspace/repository -> active work/session -> Overview/Plan/Activity/Runs. Infrastructure/settings support that work.

## 11. Preview and production isolation

Production mcp-dev is a protected separate system.

Do not use it as a Preview Runner; mutate/reuse its Worker/Tunnel/origins/registration; stop/restart it for v7 convenience; repoint final mcp.7x0.ir during development; or remove the old Developer before explicit owner approval.

v7 Preview uses independent install/state, Runner identity/origin, Worker, Tunnel and temporary public origin.

P6S proves that required isolated plane. P7 tests it. T6 handles final cutover only after explicit owner approval.

## 12. RLS / closure

VERIFICATION.md section 23 contains RLS-01..RLS-19.

RLS-19 locks architecture/change continuity:
- preserve current Developer model architecture;
- preserve cumulative v7 implementation;
- preserve approved improvements;
- no source rewind/wholesale reimplementation;
- local owner-control does not substitute for public model connectivity.

STD-REQ-01..04, STD-VV-01..03, STD-CHG-01, STD-ASSUR-01 and STD-CFG-01 remain binding.

Historical Local-only/remote-not-configured evidence is superseded only for the final-readiness semantic claim. Do not reopen completed tasks wholesale; reuse unaffected evidence.

## 13. Execution economy - binding

Do not weaken final requirements, but prohibit duplicate work.

- Full onboarding/authority reading once per new Codex session or authority/hash change.
- Then read current task and changed/relevant authority only.
- Do not repeatedly enumerate all 47 tasks/history.
- Keep verbose logs in files; inspect bounded summaries/errors.
- Focused affected tests first.
- P1 complete.
- P1B is installed/setup-specific: batch any source fix and use at most one coherent replacement build before black-box proof.
- P1C and P2-P6: no standalone signed builds/installs merely for task closure.
- P4: pairwise/risk-based coverage, not a Cartesian matrix.
- P1C: focused classifier tests plus one happy and one representative blocked integration.
- P6S: next coherent signed v7 Preview milestone; freeze/build/sign once.
- P7: reuse exact P6S bytes if unchanged; one coherent integrated journey plus missing/invalidated observations.
- T6: no rebuild merely because T6 starts; reuse P7 bytes/evidence when valid.
- Umbrella tasks: no independent builds/tests.
- RLS-19: no new test suite; static consistency plus existing P7/T6 cross-boundary evidence.
- Rerun only evidence invalidated by relevant source/config changes.

## 14. Current Codex Shrimp authority

/root/.local/share/codex-shrimp-data/tasks.json

- SHA256 56a0de807b29f185d853d123a26169be9506efceb6d269d0e00b5a5cb6c43ee0
- 47 tasks
- 35 completed
- 2 in_progress umbrella/context tasks
- 10 pending
- no missing dependencies
- DAG acyclic
- P1 completed
- P1B next

Never restore an older plan hash.

## 15. Final acceptance

P7 on one exact signed Preview proves:
- installed Desktop;
- authenticated Online /r;
- required public MCP path;
- Edge/Worker -> Tunnel -> Runner -> lease -> representative provider/tool;
- shared Desktop/Online IA;
- workspace/repository workflow;
- clear-text canonical owner credentials;
- capability/provider parity;
- health/proxy;
- usage/provider observability;
- multi-Runner Git-backed handoff;
- one representative blocked unsafe-sync case;
- production mcp-dev unchanged.

T6 is assurance/promotion, not a rewrite gate.

Final cutover to https://mcp.7x0.ir and old Developer removal require explicit owner approval.

## 16. Starter instruction

CODEX_START_PROMPT.md is the concise continuation prompt and must remain semantically identical to this HANDOFF.

