import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerWorkersAi } from '../src/routing';
import type { Environment } from '../src/worker';

test('Workers AI owner forwarding uses the existing tunnel credential and never relays provider metadata', async () => {
  const original = globalThis.fetch;
  const env = {
    PUBLIC_ORIGIN: 'https://example.test',
    RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'fixture-user', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
    RUNNER_ACCESS_CLIENT_ID: 'service-id',
    RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
  } as Environment;
  let seen = false;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner/workers-ai');
    assert.equal(options?.method, 'PUT');
    assert.equal(options?.redirect, 'manual');
    assert.equal(options?.body, '{"settings":"fixture"}');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    assert.equal(headers.get('Origin'), env.PUBLIC_ORIGIN);
    seen = true;
    return new Response('{"settings":{},"model":"fixture"}', {
      headers: {
        'Content-Type': 'application/json',
        'Set-Cookie': 'private-cookie',
        'X-Internal': 'secret',
      },
    });
  };
  try {
    const response = await routeOwnerWorkersAi(
      new Request('https://example.test/r/runner/workers-ai', {
        method: 'PUT',
        headers: { Origin: env.PUBLIC_ORIGIN, 'Content-Type': 'application/json' },
        body: '{"settings":"fixture"}',
      }),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('Cache-Control'), 'no-store');
    assert.equal(response.headers.get('Set-Cookie'), null);
    assert.equal(response.headers.get('X-Internal'), null);
    assert.ok(seen);

    globalThis.fetch = async () => Response.redirect('https://private-access.example.test', 302);
    assert.equal(
      (await routeOwnerWorkersAi(new Request('https://example.test/r/runner/workers-ai'), env, 'runner')).status,
      502,
    );
  } finally {
    globalThis.fetch = original;
  }
});
