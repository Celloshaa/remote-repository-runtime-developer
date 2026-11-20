import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerArtifacts, type RoutingEnvironment } from '../src/routing';

const env = {
  RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'runner', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
} as RoutingEnvironment;

test('owner Artifacts inventory and content proxy through Runner with exact content query', async () => {
  const original = globalThis.fetch;
  const expected = [
    'https://runner.example.test/r/runner/artifacts',
    'https://runner.example.test/r/runner/artifacts/content?id=developer-2.4.10-hotfixes-prompt',
  ];
  let index = 0;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), expected[index]);
    assert.equal(options?.method, 'GET');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    index += 1;
    return index === 1
      ? Response.json({ kind: 'artifact_inventory', artifacts: [] }, { headers: { 'Set-Cookie': 'private' } })
      : new Response('# artifact', { headers: { 'Content-Type': 'text/markdown', 'Set-Cookie': 'private' } });
  };

  try {
    const inventory = await routeOwnerArtifacts(new Request('https://example.test/r/runner/artifacts'), env, 'runner');
    assert.equal(inventory.status, 200);
    assert.equal(inventory.headers.get('Set-Cookie'), null);

    const content = await routeOwnerArtifacts(
      new Request('https://example.test/r/runner/artifacts/content?id=developer-2.4.10-hotfixes-prompt'),
      env,
      'runner',
    );
    assert.equal(content.status, 200);
    assert.equal(content.headers.get('Set-Cookie'), null);
    assert.equal(content.headers.get('Content-Type'), 'text/markdown');
    assert.equal(await content.text(), '# artifact');
    assert.equal(index, expected.length);
  } finally {
    globalThis.fetch = original;
  }
});
