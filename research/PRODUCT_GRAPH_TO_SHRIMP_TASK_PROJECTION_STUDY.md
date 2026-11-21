# Evidence-Based Projection from Product Graph to Executable Shrimp Task DAG

Status: **PARTIALLY SUPERSEDED** by `research/FEATURE_ORIENTED_GRAPH_TO_SHRIMP_ENRICHMENT_STUDY.md` for task anchoring and enrichment. Retained as supporting evidence on WBS/integration/verification/dependency discipline.

Former status: **RESEARCH RESULT — projection method candidate, not Product or task authority**

Shrimp task: `aa30eeaa-3c97-4ab5-abfb-e31565e30664`

Date: 2026-10-18

## 1. Research question

When a Product graph is complete enough for implementation, how should its accepted meaning be transformed into executable work without making the invalid assumption that:

- one Product node = one task;
- one graph branch = one phase;
- one requirement = one task;
- one component = one task.

The existing task executor and task-state authority must not be replaced.

Target authority split:

- prodpro Product graph = Product truth;
- derived task projection = implementation planning projection;
- Shrimp = sole persistent task/DAG state and execution-status authority.

## 2. Core external evidence

### E1 — NASA Systems Engineering Handbook: Product structure is not work structure

Source:
- NASA Systems Engineering Handbook
- https://www.nasa.gov/reference/systems-engineering-handbook/
- Historical public edition with explicit PBS/WBS relation: https://ntrs.nasa.gov/api/citations/19930011999/downloads/19930011999.pdf

Relevant findings:
- Product Breakdown Structure (PBS) describes system components/products.
- Work Breakdown Structure (WBS) contains the work necessary to produce the whole system.
- Integration, systems engineering, verification, management/enabling work exist in the WBS in addition to work that directly produces components.
- The classic NASA PBS/WBS illustration explicitly states that the whole requires more work than the sum of its parts because integration and enabling work are required.

Applicability:
- **STRONG** to rejecting direct Product-node-to-task mapping.

Claim ceiling:
- establishes conceptual separation of Product structure and work structure;
- does not supply an automatic software-task algorithm.

### E2 — NASA WBS Handbook: all approved scope and measurable/verifiable completion

Source:
- NASA Work Breakdown Structure Handbook, NASA/SP-20210023927
- https://ntrs.nasa.gov/citations/20210023927
- public PDF: https://www.nasa.gov/wp-content/uploads/2023/08/nasa-work-breakdown-structure-handbook.pdf

Relevant findings:
- WBS is a product-oriented hierarchy of the work required to accomplish the project.
- The WBS should encompass the entire approved work scope.
- lower-level work elements should aggregate without double-allocation of the same scope;
- enabling work such as systems engineering/integration must be represented where applicable;
- element completion should be measurable and verifiable using completion criteria.

Applicability:
- **STRONG** to work-scope coverage and grouping criteria.

Claim ceiling:
- does not imply WBS elements are equivalent to Shrimp tasks.

### E3 — NASA Systems Engineering Handbook: requirements decompose and allocate

Source:
- NASA Systems Engineering Handbook logical decomposition and technical requirements definition.
- https://www.nasa.gov/reference/systems-engineering-handbook/
- https://www.nasa.gov/reference/2-0-fundamentals-of-systems-engineering/

Relevant findings:
- higher-level requirements are decomposed and allocated to lower-level product elements;
- functions and interfaces are identified and allocated;
- requirements retain traceability to their source and parent requirements;
- design-to requirements become the basis for realization.

Applicability:
- **STRONG** to identifying which Product responsibilities a work package must satisfy.

Claim ceiling:
- requirement allocation does not determine task granularity or schedule order by itself.

### E4 — NASA Product Realization: implementation, integration and verification are distinct work

Source:
- NASA Systems Engineering Handbook, Product Realization.
- https://www.nasa.gov/reference/5-2-product-integration/
- handbook Appendix H and V&V plan outline.

Relevant findings:
- product implementation creates/buys/reuses lower-level products;
- integration assembles lower-level products into higher-level products;
- verification demonstrates conformance to design solution requirements;
- validation addresses intended use/stakeholder expectations;
- integration planning identifies components, support equipment, participants, sequence and verification after integration.

Applicability:
- **STRONG** to creating separate implementation, integration and verification work when the graph requires them.

Claim ceiling:
- exact number of tasks remains project-dependent.

### E5 — NASA SWE traceability: requirement → design → implementation → verification

Sources:
- NASA SWE-047 Traceability Data
- https://swehb.nasa.gov/spaces/7150/pages/16449982/SWE-047%2B-%2BTraceability%2BData
- NASA SWE-067 Verify Implementation
- https://swehb.nasa.gov/spaces/7150/pages/16450546/SWE-067%2B-%2BVerify%2BImplementation

Relevant findings:
- bidirectional traceability helps detect dropped requirements and ungrounded functionality;
- traceability should continue through design, implementation and verification;
- implementation of requirements must be verified against the requirements;
- verification can require test, analysis, demonstration or inspection.

Applicability:
- **STRONG** to task-source trace and change impact.

Claim ceiling:
- these sources do not prescribe Shrimp metadata.

### E6 — NASA IMS: tasks/milestones and interdependencies are schedule-level concepts

Source:
- NPR 7120.5E definition of Integrated Master Schedule.
- https://nodis3.gsfc.nasa.gov/displayAll.cfm?Internal_ID=N_PR_7120_005E_&page_name=ALL

Relevant finding:
- IMS is a logic-network schedule reflecting total project work, traceable to the WBS, using discrete measurable tasks/milestones and well-defined interdependencies.

Applicability:
- **STRONG** to separating WBS scope hierarchy from executable task/dependency network.

Claim ceiling:
- does not prescribe software issue/task tooling.

### E7 — GAO Schedule Assessment Guide: dependencies must be real logic

Sources:
- GAO Schedule Assessment Guide
- https://www.gao.gov/products/gao-16-89g
- prior public guide PDF: https://www.gao.gov/assets/gao-12-120g.pdf

Relevant findings:
- activities should be logically sequenced;
- missing predecessor/successor logic must be justified;
- constraints must be justified;
- arbitrary leads/lags should not substitute for explicit activity logic;
- critical path emerges from dependency logic.

Applicability:
- **STRONG** to task-DAG dependency quality.

Claim ceiling:
- supports causal schedule dependencies, not Product decomposition semantics.

### E8 — MIL-STD-881: WBS is a work-scope framework

Source:
- DoD ASSIST, MIL-STD-881 Work Breakdown Structures for Defense Materiel Items.
- https://quicksearch.dla.mil/qaDocDetails.aspx?ident_number=36026

Applicability:
- **CORROBORATING** evidence that WBS is a program work-scope structure used for management/control.

Claim ceiling:
- no defense-specific WBS template is imported into this project.

## 3. Formal semantic distinction

### Product graph node

Represents Product meaning: capability, requirement, criterion, decision, interface, Product element, evidence relationship, verification intent or another accepted Product concept.

It answers questions such as:
- what exists?
- what must be true?
- what interacts?
- what obligation applies?
- what is accepted?

A Product node has no automatic execution duration, assignee, scheduling predecessor or work status.

### WBS/work-scope element

Represents a bounded part of total work required to realize, integrate, verify or enable the Product.

It answers:
- what work scope must be completed?
- what deliverable/result closes this scope?
- how does this scope integrate with higher-level work?

It may cover many Product nodes.

A Product node may contribute to many work-scope elements.

### Task/activity

Represents a discrete executable action or bounded piece of work with measurable completion and dependency semantics.

It answers:
- what can an implementation agent execute now?
- what evidence indicates completion?
- what must be completed first?

A work-scope element may produce one or many tasks.

### Phase

Represents a lifecycle/time/strategy grouping.

A phase is not implied by Product hierarchy.

Phases require explicit lifecycle or integration strategy evidence.

## 4. Why node = task is invalid

Direct node-to-task mapping fails under authoritative work-structure principles because:

1. Product nodes can be purely declarative and need no direct implementation action.
2. one implementation artifact can satisfy multiple requirements.
3. one requirement can require coordinated changes in multiple components.
4. interfaces require integration work that is not owned by either endpoint alone.
5. verification work can exist after implementation work is complete.
6. shared/enabling infrastructure can support many Product branches.
7. cross-cutting quality obligations may alter acceptance criteria for many tasks rather than produce one isolated feature task.
8. owner decisions/rationales should constrain work but are not themselves execution tasks.
9. Product hierarchy expresses containment/decomposition, not temporal order.
10. integration and validation often create work not represented by a single Product node.

## 5. Transformation approaches compared

### Approach A — Direct Product node → task

Method:
- create one task for every eligible graph node.

Advantages:
- simple;
- mechanically deterministic.

Failures:
- duplicates work for many-to-one implementation;
- misses integration/enabling work;
- creates tasks for declarative nodes;
- confuses hierarchy with schedule;
- fragments cross-cutting concerns;
- inflates task count.

Verdict:
- **REJECTED**.

### Approach B — Requirement → implementation task

Method:
- one task per accepted requirement/criterion.

Advantages:
- strong requirement traceability;
- easy completeness checks.

Failures:
- one artifact may satisfy many requirements;
- one requirement may need many components;
- interface/integration work has no single requirement owner;
- enabling work can be missed;
- verification setup can be shared.

Verdict:
- **INSUFFICIENT ALONE**.

### Approach C — Product-oriented WBS projection

Method:
- derive work scope around product/deliverable structure and integration boundaries.

Advantages:
- evidence-backed;
- covers whole work scope;
- includes enabling/integration work;
- aligns accountability to deliverable completion.

Failures:
- WBS hierarchy alone does not determine executable task granularity;
- WBS parent-child does not imply schedule precedence;
- no automatic critical path.

Verdict:
- **GOOD WORK-SCOPE FRAME, NOT COMPLETE TASK PROJECTION**.

### Approach D — Hybrid Product graph → realization work scope → task/logic DAG

Method:
1. use Product graph to establish accepted responsibilities/requirements/interfaces/verification;
2. derive realization/integration/verification/enabling work scopes using WBS principles;
3. split each work scope into measurable executable tasks using target executor constraints;
4. derive only evidence-backed predecessor/successor relationships;
5. write resulting task DAG into Shrimp;
6. retain bidirectional source trace.

Advantages:
- preserves Product/task semantic separation;
- covers non-component work;
- supports many-to-many relations;
- supports change impact;
- fits Shrimp without replacing it.

Verdict:
- **RECOMMENDED**.

## 6. Recommended projection method

Name for this research only:

**Traceable Realization Projection (TRP)**

This is not a new runtime authority or required product name.

### Stage 0 — Projection admission

A scope is eligible for task projection only when prodpro can make a bounded implementation-readiness claim for that scope.

Minimum conceptual inputs:
- accepted Product targets;
- accepted requirements/criteria;
- accepted engineering decisions needed before implementation;
- known interfaces/dependencies relevant to realization;
- verification intent/plans sufficient to know how completion will be checked;
- current source/accounting/review state for material obligations.

If a material implementation decision remains `UNRESOLVED`, affected work must not be fabricated into a task.

Partial projection is allowed only for an explicitly bounded unaffected scope.

### Stage 1 — Build responsibility closure

For the target scope, collect the accepted Product facts that can affect realization:

- Product elements/capabilities;
- allocated requirements;
- criteria;
- decisions;
- interfaces;
- behavioral/flow dependencies;
- external constraints;
- verification plans;
- material cross-cutting obligations;
- applicable lifecycle/transition obligations.

This is a trace set, not a task list.

### Stage 2 — Form realization work scopes

Group source facts into candidate work scopes around an independently completable/verifiable result.

Evidence-backed grouping tests:

1. **Common deliverable/result** — do the facts contribute to one implementation result?
2. **Integration boundary** — will the result be assembled/verified together?
3. **Completion criterion** — can the work scope have measurable/verifiable completion?
4. **Shared enabling mechanism** — is one common artifact/mechanism needed by several Product elements?
5. **Responsibility coherence** — can the scope be implemented without hiding a material interface dependency?

Important:
- grouping is not universally deterministic;
- the ideal boundary may require engineering REVIEW;
- no arbitrary “N nodes per task” rule is valid.

### Stage 3 — Add work not represented by Product-node count

For each scope, explicitly assess whether additional work is required for:

- integration/interface realization;
- shared/enabling infrastructure;
- migration/compatibility;
- generated contracts/assets;
- verification/test harnesses;
- validation/acceptance;
- operational transition/deployment;
- documentation/data work only where required by accepted Product obligations.

Do not add generic process tasks merely because they are conventional.

Every added work scope must trace to:
- an accepted Product requirement/criterion/decision/verification plan; or
- an applicable engineering method that requires the work for realization.

### Stage 4 — Convert work scope to executable Shrimp tasks

A work scope may become:
- one task, if it is already independently executable and verifiable;
- several tasks, if it crosses executor granularity, technical domains, or real dependency boundaries.

Shrimp's current provider guidance prefers tasks independently completable/verifiable by one developer in roughly 1–2 working days and discourages one task spanning multiple technical domains.

This is a **Shrimp provider constraint**, not a universal engineering law.

Task splitting should preserve a common source trace.

### Stage 5 — Derive dependency edges

A dependency edge between tasks is valid only when at least one of the following is evidenced:

1. **Artifact prerequisite** — task B requires an artifact/result produced by A.
2. **Interface prerequisite** — integration task requires the participating implementation artifacts.
3. **Verification prerequisite** — verification task requires the implemented/integrated item or verification environment.
4. **Decision prerequisite** — implementation cannot begin until a required accepted engineering decision exists.
5. **External prerequisite** — supplier/environment/credential/approved external event genuinely controls start.
6. **Transition prerequisite** — deployment/transition requires applicable verification/acceptance completion.
7. **Explicit graph sequencing** — Product behavior/implementation contract contains an actual causal order relevant to realization.

Invalid automatic dependency rules:
- parent node before child node;
- higher abstraction before lower abstraction after requirements are already accepted;
- same branch implies serial order;
- task A listed earlier implies A → B;
- shared concern label implies a dependency;
- same engineer/resource convenience implies a technical dependency.

Resource scheduling may influence assignment/schedule, but it should not be encoded as a false causal DAG edge.

### Stage 6 — Verification tasks and criteria

Each implementation task needs completion criteria traceable to Product requirements/criteria.

A dedicated verification task should be created when verification:
- requires a distinct environment/setup;
- crosses multiple implementation tasks/components;
- produces independent acceptance evidence;
- occurs after integration;
- cannot be completed as part of the implementation task without obscuring the evidence boundary.

Where verification is local and inseparable, it can remain a task verification criterion rather than a separate task.

This is an engineering review decision, not a fixed count rule.

### Stage 7 — Project into Shrimp

Shrimp remains the only persistent task-state store.

The projection should create/update Shrimp tasks through existing operations.

No parallel WBS/task database is needed.

Conceptual projection attributes needed for reconciliation:

- stable projection identity;
- source Product revision;
- source Product IDs;
- work kind (implementation/integration/enabling/verification/transition);
- expected result/deliverable;
- verification criteria;
- dependency projection keys.

Exact encoding into Shrimp fields is an **implementation proposal**.

A likely low-impact encoding is:
- task name: owner-readable action/result;
- description: work scope + Product source IDs/revision;
- implementationGuide: bounded implementation responsibility;
- verificationCriteria: exact completion evidence;
- dependencies: Shrimp task IDs/names;
- notes: projection identity/currentness metadata.

Do not add Product fields to Shrimp.

## 7. Stable identity and idempotent reconciliation

Task projection must be repeatable without duplicating tasks.

A stable projection key is therefore necessary.

Candidate derived key:

`hash(project + projection-purpose + work-kind + normalized-source-id-set + realization-boundary-id)`

This is a **derived implementation proposal**, not an external standard field.

Reason for existence:
- idempotent upsert;
- change detection;
- prevent duplicate task generation;
- preserve trace from Product revision to task.

Claim ceiling:
- engineering necessity for deterministic reconciliation; exact hash/encoding remains implementation choice.

## 8. Change/re-entry rules

Bidirectional traceability supports bounded impact analysis.

### Pending task affected

If a Product graph revision changes a source fact that materially changes a pending task:
- update the existing task if stable projection identity still represents the same work responsibility;
- otherwise delete/replace the pending task with the newly projected responsibility.

### In-progress task affected

Do not silently rewrite meaning under execution.

Reconcile explicitly:
- update task scope only when the executor can safely absorb the change and the source trace remains coherent;
- otherwise create a replacement/follow-up task and mark the original disposition according to Shrimp's available task lifecycle.

### Completed task affected

Current Shrimp provider behavior preserves completed records and does not provide a general reopen operation through `update_task`.

Therefore:
- do not rewrite completion history;
- create a new rework/reverification task;
- reference the changed Product source IDs and prior completed task;
- keep the original completion as historical execution evidence.

This matches configuration/change-control traceability better than mutating history.

### Unaffected tasks

Remain unchanged.

Do not rebuild the whole task DAG because one Product source changed.

## 9. Adversarial/many-to-many test cases

### Case 1 — One requirement spans Coach and Admin

Product fact:
- requirement needs coordinated Coach + Admin behavior.

Bad projection:
- one generic requirement task.

Recommended:
- Coach implementation work;
- Admin implementation work;
- integration/interface task if joint behavior requires assembly;
- shared end-to-end verification task if verification crosses both.

### Case 2 — One component satisfies five requirements

Bad projection:
- five duplicate implementation tasks.

Recommended:
- one realization task for the component if one cohesive implementation result satisfies all five;
- task traces to all five source requirement IDs;
- verification criteria preserve per-requirement coverage.

### Case 3 — Accessibility obligation affects ten UI surfaces

Bad projection:
- one “accessibility” node = one isolated task, or ten identical tasks automatically.

Recommended:
- if a shared design-system mechanism is genuinely required, create shared enabling work;
- propagate applicable acceptance criteria to affected surface tasks;
- add cross-surface verification when evidence needs coordinated evaluation.

### Case 4 — Shared authorization/platform mechanism supports several capabilities

Bad projection:
- duplicate platform implementation under each feature.

Recommended:
- one shared enabling/platform work scope;
- dependent capability tasks consume the resulting artifact only where a real dependency exists.

### Case 5 — Interface between two independently implemented components

Bad projection:
- assume endpoint completion automatically means interface completion.

Recommended:
- endpoint implementation tasks;
- integration task covering interface contract/assembly where not fully owned by one endpoint;
- verification after integration.

### Case 6 — Verification-only work

Product implementation is already present but evidence is missing.

Bad projection:
- no task because no Product node needs coding.

Recommended:
- dedicated verification task traced to verification plan/criterion.

### Case 7 — Optional modes/configurations

Graph represents supported combinations.

Bad projection:
- one task per mode node regardless of implementation.

Recommended:
- tasks follow actual implementation/integration responsibility;
- configuration/matrix verification becomes separate work only where supported combinations require distinct implementation or evidence.

### Case 8 — External provider integration

Bad projection:
- all provider-related nodes serialized arbitrarily.

Recommended:
- contract/decision prerequisite if unresolved;
- implementation task for adapter/integration artifact;
- environment/credential setup task only if it is actual work;
- integration/verification depends on provider availability where causally necessary.

### Case 9 — Owner edits a label with no Product semantic impact

Bad projection:
- reopen affected task because source node changed text.

Recommended:
- no task impact if accepted semantic responsibility/criteria/decision are unchanged.

### Case 10 — Requirement changes after implementation task completed

Bad projection:
- mutate old completed task to pending or erase completion.

Recommended:
- preserve completed history;
- generate bounded rework task and affected reverification task;
- leave unrelated tasks untouched.

## 10. Deterministic versus REVIEW steps

### Can be deterministic after qualified inputs

- collect in-scope accepted Product source IDs;
- compute relation closure over explicit graph edges;
- detect uncovered accepted source facts;
- detect interface relations crossing realization scopes;
- map explicit VerificationPlans to affected targets;
- compute stable projection key;
- compare source revisions;
- upsert matching pending tasks;
- derive dependencies from explicit artifact/integration/verification prerequisite relations;
- detect dangling task dependency references.

### Requires engineering REVIEW

- optimal realization/work-package boundary;
- whether several Product elements should share one implementation task;
- whether a cross-cutting obligation is best represented as shared implementation work versus criteria distributed across tasks;
- whether verification should be local criterion versus separate task;
- whether an interface requires dedicated integration work;
- whether an implementation constraint creates a true prerequisite;
- whether a Product change materially affects an already executed artifact.

### Must remain UNRESOLVED when evidence is missing

- arbitrary implementation order;
- unsupported phase structure;
- staffing/resource assumption presented as causal dependency;
- missing architecture decision needed to know implementation boundary;
- unknown external-provider contract;
- unknown verification method/environment;
- speculative shared infrastructure.

## 11. Minimal Shrimp-facing projection contract

This is the minimum conceptual output from prodpro/task-projection logic to the existing Shrimp API.

```
ProjectedTask
  projection_key          # derived stable identity
  title                   # owner-readable result/action
  source_revision         # Product graph revision basis
  source_ids[]            # accepted Product facts/relations
  work_kind               # implementation | integration | enabling | verification | transition
  description             # bounded work responsibility
  implementation_guide    # evidence-backed method/constraints
  verification_criteria   # measurable completion evidence
  depends_on_projection_keys[]
```

This is **not a proposed new Product Profile schema**.

It is a projection interface candidate.

When written to Shrimp:
- `title` -> task name;
- `description` + source trace -> description;
- `implementation_guide` -> implementationGuide;
- `verification_criteria` -> verificationCriteria;
- resolved dependency keys -> dependencies;
- projection metadata -> notes.

Exact encoding must be qualified against the current Shrimp tool contract before implementation.

## 12. No new task executor

Nothing in this method requires:
- a new scheduler;
- a new task database;
- a new workflow engine;
- a new execution agent;
- a second planner.

The projection is:

`Product graph → derived projection → Shrimp tasks`

After tasks exist, Shrimp continues to own:
- task state;
- dependencies;
- execution/verification lifecycle.

## 13. Practical sequencing with prodpro

The clean lifecycle after prodpro is fully implemented is:

1. Product graph is developed and qualified.
2. A bounded Product scope reaches implementation-readiness.
3. projection computes candidate work scopes.
4. engineering REVIEW resolves only non-deterministic work-boundary decisions.
5. task projection generates/upserts Shrimp DAG.
6. Developer executes Shrimp tasks.
7. implementation/verification evidence feeds back into Product/prodpro where required.
8. Product graph changes trigger bounded projection reconciliation.
9. completed Shrimp history remains preserved; new rework/reverification tasks represent later change.

## 14. Research verdict

**A complete Product graph should not be “converted node-by-node into tasks.”**

The strongest evidence supports a layered transformation:

> accepted Product graph
> → realization / integration / enabling / verification work scopes
> → discrete measurable activities with real prerequisite logic
> → existing Shrimp task DAG

The Product graph provides **what must be realized and why**.

WBS-style reasoning provides **complete work scope and integration responsibility**.

IMS/schedule logic provides **task sequencing and dependency discipline**.

Shrimp provides **the actual persistent executable task state**.

The boundary-selection step cannot be made universally deterministic. It must be REVIEW-assisted where evidence does not uniquely determine the work package. Pretending otherwise would produce false precision and recreate the same “node = task” error in a more complicated form.
