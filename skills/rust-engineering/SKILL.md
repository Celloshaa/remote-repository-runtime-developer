---
description: Rust implementation and verification guidance for Developer repository work.
---

# Rust Engineering

Use ordinary Rust ownership, RAII, typed errors, and narrow module boundaries. Prefer standard library and existing dependencies over new abstractions.

For async/process work:
- make cancellation and child reaping explicit;
- never hold a mutex across unrelated slow work;
- use counted/RAII permits only for real shared-state conflicts;
- keep process-group ownership clear for long-running commands.

For edits, use LSP hover/definition/references when type or call semantics are unclear and diagnostics on changed Rust before completion.

Verification order: focused unit test -> affected package tests/check -> broader release gate only at milestones. Do not repeat expensive unaffected stages after a local correction.

Tests should prove observable behavior and lifecycle invariants rather than implementation trivia.
