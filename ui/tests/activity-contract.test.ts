import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import ts from 'typescript';

function storeFunction(name: string, next: string, bindings: Record<string, unknown> = {}) {
  const source = readFileSync('ui/src/app/store.ts', 'utf8');
  const start = source.indexOf(`  function ${name}(`);
  const asyncStart = source.indexOf(`  async function ${name}(`);
  const body = source.slice(start < 0 ? asyncStart : start, source.indexOf(next, start < 0 ? asyncStart : start));
  const js = ts.transpileModule(body, { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
  return new Function(...Object.keys(bindings), `${js}; return ${name};`)(...Object.values(bindings));
}

test('repository observability exposes Console v4 and one current Handoff without legacy semantic Activity pages', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manage, /\{ id: 'console', label: 'Console' \}/);
  assert.match(manage, /\{ id: 'handoff', label: 'Handoff' \}/);
  assert.doesNotMatch(manage, /\{ id: 'reports', label: 'Reports' \}/);
  assert.doesNotMatch(manage, /\{ id: 'activity', label: 'Activity' \}/);
  assert.doesNotMatch(manage, /<ReportsPanel/);

  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.doesNotMatch(consoleSource, /CONSOLE VISUAL ORACLE v4 · STRICT REPOSITORY SCOPE/);
  assert.match(consoleSource, /aria-label="Repository Conversation turns"/);
  assert.match(consoleSource, /User prompt/);
  assert.match(consoleSource, /Execution log/);
  assert.match(consoleSource, /Artifacts ·/);
  assert.match(consoleSource, /repository Turn history · newest first · details load on demand/);
  assert.match(consoleSource, /Load 20 older · lazy/);
  assert.match(consoleSource, /Prompt → Log → Metadata \(collapsed\) → Artifacts/);
  assert.match(consoleSource, /state\.historyRepository/);
  assert.match(consoleSource, /Close turn/);
  assert.match(consoleSource, /closeActiveRepositoryTurn/);
  assert.match(consoleSource, /event\.stopPropagation\(\)/);

  const handoff = readFileSync('ui/src/features/activity/HandoffPanel.tsx', 'utf8');
  assert.match(handoff, /Current repository state/);
  assert.match(handoff, /One continuously updated structured document/);
  assert.match(handoff, /Next actions/);
  assert.match(handoff, /Relevant artifacts/);
});

test('owner UI repository history is read-only and does not use model Conversation MCP history calls', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  const historyApi = readFileSync('ui/src/api/history.ts', 'utf8');
  assert.match(store, /historyRepository: OwnerRepositoryHistorySnapshot \| null/);
  assert.match(store, /readRepositoryHistory\(/);
  assert.match(store, /readRepositoryLogItem\(/);
  assert.doesNotMatch(store, /'query_history'/);
  assert.doesNotMatch(store, /'read_log_item'/);
  assert.match(historyApi, /\/history\?/);
  assert.match(historyApi, /\/history\/log\?/);
  assert.match(historyApi, /cache: 'no-store'/);
});

test('inspection uses Owner history and keeps fresh header state authoritative while preserving lazy evidence', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  const openRepository = store.slice(
    store.indexOf('  async function openRepository('),
    store.indexOf('  async function closeRepository('),
  );
  const merge = store.slice(
    store.indexOf('  function mergeRepositoryTurns('),
    store.indexOf('  function repositoryOutputConsistent('),
  );
  assert.match(openRepository, /navigate\(destinationView, repository\)/);
  assert.doesNotMatch(openRepository, /request\(|open_repository|user_prompt/);
  assert.doesNotMatch(merge, /\.\.\.turn,/);
  assert.doesNotMatch(merge, /\.\.\.turn\.metadata/);
  assert.match(merge, /hydrated: turn\.hydrated \|\| existing\.hydrated/);
  assert.match(consoleSource, /<Show when=\{active\(\) && continuationState\(turn\) === 'awaiting_model_continuation'\}>/);
});

test('fresh Turn headers replace lifecycle metadata while retaining only lazy evidence', () => {
  const merge = storeFunction('mergeRepositoryTurns', '  function repositoryOutputConsistent(');
  const stale = {
    turn_id: 'old', conversation_id: 'chat-old', ordinal: 1, started_at: 1,
    status: 'active', hydrated: true, user_prompt: 'exact prompt',
    metadata: { continuation_state: 'awaiting_model_continuation', log_count: 1 },
    log_items: [{ item_id: 'log' }], log_has_more: true, log_next_cursor: 'cached-log',
    artifacts: [{ artifact_id: 'artifact' }], artifact_has_more: true, artifact_next_cursor: 'cached-artifact',
  };
  const fresh = {
    turn_id: 'old', conversation_id: 'chat-old', ordinal: 1, started_at: 1,
    status: 'interrupted', completed_at: 2, hydrated: false,
    metadata: { log_count: 2 }, log_has_more: false, artifact_has_more: false,
  };
  const [merged] = merge([fresh], [stale]);
  assert.equal(merged.status, 'interrupted');
  assert.deepEqual(merged.metadata, fresh.metadata);
  assert.equal(merged.completed_at, 2);
  assert.equal(merged.user_prompt, stale.user_prompt);
  assert.deepEqual(merged.log_items, stale.log_items);
  assert.deepEqual(merged.artifacts, stale.artifacts);
  assert.equal(merged.log_has_more, false);
  assert.equal(merged.log_next_cursor, undefined);
  assert.equal(merged.artifact_next_cursor, undefined);
  assert.equal(merged.hydrated, true);
  const withoutMetadata = { ...fresh, metadata: undefined };
  assert.equal(merge([withoutMetadata], [stale])[0].metadata, undefined);
  const hydrated = { ...fresh, hydrated: true, user_prompt: 'fresh prompt', log_items: [], artifacts: [] };
  assert.deepEqual(merge([hydrated], [stale])[0], hydrated);
});

test('Owner open and restored Console links only navigate and inspect the existing model Turn', async () => {
  const state: any = {selectedRunner:'arsha', runners:[{slug:'arsha'}], workspacePath:'/fixture', view:'console', projects:[{name:'Fixture',working_dirs:['/fixture']}], historyRepository:{turn_id:'model-turn'}};
  const location = {href:'https://developer.test/#workspace?view=console&repository=/fixture',hash:'#workspace?view=console&repository=/fixture'};
  const reads: string[] = [];
  const navigate = storeFunction('navigate', '  function restoreNavigation(', {
    state, location, history:{pushState:()=>{}}, restoredUrl:'',
    workspaceProject:()=>state.projects[0], setState:(patch: object)=>Object.assign(state,patch),
    refreshRepositoryHistory:(path:string)=>reads.push(path),
    desktopAvailable:()=>true,
  });
  const open = storeFunction('openRepository','  async function closeRepository(', {state,navigate});
  await open('/fixture','console');
  const restore = storeFunction('restoreNavigation','  function clearRunnerContext(', {state,location,navigate,restoredUrl:''});
  restore();
  assert.deepEqual(reads,['/fixture','/fixture']);
  assert.equal(state.historyRepository.turn_id,'model-turn');
});

test('Handoff reset needs no Conversation and immediately installs authoritative null without repaging history', async () => {
  for (const conversation of [null,{conversation_id:'model-chat'}]) {
    const snapshot = {project:'Fixture',repository:'/fixture',conversation,handoff:{goal:'old'},history:{turns:[{turn_id:'model-turn'}],has_more:true,next_cursor:'older'}};
    const state:any={selectedRunner:'arsha',workspacePath:'/fixture',historyRepository:snapshot};
    const reset = storeFunction('resetRepositoryHistoryHandoff','  async function loadOlderRepositoryTurnLogs(', {
      state,setState:(patch:object)=>Object.assign(state,patch),historyIdentityCurrent:()=>true,
      resetRepositoryHandoff:async(...args:unknown[])=>{assert.deepEqual(args,['arsha','Fixture']);return {deleted:1,handoff:null};},
    });
    assert.equal(await reset(),true);
    assert.equal(state.historyRepository.handoff,null);
    assert.equal(state.historyRepository.history,snapshot.history);
    assert.equal(state.historyLoading,false);
  }
});

test('manual active Turn close uses repository lifecycle authority and refreshes history', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  const close = store.slice(store.indexOf('  async function closeActiveRepositoryTurn('), store.indexOf('  function mergeRepositoryTurns('));
  assert.match(close, /opened\.turn_id !== turnId/);
  assert.match(close, /await closeRepository\(\)/);
  assert.match(close, /await refreshRepositoryHistory\(repositoryPath\)/);
  assert.match(store, /'close_repository'/);
  assert.match(store, /closeActiveRepositoryTurn,/);
});

test('repository switching clears owner Conversation Turn detail state before loading the next repository', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /function clearRepositoryViews\(\): void/);
  assert.match(store, /historyRepository: null/);
  assert.match(store, /historyTurn: null/);
  assert.match(store, /historyDetails: \{\}/);
  assert.match(store, /if \(path\) void refreshRepositoryHistory\(path\)/);
  assert.match(store, /state\.selectedRunner === runner/);
  assert.match(store, /state\.workspacePath === repositoryPath/);
  assert.match(store, /current\?\.conversation\?\.conversation_id === snapshot\.conversation\?\.conversation_id/);
});

test('Runner and Edge expose owner repository history while semantic Activity history remains retired', () => {
  const server = readFileSync('runner/src/server.rs', 'utf8');
  const worker = readFileSync('edge/src/worker.ts', 'utf8');
  const routing = readFileSync('edge/src/routing.ts', 'utf8');
  assert.match(server, /path == format!\("\{mcp_path\}\/history"\)/);
  assert.match(server, /path == format!\("\{mcp_path\}\/history\/log"\)/);
  assert.match(server, /path == format!\("\{mcp_path\}\/history\/observe"\)/);
  assert.match(server, /RepositoryHistoryMoved/);
  assert.match(worker, /history.*log\|observe/);
  assert.match(worker, /routeOwnerHistory\(request, env, slug\)/);
  assert.match(routing, /'\/history': 'proxied'/);
  assert.match(routing, /'\/history\/log': 'proxied'/);
  assert.match(routing, /'\/history\/observe': 'proxied'/);
});

test('Desktop owner change bridge remains push-only with explicit subscribe/unsubscribe lifecycle', () => {
  const desktop = readFileSync('ui/src/app/desktop.ts', 'utf8');
  const bridge = readFileSync('desktop/Developer.Desktop/ActivityStreamBridge.cs', 'utf8');
  assert.match(desktop, /activitySubscriptions\.set\(subscriptionId, callbacks\)/);
  assert.match(desktop, /request<\{ subscribed: boolean \}>\('activity\.subscribe'/);
  assert.match(desktop, /request<\{ unsubscribed: boolean \}>\('activity\.unsubscribe'/);
  assert.match(desktop, /callbacks\.onChanged\(streamEvent\.data, streamEvent\.revision\)/);
  assert.match(desktop, /callbacks\.onReconnecting\(\)/);
  assert.match(bridge, /HttpCompletionOption\.ResponseHeadersRead/);
  assert.match(bridge, /Last-Event-ID/);
  assert.doesNotMatch(bridge, /PeriodicTimer|setInterval/);
});

test('Turn sections request only selected evidence and live refresh never hydrates other sections', () => {
  const source = readFileSync('ui/src/app/store.ts', 'utf8');
  const load = source.slice(source.indexOf('  async function loadRepositoryTurn('), source.indexOf('  async function refreshRepositoryTurn('));
  assert.match(load, /view\?: 'prompt' \| 'logs' \| 'artifacts' \| 'final_state'/);
  assert.match(load, /turnId,\s+view,/);
  const refresh = source.slice(source.indexOf('  async function refreshRepositoryTurn('), source.indexOf('  async function reloadRepositoryHistoryAfterMutation('));
  assert.match(refresh, /view: 'logs'/);
  assert.match(refresh, /existing.log_items === undefined/);
  const panel = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(panel, /Loading from Runner/);
  assert.doesNotMatch(panel, /aria-label="Turn evidence"/);
  assert.match(panel, /open\(\) && turn.hydrated/);
  assert.match(panel, /Load 20 older · lazy/);
  assert.match(panel, /Show more/);
});
