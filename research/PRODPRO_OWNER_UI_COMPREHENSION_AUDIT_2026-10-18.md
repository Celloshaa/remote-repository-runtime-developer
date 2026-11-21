# prodpro Owner UI Comprehension Audit — Vitreum live state

Status: **RESEARCH / DEFECT RECORD — NO IMPLEMENTATION AUTHORITY**

Date: 2026-10-18

Scope:
- current post-Codex prodpro owner UI;
- current migrated Vitreum evaluation store;
- current `IMPLEMENTATION_HANDOFF.md`;
- current UI source under `/root/newOne/prodpro/ui/src`;
- the five owner screenshots supplied in the current conversation.

This document does not alter Product truth, Product Profile schema, prodpro ontology, or runtime behavior.

## 0. Owner-reported problem

The owner cannot reliably answer, from the current UI:

1. What am I looking at?
2. Why is this being shown to me?
3. Is this about Vitreum specifically, a generic method, or an external standard?
4. Does this require action from me?
5. If yes, what exact action?
6. If I comment/review/edit something, what exactly changes and where?
7. Which items are engineering/model work that should proceed automatically rather than be presented as owner work?

The current UI often exposes technically correct canonical data while failing these owner-level questions.

## 1. Screenshot references

Conversation image references supplied by the owner:

1. Attention detail: "Source is UNQUALIFIED..."
   - file id: `file_0000000034b481f5bc5e503996e1bd9d`
2. "Product at a glance" branch cards with `Received · review next` / `Blocked or reopened`
   - file id: `file_000000007ec481f58ab599c1cd446e9b`
3. Long repeated list of `Applicability requires qualified engineering evidence...`
   - file id: `file_0000000059e481f58e0b920e743946bc`
4. `Concern coverage` + `Intent & outcomes` Inspector
   - file id: `file_00000000c0e481f582ede88a4a0a4884`
5. `Captured sources` + source Inspector
   - file id: `file_00000000f7c881f5a3f6a797bd378337`

## 2. Who asked Codex to build this UI?

The active handoff explicitly instructed Codex to redesign the owner UI.

Relevant binding requirements in `/root/newOne/IMPLEMENTATION_HANDOFF.md` include:

- owner should always know where they are, what they are looking at, what it means, what requires attention and what action is safe next;
- use recognition over recall;
- default entry is a dashboard, not raw Product workbench;
- central Attention Center;
- Product-at-a-glance branch summaries;
- graph/node attention signals;
- node detail;
- evidence/advanced pages as secondary surfaces;
- every attention item should answer:
  - what happened;
  - where;
  - who/what is it waiting on;
  - why it matters;
  - what owner can do now;
  - what that action changes;
- several items on one node should be grouped instead of flooding the owner;
- comments/matters must feel safe and explain consequence before and after submission.

Therefore:
- the overall dashboard/Attention/Inspector direction came from the handoff created from prior owner discussions;
- Codex did not invent the existence of these surfaces independently;
- however specific presentation mappings and labels described below are implementation choices made in the Codex pass and were not required by the owner.

## 3. Qualification conflict

`FINAL_IMPLEMENTATION_BASELINE.md` states:

> all 32 active-handoff browser scenarios PASS

including scenarios requiring:
- immediate orientation;
- owner/action vs engineering/review distinction;
- understandable readiness;
- point-of-use definitions/help;
- clear before/after Matter consequences.

The live owner test in this conversation contradicts the practical-comprehension interpretation of those PASS claims.

Conclusion:
the prior browser acceptance was too structural/syntactic for this dimension. It verified that controls/state existed and were reachable, but did not adequately verify that a real owner could infer the meaning and next action.

This must be treated as a verification-quality gap, not merely a preference change.

---

# 4. Current canonical state relevant to the screenshots

Current Vitreum store observed through the live prodpro MCP:

- nodes: 12
- edges: 21
- concerns: 18
- sources: 79
- terms: 51
- rules: 36
- matters: 2
- proposals: 6
- reviews: 36

Current workspace revision:
`3992152bede9a0277d18ce6b5be221ad99f812e13a6ca372f5542b39872ea3c0`

The current store therefore contains much more framework/evidence state than Product branches alone.

This is a major reason presentation must explicitly separate:
- owner Product meaning;
- method/coverage infrastructure;
- engineering qualification;
- external references;
- runtime analysis/findings.

---

# 5. Core semantic-presentation root causes

## 5.1 Root cause A — raw analysis finding is promoted into owner Attention

Current `attention.ts` creates Attention items directly from every FAIL/BLOCKED check except open-matter.

For a source check:

```
rule_id == urn:prodpro:core:source
message contains "UNQUALIFIED"
```

the implementation explicitly assigns:

`category = received`

which renders as:

`Received · review next`

This is not semantically justified by the check itself.

"Source is unqualified" means engineering/currentness qualification is missing.
It does **not** necessarily mean:
- new evidence arrived;
- owner review is required;
- owner has a meaningful action.

Severity: **P0 owner-routing defect**

Required behavior:
- route engineering qualification to engineering/model work;
- if owner action is not needed, explicitly say `No action needed from you`;
- if it blocks the active purpose, show only a compact owner-level status such as:
  - `Engineering qualification pending`;
  - `Blocks current readiness`;
  - `Research in progress / research required`;
- exact check remains available under advanced evidence.

## 5.2 Root cause B — broad association inflates node counts

Current `attention.ts::associated()` associates a finding with Nodes if refs touch:
- the node id;
- a node concern;
- a node source;
- a node kind/type;
- edge/rule-expanded refs.

Therefore one framework/source/applicability finding can appear on multiple Product branches.

Result:
- `Admin Core · Blocked or reopened 12`
- `Growth Coach · Blocked or reopened 9`
- `Content Studio · Blocked or reopened 9`

do not mean 12/9/9 independent branch tasks.

The counts can be duplicated projections of shared underlying findings.

Severity: **P0 misleading attention-count semantics**

Required behavior:
- counts must represent owner-comprehensible unique work units or grouped root causes;
- shared framework/source issues should appear once at the correct scope with affected branches listed;
- branch badge should distinguish:
  - direct branch issue;
  - inherited/shared blocker;
  - owner action;
  - engineering work;
- same underlying item must not look like many independent tasks.

## 5.3 Root cause C — method/engineering records are rendered at owner level without role context

Current advanced records use the same Inspector interaction grammar:
- Comment / question this element
- Propose edit
- Propose evidence review
- Propose removal

regardless of whether the selected record is:
- Product fact;
- generic concern;
- external engineering Source;
- method/kernel Source;
- Rule;
- View.

This makes very different authorities look equivalent.

Severity: **P0 authority-comprehension defect**

Required behavior:
every inspector header must establish:
1. record class;
2. authority layer;
3. project/global scope;
4. what owner actions are meaningful here;
5. what actions are expert/engineering-only.

---

# 6. Screenshot 1 audit — "Source is UNQUALIFIED..."

## What the owner sees

Title:
`Source is UNQUALIFIED; exact engineering inspection/currentness is required, not a trusted label`

Body:
- unresolved/stale obligation;
- inspection changes nothing;
- BLOCKED;
- claim ceiling;
- links to Vitreum Whole Product Architecture, EPRP, PROV.

## What it actually is

This is a **runtime analysis finding**.

It is not:
- a Product feature;
- an owner question;
- a proposal awaiting owner acceptance;
- new Product evidence by itself.

It means at least one Source participating in a current claim is not currently qualified under the recorded engineering procedure.

## Why it is being shown

Because `attention.ts` converts this blocked source check into an Attention item and hard-codes unqualified-source findings into `Received · review next`.

That mapping is the wrong owner semantics.

## What should the owner do now?

In the general case: **nothing**.

This is ENGINEERING work unless the qualification process reaches an owner-bound Product-meaning question.

Per the research-workflow conclusion from the preceding conversation:
- prodpro should identify the exact unresolved engineering obligation;
- affected scope should remain blocked;
- model/engineering should immediately research/requalify;
- owner should only see a concise status unless/ until owner input is genuinely required.

## Current UI defect

The current button/action:
`Inspect reason and evidence`

does not resolve the issue and is not a useful owner next action.

The page itself says:
`Inspection changes nothing`.

Thus the UI presents a blocking item to the owner and then offers a non-resolving action.

This violates the handoff requirement:
`What can I do now?`

### Required presentation

Example:

```
Engineering qualification required
A source used by the current Product model is not qualified for the current revision.

Owner action: None
Waiting on: Engineering/model research
Affects: Admin Core, Growth Coach, Content Studio
Impact: Current readiness cannot be strengthened until qualification is complete.

[Why this is blocked]
[View affected Product areas]
[Advanced evidence]
```

When engineering has actually delivered new evidence:

```
Research result ready for review/disposition
```

may then be appropriate.

---

# 7. Screenshot 2 audit — Product at a glance

## What works

- major branch names are visible;
- statements are present;
- type labels are visible;
- attention badges are clickable.

## What fails

### 7.1 The branch statements are too implementation-heavy for "at a glance"

Example Admin text includes:
- deterministic domain truth;
- provider execution;
- Zernio selected control-plane.

This is useful detail, but not a one-glance Product orientation statement.

The first line should answer:
- what this branch does for the Product;
- what its current purpose/readiness is.

Technical architecture belongs after expansion.

### 7.2 Badge semantics are unclear

`Received · review next 2`
and
`Blocked or reopened 12`

look like actionable owner queues.

But current code can produce these from:
- unqualified Sources;
- applicability checks;
- shared concerns;
- stale/currentness checks.

The owner cannot infer:
- whether they need to act;
- whether engineering is already responsible;
- whether count is unique work;
- whether it is direct or inherited.

### 7.3 "Blocked or reopened" conflates materially different states

These are not equivalent:
- current scope has never been qualified;
- a previously accepted closure became stale;
- a dependency is unresolved;
- a Source is unqualified;
- applicability lacks evidence.

Yet they share one badge.

### Required branch card behavior

A branch card should show at most:

```
Admin Core
Business capability

Current purpose: Admin v1
State: Engineering blockers
Owner action: None

2 engineering obligations
1 shared dependency
0 owner decisions
```

Then expansion may show exact causes.

If owner action exists:

```
Owner action required · 1
```

must visually dominate engineering background status.

---

# 8. Screenshot 3 audit — repeated applicability findings

Repeated visible text:

`Applicability requires qualified engineering evidence as well as Product context; owner intent alone cannot establish it`

## What it actually means

The system has Concern applicability records whose engineering basis is not yet qualified/current enough.

This is an engineering evidence/qualification issue.

It is not an owner question unless a later admitted work item asks for Product meaning only the owner can supply.

## Why the list is confusing

The UI shows each underlying check almost verbatim.

The same root cause may affect:
- Shared Product Platform;
- Admin Core;
- Growth Coach;
- Content Studio;
- multiple Concerns.

This creates a "finding wall".

## Correct owner-level representation

Group by root obligation, for example:

```
Engineering evidence required for concern applicability · 4 areas affected
No owner action required

Affected:
- Shared Product Platform
- Admin Core
- Growth Coach
- Content Studio

Blocks:
- stronger readiness claims for those areas
```

Exact checks remain in advanced diagnostic detail.

## Relation to research workflow

This screenshot is direct evidence for the previously identified orchestration gap.

These should not remain merely displayed as blockers.
For active graph work:
- admitted ENGINEERING ambiguity/obligation should trigger immediate research;
- after evidence/disposition, revalidate;
- only unresolved owner-bound matters should surface as owner action.

---

# 9. Screenshot 4 audit — Concern coverage / Intent & outcomes

## What is "Concern coverage"?

It is **not the Product architecture**.

It is a method/discovery coverage frame.

A Concern represents an area the method says must be considered, such as:
- Intent & outcomes;
- People & context;
- Requirements & constraints;
- Behavior & Product logic;
- User journeys;
- Business processes;
- etc.

Its purpose is to prevent important responsibility classes from being silently omitted.

## What is "Intent & outcomes"?

Current record:

- id: `urn:prodpro:concern:intent`
- label: `Intent & outcomes`
- generic statement:
  problem, intended outcomes, scope, evidence of success;
- applicability: `APPLICABLE`
- engineering/source basis includes NASA references.

This record combines:
1. a generic concern definition;
2. this Product store's current applicability/basis.

That dual role is not explained in the UI.

## Is it global or project-specific?

The **definition/source semantics are generic/reference-backed**.

The record shown is inside the current Vitreum Product store, and its `applicability` / `basis` are about this Product state.

Therefore:
- you are not commenting on NASA globally;
- you are not editing every prodpro project;
- you are interacting with the current canonical concern record in the current Vitreum workspace.

But the UI does not make this distinction visible.

## If owner clicks "Comment / question this element", what happens?

Current code path:

`Inspector.svelte → intervention('matters') → Reconcile/TargetMatters`

The target is:
`urn:prodpro:concern:intent`
at the current workspace revision.

If kind = COMMENT:
- a durable nonblocking Matter is created on that concern record;
- readiness and accepted Product truth do not change;
- comment is local to this Product workspace/history.

If kind = QUESTION / ISSUE / CORRECTION:
- it can only be admitted as blocking work if a current admitted source-backed resolution obligation exists and the server validates route/target;
- otherwise it should fail admission or be saved only as nonblocking Comment.

## Why this is still poor UX

The button text:
`Comment / question this element`

does not tell the owner:
- this is a concern definition/applicability record;
- whether they are commenting on generic meaning or Vitreum applicability;
- whether the comment is nonblocking;
- whether changing it is method governance vs Product meaning.

### Required presentation

The page should visually separate:

```
Concern definition
Intent & outcomes
What this concern means in the method
Source: NASA ...

Applied to Vitreum
Applicability: APPLICABLE
Why: ...
Current evidence: ...
Current unresolved work: ...

Owner action:
None / answer specific owner question / review proposed Product meaning
```

Generic actions such as `Propose removal` should be advanced/expert-only, not prominent owner actions.

---

# 10. Screenshot 5 audit — Captured sources

## What is a Source?

A Source is evidence/provenance used by canonical facts, Terms, Concerns, Rules, Reviews or qualification.

Current store has 79 Sources.

Examples shown:

- `EPRP · frozen project method` — PROJECT_FACT
- `MG · current recorded kernel` — PROJECT_FACT
- NASA41 / NASA42 / etc. — EXTERNAL_FACT
- W3C references
- Vitreum project architecture and operating-concept sources elsewhere in the store

## Critical missing distinction

The page flattens several very different source roles:

### Product/owner/project evidence
Examples:
- Vitreum architecture;
- owner intent artifacts;
- project operating concept.

### Method/kernel sources
Examples:
- EPRP;
- METHOD_GENERALIZATION/current recorded kernel.

### External engineering standards/methods
Examples:
- NASA;
- W3C;
- BPMN/other standards where represented.

For an owner, these have very different meaning.

The current list does not explain why a source is present or what Product claims it supports.

## What should owner do on this page?

Usually: **nothing**.

This is an advanced evidence registry.

Owner should reach a Source mainly from a Product claim and see:

```
Why this source matters here
What claims it supports
Whether it is current/qualified
What part of the source is used
Whether any action is required from owner
```

The raw source registry can remain for audit/expert work.

## Current Inspector actions are too broad

For a NASA or method Source, prominent actions include:
- Comment / question this element
- Propose edit
- Propose evidence review
- Propose removal

These are technically available but cognitively unsafe as owner defaults.

At minimum the UI must state:
- scope of action;
- authority of source;
- effect of action;
- whether owner is expected to perform it.

---

# 11. "Product workbench" problem

Advanced pages use a generic top-level heading:
`Product workbench`.

This does not help orientation.

When the owner is on:
- Concern coverage;
- Sources;
- Definitions & rules;
- Findings;

the title should explain that this is **advanced evidence/method/diagnostic context**, not the primary Product dashboard.

Otherwise all pages look like equal first-class Product-editing surfaces.

Required IA:

```
Project overview      ← default owner control surface
Product structure     ← primary comprehension
Object detail         ← primary focused comprehension
Attention             ← owner/model routing

Advanced
  ├── Method coverage
  ├── Evidence sources
  ├── Definitions/rules
  ├── Raw findings
  └── History
```

Advanced pages should have a persistent explanatory banner:
`You normally do not need to act here unless an Attention item explicitly sends you here.`

---

# 12. Comment/action safety audit

The handoff explicitly required comments to feel safe.

Current TargetMatters logic is materially safer than the generic Inspector label suggests:

- COMMENT is nonblocking;
- QUESTION/ISSUE/CORRECTION require admitted source-backed work;
- replies are feedback only;
- reconciliation is separate;
- Product mutation requires proposal/acceptance.

This safety exists in the implementation.

The UX failure is that the user does not see this before entering the generic action.

Required action labels must be context-specific:

Instead of:
`Comment / question this element`

Use examples:

On Product node:
`Comment on Admin Core`

On Concern:
`Comment on Vitreum's treatment of this concern`

On Source:
`Add a note about this evidence source`

For owner-bound Matter:
`Answer owner question`

For engineering-only source qualification:
no owner action button by default.

---

# 13. Dashboard audit against its own handoff

## Required by handoff
Dashboard/project page must answer:
- what Product is;
- major branches;
- overall readiness;
- what needs owner attention;
- what changed;
- what to do next.

## Current state

### Good
- branch cards exist;
- Attention Center exists;
- recent activity exists;
- drill-down exists.

### Fails in owner comprehension

#### A. No dominant "Your next action" state
The owner sees many counts but cannot identify whether action is needed.

#### B. Engineering work looks like owner work
Source/applicability qualification is exposed as generic attention.

#### C. Repeated shared findings inflate branch badges
Counts do not correspond to intuitive work units.

#### D. Overall readiness language is method-heavy
`Readiness is purpose-bound and source-accounted` is correct but not an owner summary.

#### E. Current purpose is not prominent
Owner cannot easily see:
`What are we currently trying to make complete?`

#### F. No automatic engineering/research progress concept
Engineering blockers are displayed but not shown as:
- queued;
- being researched;
- waiting on evidence;
- resolved.

This aligns with the previously identified graph-research orchestration gap.

---

# 14. Required owner-facing routing model

Every default-surface item must first be routed into exactly one of these interaction meanings:

## A. YOU NEED TO ACT
Examples:
- owner Product-meaning question;
- explicit proposal decision;
- owner acceptance required.

UI must show:
- exact question/decision;
- why only owner can answer;
- options if evidence-backed;
- effect of response.

## B. ENGINEERING/MODEL IS WORKING
Examples:
- source qualification;
- applicability research;
- external evidence gap;
- engineering ambiguity.

UI must show:
- `No action needed from you`;
- what is being researched;
- affected scope;
- impact/blocking state;
- optional advanced evidence.

When active graph work encounters such an obligation, model/engineering should immediately enter research workflow rather than leave it as passive UI debt.

## C. REVIEW RESULT
Only when actual reply/research/evidence has arrived and a review/disposition is really needed.

UI must show:
- what arrived;
- from whom/what source;
- what is still unaccepted;
- what review action is valid.

## D. BLOCKED BY OWNER/UPSTREAM
Explain the exact dependency and whether owner can unblock it.

## E. INFORMATIONAL
No action; no alarming badge.

Raw `FAIL/BLOCKED` checks should not be directly mapped to these categories without routing semantics.

---

# 15. Required changes to attention derivation

No Product schema change is justified by this audit.

Presentation logic should be corrected first.

## 15.1 Do not classify `UNQUALIFIED source` as Received automatically

Current logic must be replaced with semantic routing.

A Source qualification finding is engineering unless:
- actual new evidence/reply exists;
- review/disposition is genuinely pending.

## 15.2 Group by resolution obligation/root cause

Do not create one owner-visible item per raw check when several checks have one engineering cause.

Group while preserving drill-down to exact checks.

## 15.3 Separate direct vs inherited/shared impact

Branch badge should disclose whether issue is:
- direct;
- inherited from shared platform;
- shared across branches.

## 15.4 Owner count must count owner work

A number beside a branch should not imply 12 owner tasks when there are zero owner actions.

Preferred badge examples:

- `Owner action 1`
- `Engineering blockers 2`
- `Shared blocker 1`
- `Review result 1`

## 15.5 Default owner surface must never make "Inspect" the only next action for a blocker

If inspection cannot resolve the blocker:
- show who is responsible;
- launch/route the responsible workflow;
- inspection becomes secondary detail.

---

# 16. Required changes to Concern coverage

Concern coverage should be relabeled as an advanced method/coverage view.

Each concern entry must separate:
- generic concern definition;
- supporting method/standard;
- applicability to current Product;
- Product-specific basis;
- current obligations;
- current owner action, if any.

The current generic `Propose additional concern` control should be expert/advanced.

Owner should not be expected to manage the concern registry directly in normal use.

---

# 17. Required changes to Sources

Source page must group by authority/use:

- Product/owner/project evidence;
- engineering standards/methods;
- prodpro method/kernel sources.

Each Source detail must answer:
- why this Source exists in this Product;
- exact claims/records depending on it;
- qualification/currentness;
- whether owner action is expected.

Method/kernel Sources should not look like Product documents.

---

# 18. Required changes to Inspector

Inspector needs an authority/context header.

Example:

```
SOURCE · Engineering standard
NASA41 · NASA/SP-2016-6105

Used in Vitreum for:
- Intent & outcomes concern definition
- ...

Owner action: None
Engineering state: Qualified / Unqualified / Stale
```

or:

```
CONCERN · Method coverage applied to Vitreum
Intent & outcomes

Definition source: NASA...
Applicability to Vitreum: APPLICABLE
Basis: ...
Owner action: None
```

Generic edit/remove buttons should be collapsed under:
`Advanced governance actions`

unless the current interaction truly requires them.

---

# 19. Required dashboard redesign principle

The dashboard should not be a projection of every canonical warning.

It should be a projection of **operational responsibility**.

Primary top section:

```
Vitreum
Current purpose: <purpose>

Your action
  0 items

Engineering / model
  2 research obligations blocking current scope
  [View progress]

Results ready for you
  0

Current Product structure
  Admin ...
  Coach ...
  Content ...

Recent meaningful change
  ...
```

If `Your action = 0`, the owner should be able to understand within seconds that they do not need to inspect 20 red/orange badges.

---

# 20. Why prior acceptance missed this

The prior browser suite validated:
- controls exist;
- items are reachable;
- categories are technically separated;
- keyboard/accessibility mechanics;
- exact records can be inspected.

It did not adequately validate:
- whether category semantics match actual responsibility;
- whether a real owner can distinguish framework vs project facts;
- whether counts correspond to intuitive work units;
- whether the proposed "next action" can actually resolve the issue;
- whether repeated raw findings create cognitive overload.

Required new acceptance style:

For each owner-visible item, an evaluator must be able to answer from the rendered UI alone:

1. What is this?
2. Why am I seeing it?
3. Is it about this Product or general method infrastructure?
4. Is action required from me?
5. If yes, what exact action?
6. If no, who/what owns the next action?
7. What does the status block?
8. What changes after the action?
9. How do I return to Product context?

If any answer requires reading source code or knowing prodpro internals, the owner-facing UI fails.

---

# 21. Severity summary

## P0 — must fix before adding more owner UI features

1. `UNQUALIFIED source → Received review next` semantic misclassification.
2. Engineering findings presented as owner attention with no owner-resolving action.
3. Duplicated/shared findings inflate branch counts.
4. Concern definition vs project applicability is not explained.
5. Generic Inspector actions obscure authority/scope.
6. Owner cannot tell "what do I need to do now?" from dashboard.

## P1

7. Raw findings wall requires grouping.
8. Sources require authority/use grouping.
9. Advanced pages need explicit "normally no action required here" context.
10. Branch summaries should foreground Product meaning/purpose, not implementation prose.
11. Current purpose should be prominent.
12. Engineering research workflow/status should be reflected rather than leaving blockers passive.

## P2

13. Search/record labels can be made more owner-oriented.
14. raw IDs/revisions can be further demoted.
15. advanced governance controls can be progressively disclosed.

---

# 22. No implementation decisions finalized by this audit

This audit does **not** decide:
- exact new UI component architecture;
- exact visual design;
- exact task/research integration;
- whether any schema change is needed;
- whether Concern data shape itself must change.

It establishes the current observable defects and the minimum comprehension contract that the next design must satisfy.

Any implementation proposal should first attempt to solve these defects through:
- presentation routing;
- grouping;
- contextual explanation;
- existing canonical fields;
- previously defined research-workflow behavior;

before adding new persisted fields or semantic state.

---

# 23. Relation to prior conversation record

This audit complements:

`research/TEMP_OWNER_BRANCHING_TYPED_GRAPH_REVIEW_2026-10-18.md`

That record contains:
- graph/typed visualization discussion;
- DDD/TypeScript discussion;
- ambiguity/research workflow discussion.

This audit focuses specifically on the current owner UI's failure to translate canonical state into comprehensible owner actions.
