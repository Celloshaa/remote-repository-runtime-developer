import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { modelConnectivityReady, resolveManageSurface } from '../src/app/manageSurface.ts';
import type { ConnectionHealthSnapshot } from '../src/api/connection.ts';

const publicHealth = (): ConnectionHealthSnapshot => ({
  kind: 'connection_health', runner: 'desktop', state: 'online', summary: 'Public MCP verified',
  remote_configured: true,
  layers: Object.fromEntries(['agent', 'host', 'runner', 'edge', 'tunnel', 'auth', 'mcp', 'network', 'runtime']
    .map(key => [key, { state: 'ready', message: `${key} verified` }])) as ConnectionHealthSnapshot['layers'],
  runtime_targets: [], actions: [], evidence: { cloudflare_observability: 'ready' },
});

test('Desktop first run stays in setup when no Runner has been discovered', () => {
  assert.equal(resolveManageSurface({
    desktop: true,
    runnersLoaded: true,
    selectedRunner: null,
    onboarding: null,
    onboardingError: null,
  }), 'setup-recovery');

  assert.equal(resolveManageSurface({
    desktop: true,
    runnersLoaded: false,
    selectedRunner: null,
    onboarding: null,
    onboardingError: null,
  }), 'setup-loading');
});

test('incomplete onboarding owns the Desktop surface after local Runner discovery', () => {
  assert.equal(resolveManageSurface({
    desktop: true,
    runnersLoaded: true,
    selectedRunner: 'desktop',
    onboarding: { completed: false },
    onboardingError: null,
  }), 'setup-wizard');

  assert.equal(resolveManageSurface({
    desktop: true,
    runnersLoaded: true,
    selectedRunner: 'desktop',
    onboarding: null,
    onboardingError: 'Local Agent unavailable',
  }), 'setup-recovery');
});

test('completed onboarding owns normal product navigation independently of later connectivity degradation', () => {
  assert.equal(resolveManageSurface({
    desktop: true,
    runnersLoaded: true,
    selectedRunner: 'desktop',
    onboarding: { completed: true },
    onboardingError: null,
    connectionHealth: publicHealth(),
  }), 'product');
  assert.equal(resolveManageSurface({
    desktop: true,
    runnersLoaded: true,
    selectedRunner: 'desktop',
    onboarding: { completed: true },
    onboardingError: null,
    connectionHealthError: 'HTTP 403 authentication required',
  }), 'product');
});

test('connectivity readiness remains strict without taking the shell away after onboarding completes', () => {
  const input = {
    desktop: true, runnersLoaded: true, selectedRunner: 'desktop',
    onboarding: { completed: true }, onboardingError: null,
  };
  assert.equal(resolveManageSurface(input), 'product');
  const local = { ...publicHealth(), state: 'local_only' as const, remote_configured: false };
  assert.equal(resolveManageSurface({ ...input, connectionHealth: local }), 'product');
  assert.equal(modelConnectivityReady({ ...publicHealth(), runner: 'other' }, 'desktop'), false);
  assert.equal(resolveManageSurface({ ...input, connectionHealth: publicHealth(), connectionHealthError: 'Probe failed' }), 'product');
  for (const key of ['agent', 'edge', 'tunnel', 'auth', 'mcp', 'network'] as const) {
    const health = publicHealth();
    health.layers[key] = { state: 'unknown', message: 'Not verified' };
    assert.equal(modelConnectivityReady(health, 'desktop'), false, key);
  }
  assert.equal(resolveManageSurface({ ...input, onboarding: { completed: false }, connectionHealth: publicHealth() }), 'setup-wizard');
  assert.equal(resolveManageSurface({ ...input, onboarding: null, connectionHealth: publicHealth(), onboardingError: 'Agent unavailable' }), 'setup-recovery');
  assert.equal(resolveManageSurface({ ...input, connectionHealth: publicHealth(), onboardingError: 'Last mutation was rejected' }), 'product');
  assert.equal(resolveManageSurface({ ...input, connectionHealth: publicHealth() }), 'product');
});

test('non-Desktop machine selection retains ordinary no-machine recovery', () => {
  assert.equal(resolveManageSurface({
    desktop: false,
    runnersLoaded: true,
    selectedRunner: null,
    onboarding: null,
    onboardingError: null,
  }), 'runner-unavailable');
});

test('Desktop transport owns one synthetic origin and installs interception before Agent readiness', () => {
  const transport = readFileSync('desktop/Developer.Desktop/LocalOwnerTransport.cs', 'utf8');
  const main = readFileSync('desktop/Developer.Desktop/MainWindow.xaml.cs', 'utf8');
  const program = readFileSync('desktop/Developer.Desktop/Program.cs', 'utf8');

  assert.doesNotMatch(transport, /webView\.SetVirtualHostNameToFolderMapping\(/);
  assert.match(transport, /AddWebResourceRequestedFilter\([\s\S]*\$"\{ShellOrigin\}\/\*"/);
  assert.match(transport, /requested\.AbsolutePath == "\/r\/_runners"/);
  assert.match(transport, /new \{ slug = _configuration\.Slug, origin = ShellOrigin \}/);
  assert.match(transport, /TryStaticResponseAsync/);

  const configure = main.indexOf('_transport.Configure(webView)');
  const readiness = main.indexOf('EnsureReadyAsync()');
  const navigation = main.indexOf('OwnerWebView.Source');
  assert.ok(configure >= 0, 'Desktop transport must be configured');
  assert.ok(readiness > configure, 'transport must be installed before Agent readiness');
  assert.ok(navigation > readiness, 'navigation must occur after readiness attempt/recovery');
  assert.match(main, /agent-readiness-deferred/);

  assert.match(program, /AgentProcessHost\.EnsureStarted/);
  assert.match(program, /DesktopDiagnostics\.Recoverable\("agent-process-start"/);
});

test('Desktop Activity stream bypasses buffered WebResourceRequested and uses the trusted bridge', () => {
  const transport = readFileSync('desktop/Developer.Desktop/LocalOwnerTransport.cs', 'utf8');
  const activity = readFileSync('desktop/Developer.Desktop/ActivityStreamBridge.cs', 'utf8');
  const bridge = readFileSync('desktop/Developer.Desktop/DesktopBridge.cs', 'utf8');

  const guard = transport.indexOf('Activity SSE is owned by the trusted Desktop bridge');
  const forwarded = transport.indexOf('HttpCompletionOption.ResponseHeadersRead');
  assert.ok(guard >= 0 && forwarded > guard, 'Activity SSE must be rejected before the generic owner forwarding path');
  assert.match(transport, /HttpStatusCode\.NoContent/);
  assert.match(transport, /Desktop live streams must use the trusted streaming bridge/);
  assert.doesNotMatch(transport, /HttpCompletionOption\.ResponseContentRead/);

  assert.match(activity, /HttpCompletionOption\.ResponseHeadersRead/);
  assert.match(activity, /Last-Event-ID/);
  assert.match(activity, /text\/event-stream/);
  assert.match(activity, /state = "snapshot"/);
  assert.doesNotMatch(activity, /PeriodicTimer|setInterval|activity[-_ ]snapshot[-_ ]store/i);

  assert.match(bridge, /case "activity\.subscribe"/);
  assert.match(bridge, /case "activity\.unsubscribe"/);
  assert.match(bridge, /developer\.desktop\.event/);
  assert.match(bridge, /DispatcherQueue\.TryEnqueue/);
});

test('ConnectionProfile OAuth secrets remain native and refresh is profile-scoped', () => {
  const bridge = readFileSync('desktop/Developer.Desktop/DesktopBridge.cs', 'utf8');
  const store = readFileSync('desktop/Developer.Desktop/ConnectionProfileStore.cs', 'utf8');
  const authorizer = readFileSync('desktop/Developer.Desktop/ConnectionProfileAuthorizer.cs', 'utf8');
  const desktopUi = readFileSync('ui/src/app/desktop.ts', 'utf8');
  const access = readFileSync('setup/src/access.rs', 'utf8');

  assert.match(bridge, /case "connectionProfiles\.list"/);
  assert.match(bridge, /case "connectionProfiles\.authorize"/);
  assert.doesNotMatch(bridge, /connectionProfiles\.(?:token|secret|credentials|save)/);
  assert.match(store, /CryptProtectData/);
  assert.match(store, /CryptUnprotectData/);
  assert.match(store, /ConcurrentDictionary<string, SemaphoreSlim>/);
  assert.match(store, /ConnectionProfileState\.ReauthenticationRequired/);
  assert.match(authorizer, /code_challenge_method.*S256/s);
  assert.match(authorizer, /\.well-known\/oauth-protected-resource/);
  assert.match(authorizer, /\.well-known\/oauth-authorization-server/);
  assert.match(authorizer, /registration_endpoint/);
  assert.match(authorizer, /existingProfile\.ClientId/);
  assert.doesNotMatch(desktopUi, /access[_A-Z]?token|refresh[_A-Z]?token|client[_A-Z]?secret/i);
  assert.match(access, /OAUTH_ACCESS_TOKEN_LIFETIME: &str = "2160h"/);
  assert.match(access, /OAUTH_GRANT_SESSION_DURATION: &str = "8760h"/);
});
