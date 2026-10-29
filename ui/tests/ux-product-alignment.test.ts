import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
const planCss = readFileSync('ui/src/features/plan/plan.css', 'utf8');
const commercialCss = readFileSync('ui/src/design/commercial.css', 'utf8');
const operationalStatus = readFileSync('ui/src/components/OperationalStatus.tsx', 'utf8');
const setupWizard = readFileSync('ui/src/features/onboarding/SetupWizard.tsx', 'utf8');
const networkProxy = readFileSync('ui/src/features/machine/NetworkProxyPanel.tsx', 'utf8');
const agentLifecycle = readFileSync('runner/src/agent_lifecycle.rs', 'utf8');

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

test('Connection recovery exposes network and proxy before health verification', () => {
  const start = manage.indexOf('function ConnectionView');
  const end = manage.indexOf('function SettingsView', start);
  assert.ok(start >= 0 && end > start);
  const connection = manage.slice(start, end);
  assert.ok(connection.indexOf('<NetworkProxyPanel store={props.store} />') < connection.indexOf('<ConnectionHealthPanel store={props.store} detail />'));
  assert.doesNotMatch(connection, /proxy settings live in Settings/i);
  assert.match(connection, /Choose the outbound network path first, then verify Cloudflare and public MCP reachability/);
});

test('Verify-stage network failure keeps proxy recovery inline instead of dead-ending', () => {
  assert.match(setupWizard, /Fix the network path before verifying again/);
  assert.match(setupWizard, /!errorLooksLikeAuthentication\(state\.connectionHealthError\).*desktopAvailable\(\)/s);
  assert.match(setupWizard, /Saving a Manual proxy reconnects the configured Cloudflare Tunnel before the next public verification/);
});

test('Manual proxy save reconnects and retests an already configured remote path', () => {
  assert.match(networkProxy, /await reconnectDesktopTunnel\(\)/);
  assert.match(networkProxy, /await props\.store\.runNetworkTest\(\)/);
  assert.match(networkProxy, /await props\.store\.loadConnectionHealth\(true\)/);
  assert.match(networkProxy, /Network settings saved, but the Cloudflare Tunnel could not reconnect/);
  assert.match(agentLifecycle, /command\.args\(\["--protocol", "http2"\]\)/);
  assert.match(agentLifecycle, /command\.env\("TUNNEL_EDGE_PROXY", proxy\)/);
});
