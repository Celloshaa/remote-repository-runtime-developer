# Bidirectional Live Guidance — minimal in-place implementation plan

Status: DESIGN ONLY — no feature implementation in this Turn
Repository: `/var/lib/developer/repositories/remote-repository-runtime-developer`
Branch: `codex/linux-server`
Simplicity audit baseline: current repository source at the time of this revision

## 1. Goal

Extend the existing **Live Guidance** feature in both directions without creating a new interaction subsystem.

Existing direction stays unchanged:

**Owner → Model**
- owner sends Live Guidance inside the active Turn;
- the next exact Turn-correlated Developer result delivers it;
- the model replies normally and persists the same reply through `review.guidance_answers`;
- the thread remains scoped to that Turn.

Add the reverse direction:

**Model → Owner**
- the model can request owner input such as a 2FA code or missing value;
- the request appears in a distinct **Needs your input** section inside that same Turn;
- the model continues all independent work;
- the owner answers the exact request;
- the answer is delivered back on the next exact Turn-correlated Developer result;
- if independent work is exhausted before the owner answers, finalization is the only wait point and waits event-driven rather than polling.

There is still one Live Guidance lifecycle, one repository-history authority, one result path and one Turn finalization path.

## 2. Simplicity verdict

The previous design generalized Live Guidance into a new conceptual `Turn Interaction` subsystem and proposed renaming/migrating the persistence and public contract.

That is unnecessary.

Current source already provides almost every required primitive in `turn_guidance`:

- stable `guidance_id`;
- Turn ordering;
- exact active-Turn validation;
- exact result-event delivery claims;
- response persistence;
- exact `review_of` binding;
- clear/delete semantics;
- finalization race protection;
- central result injection;
- live repository-history refresh.

The simplest correct implementation is therefore:

> **extend `turn_guidance` in place and preserve the existing Live Guidance contract wherever possible.**

Do **not**:
- rename the table to `turn_interactions`;
- create a second model-request table;
- create a request-owner-input tool;
- replace `guidance_answers`;
- add another realtime channel;
- add polling;
- add a queue/broker;
- add an acknowledgement table/timestamp;
- create a second owner-response endpoint family.

## 3. Minimal persistence change

Keep the existing table and existing columns.

Current storage remains authoritative:

```text
turn_guidance
guidance_id
turn_id
ordinal
created_at
owner_text
close_after_response
delivered_event_id
answer_text
answered_at
```

Add only:

```text
direction   TEXT NOT NULL DEFAULT 'owner_to_model'
input_mode  TEXT NOT NULL DEFAULT 'text'
```

Allowed values:

```text
direction: owner_to_model | model_to_owner
input_mode: text | secret
```

### Why keep the legacy `owner_text` SQLite column

Renaming the column or rebuilding the table adds migration risk without changing runtime behavior.

For clarity, Rust/UI DTO code may expose the field as `message_text` while SQL continues reading/writing the legacy `owner_text` column.

That is intentionally cheaper than a schema rename.

### Field semantics by direction

#### owner_to_model

Existing semantics remain unchanged:

- `owner_text`: owner Guidance
- `answer_text`: model reply
- `answered_at`: model reply time
- `delivered_event_id`: exact result that delivered the owner message to the model
- `close_after_response`: existing owner close request

#### model_to_owner

Reuse the same row:

- `owner_text`: model request text (legacy storage name only)
- `answer_text`: owner response
- `answered_at`: owner response time
- `delivered_event_id`: exact result that delivered the owner response back to the model
- `close_after_response`: always false
- `input_mode`: text or secret

No extra request table and no second response record.

## 4. Model-facing contract

Preserve the existing `review.guidance_answers` field for owner→model replies.

Add exactly one new optional field to the same existing review envelope:

```json
{
  "owner_input_requests": [
    {
      "prompt": "Enter the current 6-digit verification code.",
      "input_mode": "secret"
    }
  ]
}
```

No top-level `turn_interactions` object.

No new tool.

No model-generated request ID.

Developer creates the normal opaque `guidance_id` when it persists each request.

### Required model instruction

The schema description must state:

> Use `owner_input_requests` only when owner input is genuinely required and cannot be obtained through available tools. Submit each request once, then continue every independent part of the Turn immediately. Do not poll, sleep, repeat the request, or stop unrelated work. Developer shows the request inside this Turn. When the owner answers, Developer delivers the exact request and bound response in a later Turn-correlated result. Do not successfully finalize while required owner input remains unresolved.

Existing Guidance wording remains:

> When owner Live Guidance is delivered, reply normally in assistant commentary and persist the same reply in `review.guidance_answers`.

## 5. Request creation

When an exact Turn-scoped call contains `review.owner_input_requests`:

1. validate the review normally;
2. validate each request is non-empty and input_mode is valid;
3. in the same existing repository-history review application, insert `turn_guidance` rows with:
   - `direction=model_to_owner`;
   - `owner_text=prompt`;
   - `input_mode`;
   - `close_after_response=false`;
4. publish the existing repository-history revision notification;
5. continue the called tool normally.

Do not create a separate activity type or request service.

## 6. Owner response

Extend the existing Guidance owner API/mutation rather than adding a new endpoint family.

The owner response must identify the exact:

- repository/workspace;
- Conversation;
- Turn;
- `guidance_id`.

Accept only a row that is:

- `direction=model_to_owner`;
- in the exact active Turn;
- not already answered.

Persist:

```text
answer_text = owner response
answered_at = now
```

The same existing repository-change notification refreshes the Console UI.

No websocket/SSE/polling addition.

## 7. Delivery back to the model

Keep the existing common result-stamping path in `runner/src/mcp_server.rs`.

Do not modify individual child tools.

Existing owner Guidance thread injection remains intact.

Extend the same Guidance payload only when owner responses are actionable:

```json
{
  "guidance": {
    "thread": [
      {
        "id": "existing-owner-guidance-id",
        "owner": "Use fewer diffs.",
        "answer": "Understood."
      }
    ],
    "owner_responses": [
      {
        "guidance_id": "model-request-id",
        "request": "Enter the current 6-digit verification code.",
        "response": "123456",
        "input_mode": "secret"
      }
    ]
  }
}
```

Rules:

- `thread` keeps current owner→model behavior;
- `owner_responses` contains only model→owner rows whose owner response is ready for this exact result;
- claim each ready response by setting its existing `delivered_event_id`;
- include the original request beside the answer;
- if several responses are ready, deliver them together in Turn order;
- no prior-Turn data;
- no continuous history injection.

This preserves the current result contract shape instead of introducing a new general interaction protocol.

## 8. Secret input

Use `input_mode=secret` only for transient values such as OTP/2FA codes.

UI:
- password-style input;
- never show submitted plaintext in historical view;
- after submit show only a resolved status such as `Answered securely`.

Persistence:
- temporarily store the response in the existing `answer_text`;
- deliver it once through the exact model result;
- when the model's next exact `review_of` acknowledges that result, clear `answer_text`;
- keep `answered_at` and `delivered_event_id` so the row remains resolved.

No `model_acknowledged_at` column is needed.

For model→owner rows, resolved state is therefore based on `answered_at`, not solely on `answer_text IS NOT NULL`.

Long-lived passwords/API tokens remain outside this feature.

## 9. Finalization and waiting

Reuse the current `finalize_turn_transaction` IMMEDIATE transaction.

Before successful model completion it checks, in order:

1. **New owner→model Guidance**
   - claim it using existing behavior;
   - keep Turn active;
   - deliver it.

2. **Answered model→owner request not yet delivered**
   - claim it with the current result event;
   - keep Turn active;
   - deliver the owner response.

3. **Model→owner request still waiting for owner**
   - do not complete the Turn.

4. Otherwise
   - complete atomically.

### Liveness when no independent work remains

The model should not poll.

If finalization reaches case 3, finalization becomes the only wait point:

- wait on the existing repository-history/revision notification mechanism;
- wake when owner response changes the Turn;
- re-enter the same finalization decision;
- remain cancellable through the normal tool-call cancellation path.

If the current native finalization code cannot yet await the existing notifier, add the smallest internal wait hook there.

Do **not** add:
- `await_owner_input`;
- a polling loop;
- a timer;
- a second realtime transport.

This is the minimum mechanism that lets the owner answer in the separate Turn UI even after the model has finished all unrelated work.

## 10. Child task input

Keep `operation.input_required` / `manage_execution input_responses` unchanged.

If a child task needs owner input:

1. model creates a normal model→owner Live Guidance request;
2. owner response returns through Live Guidance;
3. model passes it into the existing child-task input response mechanism.

No second owner-facing UI.

## 11. Turn deletion and Clear Guidance

Keep current semantics.

- Turn deletion deletes its `turn_guidance` rows, including artifact-preserving tombstone paths.
- Clear Guidance clears the same table.
- Do not allow clearing an active Turn while unresolved Guidance/request rows exist.
- Completed Turns are read-only.

## 12. Console UI

The visual design remains the previously audited one, but it is explicitly a projection of the existing Live Guidance rows.

Inside an expanded Turn:

1. **Needs your input**
2. **Live Guidance**
3. **User prompt**
4. **Execution log**
5. **Outputs**
6. **Technical details**

### Needs your input

Shows only `direction=model_to_owner`.

Pending rows:
- auto-expand;
- show `Needs you N` in Turn header;
- provide one response field per request;
- secret rows use masked input.

Resolved rows remain history.

### Live Guidance

Shows existing `direction=owner_to_model`.

Preserve current:
- chat thread;
- composer;
- draft/focus/selection;
- continue/close radio buttons;
- default continue behavior;
- keyboard behavior.

### Progressive disclosure

- mobile: nonurgent sections collapsed by default;
- execution log no longer dominates the Turn;
- desktop: remember local disclosure choices during the page session;
- disclosure state is React/page state only;
- prompt data already loaded by history is simply shown/hidden; do not add a backend lazy-fetch path;
- Outputs remains a compact link into the existing Preview tab.

No new Guidance top-level tab.

## 13. Rejected alternatives

### A. Rename/generalize into `turn_interactions`

Rejected.

It requires:
- table migration/rename;
- generated contract replacement;
- type renames;
- broad compatibility churn;

without adding behavior that the existing `turn_guidance` lifecycle cannot provide.

### B. Separate `model_requests` table

Rejected.

It duplicates:
- ordering;
- Turn ownership;
- response state;
- result delivery;
- finalization checks;
- deletion/history behavior.

### C. New request-owner-input tool

Rejected.

The model already has the exact Turn-scoped `review` continuation envelope.

A new tool would be a parallel control path.

### D. Reuse child `operation.input_required` as owner UI

Rejected.

That lifecycle belongs to child managed operations, not the model's Turn.

### E. Use logs as request storage

Rejected.

Logs are disposable observability data and do not naturally own response/finalization state.

### F. Poll for owner response

Rejected.

The repository already has change notification; finalization can wait on that single existing signal.

## 14. Why this is the minimum source change

The required product behavior cannot be achieved with **zero** persistence change because current rows cannot distinguish owner→model from model→owner.

The minimum durable change is therefore two columns on the existing table:

- `direction`;
- `input_mode`.

Everything else reuses existing columns and authorities.

The required model behavior cannot be achieved with **zero** contract change because the model currently has no field to create an owner request.

The minimum public contract change is therefore one optional field:

- `review.owner_input_requests`.

The required UI behavior cannot be achieved with **zero** UI change because the owner needs a distinct, noticeable response surface.

The minimum UI change is a second projection of the same Guidance rows plus disclosure controls around existing Turn sections.

No materially smaller design found in this codebase preserves all stated requirements.

## 15. Canonical Shrimp tasks

Only three tasks remain for this feature:

1. **Extend Live Guidance bidirectionally in place**
   `c650c263-0d4a-4d15-a727-d98b514593fe`

2. **Redesign Console Turn sections around bidirectional Live Guidance**
   `3a84ef96-2f26-4ae5-aabd-3a1931a06e5a`

3. **Verify bidirectional Live Guidance and compact Turn UX**
   `a3acd572-f010-477e-b2b6-c21a549eabbf`

The former separate orchestration-contract and owner-response-API tasks were removed because they were planning layers, not independent architectural authorities.

## 16. Focused verification

Runner:
- existing Live Guidance regressions unchanged;
- schema upgrade defaults old rows to owner_to_model/text;
- model request insertion via `owner_input_requests`;
- exact same-Turn answer binding;
- multiple requests in order;
- ready response delivered once;
- no cross-Turn leakage;
- finalization cannot skip Guidance/request rows;
- finalization waits event-driven when owner response is still pending;
- owner response wakes finalization;
- secret plaintext cleared after next exact review acknowledgement;
- child operation input behavior unchanged.

UI:
- pending Needs-your-input is prominent and open;
- same-row response binding;
- Live Guidance composer state survives live refresh;
- independent Turn disclosures;
- mobile 390px no overflow;
- execution log collapsed by default on mobile;
- completed Turn read-only.

## 17. Delivery discipline

During implementation:
- edit one bounded batch;
- local text/diff sanitation only;
- smallest invalidated hosted generated/Runner/UI gate;
- failure-localized rerun only.

Stable candidate:
- finalize version metadata;
- freeze exact SHA;
- one full hosted verify;
- one build;
- deploy/promote the exact artifact;
- one live acceptance;
- release the same accepted artifact.

## 18. Definition of Done

Complete only when:

- current owner→model Live Guidance still behaves exactly as before;
- model→owner requests use the same `turn_guidance` table and same Turn scope;
- only `direction` and `input_mode` were added for persistence;
- only `owner_input_requests` was added to the model review contract;
- no generic Turn Interaction subsystem exists;
- no second request table/API/tool/transport exists;
- model continues independent work while waiting;
- finalization waits event-driven when owner input is the only remaining dependency;
- owner answer returns through the existing common result path;
- secret response is masked and cleared after exact model acknowledgement;
- Console Turn remains compact and usable on mobile;
- Preview remains separate;
- no polling, queue, broker or parallel history authority exists.
