import assert from 'node:assert/strict';
import test from 'node:test';
import worker from '../src/worker';
import type { Environment } from '../src/worker';
const env = { PUBLIC_ORIGIN: 'https://example.test' } as Environment;
const ctx = {waitUntil() {}} as unknown as ExecutionContext;
test('root browser navigation opens protected UI; MCP event-stream GET remains OAuth-protected', async () => {
  const browser = await worker.fetch(new Request('https://example.test/', {headers:{Accept:'text/html', 'Sec-Fetch-Mode':'navigate'}}), env, ctx);
  assert.equal(browser.status, 302);assert.equal(browser.headers.get('Location'),'https://example.test/r');
  const protocol = await worker.fetch(new Request('https://example.test/', {headers:{Accept:'text/event-stream'}}),env,ctx);
  assert.equal(protocol.status,401);assert.match(protocol.headers.get('WWW-Authenticate') ?? '', /oauth-protected-resource/);
});
