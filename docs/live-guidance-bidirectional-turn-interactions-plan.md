# Bidirectional Turn Interactions — Implementation Plan

Status: DESIGN ONLY — no feature implementation in this Turn  
Repository: `/var/lib/developer/repositories/remote-repository-runtime-developer`  
Branch audited: `codex/linux-server`  
Source baseline audited: `2f6dc233321c03cf7fd2cbc88f88c90d4210514c`  
Current product contract version observed: `2.5.7`

## 1. Goal

Generalize the existing **Live Guidance** feature into one bidirectional, Turn-scoped interaction lifecycle.

The existing direction remains:

**Owner → Model**
- owner writes Guidance inside the active Turn;
- the next exact Turn-correlated Developer result delivers it;
- the model answers normally and persists the same answer;
- the interaction remains part of that Turn's history.

Add the exact reverse direction:

**Model → Owner**
- while working, the model can request owner input such as a 2FA code, confirmation, missing identifier, or other information unavailable through tools;
- the request appears in a dedicated, highly visible section inside that same Turn;
- the Turn does not stop merely because the request is pending;
- the model continues all independent work;
- the owner answers the exact request;
- that answer is bound to the exact request ID;
- the next exact Turn-correlated Developer result delivers the answer back to the model through the same central result/review lifecycle;
- the model uses the answer and continues.

There must be one architecture, not two parallel messaging systems.

## 2. Evidence from the current implementation

The design is based on the current source and the live product, not a hypothetical redesign.

### 2.1 Existing durable authority

`runner/src/repository_history.rs` currently owns:
- `turn_guidance` SQLite rows;
- active-Turn validation;
- ordered Guidance insertion;
- result-event delivery claims;
- exact `review.guidance_answers` validation;
- answer persistence;
- clear/delete semantics;
- an IMMEDIATE-transaction finalization barrier.

The finalization path already guarantees that owner Guidance cannot be accepted immediately before a successful model finalization and then be skipped.

### 2.2 Existing delivery authority

The current common MCP result path centrally prepends Live Guidance. Individual child tools do not implement Guidance themselves.

That central boundary must remain the only model-delivery boundary.

### 2.3 Existing model continuation authority

Developer already has:
- `review_of` as exact previous-result binding;
- `review` as the structured continuation envelope;
- `turn_finalization` as the single continue/close authority.

The reverse direction must use this same orchestration contract.

### 2.4 Existing owner/UI live-update authority

Console/history refresh already uses repository-history reads plus generic repository revision notifications.

No additional WebSocket, SSE feed, polling loop, inbox, or client-side shadow store is required.

### 2.5 Existing child-task input mechanism is not the owner-facing feature

Developer also has `operation.input_required` and `manage_execution input_responses`.

Those belong to durable child MCP Task / operation lifecycle.

They must remain separate at the execution boundary.

If a child task requires input:
1. the model translates that need into a model→owner Turn Interaction;
2. the owner response returns through the Turn Interaction lifecycle;
3. the model supplies that value to the existing `manage_execution update/input_responses` path.

Do not expose child-task input machinery as another owner UI/channel.

## 3. Live UI audit

The public UI was inspected at:

`https://developer.7x0.ir`

The exact active Work Session Console was inspected at desktop width and at a 390×844 phone viewport.

Current expanded Turn structure is effectively:

1. Turn header
2. Live Guidance
3. User prompt
4. Execution log
5. Outputs summary / metadata

The execution log currently occupies a very large viewport region (including a 62vh mobile log window), so one active Turn becomes vertically dominant.

Adding an always-open “model questions” block would make this worse.

Therefore the reverse feature requires a Turn information-architecture cleanup at the same time.

## 4. Architectural decision: one neutral Turn Interaction authority

Do not add a second `model_requests` table beside `turn_guidance`.

Generalize the existing one-direction persistence into one neutral Turn Interaction authority.

Recommended canonical record:

```text
turn_interactions

interaction_id              TEXT PRIMARY KEY
turn_id                     TEXT NOT NULL
ordinal                     INTEGER NOT NULL
direction                   owner_to_model | model_to_owner
prompt_text                 TEXT NOT NULL
created_at                  INTEGER NOT NULL

input_mode                  text | secret
close_after_response        BOOLEAN

response_text               TEXT NULL
responded_at                INTEGER NULL

model_delivery_event_id     TEXT NULL
model_acknowledged_at       INTEGER NULL
```

### Field meaning

#### `interaction_id`
Opaque Developer-generated identity.

The model must never invent it.

#### `direction`

`owner_to_model`
- existing Live Guidance;
- `prompt_text` is the owner's Guidance;
- `response_text` is the model's reply;
- `model_delivery_event_id` is the result that delivered the owner Guidance.

`model_to_owner`
- model request for owner input;
- `prompt_text` is the model's request;
- `response_text` is the owner's answer;
- `model_delivery_event_id` is the result that later delivered the owner's answer back to the model.

#### `input_mode`

`text`
- normal free-form owner response.

`secret`
- transient sensitive response such as a 2FA/OTP code;
- UI uses a masked field;
- history never re-renders the submitted plaintext value;
- plaintext is retained only until exact model delivery/acknowledgement is complete, then redacted/cleared while status/timestamps remain.

Do not use this path for static passwords, API tokens, or durable credentials; those remain in existing credential-specific product flows.

#### `close_after_response`
Applies to existing owner→model Guidance semantics.

Do not introduce a second stop/finalization flag for model→owner requests.

## 5. Migration

Use one migration from existing `turn_guidance` to the neutral authority.

Every existing Guidance row migrates as:

```text
direction = owner_to_model
prompt_text = owner_text
response_text = answer_text
model_delivery_event_id = delivered_event_id
```

Preserve:
- IDs where practical;
- Turn ordering;
- timestamps;
- close-after-response;
- historical answers.

Avoid a long-lived dual-write/dual-read period.

If one release needs a compatibility parser/projection, keep it bounded to that release and leave the neutral schema as the canonical source of truth.

## 6. Model-facing contract

The capability must be obvious from tool schema/description so the owner never has to tell the model that it exists.

Use one common optional object in the existing Turn orchestration envelope:

```json
{
  "turn_interactions": {
    "requests": [
      {
        "label": "Two-factor code",
        "prompt": "Enter the 6-digit verification code from your authenticator.",
        "input_mode": "secret"
      }
    ],
    "responses": [
      {
        "interaction_id": "ti_...",
        "text": "I checked the requested case and will keep the simpler path."
      }
    ]
  }
}
```

### `requests`

Created by the model.

Each item contains only:
- `label`: short UI-facing title;
- `prompt`: clear statement of what is needed and why;
- `input_mode`: `text` or `secret`.

Developer generates the interaction ID.

No model-generated request ID.

### `responses`

Used by the model to answer existing owner→model Guidance.

This replaces the one-direction conceptual role of `review.guidance_answers` in the canonical contract.

Each response contains:
- exact `interaction_id`;
- model response text.

The normal user-visible model response remains normal assistant commentary; the structured value is the durable copy used by Developer history.

## 7. Required schema description for models

The public schema description must communicate these rules directly and imperatively.

Normative wording:

> Use `turn_interactions.requests` only when owner input is genuinely required and cannot be obtained with available tools. Submit each request once, then continue every independent part of the Turn immediately. Do not poll, sleep, repeat the request, or stop unrelated work while waiting. Developer shows the request to the owner inside this Turn. When the owner answers, Developer automatically delivers the answer in a later exact Turn-correlated result with the same interaction ID and original request. Use that answer for that request and continue. Do not successfully finalize the Turn while required owner requests remain unresolved.

For responses:

> When the owner sends Live Guidance, respond normally in assistant commentary before continuing and persist the same reply in `turn_interactions.responses` using the exact delivered interaction ID.

This description is part of the product behavior, not optional documentation.

## 8. Result payload to the model

Use the same common result-stamping path as Live Guidance.

Do not implement this in individual tools.

Only inject Turn interaction context when the model has something actionable.

Recommended result shape:

```json
{
  "turn_interactions": {
    "history": [
      {
        "interaction_id": "ti_1",
        "direction": "owner_to_model",
        "prompt": "Use fewer diffs.",
        "response": "Understood."
      },
      {
        "interaction_id": "ti_2",
        "direction": "model_to_owner",
        "prompt": "Enter the 6-digit verification code.",
        "response_status": "answered"
      }
    ],
    "pending_for_model": [
      {
        "interaction_id": "ti_2",
        "kind": "owner_response",
        "request": "Enter the 6-digit verification code.",
        "response": "123456",
        "input_mode": "secret"
      }
    ]
  }
}
```

Rules:
- omit the entire object when there is nothing actionable for the model;
- current-Turn history only;
- never inject prior-Turn interaction history;
- secrets appear only in the one actionable result needed by the model;
- once acknowledged, secret plaintext is redacted from persistence/history.

For owner Guidance, `pending_for_model` identifies items requiring a model reply.

For owner responses to model requests, `pending_for_model` identifies the exact model request and the bound owner response.

## 9. Model→owner lifecycle

### 9.1 Model creates request

During a normal Turn continuation, the model emits:

```json
{
  "turn_interactions": {
    "requests": [
      {
        "label": "Two-factor code",
        "prompt": "Enter the current 6-digit code so I can finish this login.",
        "input_mode": "secret"
      }
    ]
  }
}
```

Developer:
1. validates exact active Turn;
2. creates server IDs in Turn order;
3. commits rows to the same history database;
4. publishes the existing repository revision notification;
5. continues the current tool operation normally.

The tool call must not become blocked merely because an owner request was created.

### 9.2 Model continues unrelated work

The model continues any independent:
- repository inspection;
- code work;
- other page navigation;
- hosted verification;
- planning;
- non-dependent operations.

It does not:
- call a polling tool;
- repeatedly ask;
- sleep;
- stop the Turn just to wait.

### 9.3 Owner sees request

The current Turn UI refreshes through the existing history observer.

The pending request appears in **Needs your input**.

No new realtime channel.

### 9.4 Owner answers

The owner response mutation requires:
- exact repository;
- Conversation;
- Turn;
- interaction ID.

The response is accepted only for an active same-Turn unresolved model request.

### 9.5 Owner answer reaches model

The next exact Turn-correlated Developer result atomically claims all ready owner responses.

If multiple answers are ready before the same claim, deliver them together in Turn order.

If another answer arrives after the claim, it belongs to the following result.

Do not debounce or delay tool results waiting for possible extra owner responses.

### 9.6 Model consumes answer

The result includes:
- interaction ID;
- original request;
- exact owner response.

The model uses it and continues.

The next exact `review_of` acknowledges that the result was processed.

For `secret` interactions, this acknowledgement triggers plaintext redaction/clearing.

## 10. Finalization

Normal work is allowed while model→owner requests are pending.

Successful Turn completion is not.

Generalize the current atomic finalization barrier:

### Before successful model finalization

One IMMEDIATE transaction determines:

1. Is there new owner→model Guidance?
   - claim it;
   - keep Turn active;
   - return it to model.

2. Is there a model→owner request with an owner response ready but not yet delivered?
   - claim the response;
   - keep Turn active;
   - return it to model.

3. Is there a model→owner request still waiting for the owner?
   - keep Turn active;
   - return a concise “waiting for owner input” terminal result;
   - do not mark the Turn completed.

4. Otherwise:
   - complete the Turn atomically.

A durably accepted interaction must never be skipped by successful completion.

Owner-driven interruption/close may still end the Turn as interrupted; unresolved requests remain historical state, not false completion.

## 11. Turn deletion

Deleting a Turn deletes its Turn Interaction history.

Preserve existing artifact semantics:
- disposable logs/history are removed;
- artifact-bearing Turn tombstones may remain;
- retained artifacts remain in Preview;
- interaction rows must also be explicitly removed in the artifact-preserving tombstone path.

## 12. Console UI redesign

### 12.1 Turn header

A Turn card header must remain compact even when the body is open.

Show:
- status: LIVE / DONE / interrupted;
- concise Turn title/excerpt;
- elapsed or completed time;
- compact badges:
  - `Needs you N`
  - `Guidance N`
  - `Logs N`
  - `Outputs N`

Move raw Conversation/Turn IDs into **Technical details**.

Do not make IDs primary visual content.

### 12.2 Internal disclosure order

Inside an expanded Turn:

1. **Needs your input**
2. **Live Guidance**
3. **User prompt**
4. **Execution log**
5. **Outputs**
6. **Technical details**

Each is independently expandable.

Do not nest unrelated content inside one giant body.

### 12.3 Needs your input

This is the reverse-direction owner UI.

Behavior:
- pending count > 0 → section automatically opens;
- header receives a visible attention treatment and `Needs you N` badge;
- clicking the header badge scrolls/focuses this section;
- resolved history remains readable but may collapse;
- completed Turns show history only, never response controls.

Request card:

```text
Two-factor code                        Waiting for you
Enter the current 6-digit code so I can finish this login.

[ ••••••                                     ]

[ Send answer ]
```

After secret submission:

```text
Two-factor code                        Answered securely
Enter the current 6-digit code so I can finish this login.

Your response was delivered securely. The value is not shown in history.
```

Text mode shows the historical owner response normally.

Multiple requests are separate cards.

### 12.4 Live Guidance

Keep the existing owner→model chat/composer.

It is a separate disclosure section, not a repository tab.

Preserve:
- owner/model chat thread;
- draft text;
- cursor/focus/selection;
- default “Respond and continue normally”;
- close-after-response radio;
- Ctrl/Cmd+Enter behavior;
- existing live refresh.

If an owner Guidance message is waiting for model, the section may auto-open.

Otherwise respect the user's current disclosure choice.

### 12.5 User prompt

Collapsed by default after first inspection.

Collapsed summary shows:
- `User prompt`;
- first useful line/compact excerpt.

Full prompt loads/displays only on expansion.

### 12.6 Execution log

The log must no longer dominate every expanded Turn.

Mobile:
- collapsed by default;
- collapsed header shows live state, loaded/total counts, and latest meaningful activity summary;
- when opened, keep existing lazy paging and log detail behavior.

Desktop:
- remember the user's disclosure state for the page session;
- do not force it open on every live refresh.

Do not remove log functionality.

### 12.7 Outputs

Show a compact summary:
- output count;
- small names where useful;
- `View in Preview`.

Do not recreate Preview management inside Console.

### 12.8 Technical details

Contains:
- Conversation ID;
- Turn ID;
- raw metadata;
- diagnostic details.

Collapsed by default.

## 13. Mobile contract

Audited viewport: 390×844.

Requirements:
- one-column Turn content;
- no horizontal scrolling;
- minimum 44px touch controls;
- pending **Needs your input** opens first;
- all nonurgent sections default collapsed;
- textarea/input uses full available width;
- action buttons use full width where needed;
- long paths/URLs wrap or truncate safely;
- opening one section must not force others open;
- live refresh must not move focus or collapse/open sections unexpectedly.

## 14. Disclosure-state persistence

Disclosure state is UI state, not repository semantic state.

Recommended:
- keyed by Turn ID and section name;
- held in current page/session state;
- preserved across live history refreshes;
- reset naturally when the page/session ends.

Do not store section-open state in SQLite.

## 15. Existing Preview relationship

Keep Preview as the dedicated repository output-management tab.

Console only links/summarizes outputs.

Do not mix Preview redesign into this feature unless a concrete regression is discovered.

## 16. Performance

Do not inject interaction history into every tool result.

Only actionable interaction updates cause injection.

Repository-history reads remain Turn-scoped.

No:
- background polling;
- second SSE stream;
- second client cache;
- message broker;
- queue;
- per-tool query logic.

Expected runtime overhead is one small SQLite query/transaction at existing result/finalization boundaries.

## 17. Security

### Secret mode

Use for:
- OTP / 2FA codes;
- short-lived step-up values.

Do not use for:
- long-lived passwords;
- API tokens;
- private keys.

Secret UI:
- password-style input;
- no echo after submission;
- no copy-back from history.

Secret persistence:
- same Turn Interaction table;
- value retained only until exact model delivery + review acknowledgement;
- then plaintext cleared/redacted;
- request metadata/status remains auditable.

No second secret store is introduced for this feature.

## 18. Implementation workstreams

Canonical Shrimp tasks:

1. **Generalize Turn interaction persistence**  
   ID: `c650c263-0d4a-4d15-a727-d98b514593fe`

2. **Unify model-owner orchestration contract**  
   ID: `f1ab8f47-8f16-4594-a008-631861ab0400`

3. **Expose owner request response through existing history API**  
   ID: `bf5dc27a-57bb-46f3-a11f-1eb42bbb2596`

4. **Redesign Console Turn workspace and owner-input UX**  
   ID: `3a84ef96-2f26-4ae5-aabd-3a1931a06e5a`

5. **Add focused contract, lifecycle and UI verification**  
   ID: `a3acd572-f010-477e-b2b6-c21a549eabbf`

Shrimp remains the task-state authority. This document is the human-readable design contract derived from that plan.

## 19. Focused verification

### Persistence
- migration preserves existing Live Guidance;
- owner_to_model and model_to_owner remain Turn-scoped;
- exact interaction ID binding;
- multi-request ordering;
- no cross-Turn leakage;
- Turn deletion removes interaction history;
- secret value redacts after model acknowledgement.

### Model flow
- model creates one owner request on a normal continuation;
- ordinary tool calls continue while request waits;
- no polling/repeat requirement;
- owner response appears on next exact Turn result;
- two ready owner responses batch in order;
- late response belongs to following result;
- result includes original request + exact bound answer.

### Finalization
- unresolved owner request blocks successful completion;
- ready owner response is flushed before completion;
- late owner Guidance retains existing atomic finalization behavior;
- owner interruption can close without falsely marking success.

### UI
- pending Needs-your-input auto-opens;
- response binds to exact card/request;
- secret response never re-renders plaintext;
- Live Guidance draft/focus survives refresh;
- disclosure states survive live refresh;
- mobile 390px no overflow;
- execution log is not forced open on mobile;
- completed Turn is compact/read-only.

### Regression
- Preview unchanged;
- current Live Guidance behavior remains valid;
- existing child-task `operation.input_required` continues to work.

## 20. Delivery discipline for future implementation

During implementation:
- cheap local sanitation only;
- smallest invalidated hosted GitHub Actions gate;
- reuse still-valid evidence;
- no repeated full verification/builds.

When the combined candidate is stable:
1. finalize version/release metadata;
2. freeze exact SHA;
3. one full hosted verify;
4. one canonical build;
5. deploy/promote the exact artifact;
6. one concise live acceptance covering both interaction directions + mobile Turn UX;
7. release the same accepted artifact.

## 21. Definition of Done

The feature is complete only when:

- owner→model Live Guidance still works;
- model→owner requests use the same Turn Interaction authority;
- the model can keep unrelated work running while waiting;
- the owner sees pending requests prominently inside the exact Turn;
- owner responses bind to exact server-generated interaction IDs;
- responses return through the same central result path;
- model schema makes the capability and no-poll/no-stop behavior explicit;
- finalization cannot skip pending interactions;
- secrets are masked and redacted after consumption;
- Turn history remains Turn-scoped and does not become Memory;
- every Turn internal section is independently expandable;
- active mobile Turns remain compact and usable;
- Preview remains the output-management surface;
- no parallel inbox, queue, realtime transport, request tool, or second history authority exists.
