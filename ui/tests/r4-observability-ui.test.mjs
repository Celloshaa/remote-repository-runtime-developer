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

test('R7C repository surface taxonomy keeps Console and Handoff only', () => {
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  assert.match(manage, /\{ id: 'console', label: 'Console' \}/);
  assert.match(manage, /\{ id: 'handoff', label: 'Handoff' \}/);
  assert.doesNotMatch(manage, /\{ id: 'reports', label: 'Reports' \}/);
  assert.doesNotMatch(manage, /\{ id: 'activity', label: 'Activity' \}/);
  assert.doesNotMatch(manage, /<ReportsPanel/);
  assert.doesNotMatch(manage, /Active finding/);
  assert.match(manage, /currentRepositoryHandoff/);
  assert.match(manage, /latestRepositoryTurn/);
});

test('R7C Console is a TurnBundle stream with lazy detail and inline findings', () => {
  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(consoleSource, /aria-label="Repository TurnBundle stream"/);
  assert.match(consoleSource, /User Prompt/);
  assert.match(consoleSource, /Chronological log/);
  assert.match(consoleSource, /Produced Artifacts/);
  assert.match(consoleSource, /loadRepositoryLogItem/);
  assert.match(consoleSource, /Show more/);
  assert.match(consoleSource, /console-log-row--finding/);
  assert.match(consoleSource, /loadOlderRepositoryHistory/);
  assert.match(consoleSource, /top \+ timeline\.scrollHeight - height/);
  assert.doesNotMatch(consoleSource, /HistoryDiagnosticsPanel/);
});

test('R7C Handoff is one current RHS-1 snapshot with no feed', () => {
  const handoff = readFileSync('ui/src/features/activity/HandoffPanel.tsx', 'utf8');
  assert.match(handoff, /Current Handoff snapshot/);
  assert.match(handoff, /One replaceable RHS-1 snapshot/);
  assert.match(handoff, /Next actions/);
  assert.match(handoff, /Completed/);
  assert.match(handoff, /Verification/);
  assert.match(handoff, /Blockers/);
  assert.match(handoff, /Changed areas/);
  assert.match(handoff, /Relevant artifacts/);
  assert.doesNotMatch(handoff, /HistoryFilters/);
  assert.doesNotMatch(handoff, /Meaningful history/);
});

test('R7C turn filters and responsive CSS cover the unified history layout', () => {
  const filters = readFileSync('ui/src/features/activity/HistoryFilters.tsx', 'utf8');
  assert.match(filters, /All loaded turns/);
  assert.match(filters, /Repository history/);
  assert.doesNotMatch(filters, /Work session/);

  const css = readFileSync('ui/src/features/activity/observability.css', 'utf8');
  assert.match(css, /@media\(max-width:650px\)/);
  assert.match(css, /:focus-visible/);
  assert.match(css, /\.turn-bundle/);
  assert.match(css, /\.console-log-row--finding/);
  assert.match(css, /\.handoff-summary__hero/);
});

test('R7C keeps live churn exclusive to Console and refreshes Runner TurnBundles', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /const historyLiveView = \(view: string\): boolean => view === 'console'/);
  assert.match(store, /historyLiveView\(previousView\) && !historyLiveView\(view\)/);
  assert.match(store, /const needsLiveConsole = historyLiveView\(view\) && !activityObserverLive/);
  assert.match(store, /void refreshRepositoryHistory\(\)/);
  assert.match(store, /'query_history'/);
  assert.match(store, /'read_log_item'/);
  assert.match(store, /activityObserverLive = true/);
  assert.match(store, /activityObserverLive = false/);
});
