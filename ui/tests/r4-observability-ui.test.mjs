import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import ts from 'typescript';

const modelSource = readFileSync('ui/src/features/activity/model.ts', 'utf8');
const compiled = ts.transpileModule(modelSource, {
  compilerOptions: {
    module: ts.ModuleKind.ESNext,
    target: ts.ScriptTarget.ES2022,
  },
}).outputText;
const model = await import(
  `data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`
);

test('R4 projections separate Console, Handoff and Reports over one event stream', () => {
  const events = [
    {
      event_id: 'tool-a',
      session_id: 'session-1',
      turn_id: 'turn-1',
      timestamp: 10,
      source: 'tool',
      tool: 'octofs__view',
      verb: 'viewed',
      text: 'Viewed source',
      status: 'success',
      references: { span_id: 'span-a' },
    },
    {
      event_id: 'handoff:continuation',
      session_id: 'session-1',
      turn_id: 'turn-1',
      timestamp: 11,
      source: 'journal',
      tool: 'octofs__view',
      verb: 'continuation',
      text: 'Continue without semantic change.',
      references: {
        handoff_id: 'continuation',
        linked_event_id: 'tool-a',
      },
    },
    {
      event_id: 'handoff:finding-a',
      session_id: 'session-1',
      turn_id: 'turn-1',
      timestamp: 12,
      source: 'journal',
      tool: 'octofs__view',
      verb: 'finding',
      text: 'Original finding',
      references: {
        handoff_id: 'finding-a',
        linked_event_id: 'tool-a',
        finding_state: 'active',
      },
    },
    {
      event_id: 'tool-b',
      session_id: 'session-1',
      turn_id: 'turn-2',
      timestamp: 13,
      source: 'tool',
      tool: 'octofs__view',
      verb: 'viewed',
      text: 'Viewed corrected source',
      status: 'success',
      references: { span_id: 'span-b' },
    },
    {
      event_id: 'handoff:finding-b',
      session_id: 'session-1',
      turn_id: 'turn-2',
      timestamp: 14,
      source: 'journal',
      tool: 'octofs__view',
      verb: 'finding',
      text: 'Corrected finding',
      references: {
        handoff_id: 'finding-b',
        linked_event_id: 'tool-b',
        finding_state: 'active',
        supersedes_handoff_id: 'finding-a',
      },
    },
    {
      event_id: 'handoff:handoff',
      session_id: 'session-1',
      turn_id: 'turn-2',
      timestamp: 15,
      source: 'journal',
      tool: 'close_repository',
      verb: 'handoff',
      text: 'Continue with the corrected state.',
      references: {
        handoff_id: 'handoff-final',
        linked_event_id: 'close-event',
      },
    },
    {
      event_id: 'other-session',
      session_id: 'session-2',
      turn_id: null,
      timestamp: 16,
      source: 'tool',
      tool: 'shell',
      verb: 'ran',
      text: 'Other session',
      status: 'success',
      references: {},
    },
  ];

  assert.deepEqual(
    model.consoleEvents(events, 'session-1').map(event => event.event_id),
    ['tool-a', 'tool-b'],
  );
  assert.deepEqual(
    model.consoleEvents(events, 'session-1', 'turn-1').map(event => event.event_id),
    ['tool-a'],
  );
  assert.deepEqual(
    model.handoffHistory(events, 'session-1').map(event => event.event_id),
    ['handoff:finding-a', 'handoff:finding-b', 'handoff:handoff'],
  );

  const reports = model.findingReports(events, 'session-1');
  assert.equal(reports[0].state, 'superseded');
  assert.equal(reports[1].state, 'active');
  assert.equal(model.latestActiveFinding(events, 'session-1').report_id, 'finding-b');

  const summary = model.handoffSummary(events, 'session-1');
  assert.equal(summary.next_safe_action, 'Continue with the corrected state.');
  assert.equal(summary.findings.length, 1);
  assert.equal(summary.findings[0].report_id, 'finding-b');
  assert.equal(model.latestConsoleEvent(events, 'session-1').event_id, 'tool-b');
});

test('R4 repository surface taxonomy removes Activity from the visible tab contract', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manage, /\{ id: 'console', label: 'Console' \}/);
  assert.match(manage, /\{ id: 'handoff', label: 'Handoff' \}/);
  assert.match(manage, /\{ id: 'reports', label: 'Reports' \}/);
  assert.doesNotMatch(manage, /\{ id: 'activity', label: 'Activity' \}/);
  assert.doesNotMatch(manage, /ActivityPanel/);
  assert.match(manage, /HistoryDiagnosticsPanel/);
  assert.match(manage, /Repository history diagnostics/);
  assert.match(manage, /selectLatestConsoleEvent/);
  assert.match(manage, /selectLatestActiveFinding/);
  assert.match(manage, /currentHandoffSummary/);
});

test('Console is a dense mechanical stream and owner diagnostics stay outside it', () => {
  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(consoleSource, /aria-label="Console event stream"/);
  assert.match(consoleSource, /Load older Console events/);
  assert.match(consoleSource, /timeline\.scrollTop = timeline\.scrollHeight/);
  assert.match(consoleSource, /top \+ timeline\.scrollHeight - height/);
  assert.match(consoleSource, /Inspect/);
  assert.doesNotMatch(consoleSource, /Current Task/);
  assert.doesNotMatch(consoleSource, /HistoryDiagnosticsPanel/);
  assert.doesNotMatch(consoleSource, /FindingReport/);

  const diagnostics = readFileSync(
    'ui/src/features/activity/HistoryDiagnosticsPanel.tsx',
    'utf8',
  );
  assert.match(diagnostics, /Export selected Work Session/);
  assert.match(diagnostics, /Delete selected Work Session history/);
  assert.match(diagnostics, /Purge recorded history by date range/);
});

test('shared history filters and responsive CSS cover session/turn and compact layouts', () => {
  const filters = readFileSync('ui/src/features/activity/HistoryFilters.tsx', 'utf8');
  assert.match(filters, /Work session/);
  assert.match(filters, /All turns/);
  assert.match(filters, /historyLink\(props\.surface/);

  const css = readFileSync('ui/src/features/activity/observability.css', 'utf8');
  assert.match(css, /@media\(max-width:650px\)/);
  assert.match(css, /:focus-visible/);
  assert.match(css, /\.console-stream/);
  assert.match(css, /\.handoff-summary__grid/);
  assert.match(css, /\.reports-list/);
});

test('post-R5 responsiveness keeps live-tail churn exclusive to Console', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /const historyLiveView = \(view: string\): boolean => view === 'console'/);
  assert.match(store, /historyLiveView\(previousView\) && !historyLiveView\(view\)/);
  assert.match(store, /const needsLiveConsole = historyLiveView\(view\) && !activityObserverLive/);
  assert.match(store, /const wantsLiveTail = historyLiveView\(state\.view\)/);
  assert.match(store, /activityConnection: wantsLiveTail \? activityOrientation\(value\) : 'history'/);
  assert.match(store, /if \(!value\.live \|\| !wantsLiveTail\)/);
  assert.match(store, /activityObserverLive = true/);
  assert.match(store, /activityObserverLive = false/);
});
