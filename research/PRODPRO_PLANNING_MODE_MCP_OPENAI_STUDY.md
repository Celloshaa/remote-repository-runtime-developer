# Corrective Study — User-Controlled prodpro Planning Mode in Developer

Status: **SUPERSEDED AS CORE INTEGRATION GUIDANCE** by `research/PRODPRO_MINIMAL_EVOLUTION_TASK_MCP_IMPLEMENTATION_PLAN.md`. Retained as supporting evidence on MCP/OpenAI steering surfaces; Developer-specific mode design is not the final prodpro architecture.

Former status: RESEARCH RESULT — supersedes the prior always-on/selective-mutation framing for activation behavior.

Shrimp task: a4496cbc-3fa6-4ebf-af18-6865ae065229
Date: 2026-10-18

## 1. Question

Can the owner say "planning mode on" and make the model use prodpro for Product planning/refinement while keeping Developer, Shrimp, GitNexus, LSP, browser, shell, Codex inspection and unrelated engineering capabilities available normally?

The desired mechanism is behavioral routing, not a global execution gate.

## 2. Protocol/provider evidence

### MCP 2026-07-28

The modern MCP protocol exposes server discovery, capabilities, instructions, tools, resources, prompts, extensions, and change notifications. It defines no standard field named planning mode, preferred server, or mandatory server.

A custom extension or metadata value can carry an arbitrary mode flag, but it has no model-facing meaning unless the host explicitly consumes it.

Sources:
- https://blog.modelcontextprotocol.io/posts/2026-07-28/
- https://py.sdk.modelcontextprotocol.io/protocol-versions/
- https://ts.sdk.modelcontextprotocol.io/v2/servers/notifications
- https://py.sdk.modelcontextprotocol.io/advanced/extensions/

### OpenAI server instructions

OpenAI documents that ChatGPT and Codex use MCP server instructions together with tool metadata. It explicitly recommends server instructions for guidance that applies across tools, including required tool sequences.

Source:
- https://developers.openai.com/plugins/build/mcp-server

This is model guidance, not host-enforced tool selection.

### OpenAI Skills

OpenAI defines Skills as the workflow layer around tools. The model sees skill name and description and loads full instructions when the request matches.

Sources:
- https://developers.openai.com/plugins/concepts/skills
- https://developers.openai.com/plugins/build/skills
- https://developers.openai.com/api/docs/guides/tools-skills

This is a direct fit for "when planning is active, route Product-planning requests through prodpro."

### Tool metadata

OpenAI says ChatGPT and Codex choose tools using names, descriptions, and parameter documentation. It recommends direct, indirect, edge, and negative prompt evaluation.

Source:
- https://developers.openai.com/plugins/guides/optimize-metadata

Tool metadata steers selection. It does not create mode state.

### OpenAI tool_choice

Responses/Agents APIs can force any tool or a specific MCP tool/server and can constrain allowed tools.

Sources:
- https://developers.openai.com/api/reference/resources/responses/methods/create
- https://developers.openai.com/api/docs/guides/agents-api/tools/mcp

Important boundary:
tool_choice is selected by the host/API caller. A child MCP server cannot set the host's tool_choice on itself.

The MCP connection field required=true means server initialization is required; it does not mean the model must call a tool from that server.

## 3. Current Developer evidence

Developer currently has:
- runtime.json as project/server/Skill membership authority;
- immutable repository leases;
- a ProjectConfig.instructions value;
- open_repository composing release BOOTSTRAP plus project instructions and returning them to the model;
- all leased tools remaining available through discover_tools;
- child MCP tool catalogs captured when the lease is built;
- no current path that subscribes to a child tool-list change and rewrites the immutable lease catalog.

Relevant code:
- runner/src/engineering.rs::bootstrap_instructions
- runner/src/native.rs::open_repository_output
- runner/src/runtime.rs::Runtime::build
- runner/src/runtime.rs::discover_tools
- runner/src/runtime_config.rs::ProjectConfig

Developer already has a clean per-project behavioral instruction injection seam.

## 4. Can an attribute change model behavior?

An arbitrary attribute by itself cannot.

Example:
prodpro_planning_enabled = true

Neither MCP nor OpenAI assigns standard behavior to that value.

But a Developer-owned project attribute can be authoritative runtime configuration that Developer consumes to alter the instructions/workflow metadata presented on the next repository lease.

That state is not Product truth. It is an owner-selected agent behavior preference.

## 5. Alternatives

### A. prodpro server instructions only

Good:
- standard MCP/OpenAI guidance surface;
- suited to cross-tool workflow instructions.

Weakness:
- applies whenever prodpro is connected;
- no Developer owner toggle by itself;
- current Developer does not project each child server's instructions into its own top-level lease instructions.

Conclusion: useful inside prodpro, not sufficient as the mode carrier.

### B. prodpro tool metadata only

Good:
- accurate "use this when..." and "do not use for..." descriptions improve tool selection.

Weakness:
- no stateful on/off mode.

Conclusion: necessary quality layer, not mode state.

### C. prodpro Skill only

Good:
- official OpenAI workflow mechanism;
- description expresses trigger conditions;
- body defines exact tool sequence and evidence rules.

Weakness:
- if always enabled, it does not represent owner on/off intent;
- activation remains behavioral.

Conclusion: best workflow layer, needs a mode carrier.

### D. dynamic tool/schema/list mutation

MCP supports tool-list changes and SDKs can add, remove, enable, disable, or update tools.

Weaknesses here:
- current Developer leases use an immutable child catalog;
- current Developer does not subscribe to child tool-list changes;
- mutating a schema to encode planning state is semantically wrong because schema should describe actual tool arguments;
- hiding unrelated tools violates the owner's requirement.

Conclusion: protocol-capable generally, mismatched and unnecessary here.

### E. OpenAI tool_choice forcing

Good:
- actual host-enforced tool invocation.

Weakness:
- controlled by the inference host/API caller, not by Developer child MCP;
- forcing prodpro for every turn while planning mode is active would be overbroad.

Conclusion: relevant only if a future Developer-owned agent host controls model requests.

### F. Developer project mode + lease instructions + prodpro Skill + metadata

Mechanism:
1. Project config contains a bounded owner mode such as normal or prodpro.
2. User can ask the model to turn planning mode on/off through a dedicated Developer project-config action.
3. On the next repository lease, Developer adds a short mode-specific instruction:
   - Product ideation, meaning, decomposition, graph refinement/completeness, and Product-to-implementation planning should use prodpro first.
   - unrelated engineering and observation use normal Developer tools.
4. prodpro remains a normal child MCP.
5. prodpro exposes a focused Skill whose description matches the Product-planning trigger.
6. prodpro tool descriptions state matching and negative cases.
7. no unrelated Developer capability is removed.

Conclusion: RECOMMENDED.

## 6. Relationship to Shrimp

Developer's release bootstrap already says "Keep Shrimp as task-state authority."

That does not force Shrimp on every request. It tells the model where persistent task state belongs when task-state work is relevant.

prodpro planning mode can use the same architectural idea, but project-scoped and owner-toggleable.

Mode OFF:
- normal Developer behavior;
- prodpro can remain available but is not planning-required.

Mode ON:
- Product-planning/refinement requests route through prodpro;
- unrelated requests remain normal.

## 7. Toggle lifecycle

Current Developer architecture intentionally uses immutable leases and applies project configuration to future leases.

Clean implementation:

planning mode on/off
→ close current repository lease if one is active
→ update project mode
→ reopen repository
→ receive mode-specific instructions with the same normal capability set.

A mutable lease-local flag is technically possible, but it creates a second lifecycle path and cannot retroactively rewrite instructions already delivered to the model. No current evidence justifies that extra complexity.

## 8. State recommendation

Use one bounded Developer project configuration value rather than arbitrary free-text instructions.

Conceptual shape:
planning_mode = normal | prodpro

Exact field name remains an implementation decision.

This is Developer runtime configuration, not Product Profile schema and not Product truth.

## 9. Routing semantics when mode is ON

Use prodpro when the user goal is to:
- define or change Product meaning;
- develop an idea intended to enter the Product;
- refine Product decomposition/hierarchy;
- establish Product requirements, criteria, or decisions;
- assess Product completeness/readiness;
- convert the accepted Product graph into an implementation plan/task projection.

Do not route merely because the request mentions the repository or code.

Ordinary inspection, debugging, logs, Codex monitoring, GitNexus/LSP work and Developer operations remain ordinary Developer work.

Those are evaluation examples, not the policy source. The policy source is the user-goal trigger encoded in the mode-specific instruction and Skill.

## 10. Reliability

This is stronger than a casual prompt because:
- the owner-selected mode is persisted in Developer config;
- Developer injects its instruction at lease open;
- the prodpro Skill description supplies an independent trigger signal;
- prodpro tool descriptions supply another selection signal;
- OpenAI explicitly documents these as workflow/selection surfaces.

It is still behavioral instruction following, not hard host forcing.

Hard forcing for a specific turn would require host-level tool_choice or a separate protected execution requirement.

## 11. Evaluation

Use the OpenAI recommended labelled prompt set.

Test in both modes:
- direct Product-planning request;
- indirect Product-planning request;
- ambiguous Product/code request;
- explicit planning mode on/off;
- negative requests such as Codex inspection;
- ordinary code debugging;
- request that starts as inspection then explicitly becomes Product design;
- mixed Product planning plus engineering evidence retrieval.

Expected:
- OFF: normal Developer behavior.
- ON: relevant Product-planning workflow loads prodpro, unrelated capabilities remain available.

## 12. Conclusion

There is no standard MCP planning=true attribute with built-in model semantics.

The minimal evidence-backed design is:

Developer project planning-mode attribute
+ Developer lease instructions
+ prodpro Skill trigger/workflow
+ accurate prodpro tool metadata
+ unchanged availability of other Developer tools.

Do not mutate tool schemas merely to encode mode.
Do not hide unrelated tools.
Do not add a global execution gate for this behavioral requirement.
