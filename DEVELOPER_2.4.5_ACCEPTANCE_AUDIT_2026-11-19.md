# Developer 2.4.5 Comprehensive Acceptance Audit

**Date:** 2026-11-19  
**Repository:** `D:\Developer\Repositories\p3b-v7`  
**Audit mode:** observation and defect recording only — **no fixes, repairs, reindexing, component updates, configuration changes, redeployments, or project-data changes were performed.**

## Executive verdict

Developer 2.4.5 core/Runner and the active Windows Desktop are operational, and the historical Shrimp cross-repository binding defect did **not** reproduce. Repository history/handoff data is materially useful for onboarding onto prior work. The configured MCP providers start successfully and most direct/native authorities work.

The **public Online Owner UI is not healthy/converged**. It is bound to a Runner inventory that differs from the current Developer Runner authority, serves a different UI artifact than the active r18 Desktop, and lacks the new `Close turn` feature. Several Runner-backed Online UI endpoints return HTTP 502/530 even though the corresponding direct Developer authorities are healthy.

## 1. Shrimp repository binding / repository switching

### Result: PASS

A unique p3b-v7 audit marker was created:

- Task: `Acceptance audit marker - Developer 2.4.5 repo isolation`
- ID: `ec77a28a-5bce-428a-af50-07913061ef95`

The same user request was then tested across three real repositories:

1. **p3b-v7**
   - Marker present.
   - Existing Developer task history remained intact.

2. **goose-video-studio**
   - Marker absent.
   - Shrimp returned Vitreum-specific tasks only.
   - Repository-specific Git state and Vitreum handoff were returned.
   - Audit turn was closed without modifying project work.

3. **prodpro**
   - Marker absent.
   - Shrimp returned the repo's own Archi plan, including expected in-progress task:
     `529c2202-a507-49a3-994d-1dd5825962a7`.
   - No prodpro files/tasks were modified.

Returning to p3b-v7 resumed the original audit Turn/lease and the unique marker was still present.

**Conclusion:** the prior Shrimp cross-repository misbinding problem is **not reproducible on Developer 2.4.5**.

## 2. History / handoff usefulness for onboarding

### Result: PASS, with caveat

`query_history` was tested as the top-level Developer history authority.

A previous release Turn could be reconstructed from only:

- `final_state`
- exact prior `prompt`

without loading hundreds of logs. The compact final state included release version, generation, AppX identity, Desktop path, Runner/Tunnel health, USB verification, blockers, and next action.

This is useful for onboarding onto prior work because it allows selective/lazy retrieval instead of replaying complete logs.

### Caveat

Older pre-existing Turns that were never finalized can have `final_state=null`. In those cases, current Handoff + Shrimp state + selective history are more reliable than final_state alone.

## 3. Runner / core / release identity

### Result: PASS

Direct current authority:

- Runner: `arsha`
- Protocol health: HTTP 200
- Tunnel: healthy
- Active Tunnel connections: 4
- Core version: 2.4.5
- Catalog version: 2.4.5
- Active generation: 14
- Candidate generation/release: null
- AppX: `Developer.D8 9.0.9.18`, Status `Ok`
- Active Desktop: `D:\DeveloperBuild\windows-release\p3b-v7-r18\package-x64\Developer.exe`
- Desktop process: Responding = True, non-zero MainWindowHandle
- Desktop startup authority: all core/static resources point to r18 / 2.4.5

## 4. MCP/provider health

### Provider startup / handshake

All six configured MCP servers passed direct `manage_mcp test` with `state=ready`:

- Shrimp
- Octofs
- Chrome DevTools Browser
- GitNexus
- LSP
- Terminal

### Actual-operation checks

| Capability | Result | Evidence |
| --- | --- | --- |
| Shrimp | PASS | list/split/list and three-repo isolation exercised |
| Octofs | PASS | repository reads/searches/edits for audit report worked |
| Browser | PASS as provider | real authenticated Online UI loaded and DOM/network/console inspected |
| Terminal MCP | PASS | `terminal_list` returned valid empty session inventory |
| Native manage_terminal | PASS | attachable native console inventory returned |
| Runner Memory | PASS | search/get returned machine-scoped verified procedures |
| Credential management | PASS | metadata-only list succeeded; no plaintext values exposed |
| manage_projects | PASS | direct authority returned 15 visible repositories and active p3b-v7 |
| manage_execution | PASS | direct durable job history returned |
| load_skill | PASS | `developer-workflow` loaded from active r18 package |
| shell | PASS | bounded Windows diagnostics executed successfully |

## 5. GitNexus

### Result: DEFECT RECORDED

Provider startup succeeds, but `gitnexus_readiness` reports:

- state: `stale`
- provider_status: `stale`
- indexed commit: `241a6cf240606db6d67cf0b5013f8a03a386899a`
- incomplete reason: `incremental-in-progress`

Current repository state is newer.

No reindex was performed.

Shrimp defect task: `b2996fae-8805-43ba-bae4-f2efd14e8003`

## 6. LSP

### Result: PARTIAL / DEFECT RECORDED

LSP provider starts and exposes its full tool catalog.

Actual diagnostics on:

`ui/src/app/store.ts`

failed because `.ts` is treated as plaintext. Current configured patterns cover Rust/Python only:

- `**/*.rs`
- `**/*.py`
- `**/*.pyi`

Therefore TypeScript/TSX semantic LSP coverage is unavailable for the UI codebase.

No configuration was changed.

Shrimp defect task: `9f84071f-b39c-4664-af11-083d7dd83d17`

## 7. Component convergence

### Result: DEFECT RECORDED

Although core/catalog are 2.4.5, all 19 installed components reported `update_available`; none reported `current`.

Several older component identities are currently in use, including Node/Shrimp and other tool providers. Multiple older draining Runner generation process trees are also still alive, which may explain part of the in-use state, but this audit did not assume that all version drift is expected.

No install/repair/update was performed.

Shrimp defect task: `49f75dd1-f39a-4b9b-8996-5021cacf8e05`

## 8. Desktop UI

### Result: PASS for current shell/repository view, with one recoverable issue recorded

Independent Desktop checks:

- AppX 9.0.9.18: Ok
- r18 process: responding
- non-zero MainWindowHandle
- startup.json: fully 2.4.5/r18
- WebView core: ready
- local owner transport: configured
- local static shell: `GET /index.html -> 200`
- local Runner inventory: `GET /r/_runners -> local 200`
- onboarding: `GET onboarding -> agent 200`

A read-only live window capture visually showed:

- `Developer 2.4.5 • Online`
- selected Runner: `arsha`
- populated repository list
- normal repository cards/actions

The active r18 JS asset `owner-CKIt2f5W.js` contains the literal `Close turn`.

### Desktop recoverable issue

Recent launches repeatedly contain:

`remote-release-reconcile -> System.IO.EndOfStreamException -> Developer Agent closed the local control connection`

The current local shell still loads successfully. The last fatal log is older (2026-11-16), not from the current launch.

Shrimp defect task: `d8a8a65d-c8c1-4026-9bf1-436bb2425288`

## 9. Online Owner UI

### Result: FAIL — critical deployment/mapping divergence

The correct public browser entry was opened successfully:

`https://mcp.dev.7x0.ir/`

It redirects/lands on the SPA route:

`https://mcp.dev.7x0.ir/r`

The layout/navigation shell renders, but the Online UI is bound to the wrong Runner inventory.

### Direct current Developer authority

`manage_runners list` returns only:

- `arsha` -> `https://runner-arsha.7x0.ir`

Direct `arsha` diagnostic at the same time:

- HTTP 200
- Tunnel healthy
- 4 active connections

### Public Online UI inventory

`GET /r/_runners` returns:

- `mcp-dev`
- `mcp-mobile`
- `developer-colab`
- `desktop`

It does **not** return `arsha`.

The Online UI defaults to `mcp-dev`.

### Resulting Online failures

Observed through the authenticated managed Browser:

- `GET /r/mcp-dev/projects` -> **502** `RepositoryDirectoryUnavailable`
- `GET /r/mcp-dev/execution` -> **502** `ExecutionEnvironmentUnavailable`
- `GET /r/mcp-dev/capabilities` -> **502**
- `GET /r/mcp-dev/learnings` -> **502**
- Connection UI reports End-to-end MCP HTTP **530**
- Connection UI reports Tunnel/Network offline
- Settings reports `ExecutionEnvironmentUnavailable`
- Settings reports `NetworkSettingsUnavailable`
- Help reports `UsageUnavailable`

Meanwhile direct `manage_projects` and direct `manage_execution` both work.

**Conclusion:** core project/execution authorities are healthy; the Online Owner UI/Edge mapping/projection is not.

Shrimp defect task: `7f0c9b3b-f3a0-45d1-b527-50d3d5b728e6`

## 10. Online UI artifact mismatch / Close turn deployment

### Result: FAIL

The active Desktop r18 and public Online UI are not serving the same UI artifact.

Desktop r18:

- JS: `owner-CKIt2f5W.js`
- CSS: `owner-DwdPseVE.css`
- `Close turn`: **present**

Online:

- JS: `owner-B_bXzCTb.js`
- CSS: `owner-CkXO0Oaq.css`
- `Close turn`: **absent**

Therefore the manual Turn-close feature exists in active Desktop r18 but is **not deployed in the current Online UI**.

Shrimp defect task: `b9d7cd76-ad30-4b83-8eef-5b27376ab97e`

## 11. UI route documentation observation

The public root `/` is a valid browser entry and currently redirects/lands on exact SPA route `/r`.

This must be distinguished from internal API namespaces such as `/r/<slug>`.

The previous documentation ambiguity around `/r/<slug>` was corrected before this audit. This audit records that exact `/r` itself is still a real SPA browser route after root entry. No additional documentation edit was made because this audit is no-fix.

## 12. Historical/data-quality observations

These were observed but not treated as current Developer 2.4.5 binding defects:

- Some `prodpro/.developer/planner/tasks.json` task names already contain mojibake in stored data. Shrimp is displaying the stored text rather than introducing it.
- Some older pre-existing repository Turns remain unfinalized and therefore have no final_state.
- Multiple older Runner generations/process trees remain alive as draining/affinity-related state; this audit did not classify them as orphaned.
- A historical fatal Desktop WebView bridge log exists from 2026-11-16; it is not from the current r18 launch.

## 13. Pending Shrimp defect records

1. `7f0c9b3b-f3a0-45d1-b527-50d3d5b728e6` — Online Runner inventory divergence
2. `b9d7cd76-ad30-4b83-8eef-5b27376ab97e` — Online UI artifact stale / Close turn absent
3. `49f75dd1-f39a-4b9b-8996-5021cacf8e05` — Component set not converged
4. `b2996fae-8805-43ba-bae4-f2efd14e8003` — GitNexus index stale
5. `9f84071f-b39c-4664-af11-083d7dd83d17` — TypeScript LSP coverage missing
6. `d8a8a65d-c8c1-4026-9bf1-436bb2425288` — Desktop remote-release reconcile EndOfStream

All remain **pending**. No remediation was executed.

## Final audit conclusion

- **Shrimp repo-binding problem:** fixed / not reproducible in 2.4.5.
- **History/Handoff onboarding data:** useful and effective when read lazily; old unfinalized Turns remain a caveat.
- **Core Runner/Tunnel/Desktop:** healthy.
- **Provider startup:** healthy across all configured MCP servers.
- **Tool ecosystem:** mostly operational, with GitNexus freshness and TypeScript LSP coverage gaps.
- **Component convergence:** incomplete.
- **Desktop UI:** operational and visually healthy at repository-list level; contains `Close turn`.
- **Online UI:** **not healthy for current arsha state** because Edge Runner inventory and UI artifact are stale/divergent.
- **No fixes performed.**
