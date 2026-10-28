# Top-Down Study — Purpose-Bound Graph Completeness, Task Projection, and Incremental Subproduct Delivery

Status: **SUPERSEDED AS IMPLEMENTATION GUIDANCE** by `research/PRODPRO_MINIMAL_EVOLUTION_TASK_MCP_IMPLEMENTATION_PLAN.md`. Retained as supporting source/code analysis.

Former status: RESEARCH RESULT — corrective architecture review.

Shrimp task: `4973a847-6724-4255-8c22-f34e77799705`
Date: 2026-10-18

## 1. Corrected framing

A scope that is already `TERMINAL` for the explicit purpose **implementation/task projection** must not enter a second pass that asks whether the Product information is complete.

That would duplicate prodpro's responsibility.

The correct separation is:

1. **Product definition/refinement** establishes every material Product/engineering fact required by the declared purpose.
2. prodpro produces a purpose-bound terminal receipt for the exact scope/revision.
3. **Task projection** maps that already-complete scope plus current codebase topology into executable Shrimp work.
4. Projection-only information such as current files, task sizing, batching and execution ordering remains outside Product truth.

If task projection discovers a genuinely missing Product/architecture decision, then the claimed implementation-purpose terminality was not sufficient and must be reopened/corrected. This must be an exceptional evidence-backed re-entry, not a normal enrichment loop.

## 2. Current newOne/prodpro facts

### 2.1 Generic conceptual hierarchy already exists

Current prodpro uses:
- `urn:prodpro:Product`
- `urn:prodpro:Capability`
- `urn:prodpro:Function`
- `urn:prodpro:Requirement`
- `urn:prodpro:Criterion`
- `urn:prodpro:Decision`
- `urn:prodpro:Interface`
- `urn:prodpro:VerificationPlan`
- `urn:prodpro:State`
- generic `urn:prodpro:Concept`.

The primary hierarchy relation is:
- `urn:prodpro:decomposesTo`.

Relevant current catalog evidence:
- `/root/newOne/prodpro/resources/catalog.json` around Product at line ~757;
- Requirement/Criterion/VerificationPlan/Function/Decision/Interface around lines ~841–980;
- Capability around ~1461;
- decomposesTo around ~1512.

The relation explicitly allows any sourced Concept Type to be refined and says Product may only be a root.

### 2.2 No canonical Feature type exists today

The current catalog contains no `urn:prodpro:Feature`.

Therefore any implementation that assumes Feature nodes already have canonical semantics is wrong.

Current alternatives are:
1. use existing `Function` as the initial delivery/task anchor where its meaning is sufficient;
2. add a sourced Feature class later if Feature has a distinct necessary semantic role that Function cannot represent.

A new Feature Type is not yet proven necessary.

### 2.3 Terminality is already node/subtree scoped

`/root/newOne/prodpro/src/refinement.rs` defines:
- `children`
- `ancestors`
- `descendants`
- `scope`.

For `RefinementStage::Terminal`, scope is the selected node plus recursive descendants.

`terminal_children` requires represented descendants to have current local and terminal receipts.

`assess_for_purpose` also requires proper ancestors to have current LOCAL closure before a deeper node can be accepted.

Therefore a non-root branch such as Admin can be terminal independently of unrelated sibling descendants, provided:
- its ancestors are locally closed for the needed meaning/boundary;
- its own selected-purpose source accounting is current;
- its own descendant subtree is terminal.

This is exactly the structural basis required for incremental branch completion.

### 2.4 Terminality is purpose-bound

Current `RefineRequest` contains:
- exact target node;
- explicit nonblank purpose;
- requested LOCAL or TERMINAL stage.

Current census routing also binds an accepted purpose Source and rejects purpose mismatch.

Therefore the architecture already supports a distinct purpose such as:

> "Admin v1 is complete for implementation/task projection and independent realization while preserving declared interfaces to future Coach/Content integration."

This is not a new field requirement. It uses the existing purpose-bound refinement contract.

### 2.5 Publication is whole-Product only

Current MCP `publish`:
- requires the request ID to equal the canonical Product/workspace ID;
- `Store::publish` requires at least one represented Product root;
- every Product root must be terminal;
- publication is rejected otherwise.

Current graph validation also prohibits a Product node from appearing as the target of the primary decomposition relation. Product is root-only.

Consequences:

- Admin cannot simply be typed as nested Product under Vitreum.
- Admin subtree can be terminal.
- Whole-workspace Product publication cannot currently publish only Admin while Coach/Content remain non-terminal.

Thus current support is **partial**:
- independent branch refinement/readiness: YES;
- independent subtree whole-product publication: NO.

## 3. Current Developer/Shrimp facts

Shrimp's current `split_tasks` contract defines executable tasks with:
- name;
- description;
- implementationGuide;
- verificationCriteria;
- dependencies;
- relatedFiles;
- notes.

Its provider guidance expects independently completable/verifiable tasks and recommends splitting work that spans multiple technical domains.

The current persisted task model/tool contract has no explicit `parent_task_id` semantic.

Dependencies mean execution prerequisites. They must not be abused to express Product hierarchy.

Therefore Product tree/hierarchy should not be copied into Shrimp as a fake parent/subtask tree.

## 4. External engineering evidence

### NASA product hierarchy and realization

NASA Systems Engineering Handbook states that system design processes are applied down the system/product structure until the lowest products are defined sufficiently to be built/bought/reused, while product realization proceeds from lower-level products upward through implementation/integration/verification/validation/transition.

Primary sources:
- https://www.nasa.gov/reference/2-0-fundamentals-of-systems-engineering/
- https://www.nasa.gov/reference/5-0-product-realization/
- https://www.nasa.gov/reference/5-1-product-implementation/
- https://www.nasa.gov/reference/5-2-product-integration/
- https://www.nasa.gov/reference/5-5-product-transition/

Applicable principle:
- a lower-level product can be realized and validated at its own layer before later integration into a higher-level product;
- interfaces and integration expectations must be defined early enough to preserve later assembly.

This directly supports an Admin-first strategy where Admin is independently realized while preserving explicit future interfaces to Coach/Content.

Claim ceiling:
- NASA does not define this project's Product ontology or deployment mechanics.

### NASA interface management

NASA identifies explicit interface requirements and change control as core inputs to interface management.

Source:
- https://www.nasa.gov/reference/6-3-interface-management/

Applicable principle:
Admin-first is safe only when interfaces with future Coach/Content/shared platform responsibilities are explicit enough that later integration does not depend on hidden assumptions.

### Feature-oriented planning

The Agile Practice Guide's Feature-Driven Development lifecycle includes:
- overall model;
- features list;
- plan by feature;
- design by feature;
- build by feature.

Source:
- https://www.agilealliance.org/wp-content/uploads/2021/02/AgilePracticeGuide.pdf

This supports Feature/function-oriented work anchoring.

But it does not require a new `Feature` ontology class if current Function semantics are adequate.

### Scrum work decomposition

The current Scrum Guide separates:
- Product Backlog item / "what";
- actionable plan / "how";
and says Developers often decompose selected Product items into smaller work items.

Source:
- https://scrumguides.org/scrum-guide.html

Applicable principle:
task decomposition can occur after Product scope is sufficiently clear without claiming Product incompleteness.

## 5. Correct architecture

### Layer A — Product truth in prodpro

Before a branch can become terminal for implementation projection, its purpose-bound closure must already include all material accepted facts needed to decide what is being built.

For a task-generating scope this includes, when applicable:

- branch/capability/function identity and outcome;
- scope and exclusions;
- requirements;
- acceptance/success criteria;
- behavioral/state/scenario facts;
- interfaces;
- cross-branch/shared responsibilities;
- material engineering decisions;
- applicable quality/security/privacy/accessibility/performance obligations;
- verification plan/expectations;
- future-integration obligations;
- unresolved matters = zero for the declared implementation purpose.

These are not "task metadata". They are Product/engineering meaning.

### Layer B — implementation projection

After a scope is terminal for implementation projection, the projector does **not** ask if Product information is complete.

It performs a mapping from accepted graph semantics to executable work using:
- target scope terminal receipt;
- exact Product revision;
- target subtree and relevant cross-relations;
- current codebase/architecture topology from Developer/GitNexus/LSP;
- Shrimp provider constraints.

Projection outputs:
- task boundaries;
- related files/components;
- task implementation guidance;
- execution dependencies;
- verification criteria copied/translated from Product criteria/plans;
- stable Product source references.

These are planning/execution facts.

### Layer C — Shrimp

Shrimp receives the task DAG and becomes sole task/status authority.

prodpro does not track task execution state.

## 6. Task anchor semantics

Do not make Feature mandatory yet.

Preferred near-term rule:

> The primary task anchor is the lowest/coherent terminal conceptual realization scope whose accepted meaning represents one independently valuable/realizable behavior or product slice.

In the current ontology that is most likely:
- `Function` for user/system behavior;
- sometimes a sufficiently narrow `Capability`;
- a future sourced `Feature` subtype only if later evidence shows Function is too broad/ambiguous.

This avoids changing ontology before necessity is proven.

## 7. Why one terminal Function still may generate multiple Shrimp tasks

Product completeness and executor task granularity are different.

Example:

Function: "Admin can manage provider credentials."

The Product graph may already completely specify:
- requirements;
- behavior;
- permission model;
- interfaces;
- security criteria;
- verification.

Yet current implementation topology may require:
- backend API task;
- encrypted persistence task;
- admin UI task;
- integration/verification task.

No missing Product information exists.

The multiple tasks arise from codebase/technical execution topology and Shrimp's granularity constraints.

This is projection, not Product enrichment.

## 8. No-redundant-enrichment invariant

The projector must have only three outcomes for a terminal scope:

### PROJECT
All required Product facts are current.
Generate/update Shrimp tasks.

### CODEBASE_MAPPING_REVIEW
Product facts are complete, but task partitioning needs engineering judgment about current code architecture.
This review changes only task projection unless it reveals a material architecture decision that should have been Product truth.

### REOPEN_PRODUCT
Only if objective evidence shows the existing terminal receipt omitted a material Product/engineering decision required by its declared purpose.
Return the exact missing fact to prodpro and invalidate/reassess affected closure.

`REOPEN_PRODUCT` is exceptional and indicates a deficiency in purpose closure, not a routine enrichment step.

## 9. Admin-first Vitreum scenario

Recommended graph shape:

Vitreum : Product
- Admin : Capability
- Coach : Capability
- Content/Studio : Capability

Under Admin:
- Functions / lower realization scopes;
- requirements;
- criteria;
- interfaces;
- decisions;
- verification expectations.

Shared/future interfaces are explicit graph relations, for example:
- Admin ↔ shared identity responsibility;
- Admin ↔ future Coach contract boundary;
- Admin ↔ Content/Studio boundary;
- shared information ownership;
- compatibility expectations.

### Phase 1

Vitreum root:
- LOCAL closed sufficiently to define overall boundary and integration intent;
- not TERMINAL.

Admin:
- purpose = "Admin v1 implementation projection / independent realization";
- Admin subtree reaches TERMINAL;
- Coach/Content remain non-terminal.

This is structurally compatible with current refinement logic.

### Task generation

Task projector targets Admin's terminal receipt and subtree.

Only Admin tasks + genuinely required shared/enabling tasks are created in Shrimp.

Coach/Content tasks are not generated yet.

### Production

Current prodpro does not provide an Admin-only `publish` operation.

Therefore two separate meanings must not be conflated:

1. **prodpro Product publication** = whole Product root pre-code readiness.
2. **implementation/release of a terminal subproduct scope** = downstream Developer/CI responsibility.

For Admin-first, use Admin's terminal purpose-bound receipt as the basis for downstream implementation/release authorization.

Do not mark Admin as a nested Product just to bypass root publication.

If later UX needs a durable "export this terminal scope" operation, add a bounded subtree readiness/export operation rather than weakening whole-Product publication semantics.

## 10. Future integration with Coach/Content

Admin-first is valid only if its accepted graph preserves future integration constraints.

The graph must already capture, where material:
- shared interface contracts;
- ownership of shared information;
- authentication/authorization boundaries;
- event/API compatibility;
- state/data lifecycle boundaries;
- modes/configurations in which sibling capabilities are absent;
- degraded/standalone behavior;
- future integration verification expectations.

When Coach is later refined:
- only dependencies touching accepted Admin contracts should affect Admin currentness;
- unrelated Admin internals remain current;
- changed shared interface contracts reopen only the affected closure/task projections.

This matches current targeted re-entry philosophy and NASA interface-management/product-integration guidance.

## 11. Minimal future changes after current Codex implementation

### Required for graph→Shrimp projection

A separate projector/integration layer is required because prodpro intentionally has no task manager.

It can live in Developer or a thin integration MCP and should:
1. receive target node + purpose + terminal receipt/revision;
2. request bounded prodpro focus/project/impact data;
3. inspect current code topology;
4. derive candidate Shrimp tasks;
5. perform bounded engineering review of task partitioning;
6. upsert Shrimp tasks with Product trace.

No new Product task-state fields are required.

### Potential prodpro changes

Not immediately required:
- new Feature Type;
- parent_task relation;
- task IDs;
- estimates;
- sprint fields.

Potentially useful later, only if evidence proves necessity:
- a sourced `Feature` Type specializing/clarifying client-valued Function semantics;
- a bounded terminal-scope export/readiness receipt optimized for projector consumption.

### Publication

Do not change whole-Product `publish` merely to support Admin-first task generation.

If independent release governance needs a prodpro operation, define a separate **scope realization/release-readiness receipt** with explicit claim ceiling rather than making subtree publication masquerade as whole-Product publication.

## 12. Current support matrix

| Capability | Current prodpro |
|---|---|
| Model Vitreum root + Admin/Coach/Content branches | YES |
| Represent Admin as Capability/Function subtree | YES |
| Make Admin subtree purpose-bound LOCAL/TERMINAL | YES |
| Leave Coach/Content non-terminal while Admin is terminal | YES, provided ancestors have required LOCAL closure and no cross-obligation blocks Admin |
| Record future interfaces between branches | YES |
| Mark Admin as nested Product under Vitreum | NO; Product is root-only |
| Publish only Admin using current `publish` | NO |
| Publish whole Vitreum while Coach/Content are non-terminal | NO |
| Generate Shrimp tasks | NO; prodpro intentionally is not a task manager |
| Export bounded terminal scope through discover/focus/project data | PARTIALLY; read APIs exist, no dedicated task-projector contract |
| Native Feature Type | NO |
| Requirement/Criterion/Decision/Interface/VerificationPlan semantics | YES |

## 13. Final recommendation

The target architecture should be:

```
Vitreum Product
  ├── Admin capability/subproduct scope
  │     └── Function / realization scopes
  ├── Coach capability
  └── Content capability
```

For each independently realizable branch:

```
complete graph for explicit implementation purpose
→ purpose-bound TERMINAL receipt for that branch
→ deterministic bounded task projection
→ engineering-only partition review against codebase topology
→ Shrimp DAG
→ implementation/verification/deployment
```

There should be no normal post-terminal "is the Product information complete?" enrichment pass.

The graph becomes task-ready by making **implementation-projection readiness itself a purpose-bound completeness claim**, not by stuffing task metadata into every node.

Admin-first is therefore a sound target and is **already supported at the refinement/readiness layer**, but not yet as an independent prodpro publication or automatic Shrimp projection.
