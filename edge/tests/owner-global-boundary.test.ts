import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerLearnings, routeOwnerProjects } from '../src/routing';
import type { Environment } from '../src/worker';

const env = {
  PUBLIC_ORIGIN: 'https://example.test',
  RUNNERS: JSON.stringify([{ slug: 'runner', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
} as Environment;

test('owner repository directory keeps hidden registrations outside model transport concerns', async () => {
  const original = globalThis.fetch;
  let calls = 0;
  globalThis.fetch = async (input, options) => {
    calls += 1;
    assert.equal(String(input), 'https://runner.example.test/r/runner/projects');
    assert.equal(options?.redirect, 'manual');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    assert.equal(headers.get('Origin'), env.PUBLIC_ORIGIN);
    if (calls === 1) {
      assert.equal(options?.method, 'GET');
      return Response.json({
        kind: 'project_list',
        projects: [
          { name: 'visible', visible: true, working_dirs: ['/visible'] },
          { name: 'hidden', visible: false, working_dirs: ['/hidden'] },
        ],
      });
    }
    assert.equal(options?.method, 'PUT');
    assert.equal(headers.get('Content-Type'), 'application/json');
    assert.equal(options?.body, '{"project":"hidden","visible":true}');
    return Response.json({ changed: true, project: 'hidden', visible: true });
  };
  try {
    const read = await routeOwnerProjects(
      new Request('https://example.test/r/runner/projects', { headers: { Origin: env.PUBLIC_ORIGIN } }),
      env,
      'runner',
    );
    assert.equal(read.status, 200);
    const directory = await read.json() as { projects: Array<{ name: string; visible: boolean }> };
    assert.equal(directory.projects.find(project => project.name === 'hidden')?.visible, false);

    const write = await routeOwnerProjects(
      new Request('https://example.test/r/runner/projects', {
        method: 'PUT',
        headers: { Origin: env.PUBLIC_ORIGIN, 'Content-Type': 'application/json' },
        body: '{"project":"hidden","visible":true}',
      }),
      env,
      'runner',
    );
    assert.equal(write.status, 200);
    assert.equal(calls, 2);
  } finally {
    globalThis.fetch = original;
  }
});

test('owner Learning is Runner-global and forwards exact repository scopes without a lease', async () => {
  const original = globalThis.fetch;
  let calls = 0;
  globalThis.fetch = async (input, options) => {
    calls += 1;
    const expected = calls === 3
      ? 'https://runner.example.test/r/runner/learnings?id=repo-learning'
      : 'https://runner.example.test/r/runner/learnings';
    assert.equal(String(input), expected);
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    if (calls === 1) {
      assert.equal(options?.method, 'GET');
      return Response.json({
        kind: 'learning_list',
        learnings: [
          { id: 'global-learning', scope: 'global', content: 'shared', tags: [], updated_at: 1 },
          { id: 'repo-learning', scope: 'repo-a', content: 'local', tags: [], updated_at: 2 },
        ],
      });
    }
    if (calls === 2) {
      assert.equal(options?.method, 'PUT');
      assert.equal(options?.body, '{"id":"repo-learning","scope":"repo-a","content":"local","tags":[]}');
      return Response.json({
        learning: { id: 'repo-learning', scope: 'repo-a', content: 'local', tags: [], updated_at: 3 },
      });
    }
    assert.equal(options?.method, 'DELETE');
    return Response.json({ forgotten: 'repo-learning' });
  };
  try {
    const read = await routeOwnerLearnings(
      new Request('https://example.test/r/runner/learnings', { headers: { Origin: env.PUBLIC_ORIGIN } }),
      env,
      'runner',
    );
    assert.equal(read.status, 200);
    const list = await read.json() as { learnings: Array<{ scope: string }> };
    assert.deepEqual(list.learnings.map(item => item.scope), ['global', 'repo-a']);

    assert.equal((await routeOwnerLearnings(
      new Request('https://example.test/r/runner/learnings', {
        method: 'PUT',
        headers: { Origin: env.PUBLIC_ORIGIN, 'Content-Type': 'application/json' },
        body: '{"id":"repo-learning","scope":"repo-a","content":"local","tags":[]}',
      }),
      env,
      'runner',
    )).status, 200);

    assert.equal((await routeOwnerLearnings(
      new Request('https://example.test/r/runner/learnings?id=repo-learning', {
        method: 'DELETE',
        headers: { Origin: env.PUBLIC_ORIGIN },
      }),
      env,
      'runner',
    )).status, 200);
    assert.equal(calls, 3);
  } finally {
    globalThis.fetch = original;
  }
});
