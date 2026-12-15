import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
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

test('Turn evidence stays visible newest-first while raw logs retain their own expansion', () => {
  const source = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  const overview = source.slice(source.indexOf('<section class="turn-progress"'), source.indexOf('<div class="bodyhost"'));
  assert.match(source, /right\.ordinal - left\.ordinal/);
  assert.match(overview, /logs\(\)\.filter\(item => item\.kind === 'review'\)/);
  assert.doesNotMatch(overview, /\.reverse\(\)|expandedItems|toggleDetail|Hide evidence|Read decision and evidence/);
  assert.match(source, /requestedReviews\.has\(item\.item_id\)/);
  assert.match(source, /requestedReviews\.add\(item\.item_id\);\s+void props\.store\.loadRepositoryLogItem\(item\.item_id\)/);
  assert.match(overview, /\['finding','decision','milestone','verification','blocker','continuation'\]/);
  assert.match(overview, /class="evidence-card" data-field=\{key\}/);
  assert.match(overview, /Retry loading evidence/);
  assert.match(source, /expanded\(\) \? '− Show less' : '\+ Show more'/);
  const css = readFileSync('ui/src/features/activity/observability.css', 'utf8');
  for (const field of ['decision', 'milestone', 'verification', 'blocker', 'continuation']) {
    assert(css.includes(`.evidence-card[data-field="${field}"]`));
  }
});

test('Turn conversation uses available width and scroll alignment clears the sticky header', () => {
  const css = readFileSync('ui/src/features/activity/guidance-preview.css', 'utf8');
  assert.match(css, /\.console-oracle \.guidance-conversation\s*\{[^}]*margin: 0;[^}]*width: 100%;[^}]*box-sizing: border-box;/);
  assert.match(css, /\.guidance-message\s*\{[^}]*max-width: 100%;/);
  assert.doesNotMatch(css, /min\(88%, 40rem\)/);
  const layout = readFileSync('ui/src/design/commercial.css', 'utf8');
  assert.match(layout, /html\s*\{\s*scroll-padding-block-start: calc\(var\(--rr-topbar-height\) \+ 12px\);/);
});

test('model replies and tool activity show aging timestamps using the existing Console clock', () => {
  const guidance = readFileSync('ui/src/features/activity/GuidancePanel.tsx', 'utf8');
  const body = guidance.slice(guidance.indexOf('export function relativeAge('), guidance.indexOf('export function GuidanceConversation('));
  const js = ts.transpileModule(body, {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText;
  const age = new Function('exports', `${js}; return relativeAge;`)({});
  const now = 10 * 86_400_000;
  for (const [elapsed, expected] of [[-60_000,'just now'],[0,'just now'],[59_999,'just now'],[60_000,'1 min ago'],[120_000,'2 min ago'],[3_600_000,'1 hr ago'],[86_400_000,'1 day ago'],[172_800_000,'2 days ago']] as const) {
    assert.equal(age(now-elapsed,now),expected);
  }
  const console = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(console, /now=\{clock\(\)\}/);
  assert.match(console, /relativeAge\(item\(\)\.occurred_at, clock\(\)\)/);
  assert.match(console, /relativeAge\(item\.occurred_at, clock\(\)\)/);
  assert.match(guidance, /messageTime\(message\(\)\.at\)/);
  assert.match(guidance, /relativeAge\(at, props\.now\)/);
  assert.doesNotMatch(guidance, /setInterval|new EventSource|new WebSocket/);
});

test('repository observability exposes Console v4 and one current Handoff without legacy semantic Activity pages', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manage, /\{ id: 'console', label: 'Console' \}/);
  assert.match(manage, /\{ id: 'handoff', label: 'Handoff' \}/);
  assert.doesNotMatch(manage, /\{ id: 'reports', label: 'Reports' \}/);
  assert.doesNotMatch(manage, /\{ id: 'activity', label: 'Activity' \}/);
  assert.doesNotMatch(manage, /<ReportsPanel/);

  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  const navigationSource = readFileSync('ui/src/components/Navigation.tsx', 'utf8');
  const appSource = readFileSync('ui/src/app/App.tsx', 'utf8');
  assert.doesNotMatch(consoleSource, /CONSOLE VISUAL ORACLE v4 · STRICT REPOSITORY SCOPE/);
  assert.match(consoleSource, /aria-label="Repository Conversation turns"/);
  assert.doesNotMatch(consoleSource, /class="turnhead" role="button"/);
  assert.match(consoleSource, /class="turn-row"/);
  assert.match(consoleSource, /props\.store\.historyLink\(\x27console\x27, turnId\)/);
  assert.match(consoleSource, /const selectedTurnId = \(\) => state\.historyTurn/);
  assert.match(consoleSource, /id=\{`turn-details-\$\{turnId\}`\}/);
  assert.match(consoleSource, /aria-label=\{`C \$\{compactId\(turn\(\)\.conversation_id\)\} — Copy Conversation ID/);
  assert.match(consoleSource, /aria-label=\{`T \$\{compactId\(turnId\)\} — Copy Turn ID/);
  const observabilityCss = readFileSync('ui/src/features/activity/observability.css', 'utf8');
  assert.match(observabilityCss, /\.turn-row:focus-visible/);
  assert.match(observabilityCss, /\.id-copy\{min-height:44px/);
  assert.match(observabilityCss, /\.turn-page-heading h2/);
  assert.match(observabilityCss, /\.show\{display:inline-flex;align-items:center;min-height:28px/);
  assert.match(observabilityCss, /\.meta summary\{display:inline-flex;align-items:center;min-height:28px/);
  assert.match(observabilityCss, /\.time\{[^}]*color:var\(--rr-text-dim\)/);
  assert.match(observabilityCss, /\.metagrid span\{[^}]*color:var\(--rr-text-dim\)/);
  assert.match(observabilityCss, /\.latest-live\{[^}]*color:var\(--rr-text-dim\)/);
  assert.match(consoleSource, /User prompt/);
  assert.match(consoleSource, /Execution log/);
  assert.match(consoleSource, /View in Preview/);
  assert.match(consoleSource, /open Turns in this view/);
  assert.match(consoleSource, /Load 20 older · lazy/);
  assert.match(consoleSource, /Turn-scoped history/);
  assert.match(consoleSource, /state\.historyRepository/);
  assert.match(consoleSource, /Close turn/);
  assert.match(consoleSource, /closeActiveRepositoryTurn/);
  assert.match(consoleSource, /event\.stopPropagation\(\)/);
  const turnDate = consoleSource.indexOf('class="turn-date"');
  const promptExcerpt = consoleSource.indexOf('class="excerpt"');
  const identityActions = consoleSource.indexOf('class="identityline"');
  assert(turnDate >= 0 && promptExcerpt > turnDate, 'Turn date must appear above the prompt summary');
  assert(identityActions > promptExcerpt, 'technical C/T copy actions must stay below the prompt summary');
  assert.match(consoleSource, /class="console-history-actions"/);
  assert.doesNotMatch(consoleSource, /hasActiveTurn\(\) \|\| state\.historyLoading/);
  assert.match(consoleSource, /Any live Turn is preserved/);
  assert.match(consoleSource, /liveConnection\(\) === 'idle'\) return 'NOT LIVE'/);
  const consoleHeader = consoleSource.slice(consoleSource.indexOf('class="bar"'), consoleSource.indexOf('console-history-error'));
  assert.match(consoleHeader, /History actions/);
  assert.match(consoleHeader, /Clear history…/);
  assert.match(navigationSource, /aria-label="Developer"/);
  assert.match(navigationSource, /id: 'browser', label: 'Browser', icon: 'browser'/);
  assert.match(navigationSource, /aria-label="Machine"/);
  assert.match(navigationSource, /aria-label="Settings"/);
  const manageSource = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manageSource, /state\.view === 'browser'/);
  assert.match(manageSource, /<BrowserPanel store=\{props\.store\}/);
  assert.match(navigationSource, /navigate\('console', repository/);
  assert.doesNotMatch(navigationSource, /navigate\('activity', repository/);
  assert.match(appSource, /if \(open && !wasOpen\) \{/);
  assert.match(appSource, /else if \(!open && wasOpen\) \{/);

  const handoff = readFileSync('ui/src/features/activity/HandoffPanel.tsx', 'utf8');
  assert.match(handoff, /Current repository state/);
  assert.match(handoff, /Repository continuity and onboarding/);
  assert.match(handoff, /Next actions/);
  assert.match(handoff, /Relevant artifacts/);
});

test('Browser preview stays a fixed-origin natural FloeBrowser projection with explicit tab lifecycle', () => {
  const previewPanel = readFileSync('ui/src/features/activity/PreviewPanel.tsx', 'utf8');
  const previewApi = readFileSync('ui/src/api/previews.ts', 'utf8');
  const runnerPreview = readFileSync('runner/src/preview.rs', 'utf8');
  const projection = readFileSync('runner/src/browser_projection.rs', 'utf8');
  const host = readFileSync('setup/tooling/browser-projection/host.mjs', 'utf8');
  const viewer = readFileSync('setup/tooling/browser-projection/viewer.ts', 'utf8');
  const linuxComponents = readFileSync('desktop/packaging/linux/build-components.py', 'utf8');
  const linuxBrowser = readFileSync('runner/src/linux_browser.rs', 'utf8');
  const browserTargets = readFileSync('runner/src/linux_browser_targets.rs', 'utf8');
  const turnResources = readFileSync('runner/src/turn_resources.rs', 'utf8');
  const native = readFileSync('runner/src/native.rs', 'utf8');
  const runtime = readFileSync('runner/src/runtime.rs', 'utf8');

  assert.match(previewPanel, /url\.origin===window\.location\.origin&&url\.pathname===`\/browser\/\$\{item\.id\}\/`/);
  assert.match(previewPanel, /closeTab\(item\)/);
  assert.doesNotMatch(previewPanel, /setPreviewState\(item,false\)/);
  assert.doesNotMatch(previewApi, /target_id/);

  assert.equal(existsSync('runner/src/preview-browser.html'), false);
  assert.doesNotMatch(runnerPreview, /Page\.startScreencast|Page\.screencastFrame|Input\.insertText|Input\.dispatchKeyEvent|\/interaction|BrowserTarget|browser_proxy/);
  assert.match(projection, /format!\("\{public_origin\}\/browser\/\{id\}\/"\)/);
  assert.match(host, /BrowserProjection\.attach/);
  assert.match(host, /authorize:\s*async \(\) => true/);
  assert.doesNotMatch(host, /DEVELOPER_BROWSER_PROJECTION_TOKEN|x-developer-projection-token|x-developer-browser-origin|securityHeaders|viewerAuthorized|timingSafeEqual/);
  assert.doesNotMatch(projection, /DEVELOPER_BROWSER_PROJECTION_TOKEN|x-developer-projection-token|x-developer-browser-origin|Origin mismatch|Origin is required/);
  assert.doesNotMatch(host, /Page\.startScreencast|Emulation\.setDeviceMetricsOverride|Input\./);
  assert.match(viewer, /DOMBrowserView/);
  assert.match(viewer, /webSocketConnection/);
  assert.doesNotMatch(viewer, /setViewportMode\('fit'\)/);
  assert.doesNotMatch(linuxComponents, /patch-floebrowser-fidelity/);
  assert.equal(existsSync('setup/tooling/patch-floebrowser-fidelity.mjs'), false);
  assert.match(linuxBrowser, /Target lifetime is explicit-close-only/);
  assert.match(linuxBrowser, /pub\(crate\) async fn release_if_unowned/);
  assert.match(linuxBrowser, /inventory\(\)\.is_empty\(\)/);
  assert.doesNotMatch(linuxBrowser, /close_turn_targets|reconcile_ended_targets/);
  assert.doesNotMatch(turnResources, /close_turn_targets|reconcile_ended_targets|Idle Browser cleanup/);
  assert.doesNotMatch(native, /close_turn_targets|reconcile_ended_targets/);
  assert.match(browserTargets, /pub session: String/);
  assert.doesNotMatch(browserTargets, /pub turn_id: String/);
  assert.doesNotMatch(runtime, /Browser page creation requires an active Turn/);
  assert.match(runtime, /actual == "close_page"[\s\S]*release_if_unowned/);
});

test('hosted verify is branch-scoped while canonical build and release stay main-gated', () => {
  const workflow = readFileSync('.github/workflows/developer-delivery.yml', 'utf8');
  assert.match(workflow, /if \[ "\$MODE" = verify \]; then/);
  assert.match(workflow, /refs\/heads\/\*\) VERIFY_BRANCH="\$\{GITHUB_REF#refs\/heads\/\}"/);
  assert.match(workflow, /refs\/heads\/\$VERIFY_BRANCH:refs\/remotes\/origin\/\$VERIFY_BRANCH/);
  assert.match(workflow, /git merge-base --is-ancestor "\$SOURCE_SHA" "refs\/remotes\/origin\/\$VERIFY_BRANCH"/);
  assert.match(workflow, /refs\/heads\/\$DEVELOPMENT_BRANCH:refs\/remotes\/origin\/\$DEVELOPMENT_BRANCH/);
  assert.match(workflow, /git merge-base --is-ancestor "\$SOURCE_SHA" "refs\/remotes\/origin\/\$DEVELOPMENT_BRANCH"/);
  assert.match(workflow, /git merge-base --is-ancestor refs\/remotes\/origin\/main "\$DEVELOPER_SOURCE_SHA"/);
});

test('native Active Work opens exact workspace history and can close an idle Turn', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  const historyApi = readFileSync('ui/src/api/history.ts', 'utf8');
  const server = readFileSync('runner/src/server.rs', 'utf8');
  assert.match(manage, /\?\? session\.workspace_root/);
  assert.match(manage, /turn\.state === 'ready'/);
  assert.match(manage, /closeActiveWorkTurn/);
  assert.match(store, /return \{ repository: repositoryPath \}/);
  assert.match(store, /typeof selector === 'string'/);
  assert.match(historyApi, /RepositoryHistorySelector = string \| \{ repository: string \}/);
  assert.match(server, /owner history accepts exactly one of project or repository/);
  assert.match(server, /owner history repository is not a live Developer workspace/);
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
  assert.match(consoleSource, /<Show when=\{active\(\) && continuationState\(turn\(\)\) === 'awaiting_model_continuation'\}>/);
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
    workspaceProject:()=>state.projects[0], activeWorkspace:()=>undefined, setState:(patch: object)=>Object.assign(state,patch),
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
  assert.match(close, /target\?\.status !== 'active'/);
  assert.match(close, /await refreshRepositoryHistory\(repositoryPath, conversationId\)/);
  assert.match(close, /refreshed\.status !== 'active'/);
  assert.match(close, /repositoryHistorySelectorForSnapshot\(snapshot, repositoryPath\)/);
  assert.match(close, /await closeRepositoryTurn\([\s\S]*conversationId,[\s\S]*turnId/);
  assert.match(close, /await reloadRepositoryHistoryAfterMutation\(snapshot, runner, repositoryPath\)/);
  assert.match(store, /'close_repository'/);
  assert.match(store, /closeActiveRepositoryTurn,/);
});

test('repository switching clears owner Conversation Turn detail state before loading the next repository', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /function clearRepositoryViews\(\): void/);
  assert.match(store, /historyRepository: null/);
  assert.match(store, /historyTurn: null/);
  assert.match(store, /historyDetails: \{\}/);
  assert.match(store, /if \(path\) void refreshRepositoryHistory\(path, context\.conversation \|\| undefined\)/);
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
  assert.match(load, /turnId,\s+view: view \?\? 'details'/);
  const refresh = source.slice(source.indexOf('  async function refreshRepositoryTurn('), source.indexOf('  async function reloadRepositoryHistoryAfterMutation('));
  assert.match(refresh, /view: 'logs'/);
  assert.match(refresh, /existing.log_items === undefined/);
  const panel = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(panel, /Loading from Runner/);
  assert.doesNotMatch(panel, /aria-label="Turn evidence"/);
  assert.match(panel, /open\(\) && turn\(\)\.hydrated/);
  assert.match(panel, /Load 20 older · lazy/);
  assert.match(panel, /Show more/);
});

function consoleFunction(name: string, bindings: Record<string, unknown>) {
  const source = ts.createSourceFile('ConsolePanel.tsx', readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8'), ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  let body = '';
  const visit = (node: ts.Node) => {
    if (ts.isFunctionDeclaration(node) && node.name?.text === name) body = node.getText(source);
    ts.forEachChild(node, visit);
  };
  visit(source);
  assert(body, name);
  const js = ts.transpileModule(body, { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText;
  return new Function(...Object.keys(bindings), `${js}; return ${name};`)(...Object.values(bindings));
}

test('prompt preview stays bounded and exact prompt loads only on Show more, then collapses without refetch', async () => {
  const exact = 'exact long prompt\n'.repeat(10000);
  const turn: any = { turn_id: 'T', metadata: { prompt_preview: exact.slice(0, 240) } };
  const preview = consoleFunction('promptPreview', { metaString: (m: any, k: string) => m[k] });
  assert.equal(preview({ ...turn, user_prompt: exact }), exact.slice(0, 240));
  let expanded: any = {}, loading: any = {}, calls = 0;
  const toggle = consoleFunction('togglePrompt', {
    expandedPrompts: () => expanded, loadingPrompts: () => loading,
    setExpandedPrompts: (f: any) => { expanded = f(expanded); },
    setLoadingPrompts: (f: any) => { loading = f(loading); },
    props: { store: { repositoryTurns: () => [turn], loadRepositoryTurn: async (id: string, view: string) => {
      assert.equal(id, 'T'); assert.equal(view, 'prompt'); calls++; turn.user_prompt = exact;
    } } },
  });
  assert.equal(calls, 0);
  await toggle(turn); assert.equal(calls, 1); assert.equal(expanded.T, true); assert.equal(turn.user_prompt, exact);
  await toggle(turn); assert.equal(expanded.T, false);
  await toggle(turn); assert.equal(calls, 1); assert.equal(expanded.T, true);
  const panel = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(panel, /expandedPrompts\(\)\[turnId\] \? turn\(\)\.user_prompt : promptPreview\(turn\(\)\)/);
  assert(panel.indexOf('aria-label={`Delete Turn') < panel.indexOf('<div class="bodyhost"'));
});

test('exact Turn deletion uses its own Conversation, protects active Turns and reloads authoritative history', async () => {
  const target = { turn_id: 'old', conversation_id: 'old-chat', status: 'superseded_unfinalized' };
  const snapshot = { project: 'repo', conversation: { conversation_id: 'new-chat' }, turn_id: 'live', history: { turns: [target] } };
  const state: any = { historyRepository: snapshot, selectedRunner: 'arsha', workspacePath: 'repo-path', historyLoading: false };
  let calls = 0, reloaded = false;
  const remove = storeFunction('deleteRepositoryHistoryTurn', '  async function clearRepositoryHistoryTurns(', {
    state, setState: (next: any) => Object.assign(state, next), historyIdentityCurrent: () => true,
    deleteRepositoryTurn: async (...args: any[]) => { assert.deepEqual(args, ['arsha', 'repo', 'old-chat', 'old']); calls++; return { deleted: 1 }; },
    reloadRepositoryHistoryAfterMutation: async () => { reloaded = true; state.historyRepository = { ...snapshot, history: { turns: [] } }; },
  });
  assert.equal(await remove('old'), 1); assert.equal(calls, 1); assert(reloaded);
  target.status = 'active'; state.historyRepository = snapshot;
  await assert.rejects(remove('old'), /Close this active Turn/); assert.equal(calls, 1);
});

test('Console details are a single prompt-free request and explicit prompt hydration preserves loaded evidence', async () => {
  const state: any = { selectedRunner: 'arsha', workspacePath: 'path', historyRepository: { project: 'repo', history: { turns: [{ turn_id: 'T', conversation_id: 'chat', hydrated: false }] } } };
  const requests: any[] = [];
  const load = storeFunction('loadRepositoryTurn', '  async function refreshRepositoryTurn(', {
    state, setState: (next: any) => Object.assign(state, next), historyIdentityCurrent: () => true,
    repositoryHistorySelectorForSnapshot: () => 'repo',
    readRepositoryHistory: async (_r: string, _p: string, query: any) => {
      requests.push(query); return { history: { turns: [{ turn_id: 'T', conversation_id: 'chat', hydrated: query.view === 'details', ...(query.view === 'prompt' ? { user_prompt: 'exact full prompt' } : { log_items: [{ item_id: 'L' }], artifacts: [] }) }] } };
    },
    updateRepositoryTurn: (_s: any, _r: any, _p: any, _id: any, update: any) => { state.historyRepository.history.turns[0] = update(state.historyRepository.history.turns[0]); },
  });
  await load('T'); assert.equal(requests[0].view, 'details'); assert.equal(state.historyRepository.history.turns[0].user_prompt, undefined);
  await load('T', 'prompt'); assert.equal(requests[1].view, 'prompt'); assert.equal(state.historyRepository.history.turns[0].hydrated, true);
  assert.deepEqual(state.historyRepository.history.turns[0].log_items, [{ item_id: 'L' }]);
});


test('Turn artifact UI shows exhaustive count, stable refs, Open actions and unchanged empty state', () => {
  const count = consoleFunction('turnArtifactCount', {
    metaNumber: (metadata: any, key: string) => {
      const value = metadata?.[key];
      return typeof value === 'number' ? value : undefined;
    },
  });
  const turn: any = {
    metadata: {},
    artifacts: [
      { artifact_id: 'doc-a', label: 'A.md', uri: 'docs/A.md', stale: false },
      { artifact_id: 'doc-b', label: 'B.md', uri: 'docs/B.md', stale: false },
    ],
  };
  assert.equal(count(turn), 2);

  const panel = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  const artifactApi = readFileSync('ui/src/api/artifacts.ts', 'utf8');
  const routing = readFileSync('edge/src/routing.ts', 'utf8');
  assert.match(panel, /turnArtifactCount\(turn\(\)\)/);
  assert.match(panel, /View in Preview/);
  const preview = readFileSync('ui/src/features/activity/PreviewPanel.tsx', 'utf8');
  assert.match(preview, /item.label/);
  assert.match(preview, /artifactContentUrl/);
  assert.match(preview, /Remove from Developer/);

  assert.match(artifactApi, /managedPath\(runner\) \+ '\/artifacts\/content\?id='/);
  assert.match(artifactApi, /encodeURIComponent\(artifactId\)/);
  assert.match(routing, /'\/artifacts\/content': 'proxied'/);
});


test('Turn navigation uses one deep-link authority with explicit Conversation identity', () => {
  const state = { view:'console', workspacePath:'/repo', historyTurn:'old',
    historyRepository:{history:{turns:[{turn_id:'selected',conversation_id:'conversation'}]}} };
  const calls: unknown[][] = [];
  const link = storeFunction('historyLink', '\n  function planLink(', {
    state, historyView:()=>true, navigate:(...args: unknown[])=>calls.push(args),
  });
  link('console','selected');
  assert.deepEqual(calls[0],['console','/repo',true,{turn:'selected',conversation:'conversation'}]);
  link('console',null);
  assert.deepEqual(calls[1],['console','/repo',true,{turn:'',conversation:''}]);
});

test('a reloaded older Turn hydrates from its exact deep link without guessing a Conversation', async () => {
  for (const returnedConversation of ['conversation-older','wrong-conversation']) {
    const state: any = {selectedRunner:'runner',workspacePath:'/repo',historyTurn:'older',
      historyRepository:{project:'project',history:{turns:[]}}};
    const requests: any[] = [];
    const load = storeFunction('loadRepositoryTurn', '\n  async function openRepositorySourceTurn(', {
      state, location:{hash:'#workspace?view=console&turn=older&conversation=conversation-older'},
      setState:(update:any)=>Object.assign(state,update),
      repositoryHistorySelectorForSnapshot: () => 'project',
      readRepositoryHistory:async (...args:any[])=>{ requests.push(args); return {history:{turns:[{
        turn_id:'older',conversation_id:returnedConversation,metadata:{},log_items:[],artifacts:[],
      }]}}; },
      historyIdentityCurrent:()=>true,
      mergeRepositoryTurns:(incoming:any[],existing:any[])=>[...incoming,...existing],
      updateRepositoryTurn:()=>{throw new Error('an absent Turn must be inserted into the existing history');},
    });
    await load('older');
    assert.equal(requests.length,1);
    assert.equal(requests[0][2].conversationId,'conversation-older');
    assert.equal(requests[0][2].turnId,'older');
    assert.equal(state.historyTurn,'older');
    if(returnedConversation==='conversation-older') {
      assert.equal(state.historyRepository.history.turns[0].hydrated,true);
    } else {
      assert.equal(state.historyRepository.history.turns.length,0);
      assert.match(state.historyError,/inconsistent Conversation\/Turn identity/);
    }
  }
});


test('Unified history keeps newest ordering and applies an optional branch before paging', () => {
  const merge = storeFunction('mergeRepositoryTurns', '  function repositoryOutputConsistent');
  const turns = merge([{turn_id:'older', started_at:1}], [{turn_id:'newer', started_at:2}]);
  assert.deepEqual(turns.map((turn: {turn_id: string}) => turn.turn_id), ['newer', 'older']);
  const source = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(source, /branch: repositoryScope \? state.historyBranch/);
  assert.match(source, /historyBranch: branch.trim\(\), historyRepository: null/);
  assert.match(readFileSync('ui/src/api/history.ts', 'utf8'), /\['branch', options.branch\]/);
});


test('active work shows one Project with individually identifiable live branch Turns', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manage, /class="rr-active-project"/);
  assert.match(manage, /each=\{session.active_turns\}/);
  assert.match(manage, /turn.branch/);
  assert.match(manage, /turn.title/);
  assert.match(manage, /conversation: turn.session_id, turn: turn.turn_id/);
  assert.match(manage, /Idle · Turn open/);
  const css = readFileSync('ui/src/design/commercial.css', 'utf8');
  assert.match(css, /\.rr-active-turn__copy \{[^}]*min-width: 0;[^}]*overflow-wrap: anywhere;/);
  assert.match(css, /\.rr-active-turn > \.rr-button \{[^}]*min-height: 44px;/);
});

 test('Console branch selector uses existing repository status and immediate history filtering', () => {
  const source = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(source, /repositoryStatus\(runner, project\)/);
  assert.match(source, /status\.branches\.map\(branch => branch\.name\)/);
  assert.match(source, /<select value=\{state\.historyBranch\}/);
  assert.match(source, /onChange=\{event => void props\.store\.filterRepositoryHistory\(event\.currentTarget\.value\)\}/);
  assert.match(source, /<option value="">All branches<\/option>/);
  assert.doesNotMatch(source, /<input name="branch"|<button[^>]*>Filter<\/button>/);
  const css = readFileSync('ui/src/features/activity/observability.css', 'utf8');
  assert.match(css, /console-list-toolbar/);
  const controls = css.slice(css.indexOf('.console-oracle .console-history-actions__body{'), css.indexOf('.console-oracle .console-history-actions__body>div'));
  assert.doesNotMatch(controls, /position:absolute|z-index/);
});
