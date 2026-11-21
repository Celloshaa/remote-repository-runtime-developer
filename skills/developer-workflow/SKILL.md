---
name: developer-workflow
description: Record exact user requests, ordered turns, verified outcomes and lazy repository history when using Developer MCP from ChatGPT, Codex or another MCP host.
---

Use this workflow for requests that use Developer repository tools.

1. Begin each user request with `open_repository`. Copy the exact current user message into `user_prompt`; do not summarize it. Supply a fresh `interaction_id`, and reuse that ID only when retrying this same request. Host metadata identifies the conversation but does not supply the prompt text.
2. Keep the returned `conversation_id`, `turn_id`, `lease` and `work_session` for their respective purposes. With ChatGPT, the server resolves the repository conversation from host metadata. Never invent or copy host metadata into arguments. Other hosts explicitly pass the returned `conversation_id` to resume a prior conversation.
3. Pass the returned `turn_id` to `invoke`. Reuse it for work on this request. A new user request starts a new turn via `open_repository`, even if its text repeats an earlier prompt. Releasing a lease does not start a new conversation.
4. Review actual tool results. Independently record new findings, decisions, milestones, verification, blockers and continuation. Carry the exact prior event link as `review_of`, the structured review, changed `handoff_delta` fields and `next_action` with useful work; do not make an acknowledgement-only call. Runner Memory stores only verified stable machine-operation facts, never repository plans, project decisions, credentials or transient errors.
5. Before the final user-visible answer, call `finalize_turn` once with `turn_id`, truthful `outcome`, concise `final_summary`, verification and handoff state. It records the semantic final state and keeps the lease available. A retry must preserve the same final state. Release execution ownership with `close_repository` when finished. A convenience close may also finalize the turn; do not finalize it twice with different outcomes.
6. Read history progressively: `query_history` defaults to turn headers; `view=conversations` lists repository chats; `conversation_id` selects a prior chat. Use `scope=repository` without `turn_id` to page headers or selected evidence across all chats. Follow `next_cursor` for more turns, then use each row’s conversation/turn IDs and evidence cursor for older logs/artifacts. With `turn_id`, select `view=prompt`, `logs`, `artifacts` or `final_state` independently. Expand a single log with `read_log_item`. Keep inactive evidence lazy.
7. Use Developer-managed Browser tools. Normal proxied pages use the persistent Developer profile and Runner network configuration. Direct pages require an explicit owner request. A configuration mismatch requires a managed Browser restart; do not bypass it by starting arbitrary Chrome/CDP processes. Distinguish Browser child/page/navigation errors from Runner health, and rediscover handles after reported recovery.

Developer cannot record user messages that never invoke its MCP tools, automatically receive the complete ChatGPT transcript, or observe the final assistant message after it is sent. Never claim otherwise. Synthetic metadata tests and MCP Inspector do not prove real ChatGPT session correlation; that requires separate real-host acceptance.

Retain a returned `handoff_sha256` only with the Handoff body it identifies. Supply it as `known_handoff_sha256` on a later open to omit an unchanged body. Omit the known hash whenever that body is unavailable or a full refresh is needed.

Use the public `manage_mcp`, `manage_skills` and `manage_components` tools directly for Runner-global package/configuration administration; no repository or lease is required. Provider repository execution binding controls its working context, never package ownership or enabled membership. Keep repository tool work within a Turn.
