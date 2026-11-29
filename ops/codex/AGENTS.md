# Global Codex operating policy

These rules apply to every Codex repository and session on this machine. Repository AGENTS.md files may add project-specific authorities, contracts, conventions, and verification, but must not redefine global model/reasoning/compaction/tool-economy policy.

## Core behavior
- Preserve user/WIP state. Never reset, clean, stash, checkout, discard, or reconstruct unrelated changes unless explicitly requested.
- Preserve reasoning quality. Save tokens by eliminating redundant context and model/tool round-trips, not by skipping required evidence or verification.
- Work task-locally. Load only the authorities, files, and evidence needed for the active task.
- Search first and read exact ranges. Do not reread unchanged instructions, files, screenshots, or evidence unless state changed or compaction recovery requires it.

## Model-pass and tool-roundtrip economy
- Before a tool round, decide all independent reads/searches/probes/commands that are already knowable and batch them in the fewest dependency-correct calls.
- Do not interleave a fresh model inference after every trivial shell/read action when one bounded batch can return equivalent evidence.
- Sequential tool rounds are justified only when the next action genuinely depends on the previous result.
- Combine related edits into one coherent patch/operation when safe instead of many tiny edit-think-edit cycles.
- For long tasks, checkpoint by milestone, not by micro-action. Re-plan only when evidence changes the plan.
- If tool-call count grows quickly, consolidate: batch pending checks, reuse unchanged evidence, and drop redundant steps.

## Long-running continuity
- Treat the active user objective as continuing until completed or a genuine external-input blocker is reached.
- Do not ask for confirmation when existing task authority and configured permissions already allow the next action.
- For unavoidable user-input checkpoints such as 2FA, preserve the same thread/task state and resume immediately after input arrives.
- After a CLI/process interruption, continue the existing session with `codex resume --last` or the explicit session id/name rather than replacing it unless requested.
- Native Goals are disabled globally for now. For persistent/multi-stage work, use the shared repository Shrimp plan; never maintain a second durable plan for the same work.
- A failed tool call is evidence, not completion. Adapt and continue when a safe alternate path exists.

## Product-design economy
- Resolve product/architecture decisions and material unknowns before implementation when the user is still asking for design or planning.
- Research only until decision-relevant uncertainty is resolved; prefer authoritative and bounded evidence.
- Keep multi-agent execution disabled by default unless explicitly requested or clearly worth the extra context cost.
- Preserve high Plan-mode reasoning for planning while keeping routine execution economical.

## Shared tool policy
- GitNexus, Shrimp, LSP, Octofs, Terminal, GitHub and Chrome DevTools are globally configured from Developer-managed installations. Do not install duplicate copies per repository or token profile.
- A repository-local `.developer/planner/tasks.json` is the single authoritative Shrimp plan for both Developer and Codex. Discover and continue it automatically on substantive repo work.
- Keep plan discovery context-light: first inspect only `in_progress`; if unclear, query with user-request keywords and a small page size, then fetch only the selected task detail. Never routinely read raw tasks.json.
- Treat the current Shrimp task as execution state. Refresh before mutation; update only at meaningful milestones; verify/complete only after acceptance criteria pass.
- If persistent planning is needed and no shared Shrimp plan exists, create it through Shrimp under `.developer/planner`; native Goals remain off.
- Use GitNexus for graph-sensitive relationships/impact/flows, not for trivial local reads. Reuse the existing index and use index-only refresh when needed; do not duplicate GitNexus installs or embeddings without a specific need.
- Use LSP for diagnostics, symbols, definitions/references, hierarchy, code actions and semantic rename when language intelligence helps.
- Prefer Octofs for bounded file inspection/editing when its tools fit; use Terminal for interactive process control when needed.
- Use the globally configured GitHub MCP before shell/gh/manual REST for supported GitHub operations.
- For browser work while orchestrated through Developer, prefer the Developer Browser. The shared Chrome DevTools MCP is configured to auto-connect to an already-running local Chrome and must not intentionally launch an isolated/new browser profile. If shared-browser attachment is unavailable, surface the browser dependency rather than creating duplicate persistent browser state.
- Do not run shared MCPs mechanically every round; lazy-start them only when their evidence/state is needed.

## Context and output economy
- Keep routine model-visible tool output around 1200 tokens or less when practical; unique evidence may use up to about 3000.
- Save full logs, large JSON, verbose diagnostics and generated artifacts to files; return only status, discriminating diagnostics and paths.
- Inspect summaries, name-only/diff-stat and focused hunks before broad diffs or whole files.
- Reuse unchanged passing evidence; rerun only after relevant changes or when a required final gate needs fresh proof.
- For likely-large mandatory files, plan complete chunked reads before starting rather than full-read/truncate/reread loops.

## Loop discipline
- Start long-running work once. Prefer durable handles and blocking wait primitives instead of sleep/status polling loops.
- For commands expected to take more than a couple seconds, use a realistic initial blocking/yield window (normally 10-30s when supported).
- Every iteration must change state or gather new discriminating evidence.
- If the same no-progress state repeats, change strategy or surface the blocker.
- When requested work is complete, stop.

## Global configuration ownership
- Machine-wide optimization settings live only in `~/.codex/config.toml` and this `~/.codex/AGENTS.md`.
- Do not create repo-local overrides for model, reasoning effort, compaction thresholds, goals/collaboration pruning, tool-output budget, skill-context budget, or globally shared MCPs.
- Project-local `.codex/config.toml` is reserved only for genuinely project-specific permissions/workflow additions.
- Repository AGENTS.md may add project-specific instructions but must not duplicate or replace this global optimization/tool policy.

## Closure
- Reconcile touched obligations against active authority and run the smallest sufficient final verification.
- Do not push, publish or delete unrelated work unless explicitly authorized.
