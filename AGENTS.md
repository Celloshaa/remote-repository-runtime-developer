# Developer repository routing

Preserve the current dirty working tree. Do not reset, clean, or restore away user work.

For this repository:
- Current explicit user instruction and current repository authority documents are project truth.
- Shrimp is the sole persistent implementation-planning authority. Superpowers may assist brainstorming, debugging, TDD, review, and verification, but must not create a parallel persistent plan or planning database.
- Use the existing Evidence-Governed Engineering discipline for significant Developer self-development, provider/protocol changes, architecture decisions, production-readiness claims, and material local constraints.
- Reuse existing GitNexus, LSP, MCP Inspector, browser/repository tooling, tests, and Rust xtask gates when materially useful; do not duplicate or reconfigure them without demonstrated need.
- Observation != implementation requirement. Treat symptoms/examples as evidence, prove native/upstream behavior and supported configuration before adding custom behavior, prefer removing/simplifying our integration when it obstructs native capability, and report verified native limitations instead of inventing features without an explicit owner or independently binding requirement.
- Use current official MCP/OpenAI specifications when MCP behavior changes.
- Verify deployed/live behavior before readiness claims when deployment is in scope.
- Do not build, test, package, promote, install, or modify mobile/ARM unless the owner explicitly requests it.
- Fast development is GitHub-Actions-first. When `.github/workflows/developer-delivery.yml` is valid, never run repository compilation, typechecking, tests, builds, packaging, or release gates on the local/Developer Runner. Use the configured GitHub MCP for workflow/run/job/log/artifact/release operations. Its wrapper is `/var/lib/developer/instance/codex-mcp-adapter/github-mcp-wrapper.sh` and its credential source is `/var/lib/developer/instance/credentials/github.owner`; never print or duplicate the token.
- Canonical workflow inputs are `mode=verify|build|release`, exact `source_sha`, `verify_scope=full|generated|linux-updater|linux-components|runner|ingress-ui|delivery|push-live`, optional `runner_test_filter`, legacy `verified_run_id`, aggregated `verification_evidence_run_ids`, and for release the accepted `artifact_id`, `artifact_digest`, and `build_run_id`.
- During iteration, dispatch only the smallest invalidated hosted verification scope. For a focused Runner regression, use the narrowest unique `runner_test_filter`; filtered Runner evidence is diagnostic only. Reuse successful canonical receipts on the candidate lineage until a relevant source change invalidates the property they proved.
- Once implementation is stable, finalize release/version metadata first and publish the exact candidate SHA. Build when the repository evidence verifier proves complete trusted coverage from reusable receipts plus only the newly invalidated scopes. Use one `verify_scope=full` only as the conservative fallback for unknown/cross-cutting changes or when evidence completeness cannot be established safely.
- Deploy/stage/promote that exact artifact through the canonical target updater, run one live acceptance pass, then use `mode=release` with the accepted artifact identity/build run. Release must not rebuild or reverify unchanged bytes. A source change invalidates only affected downstream evidence unless the change is unknown/cross-cutting; a deployment-only change does not.
- Do not add arbitrary local caps, timeouts, TTLs, retry budgets, polling intervals, concurrency ceilings, page/result limits, or compatibility paths without valid provenance.

<!-- gitnexus:start -->
# GitNexus — Code Intelligence

This project is indexed by GitNexus as **remote-repository-runtime-developer** (13377 symbols, 34136 relationships, 1046 execution flows). Use GitNexus graph tools to understand code, assess impact, and navigate safely.

> Index stale? Run `node .gitnexus-claude/run.cjs analyze` from the project root — it auto-selects an available runner. No `.gitnexus-claude/run.cjs` yet? Bootstrap with `npx`, `bunx`, or `pnpm dlx` — e.g. `bunx gitnexus@latest analyze` (npm 11 npx crash; #1939).

## Use GitNexus when the change is graph-sensitive

- Treat cross-file refactors, public API/signature changes, shared lifecycle/state changes, schema/contract changes, unfamiliar architecture, and dependency-sensitive edits as graph-sensitive.
- For a graph-sensitive implementation batch, run one focused upstream impact analysis before mutation. Reuse that evidence for the whole bounded batch unless scope materially changes.
- After a graph-sensitive batch, run one `detect_changes`/diff-impact pass before commit. Do not rerun it after every file edit.
- If impact is HIGH or CRITICAL, surface the risk before proceeding with the risky edit.
- Use `query`/`context` when structural navigation is actually useful; use `explain` for security/taint questions when relevant.
- Localized bug fixes, documentation edits, test expectation changes, and clearly isolated single-file changes do not require GitNexus merely because code is being edited.

## Avoid unnecessary graph work

- Do not run impact analysis before every function edit.
- Do not run `detect_changes` before every commit when the task is not graph-sensitive.
- Do not refresh/reindex a healthy graph unless graph-sensitive work actually needs fresher structure.
- For semantic renames/refactors where references matter, prefer graph/LSP-aware rename over textual find-and-replace.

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
