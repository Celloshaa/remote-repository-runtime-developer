---
description: Active Developer engineering loop: evidence first, minimal change, focused verification, and reusable learning.
---

# Engineering Workflow

Use this workflow actively on every repository task. Keep ceremony proportional to risk.

## Route the task

Route human-facing changes through `engineering-workflow/references/user-experience.md`. Route product discovery, new capability and cross-cutting/high-risk work through `engineering-workflow/references/product-discovery.md`; keep accepted intent, requirement provenance, architecture evidence and Shrimp task links in their existing project authorities rather than creating another state machine. Trivial maintenance needs neither a new product specification nor a whole-product sweep. Use optional upstream Skills as capabilities under the project's authority, never as competing authorities.

- Trivial/mechanical: work directly, then focused verification.
- Known-root bug: confirm the evidence, fix the smallest boundary, simplify if the change became nontrivial, review, verify, then decide whether a reusable lesson exists.
- Nontrivial/ambiguous: resolve only genuinely open decisions, store the resulting task graph in Shrimp, then work -> simplify -> review/verify -> compound.

Shrimp is task-state authority only. Do not use it as a second reasoning engine and do not create Markdown/TODO/planning-file authorities. For routine planning, inspect pending/in-progress tasks first and fetch task details by ID; read completed/full history only when it is actually needed as evidence.

## Evidence before mutation

For nontrivial code work:
1. Inspect `manage_learning` with task-specific terms for reusable operational lessons using the current learning lookup surface.
2. Run `gitnexus__query` for task-specific graph/process evidence.
3. Before changing shared or high-fan-in symbols, use `gitnexus__context` and `gitnexus__impact`.
4. Use LSP only when semantic evidence is useful: hover, definition, references, diagnostics, rename, or document symbols.

Do not reindex GitNexus unless the index is stale or the change is structurally major.

## Work

Prefer the simplest complete working path: direct solution -> existing project mechanism -> established tool -> minimal extension -> nearest simple alternative -> deeper investigation only when needed.

Use bounded `shell` only for short commands. Use `manage_execution` for build, broad validation/test, package, install/download, compiler/linker, or any indeterminate command. A `shell` `timeout_secs` limits that request but does not make indeterminate work eligible for `shell`. Start independent managed jobs before waiting on them so their execution can overlap, then continue unrelated investigation while they run. If a long-work request or observation is cancelled or its outcome is unknown, inspect `manage_execution status` and the exact job output before starting equivalent work again; do not blindly retry.

Do not add fallbacks, compatibility layers, dormant abstractions, duplicate state, retries, queues, caches, or supervisors without a demonstrated invariant.

### Obstacle handling: proportional troubleshooting

Adapt Google SRE Effective Troubleshooting and NASA Decision Analysis to engineering obstacles rather than turning every anomaly into a root-cause project:

- triage first by impact, reversibility and whether the obstacle can materially change the current outcome or decision;
- when safe, restore/continue the working path first while preserving enough evidence for later diagnosis;
- use system knowledge, recent relevant changes and the most likely explanations before exotic theories;
- run the smallest discriminating test that can rule meaningful hypotheses in or out, and localize before redesigning;
- pursue deep root cause when recurrence, correctness, security, data integrity, reliability, material cost or architecture ranking can depend on it;
- otherwise, prefer a direct safe fix/workaround with scoped evidence and continue;
- stop investigating when the remaining uncertainty is unlikely to change the decision enough to justify its time, delay or operational cost; keep any material residual uncertainty explicit;
- preserve useful negative results so later agents do not repeat the same investigation.

This is not permission to ignore material uncertainty or accept a broken selected path. It is a proportionality rule for choosing investigation depth.

## Simplify and verify

After nontrivial implementation:
- remove dead state, branches, wrappers, compatibility paths, and accidental abstractions;
- review the diff against the requested behavior and current architecture;
- run the smallest meaningful verification first, then broader gates only at milestones;
- run LSP diagnostics on changed semantic code when applicable;
- run `gitnexus__detect_changes` once before completion.

## Compound

Record a learning only when it is verified, reusable, non-obvious, operationally useful, and not already represented by code, tests, doctrine, or an existing learning. Otherwise explicitly skip compounding.

Before completing meaningful work, actively evaluate that criterion. Classify the lesson, search `manage_learning` for an existing match, then record or update only when it adds genuine future value. Explicit scope `global` means general Developer knowledge available across this Runner's repositories; scope `project` means truth depending on this repository/project and normalizes to its current project name. Never promote local architecture, paths, provider setup or configuration facts merely because they were useful once. List/search without a scope returns global plus current-project records and excludes other projects. Search scope `global` or `project` when deduplicating within the chosen scope. Do not record temporary task results or copy information already enforced by code/tests/docs/policy.

For architecture-sensitive work load `architecture-governance`. For Rust-specific work load `rust-engineering`. Browser tooling is project-specific and must not be assumed globally.

## Significant decisions: evidence before architecture

A working implementation is not automatically best. Before a significant decision load the relevant references below, establish authoritative requirements, compare realistic alternatives against relevant quality attributes, test simplicity and seek the strongest disconfirming evidence. Provider-native mechanisms that satisfy verified requirements take precedence over bespoke equivalents unless a concrete gap is demonstrated. Preserve maximum useful capability without unnecessary traffic or hypothetical scale.

Classify binding requirements/constraints as EXPLICIT_PRODUCT_REQUIREMENT, PROVIDER_CONTRACT, STANDARD_REQUIREMENT, SECURITY_OR_CORRECTNESS_INVARIANT, MEASURED_CAPACITY or CALLER_SELECTED_BOUNDARY. IMPLEMENTATION_PREFERENCE is not binding provenance. Unsupported constraints must be removed rather than moved to config.

Proof obligations: polling needs event-coverage/reconciliation evidence; timeout existence AND value need a binding boundary; retry/rate limiting needs a gap in provider/client/platform semantics; concurrency needs provider limits, measured capacity or correctness; cache/TTL needs freshness and invalidation; queue needs durability/backpressure/ordering/decoupling; wrapper/proxy/adapter needs a direct-path gap and concrete responsibility; persistent state needs insufficient existing authoritative state; compatibility needs a live supported consumer; feature caps need a binding requirement.

Before significant completion, record evidence in the existing task/decision authority, load `engineering-workflow/references/verification.md`, call `verify_engineering`, resolve completeness/provenance failures and run falsifiable project verification. This checker does not certify semantic correctness. No fixed policy makes events, SDKs, polling, queues or caches universally right or wrong.

Load only decision-relevant details through `load_skill`:
- `engineering-workflow/references/provider-native.md`
- `engineering-workflow/references/constraint-provenance.md`
- `engineering-workflow/references/architecture-quality.md`
- `engineering-workflow/references/engineering-standards.md`
- `engineering-workflow/references/verification.md`
- `engineering-workflow/references/user-experience.md`
- `engineering-workflow/references/product-discovery.md`
- `engineering-workflow/references/capability-workflows.md`

These release-owned engineering resources are available in every lease even when project optional skills are empty. Only the compact constitution is injected automatically.
