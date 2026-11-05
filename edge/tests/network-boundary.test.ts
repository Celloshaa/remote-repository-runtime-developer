import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerNetwork } from '../src/routing';
import type { Environment } from '../src/worker';

const env = {
  PUBLIC_ORIGIN: 'https://example.test',
  RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'fixture-user', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
} as Environment;

test('owner network snapshot forwards only service authentication and stays no-store', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner/network');
    assert.equal(options?.method, 'GET');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    return Response.json({
      mode: 'manual',
      manual: {
        scheme: 'http',
        host: 'proxy.example',
        port: 8080,
        bypass: ['internal.example'],
        authentication_configured: true,
      },
      mutation_scope: 'local_agent_only',
      application_http: 'developer_http_control_plane_and_remote_mcp',
      tunnel_transport: 'separate_provider_owned_transport',
      wsl_networking: 'separate_distribution_owned_network',
      test_available: true,
    });
  };
  try {
    const response = await routeOwnerNetwork(
      new Request('https://example.test/r/runner/network'),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('Cache-Control'), 'no-store');
    const body = await response.json() as Record<string, unknown>;
    const encoded = JSON.stringify(body);
    assert.equal(body['mode'], 'manual');
    assert.equal(encoded.includes('service-secret'), false);
    assert.equal(encoded.includes('password'), false);
  } finally {
    globalThis.fetch = original;
  }
});

test('owner network test is read-only POST and preserves separate layers', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner/network/test');
    assert.equal(options?.method, 'POST');
    return Response.json({
      mode: 'system',
      application_http: { state: 'ready', message: 'Application HTTP reached remote origin.' },
      windows_host: { state: 'ready', message: 'Windows host application HTTP is ready.' },
      wsl: { state: 'failed', message: 'WSL DNS failed independently.' },
      tunnel: { state: 'not_applicable', message: 'Tunnel is separate.' },
    });
  };
  try {
    const response = await routeOwnerNetwork(
      new Request('https://example.test/r/runner/network/test', { method: 'POST' }),
      env,
      'runner',
      true,
    );
    assert.equal(response.status, 200);
    const body = await response.json() as {
      application_http: { state: string };
      windows_host: { state: string };
      wsl: { state: string };
      tunnel: { state: string };
    };
    assert.equal(body.application_http.state, 'ready');
    assert.equal(body.windows_host.state, 'ready');
    assert.equal(body.wsl.state, 'failed');
    assert.equal(body.tunnel.state, 'not_applicable');
  } finally {
    globalThis.fetch = original;
  }
});

