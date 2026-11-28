# Developer Current Handoff

## Canonical continuation point

Repository: `developer`
Development branch: `codex/linux-server`
Release branch: `main`
Canonical Shrimp task: `7352cae4-7525-4dc1-ae88-e4d692c61531`

This is the only text handoff. Do not create a parallel handoff or implementation plan.

## Non-negotiable delivery principles

Developer must remain simple, single-path, low-overhead, and resource-efficient.

- Local/Runner work: source editing, inspection/navigation, Git/source-state operations, and non-compiling sanitation only.
- Repository verification, build, packaging, and release: GitHub Actions only when a hosted path exists.
- Routine source publication is separate from executable CI and must not trigger CI by itself.
- Verify once for an exact SHA. Build consumes that exact-SHA verification evidence; it must not rerun the suite.
- Build the canonical artifact once. Release consumes the exact successful build/artifact identity; it must not rebuild, redownload, rehash, or duplicate unchanged artifact bytes.
- The single target updater is the only artifact-consumption/activation path. It verifies the artifact at the target boundary, activates it, health-checks it, and rolls back if required. No server build/test/package, no SSH-from-Actions, no self-hosted Actions, no second updater.
- No arbitrary repository-defined runtime limits. Duration is an observation signal, not a correctness gate.
- Whenever the model observes a hosted run/gate, if it is materially slower than comparable runs or unchanged across one meaningful observation with no evidence of progress, diagnose immediately: `active step -> logs -> process/fixture -> cache -> nearest comparable successful run`. Do not repeatedly poll unchanged status and do not add a runtime limit to mask unexplained slowness.

## Current source state

The published base before this final handoff turn is:

`af6ace50b8c1b87e5b3552edd875eb49969772b2`

That base already includes:

- the original hosted observability hang fix;
- fixes for the subsequently demonstrated Runner failures;
- the second shell-backed fixture lifecycle fix: synthetic stopped children are reaped before terminal-state observation while production no-timeout semantics remain unchanged;
- minimum-sufficient-evidence delivery flow;
- source-publication, permanent GitHub MCP, Browser/Preview/Turn UI, canonical build/release/updater work accumulated in the migration.

This final handoff turn adds the remaining process/runtime-awareness cleanup:

1. **All explicit `timeout-minutes` values are removed from `.github/workflows/developer-delivery.yml`.** No verify/build/release stage is intentionally capped by repository policy.
2. `skills/efficient-continuous-delivery/SKILL.md` now says not to impose repository-defined runtime limits merely to control waiting; abnormal duration triggers diagnosis instead of repeated polling.
3. `runner/src/mcp_server.rs` now carries a canonical `RUN_OBSERVATION_GUIDANCE` reminder and conditionally injects it into both visible and structured Post-tool review output when the nested observed tool is `manage_execution` or a GitHub workflow/run/job observation tool. Unrelated file/code tools do not get the reminder.
4. One focused mcp_server unit test covers that scoping.
5. There are no other text handoff files in the repository; only this `HANDOFF_CURRENT.md` is canonical. UI source files named around handoff are product code and remain untouched.

## Hosted-run history relevant to continuation

- `46176318238`: generated source passed; Runner gate reached the prior 10-minute repository timeout and exposed a remaining shell-backed test-process issue. GitHub cleanup killed `cargo`, `repository_runner`, and an orphan `sh`, proving it was not simply a slow build.
- `46177956927`: started on `af6ace5...`, but became obsolete when this final no-hardcoded-timeout/model-visible-guidance work began. Cancellation was accepted by GitHub (`202`). Do not use it as final evidence.

There should be **no active final-candidate verify run** at handoff. This is intentional: starting a verify before committing this handoff would create another obsolete SHA/run.

## What the next chat must do

1. Read this file completely, inspect current `git status`, current HEAD, and `origin/codex/linux-server`.
2. Confirm the worktree is clean and the final handoff/source commit is published exactly on `origin/codex/linux-server`.
3. Dispatch **one** canonical GitHub Actions `verify` for the exact current development HEAD. Do not start a second verify.
4. On every observation of that run, use the adaptive slow-run rule above. If duration is abnormal, diagnose; do not poll blindly.
5. If verify fails, patch only the demonstrated cause, publish the new exact SHA, and invalidate only evidence affected by that change.
6. When verify is green, dispatch **one build** for the same SHA. Build must consume prior verification evidence without rerunning verification.
7. When the one canonical artifact succeeds, dispatch **one release** using that exact artifact identity; no rebuild or duplicate artifact-byte verification.
8. Activate the same Actions artifact through the single target updater.
9. Perform only live acceptance that hosted/static evidence cannot prove, especially:
   - installed `/version` / source-build identity;
   - permanent GitHub MCP availability through Developer's own discovery;
   - actual per-Turn automatic source commit/push on the new runtime;
   - Browser persistent same-session behavior;
   - Preview close/reopen/stable identity;
   - Turn UI lifecycle/model access;
   - updater rollback safety if activation fails.
10. Only after deployed acceptance is green, retire any migration-only bootstrap path and mark the canonical task complete.

## Important operational note

The currently installed runtime may still predate some of the new automatic source-publication/GitHub-MCP behavior. Until the new artifact is deployed and accepted, migration publication may still require the documented bootstrap path. Do not create a second GitHub MCP, second updater, second branch flow, or parallel task/handoff authority.
