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

test('8.5 Console preserves Oracle behavior without visible prose and adds live-first UX', () => {
  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.doesNotMatch(consoleSource, /CONSOLE VISUAL ORACLE v4 · STRICT REPOSITORY SCOPE/);
  assert.match(consoleSource, /aria-label="Repository Conversation turns"/);
  assert.match(consoleSource, /User prompt/);
  assert.match(consoleSource, /Execution log/);
  assert.match(consoleSource, /View in Preview/);
  assert.match(consoleSource, /repository Turn history · newest first · details load on demand/);
  assert.match(consoleSource, /Load 20 older · lazy/);
  assert.match(consoleSource, /loadRepositoryLogItem/);
  assert.match(consoleSource, /Show more/);
  assert.match(consoleSource, /loadOlderRepositoryHistory/);
  assert.match(consoleSource, /bottomOffset/);
  assert.match(consoleSource, /Prompt → Log → Metadata \(collapsed\) → Artifacts/);
  assert.match(readFileSync('ui/src/features/activity/RepositoryObservation.tsx', 'utf8'), /observeRepositoryTurn/);
  assert.match(consoleSource, /elapsedLabel/);
  assert.match(consoleSource, /latest-live/);
  assert.match(consoleSource, /Show latest/);
  assert.match(consoleSource, /newActivity/);
  assert.match(consoleSource, /Clear turns/);
  assert.match(consoleSource, /Close turn/);
  assert.match(consoleSource, /Delete turn/);
  assert.match(consoleSource, /event\.stopPropagation\(\)/);
  assert.doesNotMatch(consoleSource, /HistoryDiagnosticsPanel/);
});

test('R7C Handoff is one current structured document with no feed', () => {
  const handoff = readFileSync('ui/src/features/activity/HandoffPanel.tsx', 'utf8');
  assert.match(handoff, /Current repository state/);
  assert.match(handoff, /One continuously updated structured document/);
  assert.match(handoff, /Next actions/);
  assert.match(handoff, /Completed/);
  assert.match(handoff, /Verification/);
  assert.match(handoff, /Blockers/);
  assert.match(handoff, /Changed areas/);
  assert.match(handoff, /Relevant artifacts/);
  assert.match(handoff, /Reset Handoff/);
  assert.match(handoff, /resetRepositoryHistoryHandoff/);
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
  assert.match(css, /\.console-oracle \.turn/);
  assert.match(css, /\.console-oracle \.entry/);
  assert.match(css, /\.handoff-summary--current/);
  assert.match(css, /\.handoff-summary__hero/);
});

test('8.5 live Turn history refreshes repository headers without collapsing Turn-local state', () => {
  const store = readFileSync('ui/src/app/store.ts', 'utf8');
  const historyApi = readFileSync('ui/src/api/history.ts', 'utf8');
  const consoleSource = readFileSync('ui/src/features/activity/ConsolePanel.tsx', 'utf8');
  assert.match(store, /state\.view === 'console'.*refreshRepositoryHistory\(\)/s);
  assert.match(store, /scope: repositoryScope \? 'repository' : 'conversation'/);
  assert.match(historyApi, /scope\?: 'conversation' \| 'repository'/);
  assert.match(historyApi, /\['scope', options\.scope\]/);
  assert.match(consoleSource, /repositoryIdentity/);
  assert.doesNotMatch(consoleSource, /conversationIdentity/);
  assert.match(consoleSource, /currentTurn\?\.conversation_id/);
  assert.match(readFileSync('ui/src/features/activity/RepositoryObservation.tsx', 'utf8'), /observeRepositoryTurn/);
  assert.match(consoleSource, /if \(!turn\.hydrated\) await loadTurn\(turnId\)/);
  assert.match(consoleSource, /Loading from Runner/);
  assert.match(consoleSource, /\+ Show more/);
  assert.match(consoleSource, /Load 20 older · lazy/);
  assert.match(consoleSource, /loadOlderRepositoryTurnArtifacts\(turn\.turn_id\)/);
  assert.match(store, /readRepositoryHistory\(/);
  assert.match(store, /readRepositoryLogItem\(/);
  assert.match(store, /hydrated:\s*currentTurn\.hydrated/);
  assert.doesNotMatch(store, /'query_history'/);
  assert.doesNotMatch(store, /'read_log_item'/);
});
