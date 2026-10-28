---
description: Architecture evidence and simplification rules for shared or high-impact changes.
---

# Architecture Governance

Load this only when a change is architectural, shared, or high fan-in.

Use GitNexus graph evidence before structural changes. Inspect context and upstream/downstream impact for shared symbols, then choose the smallest boundary that satisfies the current task.

Keep one authority for each kind of state. Prefer direct ownership and explicit lifecycle over adapters, compatibility layers, registries, wrappers, or duplicated caches. Delete superseded paths in the same change when the cutover is intentionally clean.

Do not preserve old architecture merely because tests or comments still mention it. Update the consumers and tests to the final architecture instead.

Before completion, inspect the diff for accidental abstractions or unused state and run GitNexus detect_changes once.
