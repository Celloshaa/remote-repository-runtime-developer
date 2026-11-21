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
