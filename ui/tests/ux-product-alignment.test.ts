import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
const planCss = readFileSync('ui/src/features/plan/plan.css', 'utf8');
const commercialCss = readFileSync('ui/src/design/commercial.css', 'utf8');
const operationalStatus = readFileSync('ui/src/components/OperationalStatus.tsx', 'utf8');

test('Home never presents local-only control as healthy model readiness', () => {
  assert.doesNotMatch(manage, /remote access is optional/i);
  assert.match(manage, /Local controls are available for setup and recovery, but public model connectivity is not ready\./);
  assert.match(manage, /local_only: 'Local controls only'/);
  assert.match(manage, /if \(state === 'local_only'\) return 'warn'/);
  assert.doesNotMatch(manage, /aria-label="Optional remote access setup"/);
});

test('Plan warning surface follows theme tokens instead of a light-only literal', () => {
  assert.match(planCss, /\.plan-alert\{[^}]*background:var\(--rr-warn-soft\)/);
  assert.match(planCss, /\.plan-alert\{[^}]*color:var\(--rr-warn\)/);
  assert.doesNotMatch(planCss, /\.plan-alert\{[^}]*background:#fff5df/);
});

test('Home hierarchy uses the section heading directly without a redundant CURRENT WORK eyebrow', () => {
  const start = manage.indexOf('function HomeView');
  const end = manage.indexOf('function RepositoriesView', start);
  assert.ok(start >= 0 && end > start);
  const home = manage.slice(start, end);
  assert.doesNotMatch(home, />CURRENT WORK</);
  assert.match(home, /<h2 id="active-work-title">Active work<\/h2>/);
});

test('persistent shell controls keep readable labels and accessible names aligned with visible text', () => {
  assert.match(commercialCss, /\.rr-header__repository-context label \{\s*color: var\(--rr-text-dim\)/);
  assert.doesNotMatch(operationalStatus, /aria-label=\{`Connection:/);
  assert.match(operationalStatus, /<strong aria-live="polite">\{status\(\)\.label\}<\/strong>/);
  assert.match(operationalStatus, /<span>\{status\(\)\.detail\}<\/span><span>Details<\/span>/);
});
