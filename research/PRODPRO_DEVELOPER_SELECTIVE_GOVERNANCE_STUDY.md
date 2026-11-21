# Selective prodpro Governance Boundary in Developer

Status: **SUPERSEDED FOR ACTIVATION/RUN-MODE DESIGN** by `research/PRODPRO_PLANNING_MODE_MCP_OPENAI_STUDY.md`. Retained only as historical research on hard protected-state enforcement.

Former status: **RESEARCH RESULT — implementation proposal, not runtime authority**

Shrimp task: `8c9ba79e-9308-41a2-bd20-ebd45ba04975`

Date: 2026-10-18

## 1. Research question

How can Developer require prodpro when Product meaning or persistent Product implementation is actually at stake, while keeping prodpro completely out of ordinary observation, diagnostics, code reading, Codex/session monitoring, and other activity that does not alter protected Product state?

The target is explicitly **not** an always-on global Product gate.

The required property is stronger than prompt discipline:

> A model mistake must not be sufficient to bypass Product governance for protected Product mutation.

At the same time:

> Pure observation and operational inspection must remain usable without contacting prodpro.

## 2. Current Developer facts

The current Developer repository establishes these facts:

1. `runtime.json` is the sole Project/server/Skill membership authority.
2. Child MCP servers are first-class per-project capabilities.
3. `open_repository` builds one immutable lease and starts configured child MCP servers.
4. Child tools are namespaced into the lease catalog.
5. Final invocation flows through:
   - `runner/src/native.rs::invoke`
   - `runner/src/native.rs::invoke_leased`
   - `runner/src/native.rs::execute`
   - `runner/src/core.rs::execute`
   - `runner/src/runtime.rs::Runtime::execute_native`
6. `Runtime::execute_native` may dispatch either Developer-native tools or a child MCP tool.
7. `shell` is currently a general-purpose full-access command boundary. Developer cannot reliably infer its filesystem/process/network effect from command text.
8. Developer intentionally projects leased tool annotations as owner hints rather than authorization semantics; current `ARCHITECTURE.md` explicitly says those annotations are not authorization.
9. The current architecture deliberately removed prior Product/Work runtime/state from Developer. Reintroducing a second Product truth or generic Work state machine would contradict the current single-authority architecture.
10. Shrimp remains task-state authority only.

These facts mean that simply adding prodpro as a child MCP server is structurally easy, but it does not itself establish mandatory Product routing.

## 3. External engineering evidence and applicability

### E1 — NIST SP 800-162: PDP/PEP separation

Source:
- NIST SP 800-162, *Guide to Attribute Based Access Control (ABAC) Definition and Considerations*
- https://csrc.nist.gov/pubs/sp/800/162/upd2/final

Relevant engineering principle:
- authorization decisions can be computed separately from the enforcement point;
- the enforcement point enforces the decision on the protected operation/object;
- decisions can depend on subject, object, operation, and environment attributes.

Applicability:
- **PARTIAL / architectural pattern only**.
- prodpro is not an access-control product and this project is not claiming ABAC compliance.
- The applicable lesson is separation of Product decision authority from Developer enforcement.

Claim ceiling:
- supports a PEP/PDP-shaped responsibility separation;
- does not define Product governance semantics.

### E2 — NIST SP 800-207: policy decision versus enforcement

Source:
- NIST SP 800-207, *Zero Trust Architecture*
- https://csrc.nist.gov/pubs/sp/800/207/final

Relevant engineering principle:
- policy engine/administrator and policy enforcement point are separate logical responsibilities;
- the enforcement point guards a protected resource while policy decisions come from another authority.

Applicability:
- **PARTIAL / architecture analogy**.
- It supports putting enforcement at Developer's protected execution boundary while leaving Product decisions in prodpro.

Claim ceiling:
- no claim that Product governance is a zero-trust security problem.

### E3 — NIST SP 800-53 Rev. 5 AC-25 / reference monitor

Source:
- NIST SP 800-53 Rev. 5, AC-25 Reference Monitor
- https://csrc.nist.gov/pubs/sp/800/53/r5/upd1/final
- NIST glossary: https://csrc.nist.gov/glossary/term/reference_monitor

Relevant engineering principle:
A reference monitor must be:
- always invoked / complete mediation;
- tamperproof;
- small enough to analyze and test.

Applicability:
- **STRONG for the enforcement-mechanism quality**, not for Product policy content.
- If Developer claims hard governance, every protected canonical mutation path must cross the same small gate.

Claim ceiling:
- supports complete mediation and trusted-boundary placement;
- does not determine which Product changes require approval.

### E4 — Saltzer & Schroeder complete mediation

Source:
- Saltzer and Schroeder, *The Protection of Information in Computer Systems*, Proceedings of the IEEE, 1975.
- https://web.mit.edu/Saltzer/www/publications/protection/

Relevant principle:
- every access to a protected object must be checked;
- cached prior authority can become stale when authority changes.

Applicability:
- **STRONG as a design principle for hard guarantees**.
- A gate that can be bypassed through `shell`, another child MCP, or a second write path is not complete mediation.

Claim ceiling:
- protection-system design principle only.

### E5 — MCP tool annotations are hints, not enforcement

Source:
- Model Context Protocol maintainers, *Tool Annotations as Risk Vocabulary: What Hints Can and Can't Do*, 2026-03-16.
- https://blog.modelcontextprotocol.io/posts/2026-03-16-tool-annotations/

Relevant facts:
- readOnly/destructive/idempotent/openWorld annotations are hints;
- untrusted servers can misdescribe behavior;
- annotations are not enforcement;
- hard guarantees belong in authorization/runtime/sandbox boundaries.

Applicability:
- **DIRECT to MCP integration design**.
- Developer must not use child annotations as the sole protection decision.

Claim ceiling:
- supports rejecting annotation-only gating.

## 4. Central impossibility result

### 4.1 What Developer can observe reliably

At invocation time Developer can reliably know:
- current repository/Project;
- leased tool identity;
- child server identity;
- exact declared arguments;
- lease identity;
- configured project capability membership;
- opaque receipt/capability supplied by a trusted producer;
- runtime result.

### 4.2 What Developer cannot infer reliably

Developer cannot reliably infer from those facts alone:
- whether arbitrary natural-language work is a “new Product idea”;
- whether a shell command is semantically “maintenance” versus Product implementation;
- whether a generic external tool mutation changes Product meaning;
- whether a code edit is a bug fix with no Product semantic change versus an undocumented Product change.

This is especially clear for `shell`: command text is a general programming language with indirection, scripts, subprocesses and external effects.

Therefore:

> A selective hard Product gate cannot be based on semantic interpretation of arbitrary tool text or command strings.

Any proposal claiming otherwise exceeds the available evidence.

## 5. Consequence for architecture

There are only four broad ways to obtain a hard guarantee:

1. Gate **every** potentially mutating operation.
2. Obtain an **unforgeable upstream intent/authority attestation** before the mutation.
3. Run non-authorized work in an **isolated non-canonical environment** and gate only promotion into protected canonical state.
4. Introduce a separate trusted authority that decides exemptions.

Option 4 is rejected because it creates a second governance authority.

Option 1 is reliable but too broad for the owner's requirement if it blocks routine observation or experimentation.

The viable target is therefore a combination of 2 and 3, while keeping pure observation outside prodpro.

## 6. Protected-object model

The reliable classification should be about **protected state**, not “interesting-looking commands”.

For a prodpro-governed Project, protected state is proposed as:

- canonical repository source/configuration that constitutes the implementation of the Product;
- release/deployment state explicitly declared part of that Product's implementation lifecycle;
- accepted Product truth inside prodpro itself.

Not protected by Product governance:

- process/session observation;
- reading logs;
- Git status/diff;
- GitNexus/LSP inspection;
- source reads;
- task/status reads;
- build/test outputs in ephemeral/scratch locations;
- temporary analysis artifacts that cannot be promoted to canonical Product state;
- Developer's own runtime/Runner administration when operating on a different non-governed Developer Project.

This is a project-specific protection boundary, not a universal claim that all filesystem writes are Product changes.

## 7. Recommended architecture

### 7.1 prodpro stays a child MCP Product authority

Developer should configure prodpro as a first-class child MCP for Projects that are explicitly Product-governed.

`runtime.json` remains membership authority.

No Product graph is copied into Developer.

No generic policy engine is introduced.

### 7.2 Default lease behavior is observation/exploration-safe

A prodpro-governed repository should be usable without prodpro authorization for activity that cannot commit protected Product state.

The hard requirement is:

> Ungoverned execution must not have a path to persistent protected Product mutation.

Because current `shell` is general-purpose and full access, the current architecture does not satisfy this property.

A future implementation therefore needs one of these mechanisms:

**Preferred:** run ordinary/unauthorized shell and managed execution in an OS-enforced environment where the canonical protected repository is read-only, while allowing writable ephemeral build/test/scratch areas.

Equivalent mechanisms are acceptable if they provide the same complete-mediation property.

Do not parse shell text to guess whether it writes.

### 7.3 prodpro issues an opaque current authorization receipt for protected change

When Product implementation work is authorized, prodpro issues a narrow opaque receipt bound at minimum to:

- Product/project identity;
- Product revision/currentness basis;
- authorized implementation scope;
- receipt identity;
- current/stale status.

The exact persisted/wire shape is **UNRESOLVED until post-implementation prodpro inspection**.

Developer does not interpret Product semantics.

Developer only asks prodpro whether the receipt is current for the requested protected transition.

### 7.4 Developer is the enforcement point

The smallest current Developer seam is:

`runner/src/native.rs::invoke_leased`

before execution enters:
- `manage_execution run`;
- Developer native mutation;
- child MCP mutation.

However, the enforcement must be based on actual protected-effect capability, not merely the tool name.

For canonical filesystem protection, the stronger enforcement boundary is the execution sandbox/mount/promotion boundary beneath `shell` and managed execution.

Thus the recommended split is:

- `invoke_leased`: admission/check orchestration;
- OS/runtime protected-state boundary: complete mediation of canonical writes;
- prodpro: Product decision/currentness authority.

### 7.5 Promotion instead of semantic command classification

The most reliable operational model is:

1. inspect/research/test freely in a non-canonical writable scratch or overlay;
2. produce candidate implementation changes;
3. before those changes are promoted into canonical protected state, validate a current prodpro receipt;
4. promote/apply only after successful validation.

This permits extensive engineering work without repeatedly calling prodpro while still making bypass of the protected state difficult.

This is the strongest selective architecture found.

## 8. Why checking Codex must not require prodpro

Checking Codex is an observation of a process/session.

It:
- does not create Product meaning;
- does not accept a Product fact;
- does not alter canonical Product source/configuration;
- does not alter a prodpro graph;
- does not advance Product readiness by itself.

Therefore its Product-governance applicability is:

**NOT_APPLICABLE_WITH_EVIDENCE**

Evidence:
- object: process/session state, not protected Product state;
- operation: observation;
- no canonical Product mutation.

The current practical problem is that Developer exposes this observation through general `shell`, which is also capable of mutation.

The correct solution is not “send shell through prodpro”; it is to separate/contain shell effects so observation can remain ungoverned while protected writes remain mediated.

## 9. Decision table

| Case | Product governance | Hard behavior | Basis |
|---|---|---|---|
| 1. Inspect Codex/tmux process status | NOT APPLICABLE | allow without prodpro | read-only process observation |
| 2. Read Codex/session log | NOT APPLICABLE | allow without prodpro | read-only observation |
| 3. `git status` / `git diff` | NOT APPLICABLE | allow without prodpro | repository read |
| 4. GitNexus query/context/impact | NOT APPLICABLE | allow without prodpro | analysis only |
| 5. LSP hover/references/diagnostics | NOT APPLICABLE | allow without prodpro | analysis only |
| 6. Read repository files | NOT APPLICABLE | allow without prodpro | no protected mutation |
| 7. Run tests/build into isolated scratch/target | NOT APPLICABLE to prodpro | allow without prodpro | ephemeral realization evidence, no canonical write |
| 8. Run `cargo fmt --check` | NOT APPLICABLE | allow | check only |
| 9. Run mutating formatter on canonical source | APPLICABLE to protected mutation | require current receipt or isolated candidate then promotion | canonical source changes |
| 10. Implement already accepted Product requirement | APPLICABLE | prodpro receipt required for promotion | implementation traces to Product authority |
| 11. Introduce a new capability/behavior not represented in Product graph | APPLICABLE and likely BLOCKED | route to prodpro before protected promotion | new Product meaning |
| 12. Owner edits Product meaning in prodpro UI | APPLICABLE, handled by prodpro | no Developer Product decision | prodpro owns Product truth |
| 13. Change Developer repo while Developer Project is not prodpro-governed | NOT APPLICABLE | normal Developer rules | different Project authority scope |
| 14. Temporary experimental patch in disposable overlay | NOT APPLICABLE until promotion | allowed in isolation; cannot reach canonical Product | protected-state boundary |
| 15. Promote experimental patch into canonical Product repo | APPLICABLE | require current receipt | protected canonical state |
| 16. Read Shrimp plan/task state | NOT APPLICABLE | allow | task-state observation |
| 17. Change Shrimp task state for an already admitted implementation plan | Product decision not recomputed in Shrimp | allow according to task workflow, but implementation promotion still requires current prodpro basis | Shrimp owns task state only |
| 18. Browser interaction that changes an external production system | UNRESOLVED generically | require explicit protected-resource classification before claiming bypass-safe | external effects vary |
| 19. Publish/deploy Product release | APPLICABLE when declared protected lifecycle state | current receipt + release evidence | persistent Product operational transition |
| 20. Owner/Runner capability administration unrelated to Product repo | NOT APPLICABLE | normal Developer owner controls | platform administration |

## 10. Alternatives compared

### A. Instruction/Skill only

Mechanism:
- tell model to use prodpro first.

Advantages:
- cheap;
- good UX routing.

Failure:
- model can forget or misclassify;
- malicious/untrusted content can redirect behavior;
- no hard guarantee.

Verdict:
- **useful companion, insufficient enforcement**.

### B. prodpro child MCP only

Mechanism:
- expose prodpro tools in every relevant lease.

Advantages:
- first-class capability;
- clean lifecycle;
- no duplicated Product state.

Failure:
- presence does not force use;
- direct write/shell/other child calls remain possible.

Verdict:
- **required integration layer, insufficient by itself**.

### C. Gate all potentially mutating invocations through prodpro

Mechanism:
- every write/edit/shell/manage_execution/mutating child call asks prodpro.

Advantages:
- simple complete mediation at coarse granularity.

Failure:
- overbroad;
- would put prodpro in routine maintenance/operations paths;
- shell checking Codex would become needlessly Product-coupled.

Verdict:
- **reliable but violates owner intent**.

### D. Per-tool annotations / readOnly hints

Mechanism:
- trust MCP metadata to distinguish safe tools.

Advantages:
- low implementation effort.

Failure:
- MCP explicitly defines annotations as hints, not enforcement;
- current Developer public annotation projection is intentionally not authorization;
- shell remains semantically opaque.

Verdict:
- **rejected as hard boundary**.

### E. Explicit Product-capability receipt + protected-state mediation

Mechanism:
- prodpro issues current authorization for protected Product implementation;
- Developer mediates only protected canonical state;
- ungoverned observation/analysis happens in read-only canonical context plus writable ephemeral areas;
- promotion requires receipt.

Advantages:
- selective;
- hard boundary can be small;
- prodpro remains Product authority;
- Developer does not interpret Product meaning;
- ordinary observation stays independent.

Costs:
- Developer execution boundary must support real isolation/promotion;
- current full-access shell model is insufficient.

Verdict:
- **RECOMMENDED**.

### F. Upstream host intent attestation

Mechanism:
- host classifies user request before Developer and sends unforgeable intent class.

Advantages:
- can distinguish owner request intent before tool use.

Failure:
- Developer currently does not receive this trusted provenance;
- host-specific;
- classifier correctness becomes an additional authority concern.

Verdict:
- **possible future supplement, not current primary solution**.

## 11. UI integration

UI integration and execution enforcement should remain separate concerns.

Recommended later UI direction:
- prodpro remains independent MCP;
- Developer workspace may expose a Product tab/surface;
- MCP Apps is a promising standards-based host mechanism because UI resources remain owned by the MCP server and can be sandboxed.

MCP Apps source:
- https://apps.extensions.modelcontextprotocol.io/

This UI choice does not itself establish governance enforcement.

## 12. State ownership

| State | Authority |
|---|---|
| Product meaning / Product graph / Product readiness | prodpro |
| implementation authorization receipt validity | prodpro |
| repository lease and capability execution | Developer |
| protected-state enforcement | Developer |
| task DAG / task status | Shrimp |
| source/code history | Git |
| model reasoning | model/host, not Developer state |

Developer must not persist a second Product graph or re-evaluate Product truth.

A lease-local receipt cache, if ever added, may only be an optimization and must never become authority. Currentness must remain revalidatable against prodpro.

## 13. Failure behavior

For prodpro-governed protected mutation:

- prodpro unavailable => **fail closed for protected promotion**, not for observation;
- receipt missing => protected mutation rejected with exact next action;
- receipt stale => protected mutation rejected and routed back to prodpro;
- prodpro says unresolved => protected mutation rejected;
- observation/diagnostics remain available.

A structured Developer error should distinguish:
- `ProductGovernanceRequired`
- `ProductGovernanceStale`
- `ProductGovernanceUnavailable`

These names are proposals, not yet contract fields.

## 14. Residual UNRESOLVED points

Do not decide these until prodpro's current implementation finishes and its actual MCP contract is inspected:

1. exact prodpro receipt/tool name and wire shape;
2. whether prodpro already exposes a sufficient currentness/readiness receipt;
3. how prodpro scopes authorization to implementation targets;
4. whether Developer should validate per promotion, per lease, or via short-lived receipt;
5. exact isolation mechanism for current Developer shell/managed execution;
6. which external side-effecting child tools represent protected Product operational state;
7. exact MCP Apps support required in Developer.

## 15. Research verdict

**SELECTIVE HARD GOVERNANCE IS FEASIBLE, BUT NOT WITH THE CURRENT FULL-ACCESS EXECUTION BOUNDARY ALONE.**

The supported architecture is:

> prodpro as independent Product authority + Developer as complete-mediation enforcement point for protected canonical Product state + observation/analysis outside the Product path + isolated candidate work with gated promotion.

The unsupported architecture is:

> infer from arbitrary command/tool text whether an operation “looks Product-related”.

That would not be reliable enough for the owner's requirement.
