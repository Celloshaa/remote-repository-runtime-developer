---
name: efficient-continuous-delivery
description: Mandatory stack-agnostic delivery workflow that separates a warm, incremental development feedback loop from authoritative hosted delivery evidence. Use the cheapest invalidated feedback available while iterating, reuse machine-checkable verification evidence that remains valid on the candidate lineage, then build once, deploy and release the same accepted artifact. Use full verification only as the conservative fallback for incomplete, untrusted, unknown, or cross-cutting evidence while preserving required security, signing, migration and provenance gates.
---

# Efficient Continuous Delivery

Treat this workflow as binding for nontrivial software work unless the user or a stronger safety, correctness, compliance, or repository authority explicitly requires a different cadence.

Follow this sequence in every repository, for every language, framework and model:

`inspect/edit -> cheapest invalidated warm feedback when explicitly supported -> cheap sanitation -> smallest invalidated authoritative hosted gate when evidence is needed -> failure-localized rerun -> finalize version -> freeze exact SHA -> complete reusable verification evidence -> one build -> deploy/promote same artifact -> one live acceptance -> release same accepted artifact`

If a repository has a valid GitHub Actions path, every authoritative repository verification, build, packaging, and release operation runs there. A repository/platform-provided persistent warm development lane may execute non-authoritative focused compiler, typecheck, test, dev-server, hot-reload, or equivalent feedback when that capability is explicitly supported; such feedback is an iteration aid only and never build-authorizing evidence. Do not repurpose `manage_execution` or another tool when its contract forbids repository verification, and do not invent an unsafe local bypass. If no warm feedback lane exists, use the smallest invalidated hosted gate rather than a broad suite or release build. Use the minimum sufficient evidence: every authoritative gate must prove a distinct necessary property at a distinct trust boundary; if an earlier result already proves the same property for the same exact source/artifact, reuse that evidence instead of rerunning or rechecking it. Target runtime activation is distinct from repository delivery: exactly one canonical updater may consume an already-built artifact on the target, verify it at the consumption boundary, activate it, health-check it, and roll back if needed; it must never compile, test, build, or package repository source. Exceptions require that no valid hosted path exists or that the owner explicitly requests local authoritative execution.

Fast-path discipline: implement one bounded coherent batch before authoritative verification. Capture repository/SHA state once before mutation and once after the batch; do not repeatedly re-read status, SHA, the same files, or already-green evidence between substeps unless an external event or failed precondition could have changed them. During iteration prefer the cheapest invalidated warm feedback the platform explicitly supports; do not use a release build or broad hosted suite merely to answer a source-level question. Combine independent inspections, run one consolidated sanitation pass, parallelize independent feedback/gates when safe, and rerun only failed or newly invalidated evidence. Prefer one decisive check over many redundant confirmations.

`manage_execution` and GitHub MCP are intentionally disjoint. Use `manage_execution` only for durable Runner-local host commands and internally adapted child MCP Tasks. Use GitHub MCP for GitHub workflow/run/job/log/artifact operations and the repository's GitHub Actions delivery path. When a valid hosted path exists, never route repository verification/build/package/release through `manage_execution`; GitHub MCP likewise never replaces `manage_execution` for Runner-local host work.

Use Developer's repository tools for source and safe Git synchronization. Use the installed GitHub MCP for GitHub operations. Read the lease's GitHub capability card, then call `invoke` with `tool=discover_tools`, `provider=github` and a query for the specific operation. Use the matching tool for workflow discovery or dispatch, runs, jobs, logs, artifacts, branches, and release metadata. Keep credentials in Developer's vault and use its GitHub integration instead of shell, `gh`, manual REST, or a host-specific connector.

Read the workflow inputs, push the intended ref, and verify the exact SHA. Run only invalidated hosted checks while iterating. Once source is frozen, assemble complete machine-checkable verification evidence for that candidate: reuse successful canonical receipts on the candidate or its ancestors only while their scopes remain uninvalidated, dispatch only missing scopes, and use one full verification only when completeness cannot be established safely or the change is unknown/cross-cutting. Record successful jobs and the exact artifact ID and digest. The target updater downloads and deploys that artifact, promotes Runner and Worker/UI, and owns rollback. GitHub Actions does not SSH into production. After a timeout, inspect the run, artifact or target state before repeating any dispatch, deployment, promotion, rollback, or publication.

Before every hosted dispatch, record in the existing repository Handoff verification: the exact property/risk invalidated by the diff, the source area that invalidated it, the cheapest trusted hosted scope, and previously green gates that remain valid and will not be rerun. After the gate, record the accepted source SHA, scope, run ID and result there. A localized failure fix invalidates only its affected property and downstream evidence. Do not create a second gate ledger.

## Native-first requirement interpretation

- **Observation != implementation requirement.** Treat user-reported symptoms, examples, screenshots, surprising behavior, and hypotheses as evidence to investigate, not automatic authorization to add a feature or workaround.
- Before adding custom behavior around an external tool, library, framework, provider, protocol, platform, or existing subsystem, prove its native/upstream behavior and supported configuration/API first. Separately identify what our integration adds, overrides, blocks, masks, transforms, or duplicates.
- If native behavior already satisfies the owner's intent and our integration prevents or distorts it, prefer deleting, disabling, or simplifying our layer and using the native capability directly. Configuration or removal is preferred over another wrapper, patch, compatibility path, or synthetic subsystem.
- If the native/upstream capability does not provide the observed behavior, report that as a verified limitation. Do not invent a new feature by default. Implement additional behavior only when the owner explicitly requests it or another independently binding requirement with valid provenance requires it.
- Do not collapse a general fidelity/correctness complaint into the user's example. A password, selection, viewport, retry, timeout, rendering, or other example remains evidence of the broader issue unless the owner explicitly scopes the task to that example.
- Keep four things distinct in reasoning and handoff state: **observation**, **binding requirement**, **verified native capability/limitation**, and **implementation choice**. Never promote one into another without evidence.
- Patch upstream/package internals only after proving that documented/native configuration cannot satisfy the binding requirement and that the patch is the smallest justified intervention.

## Fast inner loop and release loop

- Treat development feedback and release evidence as different trust layers. Fast feedback optimizes decision latency; canonical hosted evidence authorizes build/release.
- Prefer persistent warm workspaces/worktrees and existing incremental compiler/test caches. Keep toolchains and heavy runtime prerequisites pre-provisioned when the platform supports that safely; do not pay cold setup cost for every micro-iteration by design.
- Order feedback from cheapest to broadest: parse/format/static/type feedback, the smallest directly affected test or component, then only the affected integration boundary. Skip layers that do not add a distinct falsifiable property.
- A full release build is not a normal development probe. Use it only when the artifact itself is the subject of the check or after the candidate source/evidence is frozen for delivery.
- Parallelize independent feedback and hosted scopes when they do not race on mutable authority. Serialize only true dependencies.
- Preserve an explicit invalidation map from source areas to evidence scopes. `No invalidation -> no rerun` applies equally to fast feedback, hosted verification, build, deployment and release.
- A deployment-only failure never invalidates source verification or artifact bytes. Retry deployment/activation of the same accepted artifact; rebuild only after a source/build-input change invalidates it.
- A terminal external job is an orchestration event. When the platform exposes event-driven continuation, resume the critical path promptly from that terminal result. Never simulate orchestration wake-up with repository watchdogs, timers, synthetic tool calls, polling loops, or unrelated runtime state.
- If the platform lacks a safe persistent fast-feedback capability, record that capability gap and fall back to the smallest authoritative hosted gate. Do not hide the gap by running broad suites or repeated builds.
## Default workflow

1. Inspect current source, task authority, dirty work, acceptance criteria, existing evidence, dependencies, toolchain authority, and preserved state.
2. Before mutation, decide whether the task is graph-sensitive. Treat cross-file refactors, API or route changes, contract or schema changes, public signatures/types, lifecycle changes, shared utilities, unfamiliar modules, and dependency-sensitive work as graph-sensitive.
3. Only for graph-sensitive work, read structural-index readiness when the environment exposes it. For GitNexus-enabled work, use `gitnexus_readiness`; do not spend indexing work on localized changes that do not need graph decisions. Never refresh a healthy index merely because a lease, session, or task started.
4. If a graph-sensitive task needs structural analysis and the graph is missing or stale, refresh it once with the configured supported index command, then use only the focused analysis needed to constrain the change. Do not use graph analysis as a substitute for hosted correctness verification.
5. Define one bounded implementation batch. Do not mix unrelated improvements into it.
6. Implement the complete scoped batch before executable verification unless a hosted gate is required for safe continuation.
7. Always run cheap non-executable sanitation over changed scope: source/diff inspection, whitespace validation, generated-file text inspection, and repository-state checks. When the platform/repository explicitly exposes a persistent warm feedback lane, use it for the narrowest non-authoritative executable feedback needed to choose the next edit; never treat that result as build-authorizing evidence. If no such lane exists, do not invent one or substitute a release build.
8. Use the repository-owned GitHub Actions orchestrator and pinned toolchain/environment for authoritative verification and delivery. Do not manually reconstruct the canonical verification/delivery pipeline on the local machine or server. A targeted authoritative rerun must use the same hosted environment.
9. For multi-file, architectural, API, route, contract, schema, or lifecycle changes, run one post-edit structural diff-impact pass when available. Structural navigation/index tooling is not a substitute for hosted correctness verification.
10. During iteration and failure repair, take the fastest trustworthy invalidated feedback first: warm focused feedback when explicitly available, otherwise the smallest invalidated hosted gate. Run an authoritative hosted scope when its property must become reusable evidence. After the candidate stabilizes, finalize version/release metadata, publish and freeze the exact SHA, then assemble a complete build-authorizing evidence set from reusable canonical receipts plus only the scopes invalidated since those receipts. Full hosted verification is the conservative fallback when the evidence verifier cannot prove complete trusted coverage or when the diff is unknown/cross-cutting.
11. If a concrete check fails, capture the evidence, patch only the demonstrated cause, and rerun only the failed feedback/gate or directly dependent evidence. A non-authoritative focused result can guide the next edit but cannot replace the later canonical receipt. When one Runner test failed and the code change is failure-localized, rerun that narrowest test during iteration and avoid restarting already-valid gates.
12. After machine-checked verification evidence is complete for the frozen candidate, build the canonical artifact once per true build target. Build consumes the accepted evidence set; it does not rerun the verification suite. Reuse existing caches/intermediates and never clean speculatively.
13. Deploy/promote that same artifact through the single canonical target updater. It verifies bytes/provenance at consumption, activates, health-checks, and rolls back if needed. Do not add a parallel deployment path or rebuild on the target.
14. Run one live acceptance pass on the deployed candidate, limited to behavior that static/hosted gates cannot prove. If only deployment/configuration changes, reuse the same artifact.
15. Release the same accepted artifact using its artifact ID, digest and successful build run. Advance the release branch when safe; do not rebuild or reverify unchanged bytes. Record these identities, the build-authorizing verification evidence set, and live-acceptance evidence.

## Structural preflight

- Treat structural graph tooling as an impact/navigation layer, not a correctness oracle.
- Use readiness first. Reindex only when the graph is missing/stale and the task actually needs graph decisions.
- Use pre-change impact/context to constrain blast radius before editing shared or public surfaces.
- Use post-change diff impact once for graph-sensitive batches; do not run it after every file edit.
- If GitNexus is unavailable in an otherwise valid project, use the repository's available dependency graph, language server, compiler metadata, static analysis, and source search. Record the limitation rather than inventing a fake graph gate.
- Keep graph observations separate from language correctness: parsing/indexing success does not prove type safety, borrow/lifetime correctness, generated-code consistency, package correctness, or runtime behavior.

## Build and verification discipline

- Do not build after every file edit, task, or small sub-step.
- Do not run the same broad suite after every fix, and do not rerun a green exact-SHA suite merely because the next lifecycle stage started.
- A successful canonical verification receipt is reusable evidence for build when it is on the candidate lineage and no later source change invalidated the property it proved; a successful build artifact identity is reusable evidence for release.
- Each check must have one distinct purpose. Remove checks whose only purpose is to reconfirm evidence already established at the same trust boundary.
- Do not impose repository-defined runtime limits merely to control waiting. Duration is an observation signal, not a correctness gate.
- If a hosted gate materially exceeds its normal or historically comparable duration, or remains on the same step across one meaningful observation with no evidence of progress, diagnose immediately: inspect the active step, available logs, process/fixture evidence, cache state, and the nearest successful comparable run. Do not poll the same unchanged status repeatedly. If evidence shows a stall/hang, stop the affected run when appropriate and fix the demonstrated cause; if evidence shows real progress, wait at a coarse interval appropriate to that evidence. Never add or raise an arbitrary timeout to mask unexplained slowness.
- Do not introduce a new cache technology inside an unrelated hotfix solely to speed up that hotfix.
- Prefer dependency-aware/incremental build systems and existing caches.
- Do not delete caches/intermediates unless evidence shows corruption, unrecoverable stale generated state, or an explicit reproducibility gate requires a clean build.
- Treat a verified build artifact as authoritative. Promote it instead of rebuilding, redownloading, or rehashing it unless a new consumer/trust boundary requires byte-level validation.
- For genuinely different platform binaries, allow one canonical build per target from the same verified source commit and shared caches.
- A source change after a canonical build invalidates that artifact. A deployment-only change does not.
- Keep mandatory CI, security, compliance, signing, migration, provenance, and release gates intact.
- Do not attach executable verification/build/release work to routine development-branch source publication. Hosted execution starts only from the explicit repository-owned delivery dispatcher or another intentionally invoked hosted gate.
- Use the narrowest available feedback that can falsify the current hypothesis; use the narrowest authoritative hosted gate when reusable evidence is required.
- Permit early executable feedback when later work would otherwise be unsafe, speculative, destructive, or blocked on a compiler/schema/protocol boundary. Prefer an explicitly supported persistent warm lane for non-authoritative iteration; otherwise use the smallest GitHub Actions gate.
- When the repository exposes targeted verify scopes, prefer them for iteration and build evidence: generated-source, packaging/updater, immutable components, Runner, ingress/UI, delivery-policy, or the smallest equivalent boundary. Do not use a full verify as a routine feedback loop.
- Build authorization must be machine-checkable. A receipt must come from a successful canonical hosted verification run, identify the property it proved, and be on the candidate lineage. Reuse it only if source changes since that receipt do not invalidate that property.
- A successful full verification receipt covers all required verification properties at its source SHA and may be partially reused by descendants; rerun only properties invalidated by later changes.
- A targeted receipt may satisfy its build prerequisite when the repository evidence verifier proves it remains valid and the combined receipt set covers every required property. A filtered/subtest Runner receipt is development evidence only and never represents the complete Runner property.
- Unknown or cross-cutting changes invalidate the reusable evidence set conservatively. If the repository cannot prove complete trusted coverage, run one full verification as the safe fallback instead of guessing.
- Treat compiler/build caches as acceleration, not correctness evidence. Prefer cache keys that survive version-only/source-only changes and restore the nearest prior compatible cache; let the build system's own fingerprints invalidate changed artifacts. Do not key incremental caches on release-version metadata when that metadata does not define binary compatibility.

- Optimize for decision latency, not command count: a human or AI developer should normally learn from an incremental/focused feedback cycle in seconds or tens of seconds, while canonical full verification/build remains a later delivery concern. If every small edit incurs checkout, cold toolchain setup, dependency provisioning, and broad compilation, treat that as a platform feedback-path deficiency to improve rather than the desired steady state.

## Planning discipline

Before mutation, determine:

- bounded scope and acceptance gates;
- prerequisites and external dependencies;
- likely files/components and graph blast radius;
- existing evidence/tests/build receipts that remain reusable;
- cheap sanitation gates;
- the consolidated verification command or gate set;
- canonical build target(s);
- live acceptance surface;
- state and unrelated dirty work that must remain untouched.

If a task-state authority exists, keep it authoritative. Do not duplicate plan state in a second system.

## Secondary artifact transport

If hosted artifact storage blocks publication, first look for the already-built package. Reuse those exact bytes through a repository-supported GitHub Release asset transport and the same canonical updater; record the exact source SHA, successful verification/build evidence, asset ID and digest. A draft release holds the candidate until live acceptance; publish the same asset afterward. Never fabricate an Actions artifact ID, bypass provenance checks, switch to server builds, or add a parallel deployment system. If this transport is not supported, or the package was not retained and the owner prohibits another build, document the blocker and required delivery-only changes instead of dispatching work. Read [the fallback reference](references/artifact-storage-fallback.md) before using this approach.

## Failure handling

When a gate fails:

1. Capture exact failing evidence.
2. Classify it as source, formatting, type/static, test, environment/toolchain, dependency, packaging, deployment, structural-index, or cache state.
3. Fix only the proven cause.
4. Rerun the failed gate in the authoritative environment.
5. Rerun only downstream gates whose previous evidence is no longer trustworthy.
6. Restart the whole pipeline only when the change invalidated the whole candidate.

## Completion criteria

Do not call work complete until the relevant evidence is true:

- scoped implementation is complete;
- cheap sanitation is green;
- required structural impact evidence is current;
- complete machine-checked build-authorizing verification evidence is green;
- canonical artifact identity/provenance is known when applicable;
- deployment/live acceptance is green when applicable;
- final media/packages derive from the verified candidate or a justified target-specific build;
- unrelated dirty work is preserved;
- no verification/build claim is made without actual evidence.

Read `references/standards.md` when explaining the standards basis, selecting delivery controls, or adapting this workflow to a project's lifecycle, quality, security, provenance, or CI/CD requirements.
