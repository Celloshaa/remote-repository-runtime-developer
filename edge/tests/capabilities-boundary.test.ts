import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerCapabilities } from '../src/routing';
import type { Environment } from '../src/worker';

test('capability owner forwarding uses the existing service tunnel and strips downstream metadata', async () => {
  const original = globalThis.fetch;
  const env = {
    PUBLIC_ORIGIN: 'https://example.test',
    RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'fixture-user', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
    RUNNER_ACCESS_CLIENT_ID: 'service-id',
    RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
  } as Environment;
  let calls = 0;
  globalThis.fetch = async (input, options) => {
    calls += 1;
    assert.equal(String(input), calls === 1
      ? 'https://runner.example.test/r/runner/capabilities?project=sample'
      : 'https://runner.example.test/r/runner/capabilities');
    assert.equal(options?.redirect, 'manual');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    assert.equal(headers.get('Origin'), env.PUBLIC_ORIGIN);
    if (calls === 1) {
      assert.equal(options?.method, 'GET');
      return new Response('{"project":"sample","lease_active":false,"mcp_servers":[],"skills":[]}', {
        headers: { 'Content-Type': 'application/json', 'Set-Cookie': 'private', 'X-Internal': 'secret' },
      });
    }
    assert.equal(options?.method, 'PUT');
    assert.equal(headers.get('Content-Type'), 'application/json');
    assert.equal(options?.body, '{"project":"sample","operation":{"action":"enable","name":"skill"}}');
    return new Response('{"changed":true,"requires_lease_reopen":true}', {
      headers: { 'Content-Type': 'application/json', 'Set-Cookie': 'private', 'X-Internal': 'secret' },
    });
  };
  try {
    const read = await routeOwnerCapabilities(
      new Request('https://example.test/r/runner/capabilities?project=sample', {
        headers: { Origin: env.PUBLIC_ORIGIN },
      }),
      env,
      'runner',
    );
    assert.equal(read.status, 200);
    assert.equal(read.headers.get('Cache-Control'), 'no-store');
    assert.equal(read.headers.get('Set-Cookie'), null);
    assert.equal(read.headers.get('X-Internal'), null);

    const write = await routeOwnerCapabilities(
      new Request('https://example.test/r/runner/capabilities', {
        method: 'PUT',
        headers: { Origin: env.PUBLIC_ORIGIN, 'Content-Type': 'application/json' },
        body: '{"project":"sample","operation":{"action":"enable","name":"skill"}}',
      }),
      env,
      'runner',
    );
    assert.equal(write.status, 200);
    assert.equal(write.headers.get('Cache-Control'), 'no-store');
    assert.equal(write.headers.get('Set-Cookie'), null);
    assert.equal(write.headers.get('X-Internal'), null);
    assert.equal(calls, 2);
  } finally {
    globalThis.fetch = original;
  }
});

test('capability owner forwarding rejects an oversized mutation before the service tunnel', async () => {
  const original = globalThis.fetch;
  const env = {
    PUBLIC_ORIGIN: 'https://example.test',
    RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'fixture-user', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
    RUNNER_ACCESS_CLIENT_ID: 'service-id',
    RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
  } as Environment;
  let called = false;
  globalThis.fetch = async () => {
    called = true;
    return new Response('{}', { headers: { 'Content-Type': 'application/json' } });
  };
  try {
    const response = await routeOwnerCapabilities(
      new Request('https://example.test/r/runner/capabilities', {
        method: 'PUT',
        headers: { Origin: env.PUBLIC_ORIGIN, 'Content-Type': 'application/json' },
        body: JSON.stringify({
          project: 'sample',
          operation: { action: 'enable', name: 'x'.repeat(17 * 1024) },
        }),
      }),
      env,
      'runner',
    );
    assert.equal(response.status, 413);
    assert.equal(called, false);
  } finally {
    globalThis.fetch = original;
  }
});

test('capability owner forwarding rejects non-JSON/downstream failures as unavailable', async () => {
  const original = globalThis.fetch;
  const env = {
    PUBLIC_ORIGIN: 'https://example.test',
    RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'fixture-user', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
    RUNNER_ACCESS_CLIENT_ID: 'service-id',
    RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
  } as Environment;
  try {
    globalThis.fetch = async () => new Response('<html>Access</html>', { status: 302, headers: { 'Content-Type': 'text/html' } });
    const response = await routeOwnerCapabilities(
      new Request('https://example.test/r/runner/capabilities?project=sample'),
      env,
      'runner',
    );
    assert.equal(response.status, 502);
  } finally {
    globalThis.fetch = original;
  }
});
