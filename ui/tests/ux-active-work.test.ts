import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
const header = readFileSync('ui/src/components/Header.tsx', 'utf8');
const navigation = readFileSync('ui/src/components/Navigation.tsx', 'utf8');
const store = readFileSync('ui/src/app/store.ts', 'utf8');
const css = readFileSync('ui/src/design/commercial.css', 'utf8');
const server = readFileSync('runner/src/server.rs', 'utf8');

function section(source: string, start: string, end: string): string {
  const from = source.indexOf(start);
  const to = source.indexOf(end, from + start.length);
  assert.ok(from >= 0, 'missing section start: ' + start);
  assert.ok(to > from, 'missing section end: ' + end);
  return source.slice(from, to);
}

test('Repositories keeps Active work first-class and links directly to Console history', () => {
  const repositories = section(manage, 'function RepositoriesView', 'function ConnectionView');
  for (const token of [
    'state.activeSessions',
    'turn.title',
    'turn.branch',
    'turn.state',
    'session.project',
    'session.execution_label',
    'turn.turn_id',
    'turn.session_id',
  ]) assert.ok(repositories.includes(token), 'missing Active work field: ' + token);
  assert.match(repositories, /Open console/);
  assert.match(repositories, /Open Turn/);
  assert.match(repositories, /conversation: turn.session_id, turn: turn.turn_id/);
  assert.match(repositories, /Idle · Turn open/);
  assert.doesNotMatch(repositories, /join\(" \/ "\)/);
  assert.doesNotMatch(navigation, /label: 'Home'/);
});

test('repository selection is persistent UI context and never starts a work session', () => {
  assert.match(header, /aria-label="Current repository"/);
  assert.match(header, /props\.store\.navigate\('overview', repository\)/);
  assert.doesNotMatch(header, /openRepository|start_session/);
  assert.match(navigation, /props\.store\.navigate\(view\);/);
  assert.match(store, /const path = repository;/);
  assert.doesNotMatch(store, /const path = scoped \? repository : null/);

  const repositories = section(manage, 'function RepositoriesView', 'function ConnectionView');
  assert.match(repositories, />\s*Open repository\s*</);
  assert.match(repositories, /navigate\('overview', path\)/);
  assert.doesNotMatch(repositories, /openRepository|start_session/);
});

test('repository header selection re-applies after async project options load', () => {
  assert.match(header, /const repositoryValue = \(\) =>/);
  assert.match(header, /repositories\(\)\.some\(item => item\.repository === path\)/);
  assert.match(header, /value=\{repositoryValue\(\)\}/);
});

test('web connection health route reuses the Runner health authority', () => {
  assert.match(server, /path == format!\("\{mcp_path\}\/connection"\)/);
  assert.match(server, /owner_connection_route\(&runner\)\.await/);
  assert.match(server, /owner_connection_health\(&runner\.config_dir, &runner\.slug\)\.await/);
});

test('privacy and destructive repository commands live behind a secondary menu', () => {
  const repositories = section(manage, 'function RepositoriesView', 'function ConnectionView');
  const primary = repositories.indexOf('Open repository');
  const menu = repositories.indexOf('class="rr-row-menu"');
  const visibility = repositories.indexOf('Hide from model');
  const remove = repositories.indexOf('Remove registration');
  assert.ok(primary >= 0 && menu > primary, 'secondary menu must follow the primary Open repository action');
  assert.ok(visibility > menu, 'Hide from model must be inside the secondary menu');
  assert.ok(remove > menu, 'Remove registration must be inside the secondary menu');
  assert.match(repositories, /Copy path/);
});

test('inspection pages remain available without runtime-open ceremony', () => {
  const repositoryWorkspace = section(manage, 'function RepositoryView', 'export function ManagePage');
  assert.match(repositoryWorkspace, /Overview/);
  assert.match(repositoryWorkspace, /ConsolePanel/);
  assert.match(repositoryWorkspace, /HandoffPanel/);
  assert.doesNotMatch(repositoryWorkspace, /ReportsPanel/);
  assert.match(repositoryWorkspace, /PlanPanel/);
  assert.match(repositoryWorkspace, /Runs/);
  assert.match(repositoryWorkspace, /Environment/);
  assert.match(repositoryWorkspace, /Inspection only · no session started/);
  assert.match(repositoryWorkspace, /Overview, Console, Handoff, Plan, Runs, and Environment remain available without starting execution/);
  assert.doesNotMatch(repositoryWorkspace, />Open runtime|>Start work session/);
});

test('shared responsive CSS preserves the good v7 repository shell and Active work layouts', () => {
  assert.match(css, /\.rr-header__repository-context/);
  assert.match(css, /\.rr-return-work/);
  assert.match(css, /\.rr-work-row/);
  assert.match(css, /\.rr-row-menu__items/);
  assert.match(css, /@media \(max-width: 650px\)/);
  assert.match(css, /@media \(max-width: 460px\)/);
});
