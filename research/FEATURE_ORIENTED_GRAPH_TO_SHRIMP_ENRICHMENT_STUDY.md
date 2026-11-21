# Corrective Study — Feature-Oriented Product Graph Enrichment to Shrimp

Status: **SUPERSEDED ON POST-TERMINAL ENRICHMENT AND CURRENT-ONTOLOGY ASSUMPTIONS** by `research/GRAPH_SCOPE_TO_TASK_PROJECTION_AND_INCREMENTAL_RELEASE_STUDY.md`. Retained as supporting evidence for feature-oriented planning methods.

Former status: RESEARCH RESULT — supersedes the earlier broad rejection of feature anchoring.

Shrimp task: dfe0c936-dc5d-49df-a604-20020b572c37
Date: 2026-10-18

## 1. Question

Can a completed Product graph be turned into Shrimp work primarily by Feature, with lower-level graph content informing the implementation work, without assuming every graph node is a task?

The target interaction is:

"The Product is complete. If it is implementation-ready, create the Shrimp tasks."

The research must determine what information must already exist in Product truth and what must be created during a planning/refinement pass.

## 2. Evidence supporting feature-oriented planning

### Feature-Driven Development

The Agile Practice Guide describes Feature-Driven Development as:
- develop an overall model;
- build a features list;
- plan by feature;
- design by feature;
- build by feature.

Source:
- https://www.agilealliance.org/wp-content/uploads/2021/02/AgilePracticeGuide.pdf

FDD therefore provides direct method evidence that Feature can be the primary planning/delivery anchor.

Important limitation:
FDD uses a specific meaning of feature: a small client-valued function. Larger groupings are feature sets or broader subject areas.

Therefore "Feature -> task" is evidence-backed only if this project's Feature node is at a comparable implementation-ready granularity.

### NASA product-oriented WBS

NASA Software Engineering Handbook states that a product-oriented WBS groups work activities by the product or service they support.

Sources:
- https://swehb.nasa.gov/spaces/SWEHBVD/pages/102695623/7.05%2B-%2BWork%2BBreakdown%2BStructures%2BThat%2BInclude%2BSoftware
- https://www.nasa.gov/wp-content/uploads/2018/09/nasa_systems_engineering_handbook_0.pdf

This supports feature/product anchors for work organization.

It does not say every product node is a task.

### Scrum refinement and implementation planning

The current Scrum Guide says Product Backlog refinement breaks items down and adds detail, and during Sprint Planning Developers plan the work necessary to create a Done increment, often by decomposing selected backlog items into smaller work items.

Source:
- https://scrumguides.org/scrum-guide.html

This strongly supports a separate planning/refinement step between Product item and executable work.

### SEI feature/domain model evidence

SEI Feature-Oriented Domain Analysis establishes feature/domain modeling, and later SEI work describes mapping domain information into design.

Sources:
- https://www.sei.cmu.edu/library/feature-oriented-domain-analysis-foda-feasibility-study/
- https://www.sei.cmu.edu/library/mapping-a-domain-model-and-architecture-to-a-generic-design/

This supports the idea that a feature/domain graph can be upstream of design/work decomposition, not identical to it.

## 3. Corrected conclusion

Feature-oriented projection is feasible and is likely the best default for this Product if the graph has a clear Feature layer.

But the safe rule is:

**implementation-ready leaf Feature -> primary Shrimp task candidate**

not:

**every Feature-like node -> task**

and not:

**every descendant node -> subtask**

The graph hierarchy and task hierarchy have different semantics.

## 4. What counts as a task-anchor Feature

A Feature is a strong top-level task candidate when all are true:

1. It expresses one coherent client/user/Product-valued outcome.
2. Its accepted scope boundary is known.
3. Its requirements/criteria are sufficiently complete and current.
4. Its relevant interfaces/dependencies are represented.
5. Material engineering decisions needed before implementation are resolved.
6. Verification/acceptance intent is known.
7. It is small/coherent enough to be realized and verified as one bounded implementation responsibility.
8. Shared work with other Features has been identified rather than hidden inside it.

If these are false, the node may actually be:
- a capability;
- a feature set;
- a domain area;
- a broad branch;
- or an unresolved Feature needing decomposition/refinement.

Those higher-level nodes are useful grouping anchors but should not automatically become executable tasks.

## 5. What descendants mean

Descendants under a Feature should be classified by semantic role.

### Descendants that normally become task context, not subtasks

Examples:
- requirement;
- acceptance criterion;
- decision;
- evidence/source;
- verification criterion/plan;
- interface definition;
- constraint;
- concern/obligation.

They enrich the Feature task's:
- description;
- implementation guide;
- verification criteria;
- source trace;
- dependency reasoning.

They are not tasks merely because they are children.

### Descendants that may become separate work items

A descendant becomes a separate Shrimp task candidate when it represents an independently completable/verifiable work responsibility, for example:
- a lower-level Feature;
- a separable implementation slice;
- an interface/integration responsibility;
- a shared enabling artifact;
- a dedicated verification activity;
- a migration/transition activity required by the Feature.

The semantic test is independent work responsibility plus measurable completion, not graph depth.

## 6. Important current Shrimp limitation

The current Shrimp task record in Developer contains:
- id;
- name;
- description;
- notes;
- dependencies;
- relatedFiles;
- implementationGuide;
- verificationCriteria;
- status;
- analysisResult;
- timestamps.

There is no persisted parent_task_id or explicit parent/subtask relation in the current tool/store contract.

Therefore current Shrimp natively represents a task DAG, not a true containment hierarchy.

Do not misuse dependencies to mean parent/child; dependency means execution prerequisite.

Without rewriting Shrimp, the cleanest projection is:
- one Shrimp task per implementation-ready leaf Feature when possible;
- additional tasks only for real separable work;
- feature/source identity carried in description/notes/trace;
- dependencies used only for actual execution order.

A future UI may group tasks by source Feature without changing Shrimp execution semantics.

## 7. What must exist during normal Product graph construction

These are Product or engineering facts needed whether or not Shrimp exists.

They should be represented during Product development when applicable and evidence-backed:

### Feature meaning
- stable identity;
- user/Product outcome;
- purpose;
- scope/boundary;
- relationships to parent capability/branch.

### Required behavior
- accepted requirements;
- acceptance criteria;
- state/mode/condition behavior where material;
- error/failure behavior where material.

### Allocation and relationships
- relevant Product elements/responsibilities;
- interfaces;
- external dependencies;
- cross-feature relationships.

NASA interface-management guidance emphasizes defining and controlling interfaces because they determine integration responsibilities.

Source:
- https://www.nasa.gov/reference/6-3-interface-management/

### Quality/cross-cutting obligations
Applicable security, privacy, accessibility, performance, reliability or other obligations must already be traced to the affected Feature/scope when Product truth requires them.

### Verification intent
At minimum:
- what must be demonstrated to call the Feature correct;
- applicable method/criterion when already knowable.

NASA verification planning treats requirements, architecture, design, units/components/system and their verification activities as lifecycle work products.

Source:
- https://swehb.nasa.gov/spaces/7150/pages/16450576/SWE-028%2B-%2BVerification%2BPlanning

### Required engineering decisions
If an architecture/provider/interface/data decision materially determines Product realization and must remain traceable under change, it belongs in the Product/engineering graph, not only in a task note.

## 8. What should NOT be forced into Product graph during normal Product definition

These are usually planning/execution details unless they become binding engineering decisions:

- Shrimp task IDs;
- task status;
- assignee;
- sprint/iteration;
- estimate;
- execution order chosen only for convenience;
- exact command sequence;
- temporary implementation notes;
- current file paths discovered during coding;
- batching of work for one agent;
- task granularity chosen for executor limits.

Putting these into Product truth would mix Product authority with task-state authority.

## 9. Is an enrichment pass required?

Yes, but it should be a **planning projection/enrichment pass**, not a second Product-definition phase.

Reason:
Product completeness answers "what Product must exist and what is accepted."
Executable-task readiness also requires "how this accepted scope will be realized as bounded work."

FDD has separate "plan by feature" and "design/build by feature" stages after the overall model/features list.
Scrum has refinement and then planning of the work necessary to implement selected Product Backlog items.

Therefore a transformation step is method-supported.

### The enrichment pass first checks, then adds only what is missing

1. Read the completed/current Feature scope.
2. Gather its Product facts.
3. Determine whether enough implementation information already exists.
4. If a missing fact is actually Product/architecture truth:
   - resolve it through the correct owner/engineering authority;
   - write it back into the Product graph through prodpro.
5. If the missing information is planning-only:
   - keep it in the derived task projection/Shrimp;
   - do not mutate Product truth.
6. Generate or update Shrimp tasks.

If the graph is already rich enough, the pass may be almost purely deterministic and need no new Product data.

## 10. Minimum information contract before task generation

For each task-anchor Feature, the planning projector must be able to answer:

### Product-side inputs
- What user/Product outcome is being delivered?
- What is in/out of scope?
- Which accepted requirements/criteria must be satisfied?
- Which Product elements/interfaces are affected?
- Which other Features/scopes share or depend on this behavior?
- Which accepted engineering decisions constrain realization?
- What proves the Feature is correctly realized?
- Which material obligations apply?

### Planning-enrichment outputs
- What bounded implementation result closes this work?
- Is one task enough, or are multiple work units required?
- Is there shared/integration/verification work outside this Feature?
- Which work units have real prerequisites?
- What implementation guidance is necessary for an execution agent?
- What verification criteria can Shrimp use?
- Which Product IDs/revision provide traceability?
- Which files/components are currently implicated, if codebase evidence is available?

## 11. Recommended projection pipeline

### Step A — Product completeness/readiness check
prodpro confirms the Product scope is current enough for implementation planning.

### Step B — select task-anchor Features
Identify leaf/coherent Features, not broad capabilities/feature sets.

### Step C — planning enrichment
For each Feature:
- collect requirements/criteria/decisions/interfaces/verification;
- inspect current architecture/code when needed;
- resolve any missing material engineering decision;
- determine bounded realization work.

### Step D — work decomposition
Default:
- one Feature -> one Shrimp task if independently implementable/verifiable.

Split only when evidence shows:
- multiple technical implementation boundaries;
- independent lower-level Features;
- integration boundary;
- shared enabling work;
- separate verification responsibility;
- executor/provider granularity requires it.

### Step E — dependency derivation
Use only real execution prerequisites:
- artifact A required before B;
- interface implementation before integration;
- implementation/integration before dedicated verification;
- required engineering decision before realization;
- external environment/provider prerequisite.

Do not infer dependency from parent-child Product containment.

### Step F — Shrimp projection
Populate existing fields:
- name: Feature-oriented action/outcome;
- description: Feature scope plus Product trace;
- implementationGuide: resolved realization guidance;
- verificationCriteria: accepted criteria and planned evidence;
- dependencies: only real execution prerequisites;
- relatedFiles: current code/artifact mapping when known;
- notes: source Feature IDs/revision/projection identity.

No new task store.

## 12. Feature task versus supporting tasks

Example:

Product
  Coach
    Feature: Start coaching session
      Requirements...
      Criteria...
      Interface to identity...
      VerificationPlan...

If this is implementation-ready:
- Shrimp task: Implement "Start coaching session"

Its requirements/criteria are task inputs, not subtasks.

If identity integration is shared across Coach and Admin:
- separate Shrimp task: Implement shared identity integration
- Feature tasks may depend on it only if the artifact is a true prerequisite.

If end-to-end verification spans Coach + Admin:
- separate verification task after relevant implementation/integration.

## 13. Adversarial cases

1. Broad node "Coach" contains many user outcomes.
   - not one task; it is a capability/feature set.

2. Leaf Feature has 12 Requirement children.
   - still potentially one task; requirements are criteria/context.

3. One Feature touches frontend/backend/database.
   - may need multiple work units because Shrimp itself advises separating technical domains; Feature remains common source anchor.

4. Two Features share one platform mechanism.
   - one shared enabling task, not duplicated Feature subtasks.

5. One child node is a Decision.
   - never a task solely because it is a child.

6. One child is a separate user-valued subfeature.
   - can become its own task if independently implementable/verifiable.

7. Feature is complete semantically but architecture decision is unresolved.
   - task generation pauses for engineering resolution; accepted decision returns to Product graph.

8. Feature is complete and architecture known, but estimate/order is unknown.
   - Product graph need not change; planning pass determines execution planning.

9. Feature change affects completed Shrimp work.
   - create rework/reverification task rather than rewriting historical completion.

10. Parent/child relation exists but no execution prerequisite.
   - do not create a Shrimp dependency edge.

## 14. Deterministic versus REVIEW work

### Deterministic when graph facts are present
- gather Feature closure;
- collect accepted requirements/criteria;
- trace interfaces/verification;
- determine whether source facts changed;
- map one ready leaf Feature to one candidate task;
- populate description/verification trace;
- detect shared referenced obligations/interfaces;
- reconcile existing projected task identity.

### Requires engineering/model REVIEW
- deciding if Feature is small/coherent enough for one task;
- choosing implementation boundary;
- deciding whether shared concern needs a shared task or only distributed criteria;
- deciding separate verification task versus local verification criteria;
- deriving code/artifact mapping where not explicit;
- deciding real execution order when Product relationships do not determine it.

### Must remain unresolved
- unknown architecture/provider decision;
- unknown interface responsibility;
- missing verification method;
- unsupported sequencing assumption;
- ambiguous Feature boundary.

## 15. Does Product graph need new fields?

Not established by this research.

Most required information may already be representable through existing node/relationship kinds such as Feature/Requirement/Criterion/Decision/VerificationPlan/interface relationships and existing provenance/currentness mechanisms.

Any new Product Profile field would require the project's mandatory evidence/registry process later.

The immediate implementation should first attempt projection using current canonical graph semantics.

## 16. Conclusion

Feature-oriented execution is supported by recognized engineering/agile methods and is a better default than the earlier generic work-scope-only framing.

Recommended model:

Product/capability hierarchy
→ implementation-ready leaf Features
→ planning enrichment pass
→ Feature-oriented Shrimp tasks
→ extra shared/integration/verification tasks only when evidence requires them.

The enrichment pass is required conceptually, but it should not duplicate Product definition.

Product facts discovered during enrichment go back into prodpro.
Task-only execution detail goes directly into the Shrimp projection.

Current Shrimp has no explicit parent/subtask field, so do not fake containment with dependency edges. Use Feature as the primary source anchor and keep the executable DAG semantically correct.
