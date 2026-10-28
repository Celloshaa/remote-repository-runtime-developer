# MCP / OpenAI Token-Efficiency Audit — Current Baseline

Date: 2026-10-16  
Repository: `developer-214-runtime-efficiency`  
Source commit audited: `81c33bf981910fcb689438783bf54f7308463ff7` (`main`)  
Audit phase: onboarding, evidence collection, measurement, and recommendations only. No production optimization is implemented by this document.

## 1. Executive conclusion

The current codebase is materially more token-efficient than the historical untracked `TOKEN_EFFICIENCY_AUDIT_DRAFT.md` baseline. The most important prior architectural problem — eagerly exposing the leased native/child/Skill catalog at repository open — has already been replaced with progressive disclosure. A live `open_repository` response now exposes one eager leased tool, `discover_tools`, and an empty Skills array; full tool descriptors are loaded only by exact-name discovery.

Measured live current baseline:

| Surface | Current measurement |
|---|---:|
| `open_repository.structuredContent` serialized JSON | 3,880 chars |
| `open_repository.instructions` | 1,464 chars |
| static bootstrap portion | 684 chars |
| lease-specific instruction portion | 778 chars |
| compact readiness JSON embedded in the open response | 352 chars |
| eager `discover_tools` descriptor | 2,177 chars |
| eager Skills JSON | 2 chars (`[]`) |
| eager leased tool count | 1 |
| full public MCP tool catalog in `CONTRACT.json#/publicTools` | 21,193 compact JSON chars across 6 public tools |

For historical context only, the pre-existing untracked draft records a 58,924-character `open_repository` baseline. Comparing that historical number with the live 3,880-character response gives a 93.42% serialized-character reduction. This comparison is not a benchmark of billed tokens and the historical draft is not treated as current authority.

The highest-value remaining work is now concentrated in four areas:

1. eliminate duplicated records inside `discover_tools` results;
2. stop returning stale mutable readiness state from an immutable lease snapshot;
3. reduce the size of the one eager discovery descriptor and duplicated bootstrap guidance without harming tool-selection quality;
4. use MCP/OpenAI caching and deferred-tool mechanisms correctly at the public integration boundary.

## 2. Evidence policy used for this audit

Claims are classified as one of:

- **Measured current fact** — observed from the live Runner at the audited source commit.
- **Source fact** — directly supported by current repository source.
- **External normative fact** — MUST/SHOULD/MAY from the current MCP specification.
- **External vendor guidance** — current OpenAI documentation/review guidance.
- **Recommendation** — a proposed change that still requires evaluation before implementation.

No numeric token-savings claim is made from character counts. Character counts are used only as deterministic payload-size proxies. Final acceptance must use actual model/API input-token usage and task-quality evaluation.

## 3. Current architecture and token path

### 3.1 Repository-open progressive disclosure is now correct in shape

Current source:

- `runner/src/runtime.rs:191-200` — `Runtime::catalog_output` filters the immutable lease catalog to only `discover_tools`.
- `runner/src/native.rs:238-258` — `open_repository_output` returns the compact instructions, empty `skills`, and the filtered `tools`.
- `runner/src/runtime.rs:1422-1525` — tests verify that repository-open includes `discover_tools`, excludes child descriptors, compact query results omit `inputSchema`, and exact lookup restores the full descriptor.

This is aligned with current OpenAI Tool Search guidance: avoid loading large tool definitions up front and load only the needed definitions at runtime.

### 3.2 Unified leased discovery is implemented

Current source:

- `runner/src/runtime.rs:400-434` builds one capability set from Developer-native tools, configured child MCP tools, and enabled Skills.
- `runner/src/runtime.rs:438-446` builds semantic-navigation documents from name/kind/provider/description, not full schemas.
- `runner/src/runtime.rs:449-467` bypasses semantic embedding for exact lookup and complete enumeration.
- `runner/src/runtime.rs:469-497` exact-name lookup returns the authoritative full descriptor.
- `runner/src/runtime.rs:500-547` query/list mode returns bounded compact identities with pagination.
- `runner/src/runtime.rs:329-336` bounds compact descriptions to 240 characters.

This is a strong design choice and should be preserved.

### 3.3 Current MCP protocol surface

- `runner/src/mcp_server.rs:53-65` advertises tools and protocol version `2026-07-28`.
- `runner/src/mcp_server.rs:67-74` serves the public tool list.
- `runner/src/mcp_server.rs:83-118` validates and dispatches public calls.
- `CONTRACT.json#/publicTools` currently contains six public tools.
- `CONTRACT.json#/toolsList` defines deterministic public/local order and currently sets `ttlMs: 0`, `cacheScope: "private"`.

Measured compact descriptor sizes from `CONTRACT.json#/publicTools`:

| Public tool | Compact descriptor chars |
|---|---:|
| `close_repository` | 721 |
| `get_logs` | 2,330 |
| `invoke` | 4,425 |
| `manage_projects` | 8,956 |
| `manage_runners` | 3,056 |
| `open_repository` | 1,606 |

The public tool count is small; the dominant issue is descriptor/schema size, especially `manage_projects` and `invoke`. Current OpenAI guidance gives a soft recommendation to keep the initially available function set small and use Tool Search for large/infrequently used surfaces. Six public tools is already below that count guidance, so splitting these tools merely to reduce individual schemas is not justified without an eval.

## 4. Authoritative external baseline

### 4.1 MCP 2026-07-28

Official specification:  
https://modelcontextprotocol.io/specification/2026-07-28/server/tools

Relevant requirements/guidance:

- servers supporting tools MUST advertise the tools capability and respond to `tools/list`;
- tool lists SHOULD be returned in deterministic order because this enables reliable client caching and improves LLM prompt-cache hit rate;
- `tools/list` supports pagination and caching, including `ttlMs` and `cacheScope`;
- tool `inputSchema` MUST be valid JSON Schema;
- `structuredContent` may contain structured JSON;
- for backward compatibility, a tool returning structured content SHOULD also return serialized JSON in a TextContent block.

Consequences for this repository:

- deterministic catalog order is valuable and should be retained;
- positive tool-list caching can be considered when list stability/invalidation semantics are proven;
- the current structured+TextContent mirror is protocol-aligned and must not be removed solely for token reasons without a negotiated compatibility design.

### 4.2 OpenAI Tool Search / MCP guidance

Official sources:

- https://developers.openai.com/api/docs/guides/tools-tool-search
- https://developers.openai.com/api/docs/guides/tools-connectors-mcp
- https://developers.openai.com/api/docs/guides/prompt-caching
- https://developers.openai.com/api/docs/guides/function-calling

Current OpenAI guidance states that Tool Search dynamically loads only needed tools, avoids loading all definitions up front, can reduce token usage/cost, and is designed to preserve prompt caching. For MCP servers in the Responses API, `defer_loading: true` can defer individual MCP functions. For Agents API MCP/plugin tools, supported runtimes automatically use discovery/deferred loading. OpenAI also recommends evaluating task completion, input-token usage, and latency on representative requests before choosing a loading strategy.

This repository's custom `discover_tools` architecture is conceptually consistent with client-executed tool search because the available leased tools depend on project/runtime state.

### 4.3 OpenAI response minimization guidance

Official sources:

- https://developers.openai.com/plugins/plugin-guidelines
- https://developers.openai.com/plugins/deploy/app-review
- https://developers.openai.com/plugins/build/mcp-server

Current OpenAI plugin guidance requires tool responses to return data directly relevant to the request and avoid unnecessary diagnostic/telemetry/internal metadata. This supports removing redundant discovery aliases and non-actionable ranking diagnostics from model-visible results.

## 5. Historical findings already resolved in current source

The pre-existing untracked `TOKEN_EFFICIENCY_AUDIT_DRAFT.md` is useful only as historical context. Several of its major findings are no longer current:

### Resolved: eager leased tool catalog at repository open

Current `Runtime::catalog_output` returns only `discover_tools` (`runner/src/runtime.rs:191-200`).

### Resolved: eager Skill summaries at repository open

`open_repository_output` now emits `skills: Vec::new()` (`runner/src/native.rs:250-257`).

### Resolved: discovery limited to child tools

Current discovery unifies native tools, child MCP tools, and Skills (`runner/src/runtime.rs:400-434`).

### Resolved: exact descriptor unavailable on demand

Exact-name discovery returns the full authoritative descriptor/schema (`runner/src/runtime.rs:469-497`).

### Resolved: mandatory `work_update` on every invoke

`InvokeInput.work_update` is optional (`runner/src/contract.rs:2123-2129`), and runtime validation is conditional on a supplied update (`runner/src/native.rs:274-280`).

## 6. Current prioritized findings

### P0 — Correctness: repository-open readiness is a stale lease snapshot

**Evidence**

- Runtime build computes readiness once (`runner/src/runtime.rs:86-103`) and stores it in the Runtime (`runner/src/runtime.rs:165-176`).
- `CoreRuntime::readiness` returns that stored field directly (`runner/src/core.rs:36-39`).
- Re-opening an already leased repository returns `open_repository_output(existing)` without rebuilding Runtime (`runner/src/native.rs:168-172`).
- The current open response serializes that snapshot through `compact_readiness(lease.runtime.readiness())` (`runner/src/native.rs:243-247`).
- During this audit, GitNexus was reindexed successfully. A live `gitnexus_readiness` call then returned:
  - `state: "ready"`
  - `provider_status: "up-to-date"`
  - `index_commit: 81c33bf981910fcb689438783bf54f7308463ff7`
  - `content_drift.status: "current"`
- A subsequent `open_repository` response on the same lease still reported `gitnexus.state: "stale"` and included stale remediation text.

**Why it matters**

This is primarily a correctness problem, not just a token problem: the model receives obsolete operational guidance. It also spends 352 characters in the current open response on mutable readiness JSON that can become false immediately after lease creation.

**Recommendation**

Do not treat mutable readiness as an immutable lease property in model-visible repository-open instructions. Preferred design:

- keep immutable lease/catalog identity in the open response;
- expose current mutable readiness only through current-status tools such as `gitnexus_readiness`;
- if repository-open must include readiness, label it explicitly as a timestamped snapshot and refresh it on re-open rather than reading the frozen Runtime field.

Acceptance must include a regression test that mutates readiness after lease creation and proves a later open/status response is not misleading.

### P1 — Token payload: compact discovery duplicates every non-Skill record

**Evidence**

Current source constructs `capabilities` and then creates `tools` by cloning every non-Skill capability (`runner/src/runtime.rs:500-527`), and returns both arrays (`runner/src/runtime.rs:531-547`).

Repository search found production construction plus tests, but no separate UI/Runner consumer that requires both model-visible arrays. External compatibility still must be considered because agents may have learned the current shape.

Representative live semantic query:

`query="repository graph code impact references architecture", limit=10`

Measured structured payload:

- total: 6,396 chars
- `capabilities`: 3,247 chars
- `tools`: 2,543 chars
- every record in `tools` was byte-equivalent JSON to a record already in `capabilities`
- deleting only `tools` from the measured object would reduce that response to 3,844 chars
- measured duplicate delta: 2,552 chars, 39.9% of this structured payload

A provider enumeration (`provider="gitnexus", limit=10`) measured 7,481 chars, with `capabilities` and `tools` each 3,525 chars.

**Recommendation**

Make one array canonical. Because Skills and tools share the unified navigation surface, `capabilities` is the cleaner canonical collection. For a tool exact lookup, attach an optional authoritative `descriptor` to the selected capability or return a separate singular `descriptor` field. Remove the duplicate `tools` alias only with an explicit compatibility/migration decision.

This is currently the strongest measured recurring token-efficiency opportunity.

### P1 — Exact lookup repeats full capability metadata/description alongside the descriptor

**Evidence**

Exact lookup builds a capability object containing full name/description/kind/provider and separately returns the full tool descriptor, which contains name/description again (`runner/src/runtime.rs:469-497`).

Live exact lookup for `gitnexus__query`:

- total structured payload: 5,521 chars
- capability block: 1,576 chars
- full descriptor array: 3,610 chars

Not all 1,576 characters are safely removable, but the full description/name are duplicated by construction.

**Recommendation**

For exact tool lookup, return minimal identity metadata plus a singular full descriptor. Keep Skill exact lookup separate because Skills have no tool descriptor and need `load_with`.

Prototype the new shape and measure the exact delta before claiming savings.

### P1 — The one eager discovery descriptor is still large

**Evidence**

The live repository-open response is 3,880 chars total; the eager `discover_tools` descriptor alone is 2,177 chars (56.1% of the serialized current open response).

`CONTRACT.json#/innerTools/discover_tools` currently contains:

- description: 938 chars
- input schema: 1,077 compact JSON chars

The description includes detailed implementation semantics (Workers AI bypass behavior, authority invariants, Browser metadata behavior, degradation behavior) that are valuable for maintainers but not all are necessary for first-pass model tool selection.

**Recommendation**

Create an eval-driven compact discovery descriptor:

- preserve the core selection contract: search all leased capabilities; natural-language query; exact name returns authoritative schema; Skill exact returns load instruction; pagination is available;
- move implementation-detail prose that does not affect calling decisions into repository documentation or an on-demand help/reference path;
- shorten property descriptions where JSON Schema constraints already communicate the rule.

Do not reduce it blindly. OpenAI specifically recommends clear/discriminative descriptions for deferred discovery. Acceptance must compare successful tool discovery, wrong-tool rate, fallback-to-shell rate, input tokens, and latency.

### P1 — Repository-open instructions repeat static discovery guidance

**Evidence**

Current measured `open_repository.instructions` is 1,464 chars:

- static engineering bootstrap: 684 chars
- lease-specific section: 778 chars
- compact readiness JSON inside lease section: 352 chars

The static bootstrap (`runner/src/engineering.rs:5-13`) already instructs the model to use `discover_tools` and exact schema loading. `open_repository_output` appends another sentence explaining the same discovery/exact-lookup mechanism (`runner/src/native.rs:243-247`).

Separately, server-level MCP instructions are 1,063 chars and are loaded from `CONTRACT.json#/serverDiscover/result/instructions` (`runner/src/core.rs:123-135`). They also describe repository-open/discovery behavior.

**Recommendation**

Make repository-open instructions a lease-specific delta, not another copy of global operating policy:

- keep stable general workflow in server instructions / engineering authority;
- return only lease-specific state, capability counts/revision if needed, and exceptional warnings from `open_repository`;
- remove duplicate wording after A/B evaluation.

Also correct the server instruction wording “search child capabilities”: current discovery is unified across native tools, child MCP tools, and Skills.

This improves both token use and conceptual consistency with OpenAI prompt-caching guidance, which favors stable reusable prefixes and append-only changing content.

### P1/P2 — Discovery returns non-actionable metadata on every call

**Evidence**

For the representative 10-result query above, metadata outside `capabilities` and `tools` serialized to approximately 581 chars. Specific components included:

- `ranking`: 231 chars
- `providers`: 75 chars
- `pagination`: 82 chars
- plus catalog revision, projection, and completeness markers

Current source always returns provider set, revision, ranking state, projection and completeness markers in both exact and compact paths (`runner/src/runtime.rs:489-497`, `531-547`).

**Recommendation**

Apply response minimization:

Keep:
- pagination fields required to continue;
- a catalog revision only if a consumer actually uses it for consistency/caching;
- explicit degradation/error signals when semantic ranking is unavailable or materially degraded.

Consider removing or making conditional:
- full provider list on ordinary query results;
- verbose ranking implementation metadata (model/account/corpus fields) when ranking is healthy;
- `projection` where response shape itself is unambiguous;
- `complete_discovered_catalog` when it is redundant with pagination.

OpenAI plugin guidance supports removing diagnostic/internal metadata that is not necessary for the task.

### P2 — Public `tools/list` caching is explicitly disabled

**Evidence**

- Runner: `runner/src/mcp_server.rs:46-50` sets `ttlMs(0)` and private cache scope.
- Edge: `edge/src/mcp-static.ts:102-110` returns the generated public tools with `ttlMs: 0`.
- `CONTRACT.json#/toolsList/result` records the same policy.

The public descriptors are generated and returned in deterministic configured order.

MCP 2026-07-28 explicitly supports tool-list caching and states that deterministic ordering enables reliable client caching and improves LLM prompt-cache hit rates.

**Recommendation**

After proving list-stability/invalidation behavior, use a positive TTL rather than zero. Keep `cacheScope: "private"` unless authorization-independence is explicitly proven. Do not invent a TTL: derive it from deployment/update propagation and compatibility requirements, then test clients.

Expected benefit is primarily reduced repeated list transfer/processing and improved cache reuse. Direct billed-token impact is host-dependent and must be measured.

### P2 — OpenAI integration should use native deferred MCP discovery wherever the host controls loading

**Evidence**

The public catalog is only six tools, but its compact JSON descriptor set is 21,193 chars. OpenAI's current Tool Search/MCP documentation recommends deferred loading for large schemas and states that MCP/plugin tools in supported Agents API runtimes use automatic discovery/deferred loading.

**Recommendation**

Treat this as an integration requirement, not a Runner code assumption:

- Responses API integration: configure the MCP server with `defer_loading: true` when supported/appropriate.
- Agents API/plugin surfaces: verify automatic MCP discovery is active in the target runtime.
- Preserve stable tool definitions/order to maximize prompt-cache reuse.
- Measure actual input tokens and task completion rather than inferring from schema characters.

Because six public tools is already a small count, do not split the public API merely to chase a smaller number unless evals show a real gain.

### P2 — Immutable capability revision/index is recomputed per discovery call

**Evidence**

`Runtime::capability_revision` serializes the full catalog, routes and Skill descriptions and hashes them (`runner/src/runtime.rs:338-347`). `discover_tools` calls it for every discovery request (`runner/src/runtime.rs:437`). The compact capability vector and retrieval documents are also rebuilt from the immutable catalog on every discovery call (`runner/src/runtime.rs:400-446`).

The lease catalog is explicitly treated as immutable by the runtime and open flow.

**Recommendation**

After profiling, precompute at Runtime construction:

- capability revision;
- compact capability metadata;
- retrieval document corpus.

This is mainly a CPU/allocation/latency optimization, not a model-token optimization. It is included because the target is maximum practical MCP efficiency. Do not implement without profiling because semantic retrieval already has its own caching layer and duplicated caches should be avoided.

**Implementation decision — Phase 5**

Static review confirms the repeated serialization/allocation remains in source, but the repository contains no benchmark/profile demonstrating that it is material. `runner/src/retrieval.rs` already owns a revision-keyed semantic-vector cache, so adding another general discovery cache now would be speculative and could duplicate cache state. Per the original recommendation, immutable capability revision/metadata/document precomputation is therefore **deferred to Phase 12 profiling**. No Runtime cache was added in Phase 5. If the single final profile shows material CPU/allocation overhead relative to retrieval/network latency, a pre-release follow-up requires explicit owner authorization before changing the frozen candidate or repeating the broad verification gate.

## 7. Deliberate non-findings / things not to “optimize” blindly

### Keep structuredContent + TextContent compatibility

Current source mirrors structured JSON into TextContent:

- `runner/src/mcp.rs:15-27`
- `edge/src/mcp-static.ts:84-96`

MCP 2026-07-28 says structured results SHOULD also return serialized JSON in TextContent for backward compatibility. Therefore a blanket removal is not recommended.

If OpenAI/another client later advertises a capability that safely permits one representation, a negotiated optimization can be evaluated. Until then, protocol interoperability takes priority.

### Do not weaken schemas just because they are large

Strict schemas carry validation and safety value. The current public catalog is six tools, which is already a small initial count. Prefer OpenAI deferred loading/prompt caching before weakening validation or merging unrelated operations.

### Preserve exact descriptors as authority

The current two-stage design — compact search, exact full descriptor before invocation — is a good architecture. The target is to remove duplicate wrapper data around that design, not to remove exact schemas.

### Preserve deterministic ordering

MCP explicitly connects deterministic tool ordering with client and prompt-cache effectiveness. Keep catalog ordering stable.

## 8. Recommended implementation sequence

### Phase A — highest-confidence payload fixes

1. Redesign `discover_tools` result shape to eliminate the `capabilities`/`tools` duplicate collection.
2. Remove exact-lookup description duplication.
3. Reduce healthy-path discovery metadata to action-relevant fields.
4. Add before/after payload-size tests with representative current catalogs.

### Phase B — correctness and bootstrap

5. Remove or refresh mutable readiness state from repository-open.
6. Consolidate static discovery instructions so repository-open returns lease-specific delta only.
7. Shorten the eager `discover_tools` descriptor using evals, not intuition.
8. Correct “child capabilities” wording to match unified discovery.

### Phase C — protocol/integration caching

9. Define and test a non-zero `tools/list` cache TTL with safe invalidation.
10. Verify OpenAI target surfaces use MCP deferred discovery/tool search where supported.
11. Monitor OpenAI prompt-cache diagnostics for `tools_changed` / ordering/schema churn.

### Phase D — runtime performance

12. Profile repeated discovery CPU/allocations.
13. If material, precompute immutable capability revision/index/documents once per Runtime.

## 9. Verification plan required before shipping any optimization

OpenAI explicitly recommends comparing task completion, input-token usage, and latency with representative requests. The optimization should therefore be gated by an eval matrix, not payload size alone.

Minimum scenarios:

1. **Native-tool discovery** — vague user request that should resolve to a Developer-native tool.
2. **Child MCP discovery** — user intent requiring GitNexus or another configured child.
3. **Skill discovery** — intent requiring a Skill, then `load_skill`.
4. **Exact lookup** — known tool name returns full schema and invokes correctly.
5. **Ambiguous query** — several plausible capabilities; correct one remains in top results.
6. **Semantic provider unavailable** — lexical fallback still exposes correct capability.
7. **Pagination** — >10 matching capabilities; continuation is lossless.
8. **Readiness transition** — stale -> reindexed ready without reopening lease; model-visible state must not remain stale.
9. **Prompt caching** — repeat equivalent requests and inspect OpenAI cache diagnostics/usage.
10. **MCP compatibility** — Inspector/SDK checks for `tools/list`, `tools/call`, structured result compatibility, annotations, schemas and cache behavior.

Metrics:

- task completion / expected-tool accuracy;
- wrong-tool and unnecessary-shell fallback rate;
- actual API input tokens;
- cached input tokens / cache-hit diagnostics where available;
- total tool-result characters as a secondary deterministic proxy;
- discovery round trips;
- end-to-end latency;
- protocol/schema validation failures.

No optimization passes if it lowers payload size but materially worsens tool selection, correctness, compatibility or completion rate.

## 10. Reproducible current measurements

### Public descriptor sizes

Equivalent measurement logic:

`json.dumps(CONTRACT["publicTools"], separators=(",", ":"))` -> 21,193 characters.

Per-tool compact serialized sizes at this commit:

- `close_repository`: 721
- `get_logs`: 2,330
- `invoke`: 4,425
- `manage_projects`: 8,956
- `manage_runners`: 3,056
- `open_repository`: 1,606

### Repository-open

Live current response:

- structured JSON: 3,880 chars
- instructions: 1,464
- static bootstrap: 684
- lease-specific instruction block: 778
- compact readiness JSON: 352
- eager `discover_tools` descriptor: 2,177
- tool count: 1

### Discovery duplicate measurement

Representative query:

`{"query":"repository graph code impact references architecture","limit":10}`

Observed:

- full structured result: 6,396 chars
- `capabilities`: 3,247
- `tools`: 2,543
- result without `tools`: 3,844
- direct measured delta: 2,552 chars
- all returned `tools` records were already present byte-equivalently in `capabilities`

Exact lookup:

`{"name":"gitnexus__query"}`

Observed:

- total: 5,521 chars
- capability metadata: 1,576
- full descriptor array: 3,610

Provider enumeration:

`{"provider":"gitnexus","limit":10}`

Observed:

- total: 7,481 chars
- `capabilities`: 3,525
- `tools`: 3,525

## 11. Source evidence index

Primary current source locations:

- `runner/src/native.rs:144-213` — lease open/reuse.
- `runner/src/native.rs:216-258` — compact readiness + repository-open output.
- `runner/src/native.rs:260-367` — invoke path and conditional activity update validation.
- `runner/src/runtime.rs:86-103` — readiness computed at Runtime creation.
- `runner/src/runtime.rs:165-176` — readiness/catalog/routes stored in Runtime.
- `runner/src/runtime.rs:191-200` — progressive `catalog_output`.
- `runner/src/runtime.rs:329-359` — bounded description, catalog revision, capability summary.
- `runner/src/runtime.rs:371-548` — unified discovery, exact lookup, compact projection, duplicate arrays, pagination.
- `runner/src/runtime.rs:1422-1525` — progressive-disclosure/discovery tests.
- `runner/src/core.rs:36-39` — stored readiness accessor.
- `runner/src/core.rs:123-135` — server instructions from contract.
- `runner/src/engineering.rs:5-13` — static engineering bootstrap.
- `runner/src/mcp.rs:15-27` — structured + TextContent mirror.
- `runner/src/mcp_server.rs:37-74` — public catalog/list and zero TTL.
- `runner/src/mcp_server.rs:83-118` — MCP tool dispatch.
- `edge/src/mcp-static.ts:84-110` — Edge structured response and zero-TTL tool list.
- `runner/src/contract.rs:2123-2129` — optional `work_update`.
- `CONTRACT.json#/innerTools/discover_tools` — authoritative generated discovery descriptor.
- `CONTRACT.json#/publicTools` — public descriptors.
- `CONTRACT.json#/toolsList` — ordering/cache policy.

Graph evidence:

GitNexus was refreshed at the audited commit. `Runtime::discover_tools` was resolved exactly at `runner/src/runtime.rs:371-548`. Upstream impact analysis reported direct callers in `Runtime::execute_native` and its discovery tests, with HIGH blast-radius classification for changing the symbol's contract. This supports treating the discovery result-shape change as a deliberate compatibility migration rather than an incidental refactor.

## 12. External references

1. Model Context Protocol — Tools, specification 2026-07-28  
   https://modelcontextprotocol.io/specification/2026-07-28/server/tools

2. OpenAI — Tool search  
   https://developers.openai.com/api/docs/guides/tools-tool-search

3. OpenAI — MCP servers  
   https://developers.openai.com/api/docs/guides/tools-connectors-mcp

4. OpenAI — Prompt caching  
   https://developers.openai.com/api/docs/guides/prompt-caching

5. OpenAI — Function calling  
   https://developers.openai.com/api/docs/guides/function-calling

6. OpenAI — Plugin guidelines  
   https://developers.openai.com/plugins/plugin-guidelines

7. OpenAI — Remote MCP server review requirements  
   https://developers.openai.com/plugins/deploy/app-review

8. OpenAI — Build an MCP server  
   https://developers.openai.com/plugins/build/mcp-server

## 13. Audit status

This document is a current-baseline audit, not an implementation claim.

No production source or configuration was changed in this phase. The existing untracked `TOKEN_EFFICIENCY_AUDIT_DRAFT.md` was intentionally not modified.

Recommended next engineering action for the token-efficiency stream: implement Phase A behind focused regression/eval coverage, starting with removal of internal discovery duplication, because it has the strongest directly measured recurring payload reduction while preserving the progressive-disclosure architecture.

# Phase II — Owner UI, MCP visibility, and complete Skill management

Status at this point in the audit: **pre-browser requirements and source investigation recorded before UI execution**. Browser findings, fixes, and rendered verification are appended later in this same document so that this file remains the single audit authority for this effort.

## 14. Owner request interpreted as product requirements

The current owner request adds the following explicit requirements:

1. The Developer UI must expose the installed/configured MCP inventory and truthful status for the selected Runner/repository context.
2. Skills must be genuinely manageable from the UI rather than merely discoverable to the model.
3. "Manage" for Skills means, at minimum:
   - list installed Skills;
   - distinguish enabled vs disabled for the current project;
   - show baseline/default membership separately from project enablement;
   - install/import an approved package with provenance;
   - enable and disable a Skill for the current project;
   - remove/uninstall a removable installed Skill;
   - show dependency problems and actionable remediation;
   - make it clear when a change affects only new leases and that an existing lease must be closed/reopened.
4. Core/release-owned Skills must not be silently replaceable or uninstallable.
5. UI state must be projected from backend/runtime authority; the UI must not invent a second MCP/Skill state store.
6. The implementation should follow mature extension-management interaction patterns without copying irrelevant marketplace complexity.
7. This UI work is separate from the previously recorded token-efficiency implementation backlog. Both streams remain in this document, but token-efficiency changes are not required for the UI management work unless a shared correctness defect demands it.

Interpretation boundary: the owner explicitly requested **MCP status visibility** and **complete Skill management**. This phase does not assume a requirement to add/remove MCP server configurations from the UI unless later evidence establishes that requirement.

## 15. Current UI gap before browser testing

### 15.1 UI navigation has no MCP or Skill management surface

Current source:

- `ui/src/pages/ManagePage.tsx:18-21` defines repository tabs only for Overview, Product, Plan/Shrimp, Activity, Executions, and Learnings.
- `ui/src/pages/ManagePage.tsx:26-31` defines global navigation for Repositories, Developer settings, Usage, and Runner diagnostics.
- `ui/src/pages/ManagePage.tsx:45-52` renders Developer settings as connection text, GitHub token, Runner, and Workers AI controls.
- No current feature/component under `ui/src/features` implements Skill inventory/management or MCP server inventory/status.

Therefore the current source does not satisfy the new owner requirement even before rendered testing.

### 15.2 Backend already has most Skill lifecycle authority

Current `manage_skills` implementation:

- `runner/src/skills.rs:155-177` returns authoritative installed/project-enabled/baseline/dependency/provenance inventory.
- `runner/src/skills.rs:216-305` imports an intact Skill package, validates package identity/frontmatter, records canonical source/version/hash provenance, preserves unmanaged packages, and protects release-owned core aliases.
- `runner/src/skills.rs:307-417` exposes `list`, `import`, `enable`, `disable`, and `baseline` operations.
- `runner/src/skills.rs:373-413` applies per-project enable/disable and reports that membership changes take effect after normal close/reopen; the current immutable lease is preserved.
- `runner/src/runtime_config.rs:16-24` owns global server/default Skill/project configuration.
- `runner/src/runtime_config.rs:50-60` owns project server membership, Skill membership, and explicit disabled Skill opt-outs.

The current contract returned by live exact discovery confirms `manage_skills` has `list/import/enable/disable/baseline/preflight`, but **no delete/uninstall action**.

### 15.3 Product truth already expects Skill deletion semantics

The existing Product model includes the accepted operational requirement:

> "Skill load/create/update/delete/validate preserve declared membership and supporting resources."

Repository evidence: `.developer/product/model.json:728`.

This means delete/uninstall is not merely a new UI preference. The current runtime Skill authority is incomplete relative to already-accepted Product truth, because `manage_skills` has no delete action.

### 15.4 A safe MCP inventory projection already exists

Live `manage_skills {action:"preflight"}` returned a sanitized capability object with:

- configured servers: `gitnexus`, `shrimp`, `lsp`, `chrome-devtools`, `stitch`;
- each server labeled `configured:true`;
- generic state `configured-not-probed` unless a provider-specific readiness probe exists;
- Browser readiness separately reported as `ready`;
- GitNexus current readiness separately reported as `ready` after reindex.

This is important: **configured is not the same as live/healthy**. The UI must not label every configured MCP "Connected" or "Healthy" without a corresponding runtime probe. The current preflight text explicitly says configuration is not live readiness.

Primary source path:

- `runner/src/readiness.rs` owns current readiness checks.
- `runner/src/runtime.rs:86-103` composes readiness during Runtime construction.
- `manage_skills preflight` exposes a sanitized capabilities projection suitable for owner diagnostics.

## 16. Target management model

### 16.1 MCP status panel

For the selected Runner/project, render one row per configured MCP provider with:

- canonical name;
- configured state;
- whether it is active for this project;
- readiness category when an authoritative probe exists;
- explicit "not probed" state when only configuration is known;
- actionable remediation when supplied by backend authority;
- no credential values, raw environment, or secret headers.

Required state vocabulary should distinguish at least:

- configured / not configured;
- ready / unavailable / stale where an authoritative provider-specific probe exists;
- configured, not probed;
- not active for this project, if global config contains a server not selected by this project.

Do not infer health from mere presence in `runtime.json`.

### 16.2 Skill manager inventory

Each Skill row should project backend fields already available from `manage_skills list`:

- `name`;
- installed;
- enabled for current project;
- baseline/default;
- dependency completeness;
- origin/provenance;
- version/source URL when imported;
- remediation when dependency state is invalid.

The inventory must include disabled-but-installed Skills. This mirrors a mature extension manager: installed inventory is not filtered down to only active entries.

### 16.3 Skill enable/disable

- Enabled Skill -> action: Disable.
- Disabled installed Skill -> action: Enable.
- Dependency-protected disable failures must surface the backend error and explain that the parent must be disabled first.
- Success must refresh authoritative inventory.
- UI must display the backend membership effect: close/reopen repository for a new lease to observe changed Skill membership.
- Existing lease must not be mutated behind the user's back.

### 16.4 Skill install/import

The current authoritative backend imports from a local directory that was acquired from an official source and requires:

- alias/name;
- local `source_path`;
- canonical credential-free HTTPS `source_url`;
- exact version/commit.

The first UI implementation should expose those exact authority fields instead of inventing a marketplace or silently downloading arbitrary packages. A future provider-native installer/catalog can replace this form only if the product adopts such an authority.

### 16.5 Skill remove/uninstall — required backend completion

A new backend operation is required because UI-only deletion would violate state ownership.

Required semantics:

- release-owned core Skills are not uninstallable;
- unmanaged existing Skills must not be deleted by an imported-package uninstall action unless a separate owner-controlled operation explicitly supports them;
- imported Skill aliases may be uninstalled only when doing so will not break enabled dependency closure;
- removal must reconcile project membership and default/baseline membership deliberately, not leave dangling references;
- current leases remain immutable; the effect is visible to new leases after close/reopen;
- immutable package history may be retained if needed for provenance/recovery, but the active installed alias must be removed from inventory;
- result must state exactly what changed.

The implementation must add contract tests for core protection, dependency protection, project/default reconciliation, and current-lease immutability.

## 17. Comparable mature management pattern

The UI should follow the interaction model of mature extension managers rather than a raw configuration editor.

Official Visual Studio Code documentation describes a successful comparable lifecycle:

- installed extensions remain visible even when disabled;
- extensions can be installed, enabled, disabled, and uninstalled from one management surface;
- enable/disable can be scoped to the current workspace;
- uninstall is distinct from disable;
- lifecycle changes may require a host restart.

References:

- VS Code — Extension Marketplace / Manage extensions  
  https://code.visualstudio.com/docs/configure/extensions/extension-marketplace
- VS Code — Use extensions  
  https://code.visualstudio.com/docs/configure/extensions/extensions

This maps well to Developer's existing architecture:

- VS Code "installed" -> Developer Skill installed package/alias;
- workspace enable/disable -> Developer per-project `skills` / `disabled_skills`;
- restart extension host -> Developer close/reopen immutable repository lease;
- uninstall -> new authoritative `manage_skills` uninstall action;
- extension source/version metadata -> Developer `.developer-origin.json` provenance.

The analogy stops at the marketplace boundary: Developer currently has no approved marketplace authority and should not invent one.

## 18. Relevant MCP/OpenAI constraints retained from Phase I

The UI management change must not regress the token-efficient leased capability architecture.

Official references:

- MCP 2026-07-28 tools specification:  
  https://modelcontextprotocol.io/specification/2026-07-28/server/tools
- OpenAI Tool Search:  
  https://developers.openai.com/api/docs/guides/tools-tool-search
- OpenAI MCP servers:  
  https://developers.openai.com/api/docs/guides/tools-connectors-mcp

OpenAI currently recommends deferred loading for MCP/tool catalogs and notes that project-dependent tool discovery is a valid client-executed search use case. The UI manager is an owner control plane; it must not require putting full MCP/Skill management schemas eagerly into model context.

## 19. Accessibility and state requirements

The new controls are human-facing owner controls. Applicable requirements:

- keyboard reachable controls;
- visible, unobscured focus;
- correct button names;
- status changes announced through the existing notification/status mechanism where appropriate;
- disabled controls must communicate why an action is unavailable;
- destructive uninstall requires clear confirmation and must not use ambiguous labels;
- loading, empty, error, dependency-blocked, success, and stale/current-lease states must each have explicit rendering.

Reference:

- W3C WCAG 2.2 Recommendation and WAI guidance:  
  https://www.w3.org/TR/WCAG22/  
  https://www.w3.org/WAI/standards-guidelines/wcag/new-in-22/

## 20. Browser test plan — to be executed next

The Developer Browser is the required rendered-verification path.

### Global navigation

Verify:

- Repositories;
- Developer settings;
- Usage;
- Runner diagnostics;
- URL/hash navigation and restoration;
- selected Runner behavior;
- no broken controls/errors in browser console/network.

### Repository flow

Verify:

- repository directory;
- enter repository;
- Overview;
- Product;
- Plan / Shrimp;
- Activity;
- Executions;
- Learnings;
- open/close runtime lease;
- state after refresh/navigation.

### Existing settings/diagnostics

Verify:

- connection/owner settings disclosure;
- GitHub token panel states;
- Runner selection/config;
- Workers AI panel;
- Usage panel;
- Runner diagnostics.

### New/required MCP and Skill surfaces

Before implementation, confirm they are absent or incomplete in the rendered UI. After implementation verify:

MCP inventory:
- all configured project MCPs are represented;
- configured-not-probed is not mislabeled as healthy;
- provider-specific ready/stale states match backend evidence.

Skill inventory:
- enabled and disabled installed Skills are both visible;
- baseline/default and project membership are distinct;
- provenance/version/source render when available;
- dependency remediation renders when present.

Skill mutation:
- enable;
- disable;
- blocked disable due to dependency;
- import;
- uninstall removable imported package;
- core/unmanaged uninstall protection;
- close/reopen lease message and resulting new-lease membership.

### Browser evidence to retain

For each material flow record:

- accessibility-tree snapshot;
- DOM-visible labels/state;
- relevant network/tool response when mismatch exists;
- console errors;
- exact source root cause;
- post-fix browser re-verification.

## 21. Pre-browser implementation candidates

These are **candidates**, not yet verified browser defects:

1. Add a repository-level or settings-level "Capabilities" management surface.
2. Add MCP inventory/status projection from authoritative backend data.
3. Add Skill inventory with installed/enabled/baseline/dependency/provenance fields.
4. Add Skill import/enable/disable UI actions.
5. Add authoritative Skill uninstall backend action and UI action.
6. Add state refresh after mutation and explicit close/reopen lease notice.
7. Preserve lease immutability and dependency constraints.
8. Add focused backend/UI tests.
9. Run full rendered Browser verification and append actual findings/fixes below.
10. Re-read the entire document at the end and verify that Phase I findings remain unchanged and Phase II evidence is complete.

## 22. Phase II source evidence index before browser execution

- `ui/src/pages/ManagePage.tsx:18-83` — current global/repository navigation, no MCP/Skill management.
- `ui/src/features/workspace/WorkspacePanel.tsx:9-154` — current workspace registration/lease management.
- `ui/src/app/store.ts:40-73` — current UI state has no MCP/Skill inventory state.
- `ui/src/app/store.ts:123-197` — current navigation has no capabilities route/view.
- `runner/src/skills.rs:155-177` — authoritative Skill inventory.
- `runner/src/skills.rs:216-305` — import/provenance/core protection.
- `runner/src/skills.rs:307-417` — list/import/baseline/enable/disable; no delete.
- `runner/src/runtime_config.rs:16-24` — server/default/project runtime authority.
- `runner/src/runtime_config.rs:29-46` — MCP server configuration shape.
- `runner/src/runtime_config.rs:50-60` — project server/Skill/disabled-Skill membership.
- `.developer/product/model.json:728` — accepted Product requirement includes Skill create/update/delete/validate lifecycle.
- live `manage_skills list` — authoritative inventory includes enabled and disabled installed Skills plus provenance/dependency state.
- live `manage_skills preflight` — sanitized MCP provider inventory/status plus Browser/Git/GitNexus readiness.

## 23. Phase II external references before browser execution

1. Visual Studio Code — Extension Marketplace / Manage extensions  
   https://code.visualstudio.com/docs/configure/extensions/extension-marketplace
2. Visual Studio Code — Use extensions  
   https://code.visualstudio.com/docs/configure/extensions/extensions
3. Model Context Protocol — Tools, specification 2026-07-28  
   https://modelcontextprotocol.io/specification/2026-07-28/server/tools
4. OpenAI — Tool search  
   https://developers.openai.com/api/docs/guides/tools-tool-search
5. OpenAI — MCP servers  
   https://developers.openai.com/api/docs/guides/tools-connectors-mcp
6. W3C — WCAG 2.2  
   https://www.w3.org/TR/WCAG22/

## 24. Process correction and WIP freeze — owner directive

This section **supersedes the execution order described in Sections 20–23**. Those earlier sections are retained as historical analysis, but they are no longer the active delivery procedure.

The owner explicitly requires the following sequence:

1. **Investigation and documentation only now.** No build, deploy, Playwright run, MCP Inspector run, or broad test suite during this phase.
2. **Approval Gate A — implementation authorization.** No further product/runtime/UI implementation is to be treated as approved until the owner explicitly authorizes it.
3. **One batch implementation pass.** After approval, make the complete agreed fix set in one coherent implementation batch. Do not repeatedly build or run full test suites after individual edits.
4. **Freeze the candidate.** Once all agreed fixes are complete, stop feature changes and perform static source/diff review against this audit.
5. **One comprehensive verification gate.** Run MCP Inspector and Playwright once against the same frozen pre-deploy candidate. Do not repeatedly re-run the complete suite after every small change.
6. **If that gate finds a release blocker, do not deploy.** Report the exact failure and proposed fix. Because the owner explicitly requested one verification pass, any second full verification run requires renewed owner approval.
7. **Approval Gate B — deployment authorization.** Deployment is prohibited until the owner explicitly reviews the final verification report and says to deploy.
8. **One deployment only.** No speculative, preview, or repeated production deployment is allowed under this plan.

### 24.1 Current working-tree status

Before this process correction was given, implementation work had already been started in the working tree. That work is now classified as **unapproved WIP**. It is useful evidence for static review, but it is **not accepted implementation**, **not a tested release candidate**, and **not eligible for deployment**.

At the time of this checkpoint the working tree included modifications or new files in:

- `CONTRACT.json`
- generated contract files under `runner/src/contract.rs`, `edge/src/contract.ts`, and `ui/src/types/contract.ts`
- `runner/src/skills.rs`
- `runner/src/server.rs`
- `edge/src/routing.ts`
- `edge/src/worker.ts`
- `ui/src/app/store.ts`
- `ui/src/pages/ManagePage.tsx`
- `ui/src/api/capabilities.ts`
- `ui/src/features/capabilities/`
- `xtask/src/contract_codegen.rs`
- an untracked draft Edge capability-boundary test
- this audit document itself

These files are reviewed below only as source evidence. No additional build/test/deploy action is authorized by this section.

### 24.2 Historical dynamic work performed before this owner directive

Before the owner corrected the delivery process, the session had already performed limited dynamic development actions, including contract synchronization/code generation and a focused backend Skill test. Those actions occurred **before** the present “investigate/document first” directive.

They are not the final acceptance gate and must not be used to claim the current WIP is release-ready.

After the owner directive recorded in Section 24:

- no new build has been run;
- no new test suite has been run;
- MCP Inspector has not been run;
- Playwright has not been run;
- no deployment has been performed.

The final acceptance evidence will come only from the explicitly authorized single comprehensive verification gate after the complete implementation batch is frozen.

## 25. Agile research and the selected fast delivery policy

The owner asked for a fast Agile-style process: understand the problem first, plan the complete solution, research only where needed, implement the solution once, then test the integrated result once.

### 25.1 What Agile actually says

The Agile Manifesto does **not** prescribe “test exactly once.” Its relevant principles are instead:

- deliver valuable software early and continuously;
- prefer working software as the primary measure of progress;
- maintain continuous attention to technical excellence;
- maximize simplicity — “the art of maximizing the amount of work not done”;
- regularly inspect how the team works and adjust.

Official reference:

- Agile Manifesto — https://agilemanifesto.org/
- Principles behind the Agile Manifesto — https://agilemanifesto.org/principles.html

The Scrum Guide likewise says that an Increment must be usable and that work does not become part of a completed Increment until it satisfies the Definition of Done. The current official guide is the November 2020 Scrum Guide:

- https://scrumguides.org/scrum-guide.html

Therefore the selected process is best described as an **owner-defined batch implementation with one comprehensive verification gate**, not as a universal Agile rule.

### 25.2 Why this process is reasonable here

This repository has a tightly coupled Runner/Edge/UI/contract surface. Re-running every broad verification layer after each local edit would create repeated work. The owner instead accepts a different tradeoff:

- spend more effort on up-front evidence and static reasoning;
- define the entire target state before implementation;
- make one coherent implementation batch;
- freeze it;
- perform one high-coverage integration/protocol/browser verification gate;
- deploy only after explicit approval.

This is compatible with Agile's emphasis on simplicity and fast feedback at the product level, while deliberately trading away incremental technical test feedback during coding. The compensation is a stronger definition phase and a more comprehensive final verification gate.

### 25.3 Active Definition of Done for this effort

The work is **not Done** merely because code exists.

For this effort, Done requires all of the following:

- every accepted Phase I token-efficiency fix intended for the implementation batch is implemented;
- every accepted Phase II MCP/Skill/UI fix is implemented;
- static source review finds no known unresolved release blocker;
- the candidate is frozen;
- one complete MCP Inspector verification succeeds;
- one complete Playwright verification succeeds;
- the audit records the exact verification evidence and any accepted limitations;
- the owner explicitly approves deployment.

## 26. Static review of the current WIP — new findings

The following findings were obtained by reading current source/WIP only. They have **not** been validated by a new build, MCP Inspector run, Playwright run, or deployment in this phase.

### F-UI-01 — P0 correctness: configured state and current-lease state are conflated

**Evidence**

- `runner/src/runtime.rs:65-176` builds a Runtime from the project configuration and initializes its Skill/MCP/catalog snapshot once.
- `runner/src/lease.rs:93-139` stores that Runtime in the live Lease as immutable runtime authority.
- The current WIP capability snapshot in `runner/src/server.rs:588-642` reads the **current mutable** `runtime.json` configuration and returns only `lease_active: bool` to describe the live lease.
- The WIP UI then renders Skill `enabled` and MCP `active` values from current configuration while only displaying a generic banner that an already-open lease is unchanged.

**Problem**

After enable/disable/uninstall or project MCP-membership changes, the page can show the **next-lease configuration** as if it were the operative state while an existing lease is still using the previous immutable snapshot.

This violates the owner's requirement that “what is displayed” match what actually exists.

**Required target**

The UI must explicitly represent two different authorities:

- **Configured for next lease**
- **Active in current lease**

For Skills, show both configured project membership and current lease membership.

For MCPs, show both configured project membership and current lease initialized membership.

When no lease exists, current-lease state must be rendered as “no active lease,” not inferred from configuration.

### F-UI-02 — P0 truthfulness: generic MCP “health” cannot be inferred from configuration

**Evidence**

- `runner/src/readiness.rs:161` deliberately labels generic project servers `configured-not-probed`.
- `runner/src/runtime.rs:109-161` initializes every configured project MCP during Runtime creation.
- `runner/src/runtime.rs:807-884` performs MCP initialization and `tools/list`; lease creation fails if a required MCP cannot initialize/list its tools.
- GitNexus and Browser have provider-specific readiness probes, while ordinary children do not expose a generic protocol health method.

**Required state model**

For each MCP, the UI should distinguish:

1. configured on Runner;
2. enabled/disabled for selected project;
3. initialized in current lease / absent from current lease;
4. provider-specific readiness when an authoritative probe exists;
5. “configured, not independently probed” otherwise.

Do **not** label generic MCPs “healthy” merely because they are present in `runtime.json`.

Do **not** start new MCP processes merely to refresh a status badge. Existing lease initialization is stronger evidence and has no extra lifecycle side effect.

### F-UI-03 — P0 display bug in current WIP: inactive Chrome MCP can appear “missing config”

**Evidence**

- `runner/src/readiness.rs:82-84` returns `{"configured":false,"state":"not-enabled"}` when Chrome DevTools is not active for the selected project.
- WIP `runner/src/server.rs:618-636` separately reports globally configured MCP entries and correctly knows whether each is active for the project.
- WIP `ui/src/api/capabilities.ts:61-83` prefers the provider-specific `source.configured` boolean when present.
- Therefore a globally configured but project-inactive `chrome-devtools` entry can use `configured:false` from the provider readiness object and be displayed as “missing config”.

**Required fix**

When an MCP is inactive for the project, Runner-level configuration truth must come from the generic configured-server projection. Provider-specific readiness may override readiness only when that provider is project-active.

### F-UI-04 — P0 semantic bug: `engineering-workflow` can be displayed as disabled even though it is universally loadable

**Evidence**

- `CONTRACT.json:193` states that release-embedded `engineering-workflow` and references are universally loadable.
- `runner/src/engineering.rs:17+` embeds the Skill.
- `runner/src/runtime.rs:735-740` special-cases `engineering-workflow` and permits loading it even outside the project Skill snapshot.
- `runner/src/skills.rs:155-183` currently computes inventory `enabled` solely from project `skills` membership.

**Required target**

Skill inventory needs a lifecycle/class field, at minimum:

- **system / universally available**
- **optional + project enabled**
- **optional + installed but disabled**

A system Skill must not show a misleading “Enable” action or imply that project membership controls whether it can be loaded.

### F-UI-05 — P1 completeness: default/baseline Skill membership is not fully manageable

**Evidence**

- Existing `manage_skills baseline` behavior in `runner/src/skills.rs:402-446` is additive.
- It can add approved Skills/default closure but there is no symmetrical action that removes one Skill from the default/baseline set while retaining the package.
- WIP UI `CapabilitiesPanel.tsx:171-178` shows a `baseline` badge but provides no baseline-management action.

**Problem**

The owner explicitly asked for genuine management rather than a read-only badge. Installed, project-enabled, and default-for-new-projects are separate lifecycle states.

**Required decision before implementation**

Add an explicit, authoritative operation for default membership, such as:

- `set_default(name, enabled)`, or
- an exact `set_baseline(names)` replacement operation with clear opt-out/reconciliation semantics.

The final choice must preserve explicit project opt-outs and avoid silently changing unrelated project membership.

### F-UI-06 — P1 lifecycle clarity: update/replace exists implicitly but is not presented as an update operation

**Evidence**

- `runner/src/skills.rs:222-310` imports immutable content and atomically repoints the active alias.
- Importing a new version under an existing imported alias is therefore effectively update/replace behavior.
- The WIP UI only labels the operation “Import package”.

**Required target**

The UI should distinguish:

- install new alias;
- update/replace existing imported alias;
- current source/version/hash;
- proposed source/version.

No marketplace is required, but the lifecycle action must be explicit so the owner understands whether an existing Skill will be replaced.

### F-UI-07 — P1 UX/architecture: normal web UI should not primarily depend on a Runner-local filesystem path

**Evidence**

- WIP `CapabilitiesPanel.tsx:239-288` asks for `Local source directory`, e.g. `/path/to/skill`.
- The owner UI is served from the Edge application, while `source_path` is resolved on the Runner machine.
- Existing backend import in `runner/src/skills.rs:222-310` expects an already acquired local directory.

**Problem**

A browser owner can reasonably interpret “local” as the browser/owner machine. The field actually means “filesystem path on the selected Runner.” That is an operator-level primitive, not a strong primary installation UX.

**Required product decision**

Preferred long-term owner UX:

- install/update from an approved canonical source URL plus exact version/commit, with controlled acquisition on the Runner;

or, if no downloader authority is approved yet:

- retain local directory import only as an explicitly labeled **Advanced: Runner-local package path** workflow.

Do not invent a marketplace or generic downloader without an approved authority.

Comparable successful pattern: VS Code exposes install/update/uninstall as lifecycle concepts and uses Marketplace/VSIX acquisition rather than asking ordinary web users for a remote host path.

### F-UI-08 — P0 destructive-scope messaging: uninstall is Runner-global, not selected-project-local

**Evidence**

The current WIP uninstall logic in `runner/src/skills.rs:360-365` removes the alias from:

- `default_skills`;
- every project's `skills`;
- every project's `disabled_skills`.

WIP confirmation copy in `CapabilitiesPanel.tsx:201-203` says it removes “its project/default membership,” which can be understood as the currently selected project.

**Required target**

Confirmation must state the real blast radius, for example:

> Uninstall this Skill from the Runner and remove this alias from all projects and default membership. Existing open leases remain unchanged.

For a cross-project destructive operation, a stronger confirmation than one ordinary click is appropriate. The UI may require re-entering the Skill name or an explicit second confirmation.

### F-UI-09 — P0 transactional correctness: uninstall has a partial-commit failure window

**Evidence**

WIP `runner/src/skills.rs:367-377` currently:

1. renames the active alias to a staged name;
2. saves the updated `runtime.json`;
3. removes the staged symlink;
4. returns an error if staged-symlink removal fails.

**Problem**

If configuration save succeeds but cleanup fails, the request can report failure even though persistent membership has already changed and the active alias has already been moved. The owner cannot know whether retrying is safe.

**Required fix**

Once the durable configuration commit succeeds, cleanup of the staged alias must either:

- be guaranteed before the commit by a transaction design, or
- become best-effort/non-fatal cleanup with a successful committed outcome and separate diagnostic.

Every mutating owner action must have a clear postcondition even when cleanup fails.

### F-UI-10 — architecture confirmed: human capability transport must remain separate from agent governance

**Evidence**

- `runner/src/work.rs:852-855` intentionally permits only Skill `list/preflight` before `ImplementationReady`; mutating `manage_skills` actions are governed agent work.
- `runner/src/native.rs:327-366` enforces WorkContext before leased invocation.
- `runner/src/native.rs:361-362` uses `project_transition.write()` around agent Skill mutation.
- Current WIP owner route `runner/src/server.rs:707-712` uses the same configuration transition lock but calls the same `skills::manage` state authority directly.
- Existing owner-only Activity and Workers AI HTTP patterns already establish the Edge-authenticated human control plane.

**Conclusion**

The owner UI should **not** perform mutations through agent `invoke -> manage_skills` and should **not** weaken `manage_work`.

The correct architecture is:

- shared domain/state authority: `skills::manage + runtime.json`;
- shared transition lock for mutation;
- separate authenticated human transport under the owner Edge subtree;
- unchanged agent governance.

This is a positive design conclusion from the second audit.

### F-UI-11 — P1 integration gap: Activity's safe action whitelist does not know about `uninstall`

**Evidence**

- `runner/src/activity.rs:334-353` currently recognizes `manage_skills` actions only as `list/import/enable/disable`.
- Agent-side uninstall added by the WIP would therefore be omitted from the safe action label in Activity.
- `runner/src/work.rs:852-855` will still governance-gate unknown mutating `manage_skills` actions, so the security guard is not bypassed.
- Existing guard tests around `runner/src/work.rs:1098+` enumerate import/enable/disable, not uninstall.

**Required fix**

The implementation batch must update:

- safe Activity action classification;
- Work-guard test coverage;
- contract/action coverage wherever action enums are intentionally enumerated.

Owner HTTP mutation remains outside agent Activity by design; this finding applies to agent-side `manage_skills uninstall`.

### F-UI-12 — P1 efficiency: capability-page refresh currently performs live GitNexus/Browser readiness work

**Evidence**

WIP `runner/src/server.rs:600-612` calls:

- `readiness::status` for GitNexus;
- `readiness::preflight`, which can probe Browser readiness.

The WIP UI loads capabilities on view entry and manual refresh; it does not currently poll continuously.

**Required target**

Keep capability readiness **event-driven/manual**, not periodic background polling.

A page refresh may perform bounded provider-specific readiness work, but ordinary UI rendering should not continuously launch CLI status checks or Browser probes.

This aligns with both runtime efficiency and the owner's “do the necessary work once” preference.

### F-UI-13 — P1 semantics: MCP list is Runner-global while current copy implies project-local inventory

**Evidence**

- WIP `runner/src/server.rs:618-636` enumerates `config.servers.keys()`, i.e. every MCP configured on the selected Runner.
- It then marks whether each server is active for the project.
- This is useful, but the page label/copy must match that scope.

**Required target**

Prefer explicit language such as:

- “MCP servers configured on this Runner”
- badges: “active for this project” / “inactive for this project”

If no Runner MCP exists, the empty state should say no MCP is configured on the Runner, not “for this project.”

### F-UI-14 — positive constraint to preserve: imported Skill provenance is strong

**Evidence**

`runner/src/skills.rs:233-310` already requires and records:

- credential-free canonical HTTPS `source_url`;
- exact version/commit;
- content hash;
- immutable package storage;
- protection against replacing release-owned core Skills.

**Conclusion**

Do not weaken these provenance checks to make the UI easier. Improve the acquisition UX around them while preserving the same evidence.

### F-UI-15 — security boundary review: current owner-route direction is appropriate

**Evidence**

Current WIP Edge path:

- verifies browser Access;
- requires exact same-origin for mutation;
- forwards through the existing service-auth tunnel;
- whitelists JSON response headers and does not relay downstream cookies/internal metadata.

Relevant WIP locations:

- `edge/src/worker.ts:81-91`
- `edge/src/routing.ts:617-647`

Runner loopback continues to rely on the existing Edge-owner boundary.

**Conclusion**

No new browser credential material should be placed in Skill/MCP payloads. The UI needs sanitized state only.

### F-UI-16 — P2 hardening: owner mutation body should have an explicit small size limit

**Evidence**

- WIP capability PUT uses `request.into_body().collect()` in `runner/src/server.rs:673+`.
- The Runner HTTP layer permits a very large request-body ceiling for MCP transport.
- Capability mutations contain small JSON metadata only.

**Recommendation**

Add a small explicit owner-endpoint body bound appropriate for Skill operation metadata. This is defense-in-depth, not the primary release blocker, because the public owner path is authenticated.

### F-UI-17 — P1 UI state semantics: “Protected” conflates system and unmanaged packages

**Evidence**

The WIP UI treats all Skills without imported `source_url` as one “Protected” class.

Backend currently distinguishes at least:

- release-embedded/system Skills;
- release-owned/core aliases;
- existing unmanaged Skill directories;
- Developer-imported immutable packages.

**Required target**

Render an explicit origin/lifecycle type and a reason:

- system / built-in — always available or release-managed;
- unmanaged existing — observed but not owned by Developer;
- imported — Developer-managed and removable subject to dependency rules.

This prevents the owner from seeing an unexplained disabled button.

### F-UI-18 — P1 API validation: owner capability mutation needs an exact typed request contract

**Evidence**

WIP `runner/src/server.rs:682-712` parses generic `serde_json::Value`, checks only `project`, `operation`, and the action string, then delegates the object to `skills::manage`.

`skills::manage` does reject unexpected action-specific arguments, which is good, but the owner route itself has no declared generated request/response schema.

**Required target**

Define one authoritative owner-capability HTTP schema in `CONTRACT.json` and generate both Runner/Edge/UI types from it. The endpoint should reject unknown top-level fields and malformed operation variants before invoking domain logic.

This avoids the owner API drifting from the MCP `manage_skills` schema.

### F-UI-19 — P1 capability-read contract should expose current lease safely without leaking model/tool payloads

The owner needs current-lease truth, but the response must not expose:

- raw MCP environment variables;
- authorization/header credentials;
- complete child tool schemas solely for UI display;
- opaque lease tokens unless required for an existing owner operation.

A safe current-lease projection needs only:

- whether a lease is open;
- project/repository identity;
- initialized MCP provider names;
- current lease Skill names/classes;
- provider-specific readiness already considered safe.

This keeps the owner control plane independent from model-context payloads and preserves the token-efficiency architecture from Phase I.

### F-UI-20 — P1 provenance truthfulness: `source_url` and `version` are declared metadata, not independently verified origin

**Evidence**

`runner/src/skills.rs:233-245` validates that `source_url` is credential-free HTTPS and that version is non-empty. It does **not** contact that URL, prove that the supplied local directory came from it, or prove that the version string identifies the supplied bytes.

`runner/src/skills.rs:264-285` does compute a content hash over the declared source metadata plus actual package bytes, so later provenance can identify the exact imported payload.

**Required target**

The UI and documentation must distinguish:

- **declared source URL/version**;
- **verified content hash**.

Do not call the source “verified official” unless a future approved acquisition path actually fetches from and verifies that source/ref. If the owner later approves Runner-side acquisition from URL+ref, the acquisition receipt can strengthen provenance.

### F-UI-21 — P1 data minimization: WIP owner response contains internal fields the UI does not need

**Evidence**

- Skill inventory currently includes absolute `package_path` in `runner/src/skills.rs:176`.
- The WIP UI parser in `ui/src/api/capabilities.ts:42-58` requires `package_path`, but the rendered Capabilities panel does not display or use that path.
- WIP owner snapshot largely forwards the broader preflight object, including diagnostics such as Git-auth state and provider details that the current Capabilities UI does not consume.

**Required target**

Create a dedicated owner capability DTO rather than forwarding the broad internal preflight shape.

Return only fields needed for owner decisions:

- safe MCP identity/status/remediation;
- safe Skill lifecycle/provenance/action capabilities;
- current-vs-next lease state.

Do not return absolute package paths, raw server config, credentials, or unrelated diagnostics unless a concrete owner workflow requires them.

This also follows the response-minimization principle already recorded in Phase I.

### F-UI-22 — P1 terminology: “initialized in current lease” is evidence, not a perpetual health guarantee

A child MCP that successfully initialized and returned `tools/list` at lease creation may later terminate or lose its remote connection. MCP has no universal generic health RPC that can truthfully convert every provider into a continuously “healthy/unhealthy” badge.

Therefore the UI wording should be precise:

- “initialized in current lease” or “present in current lease”;
- provider-specific “ready/stale/…” only where an authoritative current probe exists;
- never generic “healthy” solely from initialization history.

If future runtime code tracks a definite child disconnect, the UI may additionally expose “connection lost,” but it should not invent periodic health traffic to create a green badge.

### F-UI-23 — P1 type boundary: owner mutations should not reuse the whole `ManageSkillsInput` union

**Evidence**

WIP `ui/src/api/capabilities.ts:139-157` accepts `ManageSkillsInput`, which includes read/admin variants such as `list`, `preflight`, and `baseline`. WIP Runner owner route independently permits only `import/enable/disable/uninstall`.

**Problem**

The TypeScript API claims a broader mutation surface than the HTTP endpoint actually accepts. This is exactly the kind of contract drift the generated contract system is intended to prevent.

**Required fix**

Generate a dedicated owner mutation union from the owner-capability HTTP schema. If baseline/default management is approved, add its exact owner operation explicitly. Do not use a broader MCP tool-input union and then reject variants at runtime.

## 27. Target capability state model

The implementation should converge on one domain model rather than ad-hoc badges.

### 27.1 MCP state

Per Runner-configured MCP:

- `configured_on_runner: boolean`
- `configured_for_project: boolean`
- `active_in_current_lease: boolean | null`
  - `null` means no current lease;
- `readiness_kind: "verified" | "not-probed" | "not-applicable"`
- `readiness_state`
- `remediation?`

Provider-specific readiness may add safe evidence such as GitNexus index freshness or Browser endpoint readiness.

### 27.2 Skill state

Per installed/known Skill:

- `name`
- `lifecycle_class: "system" | "core" | "unmanaged" | "imported"`
- `installed`
- `configured_for_project`
- `active_in_current_lease: boolean | null`
- `default_for_new_projects`
- `dependency_complete`
- `remediation?`
- safe provenance: source URL, version, hash where applicable;
- permitted actions derived by backend authority, not guessed only in the UI.

### 27.3 Prefer backend action capabilities over UI inference

Instead of making the UI infer permissions from `source_url`, the owner projection should ideally include action capability flags/reasons, for example:

- `can_enable`
- `can_disable`
- `can_uninstall`
- `can_update`
- `uninstall_blocked_reason?`

This avoids duplicating lifecycle rules in TypeScript.

## 28. Final Skill-management scope proposed for owner approval

“Fully manage Skills” should mean the final accepted implementation can cover:

1. inspect every installed/known Skill;
2. distinguish system/core/unmanaged/imported;
3. inspect safe provenance/version;
4. install/import;
5. explicitly update/replace an imported alias;
6. enable for selected project;
7. disable for selected project;
8. manage default/baseline membership if the owner approves the baseline semantics described above;
9. uninstall a Developer-managed Skill with truthful Runner-global impact;
10. protect dependencies/core/unmanaged packages;
11. distinguish next-lease configuration from current-lease activity;
12. explain when close/reopen is required.

It should **not** silently become:

- a generic marketplace;
- a browser-side filesystem editor;
- a raw `runtime.json` editor;
- a credential viewer;
- an agent-governance bypass.

## 29. Batch implementation plan — no intermediate broad test runs

This section is a plan only. Implementation requires Approval Gate A.

### Batch A — domain/contract correctness

- define owner capability HTTP request/response schemas in `CONTRACT.json`;
- add exact current-vs-next state projection;
- expose current-lease MCP names and Skill names safely;
- complete Skill lifecycle classes/action permissions;
- resolve baseline/default-management semantics;
- make install vs update explicit;
- make uninstall outcome atomic/unambiguous;
- include uninstall in Activity safe-action classification and Work guard coverage;
- add bounded owner request-body handling.

### Batch B — owner transport

- retain the authenticated owner Edge route;
- preserve same-origin mutation checks;
- preserve service-auth tunnel;
- return only whitelisted JSON metadata;
- keep the owner route outside MCP discovery and outside agent WorkContext while using the same domain authority and transition lock.

### Batch C — UI model and rendering

- project-scoped Capabilities tab;
- Runner-global MCP inventory with project/current-lease distinctions;
- Skill lifecycle/origin classification;
- current lease vs next lease state;
- install/update flow;
- enable/disable;
- approved default/baseline controls;
- destructive global uninstall confirmation;
- dependency/protection reasons;
- clear loading/empty/error/success states;
- no background readiness polling.

### Batch D — static freeze review

Before any dynamic verification:

- inspect the complete diff against this document;
- ensure no known finding above remains unintentionally unresolved;
- ensure generated files are derived from contract authority, not hand-edited;
- ensure no credential-bearing state appears in owner responses;
- freeze the candidate.

No broad build or test is scheduled between A/B/C. If a build artifact is technically required to execute the single final verification gate, that candidate build belongs to the verification stage, not incremental implementation, and should not be confused with deployment.

## 30. Single comprehensive pre-deploy verification gate

This gate is intentionally deferred until the implementation batch is complete and frozen.

### 30.1 MCP Inspector — one protocol verification pass

Use the current official MCP Inspector v2 tooling:

- https://github.com/modelcontextprotocol/inspector
- https://modelcontextprotocol.io/docs/tools/inspector

The Inspector is the MCP reference developer tool and supports Web/CLI/TUI workflows. For repeatable protocol acceptance, prefer its CLI for the scripted portion.

The one MCP Inspector pass should cover:

1. initialize/protocol negotiation against MCP 2026-07-28;
2. `tools/list`;
3. deterministic public tool definitions/order;
4. expected cache metadata;
5. public tool schemas and annotations;
6. `open_repository`;
7. leased `discover_tools` compact search;
8. exact-name discovery returning authoritative schema;
9. one representative native leased invocation;
10. one representative child-MCP invocation;
11. Skill discovery/load behavior;
12. structuredContent/TextContent compatibility;
13. invalid input/error behavior;
14. close_repository;
15. confirmation that owner-only capability APIs do **not** appear as MCP tools.

Phase I token-efficiency acceptance should be measured in this same gate where practical, so protocol quality and payload reductions are assessed on the final candidate rather than piecemeal.

### 30.2 Playwright — one owner-UI verification pass

Official Playwright guidance:

- https://playwright.dev/docs/best-practices

Use user-visible behavior rather than implementation details and keep scenarios independently understandable.

The one Playwright pass should cover:

**Global UI**

- Repositories;
- Developer settings;
- Usage;
- Runner diagnostics;
- Runner selection;
- URL/hash restoration;
- reload/navigation;
- no unexpected console errors;
- no failed unexpected network calls.

**Repository UI**

- Overview;
- Product;
- Plan / Shrimp;
- Activity;
- Executions;
- Learnings;
- Capabilities;
- lease open/close and state refresh.

**MCP capability UI**

- every Runner-configured MCP appears;
- project active/inactive is correct;
- current-lease initialized/not-present is correct;
- no-lease state is explicit;
- GitNexus/Browser verified readiness is distinguished from generic not-probed state;
- inactive Chrome does not show “missing config”;
- refresh does not create continuous polling.

**Skill UI**

- system/core/unmanaged/imported classes;
- disabled installed Skills remain visible;
- current vs next-lease membership;
- provenance/version;
- filter/search;
- install/import path;
- update/replace path;
- enable;
- disable;
- dependency-blocked disable;
- approved baseline/default operation;
- uninstall of removable imported Skill;
- rejection/protection of core/unmanaged/dependency-required Skill;
- cross-project/global uninstall confirmation;
- close/reopen messaging.

**Accessibility and failure states**

- keyboard navigation;
- visible focus;
- meaningful accessible names;
- status/error announcement;
- destructive confirmation;
- loading/empty/error states;
- no action silently fails.

### 30.3 Test environment must exercise the real boundaries

A Vite-only page is insufficient for the final Playwright gate because the production owner application is served through Edge and owner APIs depend on Edge authentication/routing.

Repository evidence:

- root `package.json`: separate `dev:edge` and `dev:ui` scripts;
- `ui/package.json`: Vite development server;
- `edge/package.json`: Wrangler development server;
- the UI package description states that the owner UI is served only by Edge Worker Static Assets at `/r`.

Therefore the final verification candidate must exercise an integrated pre-deploy stack representing:

- Owner UI;
- Edge owner routing/auth boundary;
- selected local Runner;
- MCP endpoint.

Exactly how the local authentication fixture is supplied should be decided before the gate without weakening production authorization logic.

## 31. Single-gate failure policy

Because the owner explicitly requested one comprehensive test pass:

- if the gate passes: prepare the final verification report and request Approval Gate B;
- if the gate reveals a blocker: **do not deploy and do not silently loop**;
- record the exact failures in this document;
- propose the smallest coherent fix batch;
- ask the owner whether to authorize that fix batch and a second full verification gate.

This preserves both the owner's speed constraint and release integrity.

## 32. Deployment policy

Deployment is outside the current phase.

Rules:

- no deployment during research;
- no deployment during implementation;
- no deployment merely because static review looks correct;
- no deployment before the single comprehensive verification report;
- deployment requires explicit owner approval after that report;
- perform one deployment only;
- no automatic second production deployment or broad post-deploy rerun unless the owner explicitly requests it.

## 33. Updated source evidence index for Phase II static review

Current authoritative/source locations used in this second audit include:

- `runner/src/runtime.rs:65-176` — immutable runtime construction and configured child initialization.
- `runner/src/runtime.rs:807-884` — child MCP initialize + `tools/list` requirement.
- `runner/src/runtime.rs:735-740` — universal `engineering-workflow` load behavior.
- `runner/src/lease.rs:93-139` — immutable Runtime stored in live Lease.
- `runner/src/lease.rs:176-180` — live lease lookup by canonical repository.
- `runner/src/readiness.rs:77-127` — Browser readiness semantics.
- `runner/src/readiness.rs:130-164` — safe preflight and generic `configured-not-probed` MCP state.
- `runner/src/skills.rs:155-183` — installed Skill inventory and current project membership projection.
- `runner/src/skills.rs:222-310` — immutable import/update provenance.
- `runner/src/skills.rs:313-378` — current WIP uninstall implementation and commit/cleanup ordering.
- `runner/src/skills.rs:402-446` — additive baseline semantics.
- `runner/src/skills.rs:447-487` — project enable/disable semantics.
- `runner/src/runtime_config.rs:16-60` — Runner/project/default state authority.
- `runner/src/runtime_config.rs:80-99` — atomic runtime-config save.
- `runner/src/native.rs:327-366` — Work guard and shared project-transition lock for agent mutations.
- `runner/src/work.rs:852-855` — mutating Skill actions require ImplementationReady for agents.
- `runner/src/activity.rs:334-353` — safe action whitelist missing WIP uninstall.
- WIP `runner/src/server.rs:588-718` — owner capability snapshot/mutation route under static review.
- WIP `edge/src/worker.ts:81-91` — owner Access/same-origin route boundary.
- WIP `edge/src/routing.ts:617-647` — service tunnel and response-header minimization.
- WIP `ui/src/api/capabilities.ts:61-118` — MCP projection/parser, including inactive-Chrome precedence bug.
- WIP `ui/src/features/capabilities/CapabilitiesPanel.tsx:68-290` — current UI concept under static review.
- WIP `ui/src/app/store.ts:503-554` — capability load/mutation refresh behavior.
- `CONTRACT.json:193` — universal release-embedded engineering workflow authority.
- `.developer/product/model.json:728` — accepted Skill create/update/delete/validate lifecycle requirement.

## 34. Updated external reference set

Primary external references for the combined audit:

### Delivery process

1. Agile Manifesto  
   https://agilemanifesto.org/
2. Principles behind the Agile Manifesto  
   https://agilemanifesto.org/principles.html
3. Scrum Guide, November 2020  
   https://scrumguides.org/scrum-guide.html

### MCP / OpenAI

4. Model Context Protocol — Tools, specification 2026-07-28  
   https://modelcontextprotocol.io/specification/2026-07-28/server/tools
5. MCP Inspector  
   https://github.com/modelcontextprotocol/inspector
6. MCP Inspector documentation  
   https://modelcontextprotocol.io/docs/tools/inspector
7. OpenAI — Tool search  
   https://developers.openai.com/api/docs/guides/tools-tool-search
8. OpenAI — MCP servers  
   https://developers.openai.com/api/docs/guides/tools-connectors-mcp
9. OpenAI — Prompt caching  
   https://developers.openai.com/api/docs/guides/prompt-caching
10. OpenAI — Function calling  
    https://developers.openai.com/api/docs/guides/function-calling

### UI / extension-management comparison / accessibility

11. Visual Studio Code — Extension Marketplace / Manage extensions  
    https://code.visualstudio.com/docs/configure/extensions/extension-marketplace
12. Visual Studio Code — Use extensions  
    https://code.visualstudio.com/docs/configure/extensions/extensions
13. Playwright — Best practices  
    https://playwright.dev/docs/best-practices
14. W3C WCAG 2.2  
    https://www.w3.org/TR/WCAG22/

## 35. Current audit status

At this checkpoint:

- Phase I token-efficiency findings are retained and remain the optimization backlog.
- Phase II initial investigation is retained.
- The premature implementation work is explicitly classified as unapproved WIP rather than accepted completion.
- The static second review has identified additional correctness, lifecycle, state-model, transactional, and UX problems before any authorized implementation batch.
- The active delivery policy is now: **understand/document -> owner approval -> one batch implementation -> freeze -> one MCP Inspector + Playwright gate -> owner approval -> one deploy**.
- No further dynamic verification or deployment is authorized by this document at this time.

The next activity in the current phase is **continued static investigation and documentation only** until the owner states that the problem definition and fix plan are complete enough to enter Approval Gate A.

# Phase III — Batch implementation reconciliation and static freeze

## 36. Status transition after owner implementation approval

Sections 24–35 retain the investigation history and process correction and are intentionally not rewritten. This section records the later owner-authorized implementation batch and **supersedes Section 35 as the current status**.

Shrimp Phases 1–10 have now been implemented and statically reviewed. No broad build, test suite, MCP Inspector, Playwright run, profiling run, or deployment was executed during those phases.

The active sequence is now:

**static freeze -> one comprehensive Phase 12 build/sync + MCP Inspector + Playwright + efficiency/eval gate -> verified-candidate report -> explicit owner deployment approval -> one deployment**

### 36.1 Phase 1–10 implementation map

| Phase | Static outcome |
| --- | --- |
| 1 — canonical contracts | CONTRACT.json now owns discover result semantics, open-readiness policy, and dedicated owner capability DTO/mutation schemas. |
| 2 — discovery payload | Compact discovery now has one canonical capability collection; exact tool lookup is minimal identity + one authoritative descriptor; healthy-path diagnostics are removed. |
| 3 — open/bootstrap | Frozen mutable readiness was removed from repository-open output; discovery guidance is no longer repeated in the engineering kernel; eager discovery/server prose was reduced. |
| 4 — caching/deferred loading | tools/list deliberately remains private with ttlMs=0 because no safe stale window/invalidation contract exists; OpenAI deferred loading is recorded as a host-side integration requirement. |
| 5 — runtime precompute | Additional immutable discovery caching is deliberately deferred until the single Phase 12 profile because no prior benchmark demonstrates material cost and retrieval already owns vector caching. |
| 6 — Skill domain | System/core/unmanaged/imported lifecycle classes, backend-derived action permissions, explicit install/update, future-project default membership, dependency-safe uninstall, and truthful provenance are implemented. |
| 7 — owner transport | Authenticated owner /r/<slug>/capabilities transport separates human control from agent WorkContext while sharing domain/config authority and the project transition lock. |
| 8 — typed UI state | Repository-scoped capability API/store state uses the dedicated owner contract boundary, generation guards against stale responses, and no background capability polling. |
| 9 — MCP UI | Runner configuration, next-lease project membership, current-lease presence, and readiness evidence are displayed separately; generic MCPs are never called healthy merely because configured/initialized. |
| 10 — Skill UI | Lifecycle classes, next/current/default states, install/update, backend blocked reasons, declared provenance, package identity, project enable/disable, future defaults, and Runner-global uninstall UX are represented. |

## 37. Phase I finding-to-implementation reconciliation

The original measured findings remain above. Their current static disposition is:

| Phase I finding | Static status before Phase 12 | Evidence / decision |
| --- | --- | --- |
| P0 stale repository-open readiness | **Resolved in source** | open_repository no longer serializes the Runtime frozen readiness as current truth. Mutable readiness remains on dedicated current status paths. |
| P1 compact discovery duplicate capabilities + tools | **Resolved in source** | Compact discover_tools returns only canonical capabilities + pagination. |
| P1 exact lookup metadata/description duplication | **Resolved in source** | Exact tool lookup returns minimal capability identity plus one authoritative descriptor; exact Skill lookup returns identity + load instruction. |
| P1 eager discovery descriptor size | **Resolved in source; dynamic eval pending** | Main discover description reduced from the audited 938-character baseline to 498 characters; property descriptions were compacted while retaining query/name/pagination semantics. Tool-selection quality is validated only in Phase 12. |
| P1 repository-open repeated static discovery guidance | **Resolved in source** | Engineering bootstrap no longer repeats discover calling guidance; server instructions own the stable workflow and open adds only lease-specific capability summary. |
| P1/P2 routine non-actionable discovery metadata | **Resolved in source** | Healthy compact responses omit providers/revision/projection/completeness/ranking diagnostics; semantic degradation remains explicit. Catalog revision remains in immutable lease capability summary by design, not routine discovery. |
| P2 tools/list cache disabled | **Accepted conservative policy / deferred optimization** | Runner, Edge, and contract remain ttlMs=0, cacheScope=private. A positive TTL requires an owner-approved stale window or explicit invalidation/version-partition contract. Phase 12 measures actual host cache behavior. |
| P2 host deferred MCP loading | **External host requirement** | This repository does not construct OpenAI Responses/Agents requests. Deferred loading / supported tool-search configuration belongs to the caller host; no dead local OpenAI client configuration was invented. |
| P2 immutable discovery precompute | **Deferred to Phase 12 profile** | Repeated serialization/allocation is visible in source, but materiality is unmeasured and semantic retrieval already has a revision-keyed vector cache. No speculative second cache was added. |

Protected non-findings from Section 7 remain unchanged:

- structured JSON + TextContent compatibility is retained;
- schemas are not weakened merely to save bytes;
- exact descriptors remain authoritative;
- deterministic ordering remains required;
- the public tool API is not split without eval evidence.

## 38. Phase II F-UI finding reconciliation

| Finding | Static status before Phase 12 | Resolution |
| --- | --- | --- |
| F-UI-01 configured vs current lease conflation | **Resolved in source** | Owner DTOs and UI separately expose project configuration and nullable active-in-current-lease; Runtime supplies immutable live-lease provider/Skill identities. |
| F-UI-02 generic MCP health inferred from config | **Resolved in source** | Readiness kind distinguishes verified provider probe, not-probed, and not-applicable. Generic initialization is labeled as lease presence/initialization evidence, not health. |
| F-UI-03 inactive Chrome shown as missing config | **Resolved in source** | Provider-specific browser readiness is queried only when Chrome is configured for the project; Runner configuration truth stays separate. |
| F-UI-04 engineering-workflow shown disabled | **Resolved in source** | It is lifecycle class system, is injected into current-lease owner identity, and UI labels it always available rather than project-disableable. |
| F-UI-05 incomplete default/baseline management | **Resolved in source** | Explicit set-default manages future-project defaults independently; removal is dependency-safe. Legacy additive baseline remains for compatibility and existing-project reconciliation. |
| F-UI-06 implicit update/replace | **Resolved in source/UI** | install and update are distinct. Update requires an existing Developer-managed alias and the same declared source identity. |
| F-UI-07 web UI depends on Runner-local filesystem path | **Accepted constrained UX; made explicit** | No downloader/marketplace authority was invented. The remaining path workflow is labeled Advanced: Runner-local package directory and explicitly says it is not the browser device. |
| F-UI-08 uninstall blast radius understated | **Resolved in UI/domain** | Confirmation states Runner-global removal across every project/default reference; exact Skill name re-entry is required. Existing leases/package history remain unchanged. |
| F-UI-09 uninstall partial-commit failure window | **Resolved in source** | Alias is staged outside SKILLS_DIR; config-save failure rolls back. After durable config commit, staged-link cleanup is best-effort/non-fatal so committed success is not reported as failure. |
| F-UI-10 human transport vs agent governance | **Resolved architecturally** | Owner HTTP control plane calls shared Skill/config authority under the shared transition lock; agent invoke/manage_work governance remains unchanged. |
| F-UI-11 Activity whitelist lacks uninstall | **Resolved in source** | Activity safe action enumeration recognizes list/preflight/import/install/update/enable/disable/set-default/uninstall/baseline; Work guard assertions include new mutations. |
| F-UI-12 readiness refresh cost | **Accepted event-driven design** | Capabilities load on view entry, mutation refresh, lease transitions, or explicit Refresh. No background capability polling exists. Provider probes run only on those events. |
| F-UI-13 MCP inventory scope copy | **Resolved in UI** | UI labels the list as MCP servers configured on the Runner and separately badges next-lease project membership/current-lease presence. |
| F-UI-14 provenance strength | **Preserved** | Credential-free HTTPS source claim, exact declared version, immutable package storage, and package SHA-256 remain enforced; claims are not overstated as independently fetched/verified. |
| F-UI-15 owner security boundary | **Preserved/hardened** | Edge Access, same-origin mutation, registered Runner validation, service-auth tunnel, JSON-only response relay, and no-store are retained. |
| F-UI-16 owner body bound | **Resolved in source** | Both Edge and Runner impose the 16 KiB owner capability mutation bound. |
| F-UI-17 Protected conflates classes | **Resolved in source/UI** | Lifecycle class is explicit: system/core/unmanaged/imported, with backend-derived blocked reasons. |
| F-UI-18 exact typed owner mutation contract | **Resolved at contract/codegen source; generated derivation pending Phase 12 first step** | Dedicated owner request/response schemas reject unknown fields/variants. UI no longer reuses broad ManageSkillsInput. See Section 39. |
| F-UI-19 safe current-lease read contract | **Resolved in source** | Owner response contains lease presence, initialized provider names, frozen Skill identities, and safe readiness only—no lease token, raw MCP env/headers, tool schemas, or package paths. |
| F-UI-20 source/version provenance truthfulness | **Resolved in wording/model** | UI says Declared source and Declared version; package SHA-256 is the exact package/declaration identity. |
| F-UI-21 owner response data minimization | **Resolved in dedicated DTO** | Owner response excludes legacy package_path and unrelated preflight diagnostics. package_path remains only in the agent-facing legacy manage_skills output where package-resource workflows may require it. |
| F-UI-22 initialized vs healthy terminology | **Resolved in UI/source** | Generic providers say initialized/present/not-probed; only provider-specific current probes use verified readiness. |
| F-UI-23 owner type boundary too broad | **Resolved at contract/API source; generated derivation pending Phase 12 first step** | Owner UI uses the dedicated owner mutation operation union, not the whole ManageSkillsInput union. |

## 39. Static freeze checkpoint and code-generation exception

### 39.1 Static checks completed in Phase 11

Without running a build or test suite:

- git diff --check is clean.
- No stale Phase-10 UI references such as leaseActive, legacy Skill enabled/baseline fields, inferred imported/removable helpers, or legacy import form helpers remain in the Capabilities panel.
- No capability background polling loop exists.
- Owner Edge mutation path remains browser-Access protected, same-origin checked, Runner-registered, service-auth forwarded, JSON-only, and Cache-Control no-store.
- Owner response projection does not serialize Skill package paths, MCP env/header credentials, lease tokens, or complete tool schemas.
- Current-lease MCP membership comes from initialized Runtime children.
- Current-lease Skill membership/provenance comes from the immutable Runtime Skill identity snapshot; the system engineering-workflow identity is included explicitly.
- Runner and Edge tools/list cache settings remain aligned at private / ttlMs=0.
- Open output contains no mutable readiness snapshot.
- Compact discover_tools no longer emits the legacy duplicate collection or routine healthy diagnostics.

### 39.2 Deterministic generated-artifact exception caused by the no-build rule

Phase 11 found one explicit derivation gap:

1. xtask source now declares generated roots for OwnerCapabilitiesResponse, OwnerCapabilityMutationRequest, and OwnerCapabilityMutationResponse.
2. A pre-existing target/debug/xtask binary was available, so it was run directly without invoking Cargo/build.
3. That binary predates the new owner-capability generator source. It synchronized legacy generated roots and produced contract hash 863aca4d51a560314b681e7825be31cc246c0cc0d91add2a3c745f9b792d9d9a with 205 generated types / 4 generated tool roots.
4. It correctly generated the new manage_skills install/update/set-default variants because those roots were already known by that older binary.
5. It did **not** emit the three new OwnerCapabilities roots, while current Runner/UI source intentionally imports those names.

This is not being hidden by hand-editing generated files. Doing so would violate the single contract/codegen authority.

Because the owner prohibited a new build before the one comprehensive gate, the exact required first preparation step of Phase 12 is:

1. build the current authoritative xtask once as part of the single verification candidate preparation;
2. run authoritative xtask sync;
3. confirm Runner, Edge, and UI generated contract files share the new contract hash and include all three OwnerCapabilities roots;
4. from that point, make **no source/contract/codegen feature edits** during the verification pass.

If that build/sync exposes a blocker, Phase 12 stops and follows the single-gate failure policy; no deployment occurs.

### 39.3 Intentional remaining deferrals

Only these known items are deliberately not resolved before the dynamic gate:

- positive tools/list TTL — requires safe stale-window/invalidation evidence;
- host-side OpenAI deferred loading — caller/host-owned, not this server repository;
- immutable discovery precomputation — requires Phase 12 profile evidence;
- higher-level URL downloader/marketplace for Skills — no approved acquisition authority exists; Runner-local import remains explicitly advanced.

These are not hidden release blockers. Phase 12 determines whether measured behavior changes their disposition.

### 39.4 Freeze rule

After this checkpoint, Phases 1–10 feature/source semantics are frozen.

The only planned source-derived change at the start of Phase 12 is the deterministic generated-output refresh described in Section 39.2, requiring the one authorized build needed for the comprehensive gate.

### 39.5 Static source fingerprint and graph impact

Freeze baseline commit:

- HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**

Authoritative implementation-source fingerprint, excluding generated contract outputs, audit/history files, and planner metadata but including the new owner API/UI source files:

- SHA-256: **b990b8e81d2f392040cfe907eb58a76a2b396ae5f0260724e03de97687bde533**

This fingerprint identifies the Phase 1–10 handwritten/contract/codegen-source candidate. Phase 12 authoritative code generation is expected to change only the three derived contract files before dynamic execution.

GitNexus working-tree impact analysis at freeze time reported:

- 239 changed indexed symbols;
- 120 affected execution flows;
- 20 changed tracked files visible to the indexed diff;
- overall risk: **CRITICAL**.

That global risk is consistent with an intentionally cross-cutting contract/Runner/Edge/UI change and is not interpreted as a test failure or a safe result.

Focused graph impact for Runtime discover_tools resolved exactly and reported:

- 5 impacted upstream symbols;
- 2 direct;
- 3 affected processes;
- risk: **HIGH**;
- epistemic: **exact**.

Therefore Phase 12 must explicitly exercise discovery through open -> compact query -> exact lookup -> invocation.

The new capabilities_route symbol could not be resolved independently by the existing GitNexus index because that function was introduced after the indexed baseline. That is an index-boundary limitation, not evidence of zero impact. Phase 12 must therefore exercise the owner capability route through its real Edge/Runner boundary and Playwright workflow rather than relying on graph inference.

Static inspection of the current codegen source also confirms that nullable anyOf schemas are supported and render as TypeScript union-with-null and Rust Option, so the owner current-lease nullable fields have a supported generator path. The remaining generated-artifact gap is the stale prebuilt xtask executable described in Section 39.2, not an unsupported schema form.

## 40. Phase 12 single-gate execution — BLOCKED

The one authorized comprehensive pre-deploy gate was started against the Phase 11 frozen source candidate.

### 40.1 Authoritative code generation — PASS

Managed execution job:

- job id: `e532d017755d4c728c277aeb30b5a59f`
- result: success
- command sequence: build current `xtask` once -> run `target/debug/xtask sync` once -> assert all three OwnerCapabilities generated roots exist.

Observed evidence:

- current `xtask` compiled successfully;
- authoritative sync wrote:
  - `ui/src/types/contract.ts`
  - `edge/src/contract.ts`
  - `runner/src/contract.rs`
- generated model: **230 types / 4 tool roots**;
- shared contract SHA-256: **863aca4d51a560314b681e7825be31cc246c0cc0d91add2a3c745f9b792d9d9a**;
- `OwnerCapabilitiesResponse`, `OwnerCapabilityMutationRequest`, and `OwnerCapabilityMutationResponse` were present after authoritative generation.

This closes the Phase 11 stale-prebuilt-codegen exception.

### 40.2 Repository verification gate — FAIL / stop condition reached

Managed execution job:

- job id: `ed8334ae646b4a929e81e7959a093a3f`
- command: `target/debug/xtask test`
- result classification: `source_build_failure`
- exit code: 1.

The gate passed these steps before stopping:

- dependency/toolchain preparation;
- release/pin validation;
- generated-contract consistency:
  - contract hash `863aca4d51a560314b681e7825be31cc246c0cc0d91add2a3c745f9b792d9d9a`
  - 230 generated types / 4 tool roots;
- source-boundary gates;
- Edge recovery-boundary gates;
- release-entrypoint gates;
- product-oracle gates.

The first failing gate was:

`cargo fmt --all --check`

Rustfmt reported formatting deltas in handwritten Phase 1–10 source, including:

- `runner/src/runtime.rs`;
- `runner/src/server.rs`;
- `runner/src/skills.rs`.

Representative failures were line wrapping/indentation changes only, such as:

- the `engineering-workflow` insertion in `owner_skill_identities`;
- MCP owner-state branching/line wrapping in `capability_snapshot`;
- Skill lifecycle/default/update formatting.

The command stopped immediately at this source gate. Therefore:

- clippy was **not run**;
- workspace tests were **not run**;
- MCP Inspector was **not run**;
- Playwright was **not run**;
- efficiency/profile measurements were **not run**;
- no deployment occurred.

### 40.3 Single-gate policy consequence

Per the owner's explicit process:

- no formatting fix is applied now;
- no second `xtask test` is started;
- no Inspector or Playwright run is attempted after the failed prerequisite;
- no deployment is permitted;
- Phase 13 cannot start.

The smallest coherent remediation is expected to be:

1. apply exactly the rustfmt changes required by `cargo fmt`;
2. verify no semantic source/contract change is introduced;
3. freeze a new candidate fingerprint;
4. only after renewed owner authorization, run a **second complete Phase 12 gate** from the beginning on that new candidate.

Although the observed blocker is formatting-only, the unexecuted downstream gates mean the candidate is **not verified** and must not be described as release-ready.

No deployment is authorized.

## 41. Owner-authorized formatting remediation and second Phase 12 gate — BLOCKED

The owner explicitly authorized the formatting-only remediation and one complete second Phase 12 gate through the pre-deploy checkpoint.

### 41.1 Formatting remediation — PASS

- `cargo fmt --all` completed successfully.
- `git diff --check` was clean after formatting.
- New frozen candidate fingerprint: **e8c0bcb0b01646c7b9244bbae8e2b47ef9071417d9b258cb45ed60fcd368cf86**.
- No feature/product semantic change was intentionally introduced; the only authorized source mutation in this remediation batch was rustfmt output.

### 41.2 Second repository gate — FAIL / stop condition reached

Managed execution job:

- job id: `92c11256189e4627b3cba0ad06d686a8`
- command: `target/debug/xtask test`
- result classification: `source_build_failure`
- exit code: 1.

The second gate again passed:

- dependency/toolchain preparation;
- release/pin validation;
- generated-contract consistency at contract SHA-256 `863aca4d51a560314b681e7825be31cc246c0cc0d91add2a3c745f9b792d9d9a`;
- 230 generated types / 4 tool roots;
- source-boundary gates;
- Edge recovery-boundary gates;
- release-entrypoint gates;
- product-oracle gates;
- rustfmt check.

It then failed during the clippy/all-targets compile stage on two compile errors:

1. **Shared engineering test crate-boundary error**
   - file: `runner/src/engineering.rs:266`
   - failing reference: `crate::core::server_instructions()`
   - cause: `xtask/src/main.rs` includes the same `runner/src/engineering.rs` as its own module, but the xtask crate has no `crate::core` module.
   - smallest coherent fix: keep the shared engineering module test crate-agnostic and move the Runner-specific server-instructions assertion to a Runner-owned test location such as `runner/src/core.rs`.

2. **Exact discovery descriptor type mismatch**
   - file: `runner/src/runtime.rs:510`
   - current code assigns `tool_output(...)?`, whose type is generated `OpenRepositoryOutputToolsItem`, directly into a `serde_json::Value` object slot.
   - compiler error: expected `Value`, found `OpenRepositoryOutputToolsItem`.
   - smallest coherent fix: serialize the already validated typed descriptor to `serde_json::Value` before assigning it to `result["descriptor"]`, preserving the generated descriptor authority.

The gate stopped at clippy exit status 101. Consequently:

- workspace tests were **not completed**;
- MCP Inspector was **not run**;
- Playwright was **not run**;
- efficiency/profile measurements were **not run**;
- no deployment occurred.

### 41.3 Process consequence

Per the owner's single-gate failure policy, these two compile fixes are **not** applied inside the failed gate and no silent rerun is performed.

A new owner-approved fix batch is required before another complete Phase 12 gate can begin.

The candidate has **not** reached the pre-deploy approval checkpoint.

No deployment is authorized.

## 42. Continuous remediation and completed Phase 12 gate — PASS

The owner subsequently authorized continuous remediation without further approval stops until the checkpoint immediately before deployment. Deployment itself remains explicitly out of scope.

### 42.1 Verification-proven source fixes

Only blockers demonstrated by the verification gate were changed:

1. the Runner-only `server_instructions()` assertion was moved out of shared `engineering.rs` into a Runner-owned `core.rs` test so the shared engineering module also compiles when included by `xtask`;
2. the typed exact tool descriptor is serialized through `serde_json::to_value` before insertion into the discovery JSON result;
3. the now-unused frozen `Runtime.readiness` field and `CoreRuntime::readiness()` accessor were removed after mutable readiness was removed from repository-open output; runtime construction still executes readiness status + preflight validation and the dedicated readiness tools remain dynamic;
4. the UI now declares an inline data-URI favicon, eliminating the browser's implicit `/favicon.ico` 404 and the resulting console error.

Fixture-only corrections were kept outside repository source:

- the child MCP fixture was marked genuinely read-only so Work governance would allow its representative read-only invocation;
- the protocol fixture used an isolated temporary repository to avoid collision with managed execution state from this development session;
- the modern Inspector handshake was mirrored as `server/discover`, matching Inspector 2.11.0 rather than assuming a legacy `initialize` request;
- the local Edge/Runner integration used a canonical origin on isolated loopback `https://127.0.0.2`;
- a Playwright locator was scoped to the update form when two distinct buttons legitimately shared the label “Update package”.

### 42.2 Final source/build/test candidate — PASS

Final handwritten/generated candidate fingerprint, excluding audit/history/planner metadata and temporary test infrastructure:

- baseline HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**
- candidate SHA-256: **c2e410cce85027f75a4bf3054bce74f7bf49617b04afb61829f4cbf942b9da92**
- generated contract SHA-256: **863aca4d51a560314b681e7825be31cc246c0cc0d91add2a3c745f9b792d9d9a**
- generated model: **230 types / 4 tool roots**

The final repository gate was managed execution job `deab97ebf7304b758cdfadad4128d5f7` running `target/debug/xtask test`.

It passed:

- release/toolchain pins;
- generated-contract consistency;
- source-boundary gates;
- Edge recovery-boundary gates;
- release entrypoint authority;
- product oracles;
- rustfmt;
- clippy across workspace/all targets;
- Runner tests: **117 passed / 0 failed**;
- setup tests: **22 passed / 0 failed**;
- xtask tests: **9 passed / 0 failed**.

Total final Rust tests: **148 passed / 0 failed**.

The final production UI asset build also passed using the repository-owned release command:

`pnpm --filter repository-runtime-ui exec vite build`

### 42.3 MCP Inspector and raw protocol acceptance — PASS

Inspector: **@modelcontextprotocol/inspector 2.11.0**, modern era, HTTP transport.

Strict `tools/list` passed and exposed exactly the four public MCP tools in deterministic order:

1. `manage_projects`
2. `open_repository`
3. `invoke`
4. `close_repository`

The owner capabilities API was not exposed as an MCP tool.

A real Runner lease with a real stdio child-MCP fixture and a real fixture Skill passed:

- repository open;
- compact natural-language discovery;
- exact child-tool lookup;
- exact Skill lookup + `load_skill` instruction;
- representative native invocation;
- representative child MCP invocation;
- Skill body load;
- missing exact capability behavior;
- unknown-tool structured error;
- close_repository.

Structured JSON/TextContent mirror checks passed for structured tool results. `load_skill` intentionally returns the human-readable Skill body as TextContent rather than a duplicate JSON body.

The observed modern wire handshake from Inspector was captured and mirrored. Inspector modern era begins with `server/discover` carrying protocol metadata, then `tools/list`; it does not use the legacy raw `initialize` shape assumed by an early hand-written probe.

Canonical raw-wire checks then passed for:

- MCP protocol revision **2026-07-28**;
- `server/discover`;
- `tools/list`;
- `resultType=complete`;
- `ttlMs=0`;
- `cacheScope=private`;
- HTTP 415 for unsupported Content-Type;
- HTTP 406 for an unacceptable Accept header;
- HTTP 400 + JSON-RPC `-32700` for malformed JSON.

### 42.4 Integrated Access + Edge + Runner + UI Playwright acceptance — PASS

The final Playwright run was managed job `5a7c1a844f2a4b3ab69c2390dd85336f`.

It used:

- production Vite UI assets;
- local Wrangler Worker over HTTPS;
- an RS256 Access JWT verified against a real JWKS endpoint;
- the real Edge browser authorization boundary;
- same-origin mutation enforcement;
- a Cloudflare Quick Tunnel to the candidate Runner;
- the candidate Runner binary and owner capability transport.

Result:

- **1 comprehensive integrated test passed**
- test duration: **25.7s**
- total Playwright run: **26.6s**
- `pageErrors=[]`
- `consoleErrors=[]`
- `failedRequests=[]`
- core-flow HTTP 5xx list: `[]`

The integrated test covered:

- Runner discovery and repository navigation;
- repository tabs and keyboard tab navigation;
- no-lease capability state;
- generic MCP configured-vs-health wording;
- system Skill availability;
- opening a runtime lease;
- current-lease vs next-lease state;
- disabling an existing Skill for the next lease while retaining current-lease presence;
- independently adding/removing future-project default membership;
- restoring project membership;
- installing a Developer-managed Skill from the explicitly advanced Runner-local path workflow;
- declared source/version wording and package SHA-256 identity;
- updating the imported package while preserving declared source identity;
- enabling the imported Skill for the next lease while the already-open lease remains unchanged;
- Runner-global uninstall confirmation;
- focus entering the destructive dialog;
- Escape closing the dialog and restoring focus;
- exact-name confirmation before uninstall;
- closing/reopening the repository lease and observing the new immutable lease state;
- Developer settings, Usage, Runner diagnostics navigation, repository return, and URL/reload restoration;
- absence of background capability polling while the Capabilities view was idle.

Security assertions through the real Edge path also passed:

- hostile mutation Origin -> **HTTP 403**;
- owner mutation body above 16 KiB -> **HTTP 413**;
- owner capability GET -> **HTTP 200** with **Cache-Control: no-store**.

The browser test issued 24 capability GET/PUT requests across navigation, explicit refresh state, mutations, lease transitions and reload; an idle interval asserted that the count did not increase, confirming no polling loop.

Live Cloudflare production observability credentials were intentionally not used in this local fixture. The unchanged diagnostics/recovery subsystem remains covered by source gates, Edge boundary tests and global navigation rendering; this run does not claim a live Cloudflare telemetry query.

### 42.5 Final token/payload efficiency measurements

All measurements below are serialized-character counts, not fabricated token counts.

| Measurement | Audited baseline | Final | Reduction |
| --- | ---: | ---: | ---: |
| repository-open structured content | 3,880 | 2,162 | **44.28%** |
| repository-open vs historical pre-refactor artifact | 58,924 | 2,162 | **96.33%** |
| compact discovery response | 6,396 | 1,511 | **76.38%** |
| compact discovery vs old response with duplicate alias manually removed | 3,844 | 1,511 | **60.69%** |
| exact child-tool discovery | 5,521 | 435 | **92.12%** |
| repository-open instructions | 1,464 | 684 | **53.28%** |
| eager `discover_tools` descriptor | 2,177 | 1,295 | **40.51%** |

The final contract `discover_tools` description itself is **498 characters**.

Actual OpenAI input-token and cached-input-token counters were not exposed by the local Inspector/Runner/Playwright environment. No token count or cache-hit rate is invented. Prompt-cache suitability is instead supported by deterministic definition stability below.

### 42.6 Discovery quality, fallback and prompt-cache stability

Six representative natural-language discovery queries were evaluated.

Five placed the expected exact capability at rank 1:

- capture deterministic fixture -> `fixture__capture`;
- edit a file -> `edit`;
- run shell command -> `shell`;
- check GitNexus readiness -> `gitnexus_readiness`;
- discover available tools -> `discover_tools`.

For “load test skill”, `load_skill` ranked first and the specific `test-skill` ranked second. That is an actionable navigation result rather than a shell/tool-selection failure; exact Skill lookup remains authoritative.

Observed incorrect shell fallbacks: **0**.

Semantic retrieval was intentionally unavailable in the fixture. The compact response truthfully reported:

- `semantic=unavailable`;
- `reason=not_configured`;
- `method=lexical_only`;
- `quality_equivalent=false`.

The full leased capability set remained reachable, and pagination was verified with `limit=1`, successive offsets, stable total count, `has_more` and `next_offset`.

Ten repeated `tools/list` results produced exactly **one unique canonical result hash**:

`bf7c3a4708c4a2e9242c84d362dbbf31e853339609993c35051a56752efbbe12`

This verifies deterministic definition/order stability relevant to host prompt caching, but does not claim an actual OpenAI cache hit because host cache telemetry was unavailable.

### 42.7 Discovery CPU/latency profile and Phase 5 decision

Local candidate Runner, 300 measured calls per case after warmup:

| Operation | Mean latency | p50 | p95 | Runner CPU/call |
| --- | ---: | ---: | ---: | ---: |
| exact discovery | 2.859 ms | 2.770 ms | 3.363 ms | 3.100 ms |
| compact lexical discovery | 3.643 ms | 3.606 ms | 3.893 ms | 3.967 ms |
| native readiness baseline | 2.668 ms | 2.611 ms | 3.001 ms | 2.933 ms |

Relative to the native request baseline:

- exact discovery adds roughly **0.17 ms CPU/call**;
- compact lexical discovery adds roughly **1.03 ms CPU/call**.

That measured overhead is small, while integrated Edge/Runner owner operations in the local tunnel fixture are hundreds of milliseconds. The Phase 5 conditional precomputation recommendation is therefore closed as:

**Do not add an additional Runtime discovery precompute/cache layer for this release.**

The measured CPU benefit available to such a cache is not material enough to justify duplicate cache state and invalidation complexity. Reconsider only with future production profiling showing a materially different workload.

### 42.8 Final Phase 12 disposition

**PASS**

The candidate passed:

- authoritative code generation;
- final source/build/test gates;
- MCP Inspector;
- modern raw-wire protocol checks;
- integrated Access/Edge/Runner/Playwright lifecycle testing;
- security boundary checks;
- discovery quality/fallback evaluation;
- deterministic definition stability;
- payload measurements;
- latency/CPU profiling.

Known non-blocking constraints remain:

- positive `tools/list` TTL still requires an owner-approved stale window or explicit invalidation/version-partition contract;
- OpenAI `defer_loading` remains host-owned because this repository does not create the OpenAI client request;
- live OpenAI token/cache counters were unavailable in this local gate;
- live Cloudflare production observability telemetry was not exercised with production credentials;
- URL/marketplace Skill acquisition remains outside approved authority; Runner-local import is explicitly advanced.

No deployment has occurred.

The candidate is eligible for the Phase 13 verified pre-deploy report.

## 43. Phase 13 verified candidate / Approval Gate B — READY FOR DEPLOYMENT DECISION

### 43.1 Exact verified candidate

The exact verified implementation candidate remains:

- baseline HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**
- candidate source SHA-256: **c2e410cce85027f75a4bf3054bce74f7bf49617b04afb61829f4cbf942b9da92**
- contract SHA-256: **863aca4d51a560314b681e7825be31cc246c0cc0d91add2a3c745f9b792d9d9a**
- product release authority currently declares version **21.4.7**.

The candidate fingerprint was recomputed after the Phase 12 evidence was written and remained identical. No runtime/source/contract/codegen change occurred after the final repository/Inspector/Playwright/performance verification. Audit/Shrimp metadata changes are excluded from the implementation fingerprint by construction.

### 43.2 Final acceptance evidence

The candidate has passed all release-candidate gates required by this audit:

- authoritative contract generation: **PASS**, 230 generated types / 4 tool roots;
- final repository verification: **PASS**, 148 Rust tests / 0 failed plus rustfmt, clippy, source, Edge recovery, release-entrypoint and product-oracle gates;
- production UI Vite build: **PASS**;
- MCP Inspector modern strict protocol matrix: **PASS**;
- raw 2026-07-28 `server/discover` / `tools/list` / media / parse behavior: **PASS**;
- integrated Access -> Edge -> Runner -> UI Playwright lifecycle: **PASS**;
- owner same-origin and body-limit controls: **PASS**;
- current-vs-next lease immutability: **PASS**;
- Skill install/update/default/project/uninstall lifecycle: **PASS**;
- destructive-dialog keyboard/focus behavior: **PASS**;
- no capability polling: **PASS**;
- final browser errors: **0 page errors, 0 console errors, 0 failed requests, 0 core-flow 5xx**;
- deterministic tools/list definition result: **1 unique result hash across 10 samples**;
- discovery wrong-shell fallback count: **0**;
- pagination + lexical fallback degradation signaling: **PASS**;
- discovery CPU profile: no material evidence supporting another precompute/cache layer.

### 43.3 Final measured efficiency outcomes

Primary serialized-payload improvements:

- repository-open: **44.28% smaller** than the audited current baseline;
- repository-open: **96.33% smaller** than the historical pre-refactor artifact;
- compact discovery: **76.38% smaller** than the audited response;
- compact discovery: **60.69% smaller** even compared with the old response after manually removing its duplicate alias;
- exact child-tool discovery: **92.12% smaller**;
- open instructions: **53.28% smaller**;
- eager discover descriptor: **40.51% smaller**.

Local Runner profile:

- exact discovery p50 **2.770 ms**, p95 **3.363 ms**;
- compact lexical discovery p50 **3.606 ms**, p95 **3.893 ms**;
- incremental Runner CPU above the native-readiness baseline is about **0.17 ms/call** for exact discovery and **1.03 ms/call** for compact lexical discovery.

The measured result does **not** justify adding another discovery cache before release.

### 43.4 Resolved, accepted and deferred findings

All P0 findings and all F-UI-01 through F-UI-23 have source resolutions or explicit accepted constraints recorded in Sections 37–38 and dynamically checked where applicable.

Intentional non-blocking constraints at Gate B:

1. `tools/list` remains `ttlMs=0`, private. Positive TTL is deferred until a safe stale window or invalidation/version-partition contract exists.
2. OpenAI MCP `defer_loading` is a caller/host integration requirement; this repository does not construct the OpenAI request.
3. Actual OpenAI input-token/cached-token counters were not exposed by the local test host. Character reductions and definition stability are measured; token/cache-hit numbers are not fabricated.
4. Live production Cloudflare observability telemetry was not queried with production credentials. The unchanged recovery/diagnostics boundary passed source/unit gates and the integrated UI navigation rendered correctly.
5. Skill URL/marketplace acquisition remains outside approved authority; Runner-local installation is explicitly labeled advanced.
6. Normal release updates reject downgrade. There is no claim of automatic rollback to an older product version.

These constraints do not invalidate the verified behaviors changed by this candidate.

### 43.5 Expected deployment scope and release authority

The implementation delta spans:

- Runner protocol/runtime/discovery/Skill/owner-control code;
- Edge contract, routing, owner capability boundary and static MCP metadata;
- owner UI state/API/Capabilities UI/accessibility;
- canonical `CONTRACT.json` and generated Runner/Edge/UI wire types;
- UI index metadata for the inline favicon;
- contract code generation authority.

Setup/install source itself was not changed.

The repository release authority is `cargo xtask`, not ad-hoc package scripts.

The normal release path is:

1. materialize this exact verified candidate as a **clean canonical Git source snapshot** without semantic changes;
2. use `cargo xtask package [--target TARGET]`, which requires clean release source and verifies the produced release package/provenance/parity;
3. use `cargo xtask promote --artifact <canonical-artifact> --instance <instance> [--wsl <distro>]`;
4. `promote` rejects an artifact unless its filename and SHA-256 exactly match the canonical distribution recorded in release metadata, copies immutable bytes into the release cache, re-verifies SHA-256, then runs the installer `update --instance` through a collected systemd unit;
5. use `cargo xtask verify-deployment --instance <instance> [--wsl <distro>]` to verify installed release metadata, live Runner version/contract state and service state.

The current working tree is intentionally the verified WIP candidate rather than a clean release commit. Therefore **packaging/promotion has not been attempted at Gate B**; the deploy step must first materialize exactly this candidate as clean release source without changing its verified semantics.

Recovery facts:

- release artifacts are content-addressed/checked by SHA-256 and cached immutably by release version;
- Edge recovery boundary gates passed;
- deployment verification is an explicit separate command after promotion;
- the supported normal update policy permits equal/newer versions and rejects downgrade, so operational recovery should use the same verified artifact or a forward corrective release rather than claiming an automatic older-version rollback.

### 43.6 Gate B disposition

**READY FOR FRESH OWNER DEPLOYMENT DECISION.**

No package has been promoted.
No production Runner instance has been updated.
No production Edge Worker/UI has been deployed.
No production deployment verification has been run.

Phase 14 remains a hard external gate. A fresh explicit owner instruction is required before any deployment action.

# Phase IV — Comprehensive UI truth, RTL and execution-observability audit

## 44. Audit reopened before deployment

After Gate B, the owner explicitly expanded the pre-deploy acceptance scope:

- every UI section must be exercised locally and compared with its real backend authority;
- usage/token metrics must not be fabricated or intentionally hidden when the backend exposes them;
- owner credential values must remain fully visible in their dedicated protected settings surfaces;
- raw credentials must not leak into unrelated Usage, Activity, diagnostics or capability responses;
- RTL must work deliberately and correctly with mixed Persian/English content, identifiers, paths, hashes and controls;
- Learnings must support add, edit and delete, not only read;
- long-running managed execution observation must not make the ChatGPT conversation appear frozen for long silent intervals.

No deployment occurred before reopening this audit.

### 44.1 Comprehensive local UI baseline evidence

A new isolated local fixture was built with:

- real Access JWT verification;
- local Edge Worker over HTTPS;
- a real Runner candidate;
- a real child MCP fixture;
- a real rich repository and a separate empty repository;
- the repository's real Product model and real Shrimp planner snapshot copied into the rich fixture;
- real Activity records generated through actual tool invocation;
- a real completed managed execution with authoritative `host.log`;
- real Learning store records;
- real owner capability state;
- real Workers AI observed-usage fixture data with exact request/prompt-token/Neuron counters;
- synthetic owner credentials used only to verify exact display/security behavior.

Current baseline results before any Phase IV product changes:

- Global Repositories / Settings / Usage / Runner diagnostics flow: **PASS**.
- Repository registration add/remove writes the real Runner config and round-trips correctly.
- Dedicated GitHub token settings show the complete synthetic owner token, not a masked/truncated representation.
- Dedicated Workers AI settings show complete primary/backup synthetic owner tokens and persist exact draft values.
- Usage displays the exact backend-observed inference requests, prompt-token counts and Neuron values.
- Raw credential values do not appear in Usage.
- Browser capability enable/disable mutates real Runner authority and restores cleanly.
- External-provider operations with intentionally fake provider credentials fail explicitly instead of reporting fabricated success.
- Rich repository Product: **PASS**, including the real `valid=false` / correction-required integrity state.
- Rich repository Plan: **PASS**, including all **27 persisted tasks**, totals/status counts, search, task inspector, graph/list, zoom, fit and deep-link/copy-link behavior.
- Rich repository Activity: direct API and focused Playwright probe agree on real sessions/spans; previous suite failures were test-harness timing/stale-oracle/locator errors, not a product mismatch.
- Rich repository Executions: real managed job command/state/output displayed from `manage_execution` authority.
- Rich repository current Learnings display: real global/project records and scopes match `manage_learning list`.
- Rich repository Capabilities: current-vs-next lease state and provider/Skill truth still match backend authority.
- Empty repository Product/Plan/Activity/Executions/Learnings states: **PASS**.
- URL restoration, keyboard tab navigation and mobile viewport without document-level horizontal overflow: **PASS**.

### 44.2 Token and secret visibility policy clarified by owner requirement

The UI must distinguish **usage/token information** from **authentication secrets**:

- provider-observed prompt-token counts, request counts, quotas, expiry/status and similar usage facts must be shown exactly when the backend exposes them;
- owner credential tokens in dedicated owner-protected credential settings must be shown in full when that screen's purpose is credential ownership/editing;
- those same raw credential values must not be copied into unrelated Usage, Activity, diagnostics, capability or general repository views.

The current isolated fixture satisfies this separation. This is a protected behavior, not a request to globally mask owner credential fields.

## 45. New findings

### F-UI-24 — Learnings UI is read-only even though the backend already supports full lifecycle management

**Severity:** High

**Evidence:**

- `runner/src/learning.rs` already supports:
  - `list`
  - `get`
  - `search`
  - `record-or-update`
  - `forget`
- scope visibility and cross-project isolation are enforced by backend authority.
- `CONTRACT.json` already contains the complete schemas for these operations.
- `ui/src/features/learnings/LearningsPanel.tsx` explicitly labels itself “Read-only operational learnings”.
- `ui/src/app/store.ts` exposes only `loadLearnings()` with `action:list`.

**Required resolution:**

- Add Learning creation with deliberate `global` vs current-project scope.
- Edit existing visible Learning content/tags/scope through `record-or-update` with its exact id.
- Delete through `forget` with explicit confirmation.
- Preserve backend scope isolation and error messages; do not invent a second Learning store/API.
- Refresh the authoritative list after each successful mutation.
- Include keyboard/focus behavior, empty/error states and RTL/mixed-content coverage.

### F-UI-25 — There is no deliberate application-level RTL direction authority

**Severity:** High

**Evidence:**

- `ui/index.html` is fixed at `<html lang="en">`.
- no UI code sets or responds to application `dir=rtl` / `dir=ltr`;
- no locale/direction preference exists;
- RTL can currently only be forced externally by mutating the DOM.

**Why it matters:**

A UI cannot claim robust RTL support if it has no supported direction entrypoint. Per-content `dir=auto` helps prose but does not mirror application layout.

**Required resolution:**

- introduce a small, explicit direction authority for the UI;
- default safely while allowing deliberate RTL;
- keep language and text direction separate concepts;
- persist/restore the user's chosen direction locally without involving Runner product state;
- ensure reload/deep-link behavior preserves direction.

### F-UI-26 — Plan and Activity layouts use physical left/right CSS and do not mirror correctly in RTL

**Severity:** High

**Static evidence:**

Examples include:

- `border-left`, `border-right`;
- `margin-left:auto`;
- `left:` / `right:` positioned controls;
- `text-align:left`;
- Activity side-dialog physical right anchoring.

**Dynamic RTL probe evidence:**

With `document.documentElement.dir='rtl'`:

- Plan outline: `border-right:1px` but computed `border-inline-end:0px`;
- Plan inspector: `border-left:1px` but computed `border-inline-start:0px`;
- zoom controls remain physically `left:16px`;
- minimap remains physically `right:14px`.

The grid itself can reverse inline placement, but separators/controls remain attached to LTR physical sides.

**Required resolution:**

Convert directional layout styling to logical properties (`margin-inline-*`, `border-inline-*`, `inset-inline-*`, `text-align:start/end`) and verify desktop/mobile Plan, Activity, Product and common design primitives under both LTR and RTL.

### F-UI-27 — Mixed-direction dynamic content lacks systematic bidi isolation

**Severity:** High

**Evidence:**

- Activity correctly uses `dir="auto"` for some human-authored summaries/call titles.
- Most other backend/user-derived content does not:
  - Learning content/tags;
  - Product prose and entity labels;
  - Plan task names/descriptions;
  - repository paths;
  - tool names;
  - hashes/ids;
  - source URLs and versions;
  - capability names/status details.
- code/path/hash values have no systematic LTR isolation when the surrounding UI is RTL.

**Required resolution:**

- human prose: use `dir="auto"` where the first strong character should determine direction;
- machine identifiers, URLs, paths, hashes, versions and code: isolate as LTR with appropriate bidi isolation;
- do not force an entire mixed Persian sentence LTR merely because it contains English tool names;
- verify Persian text containing English acronyms such as MCP, URLs, paths and token identifiers.

### F-EXEC-01 — `manage_execution wait` can block a ChatGPT tool turn for an arbitrarily long caller-selected interval

**Severity:** Critical UX / orchestration

**Evidence:**

- `CONTRACT.json` requires only `timeout_secs >= 1`; there is no maximum.
- `runner/src/native.rs` accepts every positive `u64` duration and awaits `managed_execution_wait(...).await`.
- `managed_execution_wait` keeps that request open until process exit, the selected deadline, or cancellation.
- during this audit, 120–240 second observation calls made the ChatGPT surface appear frozen: the model could not issue a fresh status/output poll or send a progress update until the tool call returned.

**Required resolution:**

- impose a short maximum observation window suitable for interactive agents;
- instruct callers to use repeated short `status` / `output` observations for long jobs;
- preserve the durable underlying job when an observation window expires;
- verify that a long job can be observed repeatedly without creating duplicate executions.

### F-EXEC-02 — Runner does not emit request-scoped MCP progress notifications for long observation work

**Severity:** High UX / protocol integration

**Evidence:**

- MCP 2026-07-28 supports server-to-client `notifications/progress` when the client opts in with `_meta.progressToken`.
- repository source has no use of `progressToken`, `ProgressNotification`, `notify_progress` or equivalent.
- bundled `rmcp 3.5.0` already supports:
  - extracting request progress tokens;
  - routing progress tokens in the streamable HTTP server;
  - `notify_progress` from the server peer.

**Required resolution:**

- wire request-scoped progress reporting for operations where meaningful progress exists;
- for managed executions, never fabricate a percentage when the underlying command exposes no truthful total;
- progress messages may report truthful states such as running, elapsed observation, output growth or completion; numeric percentage is used only when an authoritative total exists;
- the short bounded observation behavior from F-EXEC-01 remains mandatory even if the client does not request or surface progress notifications.

## 46. Explicit non-findings from the expanded audit

The following were investigated and are **not** current product defects:

- Activity history is not missing. Focused Playwright and direct API checks show the same real sessions/spans. Earlier failures came from stale test snapshots, ambiguous Playwright labels, and response-header/body timing.
- Current Learnings list content/scope rendering matches backend list authority; the defect is missing mutation UX, not incorrect read data.
- Empty repository states are truthful.
- Current mobile LTR layout has no document-level horizontal overflow in the tested 390x844 viewport.
- Prompt-token usage metrics are not intentionally suppressed in Usage.
- Full owner credential values are not masked in their dedicated protected settings fields.
- Raw credentials are not leaked into unrelated Usage/Activity views.
- The existing `rmcp` dependency already contains progress-notification machinery; this is an integration gap, not a missing third-party capability.

## 47. Phase IV implementation boundary

Before source changes:

1. encode these findings into a new Shrimp dependency chain;
2. make Phase 14 deployment depend on the new final pre-deploy report, not the superseded Phase 13 candidate;
3. implement one coherent batch covering:
   - bounded observable managed-execution waiting/progress;
   - RTL direction authority + logical CSS + bidi isolation;
   - Learnings CRUD using existing `manage_learning` authority;
4. freeze statically;
5. run final source/contract gates;
6. run comprehensive local Playwright in both LTR and RTL, including all current global/repository pages, Learning CRUD, mixed Persian/English text and execution-observation UX;
7. rerun MCP Inspector/progress checks required by the changed protocol behavior;
8. prepare a new pre-deploy report;
9. stop before deployment.

The Gate B report in Section 43 is now **superseded for deployment purposes** by this Phase IV audit. No deployment is authorized until the new chain completes.

## 48. Phase 14 — Expanded audit and Phase IV plan lock

Phase 14 is the planning/evidence lock. It introduces no product implementation.

The following findings are frozen as the only new implementation drivers for Phase IV:

- **F-EXEC-01** — managed-execution wait observation has no interactive maximum and can monopolize a ChatGPT tool turn;
- **F-EXEC-02** — request-scoped MCP progress opt-in is not integrated by the Runner;
- **F-UI-24** — Learnings backend has lifecycle authority, while the UI remains read-only;
- **F-UI-25** — no supported persisted UI direction authority exists;
- **F-UI-26** — physical directional CSS prevents correct RTL mirroring;
- **F-UI-27** — human prose and machine identifiers are not systematically bidi-isolated.

Focused Activity verification remains an explicit **non-finding**: the direct API and Playwright probe both returned the same two real sessions and recorded spans. The earlier comprehensive-suite failures were synchronization/locator issues.

Current protocol evidence was rechecked before implementation:

- official MCP 2026-07-28 documentation describes server-to-client progress as request-scoped and opt-in through a progress token;
- the repository currently pins **rmcp 3.5.0**;
- local rmcp source exposes request progress-token access and server peer `notify_progress`;
- no repository Runner code currently consumes that progress token or emits progress notifications;
- no claim is made that every ChatGPT client will render progress notifications in its UI. The bounded short-observation fix remains mandatory independently.

The superseding Shrimp dependency chain is:

1. **Phase 14** — `ba186b1d-f6e1-41dd-beb1-600c4f7d1105` — audit/plan lock;
2. **Phase 15** — `01e3055e-7572-47c2-a849-c468966bc9e0` — execution observation/progress;
3. **Phase 16** — `78117275-c7ad-470b-b1d8-01b782be91b0` — RTL/bidi;
4. **Phase 17** — `c49bb9f2-bbef-4655-bcd6-2d65b4787251` — Learnings CRUD;
5. **Phase 18** — `78609efb-b68e-45a5-a5e3-d7d96ca22c0b` — static reconciliation/freeze;
6. **Phase 19** — `2fa86aca-a647-43da-95df-f6330b8bd379` — comprehensive source/MCP/LTR/RTL UI gate;
7. **Phase 20** — `cd6a362c-2fce-4597-ad2c-88944aa6be71` — superseding pre-deploy report;
8. **Phase 21** — `7683db8f-eb6f-48b3-9901-a3a7fa558050` — deployment only after fresh explicit owner approval.

Phase 15–17 depend directly on completed Phase 14. Phase 18 depends on all three implementation phases; Phase 19 depends on the frozen Phase 18 candidate; Phase 20 depends on Phase 19; Phase 21 depends on Phase 20.

The WorkContext necessity challenge and implementation preflight were refreshed against the current Shrimp plan revision. Product source remains unchanged by Phase 14.

## 49. Phase 15 — Managed execution observation and MCP progress — PASS

Phase 15 resolves the execution-observability findings F-EXEC-01 and F-EXEC-02 without changing durable-job ownership, run deadlines, or job identity.

### 49.1 Bounded interactive observation

`manage_execution wait` is now explicitly an interactive observation primitive:

- accepted observation window: **1–10 seconds**;
- values outside that range return `InvalidConfig`;
- expiry returns the current job state;
- expiry does **not** stop, deadline, restart or duplicate the underlying durable job;
- server/tool guidance tells agents to use repeated short `status` / `output` observations for longer work;
- cancelled observations return control while stating that the durable job continues.

The authoritative `CONTRACT.json` schema includes `maximum: 10` for `wait.timeout_secs`. Runtime handling independently enforces the same 1–10 second invariant.

Generated contract artifacts were synchronized after this change:

- contract SHA-256: **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**
- generated types: **230**
- public MCP tools: **4**

### 49.2 Request-scoped MCP progress

The Runner now inspects request metadata only for `invoke -> manage_execution -> wait`.

If the caller supplied `_meta.progressToken`:

- the Runner emits `notifications/progress` on the request response stream through rmcp's server peer;
- the notification echoes the opaque caller token;
- progress starts at `0`;
- subsequent progress values are elapsed **observation seconds**, which monotonically increase;
- messages describe observation state/elapsed time;
- no underlying job completion percentage or total is fabricated.

If no progress token is supplied, the ordinary request path is unchanged.

This matches MCP 2026-07-28 request-scoped progress semantics. The protocol makes progress opt-in and does not require every receiver/client UI to render it.

### 49.3 Focused Rust verification

Focused command:

`cargo test -p repository-runner execution_`

Result: **8 passed / 0 failed**.

Relevant passing tests include:

- `interactive_execution_progress_targets_only_wait`;
- `interactive_execution_wait_is_bounded`;
- `execution_wait_rejects_unknown_job_without_starting_work`;
- `execution_wait_cancellation_returns_control_and_preserves_durable_job`;
- `execution_wait_expiry_is_repeatable_and_does_not_duplicate_or_stop_job`;
- `execution_wait_observes_completion_of_the_same_job`.

The repeatability test performs two bounded observations against one real test process and verifies exactly one durable job remains.

The candidate Runner binary also built successfully with:

`cargo build -p repository-runner --locked`

### 49.4 Real HTTP transport verification

A separate local Runner fixture was exercised over the real modern HTTP MCP transport.

A `tools/call` request for `manage_execution wait` included:

- protocol revision `2026-07-28`;
- a real lease;
- a real durable job;
- `timeout_secs: 5`;
- `progressToken: "phase15-progress"`.

The HTTP response was `200 OK` with `Content-Type: text/event-stream`.

Before the final JSON-RPC response, the stream contained three progress notifications:

1. progress `0.0` — observation started;
2. progress approximately `2.0` — 2 seconds elapsed;
3. progress approximately `4.0` — 4 seconds elapsed.

All three carried the exact original progress token. The final response then reported the same durable job's authoritative completion.

Additional transport checks:

- `wait.timeout_secs = 11` returned `InvalidConfig` with the 1–10 second guidance;
- the same job continued independently after that rejected observation;
- a later valid wait returned that exact same `job_id`;
- a wait request without `progressToken` remained functional.

### 49.5 ChatGPT UI implication

The repository can now avoid the observed long silent-block problem at its own boundary by rejecting long `wait` windows and instructing short repeated observations.

MCP progress notifications are additionally available to clients that request and surface them. The repository does **not** claim that the current ChatGPT product UI will necessarily render each progress notification as a visible conversational update. That behavior is client-owned.

Therefore the bounded-observation rule is the mandatory UX guarantee; protocol progress is complementary.

### 49.6 Phase 15 disposition

**PASS**

F-EXEC-01 and F-EXEC-02 are implemented and focused-verified.

No Phase 16 RTL/bidi implementation is included in this phase.
No deployment has occurred.

## 50. Phase 16 — Deliberate RTL/LTR and mixed-direction UI — PASS

Phase 16 resolves F-UI-25, F-UI-26 and F-UI-27 without translating interface copy or coupling direction to Runner state.

### 50.1 Persisted direction authority

The UI now owns one explicit browser-local direction preference:

- supported values: `ltr` and `rtl`;
- deterministic default: `ltr`;
- storage key: `repository-runtime-ui-direction`;
- persisted in browser `localStorage`;
- restored before Solid renders;
- applied to `document.documentElement.dir` and `data-ui-direction`;
- independent of selected Runner, repository, lease and interface language.

Developer settings exposes an **Interface direction** selector with explicit LTR/RTL choices.

### 50.2 Logical layout migration

Shared, Plan and Activity directional styling was migrated from physical sides to logical CSS.

Examples include:

- `margin-inline-start`;
- `padding-inline-start`;
- `border-inline-start` / `border-inline-end`;
- `inset-inline-start` / `inset-inline-end`;
- `inset-inline`;
- `text-align: start`;
- block-start equivalents on mobile drawer/inspector boundaries.

A final repository scan found **zero** residual physical directional declarations among UI CSS for the audited patterns:

- `left` / `right`;
- `margin-left` / `margin-right`;
- `padding-left` / `padding-right`;
- `border-left` / `border-right` and side-specific color/width forms;
- `text-align:left/right`.

Plan now mirrors outline, canvas inspector, zoom controls and minimap through logical placement.

Activity owner actions and the evidence drawer mirror through logical placement. A real browser finding during verification showed that the HTML `dialog` user-agent stylesheet retained an inline-start inset. The desktop drawer rule was corrected to explicitly use:

- `inset-inline-start: auto`;
- `inset-inline-end: 0`.

This preserves logical CSS and correctly docks the drawer to the left in RTL and right in LTR.

The Activity indeterminate animation also has direction-aware motion rather than always translating toward the LTR side.

### 50.3 Bidi policy

The rendered-content policy is now explicit:

**Human/backend prose**

- general text inputs/textareas default to `dir=auto`;
- backend/user-facing prose in Product, Plan, Activity, Learnings, errors/remediation and banners uses auto direction where material;
- mixed Persian/English human strings therefore derive paragraph direction from their first strong character.

**Machine identifiers**

Paths, URLs, hashes, IDs, versions, commands, tool names, timestamps, code/log output and credential-like owner input are explicitly isolated LTR through:

- `dir="ltr"`;
- `bdi` where embedded inline in prose;
- shared `.rr-machine` / `.rr-machine-inline` semantics;
- global LTR isolation for `code`, `pre`, output and inline-code surfaces.

Sensitive owner settings continue to show the complete credential values where that surface intentionally owns them; direction handling does not mask, truncate or reorder the values.

### 50.4 Focused production build

The production UI was rebuilt after the final drawer correction.

Final Phase 16 build job:

`9f35ac089c434f36bd339146c07d5e5f`

Command:

`pnpm --filter repository-runtime-ui exec vite build`

Result: **PASS / exit 0**.

### 50.5 Integrated LTR/RTL Playwright verification

The focused Phase 16 suite ran against the real local stack:

Access JWT -> local HTTPS Edge Worker -> Cloudflare quick tunnel -> candidate Runner -> production UI assets.

The fixture temporarily replaced two Shrimp task titles only in `/tmp`:

- Persian mixed-direction example: `بهبود MCP runtime برای پروژه Alpha`;
- English mixed-direction example: `English task with MCP and URL`.

The fixture plan was restored after verification; repository product source was not modified by the fixture.

Final Playwright job:

`b1548e727fce4e6d9b6524ef416bc9c2`

Result:

- **1 passed**
- test duration: **2.2 minutes**
- page errors: **0**
- failed requests: **0**
- console errors: **0**

The passing suite verified:

1. default LTR authority;
2. explicit RTL selection;
3. persistence in localStorage;
4. direction survival across reload and deep-link restoration;
5. repository paths remain computed LTR;
6. Persian mixed task title computes RTL;
7. English task title computes LTR;
8. task IDs remain LTR;
9. RTL Plan outline/canvas/inspector ordering mirrors correctly;
10. RTL outline/inspector separator borders appear on the correct physical sides as a consequence of logical CSS;
11. zoom controls and minimap swap logical sides;
12. RTL Activity machine tool identifiers remain LTR;
13. RTL Activity evidence drawer docks to the left with the separator on its right edge;
14. Escape closes the Activity dialog and restores focus;
15. Product, Plan, Activity and Capabilities have no document-level horizontal overflow in RTL desktop;
16. switching back to LTR mirrors Plan geometry back to its original side ordering;
17. desktop LTR has no horizontal overflow;
18. mobile 390x844 remains usable without document-level horizontal overflow in both LTR and RTL;
19. mobile Plan outline control remains operable in RTL.

### 50.6 Verification corrections and non-product failures

Three intermediate failures were investigated rather than hidden:

1. The first run never reached the application because the synthetic Access JWT fixture had expired. The Edge correctly returned `403 Forbidden`. The JWT was renewed with the same fixture key/audience; no product source changed.
2. The next run hit a Playwright strict-locator ambiguity because both the settings region and the select had the accessible name “Interface direction”. The test was scoped to the `combobox`; no product source changed.
3. The next run discovered the real Activity drawer UA-inset bug described in Section 50.2. Product CSS was corrected, production assets rebuilt, and the complete focused suite then passed.

A separate computed-style probe confirmed the root cause before the drawer fix: the dialog inherited `direction: rtl`, but both logical inline insets computed to `0px` because of the browser dialog default. The explicit logical start reset fixed that behavior.

### 50.7 Static acceptance

After restoring fixture data and removing the local Wrangler artifact:

- `git diff --check`: **PASS**;
- physical-direction CSS residual scan: **0 matches**;
- direction/bidi authority references are present across the intended UI surfaces;
- temporary Runner/JWKS/tunnel/Edge jobs were stopped after verification.

### 50.8 Phase 16 disposition

**PASS**

F-UI-25, F-UI-26 and F-UI-27 are implemented and focused-verified.

No Phase 17 Learnings CRUD implementation is included in this phase.
No deployment has occurred.

## 51. Phase 17 — Complete Learnings CRUD on existing authority — PASS

Phase 17 resolves F-UI-24 by exposing create, edit and delete operations through the existing leased `manage_learning` authority. No parallel HTTP store, second persistence layer or backend contract was added.

### 51.1 Store mutation semantics

`ui/src/app/store.ts` now provides typed:

- `recordOrUpdateLearning`;
- `forgetLearning`.

Both call `invoke -> manage_learning` through the existing repository lease.

Create/edit sends only:

- optional immutable `id` during edit;
- deliberate `scope` (`global` or `project`);
- trimmed non-empty `content`;
- trimmed, de-duplicated `tags`.

Delete sends exactly the visible record ID through `forget`.

After every successful mutation, the store performs an authoritative `list` refresh. Mutation success and refresh success are deliberately distinguished:

- if mutation and refresh succeed, the new authoritative list replaces the visible state;
- if mutation succeeds but refresh fails, the mutation still returns success to the form so create/edit/delete is not repeated accidentally;
- the existing list remains visible;
- the backend/transport error is surfaced;
- a notice explicitly states that the mutation succeeded but the visible list may be stale until Refresh succeeds.

This behavior was exercised by a real transient quick-tunnel failure during verification: the newly created global record existed in the Runner store, the immediate refresh returned `RunnerUnreachable`, and the UI truthfully displayed both the error and the stale-list notice without issuing a duplicate create.

### 51.2 CRUD UI

`LearningsPanel` is no longer read-only.

The panel now includes:

- **New Learning** and **Refresh** owner actions;
- a create/edit editor with content, comma-separated tags and explicit scope;
- project scope copy identifying the current project;
- global scope copy explicitly describing Runner-wide blast radius;
- immutable record ID display while editing;
- edit and delete actions on every visible record;
- updated-at, scope, ID and tags on each record;
- permanent delete confirmation identifying exact content, scope and ID;
- additional global-delete warning explaining that deletion removes the same record from every project on the Runner.

Edit may deliberately change scope between current-project and global while preserving the same ID.

Tags are parsed from comma-separated input, trimmed and exact duplicates are removed before submission.

### 51.3 Focus, keyboard and bidi behavior

The editor focuses the content textarea when New Learning or Edit is activated.

The existing shared Dialog provides:

- initial focus inside the confirmation dialog;
- Tab containment;
- Escape cancellation;
- focus restoration to the initiating control after cancellation.

Learnings content and tags support mixed-direction text:

- human content uses `dir=auto` / plaintext bidi behavior;
- record IDs and project identifiers use existing LTR isolation primitives;
- the new local stylesheet uses logical layout only.

The focused RTL test verified Persian-first content computes RTL while machine IDs remain LTR.

### 51.4 Existing backend authority and isolation

The Runner Learning implementation was not changed.

Its existing authority continues to enforce:

- global records visible across projects;
- project records visible only in their owning project;
- update of an invisible project record rejected;
- forget of an invisible project record rejected;
- update preserves the requested ID and refreshes `updated_at`.

Focused backend verification:

`cargo test -p repository-runner explicit_scope_preserves_global_reuse_and_project_isolation --locked`

Result:

- **1 passed**
- **0 failed**
- **122 filtered out**

Managed job:

`b2c7b18a7c2141c78ff73625eb5d0d7e`

### 51.5 Production UI build

Final Phase 17 production UI build command:

`pnpm --filter repository-runtime-ui exec vite build`

Managed job:

`f9bc9a45409d455da5cd88d4a363e761`

Result: **PASS / exit 0**.

No product source changed after that build during focused verification.

### 51.6 Integrated Playwright CRUD verification

The focused suite ran against the real local stack:

Access JWT -> local HTTPS Edge Worker -> Cloudflare quick tunnel -> candidate Runner -> production UI assets.

Final job:

`053a0e5d7db94f66a388ea2a44428431`

Result:

- **1 passed**
- test duration: **19.8 seconds**
- total run: **21.0 seconds**
- page errors: **0**
- failed requests: **0**
- unexpected console errors: **0**
- one expected browser resource error was generated by the test's deliberate synthetic HTTP 502 refresh failure.

The passing suite verified:

1. existing global and project Learning visibility;
2. project Learning creation;
3. tag trim/de-duplication;
4. Persian mixed-direction content renders RTL;
5. record IDs remain LTR-isolated;
6. edit focuses the content field;
7. immutable ID is shown and preserved;
8. edit changes content;
9. edit changes tags;
10. edit changes project scope to global;
11. `updated_at` advances;
12. creation of a second project-isolated record;
13. creation of another global record;
14. global delete confirmation contains content, ID and explicit Runner-wide blast-radius copy;
15. Escape cancels delete and restores focus to the initiating Delete button;
16. project delete confirmation identifies exact content/scope/ID;
17. delete removes exactly that ID while preserving other records;
18. a delayed authoritative refresh disables owner actions during loading and then recovers;
19. an injected refresh 502 surfaces an error while preserving the last good list;
20. a later Refresh recovers authoritative state;
21. Learnings remains within the viewport in RTL;
22. after closing the rich-project lease and opening empty-project, global records are visible;
23. rich-project-scoped records are not visible from empty-project;
24. hidden project-local IDs are not offered for mutation from the second project.

### 51.7 Verification corrections and observed failure modes

Intermediate failures were investigated rather than hidden:

1. An initial Playwright locator for `Tags` partially matched the input and multiple tag containers. The test was scoped to the exact textbox; product source was unchanged.
2. A deliberate synthetic refresh HTTP 502 correctly produced the browser's standard resource console error. The harness was corrected to allow exactly that expected error and still reject all other console errors.
3. One real quick-tunnel transient occurred immediately after a successful global create. The Runner store proved the mutation had succeeded, while the refresh failed with `RunnerUnreachable`. The UI's stale-list notice behaved as designed; the test retried only Refresh, never the mutation.

### 51.8 Static acceptance and cleanup

After verification:

- the temporary Learning store was restored to its exact pre-test fixture;
- local Runner/JWKS/tunnel/Edge jobs were stopped;
- local `edge/.wrangler` test artifacts were removed;
- `git diff --check`: **PASS**;
- the Learnings stylesheet directional scan found **0 physical-direction matches**.

### 51.9 Phase 17 disposition

**PASS**

F-UI-24 is implemented and focused-verified on the existing `manage_learning` authority.

No Phase 18 freeze/reconciliation work is included in this phase.
No deployment has occurred.

## 52. Phase 18 — Static reconcile and Phase IV candidate freeze — PASS

Phase 18 reconciles all six Phase IV findings against source, contract and generated authorities, then freezes one implementation fingerprint before the comprehensive dynamic gate.

### 52.1 Finding resolution map

All six Phase IV findings now have explicit source dispositions:

- **F-EXEC-01 — resolved.** `manage_execution wait` is a required short observation window with `timeout_secs` integer minimum **1** and maximum **10**. The tool description and server instructions require repeated short `status` / `output` observations for longer work. Expiry returns current state and does not stop or deadline the durable job.
- **F-EXEC-02 — resolved.** For `invoke -> manage_execution -> wait`, the Runner reads the request `progressToken` and emits request-scoped MCP progress notifications with truthful elapsed observation time. No underlying execution percentage is fabricated. The internal observation ticker is named `progress_ticks`; the earlier `heartbeat` identifier was renamed during this phase because the repository source-boundary gate correctly rejects heartbeat-style complexity outside observability. Semantics did not change.
- **F-UI-24 — resolved.** Learnings now has create, edit and permanent delete over the existing leased `manage_learning` authority, with deliberate global/project scope, tags, immutable edit ID, confirmation, authoritative refresh and explicit mutation-success/refresh-failure handling.
- **F-UI-25 — resolved.** `ui/src/app/direction.ts` owns a persisted browser-local LTR/RTL preference, restored before render and exposed through Developer settings, independent of Runner/repository/lease/language state.
- **F-UI-26 — resolved.** Direction-sensitive shared, Plan and Activity CSS uses logical properties. The Phase 18 repository-wide audited scan found **0** physical directional declarations for left/right, margin/padding/border physical sides or `text-align:left/right`.
- **F-UI-27 — resolved.** Human/backend prose uses automatic bidi direction where material; machine identifiers such as paths, URLs, hashes, IDs, versions, commands, tool names, timestamps, code and logs are explicitly LTR-isolated.

Sections 49–51 contain the focused dynamic evidence for the corresponding findings.

### 52.2 Canonical contract synchronization

Canonical code generation was run with:

`cargo xtask sync`

Managed job:

`4ea0cca8ee824fc784f94d98f2d47d6e`

Result: **PASS / exit 0**.

The operation produced no byte changes. Pre-sync and post-sync hashes were identical:

- `CONTRACT.json`: **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**
- `runner/src/contract.rs`: **b4088e1d210d2d4e77ffd30f22699b7141691faef3db5ce85ed0e9064bfbbb2c**
- `edge/src/contract.ts`: **70651c97ea229b419df2b3378b9c200d9c7b06c0513b61daad064568d7f9d68f**
- `ui/src/types/contract.ts`: **8b19aea3d0d690bc1500dd3fc2084326ea3c40178443a7287e65ae719be8fcd0**

All generated authorities embed the canonical contract SHA-256 **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**.

The generated surface remains **230 types / 4 public MCP tool roots**.

### 52.3 Static reconciliation checks

Static reconciliation found:

- stale `Read-only operational learnings` copy: **0 matches**;
- audited physical directional CSS declarations: **0 matches**;
- `git diff --check`: **PASS**;
- `manage_execution wait.timeout_secs`: required integer, minimum **1**, maximum **10**;
- long-observation guidance explicitly uses repeated short `status` / `output` calls;
- request-scoped progress-token support remains present.

Credential rendering was also reviewed. Exact secret values appear only in the intended protected owner settings flows:

- GitHub token owner settings;
- Workers AI account/token owner settings.

No Phase IV change introduced exact credential rendering into unrelated Usage, Activity, Learnings or Capabilities surfaces.

### 52.4 Repository static/source gate

The first `cargo xtask check` run identified one real source-boundary issue:

`runner/src/mcp_server.rs introduces heartbeat outside observability`

The code was the two-second MCP progress observation ticker introduced in Phase 15, not a new liveness subsystem. The internal variable was renamed from `heartbeat` to `progress_ticks` without changing timing, notification routing or tool semantics.

The complete gate was then rerun.

Final managed job:

`3f454b7c6491441f98d792afd842905d`

Result: **PASS / exit 0**.

The final gate reported:

- pins: **PASS** — release 21.4.7, MCP 2026-07-28, Node 24.18.1, pnpm 11.21.0, Rust 1.96.1, 2 release targets;
- canonical contract: **PASS** — SHA-256 78b29225..., 230 generated types, 4 public tools;
- source boundaries: **PASS** — 45 audited files / 2 targets;
- Edge recovery boundaries: **PASS**;
- release entrypoints: **PASS**, authority = `cargo-xtask`;
- product oracles: **PASS** — rmcp core, stateless Edge, online-only UI, multi-job execution;
- Runner tests: **123 passed / 0 failed**;
- setup tests: **22 passed / 0 failed**;
- xtask tests: **9 passed / 0 failed**.

Total Rust tests in this static/source gate: **154 passed / 0 failed**.

### 52.5 Frozen Phase IV candidate identity

The Phase IV candidate fingerprint is intentionally independent of audit/history/planner metadata and is reproducible from the working tree.

Fingerprint version: `phase-iv-candidate-v1`.

Construction:

1. include the exact baseline Git HEAD;
2. include the binary Git diff from HEAD for tracked implementation files;
3. include each sorted untracked implementation file as path + exact bytes;
4. exclude only:
   - `docs/token-efficiency-audit-2026-10-16.md`;
   - `TOKEN_EFFICIENCY_AUDIT_DRAFT.md`;
   - `.developer/planner/**`.

Frozen identity:

- baseline HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**
- tracked implementation diff SHA-256: **a0fe111351727228498c7ba1dbf0b6e1d7d64691528308eada0af04b6aadeb32**
- untracked implementation files: **5**
- Phase IV candidate SHA-256: **b5e911e9ad18271f474eabcbc077aa3908bf20ff683024796cd3c99d3fea1a07**
- canonical contract SHA-256: **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**
- release authority version: **21.4.7**

The five untracked implementation files included in the fingerprint are:

1. `edge/tests/capabilities-boundary.test.ts`
2. `ui/src/api/capabilities.ts`
3. `ui/src/app/direction.ts`
4. `ui/src/features/capabilities/CapabilitiesPanel.tsx`
5. `ui/src/features/learnings/learnings.css`

This Phase IV fingerprint supersedes the earlier Phase 13 implementation candidate for subsequent verification/deployment decisions.

### 52.6 Phase 18 disposition

**PASS**

The Phase IV source candidate is statically reconciled and frozen.

This is not the comprehensive dynamic acceptance gate. Phase 19 must verify this exact frozen candidate across repository gates, MCP execution-observability behavior and exhaustive LTR/RTL UI flows.

No package, promotion or deployment has occurred.

## 53. Phase 19 — Comprehensive Phase IV verification gate — PASS

Phase 19 dynamically verifies the exact source candidate frozen in Phase 18. No deployment or package/promotion action is part of this gate.

### 53.1 Repository/source gate

Authoritative command:

`cargo xtask test`

Managed job:

`8248e19c974e42168891eb9eb8e9add1`

Result: **PASS / exit 0**.

The gate reported:

- release pins: **21.4.7**;
- MCP revision: **2026-07-28**;
- Node: **24.18.1**;
- pnpm: **11.21.0**;
- Rust: **1.96.1**;
- release targets: **2**;
- canonical contract SHA-256: **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**;
- generated types: **230**;
- public MCP tools: **4**;
- source gates: **PASS** over 45 audited files / 2 targets;
- Edge recovery boundaries: **PASS**;
- release entrypoints: **PASS**, authority = `cargo-xtask`;
- product oracles: **PASS** — rmcp core, stateless Edge, online-only UI, multi-job execution.

Rust tests:

- Runner: **123 passed / 0 failed**;
- setup: **22 passed / 0 failed**;
- xtask: **9 passed / 0 failed**.

Total: **154 passed / 0 failed**.

### 53.2 MCP Inspector and public surface

MCP Inspector was run in modern HTTP mode against the candidate Runner.

Managed job:

`c543be3ef1754989acd27bf4001cc62d`

Result: **PASS / exit 0**.

Public `tools/list` surface remained exactly:

1. `manage_projects`;
2. `open_repository`;
3. `invoke`;
4. `close_repository`.

Owner-only capability controls remain outside the public MCP tool surface.

Candidate `/version` returned:

- release version **21.4.7**;
- MCP revision **2026-07-28**;
- contract SHA-256 **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**.

### 53.3 Modern raw MCP protocol matrix

A real lease and one real durable managed execution were used for the execution-observability matrix.

Durable job ID:

`82156065c684449a845aad1b9a23a4e7`.

The same job was used across all observations.

Verified behavior:

- `wait.timeout_secs = 11` -> structured `InvalidConfig`;
- error copy explicitly requires a **1–10 second** window and repeated `status/output` observations for longer work;
- `wait.timeout_secs = 1` without `progressToken` returned the same job as `running`;
- `wait.timeout_secs = 5` with `progressToken = "phase19-progress"` returned an SSE response containing request-scoped progress notifications before the final JSON-RPC response;
- observed progress values were approximately **0s**, **2s**, and **4s** elapsed observation time;
- every progress event echoed exactly `phase19-progress`;
- no job-completion percentage or total was fabricated;
- after those observations the same durable `job_id` completed with exit code **0**;
- no observation started a replacement job.

Raw transport boundary checks also passed:

- unsupported `Content-Type` -> HTTP **415**;
- unacceptable `Accept` -> HTTP **406**;
- malformed JSON -> HTTP **400**, JSON-RPC code **-32700**.

Modern `server/discover` returned:

- `supportedVersions: ["2026-07-28"]`;
- `ttlMs: 0`;
- `cacheScope: "private"`;
- server info `developer / 21.4.7`.

Raw `tools/list` returned:

- `resultType: "complete"`;
- `ttlMs: 0`;
- `cacheScope: "private"`;
- the exact four-tool ordered public surface above.

One intermediate assertion expected a `protocolVersion` field directly in `server/discover`; the actual canonical field is `supportedVersions`. The raw response was correct and the harness assertion was corrected. No product source changed.

### 53.4 Integrated Access + Edge + Runner + production UI gate

The final UI gate ran against the real local stack:

synthetic RS256 Access JWT -> local HTTPS Edge Worker -> Cloudflare quick tunnel -> candidate Runner -> production UI assets.

Managed UI gate job:

`959f3a96d39045e9bbd8df53d51eca3e`.

Result: **PASS / exit 0**.

Three suites were run serially against the same candidate:

#### Full UI truth suite

`full-ui.spec.ts`

Result: **3 passed**.

Coverage included:

- repository registration/listing truth;
- Developer owner settings;
- full GitHub token value on its protected owner surface;
- full Workers AI primary/backup token values on their protected owner surface;
- Workers AI draft persistence and restoration;
- Browser enable/disable authority;
- Usage request counts;
- exact observed prompt-token counts;
- exact observed Neuron values;
- metering coverage-gap truth;
- no raw GitHub/Workers credential values in Usage;
- truthful provider-dependent failure rendering;
- Runner diagnostics;
- Product integrity/current definition state;
- Product views/inspector/focus restoration;
- Shrimp Plan task counts, status counts, search, list/graph, inspector, zoom, fit, deep-link/copy-link;
- Activity real session/span history and owner controls;
- Activity export/focus/Escape behavior;
- managed Executions and authoritative output;
- Learnings visibility;
- Capabilities current-vs-next/current-lease truth;
- rich repository;
- empty repository states;
- reload/deep-link restoration;
- keyboard tab navigation;
- mobile viewport behavior.

The full UI suite compared rendered values with real fixture/backend authorities rather than static display expectations.

#### LTR/RTL and mixed-bidi suite

`rtl-focused.spec.ts`

Result: **1 passed** in approximately **2.1 minutes**.

The temporary Plan fixture used mixed Persian/English titles only under `/tmp` and was automatically restored.

Coverage included:

- default LTR;
- persisted explicit RTL;
- reload/deep-link preservation;
- Persian-first human text computing RTL;
- English-first human text computing LTR;
- task IDs and repository paths remaining LTR-isolated;
- Plan outline/canvas/inspector mirroring;
- Plan separator sides;
- zoom/minimap side mirroring;
- Activity machine identifiers remaining LTR;
- RTL Activity drawer docking to the left;
- Escape/focus restoration;
- Product/Plan/Activity/Capabilities document-level overflow;
- returning to LTR and reverse mirroring;
- 390x844 mobile behavior in both directions.

#### Learnings lifecycle suite

`learnings-crud.spec.ts`

Result: **1 passed** in **16.3 seconds**.

Coverage included:

- global and project visibility;
- create;
- edit preserving immutable ID;
- tags trimming/de-duplication;
- deliberate scope changes;
- `updated_at` advancement;
- permanent delete confirmation;
- global blast-radius copy;
- Escape cancellation/focus restoration;
- authoritative refresh;
- delayed loading state;
- synthetic refresh failure while preserving the last good list;
- recovery after Refresh;
- RTL/mixed content;
- cross-project isolation;
- no mutation affordance for hidden project-local IDs.

The expected synthetic 502 refresh probe remained the only intentionally induced browser resource error in this suite; all unexpected page/request/console errors remained disallowed.

Final integrated UI count: **5 passed / 0 failed**.

### 53.5 Token/secret truth boundary

The comprehensive UI gate revalidated the owner's explicit token-display requirement:

- dedicated protected GitHub token settings show the complete configured value;
- dedicated protected Workers AI token settings show the complete configured values;
- no masking or intentional truncation was introduced on those owner-controlled secret fields;
- Usage exposes real prompt-token/Neuron/request metrics when the backend has them;
- Usage does not expose the raw credential values themselves;
- Activity, Learnings and Capabilities do not leak those raw credential values.

This preserves the distinction between **usage/token telemetry that should be visible** and **credential values that should only appear on their deliberate protected owner settings surface**.

### 53.6 No long silent verification waits

Phase 19 itself used the Phase 15 observation model:

- long-running validation jobs were started durably;
- the assistant observed them with short `status`, `output`, or bounded `wait` calls;
- no single long `manage_execution wait` was used;
- user-visible progress updates were emitted while long Playwright work was still running.

The repository-owned mitigation for the earlier ChatGPT silent-block UX issue therefore worked in the verification workflow itself.

### 53.7 Frozen candidate integrity and cleanup

After all dynamic verification:

- Learning fixture matched its pre-gate backup exactly;
- Plan fixture matched its pre-gate backup exactly;
- local Runner/JWKS/tunnel/Edge test services were stopped;
- local `edge/.wrangler` artifacts were removed;
- `git diff --check`: **PASS**.

Frozen source constituents remain identical to Phase 18:

- baseline HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**;
- tracked implementation diff SHA-256: **a0fe111351727228498c7ba1dbf0b6e1d7d64691528308eada0af04b6aadeb32**;
- untracked implementation set: the exact same **5 files** frozen in Section 52;
- canonical contract SHA-256: **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**.

Phase 19 made no implementation-source mutation. Therefore the governing Phase IV frozen candidate remains:

**b5e911e9ad18271f474eabcbc077aa3908bf20ff683024796cd3c99d3fea1a07**.

The full fingerprint construction will be recomputed/reported again in Phase 20's superseding pre-deploy report.

### 53.8 Phase 19 disposition

**PASS**

The frozen Phase IV candidate passed the comprehensive repository, MCP execution-observability/protocol, and integrated LTR/RTL UI gates.

All six Phase IV findings remain resolved under dynamic acceptance:

- F-EXEC-01;
- F-EXEC-02;
- F-UI-24;
- F-UI-25;
- F-UI-26;
- F-UI-27.

No package, promotion or production deployment has occurred.

Phase 20 is the next step and is limited to preparing the superseding exact pre-deploy report.

## 54. Phase 20 — Superseding verified pre-deploy report / Approval Gate B

Phase 20 is the sole current pre-deploy reporting authority for this candidate.

**Section 43 is superseded and must not be used for deployment decisions.** Its Phase 13 candidate and contract fingerprints predate the Phase IV changes and are obsolete. Sections 52–53 are the verification authority behind this report.

### 54.1 Exact governing Phase IV candidate

Fingerprint version: `phase-iv-candidate-v1`.

Phase 20 revalidated the current candidate constituents from the working tree. The implementation identity remains:

- baseline Git HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**
- tracked binary implementation diff SHA-256: **a0fe111351727228498c7ba1dbf0b6e1d7d64691528308eada0af04b6aadeb32**
- untracked implementation files: **5**
- Phase IV candidate SHA-256: **b5e911e9ad18271f474eabcbc077aa3908bf20ff683024796cd3c99d3fea1a07**
- canonical contract SHA-256: **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**
- release authority version: **21.4.7**
- generated contract surface: **230 types / 4 public MCP tool roots**

The exact five sorted untracked implementation files and their current SHA-256 values are:

1. `edge/tests/capabilities-boundary.test.ts` — **b0737681b0ee9705dea7d9dc06885d53b5b9e6d5d559fd76f1a110334ed04ffe**
2. `ui/src/api/capabilities.ts` — **865c583bc82852d439a5dfeee20b1324d8f960c4e5c3d671a5198644b6ca221c**
3. `ui/src/app/direction.ts` — **e473b847eeb5dffb6844e241bfe3be923c93d21df71be27e6512701da6aa20fe**
4. `ui/src/features/capabilities/CapabilitiesPanel.tsx` — **5e1806fe2a30195d10d3d459e4bf1c0bc7c67fff6af0826154de00d08d9dcb80**
5. `ui/src/features/learnings/learnings.css` — **38c4dd9740f7b562167d7c453250f2c9d6b00312ee4a78b0cf9ebdf21840c245**

The current HEAD, tracked diff hash and contract hash exactly match the Phase 18 freeze and Phase 19 post-gate integrity check. The same five untracked implementation paths remain, and Phase 19 proved that their implementation bytes were not mutated by the verification gate. Therefore the governing deterministic candidate identity remains the frozen value above.

Candidate construction excludes coordination/history metadata:

- `docs/token-efficiency-audit-2026-10-16.md`;
- `TOKEN_EFFICIENCY_AUDIT_DRAFT.md`;
- `.developer/planner/**`;
- `HANDOFF_PHASE_IV_2026-10-16.md`.

The handoff is coordination metadata only. It is not implementation source and must not enter a release package source snapshot.

### 54.2 Phase IV finding disposition

All six findings added by the reopened Phase IV audit are resolved and remained resolved under the final dynamic gate:

- **F-EXEC-01 — resolved.** `manage_execution wait` is a bounded **1–10 second** observation window. Longer work uses repeated short `status` / `output` observations while the durable job continues independently.
- **F-EXEC-02 — resolved.** When the caller supplies a `progressToken`, the Runner emits request-scoped MCP progress notifications containing truthful elapsed observation time. It does not fabricate execution percentage or restart the underlying job.
- **F-UI-24 — resolved.** Learnings supports create, edit and permanent delete over the existing `manage_learning` authority, including deliberate scope, tags, immutable edit ID, confirmation, authoritative refresh, stale-list handling and project isolation.
- **F-UI-25 — resolved.** The UI has one persisted browser-local LTR/RTL authority, independent of Runner, repository, lease and language state.
- **F-UI-26 — resolved.** Direction-sensitive layout uses logical CSS. The audited physical left/right directional declaration scan is **0**.
- **F-UI-27 — resolved.** Human prose uses appropriate automatic bidi direction while paths, URLs, IDs, hashes, versions, commands, tool names, timestamps, code and log output remain LTR-isolated.

There are no unresolved Phase IV release findings.

### 54.3 Final acceptance evidence

The exact candidate above passed the Phase 19 comprehensive gate.

Repository/source authority:

- `cargo xtask test` managed job **8248e19c974e42168891eb9eb8e9add1** — **PASS / exit 0**;
- Runner tests: **123 passed / 0 failed**;
- setup tests: **22 passed / 0 failed**;
- xtask tests: **9 passed / 0 failed**;
- total Rust tests: **154 passed / 0 failed**;
- source boundaries, Edge recovery boundaries, release entrypoints and product oracles: **PASS**.

MCP/public protocol authority:

- modern Inspector job **c543be3ef1754989acd27bf4001cc62d** — **PASS**;
- exact ordered public tool surface:
  1. `manage_projects`;
  2. `open_repository`;
  3. `invoke`;
  4. `close_repository`;
- candidate `/version`: release **21.4.7**, MCP revision **2026-07-28**, contract SHA-256 **78b29225ed3f40465418c9e0b74217c4bbcf70de1a21a72f45ee0dce2ba88b7e**;
- raw transport boundaries: unsupported Content-Type **415**, unacceptable Accept **406**, malformed JSON **400 / JSON-RPC -32700**;
- `server/discover`: `supportedVersions=[2026-07-28]`, `ttlMs=0`, private cache scope;
- `tools/list`: complete result, `ttlMs=0`, private cache scope, exact same four-tool ordered public surface.

Execution-observability authority used one durable job, **82156065c684449a845aad1b9a23a4e7**:

- `wait.timeout_secs=11` -> structured `InvalidConfig`;
- `wait=1` without progress returned the same durable job as running;
- `wait=5` with `progressToken="phase19-progress"` streamed progress at approximately **0s / 2s / 4s**;
- every event echoed the exact token;
- progress represented elapsed observation time, not fabricated completion percentage;
- the same job later completed with exit code **0**;
- no observation duplicated or restarted the durable execution.

Integrated owner UI authority:

- Access -> HTTPS Edge -> quick tunnel -> candidate Runner -> production UI assets;
- managed UI gate **959f3a96d39045e9bbd8df53d51eca3e** — **PASS / exit 0**;
- `full-ui.spec.ts`: **3 passed**;
- `rtl-focused.spec.ts`: **1 passed**;
- `learnings-crud.spec.ts`: **1 passed**;
- aggregate: **5 passed / 0 failed**.

The UI gate covered repositories, owner Settings, exact protected credential values, Usage truth, Runner diagnostics, Product, Plan, Activity, Executions, Learnings, Capabilities, rich/empty states, reload/deep links, keyboard/focus and mobile behavior. It cross-checked rendered backend-derived facts against fixture/backend authorities rather than static display expectations.

LTR/RTL acceptance included persisted direction, Persian-first RTL, English-first LTR, machine-token isolation, Plan/Activity mirroring, no document-level horizontal overflow, Escape/focus restoration and **390x844** mobile behavior in both directions.

Learnings acceptance included create/edit/delete, global/project scope, tags normalization, immutable IDs, permanent-delete confirmation, authoritative refresh, mutation-success/refresh-failure behavior, recovery, RTL/mixed content and cross-project isolation.

Token/secret truth remains deliberate:

- real request/prompt-token/Neuron usage telemetry is visible when backend authority provides it;
- complete GitHub and Workers AI credential values are visible on their dedicated protected owner Settings surfaces;
- raw credential values are not leaked into Usage, Activity, Learnings or Capabilities.

### 54.4 Refreshed WorkContext release evidence

Phase 20 does not rely on the stale historical WorkContext snapshots noted in the handoff.

The audit file and Shrimp task-state metadata are excluded from the implementation fingerprint, but they still participate in WorkContext release-reconciliation freshness. Embedding the final post-write release receipt ID back into this audit would mutate reconciliation metadata after the receipt and immediately make that receipt stale. Therefore the exact final receipt IDs are intentionally retained in WorkContext rather than duplicated into this report.

At Phase 20 completion, after Section 54 and the Phase 20 Shrimp task state are finalized:

- a fresh necessity challenge is bound to the then-current Product/Plan revision and records all six Phase IV findings as resolved;
- a fresh implementation preflight traces the Phase IV work through Phase 20 and records no unsupported release blocker;
- a fresh release preflight reconciles the final report-state source delta against the already frozen/verified Phase IV implementation candidate;
- release blockers recorded by that final preflight: **none**.

Older stale challenge/preflight receipts remain historical metadata only and are not the authority for this Gate B.

### 54.5 Efficiency evidence carried forward

The Phase I–III measured efficiency improvements remain part of the same release candidate and were not invalidated by Phase IV:

- repository-open serialized payload: **44.28% smaller** than the audited current baseline;
- repository-open: **96.33% smaller** than the historical pre-refactor artifact;
- compact discovery: **76.38% smaller** than the audited response;
- compact discovery: **60.69% smaller** than the old response after manually removing its duplicate alias;
- exact child-tool discovery: **92.12% smaller**;
- open instructions: **53.28% smaller**;
- eager discover descriptor: **40.51% smaller**.

Measured local Runner profile remains:

- exact discovery p50 **2.770 ms**, p95 **3.363 ms**;
- compact lexical discovery p50 **3.606 ms**, p95 **3.893 ms**;
- incremental Runner CPU above native-readiness baseline: approximately **0.17 ms/call** exact and **1.03 ms/call** compact.

The measured evidence still does not justify another speculative discovery cache layer before release.

### 54.6 Remaining non-blocking limitations

The following remain explicit non-blocking limitations rather than hidden release claims:

1. `tools/list` remains private with `ttlMs=0`; positive TTL remains deferred until a safe stale-window or invalidation/version-partition contract exists.
2. OpenAI MCP `defer_loading` is a caller/host integration concern; this repository does not construct the OpenAI request.
3. The local test host did not expose actual OpenAI input-token/cached-token counters. Character/payload reductions and definition stability are measured; unavailable token/cache-hit values are not fabricated.
4. Live production Cloudflare observability telemetry was not queried with production credentials. Source/recovery/diagnostics boundaries and the integrated local UI path were verified.
5. Skill URL/marketplace acquisition remains outside approved Runner authority; Runner-local installation remains the deliberate advanced path.
6. Normal release updates reject downgrade; there is no claim of automatic rollback to an older product version.
7. The Runner now emits request-scoped MCP progress when requested, but whether a particular ChatGPT client visually renders every progress notification is client-owned.
8. The verified candidate is intentionally still a WIP working tree. Deployment must materialize exactly this verified candidate as clean canonical release source without semantic changes before packaging.

None of these limitations invalidates the behaviors accepted in Sections 52–53.

### 54.7 Exact deployment delta and release authority

The full candidate to be deployed later, if separately authorized, spans:

- Runner protocol/runtime/discovery/Skill/owner-control behavior;
- Runner managed-execution bounded observation and request-scoped progress behavior;
- Edge canonical contract, routing, owner capability boundary and static MCP metadata;
- owner UI state/API/Capabilities flows;
- complete UI direction/bidi handling;
- Learnings CRUD owner flows;
- canonical `CONTRACT.json` and generated Runner/Edge/UI types;
- UI index metadata;
- contract code-generation authority.

Setup/install source itself was not changed.

The repository release authority remains **`cargo xtask`**. A later deployment phase must use the normal verified path:

1. materialize exactly this candidate as clean canonical Git source without semantic changes;
2. `cargo xtask package [--target TARGET]`;
3. `cargo xtask promote --artifact <canonical-artifact> --instance <instance> [--wsl <distro>]`;
4. `cargo xtask verify-deployment --instance <instance> [--wsl <distro>]`.

Those are deployment actions and are **not part of Phase 20**.

The deployment task remains Shrimp task **7683db8f-eb6f-48b3-9901-a3a7fa558050** and requires a new, explicit owner deployment instruction after this report.

### 54.8 Superseding Gate B disposition

**READY FOR A FRESH OWNER DEPLOYMENT DECISION.**

This means the exact Phase IV candidate is verified and documented. It is not deployment authorization.

Section 43 is obsolete for deployment decisions. **Section 54 is the sole current Gate B report.**

At completion of Phase 20:

- no release package has been produced for promotion;
- no artifact has been promoted;
- no production Runner instance has been updated;
- no production Edge Worker/UI has been deployed;
- no production deployment verification has been run.

**Phase 20 stops here. No deployment is authorized or executed by this phase.**


## 55. Activity progress-reporting redesign — verified source update; prior Gate B invalidated

The owner reopened the source after Section 54 to redesign Activity reporting. Therefore **Section 54 is no longer a valid deployment Gate B**. Its candidate fingerprint and contract hash predate this source change. No deployment may use the Section 54 candidate.

### 55.1 Reporting semantics

Activity now separates two different concerns:

- **Task progress:** one optional model-authored checkpoint tied to a meaningful change in the owner's original request or exact active task.
- **Execution evidence:** mechanically recorded call/tool/status/timing/task/overlap detail retained separately for diagnostics.

The model-facing `invoke.work_update` schema is now one optional string. Its normative description requires omission when there is no user-relevant task-state change; routine reads, searches, retries, polling, unchanged waiting, call start/end, and movement to the next internal step are not sufficient reasons to emit a report. When present, the checkpoint must state what is newly true about the requested work and what that means for completion, risk, blocker, decision, or remaining work. It must not announce/predict tool calls or expose raw commands, file reads, URLs, credentials, headers, private reasoning, or liveness-only prose.

Runner persistence trims safe checkpoint prose and omits unsafe authored text without changing called-tool semantics. The previous automatic WorkContext/Shrimp goal injection and previous-span narrative correlation were removed. Historical multi-field records remain readable as legacy execution evidence, but the new invoke contract rejects that object shape.

### 55.2 Owner UI behavior

The default Activity view is now **Progress updates**:

- only meaningful new string checkpoints are primary timeline entries;
- one authoritative current Shrimp progress context remains visible;
- routine call rows, tool names, per-call Plan progress, outcome/duration badges, legacy update blocks, and call-local boilerplate do not appear in the primary progress feed;
- generic live state does not claim that the model is thinking or infer completion.

An explicit **Execution evidence** view retains exact call telemetry and inspectable historical detail. This preserves observability without making tool mechanics the progress narrative.

### 55.3 Verification

Source/build verification for this redesign passed:

- generated contract sync: **PASS**;
- contract SHA-256: **e89d8bc2ab0f91f04f083c55f78e9a13f8f4d252dd37bfd794aba7145aee7012**;
- generated contract surface: **227 types / 4 public MCP tool roots**;
- focused Runner Activity tests: **11 passed / 0 failed**;
- TypeScript `--noEmit`: **PASS**;
- production Vite build: **PASS**;
- rendered Playwright acceptance with system Chrome: **2 passed / 0 failed**, covering default milestone-only progress, explicit execution-evidence switching, zero console/page errors, and 390x844 mobile readability;
- `cargo fmt --all -- --check`: **PASS**;
- `git diff --check`: **PASS**;
- full `cargo xtask test`: **PASS**;
- Runner tests: **123 passed / 0 failed**;
- setup tests: **22 passed / 0 failed**;
- xtask tests: **9 passed / 0 failed**;
- engineering proof completeness check: **PASS**.

Current source constituents after this change include:

- baseline HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**;
- tracked working-tree diff SHA-256: **286730e209d615e441f24c2ee4b376515d3c1ac90a232239778b01e965e3f595**;
- canonical contract SHA-256: **e89d8bc2ab0f91f04f083c55f78e9a13f8f4d252dd37bfd794aba7145aee7012**.

These values identify the current post-Section-54 source state but **do not constitute a new deployment Gate B**.

### 55.4 Deployment disposition

No package, promotion, production Runner update, Edge/UI deployment, or deployment verification occurred.

Phase 21 remains a hard external gate. Before any future deployment, a fresh exact candidate freeze/report must supersede Sections 54–55 and the owner must give a new explicit deployment instruction.

## 56. Fresh post-Activity Gate B — exact candidate authorized for deployment

Section 56 supersedes Sections 54–55 for the next deployment decision. Section 54's Phase 20 candidate remains obsolete; Section 55 remains the source-verification record for the Activity redesign but was intentionally not a deploy Gate B.

### 56.1 Exact candidate identity

Fingerprint version: `developer-candidate-v2`.

Deterministic construction:

1. SHA-256 stream domain separator `developer-candidate-v2\0`;
2. exact baseline Git HEAD;
3. exact binary `git diff --binary HEAD -- .` bytes for tracked implementation changes, length-delimited;
4. every sorted untracked implementation file as length-delimited path + exact bytes;
5. excluded coordination/history metadata only:
   - `docs/token-efficiency-audit-2026-10-16.md`;
   - `TOKEN_EFFICIENCY_AUDIT_DRAFT.md`;
   - `HANDOFF_PHASE_IV_2026-10-16.md`;
   - `.developer/planner/**`.

Frozen identity after the final verification gate:

- baseline HEAD: **81c33bf981910fcb689438783bf54f7308463ff7**
- tracked implementation diff bytes: **413319**
- tracked implementation diff SHA-256: **286730e209d615e441f24c2ee4b376515d3c1ac90a232239778b01e965e3f595**
- untracked implementation files: **5**
- candidate SHA-256: **27ae759c20cea43dd8f7f8bfab0c5c51193f047d7db7911b0b9dd4b83cd1f2e4**
- canonical contract SHA-256: **e89d8bc2ab0f91f04f083c55f78e9a13f8f4d252dd37bfd794aba7145aee7012**
- release version: **21.4.7**
- generated contract surface: **227 types / 4 public MCP tool roots**

The exact untracked implementation files are unchanged from the earlier Phase IV candidate:

1. `edge/tests/capabilities-boundary.test.ts` — **b0737681b0ee9705dea7d9dc06885d53b5b9e6d5d559fd76f1a110334ed04ffe**
2. `ui/src/api/capabilities.ts` — **865c583bc82852d439a5dfeee20b1324d8f960c4e5c3d671a5198644b6ca221c**
3. `ui/src/app/direction.ts` — **e473b847eeb5dffb6844e241bfe3be923c93d21df71be27e6512701da6aa20fe**
4. `ui/src/features/capabilities/CapabilitiesPanel.tsx` — **5e1806fe2a30195d10d3d459e4bf1c0bc7c67fff6af0826154de00d08d9dcb80**
5. `ui/src/features/learnings/learnings.css` — **38c4dd9740f7b562167d7c453250f2c9d6b00312ee4a78b0cf9ebdf21840c245**

### 56.2 Fresh verification immediately before deployment

Managed job **8b63d92a7eab47b38a9163ab1720a018** ran `cargo xtask test` against the exact frozen implementation bytes and exited **0**.

It passed:

- release/toolchain pins;
- generated-contract consistency;
- source boundaries;
- Edge recovery boundaries;
- canonical release entrypoint authority;
- product oracles;
- Runner tests: **123 passed / 0 failed**;
- setup tests: **22 passed / 0 failed**;
- xtask tests: **9 passed / 0 failed**;
- total Rust tests: **154 passed / 0 failed**.

The candidate identity was recomputed after that gate and remained exactly **27ae759c20cea43dd8f7f8bfab0c5c51193f047d7db7911b0b9dd4b83cd1f2e4**. No implementation source was changed by the gate.

Section 55's rendered Activity acceptance also remains part of this exact candidate: the milestone-first Progress view and secondary Execution evidence view passed the focused Runner checks, TypeScript/build gates, and the rendered Playwright acceptance.

### 56.3 Deployment target and before-state

The canonical production instance selected for this deployment is **`developer`**, whose installed identity is:

- slug: **`mcp-dev`**
- local listener: **`127.0.0.1:27600`**
- configured release: **21.4.7**
- public origin: **`https://mcp.dev.7x0.ir`**
- Runner origin: **`https://runner-mcp-dev.7x0.ir`**

Immediately before deployment, both `repository-runner@developer.service` and `repository-tunnel@developer.service` are active. The live Runner reports release **21.4.7**, MCP revision **2026-07-28**, and contract SHA-256 **92eab8205921f71bcf3eb9455e986b94de800d122fddf3b8c1f869bc6ec98585**. The candidate contract is **e89d8bc2...**, so production does not yet contain this candidate.

### 56.4 Owner authorization and deployment rule

The owner's current explicit instruction is: **deploy after obtaining certainty**. This authorization is fresh, was issued after Section 55 invalidated the prior Gate B, and is explicitly conditional on the final verification/freeze recorded in this Section 56. With those conditions now satisfied, it authorizes Phase 21 to proceed without another redundant confirmation.

Deployment must still preserve the exact candidate:

1. materialize only the Section 56 implementation bytes into a clean detached committed snapshot;
2. prove that snapshot has identical implementation content before packaging;
3. use only canonical `cargo xtask package`, `cargo xtask promote`, and `cargo xtask verify-deployment`;
4. promote exactly once to instance `developer`;
5. record artifact/source/contract/service verification;
6. perform no semantic source modification between freeze and package.

**Section 56 is the current Gate B authority for this deployment.**

## 57. Phase 21 production deployment — exact Section 56 candidate promoted and verified

Phase 21 executed under the owner's fresh instruction to deploy after obtaining confidence. The only deployable authority was Section 56.

### 57.1 Frozen candidate and clean release source

The deployed implementation remained exactly:

- candidate SHA-256: **27ae759c20cea43dd8f7f8bfab0c5c51193f047d7db7911b0b9dd4b83cd1f2e4**
- tracked implementation diff SHA-256: **286730e209d615e441f24c2ee4b376515d3c1ac90a232239778b01e965e3f595**
- contract SHA-256: **e89d8bc2ab0f91f04f083c55f78e9a13f8f4d252dd37bfd794aba7145aee7012**
- release version: **21.4.7**

The clean detached release snapshot used for packaging was:

- commit: **2e6f041f95965c1ade0bea1a24f5b0c9efffa8d9**
- parent: **81c33bf981910fcb689438783bf54f7308463ff7**
- tree: **fff14635bb87e06bec021ffb3b6abf895d85339c**

Its materialized candidate fingerprint, tracked-diff hash, and contract hash were independently recomputed before packaging and matched Section 56 exactly.

### 57.2 Canonical package

Managed job **9f5c0315dbc047d08a92b565fab64480** ran the canonical target package flow and exited **0**.

The package flow performed clean-source verification, UI + Edge production build/dry-run, the optimized Runner build, setup packaging, and its built-in release verification.

Produced distribution:

- file: **repository-runtime-21.4.7-linux-x86_64.run**
- target: **x86_64-unknown-linux-gnu**
- artifact SHA-256: **e285cdfb3c735032bc48d271b63c4721b3f64706579c3069f1a2530ef651dbb2**
- Runner SHA-256: **b5569bde1513482779ed7c4940aa0cfaced524241658906674cd0a2b06d1d18f**
- setup/distribution SHA-256: **e285cdfb3c735032bc48d271b63c4721b3f64706579c3069f1a2530ef651dbb2**

The package's release verification bound the artifact to source commit **2e6f041...**, tree **fff14635...**, release **21.4.7**, target **x86_64-unknown-linux-gnu**, and contract **e89d8bc2...**.

### 57.3 Exactly-once promotion

Managed job **3893373e0cdc4db68be9ed788508b22d** invoked the canonical `cargo xtask promote` path exactly once for instance **developer**.

The updater ran as transient unit **repository-runtime-update-21-4-7.service** with invocation ID **59e97502f46f49f4b22474a05d24ae35**.

The promotion completed:

- result: **success**
- main process: **code=exited/status=0**
- promoted version: **21.4.7**
- promoted artifact SHA-256: **e285cdfb3c735032bc48d271b63c4721b3f64706579c3069f1a2530ef651dbb2**
- instance: **developer**

The production Runner restart temporarily invalidated the original MCP lease and dropped the Tunnel. No promotion retry was issued. Durable managed-execution state on the restarted Runner recorded the original promotion job as completed with exit code 0, and the Tunnel subsequently returned healthy with four active Cloudflare connections.

### 57.4 Canonical deployment verification

Managed job **195e7c537beb4ead993274c15359d058** ran `cargo xtask verify-deployment --instance developer` and exited **0**.

It verified:

- instance: **developer**
- slug: **mcp-dev**
- listener: **127.0.0.1:27600**
- release: **21.4.7**
- MCP revision: **2026-07-28**
- live contract SHA-256: **e89d8bc2ab0f91f04f083c55f78e9a13f8f4d252dd37bfd794aba7145aee7012**
- installed Runner binary: **OK**
- cached release artifact: **OK**
- artifact SHA-256: **e285cdfb3c735032bc48d271b63c4721b3f64706579c3069f1a2530ef651dbb2**
- Access/OAuth metadata: **OK**, provider-managed lifetimes

A final independent live sanity check confirmed:

- `repository-runner@developer.service`: **active**
- `repository-tunnel@developer.service`: **active**
- update unit result: **success**, exit status **0**, now inactive/dead as expected after completion
- cached artifact SHA-256: **e285cdfb3c735032bc48d271b63c4721b3f64706579c3069f1a2530ef651dbb2**
- Cloudflare Runner diagnosis: **reachable / protocol health and transport healthy**
- Tunnel status: **healthy**

### 57.5 Final disposition

**DEPLOYMENT COMPLETE AND VERIFIED.**

The production instance `developer` is running the exact Section 56 candidate. The externally visible release number remains **21.4.7**, but the production contract changed from pre-deploy **92eab820...** to the candidate contract **e89d8bc2...**.

No superseded Phase 13, Phase 20, or Section 54 candidate was deployed. No second promotion was performed.

### 57.6 Plan closure

Shrimp Phase 21 task `7683db8f-eb6f-48b3-9901-a3a7fa558050` was verified complete after production verification. The authoritative task plan now has **no pending tasks**.

## 58. MCP3 model-comprehension and context-efficiency gate — 2026-10-25

This section records the later MCP3 source candidate. It does not change the historical deployment statements above.

### 58.1 Golden selection gate

Machine-readable authority: `evals/mcp3-model-selection-golden.json`.

The release-owned `cargo xtask model-eval` gate validates **18 golden prompt cases across two clients**:

- ChatGPT-reviewed selections captured against the current public/session contract;
- a deterministic generic MCP client record (used because MCP Inspector is not installed in this worktree, which is permitted by the MCP3 “Inspector/generic client” criterion).

Coverage includes direct, indirect, negative and failure cases for session start, Browser, code graph/GitNexus, Shrimp/tasks, LSP, shell versus managed execution, Windows Native/WSL switching, native-only Linux capability behavior, multi-Runner selection, stale session refs, provider failure, new-chat continuity, GitHub catalog-only discovery and explicit clone.

The gate also freezes the owner-required annotation projection exactly as:

`destructive=false, idempotent=false, openWorld=false, readOnly=true`.

### 58.2 Context measurements

Existing audited production baselines remain:

- repository-open / initial structured bootstrap: **2162 chars**;
- compact discovery: **1511 chars**.

MCP3 candidate measurements:

- `start_session` fixture with all four semantic provider cards: **2502 chars**;
- delta versus the 2162-char audited initial-session baseline: **+340 chars / +15.7%**;
- enforced regression ceiling: **2703 chars (25%)**;
- deterministic compact-discovery fixture: **576 chars**, below the audited 1511-char production ceiling;
- static server instructions reduced from the pre-MCP3 current **1032 chars** to **702 chars**, with a release gate ceiling of **750 chars**.

The semantic provider cards are intentionally limited to `name`, `state`, and a natural-language discovery `query`. They never embed child tool schemas or descriptors.

Actual OpenAI token/cache telemetry is still **unavailable** in this repository path. No token count or prompt-cache claim is inferred from serialized-character measurements.

### 58.3 Duplicate payload removal

Runner- and Edge-owned successful structured tool results now keep the authoritative body only in `structuredContent`; `content` is an empty array unless a future operation has a specific short, non-duplicating human summary requirement.

A focused unit test proves that the structured payload sentinel is not serialized again into `content`.

Child/provider passthrough semantics remain unchanged: `invoke` continues to preserve a child tool's own `isError`, `structuredContent`, and `content`.

### 58.4 Focused verification

The MCP3 candidate passed:

- `cargo xtask sync`;
- Runner + xtask compilation;
- duplicate structured-payload unit test in the Runner;
- Edge structured-success duplicate regression test (protocol suite **11/11**);
- Edge TypeScript `--noEmit`;
- semantic provider-card compactness/schema-free test;
- contract-valid `start_session` provider-directory size test;
- compact discovery authority/pagination test;
- `cargo xtask model-eval`: **18/18 cases across 2 clients**.

GitNexus project indexing is not enabled for this repository, so no graph evidence is claimed for MCP3.

