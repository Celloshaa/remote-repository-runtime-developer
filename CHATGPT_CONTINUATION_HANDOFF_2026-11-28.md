# ChatGPT Continuation Handoff — Developer
Date: 2026-11-28
Purpose: fresh-chat onboarding and continuation after the shared-connector/Linux work.

This file is a conversation-continuation handoff, not a replacement for Shrimp task authority or repository-native planning. Read it first in a new ChatGPT conversation, then verify every time-sensitive item against the live repository, GitHub, Developer Runners, and the existing Codex session before changing anything.

## Primary goal

Continue and finish the current Developer 2.4.15 Linux/shared-connector work with Linux `developer` as the primary/canonical acceptance target, while preserving Windows `arsham` compatibility and existing working state.

The product must be natural for a model to use without repeated user correction. Tool names, schemas, descriptions, errors, selected-Runner state, build policy, preview behavior, artifacts, logs, and UI should lead the model into the intended workflow automatically.

Canonical/heavy builds, packaging, consolidated CI, and release artifacts remain GitHub Actions work. Local machines should do only cheap focused validation when needed. Do not repeatedly run broad/full builds locally.

## Canonical local source and machines

Local Developer source:
`C:\Users\Arsham\Developer\Repositories\developer`

Registered Runners:
- `developer` — Linux server, direct HTTPS transport, intended primary/canonical always-on machine.
- `arsham` — Windows machine, Cloudflare Tunnel transport.

GitHub repository:
`Celloshaa/remote-repository-runtime-developer`

Current development branch used by Codex:
`codex/linux-server`

Local Windows installed runtime observed during the latest audit:
- Developer release path: `C:\Program Files\Developer D8\releases\2.4.15-r2`
- AppX: `Developer.D8 9.0.17.2`
- The recent ephemeral-workspace Turn fix was source/GitHub/Linux work; it had not rebuilt/replaced the installed Windows runtime at the time of the audit.

## Architecture invariants

Preserve these unless current verified source proves they were intentionally superseded:

1. Stable shared public entrypoint: `developer.7x0.ir`.
2. Cloudflare owns shared/public control-plane responsibilities only.
3. Each machine is an independent Runner.
4. Windows uses its existing Tunnel. Linux uses direct authenticated HTTPS.
5. After Runner selection, Runner owns product discovery, schemas, validation, and execution.
6. Edge must not duplicate the full Runner product catalog.
7. Existing leases remain bound to the Runner that created them.
8. Changing selected Runner affects future pre-lease work, never existing leases.
9. No silent machine failover.
10. Model-facing workflow must not require constructing or switching MCP URLs.
11. One shared connector should be enough for normal model use.
12. Lazy child-tool discovery is intentional and should remain.
13. Preview must produce secure public online links for model-started local web apps without requiring the user to ask repeatedly for a public URL.
14. Canonical builds/package artifacts belong on GitHub Actions.

## Shared connector status verified from real ChatGPT

The authenticated shared connector was refreshed and now exposes the broader high-level Developer surface in ChatGPT.

Confirmed visible tools include:
- `select_runner`
- `capabilities`
- `manage_projects`
- `manage_workspaces`
- `open_repository`
- `open_ephemeral_workspace`
- `query_history`
- `read_log_item`
- `invoke`
- `finalize_turn`
- `close_repository`
- `manage_runners`
- `get_logs`

The former ChatGPT problem where only `manage_runners/get_logs` were visible is fixed.

Normal model workflow is now intended to be:
`shared connector -> select Runner once -> open work -> lease -> lazy discover/invoke`

The model should not manipulate `?runner=...` URLs.

## Windows live acceptance already verified

Using the refreshed shared connector in ChatGPT:

1. `select_runner("arsham")` succeeded.
2. `manage_projects(action="list", runner="arsham")` returned the registered repositories.
3. `developer-local-2412` opened successfully through `open_repository`.
4. A real `arsham:` lease was returned.
5. `discover_tools` was available on that lease.
6. The repository was closed cleanly.
7. No connector URL change was needed.

Latest live Windows diagnosis observed:
- `reachable: true`
- `failure_layer: none`
- MCP probe `ok: true`
- HTTP `200`
- Tunnel healthy

An earlier 403 existed transiently, but the latest live acceptance showed Windows healthy. Recheck before final completion rather than relying on this historical result.

## Linux shared-connector acceptance and the real gap that was found

Linux `developer` selected successfully through the shared connector.

At the time of the ChatGPT test:
- Linux direct HTTPS MCP was healthy.
- `manage_projects(action="list", runner="developer")` returned no registered repositories.
- `open_ephemeral_workspace` succeeded and returned a real `developer:` lease.
- The response advertised `discover_tools`.

However, the next normal model step failed:

`invoke(tool="discover_tools", ...)`

returned:

`No active Turn; call open_repository with the exact current user_prompt first`

This exposed a contract/workflow inconsistency:
`open_ephemeral_workspace -> lease + discover_tools advertised -> invoke impossible because no Turn existed`.

Because Linux had no registered repository, `open_repository` was not a valid workaround.

## Codex fix for the Linux ephemeral Turn lifecycle

The existing Codex session responded to that exact ChatGPT acceptance failure.

The fix intentionally makes `open_ephemeral_workspace` a valid Turn entry point, parallel to `open_repository`.

The new intended flow is:

`select developer -> open_ephemeral_workspace(user_prompt, interaction_id) -> conversation_id + turn_id + work_session + lease -> invoke/discover -> finalize/close`

Observed source changes include:
- `runner/src/native.rs`
- `runner/src/contract.rs`
- generated contract surfaces such as `edge/src/contract.ts` and `ui/src/types/contract.ts`
- `skills/developer-workflow/SKILL.md`

The schema/guidance was changed so:
- `open_ephemeral_workspace` requires/carries the exact `user_prompt`.
- It returns `conversation_id`, `turn_id`, and `work_session`.
- `invoke` guidance now says a new Turn can begin via `open_repository` or `open_ephemeral_workspace`.
- The workflow skill documents repository and ephemeral-workspace Turn entry consistently.

A Linux regression test was added for:
- Turn creation
- child-tool invocation
- workspace reopen/resume with the same interaction identity
- preview/tool use
- clean close

## Recent Codex / GitHub activity from the latest hour

The active local Codex console was:
- title: `Complete Developer 2.4.13 activation | developer`
- Codex process observed under the local Windows session.

Codex explicitly reported:
- initial native regression failure while building the new workspace lifecycle test,
- a corrected provider-qualified file-tool identity,
- successful Linux regression,
- GitHub Actions package build started,
- usage limit reached before live Linux installation/restart/final ChatGPT-style acceptance could be completed.

Important recent branch commits include:
- `4111bec70367b646537bddbceabb5e2907646589` — Clarify the workspace prompt and invocation lifecycle in canonical schemas
- `d68a04a30104c4463862649d05568849590a1d79` — Start canonical Turn context when opening an ephemeral workspace
- `baeb30cf5c236954f8f6bef1e56c62a3e4171898` — Configure the mandatory file-provider fixture for workspace Turn regression
- `644c862bd504030f9a4d47b03210d198e089e01f` — Exercise workspace Turns with a functioning MCP file-provider fixture
- `eab03435293b880a9a1ec5a65ad6f301c6e5a95b` — Use the discovered provider-qualified tool identity in workspace regression

Linux native verification run:
- Run `46139674662`
- Completed successfully according to the Codex terminal.
- This is the regression that Codex described as passing Turn creation, child file-tool invocation, workspace reopen, and clean closure.

Canonical Linux package run:
- GitHub Actions run: `46140091876`
- Workflow: Linux native verification, package mode
- Head SHA: `eab03435293b880a9a1ec5a65ad6f301c6e5a95b`
- Final status: `completed / success`
- Package job: success
- Canonical build step: `Build release Runner once` succeeded
- Artifact: `developer-linux-release-x86_64`
- Artifact ID: `15261354085`
- Artifact digest: `sha256:6de5a79e92b7b349be25af63e63cd9afddd4d549819dd66c1576013f9961bb17`
- Artifact created: 2026-11-28T11:38:14Z

Codex hit its usage limit before it could finish the live Linux install/restart and the final model-style invocation check.

## Important contract/deployment-order risk

The ephemeral-workspace fix changes the shared/generated contract, including the contract hash.

During the audit, the local source showed a contract hash change while Windows was still running the older installed `2.4.15-r2` binaries.

Therefore do not blindly promote a new Edge/shared contract while leaving an incompatible Windows Runner behind.

Before final deployment/completion, prove one of these safe states:
- the new shared contract is backward-compatible with the currently installed Windows Runner; or
- Windows is updated in a coordinated order so both Runners and Edge agree.

Final acceptance must show both:
- Linux `developer`: healthy, shared connector works, workspace Turn + discover/invoke works.
- Windows `arsham`: healthy, MCP 200, repository/workspace open + discover/invoke works.

Do not introduce a new architecture to solve this. Preserve thin routing, Runner-owned product schemas, and lease affinity.

## Build and verification policy

Binding continuation policy:

- Do not perform heavy/canonical production builds locally on Linux or Windows.
- Use local machines only for cheap focused checks, read-only inspection, and narrowly scoped validation.
- Use GitHub Actions for canonical builds, consolidated CI, packaging, release artifacts, and hosted verification.
- Reuse exact successful artifacts rather than rebuilding unchanged source.
- If a source change invalidates an artifact, create the next canonical artifact on GitHub Actions.
- Avoid repeated broad runs after small fixes; rerun only invalidated gates, then one consolidated final verification.

## Product/model UX expectations that remain important

A feature is not complete merely because an endpoint returns 200.

The correct workflow must be obvious to a fresh model from:
- tool names
- descriptions
- schemas
- capability navigation
- errors
- returned state

The user should not have to repeatedly tell the model:
- use Linux
- do not build locally
- use GitHub Actions
- do not reselect the machine every time
- do not construct an MCP URL
- expose the app online
- give me the online URL rather than localhost
- use the existing Shrimp plan
- use the existing shared GitNexus/component installation

If the model starts a local web app and the user says “show it to me”, Developer should lead the model to return the secure online preview URL automatically.

## State/task authority

Shrimp remains task-state authority.

At the last local open:
- current task ID: `29a30957-c3b3-4816-8ca6-133975fbe043`
- name: `Resolve Linux deployment prerequisites and compatibility boundaries`
- status: `in_progress`

Do not create a second plan.

The local worktree is intentionally dirty with the large current Linux/shared-connector batch. Preserve unrelated work. Do not reset or clean it.

The existing `HANDOFF_CURRENT.md` was observed to contain stale/unrelated historical state in places. Do not trust it alone for this continuation. Use this file plus live source/GitHub/Codex evidence, while keeping Shrimp authoritative for task state.

## Required startup procedure in the next ChatGPT conversation

Before making any changes:

1. Select `arsham` only as needed to inspect the canonical local source/Codex terminal.
2. Open `developer-local-2412` read-only first.
3. Read this file completely.
4. Read current Shrimp task state.
5. Inspect current git status and the latest relevant GitHub commits on `codex/linux-server`.
6. Inspect GitHub Actions run `46140091876` and any newer runs.
7. Use Developer `manage_terminal` to read the existing Codex session.
8. Specifically reconstruct what Codex did during roughly the last hour. Do not rely only on this handoff; compare terminal logs, GitHub commits/runs, and repository changes.
9. Determine whether Codex resumed after the recorded usage-limit stop and whether the successful Linux artifact was installed.
10. Check current live Runner health for both `developer` and `arsham`.
11. Give the user a short, precise onboarding report before substantive mutation: what changed, what is live, what is not yet live, what Codex last did, and the exact remaining acceptance gates.

Do not ask the user to repeat context that can be recovered from these sources.

## Immediate continuation target

The first technical continuation target is Linux-first:

1. Confirm whether artifact `15261354085` / SHA256 `6de5a79e92b7b349be25af63e63cd9afddd4d549819dd66c1576013f9961bb17` has already been installed.
2. If not, use the existing verified GitHub Actions artifact and the existing deployment/update path. Do not rebuild it locally.
3. Preserve Linux configuration and credentials.
4. Restart only what is actually required to load the new Runner.
5. From the real shared ChatGPT connector, validate:
   - `select_runner("developer")`
   - `open_ephemeral_workspace` with exact current `user_prompt`
   - returned `turn_id`, `work_session`, and `developer:` lease
   - lazy discovery
   - invoke a real child tool such as the canonical file tool
   - preview/tool path if appropriate
   - finalize Turn
   - clean close
6. Reconnect/refresh and verify selected Runner persistence.
7. Recheck `arsham` MCP diagnosis is HTTP 200 and repository open/invoke still works.
8. Prove contract compatibility/deployment ordering across Edge, Linux, and Windows.
9. Continue the broader final acceptance only after these gates are genuinely green.

## Broader final acceptance after the immediate fix

The final Developer acceptance should eventually cover:
- shared connector model workflow
- Linux and Windows Runner switching/persistence
- repository and ephemeral workspace lifecycle
- tool discovery/invoke
- terminal
- files
- GitNexus
- Shrimp
- browser
- preview/public online links
- artifacts
- activity/logs/console
- online UI
- credentials metadata/controls
- components/skills
- GitHub Actions build/package/release flow
- fresh-install/reinstall completeness
- schema clarity and error quality

Linux is primary; Windows must remain compatible.

## Do not lose these user preferences

- Prefer evidence over assumptions.
- Read actual source/logs/live state instead of asking unnecessary questions.
- Avoid overengineering and duplicate architectures.
- Avoid duplicate tools/components/plans.
- Avoid repeated heavy builds/tests.
- Preserve working state and credentials.
- Keep model UX concise, explicit, and non-ambiguous.
- All canonical builds remain on GitHub Actions.
