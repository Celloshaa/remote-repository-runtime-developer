---
name: efficient-continuous-delivery
description: Mandatory stack-agnostic delivery workflow for software changes. Use the smallest invalidated hosted gate during iteration, finalize version metadata and freeze the exact SHA, then verify once, build once, deploy and release the same accepted artifact. Preserve required security, signing, migration and provenance gates.
---

# Efficient Continuous Delivery

Treat this workflow as binding for nontrivial software work unless the user or a stronger safety, correctness, compliance, or repository authority explicitly requires a different cadence.

Follow this sequence in every repository, for every language, framework and model:

`inspect/edit -> cheap local sanitation -> smallest invalidated hosted gate -> failure-localized rerun -> finalize version -> freeze exact SHA -> one full hosted verify -> one build -> deploy/promote same artifact -> one live acceptance -> release same accepted artifact`

If a repository has a valid GitHub Actions path, every executable repository verification, build, packaging, and release operation runs there. Use the minimum sufficient evidence: every gate must prove a distinct necessary property at a distinct trust boundary; if an earlier result already proves the same property for the same exact source/artifact, reuse that evidence instead of rerunning or rechecking it. This rule is operation-class based and stack-agnostic: do not classify commands by language, framework, estimated duration, or "heavy" versus "light". Local/server work is limited to source editing, inspection/navigation, Git/source-state operations, and non-compiling sanitation. Source publication is an explicit model-controlled Git operation, independent of semantic Turn finalization. Target runtime activation is also distinct from repository delivery: exactly one canonical updater may consume an already-built artifact on the target, verify it at the consumption boundary, activate it, health-check it, and roll back if needed; it must never compile, test, build, or package repository source. Exceptions require that no valid hosted path exists or that the owner explicitly requests local execution.

`manage_execution` and GitHub MCP are intentionally disjoint. Use `manage_execution` only for durable Runner-local host commands and internally adapted child MCP Tasks. Use GitHub MCP for GitHub workflow/run/job/log/artifact operations and the repository's GitHub Actions delivery path. When a valid hosted path exists, never route repository verification/build/package/release through `manage_execution`; GitHub MCP likewise never replaces `manage_execution` for Runner-local host work.

Use Developer's repository tools for source and safe Git synchronization. Use the installed GitHub MCP for GitHub operations. Read the lease's GitHub capability card, then call `invoke` with `tool=discover_tools`, `provider=github` and a query for the specific operation. Use the matching tool for workflow discovery or dispatch, runs, jobs, logs, artifacts, branches, and release metadata. Keep credentials in Developer's vault and use its GitHub integration instead of shell, `gh`, manual REST, or a host-specific connector.

Read the workflow inputs, push the intended ref, and verify the exact SHA. Run only invalidated hosted checks while iterating. Once source is frozen, run one full verification and one build for that SHA. Record successful jobs and the exact artifact ID and digest. The target updater downloads and deploys that artifact, promotes Runner and Worker/UI, and owns rollback. GitHub Actions does not SSH into production. After a timeout, inspect the run, artifact or target state before repeating any dispatch, deployment, promotion, rollback, or publication.

Before every hosted dispatch, record in the existing repository Handoff verification: the exact property/risk invalidated by the diff, the source area that invalidated it, the cheapest trusted hosted scope, and previously green gates that remain valid and will not be rerun. After the gate, record the accepted source SHA, scope, run ID and result there. A localized failure fix invalidates only its affected property and downstream evidence. Do not create a second gate ledger.

## Default workflow

1. Inspect current source, task authority, dirty work, acceptance criteria, existing evidence, dependencies, toolchain authority, and preserved state.
2. Before mutation, decide whether the task is graph-sensitive. Treat cross-file refactors, API or route changes, contract or schema changes, public signatures/types, lifecycle changes, shared utilities, unfamiliar modules, and dependency-sensitive work as graph-sensitive.
3. Only for graph-sensitive work, read structural-index readiness when the environment exposes it. For GitNexus-enabled work, use `gitnexus_readiness`; do not spend indexing work on localized changes that do not need graph decisions. Never refresh a healthy index merely because a lease, session, or task started.
4. If a graph-sensitive task needs structural analysis and the graph is missing or stale, refresh it once with the configured supported index command, then use only the focused analysis needed to constrain the change. Do not use graph analysis as a substitute for hosted correctness verification.
5. Define one bounded implementation batch. Do not mix unrelated improvements into it.
6. Implement the complete scoped batch before executable verification unless a hosted gate is required for safe continuation.
7. Run only non-executable/local sanitation over changed scope: source/diff inspection, whitespace validation, generated-file text inspection, and repository-state checks that do not compile, test, typecheck, package, build, release, deploy, or execute project verification logic. Any executable correctness gate belongs in GitHub Actions.
8. Prefer the repository-owned GitHub Actions orchestrator and pinned toolchain/environment. Do not manually reconstruct or run the verification/delivery pipeline on the local machine or server. A targeted rerun must use the same authoritative hosted environment.
9. For multi-file, architectural, API, route, contract, schema, or lifecycle changes, run one post-edit structural diff-impact pass when available. Structural navigation/index tooling is not a substitute for hosted correctness verification.
10. During iteration and failure repair, run only the smallest invalidated hosted gate. After the candidate stabilizes, finalize version/release metadata, publish and freeze the exact SHA, then run one full hosted verify for that SHA; only that full result may authorize build.
11. If a concrete check fails, capture the evidence, patch only the demonstrated cause, and rerun only the failed hosted scope or directly dependent evidence. When one Runner test failed and the code change is failure-localized, rerun that Runner scope with the narrowest unique test filter before any later full candidate verification. Do not restart already-valid gates.
12. After exact-SHA verification is green, build the canonical artifact once per true build target. Build consumes the prior verification evidence; it does not rerun the verification suite. Reuse existing caches/intermediates and never clean speculatively.
13. Deploy/promote that same artifact through the single canonical target updater. It verifies bytes/provenance at consumption, activates, health-checks, and rolls back if needed. Do not add a parallel deployment path or rebuild on the target.
14. Run one live acceptance pass on the deployed candidate, limited to behavior that static/hosted gates cannot prove. If only deployment/configuration changes, reuse the same artifact.
15. Release the same accepted artifact using its artifact ID, digest and successful build run. Advance the release branch when safe; do not rebuild or reverify unchanged bytes. Record these identities and the full-verification/live-acceptance evidence.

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
- A successful exact-SHA verification result is reusable evidence for build; a successful build artifact identity is reusable evidence for release.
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
- Use the narrowest hosted gate that can falsify the current hypothesis.
- Permit an early targeted executable check only in GitHub Actions when later work would otherwise be unsafe, speculative, destructive, or blocked on a compiler/schema/protocol boundary.
- When the repository exposes targeted verify scopes, prefer them for iteration: generated-source, packaging/updater, Runner, ingress/UI, or the smallest equivalent boundary. Do not use a full verify as a routine feedback loop.
- A targeted verification result is development evidence only; it must never satisfy the build prerequisite. The final stable candidate requires one successful full exact-SHA verification.
- Treat compiler/build caches as acceleration, not correctness evidence. Prefer cache keys that survive version-only/source-only changes and restore the nearest prior compatible cache; let the build system's own fingerprints invalidate changed artifacts. Do not key incremental caches on release-version metadata when that metadata does not define binary compatibility.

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
- consolidated verification is green;
- canonical artifact identity/provenance is known when applicable;
- deployment/live acceptance is green when applicable;
- final media/packages derive from the verified candidate or a justified target-specific build;
- unrelated dirty work is preserved;
- no verification/build claim is made without actual evidence.

Read `references/standards.md` when explaining the standards basis, selecting delivery controls, or adapting this workflow to a project's lifecycle, quality, security, provenance, or CI/CD requirements.
