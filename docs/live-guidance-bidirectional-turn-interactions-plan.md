# Bidirectional Live Guidance — functional lower-bound plan

Status: DESIGN ONLY — no feature implementation in this Turn

## 1. Goal

Keep Live Guidance inside one Developer Turn.

Required behavior:
- owner sends text to the model while the Turn is running;
- model replies in the same Turn thread;
- model can ask the owner for text while the same Turn is running;
- owner replies in the same Turn thread;
- neither direction creates another Conversation, tab, inbox, queue, memory system, or interaction subsystem.

The existing owner → model behavior remains unchanged. The only new product behavior is model → owner request/response.

## 2. Lower-bound architecture

Reuse the existing authorities:
- turn_guidance SQLite table;
- existing Turn ownership and ordering;
- existing repository-history live refresh;
- existing result injection;
- existing review.guidance_answers;
- existing owner /history?action=guidance route;
- existing finalization transaction;
- existing Turn delete / Clear Guidance behavior.

Do not create:
- turn_interactions;
- model_requests;
- another owner-response endpoint;
- another tool;
- another realtime channel;
- polling;
- a queue or broker;
- acknowledgement state;
- secret/input-mode state;
- a separate Guidance tab;
- a separate Needs-your-input data authority.

## 3. Persistence

Keep the current table and columns.

Add exactly one column:

    direction TEXT NOT NULL DEFAULT 'owner_to_model'

Allowed values: owner_to_model | model_to_owner.

No other persistence field is required.

owner_to_model keeps current semantics: owner_text is the owner message, answer_text is the model reply, answered_at is model reply time, delivered_event_id is the result that delivered the message, and close_after_response is unchanged.

model_to_owner reuses the same row: owner_text stores the model request text, answer_text stores the owner reply, answered_at stores owner reply time, delivered_event_id stores the result that delivered the owner reply back to the model, and close_after_response is false.

Do not rename existing columns merely for symmetry.

## 4. Model-facing contract

Keep review.guidance_answers for owner → model replies.

Add one optional field to the same existing review envelope:

    owner_input_requests: [{ prompt: string }]

That is the entire new model-facing input contract.

No title, input type, model-generated request ID, priority, timeout, acknowledgement field, or secret mode.

Developer creates the normal guidance_id when persisting the request.

Schema instruction:

> Use owner_input_requests when the current Turn needs a reply from the owner. Submit each request once and continue independent work. Developer keeps the request in this Turn and returns the owner's reply through the normal Turn result path.

## 5. Creating a model → owner request

When a normal exact Turn-scoped review contains owner_input_requests:
1. reject only empty prompt text;
2. insert one turn_guidance row per prompt with direction=model_to_owner;
3. notify the existing Turn/history revision;
4. continue the normal tool call.

No new lifecycle is introduced.

## 6. Owner reply

Reuse the existing owner POST /history?action=guidance.

Extend its body with one optional field:

    { owner_text: 'the reply', reply_to: 'guidance_id' }

Behavior:
- no reply_to → current owner → model Guidance send behavior;
- reply_to → update that exact unanswered model_to_owner row in the same active Turn: answer_text=owner_text and answered_at=now.

The existing close_after_response behavior applies only to ordinary owner → model Guidance.

No second endpoint or API family.

## 7. Delivery back to the model

Keep the existing common Turn-correlated result path. Do not modify individual tools.

Existing owner → model guidance.thread behavior remains unchanged.

Hard no-regression rule: every existing owner → model delivery/answer helper must explicitly scope itself to `direction='owner_to_model'` after the column exists. This includes `deliver_guidance`, `claimed_guidance`, `validate_guidance_answers`, `answer_guidance`, and the owner-message `guidance_payload` projection. A `model_to_owner` row must never be treated as an item that the model owes through `review.guidance_answers`.

The repository/UI history read remains the whole Turn thread across both directions. `clear_guidance` and Turn deletion also continue to clear both directions together.

When one or more model → owner rows have an owner reply not yet delivered to the model, claim them with the current result event using the existing delivered_event_id and return them in Turn order beside the original request text.

Minimal payload addition:

    guidance.owner_responses = [{ guidance_id, request, response }]

No cross-Turn data, repeated polling, or second delivery protocol.

## 8. Finalization

Reuse the current IMMEDIATE finalization transaction.

The current finalization claim for newly submitted owner Guidance must also be scoped to `direction='owner_to_model'`. Model → owner rows are handled only by the explicit cases below; do not broaden or replace the existing owner-message race barrier.

Before completing the Turn:
1. new owner → model Guidance → keep active and deliver using current behavior;
2. answered model → owner row waiting for model delivery → keep active and deliver;
3. unanswered model → owner row → do not complete;
4. otherwise finalize normally.

If case 3 is the only remaining dependency, wait on the existing Turn/session change notification and resume when the owner answers.

Do not add await_owner_input, polling, sleep/retry loops, timers, or another event channel.

This wait exists only because otherwise an owner reply arriving after the model becomes idle has no way to resume the same Turn.

## 9. UI

There is one section: Live Guidance.

Do not create a separate Guidance tab or a separate Needs-your-input section.

Render the same Turn thread in ordinal order.

owner_to_model:
    You: Please use the simpler path.
    Model: Understood.

model_to_owner pending:
    Model: I need the current value to continue.
    [ Reply… ] [ Send ]

model_to_owner answered:
    Model: I need the current value to continue.
    You: 123456

The normal owner Guidance composer remains at the bottom with the existing default continue / optional close radio choices.

If a model request is pending, open/keep open Live Guidance and show only a small Needs you N badge on the Turn header.

No second chat surface.

## 10. Mobile

Use the existing responsive Guidance layout.

Required only:
- one-column message flow;
- full-width reply/composer controls where needed;
- no horizontal overflow;
- live refresh must not clear drafts or steal focus.

Do not add a separate mobile interaction architecture.

## 11. Existing semantics remain

Keep current behavior for owner Guidance batching, review.guidance_answers, close-after-response, finalization barrier for newly submitted owner Guidance, Turn-scoped history, completed Turn read-only state, Clear Guidance, and Turn deletion deleting Guidance while retained artifacts survive.

## 12. Minimal verification

Prove only the new behavior plus no regression:
1. old rows default to owner_to_model;
2. current owner → model batching, exact-result replay, guidance_answers, close-after-response, and finalization race behavior stay unchanged;
3. owner → model delivery/answer/finalization helpers ignore model_to_owner rows;
4. model request creates one model_to_owner row;
5. request appears live in the same Guidance thread;
6. owner reply updates that exact row through the existing Guidance POST;
7. next exact Turn result delivers request + reply once;
8. multiple ready owner replies preserve Turn order;
9. unresolved model request prevents final completion and existing notifier wake resumes after reply;
10. history, Clear Guidance, and Turn deletion include both directions while no Guidance crosses into another Turn;
11. mobile thread remains usable.

No secret-mode, separate-section, or generic-interaction tests.

## 13. Implementation task

One implementation task is enough: Implement and verify bidirectional Live Guidance in place.

It includes persistence, review contract, existing owner route extension, common result delivery, finalization wait, and the one-thread UI.

Do not split backend/UI/verification into separate planning authorities unless implementation evidence later proves an independent blocker.

## 14. Definition of Done

Complete when all are true:
- one existing turn_guidance authority;
- one new persistence fact: direction;
- one new review field: owner_input_requests;
- one optional reply_to field on the existing owner Guidance POST;
- one Turn-scoped Live Guidance thread;
- owner ↔ model text works both directions;
- existing notifier/finalization path handles waiting;
- no secret/input-mode lifecycle;
- no second table/tool/endpoint/channel/tab/state machine.


## 15. Combined-candidate delivery boundary

This feature is delivered together with the repository Outputs/Preview task, not as a separate production release.

Fast path after both Shrimp tasks are implemented:
1. cheap source/diff sanitation and one post-edit GitNexus impact pass;
2. only the smallest invalidated GitHub-hosted verify scopes during iteration;
3. finalize the next patch version (`2.5.8` while current `release.toml` is `2.5.7`) and freeze/publish one exact source SHA;
4. one successful full hosted verify for that exact SHA;
5. one canonical GitHub build from that verified SHA;
6. download that exact artifact to the server and run isolated staging acceptance from a separate config directory/listener;
7. stop after staging acceptance is green.

Do **not** run `update-release.py`, change `/opt/developer/current`, stop/restart the current Developer service, promote the hosted production surface, dispatch release mode, advance `main`, or publish a GitHub Release before explicit owner approval. The owner will decide when to replace the currently running Developer.
