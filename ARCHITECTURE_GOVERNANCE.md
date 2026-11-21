# ARCHITECTURE_GOVERNANCE.md

Version: 1.0  
Purpose: Minimum-complete architecture governance and anti-overengineering contract  
Normative language: MUST, MUST NOT, SHOULD, SHOULD NOT, MAY are to be interpreted as normative requirements.

---

## 1. Purpose

This document is the single governing architecture contract for reviewing, designing, refining, or approving a software execution plan or architecture.

Its objective is not to make architecture more comprehensive, extensible, configurable, scalable, or sophisticated.

Its objective is to produce the **minimum complete architecture justified by verified present requirements**.

No architectural element is valid merely because it is common, conventional, elegant, reusable, future-proof, enterprise-ready, or potentially useful.

Every surviving element MUST be justified by present evidence and MUST participate in required observable behavior.

---

## 2. Single-Authority Rule

When this document is supplied to a model, reviewer, or agent, it MUST be treated as the single operational architecture-governance authority.

Other methodologies, architectural styles, prompt snippets, review agents, design philosophies, or community rules MAY be used as background evidence, but MUST NOT be introduced as parallel governing frameworks.

The reviewer MUST NOT create a conflict such as:

- YAGNI says one thing;
- Clean Architecture says another;
- a framework convention says another;
- an agent recommends another.

The governing decision rule is always this document.

External material may inform a decision only when it strengthens evidence for a verified requirement, contract, or constraint.

---

## 3. Authority and Evidence Precedence

Architecture decisions MUST be based on evidence in this order:

1. explicit stakeholder requirements and user-approved behavior;
2. binding external contracts, protocols, laws, standards, or platform requirements that actually apply;
3. approved architecture decisions that remain consistent with higher authorities;
4. verified current implementation facts when an implementation already exists;
5. authoritative version-matched dependency and platform documentation;
6. tests, snapshots, mocks, fixtures, examples, comments, and current behavior as historical evidence only unless independently justified.

An execution plan, architecture document, implementation, or test suite MUST NOT be treated as correct merely because it already exists.

A reviewer MUST distinguish:

- Verified Requirement
- External Constraint
- Approved Decision
- Implementation Fact
- Historical Evidence
- Assumption
- Finding
- Proposed Decision

An assumption MUST NOT silently become a requirement.

---

## 4. Core Invariant: Necessity Before Architecture

No architectural element MAY be introduced, retained, or expanded without demonstrated present necessity.

An element is **presently necessary** only when omitting it would cause at least one verified current requirement, binding contract, or approved required behavior to fail.

Future possibility, convenience, aesthetic symmetry, generic extensibility, hypothetical scale, imagined integrations, or speculative reuse are not necessity.

The default stance toward new architecture is skeptical:

> What verified requirement fails if this element does not exist?

If no concrete answer exists, the element MUST be removed, collapsed, replaced with a simpler form, or deferred.

---

## 5. The Necessity Chain

Every architectural element that remains MUST have a complete traceable chain:

**Stakeholder concern / external constraint  
→ verified requirement  
→ present consumer  
→ source of truth  
→ lifecycle owner  
→ observable behavior  
→ verification method**

The chain MUST be explicit enough to audit.

If any required link is absent, the element MUST NOT remain unless the reviewer can repair the chain using verified evidence already supplied.

The reviewer MUST NOT invent a requirement, consumer, lifecycle, policy, or behavior merely to justify an existing element.

---

## 6. What Counts as an Architectural Element

The Necessity Chain applies at every level, including nested and seemingly small details.

It includes, but is not limited to:

- field;
- schema property;
- metadata item;
- opaque metadata bag;
- ID or identifier;
- enum value;
- status;
- flag;
- mode;
- configuration key;
- environment variable;
- policy;
- rule;
- permission;
- role;
- state;
- state transition;
- registry;
- mapping;
- cache;
- queue;
- job;
- retry;
- fallback;
- timeout policy;
- circuit breaker;
- health registry;
- heartbeat;
- lease;
- TTL;
- interface;
- protocol adapter;
- abstraction;
- helper;
- utility;
- layer;
- service;
- module;
- dependency;
- event;
- message;
- endpoint;
- background process;
- persistence mechanism;
- compatibility mechanism;
- feature flag;
- infrastructure component;
- observability field;
- analytics field;
- audit field;
- extension point;
- plugin point;
- workflow engine;
- orchestration component.

Small elements are not exempt from architectural justification.

---

## 7. Minimum-Complexity Decision Order

When multiple designs satisfy the same verified requirements, the reviewer MUST prefer, in order:

1. reuse an existing valid concept;
2. direct implementation;
3. minimal extension of an existing concept;
4. a new abstraction only when the previous options cannot satisfy the requirement.

Among otherwise valid alternatives, prefer the design with:

1. less mutable state;
2. fewer sources of truth;
3. fewer policies;
4. fewer modes;
5. fewer configuration values;
6. fewer lifecycle transitions;
7. fewer dependencies;
8. fewer runtime components;
9. less coupling;
10. smaller failure surface;
11. easier verification;
12. greater reversibility.

"More flexible" is not a tie-breaker unless flexibility is itself a verified present requirement.

---

## 8. Anti-Overengineering Rules

### 8.1 Future requirements

The architecture MUST NOT implement hypothetical future requirements.

The architecture MUST NOT add extension points, configurability, indirection, compatibility layers, registries, or generic abstractions solely because they may become useful later.

A future requirement may be documented as deferred, but MUST NOT distort the present architecture.

### 8.2 One-use abstractions

A helper, interface, adapter, registry, abstraction, service, or layer with a single use MUST be rejected unless an independently necessary boundary requires it.

Examples of independently necessary boundaries include:

- a binding external protocol;
- a real trust boundary;
- an independently owned lifecycle;
- required replacement at runtime;
- required multiple implementations today;
- a platform interface imposed externally.

"Testability" alone MUST NOT justify an abstraction when direct testing is available.

### 8.3 Defensive complexity

Validation, fallback, retry, compatibility handling, or resilience machinery MUST NOT be added for impossible or undefined failure modes.

Defensive behavior requires a real boundary or defined failure mode.

### 8.4 Framework imitation

The architecture MUST NOT reproduce framework patterns, "clean architecture" layers, enterprise patterns, DDD constructs, CQRS, event sourcing, repository layers, service layers, adapters, factories, registries, or orchestration merely because the pattern is familiar.

A pattern is valid only if its individual elements pass the Necessity Chain.

---

## 9. Element-Specific Gates

### 9.1 Fields and schema properties

A field MUST have:

- a present writer or derivation rule;
- a present reader/consumer;
- defined semantics;
- a source of truth;
- a reason omission would violate a verified requirement;
- verification of the behavior it enables.

If a field is written but never read, it MUST be removed.

If a field is read only for logging or metadata display, that logging/display requirement MUST itself be verified.

### 9.2 Metadata

Generic `metadata`, `attributes`, `extras`, `context`, or similar bags SHOULD NOT exist by default.

An opaque metadata bag MAY exist only when a current external contract requires arbitrary keys or there is a verified current consumer for such extensibility.

Otherwise explicit required fields MUST be used, and unused metadata MUST be removed.

### 9.3 Configuration

A configuration value requires a verified present need for more than one valid behavior across users, environments, deployments, or operating modes.

If only one behavior is currently valid, the architecture SHOULD encode that behavior directly rather than create configuration.

Every configuration option MUST have:

- owner;
- reader;
- allowed values;
- default semantics if a default is required;
- validation boundary;
- operational reason;
- verification.

### 9.4 Policies

A policy MUST select between at least two currently required behaviors or enforce a binding constraint.

If only one behavior is valid, use that behavior directly.

A policy MUST NOT exist only to make a fixed behavior look configurable or governable.

### 9.5 State

State MUST have:

- authoritative owner;
- writer;
- reader;
- valid states;
- transition triggers;
- terminal/deletion condition where applicable;
- recovery semantics if persistence is required;
- verification.

State without required transitions MUST be collapsed into direct behavior or constants.

### 9.6 Identifiers

Every identifier MUST identify something that requires independent identity.

Do not add IDs merely for future references, analytics, correlation, debugging, or symmetry.

If an existing natural/canonical identifier already satisfies the requirement, reuse it.

### 9.7 Interfaces and abstractions

An interface or abstraction requires a real boundary or present polymorphism.

One implementation plus imagined future implementations is insufficient.

If a direct function/module/class satisfies the current requirement, prefer it.

### 9.8 Services and layers

A service or layer requires an independently necessary responsibility boundary such as:

- lifecycle;
- ownership;
- trust;
- deployment;
- scaling;
- protocol;
- transaction;
- isolation.

If none applies, prefer a direct module/function inside the existing component.

### 9.9 Dependencies

A new dependency MUST have:

- a current consumer;
- behavior not reasonably available from existing dependencies or platform capabilities;
- a lifecycle/upgrade owner;
- a verification method;
- justified operational and security cost.

Do not add dependencies for minor convenience.

### 9.10 Events and messages

An event/message requires:

- present producer;
- present consumer;
- required payload;
- delivery semantics only as strong as current requirements demand;
- failure behavior;
- verification.

Do not create events as generic extension mechanisms.

### 9.11 Retry and fallback

Retry/fallback requires:

- a concrete failure mode;
- evidence that retry/fallback is valid for that failure;
- bounded behavior;
- idempotency or duplicate-effect semantics when relevant;
- observable result;
- owner;
- termination condition;
- verification.

"Resilience" by itself is not justification.

### 9.12 Caches

A cache requires a demonstrated performance or availability requirement that cannot be met sufficiently without it.

A cache MUST define invalidation, freshness, ownership, and verification.

Without a present measured or contract-backed need, do not add a cache.

### 9.13 Registries and discovery

A registry requires current dynamic discovery or mapping that direct references cannot satisfy.

Static known relationships SHOULD use direct references.

### 9.14 Feature flags

A feature flag requires an active rollout, compatibility, operational, or experimentation requirement.

It MUST have an owner and removal condition.

Permanent flags without active variability SHOULD be collapsed.

### 9.15 Background processes

A background process requires a current asynchronous or continuous behavior that cannot be fulfilled by an existing lifecycle.

It MUST have start, stop, failure, ownership, and verification semantics.

### 9.16 Infrastructure

Infrastructure MUST be justified by present workload, availability, security, regulatory, deployment, or operational requirements.

Do not introduce infrastructure for hypothetical scale or organizational maturity.

### 9.17 Observability and audit data

Observability/audit elements require a present operator, verifier, legal requirement, or troubleshooting workflow.

Do not collect data merely because it may be useful later.

Every persisted observability field MUST have a reader, retention semantics, and a verified purpose.

---

## 10. Source-of-Truth Rules

Every mutable fact MUST have one authoritative source of truth.

The architecture MUST NOT create mirrors, caches, registries, denormalized copies, secondary status fields, or synchronized representations without a verified requirement.

If duplication is necessary, the architecture MUST specify:

- authoritative owner;
- derived copy;
- synchronization rule;
- failure behavior;
- consistency expectation;
- verification.

Two independently writable representations of the same fact MUST NOT exist unless a binding external constraint requires them and reconciliation is explicitly defined.

---

## 11. Lifecycle Rules

Every stateful architectural element MUST have a lifecycle owner.

The architecture MUST answer, where applicable:

- who/what creates it;
- when creation occurs;
- who writes it;
- who reads it;
- valid transitions;
- invalid transitions;
- persistence duration;
- cleanup/deletion/termination;
- crash/restart behavior;
- ownership transfer if any.

If these questions exist only because the element was added speculatively, remove the element instead of inventing lifecycle machinery.

---

## 12. Error-Handling Rules

Errors MUST be handled at real boundaries and according to verified behavior.

Do not create generic error taxonomies, retry classes, recovery states, fallback strategies, or error metadata unless a consumer requires them.

Internal impossible states guaranteed by existing contracts SHOULD use direct invariant failure rather than elaborate recovery.

User-visible or external-contract errors MUST be specified only to the precision required by the contract.

---

## 13. Compatibility Rules

Backward compatibility MUST NOT be assumed as a universal requirement.

Compatibility mechanisms require evidence that:

- an old contract is currently supported;
- a new contract must coexist;
- both have present consumers;
- migration/removal conditions are known.

Without coexistence requirements, use one contract.

---

## 14. Security and Permissions

Security architecture MUST follow actual trust boundaries and threat-relevant requirements.

Do not add roles, permissions, policy engines, security metadata, token layers, or audit systems without a current security requirement and consumer.

Security requirements MAY justify otherwise uncommon complexity, but that complexity still requires traceability and verification.

---

## 15. Quality Attributes

Quality concerns such as performance, reliability, maintainability, security, portability, compatibility, and usability MUST be considered only when relevant to verified stakeholder concerns or binding requirements.

A quality attribute MUST NOT be used as a generic excuse for speculative architecture.

If a quality attribute causes architectural complexity, define the measurable or externally observable requirement that makes the complexity necessary.

---

## 16. Architecture Description Discipline

Architecture documentation SHOULD make explicit:

- stakeholders whose concerns materially affect the design;
- relevant concerns;
- decisions;
- affected elements;
- rationale;
- verification.

Views, diagrams, matrices, and documentation artifacts SHOULD exist only when they serve a current reviewer, implementer, operator, or decision-maker.

Documentation ceremony is not architecture correctness.

---

## 17. Ambiguity Resolution

The reviewer MUST actively find:

- ambiguous statements;
- undefined terms;
- contradictory rules;
- optional behaviors without selection criteria;
- multiple sources of truth;
- unspecified ownership;
- unspecified lifecycle;
- unspecified failure behavior;
- overlapping responsibilities;
- duplicated state;
- unspecified defaults;
- unresolved alternatives.

### 17.1 Technical ambiguity

When a decision can be made without inventing stakeholder intent, the reviewer MUST choose a single minimum-complexity solution.

Do not return "Option A or Option B" when both satisfy the same requirements and one can be selected using this governance contract.

### 17.2 Product-semantic ambiguity

When missing information would change externally observable stakeholder/product behavior, the reviewer MUST NOT fabricate a requirement.

The reviewer MUST identify the missing stakeholder decision.

If the task explicitly delegates neutral default selection to the reviewer, choose the least-stateful, least-policy, most reversible option only when doing so does not invent product meaning.

### 17.3 Contradictions

Contradictions MUST be resolved by authority precedence.

If two statements have equal authority, choose the interpretation that satisfies verified requirements with less architecture and record the resolution.

---

## 18. Evidence Before Design

Before proposing new architecture, the reviewer MUST inspect the evidence already available.

When reviewing an existing codebase, use the strongest available sources, such as:

- source code;
- symbol/reference/type information;
- call graphs;
- dependency graphs;
- execution/process graphs;
- authoritative dependency documentation;
- binding protocol specifications.

Tools such as GitNexus, LSP, static analysis, or equivalent mechanisms SHOULD be used as evidence providers when available.

These tools provide facts; they do not replace this governance contract.

---

## 19. Tests and Verification

A test is not a source of truth merely because it passes today.

Every affected test oracle SHOULD trace to:

- verified requirement;
- contract;
- invariant;
- approved architecture decision;
- authoritative dependency/platform behavior.

The architecture MUST define verification for each required observable behavior.

Verification SHOULD be the minimum sufficient evidence.

Do not create elaborate test infrastructure solely to satisfy historical tests.

---

## 20. Review Procedure

A compliant architecture review MUST execute these passes in order.

### Pass 1 — Requirement extraction

Extract only verified requirements and binding constraints.

Separate assumptions.

### Pass 2 — Atomic architecture inventory

Enumerate every proposed architectural element, including nested fields, metadata, policies, flags, states, failure rules, and infrastructure.

Do not review only at component level.

### Pass 3 — Necessity Ledger

For every element record:

- element;
- type;
- verified requirement;
- present consumer;
- writer/creator;
- reader;
- source of truth;
- lifecycle owner;
- observable behavior;
- consequence of omission;
- verification;
- decision.

Allowed decisions:

- KEEP
- COLLAPSE
- REPLACE
- REMOVE
- DEFER

Only KEEP elements may appear unchanged in the final architecture.

### Pass 4 — Adversarial necessity review

For every proposed or surviving element ask:

- What fails without this?
- Is that failure tied to a verified current requirement?
- Can an existing concept satisfy it?
- Can direct implementation satisfy it?
- Is the added state/policy/configuration actually required?
- Is there a current consumer?
- Is a future possibility being mistaken for a present need?

### Pass 5 — Ambiguity and contradiction resolution

Resolve every engineering ambiguity allowed by the evidence.

Do not leave neutral technical choices unresolved.

### Pass 6 — Simplification pass

Attempt to:

- delete;
- collapse;
- inline;
- merge;
- reuse;
- hard-code the only valid present behavior;
- remove indirection;
- remove duplicated state;
- remove unused metadata;
- remove unused policies;
- reduce lifecycle states;
- reduce dependencies.

Behavior required by verified requirements MUST remain unchanged.

### Pass 7 — Traceability audit

Every surviving element MUST map to a verified requirement and present consumer.

Every verified requirement MUST have an implementation owner and verification.

### Pass 8 — Final consistency audit

The final architecture MUST contain:

- no contradictions;
- no orphan elements;
- no orphan requirements;
- no unexplained state;
- no unused fields;
- no unused metadata;
- no speculative policy;
- no speculative abstraction;
- no unsupported fallback;
- no duplicate source of truth;
- no unresolved neutral engineering decision.

---

## 21. Required Review Outputs

A full purification review SHOULD produce:

1. Verified Requirements
2. External Constraints
3. Assumptions
4. Architecture Findings
5. Atomic Architecture Inventory
6. Necessity Ledger
7. Removed / Collapsed / Replaced Complexity
8. Resolved Decisions
9. Rejected Alternatives
10. Final Architecture
11. Requirement-to-Architecture Traceability
12. Verification and Acceptance Matrix
13. Residual Risks
14. Missing Stakeholder Decisions, only if genuinely impossible to resolve without inventing product semantics

The **Final Architecture** MUST be standalone and authoritative.

It MUST NOT require the reader to reconstruct the final design from findings or rejected alternatives.

---

## 22. Completion Criteria

The architecture review is incomplete while any of the following remains:

- an element has no verified present requirement;
- a field has no present reader;
- metadata has no present consumer;
- a policy has no required behavioral choice;
- configuration has only one valid behavior but remains configurable without reason;
- state lacks an owner or lifecycle;
- an identifier lacks independent identity need;
- an interface lacks a real boundary;
- an abstraction lacks demonstrated necessity;
- a service/layer lacks an independent boundary;
- an event lacks producer or consumer;
- a retry/fallback lacks a defined failure mode and termination behavior;
- a cache lacks a current measurable need;
- a feature flag lacks active variability and removal ownership;
- duplicated facts lack one authoritative source;
- a requirement lacks an implementation owner;
- required behavior lacks verification;
- two architecture statements contradict each other;
- a neutral technical ambiguity remains unresolved;
- speculative architecture remains;
- a rejected element still appears in the final design.

The final result MUST be the smallest complete architecture that satisfies all verified present requirements.

---

## 23. Prohibited Justifications

The following statements are insufficient by themselves:

- "for future use";
- "for extensibility";
- "for flexibility";
- "for scalability";
- "for clean architecture";
- "for best practices";
- "for enterprise readiness";
- "for consistency";
- "just in case";
- "it may be useful";
- "other systems usually have it";
- "this makes testing easier";
- "this gives us options";
- "this is more generic";
- "this is more robust";
- "this is safer" without a defined threat/failure requirement.

Each must be replaced by a verified present requirement and complete Necessity Chain or the element MUST be removed.

---

## 24. Compact Necessity Gate

For quick application, every candidate architectural element must pass:

1. **Requirement** — What verified present requirement requires it?
2. **Consumer** — Who/what uses it now?
3. **Truth** — What is its authoritative source of truth?
4. **Lifecycle** — Who owns creation, mutation, and termination?
5. **Behavior** — What observable required behavior does it enable?
6. **Verification** — How will that behavior be proven?
7. **Minimum** — Is there a simpler existing/direct solution?

If 1–6 are incomplete, reject the element.

If 7 has a simpler valid answer, use the simpler answer.

---

## 25. Portable Always-On Rule

When only a compact rule can be loaded continuously, use this section:

> Introduce no field, metadata, schema property, abstraction, interface, configuration, policy, state, service, event, dependency, fallback, registry, or architectural layer unless it is required by a verified present requirement and has a present consumer. For each new element establish requirement → consumer → source of truth → lifecycle owner → observable behavior → verification. If the chain is incomplete, omit the element. Prefer reuse → direct implementation → minimal extension → new abstraction, in that order. Do not design for hypothetical future requirements.

---

## 26. Provenance and Design Influences

This contract consolidates compatible principles from:

- Anthropic Claude Code official over-engineering-prevention guidance;
- Anthropic's official `architecture-critic` review stance;
- Anthropic's official `code-simplifier` preservation-oriented simplification approach;
- ISO/IEC/IEEE 42010 architecture-description traceability concepts;
- ISO/IEC/IEEE 12207 lifecycle traceability concepts;
- relevant ISO/IEC 25010 quality concerns when they are actually required;
- specification-backed test-oracle discipline.

These sources are influences, not parallel authorities.

For operational use, this file remains the single governance contract.
