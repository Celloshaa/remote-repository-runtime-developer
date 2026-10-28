import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
const header = readFileSync('ui/src/components/Header.tsx', 'utf8');
const navigation = readFileSync('ui/src/components/Navigation.tsx', 'utf8');
const store = readFileSync('ui/src/app/store.ts', 'utf8');
const css = readFileSync('ui/src/design/commercial.css', 'utf8');

function section(source: string, start: string, end: string): string {
  const from = source.indexOf(start);
  const to = source.indexOf(end, from + start.length);
  assert.ok(from >= 0, 'missing section start: ' + start);
  assert.ok(to > from, 'missing section end: ' + end);
  return source.slice(from, to);
}

test('Home makes Active work first-class and renders owner-facing semantic session context', () => {
  const home = section(manage, 'function HomeView', 'function RepositoriesView');
  const active = home.indexOf('class="rr-active-work"');
  const machineStatus = home.indexOf('class="rr-home-flow"');
  assert.ok(active >= 0 && active < machineStatus, 'Active work must precede machine status');
  for (const token of [
    'state.activeSessions',
    'session.title',
    'session.project',
    'session.execution_label',
    'activeClientLabel(session)',
    'activeTaskLabel(session)',
    'session.next_action',
    'session.last_activity',
    'activeStateLabel(session)',
  ]) assert.ok(home.includes(token), 'missing Active work field: ' + token);
  assert.doesNotMatch(home, /session_ref/);
});

test('repository selection is persistent UI context and never starts a work session', () => {
  assert.match(header, /aria-label="Current repository"/);
  assert.match(header, /props\.store\.navigate\('overview', repository\)/);
  assert.doesNotMatch(header, /openRepository|start_session/);
  assert.match(navigation, /props\.store\.navigate\(view\);/);
  assert.match(store, /const path = repository;/);
  assert.doesNotMatch(store, /const path = scoped \? repository : null/);

  const repositories = section(manage, 'function RepositoriesView', 'function ConnectionView');
  assert.match(repositories, />\s*Select\s*</);
  assert.match(repositories, /navigate\('overview', path\)/);
  assert.doesNotMatch(repositories, /openRepository|start_session/);
});

test('privacy and destructive repository commands live behind a secondary menu', () => {
  const repositories = section(manage, 'function RepositoriesView', 'function ConnectionView');
  const primary = repositories.indexOf('Select');
  const menu = repositories.indexOf('class="rr-row-menu"');
  const visibility = repositories.indexOf('Hide from model');
  const remove = repositories.indexOf('Remove registration');
  assert.ok(primary >= 0 && menu > primary, 'secondary menu must follow the primary Select action');
  assert.ok(visibility > menu, 'Hide from model must be inside the secondary menu');
  assert.ok(remove > menu, 'Remove registration must be inside the secondary menu');
  assert.match(repositories, /Copy path/);
});

test('inspection pages remain available without runtime-open ceremony', () => {
  const repositoryWorkspace = section(manage, 'function RepositoryView', 'export function ManagePage');
  assert.match(repositoryWorkspace, /Overview/);
  assert.match(repositoryWorkspace, /ActivityPanel/);
  assert.match(repositoryWorkspace, /PlanPanel/);
  assert.match(repositoryWorkspace, /Runs/);
  assert.match(repositoryWorkspace, /Repository settings/);
  assert.doesNotMatch(repositoryWorkspace, />Open runtime</);
  assert.match(repositoryWorkspace, />Start work session</);
  assert.match(repositoryWorkspace, /Opening Runs did not start execution/);
});

test('shared responsive CSS keeps one selector and Active work usable at narrow widths', () => {
  assert.match(css, /\.rr-header__repository-context/);
  assert.match(css, /\.rr-active-work__list/);
  assert.match(css, /\.rr-row-menu__items/);
  assert.match(css, /@media \(max-width: 650px\)/);
  assert.match(css, /@media \(max-width: 460px\)/);
  assert.match(css, /\.rr-active-work__list\s*\{\s*grid-template-columns:\s*1fr/);
});
