import assert from 'node:assert/strict';
import test from 'node:test';

import { runnerMappings } from '../src/runners';

test('RUNNERS requires exact username identity in both slug and lease_owner', () => {
  const env = {
    RUNNERS: JSON.stringify([
      {
        slug: 'arsha',
        lease_owner: 'arsha',
        origin: 'https://runner-arsha.example.test',
        tunnel_id: 'tunnel-arsha',
      },
      {
        slug: 'alice',
        lease_owner: 'alice',
        origin: 'https://runner-alice.example.test',
        tunnel_id: 'tunnel-alice',
      },
    ]),
  };
  assert.deepEqual(
    runnerMappings(env).map(({ slug, lease_owner }) => ({ slug, lease_owner })),
    [
      { slug: 'arsha', lease_owner: 'arsha' },
      { slug: 'alice', lease_owner: 'alice' },
    ],
  );
});

test('RUNNERS rejects legacy alias identity at runtime', () => {
  const env = {
    RUNNERS: JSON.stringify([
      {
        slug: 'd8',
        lease_owner: 'arsha',
        origin: 'https://runner-d8.example.test',
        tunnel_id: 'tunnel-arsha',
      },
    ]),
  };
  assert.throws(
    () => runnerMappings(env),
    /slug and lease_owner must both equal the exact OS username/,
  );
});
