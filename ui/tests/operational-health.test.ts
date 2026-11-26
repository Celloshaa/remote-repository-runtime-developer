import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { connectionIssueDetail, operationalHealth, type ConnectionHealthSnapshot } from '../src/api/connection.ts';

const health = (): ConnectionHealthSnapshot => ({
  kind:'connection_health',runner:'fixture',state:'online',summary:'Public MCP verified',remote_configured:true,
  layers:Object.fromEntries(['host','agent','runner','edge','tunnel','auth','mcp','network']
    .map(layer=>[layer,{state:'ready',message:`${layer} verified`}])) as ConnectionHealthSnapshot['layers'],
  actions:[],evidence:{cloudflare_observability:'ready'},
});
test('local control and public readiness remain distinct', () => {
  const ready = operationalHealth(health(), null, false, null);
  assert.equal(ready.label, 'Online');
  assert.equal(ready.detail, 'Public MCP verified');
  const local = health();
  local.state = 'local_only';
  local.remote_configured = false;
  assert.equal(operationalHealth(local, null, false, null).label, 'Needs setup/attention');
  assert.equal(operationalHealth(null, 'Connection unavailable', false, null).label, 'Offline');
  const authLike = operationalHealth(null, 'HTTP 401 Unauthorized', false, null);
  assert.equal(authLike.label, 'Needs attention');
  assert.equal(authLike.detail, 'Connection verification failed.');
});

test('connection details surface the actual stage and clear after recovery', () => {
  const value = health();
  value.state = 'degraded';
  value.summary = 'Public connectivity is degraded.';
  value.layers.tunnel = {
    state: 'offline',
    message: 'Direct edge discovery failed: SRV DoH request timed out. Automatic recovery uses bounded backoff.',
  };
  value.layers.mcp = { state: 'offline', message: 'Public MCP verification returned HTTP 502.' };
  assert.equal(operationalHealth(value, null, false, null).label, 'Degraded');
  assert.equal(connectionIssueDetail(value), value.layers.tunnel.message);
  value.summary = value.layers.tunnel.message;
  assert.equal(connectionIssueDetail(value), value.layers.mcp.message);
  assert.equal(connectionIssueDetail(health()), undefined);
});

test('application proxy diagnostics retain their cause', () => {
  const value = health();
  value.state = 'degraded';
  const layer = { state: 'failed' as const, message: 'HTTP proxy rejected authentication' };
  const proxy = operationalHealth(value, null, false, {
    mode: 'manual', application_http: layer, windows_host: layer, wsl: layer, tunnel: layer,
  });
  assert.equal(proxy.label, 'Degraded');
  assert.match(proxy.detail, /manual proxy mode.*proxy rejected/);
});

test('shared owner observer refreshes connection state by domain without polling cadence',()=>{
  const app=readFileSync('ui/src/app/App.tsx','utf8');
  const live=readFileSync('ui/src/api/live.ts','utf8');
  const store=readFileSync('ui/src/app/store.ts','utf8');

  assert.match(app,/observeOwnerState\(runner/);
  assert.match(app,/onChanged: change => store\.refreshLiveState\(change\.domains\)/);
  assert.match(live,/observeDesktopOwner\(runner/);
  assert.match(store,/requested\.has\('connection'\)/);
  assert.match(store,/tasks\.push\(loadConnectionHealth\(true\)\)/);
  assert.doesNotMatch(app+live+store,/setInterval\([^)]*30_000|PeriodicTimer/);
});
