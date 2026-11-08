import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
const planCss = readFileSync('ui/src/features/plan/plan.css', 'utf8');
const commercialCss = readFileSync('ui/src/design/commercial.css', 'utf8');
const operationalStatus = readFileSync('ui/src/components/OperationalStatus.tsx', 'utf8');
const setupWizard = readFileSync('ui/src/features/onboarding/SetupWizard.tsx', 'utf8');
const store = readFileSync('ui/src/app/store.ts', 'utf8');
const networkProxy = readFileSync('ui/src/features/machine/NetworkProxyPanel.tsx', 'utf8');
const agentLifecycle = readFileSync('runner/src/agent_lifecycle.rs', 'utf8');
const runnerPanel = readFileSync('ui/src/features/machine/RunnerPanel.tsx', 'utf8');
const desktopBridgeApi = readFileSync('ui/src/app/desktop.ts', 'utf8');
const localOwnerTransport = readFileSync('desktop/Developer.Desktop/LocalOwnerTransport.cs', 'utf8');
const activityStreamBridge = readFileSync('desktop/Developer.Desktop/ActivityStreamBridge.cs', 'utf8');
const credentialCenter = readFileSync('ui/src/features/machine/CredentialCenterPanel.tsx', 'utf8');
const cloudflareAccounts = readFileSync('ui/src/features/machine/CloudflareAccountsPanel.tsx', 'utf8');
const workersAi = readFileSync('ui/src/features/machine/WorkersAiPanel.tsx', 'utf8');

test('repository-first shell does not present local-only control as healthy model readiness', () => {
  assert.doesNotMatch(manage, /remote access is optional/i);
  assert.doesNotMatch(manage, /function HomeView/);
  assert.match(manage, /title="Repositories"/);
  assert.match(operationalStatus, /status\(\)\.label/);
});

test('Plan warning surface follows theme tokens instead of a light-only literal', () => {
  assert.match(planCss, /\.plan-alert\{[^}]*background:var\(--rr-warn-soft\)/);
  assert.match(planCss, /\.plan-alert\{[^}]*color:var\(--rr-warn\)/);
  assert.doesNotMatch(planCss, /\.plan-alert\{[^}]*background:#fff5df/);
});

test('workspace navigation has no duplicate Home destination', () => {
  assert.doesNotMatch(manage, /function HomeView/);
  assert.match(manage, /state\.view === 'home'\}><RepositoriesView/);
  assert.match(manage, /title="Repositories"/);
});

test('persistent shell controls keep readable labels and accessible names aligned with visible text', () => {
  assert.match(commercialCss, /\.rr-header__repository-context label \{\s*color: var\(--rr-text-dim\)/);
  assert.doesNotMatch(operationalStatus, /aria-label=\{`Connection:/);
  assert.match(operationalStatus, /<strong aria-live="polite">\{status\(\)\.label\}<\/strong>/);
  assert.match(operationalStatus, /<span>\{status\(\)\.detail\}<\/span><span>View<\/span>/);
});


test('Runner control stays compact inside the fixed top bar', () => {
  assert.match(runnerPanel, /class="rr-machine-context"/);
  assert.match(runnerPanel, /<select/);
  assert.match(runnerPanel, /state\.runners\.length < 2/);
  assert.doesNotMatch(runnerPanel, /<Panel/);
  assert.doesNotMatch(runnerPanel, /rr-item|rr-stack/);
});

test('Connection stays focused while the shared network editor lives in Tokens & proxy', () => {
  const connectionStart = manage.indexOf('function ConnectionView');
  const connectionEnd = manage.indexOf('function EnvironmentView', connectionStart);
  const accessStart = manage.indexOf('function AccessView');
  const accessEnd = manage.indexOf('function PreferencesView', accessStart);
  assert.ok(connectionStart >= 0 && connectionEnd > connectionStart);
  assert.ok(accessStart >= 0 && accessEnd > accessStart);
  const connection = manage.slice(connectionStart, connectionEnd);
  const access = manage.slice(accessStart, accessEnd);
  assert.match(connection, /<ConnectionHealthPanel store={props\.store} detail \/>/);
  assert.match(connection, /<CloudflareOnboardingPanel store={props\.store} \/>/);
  assert.doesNotMatch(connection, /<NetworkProxyPanel/);
  assert.match(access, /<NetworkProxyPanel store={props\.store} \/>/);
});

test('Setup review completes from provisioned prerequisites without live connection verification', () => {
  assert.match(setupWizard, /Review setup/);
  assert.match(setupWizard, /Live public connectivity is monitored after setup in Connection and does not block first-run completion/);
  assert.doesNotMatch(setupWizard, /modelConnectivityReady|Verify public connection|Verify connection|publicReady\(\)/);
  assert.doesNotMatch(setupWizard, /loadConnectionHealth\(true\)/);
  assert.doesNotMatch(store, /Setup cannot finish until Edge\/Worker|modelConnectivityReady\(state\.connectionHealth/);
});

test('Manual proxy save reconnects and retests an already configured remote path', () => {
  assert.match(networkProxy, /await reconnectDesktopTunnel\(\)/);
  assert.match(networkProxy, /await props\.store\.runNetworkTest\(\)/);
  assert.match(networkProxy, /await props\.store\.loadConnectionHealth\(true\)/);
  assert.match(networkProxy, /Network settings saved, but the Cloudflare Tunnel could not reconnect/);
  assert.match(agentLifecycle, /cloudflared_protocol\(&self\.config_dir\)/);
  assert.match(agentLifecycle, /command\.env\("TUNNEL_EDGE_PROXY", proxy\)/);
});


test('Desktop live streams never enter the buffered owner transport', () => {
  assert.match(activityStreamBridge, /HttpCompletionOption\.ResponseHeadersRead/);
  assert.match(localOwnerTransport, /HttpCompletionOption\.ResponseHeadersRead/);
  assert.match(localOwnerTransport, /text\/event-stream/);
  assert.doesNotMatch(localOwnerTransport, /HttpCompletionOption\.ResponseContentRead/);
  assert.match(desktopBridgeApi, /window\.addEventListener\('pagehide'/);
  assert.match(desktopBridgeApi, /action: 'activity\.unsubscribe'/);
  assert.match(desktopBridgeApi, /action: 'owner\.unsubscribe'/);
});

test('Setup and Tokens & proxy reuse one Cloudflare account editor', () => {
  assert.match(setupWizard, /<CloudflareAccountsPanel store={props\.store} setupMode \/>/);
  assert.match(credentialCenter, /<CloudflareAccountsPanel store={props\.store} \/>/);
  assert.match(cloudflareAccounts, /Make primary/);
  assert.match(cloudflareAccounts, /Add Cloudflare account/);
  assert.doesNotMatch(workersAi, /type="password"|API token.*input|Cloudflare Account ID.*input/s);
});
