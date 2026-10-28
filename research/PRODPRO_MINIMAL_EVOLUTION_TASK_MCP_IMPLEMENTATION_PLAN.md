# prodpro Minimal Evolution, Task Projection, MCP Presence, and Semantic-Admission Implementation Plan

Status: **FINAL PLANNING ARTIFACT — NO IMPLEMENTATION AUTHORITY**

Date: 2026-10-18

Purpose: provide one evidence-backed implementation plan to hand to Codex after the current prodpro implementation pass is complete.

This document is not Product truth, not a Product Profile schema, not a second planner, and not a task store. It records the smallest currently justified changes and explicitly rejects unsupported additions.

Supersession scope:
- supersedes prior recommendations that would create a separate Product per delivery phase;
- supersedes prior recommendations that would create a persisted Phase/Slice/FeatureSet object merely to represent incremental delivery;
- supersedes prior recommendations that would make Developer a required prodpro integration boundary;
- supersedes the normal use of a post-terminal "is Product information complete?" enrichment pass;
- retains supporting evidence from earlier studies on source accounting, terminality, task decomposition, configuration history, and feature-oriented delivery where still applicable.

---

## 1. Binding owner intent

The required behavior is:

1. One Product has one evolving canonical graph.
2. The graph is progressively expanded, refined, realigned, and revised over time.
3. A delivery objective may require deep completeness in one area and only the minimum required behavior from other areas.
4. The delivery objective is not required to correspond to one branch/subtree.
5. No new Product graph is created merely because the owner changes near-term delivery focus.
6. Historical Product states remain exact and inspectable.
7. A completed purpose-bound scope can be projected to implementation tasks without re-defining Product meaning.
8. prodpro remains an independent standard MCP server, usable by Codex CLI, ChatGPT/agent hosts, Developer, or any other compatible MCP client.
9. prodpro does not become a task executor or persistent task-state authority.
10. Models may not add Product Types, Relations, attributes, fields, rules, or other semantic elements merely because they are conventional, convenient, common, aesthetically tidy, or remembered by the model.
11. Every semantic addition must have a valid authority/evidence basis and a demonstrated reason to exist.
12. Product Profile field admission remains governed only by `planning/PRODUCT_PROFILE_SCHEMA.md`; this plan does not create a parallel Product Profile registry.

---

## 2. Mandatory evidence/admission rule for every implementation change in this plan

No code/schema/tool/field proposed by this plan is admissible unless its row records:

- exact responsibility/gap;
- current evidence that the gap exists;
- authoritative/applicable reference;
- reason for existence;
- smallest adequate shape;
- ablation: what fails if omitted;
- claim ceiling;
- explicit rejection of larger alternatives when they add no proven responsibility.

If implementation discovers that a proposed item is unnecessary because existing primitives cover the responsibility, the item MUST be removed from the implementation plan rather than retained for symmetry or convenience.

This is the same governing discipline as the Product Profile field-admission rule, applied here to prodpro engineering changes.

---

# 3. Current implementation facts — verified from current /root/newOne source

## 3.1 prodpro is already an independent standard local MCP server

Current code:
- `prodpro/src/main.rs`
- `prodpro/src/mcp.rs`
- `prodpro/Cargo.toml`

Observed facts:
- `prodpro mcp --data PATH` serves using `rmcp::transport::stdio()`.
- stdout is protocol-only.
- rmcp is used as the MCP server SDK.
- server identity is `prodpro`.
- server instructions are returned by the MCP server.
- tool input/output schemas are generated from typed Rust structures.
- there is no Developer runtime dependency and no task manager in prodpro.

External evidence:
- MCP SDK stdio transport exists specifically for local client-spawned MCP servers.
  - https://ts.sdk.modelcontextprotocol.io/v2/serving/stdio
  - https://ts.sdk.modelcontextprotocol.io/v2/api/%40modelcontextprotocol/server/server/stdio.html
- OpenAI documents MCP servers as directly configurable in Codex.
  - https://developers.openai.com/learn/docs-mcp
- OpenAI documents that ChatGPT and Codex use MCP server instructions alongside tool metadata.
  - https://developers.openai.com/plugins/build/mcp-server

Conclusion:
**No Developer-specific adapter is justified.**
prodpro already has the correct architectural role: an independent MCP server.

Claim ceiling:
MCP availability does not prove that every model/host will invoke prodpro automatically. Invocation behavior is owned partly by the host/model configuration.

---

## 3.2 prodpro already has one evolving canonical Product graph

Current `State` contains:
- one canonical `Product`;
- Matters;
- Proposals;
- Reviews;
- RefinementReceipts.

The canonical Product contains:
- Sources;
- Terms;
- Concerns;
- Nodes;
- Edges;
- Rules;
- Views.

Accepted changes replace/add/remove records in the same Product and create a new revision; they do not create a new Product merely because the delivery objective changes.

Conclusion:
**The one-evolving-graph requirement is already aligned with current architecture. No new graph/store is justified.**

---

## 3.3 prodpro already has purpose-bound refinement

Current `RefineRequest` includes:
- exact current revision;
- target node id;
- owner purpose;
- LOCAL or TERMINAL stage.

Current `RefinementReceipt` includes:
- target node;
- purpose;
- stage;
- server-owned semantic basis digest;
- immutable owner decision event.

Current census procedure binds a routing subject to an exact accepted OWNER_DECISION purpose Source.

Current `census::active_purpose` derives the purpose for an exact routing subject.

Conclusion:
**"Completeness" is already purpose-bound rather than universally absolute.**

---

## 3.4 the same purpose can apply to subjects in different branches

Current census routing:
- routing Rules contain Node ids in their inputs;
- purpose comes from an accepted OWNER_DECISION Source;
- multiple routing subjects can be bound to the same purpose Source/content;
- inherited accounting must bind the same purpose.

Therefore a delivery objective does not require a new persisted Phase/Slice object.

Example:

```
Vitreum : Product
├─ Admin : Capability
│  ├─ Function A
│  └─ Function B
├─ Coach : Capability
│  ├─ Coach function required by Admin v1
│  └─ other Coach functions
└─ Content : Capability
   ├─ Story/comment generation required by Admin v1
   └─ heavy video/content production
```

One accepted purpose can route:
- Admin / required Admin functions;
- the minimum Coach function(s);
- the minimum Content function(s).

Other Coach/Content functions remain outside the current purpose and may remain non-terminal.

Conclusion:
**Do not add `Phase`, `ReleaseSlice`, `FeatureSet`, or a second Product merely to represent this scenario.**

---

## 3.5 historical full snapshots already exist

Current SQLite schema:
```
commits(
  seq INTEGER PRIMARY KEY,
  event TEXT NOT NULL,
  snapshot TEXT NOT NULL
)
```

Every accepted write appends:
- one immutable Event;
- one full Snapshot.

Snapshot includes:
- workspace revision;
- Product revision;
- full State;
- Analysis.

`history(revision)` returns the captured historical Snapshot.
`inspect`, `project`, `trace`, etc. can operate against historical revisions.

Conclusion:
**Do not create a second history database, event store, snapshot format, or version-control subsystem.**

---

## 3.6 one history gap exists: no server-owned event timestamp

Current Event includes:
- id;
- revision;
- previous_revision;
- product_revision;
- actor;
- action;
- reason;
- changed_ids;
- invalidated_ids.

There is no event timestamp.

Therefore history is ordered and revision-addressable but not canonically date/time-addressable.

This is a real gap for the requested UI behavior:
> "show me how the graph looked on/date around X."

---

## 3.7 current graph admission is strong, but not yet the full "necessity before semantic addition" gate

Current protections include:

### Closed wire shape
Most canonical records use:
`#[serde(deny_unknown_fields)]`

Therefore callers cannot insert arbitrary undeclared JSON fields into protocol records.

### Terms are source-backed
A Term requires:
- id;
- label;
- meaning;
- nonempty Sources;
- explicit class/property roles/ancestry;
- impact direction.

`graph::validate_product` requires Term Sources to resolve.
Analysis blocks Terms lacking qualified engineering basis.

### Nodes are source-backed and typed
A Node requires:
- id;
- label;
- nonempty admitted class Terms;
- statement;
- nonempty Sources;
- nonempty Concerns.

Node Types must resolve to admitted class definitions.

### Edges are source-backed
An Edge requires:
- source;
- admitted property predicate;
- target;
- nonempty Sources.

Edge predicates must resolve to admitted property definitions.

### Nodes and Edges require current interpretation review
Analysis blocks Node/Edge interpretation lacking a current source/dependency-bound acceptance receipt.

### Proposals carry reason + evidence
A Proposal is atomic, revision-bound, has explicit reason and nonempty evidence.
Capture is not acceptance.

### Remaining gap
A new/changed semantic Term can satisfy structural/source-authority checks without a distinct mandatory target-specific record answering:

- why this class/property/datatype is necessary;
- why existing admitted vocabulary is insufficient;
- why it is applicable here;
- what exact claim ceiling applies.

The Term `meaning` documentation expects definition + claim ceiling, and the Proposal has reason/evidence, but current runtime does not require a target-specific necessity review for each vocabulary addition.

Therefore current prodpro does **not yet fully guarantee**:
> "the model cannot introduce a semantic field/attribute/type merely because it seems customary."

It strongly constrains the model, but the necessity/non-redundancy part remains incomplete.

---

# 4. Final architecture

## 4.1 One graph; many purpose-bound baselines

Do not persist "phase" as Product truth.

Define a **purpose-bound baseline** as a derived historical/readiness view, not a new record type.

A purpose-bound baseline is reconstructed from existing canonical records:

- exact Product/workspace revision;
- exact OWNER_DECISION purpose Source;
- routing subjects using that purpose;
- current source/member accounting for those subjects;
- current LOCAL/TERMINAL receipts;
- relevant supported Nodes/Edges/Rules/Reviews;
- blockers/unresolved Matters for those subjects.

No `baseline_id`, `phase_id`, `slice_id`, or `feature_set_id` is required in Product truth.

### Why this is sufficient

The graph already records:
- exact purpose;
- exact subjects;
- exact revision;
- exact source accounting;
- exact refinement receipts.

Persisting another object would duplicate those authorities.

### External basis

NASA Configuration Management:
- a baseline is an agreed-to description at a point in time;
- the current baseline becomes the basis for subsequent change;
- historical/current configuration information must remain available.
Reference:
https://www.nasa.gov/reference/6-5-configuration-management/

Claim ceiling:
NASA supports baseline/evolution/change-control concepts; it does not define prodpro's specific data structure.

---

## 4.2 Baseline can span multiple branches at unequal depth

A current objective may include:
- an entire deep Admin scope;
- a few required Coach functions;
- a few required Content functions;
- explicitly represented interfaces/shared responsibilities.

This is normal and must not distort the hierarchy.

The selected Product meaning remains where it naturally belongs:
- Admin under Admin;
- Coach behavior under Coach;
- Content behavior under Content.

The common purpose binds them operationally for this delivery objective.

### Example

Owner objective:
"Make Admin v1 operational. Admin needs RAG-based Direct answers, Coach guidance for following/commenting, and lightweight story/comment content generation. Heavy video/content production is not part of this objective."

Correct graph behavior:
- Admin is refined deeply.
- Required Coach functions are refined only as far as this purpose needs.
- Required Content functions are refined only as far as this purpose needs.
- unrelated Coach/Content work remains open.
- interfaces/shared responsibilities are explicit.
- no node is reparented merely to fit the delivery plan.

### External basis

NASA Product Integration:
- lower-level products are assembled into higher-level products;
- interfaces are pathways of interactions and need engineering across the lifecycle;
- integration starts in concept definition;
- lower-level products can be individually realized before later higher-level integration.
Reference:
https://www.nasa.gov/reference/5-2-product-integration/

NASA Product Realization/Implementation:
https://www.nasa.gov/reference/5-0-product-realization/
https://www.nasa.gov/reference/5-1-product-implementation/

Claim ceiling:
These sources justify staged lower-level realization + planned integration, not a particular Vitreum decomposition.

---

# 5. What "complete" means after this plan

There is no single universal boolean "Product complete."

A readiness claim is:

```
exact revision
+ exact purpose
+ exact subject(s)
+ exact evidence/accounting
+ exact claim ceiling
```

For a subject that is TERMINAL for an implementation purpose:

> every material Product/engineering fact required by that admitted purpose must already be resolved/current within the represented/evidence-bounded scope.

Therefore the normal next step MUST NOT ask:
"Is Product information complete?"

If task projection discovers a truly material missing Product/engineering decision, the terminal claim was insufficient for its stated purpose and the affected subject is reopened.

This is exceptional re-entry, not normal enrichment.

---

# 6. Final task-conversion workflow

prodpro remains Product authority.
The external task system remains task/status authority.

Shrimp is one current example. Another MCP task system may be used later without changing Product semantics.

## 6.1 Trigger

Owner/model asks:
> "For purpose P, create implementation tasks."

## 6.2 Read the exact purpose-bound baseline

The model/agent uses standard prodpro MCP tools to obtain:
- current revision;
- exact purpose Source;
- subjects routed to that purpose;
- terminal/local state;
- focused graph context;
- requirements/criteria/decisions/interfaces/verification;
- blockers and known dependencies.

Initial implementation MUST use existing tools rather than adding a new baseline/task tool:
- discover;
- snapshot at milestone when bounded full-state export is appropriate;
- focus;
- refinement;
- project;
- trace;
- impact;
- inspect/history as needed.

A new convenience read tool is REJECTED at this stage because no correctness gap has been demonstrated. Add one only after measured context/call overhead or an actual ambiguity proves necessity.

## 6.3 Select implementation anchors

Do not require a new `Feature` Type.

Current ontology already provides:
- Capability;
- Function;
- Requirement;
- Criterion;
- Decision;
- Interface;
- VerificationPlan;
- etc.

Default task anchors should be the lowest coherent purpose-terminal Product scopes that represent independently realizable behavior/results.

Often this will be a Function.
Sometimes a narrow Capability may be appropriate.

A new Feature Type is admissible only if later evidence proves:
- Function/Capability semantics cannot represent an important distinction;
- that distinction changes validation/task projection behavior;
- an authoritative/recognized method supports it;
- its omission causes a concrete failure.

Otherwise Feature is REJECTED as duplicate vocabulary.

## 6.4 Product graph supplies "what/why/constraints"

For each anchor, collect:
- outcome/purpose;
- in/out scope;
- Requirements;
- Criteria;
- Decisions;
- Interfaces;
- relevant state/behavior/scenarios;
- applicable concerns/obligations;
- VerificationPlan;
- current cross-branch/shared dependencies;
- exact Source/revision trace.

No task metadata is added to Product truth.

## 6.5 current codebase supplies "where/how to partition execution"

The agent then inspects the implementation repository using whatever engineering tools the host provides:
- source/code;
- Git;
- language server;
- code graph;
- test/build system;
- architecture documents.

This may cause one complete Product Function to map to several executable tasks because implementation topology differs from Product semantics.

Example:
one terminal Function may require:
- backend API work;
- database/persistence work;
- UI work;
- integration/verification work.

This does not mean Product information was incomplete.

## 6.6 task partitioning

Partition only for executable responsibility.

For current Shrimp, provider constraints currently include:
- independently completable/verifiable tasks;
- recommended roughly 1–2 working-day granularity;
- avoid one task spanning several technical domains;
- explicit interfaces/dependencies/verification criteria.

These are Shrimp provider constraints, not Product truth.

## 6.7 map graph facts into existing task fields

Current Shrimp needs no schema modification.

Use existing fields:

- `name`:
  action/result-oriented task title.

- `description`:
  bounded implementation responsibility + exact Product source identities.

- `implementationGuide`:
  accepted engineering decisions, interfaces, constraints, and codebase mapping.

- `verificationCriteria`:
  Product Criteria/VerificationPlan translated into executable verification evidence.

- `dependencies`:
  only true execution prerequisites.

- `relatedFiles`:
  current implementation mapping discovered from codebase.

- `notes`:
  exact prodpro Product revision, purpose Source id, subject ids, and task-projection rationale.

No new Shrimp field is required initially.

## 6.8 dependencies are not hierarchy

Do not use Shrimp dependency edges to mimic Product parent/child relationships.

A Shrimp dependency is valid only when there is an actual execution prerequisite.

Product hierarchy remains in prodpro.

UI/grouping may display tasks under their source Product scope without altering task semantics.

## 6.9 repeat projection after graph revision

When Product meaning changes:
1. use prodpro currentness/impact to identify affected subjects;
2. inspect tasks whose notes/source trace reference those subjects;
3. leave unrelated tasks untouched;
4. update pending tasks where responsibility is still the same;
5. do not rewrite historical completed task execution;
6. create rework/reverification tasks when completed work is invalidated.

No new task store or projector database is justified.

---

# 7. Semantic-admission hardening — required minimal prodpro change

This is the most important correctness change in this plan.

## 7.1 Invariant

No model-originated semantic vocabulary addition or change may become accepted merely because:
- it is conventional;
- it appears in similar systems;
- it is a common field name;
- it makes schemas look symmetric;
- it may be useful later;
- the model remembers it;
- the implementation would be easier with it.

Every accepted semantic addition must have:
1. evidence/authority;
2. applicability;
3. explicit reason for existence;
4. bounded meaning/claim;
5. a current review/decision.

## 7.2 Use existing primitives; do not add justification fields

Do NOT add:
- `reason_for_existence` to every Node;
- `necessity` to every Term;
- `claim_ceiling` to every protocol struct;
- `reference` to every field;
- a new SemanticAdmission table;
- a parallel schema registry.

Those would duplicate existing Proposal/Review/Source/Term structures.

Use existing:
- `Proposal.reason`;
- `Proposal.evidence`;
- `Change::Review`;
- `Review.reason`;
- `Review.evidence`;
- server-computed `Review.basis`;
- `Term.sources`;
- `Term.meaning` (already documented as source-backed definition + applicable claim ceiling);
- `Rule.ceiling`;
- Source authority/currentness qualification.

## 7.3 Required runtime rule

For any proposal that inserts or semantically changes a canonical **Term** that can act as:
- class;
- property;
- datatype;
- supertype/superproperty;
- dependency-impact-bearing predicate;

the same atomic proposal MUST contain an explicit `Change::Review` targeting that Term.

The review must be accepted only with qualified supporting evidence.

The review question/decision must establish, within human/engineering judgment ceiling:
- the exact responsibility this Term is needed to represent;
- why existing admitted Terms are insufficient;
- why the Term is applicable now;
- the exact source-backed meaning;
- the bounded claim ceiling.

The server can deterministically enforce:
- review presence;
- exact target;
- evidence identity/currentness;
- source authority;
- review basis/currentness;
- no unknown ids.

The server cannot automatically prove that natural-language necessity reasoning is substantively correct. That remains a bounded REVIEW responsibility.

## 7.4 Extend the same rule only where justified

Candidate records:
- Concern;
- Rule;
- View.

Do not automatically require the same review for all of them until ablation is tested.

Current Concern already has explicit applicability/rationale/basis machinery.
Current Rule already has Sources + explicit ceiling.
Current View already has Sources and is only a projection.

Implementation must first test whether their current admission contracts already satisfy necessity/currentness.
Only add a mandatory per-target Review if an actual bypass is demonstrated.

## 7.5 Nodes/Edges

Current Node/Edge accepted changes already receive current interpretation reviews and must be source-backed.

Do not add duplicate fields.

Add tests to ensure:
- a Node cannot be admitted without qualified source/evidence/review;
- an Edge cannot be admitted without admitted predicate + qualified evidence/review;
- a batch proposal reason cannot silently authorize an unrelated target lacking evidence.

If the current auto-review mechanism allows a materially unrelated target to inherit generic proposal evidence, tighten the review admission logic rather than adding per-record metadata fields.

## 7.6 implementation/native fields such as `updated_at`

A database/API/code field is not automatically a Product graph field.

Existing Product Profile rule already states:
- native implementation source remains authoritative;
- Product/Profile should trace to stable source-backed leaves where material;
- not every implementation leaf is an independent Configuration Item.

Therefore:
- do not add `updated_at`, `created_at`, arbitrary ids, flags, endpoints, columns, etc. to canonical Product meaning just because they exist in implementation conventions;
- if a field materially satisfies a Requirement/Decision/interface/standard obligation, preserve a trace to the native source definition;
- if the field is merely local implementation detail, keep it in the implementation artifact;
- if the model proposes creating a material native field during planning, it must trace to accepted Product/engineering basis or remain proposal/unresolved.

This is the correct way to prevent "schema decoration" without copying every code field into prodpro.

---

# 8. Current answer to "does final prodpro already force necessity/reference for everything?"

## YES, partially:
- unknown wire fields are rejected;
- semantic Types/Relations must be admitted Terms;
- Terms require Sources and qualified engineering basis;
- Nodes/Edges require Sources;
- Nodes/Edges require current interpretation receipts;
- Concerns require applicability/evidence;
- Rules require Sources and claim ceiling;
- Proposals require reason + evidence;
- owner meaning cannot be manufactured by the agent.

## NO, not completely:
- new/changed Term admission does not yet require a dedicated target-specific necessity/non-redundancy review;
- source-backed does not itself prove "this field/property needs to exist";
- model language can still supply an apparently plausible Term meaning if the evidence/review process does not explicitly challenge necessity.

Required fix:
**tighten semantic admission using existing Review primitives; do not add a second justification schema.**

---

# 9. Event timestamp — the only currently justified new persisted field

## Proposed field

`Event.recorded_at`

### Shape
Server-owned RFC 3339 timestamp string in UTC.

Example:
`2026-10-18T15:42:31Z`

### Responsibility
Allow authoritative chronological history/timeline queries and display, not just sequence/revision ordering.

### Current gap
Current Event has no timestamp.
SQLite `seq` preserves order but not event time.
UUID v4 does not encode event time.

### Supporting references
NASA Configuration Management:
- configuration status accounting maintains current and historical configuration information and traceability.
- baselines are descriptions at points in time.
https://www.nasa.gov/reference/6-5-configuration-management/

RFC 3339:
- standardized interoperable Internet timestamp representation.
https://www.rfc-editor.org/info/rfc3339/

### Reason for existence
The requested behavior explicitly includes historical date-based navigation:
- view Product as it existed at an earlier date;
- correlate Product evolution with engineering history.

Without time, exact chronological ordering exists but date-addressed lookup/display cannot be authoritative.

### Claim ceiling
`recorded_at` records when prodpro committed the event to its local history.
It is NOT:
- the time the owner first conceived the idea;
- the time an external source was published;
- Git commit time;
- deployment time.

### Ablation
Without the field:
- revision history still works;
- date/time timeline cannot be canonical.

### Larger alternatives rejected
- no temporal database;
- no external event service;
- no event-sourcing replacement;
- no `updated_at` on every record;
- no per-Node timestamps.

One server-owned Event timestamp is sufficient because every accepted state transition already creates an Event + Snapshot.

---

# 10. Git correlation — optional integration with zero Product schema fields

Git coupling is useful but MUST remain optional because prodpro is host/repository agnostic.

## 10.1 Do not store the SQLite database in Git merely to obtain history

prodpro already stores append-only full historical snapshots.
Git-versioning the mutable SQLite file would duplicate history and create poor binary diffs/merge behavior.

## 10.2 Do not add `git_commit` to every Product/Event record initially

Not every prodpro Product is necessarily implemented in Git.
Not every graph revision corresponds to a source-code commit.
A core field would impose Git semantics on non-Git use.

## 10.3 Preferred optional binding: Git Notes

Git Notes can attach metadata to a commit without changing the commit itself.

Reference:
https://git-scm.com/docs/git-notes

Use a dedicated ref, conceptually:
`refs/notes/prodpro`

A note may contain:
```json
{
  "prodpro_revision": "...",
  "product_revision": "...",
  "purpose_source": "...",
  "subjects": ["..."]
}
```

The exact note schema is an integration artifact, not Product truth.

### Why Notes
- commit stays immutable;
- no prodpro core schema field;
- no Git history rewriting;
- notes themselves have their own Git history;
- one commit can be correlated with a Product baseline.

Git core model:
a commit identifies a repository tree state plus parent/history metadata.
Reference:
https://git-scm.com/docs/gitdatamodel.html

## 10.4 Workflow

After an implementation/release commit representing a purpose-bound Product baseline:
1. obtain exact prodpro revision/product revision;
2. obtain exact Git commit id;
3. attach a Git note under the dedicated ref;
4. later UI/agent can correlate Graph Snapshot ↔ Git commit.

No automatic hook is required initially.
No prodpro Git dependency is required initially.
An agent/CI may perform the binding.

Only add a prodpro CLI helper after repeated operational evidence shows direct `git notes` use is error-prone enough to justify it.

---

# 11. Timeline UX

Use existing prodpro history as authority.

Timeline entry:
- recorded_at;
- Event action/reason;
- Product revision;
- workspace revision;
- changed/invalidated identities;
- current/historical readiness;
- optional external Git-note correlation when available.

Selecting an entry:
- opens the exact historical Snapshot;
- graph/list/detail operate read-only against that revision;
- Product state is not copied;
- Git correlation, if available, is shown as external implementation history.

Do not add per-node history tables.
Node history is derived by filtering Events whose changed/invalidated identities intersect the node/known dependency closure.

---

# 12. Standard MCP integration — final design

## 12.1 Core rule

prodpro is not integrated into Developer.
Developer may connect to it, but so may any compatible client.

Architecture:

```
Codex CLI / ChatGPT / Agent host / Developer / other MCP client
                       |
                     MCP
                       |
                    prodpro
                       |
                product.sqlite
```

## 12.2 Codex CLI

OpenAI documentation shows Codex can configure MCP servers and share the configuration with its IDE extension:
https://developers.openai.com/learn/docs-mcp

For local prodpro, configure it as a stdio MCP process using the host's current supported syntax/config.

Do not hard-code one host's config format into prodpro runtime.

## 12.3 model behavior

The MCP server already returns instructions.
OpenAI documents ChatGPT/Codex as using server instructions alongside tool metadata:
https://developers.openai.com/plugins/build/mcp-server

Keep server instructions:
- concise;
- workflow-specific;
- clear about Product authority;
- clear that prodpro is not task-state authority.

Optional host/project instructions may say:
"When the user is defining/refining Product meaning or asks to plan from the Product, consult prodpro."

This is host guidance, not Product schema.

## 12.4 no universal invocation guarantee

MCP exposes tools/context; it does not force every possible host/model to call them.

Claim ceiling:
- prodpro can be a standard discoverable MCP server;
- supported hosts can be instructed/configured to use it;
- prodpro alone cannot prove that arbitrary hosts always invoke it.

Do not add a fake runtime guarantee.

---

# 13. Server-instruction update for task handoff

Current server instructions say prodpro is not a task manager.

Retain that.

Add only the following semantic guidance, if tests show it improves correct workflow without bloating instructions:

- a purpose may cover subjects from multiple Product branches;
- when a purpose-bound scope is terminal, do not reopen Product completeness merely to produce tasks;
- derive implementation work from terminal Product facts and pass task state to the client's task system;
- do not invent Product fields/Types/Relations for task convenience;
- any newly proposed semantic vocabulary must be source-backed and necessity-reviewed.

This is an instruction change, not a Product field.

Evidence:
OpenAI MCP-server guidance recommends server instructions for cross-tool workflows.
https://developers.openai.com/plugins/build/mcp-server

A/B or golden-prompt evaluation must confirm the added text materially improves model behavior before final inclusion.

---

# 14. Minimal implementation delta matrix

| ID | Proposed change | Persisted new field/state? | Necessity | Reference | Ablation / why omission fails | Claim ceiling |
|---|---|---:|---|---|---|---|
| P1 | Require target-specific necessity Review for new/changed semantic Terms | No | Source backing alone does not prove need/non-redundancy | Current Product Profile gate; current prodpro Source/Review architecture; engineering evidence discipline | Without it a plausible but unnecessary property/type may be admitted | Review/evidence can bound admission; cannot mathematically prove natural-language necessity |
| P2 | Add server-owned `Event.recorded_at` | **Yes: one field** | Canonical date/time timeline is otherwise impossible | NASA CM + RFC3339 | seq/revision has ordering but no time | Local commit time only |
| P3 | Purpose-bound multi-branch baseline as a **derived view of existing purpose routes/receipts** | No | Current delivery scope may cross branches | Current census/refinement primitives + NASA integration/CM | Without grouping semantics agent may incorrectly treat one subtree as phase | Bounded to represented subjects/routes; not universal missing-feature proof |
| P4 | Graph→task workflow using existing MCP reads + external task tool | No | Owner requires executable task output without new executor | Current Shrimp contract; NASA Product Realization; Scrum/FDD supporting planning separation | Without workflow tasks are ad hoc/untraceable | Generates work projection, not Product truth |
| P5 | Optional Git Notes correlation | No prodpro field | Cross-history navigation useful where Git exists | Git notes/data model + NASA CM | Omission loses Graph↔code correlation but not Product correctness | Optional correlation, not Product authority |
| P6 | Small server-instruction refinement | No | Generic MCP hosts need workflow guidance | OpenAI MCP server instructions | Omission may reduce tool-routing reliability | Behavioral guidance only |

Everything else is initially REJECTED.

---

# 15. Explicitly rejected additions

Do NOT add without new evidence:

- `Phase` Product Type;
- `ReleaseSlice` Product Type;
- `FeatureSet` merely to group current delivery;
- second Product for Admin/Coach/Content;
- new graph per delivery phase;
- `baseline_id` Product field;
- per-node `created_at` / `updated_at`;
- `git_commit` on every Event/Node;
- task IDs in Product graph;
- assignee/sprint/estimate in Product graph;
- a prodpro task database;
- a prodpro task executor;
- a Developer-specific adapter;
- an MCP proxy/router around prodpro;
- a generic notification/workflow engine;
- a second semantic-schema registry;
- a convenience `reason_for_existence` field copied onto every record;
- automatic Feature Type;
- a new multi-target refinement schema unless existing same-purpose routing/receipts fail an implementation test;
- a new read-only baseline tool unless measured call/context overhead proves existing reads inadequate.

---

# 16. Acceptance scenarios

## A. arbitrary property rejected

Agent proposes new property Term:
`updated_at`

Evidence:
"Most APIs have one."

Expected:
- source/convention alone is insufficient;
- necessity review cannot establish a current Product/engineering responsibility;
- property is not admitted to canonical vocabulary;
- native code may still have implementation-local timestamps where its own source/design requires them.

## B. justified event timestamp admitted

Engineering change:
`Event.recorded_at`

Evidence:
- exact history currently lacks event time;
- owner requires date-based historical timeline;
- NASA CM supports point-in-time baseline/status history;
- RFC3339 supplies timestamp format.

Expected:
- admitted as server-owned infrastructure field;
- one timestamp per Event;
- no timestamps copied onto every graph record.

## C. duplicate semantic property blocked

Agent proposes a new property whose admitted meaning is already covered by an existing property.

Expected:
- necessity review must explain why existing Term is insufficient;
- without material distinction, proposal rejected/no-change.

## D. purpose crosses branches

Purpose:
"Operational Admin v1 with minimum Coach guidance and lightweight Content generation."

Graph:
- Admin functions deep/current;
- required Coach function(s) current for same purpose;
- required Content function(s) current for same purpose;
- unrelated Coach/Content open.

Expected:
- same canonical graph;
- no Phase node;
- no new Product;
- purpose-bound receipts preserve exact baseline.

## E. later expansion

New owner purpose expands Coach.

Expected:
- same graph revised;
- prior Admin-v1 snapshots/receipts remain historical;
- only affected dependencies reopen.

## F. task generation

Owner:
"Create tasks for the current Admin-v1 purpose."

Expected:
- read exact terminal purpose-bound facts;
- do not ask generic Product-completeness questions;
- inspect codebase for execution partition;
- write tasks to Shrimp/external task tool;
- no task state persisted in prodpro.

## G. one Product Function maps to multiple tasks

Complete Function spans UI/backend/persistence.

Expected:
- Product remains one Function if that is semantically correct;
- task system may receive several executable tasks;
- Product graph is not distorted to match task granularity.

## H. historical timeline

At least three Product writes at different times.

Expected:
- each Event has server-owned `recorded_at`;
- UI can navigate chronological entries;
- selecting entry returns exact historical Snapshot.

## I. Git correlation

A Git commit is associated with a Product baseline using Git Notes.

Expected:
- commit object unchanged;
- prodpro SQLite unchanged by the note itself;
- agent/UI can show external code correlation where available;
- Product history remains valid if no Git repository exists.

## J. Codex CLI

Configure prodpro as local MCP server.

Expected:
- `prodpro mcp --data PATH` starts under Codex MCP configuration;
- tools discover/call normally;
- server instructions are available according to host support;
- no Developer dependency.

---

# 17. Implementation order for later Codex pass

Do not execute until current prodpro implementation/qualification pass is complete and its final source baseline is inspected.

## Stage 0 — re-onboard and freeze current baseline
Read:
1. STUDY_PROTOCOL.md
2. planning/PRODUCT_PROFILE_SCHEMA.md
3. planning/PRODUCT_PROFILE_ALIGNMENT.md (for historical/status constraints)
4. current root baseline/handoff
5. final prodpro source and tests
6. this plan

Confirm which conclusions remain current after the active Codex pass.

## Stage 1 — semantic-admission hardening
1. inspect current Term/Review/proposal acceptance paths;
2. prove the exact bypass with a failing test:
   - source-backed but unnecessary new property can otherwise be accepted;
3. implement the smallest mandatory Term necessity Review requirement;
4. avoid new fields;
5. add positive/negative tests;
6. verify current built-in catalog migration/compatibility implications.

## Stage 2 — purpose-baseline workflow tests
No schema change initially.

Add tests/fixtures proving:
- same purpose across Admin + selected Coach + selected Content;
- unrelated siblings remain non-terminal;
- historical receipts remain exact;
- affected re-entry remains targeted.

If same-purpose routes/receipts are insufficient to reconstruct the intended baseline, stop and document the exact missing observable before proposing any new selector/scope field.

## Stage 3 — task-handoff workflow
1. use existing prodpro MCP reads;
2. build one end-to-end fixture;
3. generate real Shrimp tasks through current Shrimp MCP;
4. prove Product graph is unchanged by task creation;
5. prove task dependencies are causal, not Product hierarchy;
6. prove task fields contain exact Product revision/purpose/source trace.

No prodpro task persistence.

## Stage 4 — event timestamp
1. add `Event.recorded_at` only after compatibility/migration design;
2. server mints it;
3. RFC3339 UTC;
4. historical legacy Events need an explicit migration policy:
   - do not fabricate exact old timestamps;
   - preserve unknown historical time explicitly rather than inventing it.
5. update SQLite/history tests and UI timeline.

Important: if backward compatibility makes a required non-optional timestamp fabricate data, use an evidence-safe optional legacy representation or explicit migration version. Do not backfill fictional times.

## Stage 5 — optional Git correlation
Do not change core schema.

Implement/document an agent/CI workflow using `refs/notes/prodpro`.
Test:
- add/read/reconcile notes;
- missing note is valid;
- Git absence does not affect prodpro;
- rewritten commits/notes are handled as external integration history, not silent Product mutation.

Only build a prodpro Git helper after demonstrated operational need.

## Stage 6 — host-neutral MCP qualification
Test:
- official MCP inspector/current compatible client;
- Codex CLI standard MCP configuration;
- at least one second generic MCP client if available;
- no Developer dependency;
- server instructions/tool schemas remain correct.

## Stage 7 — UI
Expose:
- same canonical graph;
- current purpose(s);
- chronological Event timeline;
- historical Snapshot inspection;
- current purpose baseline subjects across branches;
- optional Git correlation if discoverable externally;
- explicit trace from terminal scope to generated task references only as external integration information.

No second Product/task truth in UI.

---

# 18. Verification requirements

## semantic admission
- arbitrary conventional Term fails necessity gate;
- authoritative necessary Term passes;
- duplicate semantic Term is rejected/no-change;
- stale evidence invalidates the admission review;
- owner intent alone cannot establish engineering property semantics;
- model cannot self-author PASS/basis.

## graph evolution
- one Product graph across successive purposes;
- purpose A remains historically inspectable after purpose B;
- unrelated branch changes do not invalidate unaffected receipts;
- cross-branch purpose works without reparenting nodes.

## task projection
- no normal completeness re-question after terminality;
- Product facts copied as trace/context, not task-state mutation;
- task graph can split one Product Function into several execution tasks;
- dependencies are real prerequisites;
- completed historical tasks are not rewritten by later Product change.

## history
- every new Event has recorded_at;
- timestamps are server-owned;
- revision ordering and timestamps remain coherent;
- historical Snapshot remains byte/semantic-equivalent to original accepted state;
- old unknown timestamps are never fabricated.

## MCP
- stdio protocol remains clean;
- no log output corrupts stdout;
- schemas retain exact descriptions/types;
- Codex can connect as standard MCP client;
- another MCP client can connect without Developer.

## Product Profile
If implementation changes `planning/PRODUCT_PROFILE_SCHEMA.md` for any reason:
```
python3 harness/product_profile_schema/validate.py --self-test
```
must PASS.

This plan currently proposes **no Product Profile field changes**.

---

# 19. Claim ceilings

This plan does NOT claim:

- universal completeness of any Product graph;
- that every possible external dependency can be discovered automatically;
- that every host/model will always invoke prodpro;
- that Git is required;
- that Function is universally the ideal task anchor;
- that every phase has one independently deployable feature;
- that a purpose must correspond to a subtree;
- that task decomposition can be fully deterministic;
- that natural-language evidence sufficiency can be proved automatically;
- that Product terminality proves runtime implementation correctness.

It claims only:

1. current prodpro primitives already support one evolving graph and purpose-bound per-subject refinement;
2. the same purpose can bind subjects across branches;
3. current append-only history already preserves full revision snapshots;
4. one server-owned Event time field is justified for canonical chronological timeline;
5. existing Review/Source/Proposal machinery can close the semantic-necessity gap without a new justification schema;
6. task generation can remain an external projection into Shrimp/another task MCP;
7. prodpro can remain a standard independent MCP server, including use from Codex CLI.

---

# 20. Final implementation decision summary

### Keep unchanged
- one Product graph;
- SQLite authoritative history;
- Sources/Terms/Nodes/Edges/Rules/Reviews;
- purpose-bound refinement;
- source/member accounting;
- Product Profile registry authority;
- MCP stdio architecture;
- external task-state authority.

### Tighten
- semantic Term admission must require explicit necessity/non-redundancy Review.

### Add
- exactly one currently justified persisted field: `Event.recorded_at`.

### Derive, do not persist
- purpose-bound delivery baseline across branches;
- task projection;
- timeline node filtering;
- task grouping by Product source.

### Optional external integration
- Git Notes for Graph revision ↔ code commit correlation.

### Reject unless future evidence changes
- Phase/Slice/FeatureSet Product objects;
- second Product per independently developed area;
- Developer-specific prodpro architecture;
- task state in prodpro;
- generic field/attribute proliferation;
- duplicate semantic registries;
- new task/baseline MCP tools without measured necessity.

---

# 21. Live Vitreum acceptance — 2026-10-18

This section records observed PROJECT_FACT evidence from the post-Codex implementation before the next implementation pass. These findings are not inferred requirements; they come from the actual current binary, current Developer child-MCP runtime, migrated Vitreum evaluation database and rendered owner UI.

## 21.1 Test boundary

Tested artifacts:
- source/build: current `/root/newOne/prodpro` after the completed Codex pass;
- installed binary: `/root/.local/share/prodpro/bin/prodpro`, atomically replaced with the exact current build hash after `cargo test --locked`, `npm run build` and `cargo build --locked` passed;
- Vitreum evaluation store: `/root/.local/share/prodpro/products/vitreum-evaluation.sqlite`;
- preserved pre-migration copy: `vitreum-evaluation.pre-codex-2026-10-18.sqlite`;
- Developer Project: `newOne`, with `prodpro` explicitly added to that Project's child-MCP server list;
- live owner UI: same Vitreum SQLite store, loopback Rust owner server.

Observed current Vitreum revision after explicit known-template migration:
`3992152bede9a0277d18ce6b5be221ad99f812e13a6ca372f5542b39872ea3c0`.

The existing evaluation Product has 12 canonical nodes, 21 relations and 18 registered concerns, including Vitreum, Shared Product Platform, Admin Core, Growth Coach, Content Studio and their current top-level requirements. It is an older evaluation projection and must not be confused with the owner's later phase-specific Admin + minimum Coach/Content intent.

## 21.2 Developer/MCP integration result

### Observed failure before migration
After adding `prodpro` to `projects.newOne.servers`, `open_repository` failed:

`cannot initialize required MCP server "prodpro": connection closed: initialize response`

Direct binary stderr identified the real reason:

`KERNEL_INCOMPATIBLE: Stored framework definitions differ from this release; run prodpro migrate ...`

### Observed correct recovery
The old evaluation database was preserved, then current `prodpro migrate --data ...` was executed.

After migration:
- direct prodpro MCP process remained alive waiting for initialize;
- Developer `open_repository` succeeded;
- leased MCP tool count increased by exactly 15;
- all 15 `prodpro__*` tools were discoverable;
- `prodpro__discover` returned the real Vitreum graph;
- `prodpro__refinement` returned current Admin Core blockers.

Conclusion:
**Standard child-MCP integration is working after explicit migration.**

No Developer-specific prodpro protocol adapter is required.

### Integration issue to retain
Developer currently has no model-facing `manage_projects` operation to add/remove an MCP server on an already registered Project. The test therefore had to update Developer's own runtime authority directly. This is a Developer host-management limitation, not a prodpro semantic/runtime defect.

Do not solve it inside prodpro.

### Migration behavior
Fail-closed kernel mismatch is correct and must remain.

Do not automatically mutate an old Product database during MCP initialization.

Possible later usability improvement, only if justified by host behavior:
- installation/configuration docs should make explicit that a generic host reporting "connection closed" may hide the actionable prodpro stderr migration diagnostic.

No automatic migration is justified.

## 21.3 Live UI/store architecture verified

The live owner UI and the MCP server were pointed at the same local SQLite database.

Evidence:
- MCP discovery returned workspace revision `3992152bed...`;
- UI `/api/snapshot`, `/api/history`, `/api/project` and `/api/refinement` returned the same workspace;
- rendered UI showed the same 12 facts / 21 relations / 18 concerns.

Therefore current architecture is:

```
MCP client ----stdio----> prodpro MCP process ----+
                                                   |
                                                   +--> local product.sqlite / Store
                                                   |
Browser ----HTTP-------> prodpro owner UI process +
```

The owner UI is **not an MCP client** and does not call the MCP process.
Both frontends use the same Rust Store semantics and same local SQLite authority.

Current writable database is local, not Cloudflare-hosted.

The optional Cloudflare acceptance deployment documented by prodpro is a captured read-only frontend/snapshot. It is not the writable owner backend and does not move Product truth to Cloudflare.

Current live owner UI binds loopback and enforces its owner capability + Host/Origin boundary. A public writable tunnel is therefore **not part of the current qualified architecture**.

Do not weaken Host/Origin/capability security merely to make a tunnel easy. If remote owner access becomes an explicit requirement, treat it as a separate security/deployment design with authoritative evidence.

## 21.4 UI regression defect — REQUIRED FIX

### Observed behavior
Every tested live Vitreum page rendered a global error:

`Cannot read properties of undefined (reading 'map')`

The rest of the page often rendered, but the global "Unable to finish" alert remained on Dashboard, Product structure and Admin Core detail.

### Root cause evidence
Current migrated Vitreum snapshot serializes State keys:
- `product`
- `matters`
- `proposals`
- `reviews`

and omits empty legacy/default `refinements`.

The current UI assumes that at least one such optional/default array is present and calls `.map()` without normalization.

The live MCP snapshot confirmed that `state.refinements` is absent rather than an array for this migrated Product.

### Required smallest change
At the UI/API normalization boundary, canonical optional/default collections that may be omitted for backward-compatible historical/current storage MUST normalize to empty arrays before presentation logic.

Do not:
- add fake refinement receipts;
- modify historical snapshot bytes;
- backfill assurance;
- require a new persisted field;
- weaken migration preservation.

### Required regression test
Use an actual migrated/legacy-compatible database fixture with omitted empty refinement state and verify:
- Dashboard has no global JS error;
- Project structure has no global JS error;
- Node detail has no global JS error;
- Attention projection remains valid;
- historical bytes remain preserved;
- no readiness is backfilled.

This is a correctness/compatibility bug, not visual polish.

## 21.5 Graph comprehension finding — REQUIRED UX IMPROVEMENT, no semantic state change

### Observed behavior
On the 12-node Vitreum Whole Product graph using default Directed layers:
- multiple relation lines cross;
- several edge labels overlap or sit very close to nodes/other labels;
- initial viewport clips parts of outer nodes;
- the graph remains technically navigable but is less immediately legible than the Structure view.

The non-canvas Structure/List alternatives are materially clearer.

### Keep
- type text/badge;
- attention count/outline as a separate visual channel;
- explicit arrow direction;
- relation labels;
- semantic view selector;
- scene limit;
- Fit/Zoom controls;
- non-canvas equivalent path.

### Improve
The default initial graph state for a small graph should present a comprehensible overview without requiring the owner to manually repair the viewport.

Implementation must first try existing Cytoscape/layout capabilities before adding custom graph-layout state.

Acceptance:
- Vitreum's current 12-node / 21-edge graph opens with all primary nodes inside the usable viewport after initial layout/fit;
- label collisions are materially reduced;
- selecting/focusing Admin makes its incident relations visually dominant and unrelated edges less visually competitive;
- no semantic meaning is inferred from position/color;
- Structure/List remain authoritative accessible alternatives.

This does not justify a new layout database, persisted coordinates, or semantic graph type.

## 21.6 Node-detail and evidence UX — OBSERVED GOOD BASELINE, preserve

Admin Core detail successfully exposed in one object-centered page:
- breadcrumb;
- node Type;
- readable owner-facing Summary;
- current readiness labels;
- canonical Attention counts;
- Relationships & flow;
- Conversation/interaction history;
- linked Requirement;
- Evidence & meaning;
- Meaningful history;
- Advanced exact identity on demand.

Opening a Source exposed:
- exact source identity;
- captured reference URL;
- exact commit/locator;
- current check status;
- captured review disclosure;
- Evidence & claim ceiling;
- comment/question and proposal actions.

This is the desired recognition-over-recall direction.
Do not regress it into separate backend-collection pages.

## 21.7 Global Search finding — usable, but owner priority should be reviewed

Searching `Admin` returned 20 canonical matches across:
- Product;
- Sources;
- Concerns;
- Nodes;
- Edges;
- Matters;
- Proposals.

This proves whole-Product search works.

However owner-facing nodes/sources are mixed with lower-level Edge IDs, proposal IDs and negative-test records.

No schema change is justified.

For the next UI pass, evaluate a presentation-only relevance/grouping strategy:
1. owner-facing Product/Node/Source/Requirement matches first;
2. exact technical records under an "advanced / exact records" group;
3. preserve ability to find every canonical record.

Do not hide canonical records or invent a second search index unless measured need proves one necessary.

## 21.8 Whole-Product Findings finding — raw truth is available, default comprehension is weak

The Findings page exposed the exact full set, including 77 failing/blocked results, PASS and NOT_APPLICABLE checks.

This is good auditability but poor default owner comprehension for this Vitreum state: many repeated currentness/applicability findings appear as a long undifferentiated disclosure wall.

The Project Attention Center is substantially more comprehensible because it groups by owner action / engineering / received / blocked / awareness and node.

Required UI improvement:
- preserve exact Findings as inspectable audit data;
- add presentation-only grouping/deduplication by reason/rule + affected scope;
- surface count + affected branches/nodes + next valid action before individual instances;
- keep expansion to every exact canonical finding;
- do not merge distinct semantic findings merely because their prose matches;
- do not create persisted notification/finding state.

Primary navigation should continue to privilege Project overview/Attention for owner operation; raw Findings should behave as deeper diagnostic/audit evidence.

## 21.9 Vitreum scenario coverage for the next pass

The current evaluation database is useful for top-level UI/MCP compatibility, but it does not encode the owner's latest delivery-purpose scenario:

> deep Admin scope + only the minimum Coach/Content responsibilities required to make that Admin objective functional, while unrelated Coach/Content work remains open.

The next implementation/qualification pass MUST add a **synthetic/evaluation-only** acceptance fixture for that scenario without promoting it to canonical Product truth.

The fixture must prove:
- one canonical Vitreum graph;
- one purpose shared by subjects from Admin + selected Coach + selected Content branches;
- unrelated sibling responsibilities remain open;
- no Phase/Slice/second Product is created;
- task projection reads this purpose-bound represented scope;
- UI makes the cross-branch purpose understandable;
- graph hierarchy remains natural rather than reparenting Coach/Content under Admin.

The fixture is evidence for system behavior only; owner Product meaning still requires its proper source/acceptance path.

## 21.10 Next-pass ordering updated by this live test

Before implementing the broader evolution/task plan:

1. fix the migrated-state UI normalization crash and add regression coverage;
2. rerun live Vitreum UI/MCP acceptance;
3. improve small-graph default viewport/legibility using existing graph capabilities;
4. group raw Findings for owner comprehension without changing canonical results;
5. add the cross-branch Vitreum purpose fixture;
6. then proceed with semantic-admission hardening, task projection, Event timestamp and optional Git correlation from the main plan.

Reason:
The owner must be able to trust and understand the existing Product surface before new planning capabilities are layered onto it.
