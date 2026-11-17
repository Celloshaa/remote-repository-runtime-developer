import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';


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

test('R7D refreshes Runner TurnBundles through the generic owner observer only', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  assert.match(store, /requested\.has\('active_work'\)/);
  assert.match(store, /tasks\.push\(refreshRepositoryHistory\(\)\)/);
  assert.match(store, /'query_history'/);
  assert.match(store, /'read_log_item'/);
  assert.doesNotMatch(store, /activityObserverLive/);
  assert.doesNotMatch(store, /observeActivity/);
});
