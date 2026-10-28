import assert from 'node:assert/strict';
import test from 'node:test';
import { deriveConnectionHealth } from '../src/connection-health';

function base() {
  return {
    runner: 'runner',
    remoteConfigured: true,
    observabilityReady: true,
    tunnelStatus: 'healthy',
    tunnelConnections: 2,
    tunnelWasActive: true,
    mcpOk: true,
    mcpHttpStatus: 200,
    mcpCause: null,
    executionProjects: [],
  };
}

test('connection health derives online only from healthy end-to-end evidence', () => {
  const health = deriveConnectionHealth(base());
  assert.equal(health.state, 'online');
  assert.equal(health.layers.agent.state, 'ready');
  assert.equal(health.layers.tunnel.state, 'ready');
  assert.equal(health.layers.mcp.state, 'ready');
  assert.equal(health.layers.auth.state, 'ready');
  assert.equal(health.layers.network.state, 'ready');
});

test('connection health distinguishes auth, runtime, degraded, offline and local-only states', () => {
  assert.equal(deriveConnectionHealth({
    ...base(),
    mcpOk: false,
    mcpHttpStatus: 403,
    mcpCause: 'HTTP 403',
  }).state, 'needs_attention');

  const runtimeFailure = deriveConnectionHealth({
    ...base(),
    executionProjects: [{
      project: 'repo',
      effective_target: { kind: 'wsl', distribution: 'Ubuntu' },
      readiness: 'dependency_failure',
      readiness_message: 'Git unavailable',
    }],
  });
  assert.equal(runtimeFailure.state, 'needs_attention');
  assert.equal(runtimeFailure.layers.runtime.state, 'needs_attention');

  assert.equal(deriveConnectionHealth({
    ...base(),
    tunnelStatus: 'degraded',
  }).state, 'degraded');

  assert.equal(deriveConnectionHealth({
    ...base(),
    tunnelStatus: 'down',
    mcpOk: false,
    mcpHttpStatus: null,
    mcpCause: 'fetch failed',
  }).state, 'offline');

  assert.equal(deriveConnectionHealth({
    ...base(),
    remoteConfigured: false,
    localAgentReady: true,
    tunnelStatus: undefined,
    mcpOk: false,
    mcpHttpStatus: null,
    mcpCause: null,
  }).state, 'needs_attention');

  assert.equal(deriveConnectionHealth({
    ...base(),
    remoteConfigured: false,
    localAgentReady: false,
    tunnelStatus: undefined,
    mcpOk: false,
    mcpHttpStatus: null,
    mcpCause: null,
  }).state, 'not_configured');
});

test('successful end-to-end evidence survives provider observability loss and surfaces conflicts', () => {
  const observabilityUnavailable = deriveConnectionHealth({
    ...base(),
    observabilityReady: false,
    tunnelStatus: undefined,
    tunnelConnections: undefined,
  });
  assert.equal(observabilityUnavailable.state, 'online');
  assert.equal(observabilityUnavailable.layers.tunnel.state, 'ready');
  assert.equal(observabilityUnavailable.evidence.cloudflare_observability, 'unavailable');

  const staleProvider = deriveConnectionHealth({
    ...base(),
    tunnelStatus: 'down',
  });
  assert.equal(staleProvider.state, 'degraded');
  assert.equal(staleProvider.layers.tunnel.state, 'degraded');
});

test('connection health exposes connecting and reconnecting without a retry scheduler', () => {
  assert.equal(deriveConnectionHealth({
    ...base(),
    tunnelStatus: 'inactive',
    mcpOk: false,
    mcpHttpStatus: null,
    mcpCause: null,
  }).state, 'connecting');

  const reconnecting = deriveConnectionHealth({
    ...base(),
    tunnelStatus: 'down',
    localTunnelRunning: true,
    canReconnectTunnel: true,
    tunnelWasActive: true,
    mcpOk: false,
    mcpHttpStatus: null,
    mcpCause: 'unreachable',
  });
  assert.equal(reconnecting.state, 'reconnecting');
  assert.match(reconnecting.summary, /provider-native retry/);
  assert.ok(reconnecting.actions.includes('reconnect_tunnel'));
});
