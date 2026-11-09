# HANDOFF_CURRENT — Developer 8.0.8 defect remediation and next release

Date: 2026-11-09
Repository: `D:\Developer\Repositories\p3b-v7`
Runner: `arsha`
Public Runner origin: `https://runner-arsha.7x0.ir`
Current installed/product release at handoff: Developer D8 8.0.8
Product source baseline immediately before this cleanup-only handoff change: `3505141791d63b5a475c9667df27ca8a56a0c69d` (`Release 8.0.8 managed Git and Node baseline`).
The current authoritative source after this file is committed is always `main`; verify with `git rev-parse HEAD` rather than assuming a hash from this document.

## 0. Owner directive and scope

This handoff is the only root handoff that should remain.

The next model must NOT jump directly into patches. It must:
1. onboard to Developer as one integrated product and domain,
2. verify every defect from current source/live evidence,
3. research the correct fix and official/upstream behavior where applicable,
4. create a fresh Shrimp plan only after onboarding/research,
5. keep implementation to at most TWO execution phases/batches,
6. reproduce the exact live stress scenario for every defect after fixing it,
7. only after all acceptance passes, produce the next patch release, install it, and verify the installed/live system.

No unsupported claim is acceptable. Distinguish PROJECT FACT, OWNER DECISION, EXTERNAL FACT, DERIVED ANALYSIS, ASSUMPTION and OPEN QUESTION. If evidence is missing, say OPEN rather than guessing.

Do not mutate V7. V7 is a protected behavioral/reference baseline only.

## 1. Cleanup state at handoff

Cleanup performed before writing this file:
- Git local branches: only `main`.
- Git remote heads: only `origin/main`.
- No feature/final branch remains to merge; the final product history is already on local `main`.
- Before this handoff commit, local `main` was 14 commits ahead of `origin/main`; the cleanup/handoff commit must be pushed so local and remote `main` become the single final branch authority.
- Old root handoff `HANDOFF_CURRENT_2026-11-08.md` was deleted.
- Persisted Shrimp state `.developer/planner` (tasks + memory) was deleted. The next model must create a fresh plan only after onboarding/research.
- Generated Windows release staging and old release outputs were deleted. `dist/windows` now intentionally retains only:
  - `Developer-8.0.8-windows-x64/`
  - `Developer-8.0.8-V8-release.json`
  - `Developer.Identity-8.0.8-V8-x64.msix`
  - `DeveloperSetup-D8.exe`
- Source, installed state, credentials, V7, tags and current 8.0.8 media were not deleted.
- Stress-test temporary workspaces/artifacts/browser files/repo probe files/log residue were removed before this handoff.
- Repository tree was clean before this handoff file replacement.

Do not restore old Shrimp tasks or old handoffs from history.

## 2. Mandatory Phase 1 — full onboarding before mutation

Load the Developer `engineering-workflow` Skill and follow its discovery/verification discipline.

Read and reconcile at minimum:
- `AGENT_ENTRYPOINT.md`
- `PRODUCT.md`
- `ARCHITECTURE.md`
- `ARCHITECTURE_GOVERNANCE.md`
- `DESIGN.md`
- `LIFECYCLE.md`
- `CONTRACT.json`
- `EVIDENCE.md`
- `VERIFICATION.md`
- `release.toml`
- `README.md`
- current source authorities under `runner/`, `desktop/`, `ui/`, `edge/`, `setup/`, `xtask/`, and `build-support/`.

Also inspect live installed state, not source only:
- Runner diagnosis and Tunnel health.
- MCP inventory and per-provider health.
- component/resource activation.
- artifact inventory.
- credentials metadata only; never print secrets.
- Desktop and Online UI behavior/state authorities.
- current installed version and signed release metadata.
- repository cleanliness/branch/upstream state.

Phase 1 is onboarding/reconnaissance only. Do not patch, build, install, version-bump, or create a speculative Shrimp implementation plan before understanding the complete product.

### Product model that must be validated, not blindly assumed

Developer is one product, not a collection of unrelated tools:
- Windows Runner is the local execution/state authority.
- Desktop and Online are two access surfaces over the SAME product UI, routes, semantics and state authorities. A fix that works only in Desktop or only Online is incomplete unless the capability is intentionally local-only for a documented security reason.
- Thin Edge / Cloudflare provide public routing to the selected Runner; Edge must remain thin and must not become a second execution/state authority.
- Machine/Runner identity is the exact supported OS username; release/version identity is separate.
- Public infrastructure identity is stable product-owned identity, not a hard-coded patch-version hostname.
- components/MCPs/tools are managed resources with portable, non-machine-hardcoded paths and explicit lifecycle.
- no-silent execution/task delivery is a product invariant: command failure/timeout/cancel/result must remain observable without requiring the model to know private polling mechanics.
- automatic live UI state is preferred over stale pages/manual Refresh when an event authority exists.
- Browser is Developer-owned Chrome Stable with its dedicated persistent profile and official Chrome DevTools MCP control, not the user's default browser profile.
- portable Artifact Inventory/offline install media are first-class product capabilities.

### Owner-critical UI/Setup contract

Validate this against current source before editing:
- first-run Setup remains six stages and preserves V7 behavior;
- during first-run the user directly enters Cloudflare Account ID, Cloudflare API token, and GitHub token;
- after onboarding, `Tokens & proxy` is the single ongoing credential editor;
- Cloudflare account ID/token values are intentionally visible in that UI per owner decision; no masking/Reveal friction;
- primary + backup Cloudflare accounts must remain represented losslessly;
- `Connection` is status/recovery, not a competing credential authority;
- Desktop and Online must remain synchronized as one shared product UI;
- V7 state/resources must never be destructively modified by V8 remediation.

## 3. Mandatory Phase 2 — evidence/research + NEW Shrimp plan

After Phase 1:
1. reproduce each defect below on the current installed/source baseline;
2. find the root cause with source evidence;
3. where behavior depends on external tooling/protocols (MCP, Chrome DevTools MCP, mcpls/Pyright, Git/GitNexus, Windows process semantics), research authoritative upstream/official references;
4. explicitly connect the proposed fix to the owner's product intent above;
5. assess Desktop + Online impact for every user-facing/state change;
6. use graph/impact evidence for significant cross-cutting source changes when available;
7. only then create a NEW Shrimp plan.

The new Shrimp plan must cover all confirmed defects and contain at most TWO implementation/execution phases. Do not recreate the historical 20-task plan. Keep tasks atomic but grouped into two coherent execution batches maximum.

No build/package/install/version bump during research/planning.

## 4. Confirmed live defects / gaps from harsh installed stress test

Severity labels below describe current product impact, not implementation effort.

### D01 — BLOCKER — GitNexus release component cannot start: packaged Git lacks required OpenSSL 3 DLL pair

Live evidence, reconfirmed after cleanup:
- `manage_mcp test(name="gitnexus", project="p3b-v7")` fails:
  `packaged Git runtime is missing the OpenSSL 3 DLL pair required by GitNexus`.
- Direct provider discovery on a repository lease also fails initialization for the same reason.

Source references:
- `runner/src/windows_release.rs:635-654` searches packaged Git runtime `mingw64/clangarm64/mingw32/bin` for both `libcrypto-3-*.dll` and `libssl-3-*.dll`, then bails with the exact live error.
- `runner/src/windows_release.rs:657+` augments GitNexus environment.
- Existing regression named `packaged_git_runtime_supplies_openssl_dll_search_directory` is around `runner/src/windows_release.rs:975`; investigate why release acceptance allowed an installed package that fails the live requirement.
- activation requirements for GitNexus begin at `runner/src/windows_release.rs:95+`.

Acceptance after fix:
- managed Git component remains portable and non-hardcoded;
- `manage_mcp test gitnexus` = ready;
- direct GitNexus discovery/tool invocation works on a real repository lease;
- Git CLI and all managed PATH behavior still pass;
- clean-machine release test proves required runtime DLLs are actually in final media/installed component, not merely available from ambient PATH.

### D02 — BLOCKER — `read_continuity` is advertised and returns a cursor bootstrap, but live invocation is unavailable

Fresh live repro after cleanup:
1. `open_repository` returned a revision-pinned continuity cursor and bootstrap revision.
2. A semantic `report_progress` checkpoint was recorded successfully.
3. Calling advertised native `read_continuity(cursor, limit=5)` returned:
   `UNAVAILABLE ... Developer tool failed: unknown session capability`.

This was reproduced in a fresh Work Session `aa6e85d7-623f-4127-a8cb-b96cec6ce717` with bootstrap revision `3dbd3f937435254fdc1f9881c23c94d094aacb39dfbfaa431be526254234da55`.

Source references:
- cursor encode/decode and page logic: `runner/src/activity.rs:1553-1650`.
- continuity material/bootstrap: `runner/src/activity.rs:1412+`.
- native continuity/bootstrap integration: `runner/src/native.rs:700-922`.
- contract/open_repository continuity schema: `runner/src/contract.rs:2912+`.

Acceptance:
- a fresh open_repository cursor must page successfully through read_continuity;
- cursor remains revision-pinned across new Activity appends;
- invalid/foreign cursors fail closed with the correct typed error;
- Desktop/Online Activity/Work Session views remain consistent with the same underlying authority.

### D03 — HIGH — LSP call-hierarchy Windows file URI round-trip is broken

Exact isolated repro:
1. Create a Python file in an ephemeral workspace.
2. `lsp__prepare_call_hierarchy` returns an item URI such as `file:///c%3A/Users/.../sample.py`.
3. Pass that returned item unchanged to `get_incoming_calls` or `get_outgoing_calls`.
4. Current result:
   file I/O error for `/c%3A/Users/...` with Windows `os error 3`.
5. Change ONLY the URI to canonical `file:///C:/Users/.../sample.py`.
6. Both incoming and outgoing calls immediately succeed.

Therefore the failure is specifically URI decode/Windows path normalization across the call-hierarchy round-trip, not the Python file or Pyright call graph.

Product/source references:
- LSP activation is built from `lsp-core` + optional Pyright/Rust Analyzer resources in `runner/src/windows_release.rs:74-92`.
- determine whether the normalization bug is in Developer glue, bundled `mcpls`/lsp-core, or an upstream dependency before patching.
- if upstream, use authoritative upstream issue/spec behavior and prefer a correct upstream-compatible boundary fix over a one-off string hack.

Acceptance:
- feed the unmodified item returned by prepare_call_hierarchy back into incoming/outgoing calls on Windows;
- both must work without caller-side URI rewriting;
- test percent-encoded drive colon, spaces/non-ASCII path segments and normal `file:///C:/...` URIs.

### D04 — HIGH/COVERAGE GAP — TypeScript files are treated as plaintext; no TypeScript semantic LSP

Live stress:
- a `.ts` fixture was classified as `plaintext`;
- diagnostics/symbols/hover/definition/references/completions/signature/rename/call hierarchy returned `no LSP server configured for language: plaintext`.
- Python on the same provider worked for diagnostics, symbols, hover, definitions, references, completions, signature help, type definition, rename and call-hierarchy prepare.

Current source evidence:
- `runner/src/windows_release.rs:74-92` activates only `mcpls`, Pyright and Rust Analyzer resources; there is no TypeScript server activation there.

This is a product gap until research determines intended language support. Do NOT blindly add tsserver. First establish the product's supported-language contract and the correct standard server/package/provenance model.

Acceptance if TypeScript is confirmed in scope:
- managed portable TS/JS language server component with pinned provenance;
- `.ts/.tsx/.js/.jsx` map correctly;
- no ambient machine dependency;
- semantic tests pass on installed package.

### D05 — HIGH — native `shell` timeout/output-pressure conditions surface as outer `INVALID_ARGUMENT`

Live stress:
- `Start-Sleep -Seconds 3; Write-Output 'late'` with `timeout_secs=1` was terminated, but public invocation surfaced `INVALID_ARGUMENT` containing payload `timed_out:true`.
- producing 20KB with a 1KB shell response budget correctly detected `output_limited:true`, but again surfaced as outer `INVALID_ARGUMENT`.

Source:
- `runner/src/runtime.rs:1271-1302` intentionally returns `CallToolResult::structured_error` for output-limit and timeout cases.
- public wrapper/error mapping converts that into the observed outer error.

The execution was bounded correctly; the defect is user/model-facing result classification/visibility.

Acceptance:
- timeout/output-limit remain fail-safe;
- caller receives a normal observable structured tool result with `timed_out` or `output_limited` and useful guidance, not an argument-validation error;
- genuine schema/argument errors still remain `INVALID_ARGUMENT`.

### D06 — HIGH — `manage_execution` loses real non-zero exit codes and reports 1

Live repro with three independent child programs:
- `cmd.exe ... exit /b 9` -> Developer reports `exit_code:1`.
- `powershell.exe -NoProfile -Command "exit 9"` -> `exit_code:1`.
- `python -c "import sys; sys.exit(9)"` -> `exit_code:1`.

Failure classification itself is visible and normal (good); fidelity of the actual exit code is wrong.

Important source contradiction:
- `runner/src/host_job.rs:993-1021` reads `status.code()` and emits it.
- `runner/src/platform_windows.rs:856-884` exits the helper with `status.code().unwrap_or(1)`.
- `runner/src/platform_windows.rs:1097-1111` explicitly tests that `exit 7` is preserved.
- `runner/src/native.rs:1440-1474` wraps completed/failed managed jobs without intentionally replacing the code.

This means the installed/live path contradicts the intended source invariant. Locate the exact boundary that collapses 9 -> 1; do not patch around it at the UI.

Acceptance:
- exact exit codes 1, 7, 9, 127 and a successful 0 survive end to end;
- failed/timed-out/cancelled remain normal visible controller results per no-silent invariant.

### D07 — HIGH — `cmd.exe` launched from ephemeral extended Windows path treats cwd as UNC and falls back to Windows directory

Observed durable output for a managed execution in an ephemeral workspace:
`CMD.EXE was started with the above path as the current directory. UNC paths are not supported. Defaulting to Windows directory.`

The cwd was an extended path like:
`\\?\C:\Users\...\DeveloperD8\instance\workspaces\...\root`.

This can make relative `cmd.exe` commands execute in the wrong directory even when the job itself is otherwise visible.

Investigate Windows execution target/shell helper path normalization, including `spawn_inherited_shell` and `platform_windows`; do not remove extended-path safety globally without evidence.

Acceptance:
- `cmd.exe /d /s /c "cd"` from repository and ephemeral workspaces reports the intended workspace/repository directory;
- relative file operations remain inside the intended root;
- PowerShell and WSL behavior do not regress.

### D08 — MEDIUM / SECURITY-INTEROP GAP — Browser file tools cannot use Developer workspace/repository paths

Live Browser stress:
- `upload_file` from an ephemeral Developer workspace path -> Access denied, not within configured Browser workspace roots.
- same tool using a file under `D:\Developer\Repositories\p3b-v7` -> same denial.
- `take_heapsnapshot` to either Developer workspace/repo path -> same denial.
- both operations succeeded when using Browser-owned temp root under `%LOCALAPPDATA%\Temp\chrome-devtools-mcp-*`.

All other Browser interactions tested successfully, including forms, keyboard, drag/drop, dialog, console/network/CSS, screenshot, performance tracing/insights, Lighthouse and screencast.

Do not weaken this sandbox blindly. Research official Chrome DevTools MCP filesystem boundary and decide whether Developer should securely broker/materialize files between its workspace and Browser-owned safe root.

Acceptance if a bridge is required:
- explicit safe transfer/broker, no arbitrary host filesystem expansion;
- upload and heap/screenshot artifact workflows integrate cleanly with Developer artifact/workspace model;
- Desktop and Online semantics remain secure and consistent.

### D09 — MEDIUM — Artifact Inventory retains stale root metadata after physical release cleanup

Reconfirmed AFTER deleting obsolete release folders. A no-match `manage_artifacts search` still reports roots:
- `Developer-8.0.1-windows-x64`
- `Developer-8.0.3-windows-x64`
- `Developer-8.0.6-windows-x64`
- `Developer-8.0.7-windows-x64`
- `Developer-8.0.8-windows-x64`

On disk after cleanup only the 8.0.8 release folder remains.

Source strongly explains the behavior:
- `runner/src/artifacts.rs:333-349` refreshes/indexes valid roots but does not prune missing root records.
- `runner/src/artifacts.rs:644-654` rebase explicitly clears roots, but ordinary refresh/search does not.

Acceptance:
- stale/missing root metadata is automatically pruned or explicitly represented as stale according to a documented contract;
- inventory never claims a deleted root is current/healthy;
- portable media relocation/rebase still works and explicit owner registrations are preserved correctly.

### D10 — MEDIUM/ANOMALY — `workspace_symbol_search` returned empty for an existing Python symbol

In an isolated Python fixture:
- document symbols correctly showed `twice`;
- hover/definition/references worked;
- `workspace_symbol_search(query="twice")` returned an empty symbol set.

This could be an indexing/lifecycle issue rather than a core server defect. Reproduce in both a fresh ephemeral workspace and an initialized real repository before changing code. Inspect Pyright/mcpls server initialization timing and workspace registration.

Acceptance:
- documented expected behavior with an initialized workspace;
- if supported, known workspace symbols are returned deterministically after the appropriate initialization barrier;
- no artificial sleeps as the correctness mechanism.

### D11 — EXTERNAL/OWNER-MANAGED — `prodpro-e2e-bootstrap` registration points at a vanished Temp executable

Live:
- MCP inventory shows owner-managed `prodpro-e2e-bootstrap`.
- its command points to an old `C:\Users\...\AppData\Local\Temp\prodpro-final-install-...\prodpro.exe`.
- `manage_mcp test` fails: `cannot start required MCP server "prodpro-e2e-bootstrap"`.

This is not a release-managed Developer component and must not be conflated with D01. Research the owner's intended lifecycle for this registration. Repair/remove it only if that matches owner intent; do not make Developer silently tolerate invalid owner-managed executables.

## 5. Harsh stress coverage that already passed and must not regress

The installed 8.0.8 run exercised the live tools, not just unit tests.

### Public/control plane
- initial concurrent public burst across runners/projects/artifacts/MCP/workspaces/logs: pass.
- `get_logs` burst 12/12 concurrent calls: pass.
- Runner diagnosis after stress: protocol + Cloudflare Tunnel healthy.
- missing Runner and invalid schema inputs fail closed.
- credentials listing exposed metadata/DPAPI paths only; no plaintext secret leakage.
- invalid credential source registration failed closed.
- baseline/release MCP removal was correctly denied.
- engineering evidence checker rejected incomplete live claims and accepted a complete declared record.

### Octofs
- create/view/replace/extract/delete/undo: pass.
- 50-operation batch: pass.
- 51-operation batch: correctly rejected.
- stale line-id mutation: fail closed with no partial write.
- exact no-match replacement: fail closed.

### Managed execution
- success/failure/timeout all produced visible controller truth (except D05/D06 semantics above).
- 100KB output was durably retained and paged with offsets.
- status paging worked.
- same idempotency key + same request returned same job.
- same key + changed request failed closed.
- unknown wait/output/stop IDs failed closed.
- exact concurrent live `stop` while a synchronous run invocation was in flight could not be proven because the test harness serialized same-lease invocation; treat this as an acceptance item, not a confirmed defect.

### Terminal
- create/list/info/input/resize/output/long-running command/close: pass.
- closing an active terminal terminated it; lookup after close failed closed.

### Shrimp
Before this handoff reset, an isolated ephemeral Shrimp lifecycle passed:
- split/list/detail/execute/update;
- verification below threshold kept task open;
- verification at 100 completed it;
- incomplete task deletion worked;
- completed-task deletion was denied.
Historical Shrimp state has now been intentionally deleted; do not restore it.

### Chrome DevTools
32 exposed tools were exercised. Core page/DOM/form/keyboard/drag/dialog/console/network/CSS/evaluate/navigation/screenshot/emulation/performance/Lighthouse/screencast/heap/upload behavior worked, subject to D08 path boundary.

### LSP Python
Passed: diagnostics, cached diagnostics, document symbols, hover, definition, references, completions, signature help, type definition, rename, code actions, call-hierarchy prepare.
Pyright correctly reported unsupported capabilities for implementation/inlay hints/document formatting; do not call those product bugs unless the intended contract requires them.
D03/D04/D10 remain.

### Artifact and Workspace lifecycle
- temporary artifact register/search/list/remove/search-after: pass.
- workspace delete confirmation guard: pass.
- deleting a workspace with a live lease was blocked.
- stale ephemeral lease after close/delete was rejected.
- stress workspaces/artifacts were removed.

## 6. Implementation constraint — maximum two execution batches

After onboarding/research and after the NEW Shrimp plan exists, implementation may use at most two coherent execution phases:

### Execution Batch A
Fix foundational/runtime/provider blockers and high-impact correctness defects that other acceptance depends on. Expected candidates include D01, D02, D03, D05, D06, D07, but the final grouping must come from evidence/impact analysis, not this suggestion.

### Execution Batch B
Fix remaining confirmed product gaps/integration/metadata issues and any first-batch regression. Expected candidates include D04, D08, D09, D10 and D11 where owner intent confirms action.

Do not split into a long chain of micro-phases. Shrimp tasks can be atomic, but all implementation tasks must roll up into no more than two execution phases.

For every source change:
- preserve Desktop/Online shared UI semantics;
- preserve V7;
- preserve portable/non-hardcoded component behavior;
- preserve no-silent execution semantics;
- preserve security boundaries unless an evidence-backed replacement is stronger;
- use targeted verification immediately after each coherent fix.

## 7. Mandatory post-fix stress acceptance

After implementation, rerun EACH defect's exact live reproduction, not merely a unit test inspired by it.

At minimum rerun:
- GitNexus live health + actual tool discovery/use.
- fresh `open_repository -> report_progress -> read_continuity`.
- LSP call hierarchy raw returned URI round-trip.
- TypeScript semantic LSP if confirmed in scope.
- shell timeout and output-overflow public result semantics.
- exact exit-code preservation using cmd/PowerShell/Python.
- cmd cwd in repository + ephemeral roots.
- Browser upload/heap integration according to the final security design.
- Artifact stale-root behavior after deleting/moving a test media root.
- workspace symbol search in fresh + real initialized workspace.
- owner-managed prodpro registration behavior according to chosen lifecycle action.

Then rerun regression stress on Octofs, Terminal, Shrimp, Browser, LSP Python, managed output paging/idempotency, credential non-disclosure, Runner/Tunnel, workspace/artifact guards and concurrent public calls.

No defect is considered closed until its original live scenario changes from fail -> pass and relevant regression tests pass.

## 8. Final release phase only after all acceptance is green

The last phase is the next patch release.

Rules:
- determine next patch version from current release policy/source evidence; do not guess.
- bump all canonical version/digest/contract authorities consistently.
- run source gates first.
- build/package only once from the clean accepted source unless a build failure requires a justified retry.
- signed Windows release media must preserve the standard portable layout.
- install/upgrade the new version into canonical D8 state without damaging V7.
- verify installed bytes/version/component catalog/signatures/AppX identity as applicable.
- verify Runner/Tunnel/public connector.
- verify Desktop AND Online UI parity/live state after install.
- rerun the defect stress matrix against the INSTALLED new version.
- keep `main` as the only branch authority and push it.
- do not claim production-ready until installed/live proof is complete.

## 9. Start-of-next-chat checklist

The next model should:
1. open `p3b-v7` on Runner `arsha`;
2. read this entire handoff;
3. verify `git status --short --branch`, `git branch -a`, `git ls-remote --heads origin`, current HEAD and installed version;
4. verify Shrimp starts empty/fresh; do not recover old plan;
5. load engineering-workflow;
6. perform the full Phase 1 onboarding above;
7. confirm/research defects and only then create the new max-two-execution-phase Shrimp plan.

If live evidence contradicts this handoff, current live/source evidence wins and the discrepancy must be recorded explicitly.
