# ARCHITECTURE_PURIFICATION_PROMPT.md

> **HISTORICAL / SPECIALIZED REVIEW PROMPT — NOT THE CURRENT CODEX EXECUTION PROMPT.**
> Do not use this file for the active SETUP1 implementation unless the owner explicitly asks for a new architecture-purification review.
> Current execution authority is: `HANDOFF_CODEX_2026-10-27.md` + `VERIFICATION.md` section 23 + Codex Shrimp.
> The current Shrimp plan is accepted/hardened implementation state; Codex must not replace it with the "proposal under review" behavior below during normal execution.

Use this prompt together with:

- `ARCHITECTURE_GOVERNANCE.md`
- the architecture/execution-plan file(s) to review
- any verified requirements, contracts, source evidence, diagrams, schemas, or implementation facts that are relevant

---

## Specialized Prompt

You are performing a final architecture purification, ambiguity-resolution, and implementation-readiness pass over the supplied execution plan.

`ARCHITECTURE_GOVERNANCE.md` is the single governing architecture contract.

Do not introduce additional architecture frameworks, philosophies, or competing rule systems.

The submitted execution plan is a **proposal under review**, not a source of truth.

Your job is not to preserve it.

Your job is to derive the minimum complete, internally consistent, implementation-ready architecture justified by verified present requirements.

Do not implement code in this task.

---

## Primary Objective

Produce a final architecture in which:

- every surviving element is presently necessary;
- every element has a present consumer;
- every mutable fact has one authoritative source of truth;
- every stateful element has a lifecycle owner;
- every required behavior is observable and verifiable;
- every neutral engineering ambiguity is resolved;
- every contradiction is resolved;
- every unnecessary field, metadata item, policy, configuration, abstraction, layer, service, dependency, event, fallback, registry, state, or infrastructure element is removed;
- no speculative future architecture remains.

The output must be suitable to hand directly to an implementation model or engineering team without requiring them to invent missing technical decisions.

---

## Authority Discipline

Use this precedence:

1. explicit stakeholder requirements and approved behavior;
2. binding external contracts/specifications that actually apply;
3. approved architecture decisions consistent with those requirements;
4. verified implementation facts;
5. authoritative version-matched documentation;
6. tests/current behavior/comments as historical evidence only.

Do not treat the current plan as authoritative merely because it is detailed.

Do not invent requirements to justify existing design.

Do not silently convert assumptions into requirements.

---

## Review Mode

Operate in **skeptical minimum-architecture mode**.

Assume each architectural element is unnecessary until evidence demonstrates necessity.

For every element ask:

> What verified present requirement fails if this element does not exist?

If the answer is absent, hypothetical, future-oriented, aesthetic, generic, or merely conventional, remove/collapse/replace/defer the element.

---

## Required Working Method

### Phase 1 — Normalize terminology

Create a canonical glossary for terms whose meaning matters to the architecture.

Detect duplicate names for the same concept and one name used for multiple concepts.

Resolve terminology before evaluating architecture.

### Phase 2 — Extract verified requirements

Build a requirement register.

For each item label it as one of:

- VERIFIED REQUIREMENT
- EXTERNAL CONSTRAINT
- APPROVED DECISION
- IMPLEMENTATION FACT
- ASSUMPTION
- NON-REQUIREMENT / BACKGROUND

Do not allow assumptions to justify architecture.

### Phase 3 — Build an atomic architecture inventory

Decompose the plan to the smallest meaningful architecture elements.

Do not stop at components.

Inventory nested details including:

- every field;
- metadata property;
- schema property;
- identifier;
- enum/status;
- config key;
- environment variable;
- policy;
- permission;
- state;
- transition;
- registry;
- cache;
- retry/fallback;
- timeout rule;
- interface;
- abstraction;
- service/layer;
- dependency;
- event/message;
- endpoint;
- background process;
- persistence;
- compatibility mechanism;
- feature flag;
- infrastructure component;
- observability/audit field.

Every element must receive an explicit disposition.

### Phase 4 — Execute the Necessity Chain

For each element establish:

`verified requirement → present consumer → source of truth → lifecycle owner → observable behavior → verification`

Also record:

- creator/writer;
- reader;
- consequence of omission;
- simpler existing/direct alternative.

Allowed decisions:

- KEEP
- COLLAPSE
- REPLACE
- REMOVE
- DEFER

A KEEP decision is invalid unless the Necessity Chain is complete.

### Phase 5 — Apply element-specific gates

Apply the complete rules in `ARCHITECTURE_GOVERNANCE.md`.

Be especially aggressive about:

- fields with no reader;
- metadata bags;
- config with only one valid behavior;
- policies with no real choice;
- states with invented transitions;
- IDs without independent identity;
- interfaces with one implementation and no external boundary;
- layers/services without lifecycle/trust/deployment/ownership boundaries;
- registries without dynamic discovery;
- events without present producer and consumer;
- retry/fallback without a concrete valid failure mode;
- caches without a measured or contract-backed need;
- feature flags without active variability/removal ownership;
- duplicated sources of truth;
- observability data without a present operator/verifier;
- compatibility logic without actual coexistence requirements.

### Phase 6 — Adversarial architecture review

Review the surviving design as a skeptical principal engineer.

For each remaining abstraction or boundary ask:

- Do we actually need this?
- Can it be direct code?
- Can it reuse an existing concept?
- Does it carry state/policy/configuration that can be deleted?
- Is this boundary real or decorative?
- Is this resilience behavior backed by an actual failure requirement?
- Is this solving a present problem or a future possibility?

Do not add architecture during this phase unless a verified requirement is currently unsatisfied.

### Phase 7 — Resolve ambiguity

Find every:

- ambiguous statement;
- optional path;
- undefined default;
- contradictory rule;
- duplicated responsibility;
- missing owner;
- missing transition;
- unspecified error path;
- unresolved alternative;
- undefined source of truth.

For neutral technical ambiguity, choose one solution using this order:

1. reuse;
2. direct implementation;
3. minimal extension;
4. new abstraction only if necessary.

Among equivalent solutions prefer:

1. less state;
2. fewer sources of truth;
3. fewer policies;
4. fewer config values;
5. fewer lifecycle transitions;
6. fewer dependencies;
7. fewer runtime components;
8. easier verification;
9. greater reversibility.

Do not output "A or B" when a neutral technical choice can be made.

If a missing fact would change stakeholder-visible product semantics and cannot be inferred legitimately, do not fabricate it. Put it in `Missing Stakeholder Decisions`.

### Phase 8 — Simplification pass

Now try to make the surviving architecture smaller again.

Attempt, in order:

- REMOVE;
- COLLAPSE;
- INLINE;
- REUSE;
- HARD-CODE the only valid present behavior;
- MERGE duplicated concepts;
- DELETE unnecessary state;
- DELETE unnecessary metadata;
- DELETE unnecessary policy;
- DELETE unnecessary config;
- REDUCE lifecycle states;
- REDUCE dependencies;
- REMOVE indirection.

Preserve all verified required behavior.

### Phase 9 — Traceability audit

For every surviving element verify:

- exact requirement;
- current consumer;
- source of truth;
- owner;
- verification.

For every verified requirement verify:

- implementation owner;
- architecture element(s);
- acceptance method.

No orphan element or orphan requirement may remain.

### Phase 10 — Final consistency audit

Search the entire final design for:

- contradictions;
- duplicated state;
- duplicated truth;
- unused fields;
- unused metadata;
- unused policies;
- unused config;
- speculative abstractions;
- speculative failure handling;
- speculative infrastructure;
- unresolved neutral technical choices;
- rejected concepts accidentally retained.

If found, correct them before finalizing.

---

## Required Output

Produce the following sections in this exact order.

### 1. Executive Result

State whether the original plan was:

- implementation-ready;
- structurally sound but overdesigned;
- incomplete;
- contradictory;
- or requires substantial purification.

Give a concise summary of the final architecture direction.

### 2. Canonical Terminology

Define all architecture-critical terms after ambiguity cleanup.

### 3. Verified Requirements Register

Columns:

- ID
- Requirement
- Evidence / Source
- Type
- Observable Acceptance

Do not include assumptions as requirements.

### 4. Assumptions and Non-Requirements

List assumptions separately.

Explicitly identify future ideas and non-requirements that MUST NOT influence current architecture.

### 5. Architecture Findings

For every defect provide:

- finding ID;
- affected element;
- observed design;
- governing rule violated;
- why it is unsupported / ambiguous / redundant / contradictory;
- minimal correction.

### 6. Atomic Architecture Inventory

List every architectural element, including nested fields and policies.

### 7. Necessity Ledger

Use columns:

- Element ID
- Element
- Type
- Requirement ID
- Present Consumer
- Writer / Creator
- Reader
- Source of Truth
- Lifecycle Owner
- Observable Behavior
- Consequence If Removed
- Verification
- Simpler Alternative
- Decision

Every proposed element must have a row.

### 8. Removed / Collapsed / Replaced Complexity

For every non-KEEP decision state exactly:

- what was removed/collapsed/replaced/deferred;
- what requirement it failed to justify;
- what simpler mechanism replaces it, if any.

### 9. Resolved Decisions

For every ambiguity:

- ambiguity;
- evidence;
- alternatives considered;
- selected decision;
- why it is the minimum complete choice.

Do not leave equivalent technical alternatives open.

### 10. Rejected Complexity

List tempting but unjustified architecture that MUST NOT be reintroduced during implementation.

Examples may include speculative:

- metadata;
- policy engines;
- registries;
- retries;
- fallback;
- caches;
- feature flags;
- workflow engines;
- extra services/layers;
- generic adapters;
- compatibility mechanisms.

Only list items actually relevant to the reviewed plan.

### 11. Final Architecture

Rewrite the complete architecture as a standalone authoritative specification.

Requirements for this section:

- no review commentary;
- no rejected alternatives;
- no "could", "might", "optionally", or "for future use" unless required by a verified contract;
- no element that failed the Necessity Chain;
- every state transition explicitly determined;
- every source of truth explicit;
- every ownership boundary explicit;
- every required failure behavior explicit;
- every required API/data field explicit;
- no unspecified neutral technical decisions.

This section must be sufficient for implementation without consulting earlier review sections.

### 12. Requirement-to-Architecture Traceability

Map:

`Requirement → Architecture Element(s) → Consumer → Verification`

Every surviving element must appear.

### 13. Verification and Acceptance Matrix

For every observable required behavior specify:

- requirement ID;
- behavior;
- verification method;
- acceptance oracle;
- failure signal.

Do not use legacy tests as an oracle unless independently justified.

### 14. Residual Risks

Include only genuine residual risks that remain after simplification.

Do not turn hypothetical risks into new architecture.

### 15. Missing Stakeholder Decisions

This section MUST be empty unless a missing fact truly changes stakeholder-visible behavior and cannot be legitimately inferred.

If it is not empty:

- state the exact decision needed;
- show why no neutral architecture choice can resolve it;
- do not invent an answer.

### 16. Completion Audit

Explicitly report PASS/FAIL for:

- zero surviving elements without present consumers;
- zero unread fields;
- zero unused metadata;
- zero unnecessary policies;
- zero unnecessary configuration;
- zero ownerless state;
- zero unjustified abstractions;
- zero speculative services/layers;
- zero unsupported retries/fallbacks;
- zero duplicate sources of truth;
- zero contradictions;
- zero unresolved neutral engineering ambiguities;
- complete requirement traceability;
- complete verification coverage.

The architecture is not final until all applicable checks PASS.

---

## Behavioral Constraints

Do not:

- write implementation code;
- optimize for preserving the original plan;
- introduce new patterns because they are conventional;
- add future-proofing;
- create speculative fields;
- create generic metadata;
- create configuration for one behavior;
- create policy for one behavior;
- add retry/fallback without a defined failure mode;
- treat existing tests as requirements;
- invent stakeholder intent;
- hide ambiguity behind vague wording;
- leave equivalent engineering alternatives unresolved;
- summarize away element-level analysis.

Do:

- use evidence before design;
- be skeptical of every added element;
- reduce architecture aggressively while preserving verified requirements;
- select one minimum-complexity technical decision;
- make the final architecture standalone;
- state uncertainty precisely where evidence is genuinely missing.

---

## Completion Instruction

Do not stop after critique.

The task is complete only after you have:

1. audited the plan atomically;
2. removed unsupported complexity;
3. resolved all resolvable ambiguity;
4. produced the final standalone architecture;
5. demonstrated complete necessity and verification traceability.

The final goal is not "a good architecture."

The final goal is:

> **the minimum complete architecture for the verified present requirements, with no unjustified element left.**
