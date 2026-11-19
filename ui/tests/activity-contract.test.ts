import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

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

test('new Turn transition keeps fresh header state authoritative while preserving lazy evidence', () => {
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
  assert.match(openRepository, /const currentHistory = state\.historyRepository/);
  assert.match(openRepository, /turn_id: structured\.turn_id/);
  assert.match(openRepository, /turns: mergeRepositoryTurns\(structured\.history\.turns, currentHistory\.history\.turns\)/);
  assert.match(merge, /\.\.\.turn,\s*\.\.\.existing,/s);
  assert.match(merge, /metadata: \{ \.\.\.turn\.metadata, \.\.\.existing\.metadata \}/);
  assert.match(merge, /hydrated: turn\.hydrated \|\| existing\.hydrated/);
  assert.match(consoleSource, /<Show when=\{active\(\) && continuationState\(turn\) === 'awaiting_model_continuation'\}>/);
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
