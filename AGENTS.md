# Developer repository routing

Preserve the current dirty working tree. Do not reset, clean, or restore away user work.

For this repository:
- Current explicit user instruction and current repository authority documents are project truth.
- Shrimp is the sole persistent implementation-planning authority. Superpowers may assist brainstorming, debugging, TDD, review, and verification, but must not create a parallel persistent plan or planning database.
- Use the existing Evidence-Governed Engineering discipline for significant Developer self-development, provider/protocol changes, architecture decisions, production-readiness claims, and material local constraints.
- Reuse existing GitNexus, LSP, MCP Inspector, browser/repository tooling, tests, and Rust xtask gates when materially useful; do not duplicate or reconfigure them without demonstrated need.
- Use current official MCP/OpenAI specifications when MCP behavior changes.
- Verify deployed/live behavior before readiness claims when deployment is in scope.
- Do not build, test, package, promote, install, or modify mobile/ARM unless the owner explicitly requests it.
- Fast development is repository-local policy: use each changed component's language-native incremental/static feedback and the smallest affected target. For Rust use rust-analyzer/LSP plus `cargo check` scoped to affected crates and focused tests; for TypeScript/JavaScript use the existing typecheck/lint/focused-test path without a production bundle; for .NET use the smallest project-level incremental validation needed by the changed boundary. Do not run full-product builds, full-workspace test suites, packaging, signing, or installation during ordinary iteration. After source acceptance, produce one canonical release build/package/install and reuse that exact artifact for installed acceptance. If an earlier executable-level proof is genuinely required, state why, build only the smallest necessary executable once, and reuse it rather than rebuilding.
- Do not add arbitrary local caps, timeouts, TTLs, retry budgets, polling intervals, concurrency ceilings, page/result limits, or compatibility paths without valid provenance.

<!-- gitnexus:start -->
# GitNexus — Code Intelligence

This project is indexed by GitNexus as **remote-repository-runtime-developer** (13377 symbols, 34136 relationships, 1046 execution flows). Use GitNexus graph tools to understand code, assess impact, and navigate safely.

> Index stale? Run `node .gitnexus-claude/run.cjs analyze` from the project root — it auto-selects an available runner. No `.gitnexus-claude/run.cjs` yet? Bootstrap with `npx`, `bunx`, or `pnpm dlx` — e.g. `bunx gitnexus@latest analyze` (npm 11 npx crash; #1939).

## Always Do

- **MUST run impact analysis before editing.** Use `impact({target: "symbolName", direction: "upstream"})` (MCP) or `node .gitnexus-claude/run.cjs impact "symbolName" --direction upstream --repo .` (CLI fallback); report callers, processes, and risk. Never substitute grep for graph analysis.
- **MUST analyze graph changes before committing.** Use `detect_changes({scope: "all"})` (MCP) or `node .gitnexus-claude/run.cjs detect-changes --scope all --repo .` (CLI fallback). For regression review: `detect_changes({scope: "compare", base_ref: "main"})` or `node .gitnexus-claude/run.cjs detect-changes --scope compare --base-ref "main" --repo .`.
- **MUST warn the user** if impact analysis returns HIGH or CRITICAL risk before proceeding with edits.
- When exploring unfamiliar code, use `query({search_query: "concept"})` to find execution flows instead of grepping. It returns process-grouped results ranked by relevance.
- When you need full context on a specific symbol — callers, callees, which execution flows it participates in — use `context({name: "symbolName"})`.
- For security review, `explain({target: "fileOrSymbol"})` lists taint findings (source→sink flows; needs `analyze --pdg`).

## Never Do

- NEVER edit a function, class, or method before MCP/CLI impact analysis.
- NEVER ignore HIGH or CRITICAL risk warnings from impact analysis.
- NEVER rename symbols with find-and-replace — use `rename` which understands the call graph.
- NEVER commit before MCP/CLI graph change analysis.

## Resources

| Resource | Use for |
| --- | --- |
| `gitnexus://repo/remote-repository-runtime-developer/context` | Codebase overview, check index freshness |
| `gitnexus://repo/remote-repository-runtime-developer/clusters` | All functional areas |
| `gitnexus://repo/remote-repository-runtime-developer/processes` | All execution flows |
| `gitnexus://repo/remote-repository-runtime-developer/process/{name}` | Step-by-step execution trace |

## CLI

| Task | Read this skill file |
| --- | --- |
| Understand architecture / "How does X work?" | `.claude/skills/gitnexus-exploring/SKILL.md` |
| Blast radius / "What breaks if I change X?" | `.claude/skills/gitnexus-impact-analysis/SKILL.md` |
| Trace bugs / "Why is X failing?" | `.claude/skills/gitnexus-debugging/SKILL.md` |
| Rename / extract / split / refactor | `.claude/skills/gitnexus-refactoring/SKILL.md` |
| Tools, resources, schema reference | `.claude/skills/gitnexus-guide/SKILL.md` |
| Index, status, clean, wiki CLI commands | `.claude/skills/gitnexus-cli/SKILL.md` |

<!-- gitnexus:end -->
