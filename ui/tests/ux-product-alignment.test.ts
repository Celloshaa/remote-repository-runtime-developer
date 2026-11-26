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
const cloudflareOnboarding = readFileSync('ui/src/features/machine/CloudflareOnboardingPanel.tsx', 'utf8');
const githubTokenPanel = readFileSync('ui/src/features/machine/GitHubTokenPanel.tsx', 'utf8');
const workersAi = readFileSync('ui/src/features/machine/WorkersAiPanel.tsx', 'utf8');
const connectionHealth = readFileSync('ui/src/features/machine/ConnectionHealthPanel.tsx', 'utf8');
const uiContract = readFileSync('docs/ui-contract-8.0.4.html', 'utf8');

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

test('Connection is status and recovery only while Tokens & proxy owns Cloudflare configuration', () => {
  const connectionStart = manage.indexOf('function ConnectionView');
  const connectionEnd = manage.indexOf('function EnvironmentView', connectionStart);
  const accessStart = manage.indexOf('function AccessView');
  const accessEnd = manage.indexOf('function PreferencesView', accessStart);
  assert.ok(connectionStart >= 0 && connectionEnd > connectionStart);
  assert.ok(accessStart >= 0 && accessEnd > accessStart);
  const connection = manage.slice(connectionStart, connectionEnd);
  const access = manage.slice(accessStart, accessEnd);
  assert.match(connection, /<ConnectionHealthPanel store={props\.store} detail \/>/);
  assert.doesNotMatch(connection, /CloudflareOnboardingPanel|CloudflareAccountsPanel|API token|Profile name|Saved Cloudflare profiles/);
  assert.doesNotMatch(connection, /<NetworkProxyPanel/);
  assert.match(access, /<CredentialCenterPanel store={props\.store} \/>/);
  assert.match(access, /<NetworkProxyPanel store={props\.store} \/>/);
  assert.match(connectionHealth, /reconcileDesktopRemoteRelease\(\)/);
  assert.match(connectionHealth, /Repair \/ reconcile/);
});

test('Setup review completes from provisioned prerequisites without live connection verification', () => {
  assert.match(setupWizard, /Review setup/);
  assert.match(setupWizard, /Live public connectivity is monitored after setup in Connection and does not block first-run completion/);
  assert.doesNotMatch(setupWizard, /modelConnectivityReady|Verify public connection|Verify connection|publicReady\(\)/);
  assert.doesNotMatch(setupWizard, /loadConnectionHealth\(true\)/);
  assert.doesNotMatch(store, /Setup cannot finish until Edge\/Worker|modelConnectivityReady\(state\.connectionHealth/);
});

test('Manual proxy is direct, prefilled and has no profile replacement ceremony', () => {
  assert.match(networkProxy, /setHost\(current\.manual\?\.host/);
  assert.match(networkProxy, /setPort\(String\(current\.manual\?\.port/);
  assert.match(networkProxy, /setUsername\(current\.manual\?\.username/);
  assert.match(networkProxy, /setBypass\(current\.manual\?\.bypass\.join/);
  assert.match(networkProxy, /<Show when={mode\(\) === 'manual'}>/);
  assert.doesNotMatch(networkProxy, /Replace profile|Use the saved manual proxy|Where changes are made|Connection scope/);
  assert.match(networkProxy, /Saved — leave blank to keep/);
  assert.match(networkProxy, /await props\.store\.runNetworkTest\(\)/);
  assert.match(networkProxy, /await props\.store\.loadConnectionHealth\(true\)/);
  assert.match(agentLifecycle, /cloudflared_protocol\(&self\.config_dir\)/);
  assert.match(agentLifecycle, /command\.env\("TUNNEL_EDGE_PROXY", proxy\)/);
});


test('Connection and network save surface the safe Agent diagnosis', () => {
  const connectionPanel = readFileSync(
    new URL('../src/features/machine/ConnectionHealthPanel.tsx', import.meta.url), 'utf8',
  );
  assert.match(connectionPanel, /<strong>\{current\(\)\.summary\}<\/strong>[\s\S]*?<Show when=\{connectionIssueDetail\(current\(\)\)\}>[\s\S]*?\{detail\(\)\}/);
  assert.match(networkProxy, /await applyDesktopNetworkSettings\(mutation\)/);
  assert.doesNotMatch(networkProxy, /reconnectDesktopTunnel/);
  assert.match(networkProxy, /setSaveError\(cause instanceof Error \? cause\.message/);
  assert.match(networkProxy, /<Show when=\{saveError\(\)\}>[\s\S]*?role="alert">\{error\(\)\}/);
  assert.match(networkProxy, /setSaveError\(cause[\s\S]*?props\.store\.loadNetworkSettings\(\)/);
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

test('Tokens & proxy owns ongoing credentials while Setup captures first-run credentials directly', () => {
  assert.match(credentialCenter, /<CloudflareAccountsPanel store={props\.store} \/>/);
  assert.match(credentialCenter, /type="text"/);
  assert.doesNotMatch(credentialCenter, /Reveal|Hide|type=\{.*password/);
  assert.match(cloudflareAccounts, /Make primary/);
  assert.match(cloudflareAccounts, /Add Cloudflare account/);
  assert.doesNotMatch(cloudflareAccounts, /Reveal|Hide|type=\{.*password/);
  assert.match(cloudflareAccounts, /Workers AI · Primary/);
  assert.match(cloudflareAccounts, /Remote access ·/);

  assert.doesNotMatch(setupWizard, /CloudflareAccountsPanel/);
  assert.match(setupWizard, /CloudflareOnboardingPanel store=\{props\.store\} editableCredentials/);
  assert.match(setupWizard, /GitHubTokenPanel store=\{props\.store\}/);
  assert.match(cloudflareOnboarding, /Cloudflare Account ID/);
  assert.match(cloudflareOnboarding, /API token/);
  assert.match(cloudflareOnboarding, /type="text"/);
  assert.match(githubTokenPanel, /GitHub token/);
  assert.match(githubTokenPanel, /Validate & save/);

  assert.doesNotMatch(manage, /<WorkersAiPanel/);
  assert.doesNotMatch(workersAi, /type="password"|API token.*input|Cloudflare Account ID.*input/s);
});

test('the approved 8.0.4 HTML contract remains preserved while 8.0.5 carries the explicit first-run credential override', () => {
  assert.match(uiContract, /Developer 8\.0\.4/);
  assert.match(uiContract, /SOLE CREDENTIAL OWNER/);
  assert.match(uiContract, /Exactly one credential editor/);
  assert.match(uiContract, /Connection is status\/recovery only/);
  assert.match(uiContract, /Knowledge contains knowledge/);
  assert.match(uiContract, /Setup never duplicates credential UI/);
  assert.match(uiContract, /Desktop and Online share the same UI/);
  assert.match(uiContract, /Unrelated product capabilities stay intact/);

  // Historical 8.0.4 contract stays immutable; the owner-approved 8.0.5 exception is
  // direct first-run capture only. Ongoing credential editing remains in Tokens & proxy.
  assert.match(setupWizard, /CloudflareOnboardingPanel store=\{props\.store\} editableCredentials/);
  assert.match(setupWizard, /GitHubTokenPanel store=\{props\.store\}/);
  assert.match(manage, /title="Tokens & proxy"/);
});

test('contract refactor preserves unrelated primary product capabilities', () => {
  assert.match(manage, /\{ id: 'plan', label: 'Plan' \}/);
  assert.match(manage, /\{ id: 'console', label: 'Console' \}/);
  assert.match(manage, /\{ id: 'handoff', label: 'Handoff' \}/);
  assert.doesNotMatch(manage, /\{ id: 'reports', label: 'Reports' \}/);
  assert.match(manage, /\{ id: 'executions', label: 'Runs' \}/);
  assert.match(manage, /<PlanPanel store={props\.store} \/>/);
  assert.match(manage, /<ConsolePanel store={props\.store} \/>/);
  assert.match(manage, /<HandoffPanel store={props\.store} \/>/);
  assert.doesNotMatch(manage, /<ReportsPanel store={props\.store} \/>/);
  assert.match(manage, /<ExecutionsPanel store={props\.store} \/>/);
  assert.match(manage, /title="Tools"/);
  assert.match(manage, /<CapabilitiesPanel store={props\.store} \/>/);
  assert.match(manage, /<RepositoriesView store={props\.store} \/>/);
  assert.match(setupWizard, /<ComponentsPanel store={props\.store} \/>/);
});
