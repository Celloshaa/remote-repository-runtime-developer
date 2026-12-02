import assert from 'node:assert/strict';
import test from 'node:test';
import worker from '../src/worker';
import type { Environment } from '../src/worker';

const env = {
  PUBLIC_ORIGIN: 'https://example.test',
  ACCESS_TEAM_DOMAIN: 'team.cloudflareaccess.com',
  ACCESS_AUD_BROWSER: 'owner-aud',
} as Environment;
const ctx = { waitUntil() {} } as unknown as ExecutionContext;

test('root is the single UI and MCP address; Worker never redirects the UI to /r', async () => {
  const browser = await worker.fetch(
    new Request('https://example.test/', {
      headers: { Accept: 'text/html', 'Sec-Fetch-Mode': 'navigate' },
    }),
    env,
    ctx,
  );
  assert.equal(browser.status, 403);
  assert.equal(browser.headers.get('Location'), null);

  const protocol = await worker.fetch(
    new Request('https://example.test/', { method: 'POST', headers: { Accept: 'application/json, text/event-stream' } }),
    env,
    ctx,
  );
  assert.equal(protocol.status, 403);
  assert.equal(protocol.headers.get('Location'), null);
});

test('authenticated generic root GET serves the installable owner app without navigation headers', async t => {
  const pair = await crypto.subtle.generateKey({
    name: 'RSASSA-PKCS1-v1_5', modulusLength: 2048,
    publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256',
  }, true, ['sign', 'verify']);
  const key = await crypto.subtle.exportKey('jwk', pair.publicKey);
  const encode = (value: unknown) => Buffer.from(JSON.stringify(value)).toString('base64url');
  const signed = encode({ alg: 'RS256', kid: 'owner-root' }) + '.' + encode({
    iss: 'https://team.cloudflareaccess.com', aud: 'owner-aud',
    exp: Math.floor(Date.now() / 1000) + 60, sub: 'owner',
  });
  const signature = await crypto.subtle.sign(
    'RSASSA-PKCS1-v1_5', pair.privateKey, new TextEncoder().encode(signed),
  );
  const token = signed + '.' + Buffer.from(signature).toString('base64url');
  t.mock.method(globalThis, 'fetch', async input => {
    assert.equal(String(input), 'https://team.cloudflareaccess.com/cdn-cgi/access/certs');
    return Response.json({ keys: [{ ...key, kid: 'owner-root' }] });
  });
  const assetsEnv = {
    ...env,
    ASSETS: {
      fetch: async (request: Request) => {
        assert.equal(new URL(request.url).pathname, '/');
        return new Response('owner UI', { status: 200, headers: { 'Content-Type': 'text/html' } });
      },
    },
  } as Environment;
  const response = await worker.fetch(
    new Request('https://example.test/', { headers: { 'Cf-Access-Jwt-Assertion': token } }),
    assetsEnv,
    ctx,
  );
  assert.equal(response.status, 200);
  assert.equal(await response.text(), 'owner UI');
});
