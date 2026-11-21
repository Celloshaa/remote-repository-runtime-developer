# Draft: Codex as the active Developer agent

Status: draft only; intentionally not scheduled for implementation.

## Intent

Explore a future mode where Developer is not only an MCP server used by an external host such as ChatGPT, but can itself host an active Codex agent. Developer would own repository state, tools, durable execution, approvals, Activity, Shrimp and UI; Codex would own reasoning, planning and the agent loop.

Target shape:

```text
Developer
  -> Codex app-server / agent runtime
      -> model inference
      -> Developer tools
```

ChatGPT or another MCP host may remain an optional client, but would no longer be required for autonomous task execution.

## Credential assumption

The primary intended credential is the existing workspace Codex access token configured by the owner for Codex programmatic use.

Requirements for this draft:
- no OAuth/login UI inside Developer;
- no browser sign-in flow;
- no token copying into prompts or tool results;
- Developer supplies the configured Codex access token directly to the Codex runtime through a protected process boundary;
- token validity/revocation is treated as an external credential concern, not as a new Developer authentication product.

## Efficiency requirements

Developer must not become a second agent harness. Responsibility remains split:

- Codex owns reasoning, planning, next-action selection, thread/context management and compaction.
- Developer owns durable state, repository identity, capabilities, execution jobs, credentials, approvals, observability, Activity and Shrimp.

The integration should preserve Developer's current token-efficiency properties:
- lazy capability discovery instead of injecting the full tool catalog;
- one durable Codex thread per active task rather than one thread per tool call;
- retrieve repository/task state on demand instead of replaying all Activity, Shrimp, skills or files each turn;
- bounded tool results with full evidence retained outside model context;
- Skills loaded only when needed;
- Activity remains an observability projection and is not automatically fed back into model context.

The primary efficiency metric should be tokens-to-verified-completion, not tokens-per-turn.

## Model and reasoning policy

The runtime should expose explicit model and reasoning-effort selection while also supporting an observable Auto policy.

Initial draft defaults:
- normal repository work: balanced model / medium reasoning;
- bounded routine work: lower effort when proven sufficient;
- architecture, ambiguous root cause or security-sensitive work: higher effort only when justified;
- highest effort should never be an unconditional default.

Model availability should be discovered from the Codex/runtime account rather than hard-coded where possible. Any automatic escalation must be visible in Developer usage/activity evidence.

## Non-goals for the current release

This draft does not authorize:
- adding Codex inference to Developer now;
- adding OAuth or login flows;
- changing current MCP host behavior;
- changing release/deployment architecture;
- implementing model routing or autonomous task execution.

Implementation is deferred until explicitly requested.
