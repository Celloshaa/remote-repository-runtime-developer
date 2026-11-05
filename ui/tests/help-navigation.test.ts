import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

const store = readFileSync('ui/src/app/store.ts', 'utf8');
const start = store.indexOf('  function navigate(');
const end = store.indexOf('  function restoreNavigation(', start);
assert.ok(start >= 0 && end > start, 'navigation implementation is present');
const navigation = stripTypeScriptTypes(store.slice(start, end));

function visit(view: string, desktop: boolean, options: {
  currentView?: string;
  repository?: string | null;
  destinationRepository?: string | null;
  scrollTo?: (x: number, y: number) => void;
} = {}): { logs: number; health: number; view: string } {
  const observed = { logs: 0, health: 0, view: 'repositories' };
  const state = { view: options.currentView ?? observed.view, workspacePath: options.repository ?? null, selectedRunner: 'fixture' };
  // Execute the actual navigation implementation; isolate unrelated network and observer effects.
  runInNewContext(`${navigation}\nnavigate(destination, repository, false);`, {
    destination: view, repository: options.destinationRepository ?? null, state,
    ...(options.scrollTo ? { window: { scrollTo: options.scrollTo } } : {}),
    desktopAvailable: () => desktop,
    setState: (patch: object) => { Object.assign(state, patch); observed.view = state.view; },
    stopActivityObservation: () => {},
    stopPlanObservation: () => {},
    clearRepositoryViews: () => {},
    loadConnectionHealth: () => { observed.health += 1; },
    getLogs: () => { observed.logs += 1; },
  });
  return observed;
}

test('Desktop Help and diagnostics preserve local health without requesting Edge-owned logs', () => {
  for (const view of ['help', 'deployment']) {
    assert.deepEqual(visit(view, true), { logs: 0, health: 1, view });
  }
});

test('Online Help and diagnostics retain Edge-owned log observations', () => {
  for (const view of ['help', 'deployment']) {
    assert.deepEqual(visit(view, false), { logs: 1, health: 1, view });
  }
});

test('changing destination resets document scroll while refreshing the same destination preserves it', () => {
  const scrolls: number[][] = [];
  const scrollTo = (x: number, y: number): void => { scrolls.push([x, y]); };
  visit('help', true, { scrollTo });
  assert.deepEqual(scrolls, [[0, 0]], 'a different page starts at its heading');
  visit('help', true, { currentView: 'help', scrollTo });
  assert.deepEqual(scrolls, [[0, 0]], 'refreshing the same page preserves its position');
  visit('help', true, { currentView: 'help', repository: '/old', destinationRepository: '/new', scrollTo });
  assert.deepEqual(scrolls, [[0, 0], [0, 0]], 'a different repository starts at its heading');
});
