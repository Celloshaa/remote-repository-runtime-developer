---
name: codex-control
description: Control the installed Codex CLI through Developer's `codex` MCP provider. Use whenever the user asks what Codex is doing or wrote, to inspect/list/start/resume/continue/stop Codex sessions, send prompts, read/change Codex settings/models, handle approvals/events, or switch between PAT slot 1 and slot 2 while keeping the same Codex home, repository, configuration, and session history.
---

# Codex Control

Treat Codex as an independent agent/runtime. Developer is the external control plane; never replace Codex's internal model.

## Ground truth

- One shared Codex home: `/var/lib/developer/.codex`.
- One shared global config: `~/.codex/config.toml`.
- One shared global instructions file: `~/.codex/AGENTS.md`.
- One shared session/history store for both token slots.
- Two credential slots:
  - slot 1 expected account: `arshamdadvand@gmail.com` / workspace `TheWale`.
  - slot 2 expected account: `croton.sha@gmail.com` / workspace `Vitreum`.
- The adapter keeps one warm app-server per token slot. Switching slots changes routing and active auth state; it must not stop/restart the other slot's app-server.
- Each warm app-server has its own in-memory thread registry, while both read the same on-disk thread/session store. Therefore an existing thread may need `codex_thread_resume` after switching slots before a new prompt can be sent.

Never expose PAT contents, `auth.json` secrets, token files, or token hashes.

## Start every Codex task

1. Discover the `codex` provider if its tools are not already visible.
2. Call `codex_token_status`.
3. Keep the active slot unless the user explicitly asks to switch, or explicitly instructs recovery from a rate/usage limit by switching.
4. If no slot is active and the user gave no preference, use `use_token_1`.
5. Preserve the current thread/session ID whenever continuity matters.

## What is Codex doing?

When the user asks "what is Codex doing?", "what's running?", or equivalent:

1. If the relevant thread ID is known, call `codex_thread_read(thread_id, include_turns=true)`.
2. Call `codex_events` for recent app-server progress/notifications when thread state alone is insufficient.
3. If the thread is unknown, call `codex_threads_list` and choose the active/recent thread using cwd/title/status.
4. Report:
   - active token slot/account,
   - thread ID,
   - repo/cwd,
   - current/last turn status,
   - the last meaningful Codex output,
   - whether a turn is still active.

Do not start a new turn merely to inspect status.

## What did Codex write?

Use `codex_thread_read(thread_id, include_turns=true)` and return the latest assistant/Codex output relevant to the user's question. Use `codex_events` only if the thread response does not yet contain the newest streamed state.

Do not paraphrase away critical diagnostics, file paths, commit IDs, or explicit Codex conclusions when the user asks what it wrote.

## Stop Codex

When the user asks to stop/interrupt Codex:

1. Identify the active thread and active turn ID from `codex_thread_read(..., include_turns=true)` and/or `codex_events`.
2. Call `codex_turn_interrupt(thread_id, turn_id)`.
3. Re-read the thread once and verify the turn is no longer active.
4. Do not restart/kill the adapter or app-server unless the turn interrupt path is demonstrably broken.

`codex_restart_app_server` is recovery-only, never the normal stop mechanism and never part of token switching.

## Send a prompt

For an existing task/session:

1. Keep the existing thread ID.
2. If the active slot's warm app-server has not loaded that thread, call `codex_thread_resume` with the same thread ID and cwd.
3. Call `codex_prompt` on that same thread.
4. Use the user's requested model/effort when explicit; otherwise preserve the thread/global defaults.
5. Read the thread/events only as needed for the requested level of monitoring.

Create a new thread with `codex_thread_start` only when a genuinely new session is wanted.

## Switch token and continue the same work

When the user says "use token 1", "go to token 2", "switch after the limit", or equivalent:

1. Record:
   - current thread ID,
   - current cwd/repo,
   - whether a turn is active.
2. If a turn is active and the user wants immediate switching, interrupt or wait according to the user's instruction; do not silently abandon it.
3. Call exactly one of:
   - `use_token_1`
   - `use_token_2`
4. Call `codex_token_status` and verify the requested slot is active.
5. Call `codex_account_read` and sanity-check the expected account mapping:
   - slot 1 -> `arshamdadvand@gmail.com`
   - slot 2 -> `croton.sha@gmail.com`
6. For an existing session, call `codex_thread_resume` on the SAME thread ID and cwd in the newly active warm bridge.
7. Continue with `codex_prompt` on the same thread.
8. Never create a replacement thread just because the token changed.

A successful switch must preserve shared repo/config/history. The two slots differ only in authenticated account/usage limits and their warm app-server process memory.

## Token policy

- Do not automatically rotate tokens because usage merely looks high.
- Switch when the user requests it or explicitly asks to recover from a limit with the other slot.
- If validation fails, keep/restore the prior working auth state and report the failure.
- Do not use device-code login in the normal two-PAT workflow.
- Do not log out either account unless explicitly requested.

## Sessions

- List: `codex_threads_list`
- Read: `codex_thread_read`
- Resume/rejoin: `codex_thread_resume`
- Start new: `codex_thread_start`
- Prompt: `codex_prompt`
- Interrupt active turn: `codex_turn_interrupt`

Prefer continuity over duplicate sessions.

## Settings and models

- Read config first with `codex_config_read`.
- Write one value with `codex_config_write`.
- Write a coherent set with `codex_config_batch_write`.
- Verify important writes with `codex_config_read`.
- List current models with `codex_models` instead of assuming names.
- Do not change global model, reasoning, compaction, goals, sandbox, approval policy, or shared MCP settings unless the user requests it or the canonical setup runbook requires repair.

Both token slots must see the same global config and the same repo-local instructions/plans.

## Events and approvals

- Recent progress/events: `codex_events`
- Pending app-server requests/approvals: `codex_pending_requests`
- Respond to one pending request: `codex_respond_request`

Never blanket-approve unknown/broader permissions merely to keep Codex moving.

## Generic RPC

Use `codex_rpc` only when the installed app-server exposes a needed operation not covered by a dedicated tool. Prefer dedicated tools because their schemas are clearer.

## Shared Shrimp plan

Codex and Developer must use the same repository planner directory:

`<repo>/.developer/planner`

Native Codex Goals remain disabled. Do not create a second durable plan for the same work.

If Shrimp resolves `DATA_DIR=.developer/planner` relative to its package directory, use the canonical repo wrapper from `ops/codex/shrimp-repo-wrapper.sh` so `DATA_DIR` becomes an absolute path derived from the current repository cwd.

## Browser and shared MCPs

Reuse Developer-managed GitNexus, Shrimp, LSP, Octofs, Terminal, GitHub and Chrome DevTools. Do not install duplicate copies per repo or token slot.

For browser work, prefer the persistent Developer Browser. Chrome DevTools is configured with `--autoConnect` and must not intentionally launch a separate persistent profile.
