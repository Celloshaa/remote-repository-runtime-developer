---
name: efficient-continuous-delivery
description: Apply a professional, low-redundancy delivery workflow to nontrivial software changes, bug fixes, refactors, migrations, builds, packaging, deployments, and releases. Use it to require startup structural-readiness awareness, dependency/impact preflight when graph decisions matter, bounded implementation batches, cheap changed-file sanitation before broad verification, repository-owned orchestrators and pinned toolchains, one consolidated agent-initiated verification pass, failure-localized reruns, build-once/promote semantics, cache and incremental-build reuse, artifact provenance, and one live acceptance pass without weakening CI, security, compliance, signing, or migration gates.
---

# Efficient Continuous Delivery

Treat this workflow as binding for nontrivial software work unless the user or a stronger safety, correctness, compliance, or repository authority explicitly requires a different cadence.

If a repository has a valid hosted/CI path for verification or build, commands that run tests, compilation, build, packaging, or toolchain compilation must run there. Local execution is limited to cheap non-compiling sanitation. If a local check unexpectedly starts compilation, stop it and move that gate to hosted CI. Exceptions require no valid hosted path or an explicit owner request for local execution.

## Default workflow

1. Inspect current source, task authority, dirty work, acceptance criteria, existing evidence, dependencies, toolchain authority, and preserved state.
2. At the start of every nontrivial task, read structural-index readiness when the environment exposes it. For GitNexus-enabled work, use `gitnexus_readiness`. Never refresh a healthy index merely because a lease, session, or task started.
3. Before mutation, decide whether the task is graph-sensitive. Treat cross-file refactors, API or route changes, contract or schema changes, public signatures/types, lifecycle changes, shared utilities, unfamiliar modules, and dependency-sensitive work as graph-sensitive.
4. For graph-sensitive work, require a current graph. If GitNexus is missing or stale, refresh it once with the configured supported index command, then use focused structural analysis such as `impact`, `context`, `api_impact`, `route_map`, or equivalent repository tooling. Do not use graph analysis as a substitute for a compiler, formatter, typechecker, linter, or runtime test.
5. Define one bounded implementation batch. Do not mix unrelated improvements into it.
6. Implement the complete scoped batch before broad executable verification unless a narrow executable check is required for safe continuation.
7. Run a cheap pre-verification sanitation pass over changed scope only: formatter/check-format, parser/compiler/typechecker where cheap, generated-file consistency, toolchain/runtime availability, repository policy checks, and whitespace/diff validation such as `git diff --check`.
8. Prefer the repository-owned orchestrator and pinned toolchain/environment. Do not manually reconstruct a repository pipeline unless no supported scoped continuation path exists. A targeted rerun must use the same authoritative environment.
9. For multi-file, architectural, API, route, contract, schema, or lifecycle changes, run one post-edit structural diff-impact pass when available. With GitNexus, use `detect_changes` or the current equivalent before broad verification.
10. Run one consolidated agent-initiated verification pass after the batch is code-complete and sanitation is green. Include only the tests, type checks, static checks, migrations, compatibility checks, and required gates that prove the stated acceptance criteria.
11. If a concrete check fails, capture the evidence, patch only the demonstrated cause, and rerun only the failed gate plus directly dependent gates whose evidence became invalid. Do not blindly restart the entire verification pipeline.
12. After verification is green, build the canonical release artifact once per true build target. Reuse incremental compilation, dependency caches, build caches, generated outputs, and persistent intermediates. Never clean speculatively.
13. Promote or reuse the exact verified artifact through later environments. Do not rebuild unchanged source merely to move from development to staging, acceptance, or production.
14. Run one live acceptance pass on the deployed candidate. If only deployment/configuration changes, fix those and reuse the same artifact.
15. Produce final media/packages from the same verified commit and canonical artifacts wherever platform rules allow. Record hashes, version/build identity, provenance, and verification evidence.

## Structural preflight

- Treat structural graph tooling as an impact/navigation layer, not a correctness oracle.
- Use readiness first. Reindex only when the graph is missing/stale and the task actually needs graph decisions.
- Use pre-change impact/context to constrain blast radius before editing shared or public surfaces.
- Use post-change diff impact once for graph-sensitive batches; do not run it after every file edit.
- If GitNexus is unavailable in an otherwise valid project, use the repository's available dependency graph, language server, compiler metadata, static analysis, and source search. Record the limitation rather than inventing a fake graph gate.
- Keep graph observations separate from language correctness: parsing/indexing success does not prove type safety, borrow/lifetime correctness, generated-code consistency, package correctness, or runtime behavior.

## Build and verification discipline

- Do not build after every file edit, task, or small sub-step.
- Do not run the same broad suite after every fix.
- Do not introduce a new cache technology inside an unrelated hotfix solely to speed up that hotfix.
- Prefer dependency-aware/incremental build systems and existing caches.
- Do not delete caches/intermediates unless evidence shows corruption, unrecoverable stale generated state, or an explicit reproducibility gate requires a clean build.
- Treat a verified build artifact as authoritative. Promote it instead of rebuilding it.
- For genuinely different platform binaries, allow one canonical build per target from the same verified source commit and shared caches.
- A source change after a canonical build invalidates that artifact. A deployment-only change does not.
- Keep mandatory CI, security, compliance, signing, migration, provenance, and release gates intact.
- Do not disable automatic CI because local/agent verification was consolidated.
- Use the cheapest gate that can falsify the current hypothesis.
- Permit an early targeted executable check only when later work would otherwise be unsafe, speculative, destructive, or blocked on a compiler/schema/protocol boundary.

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
