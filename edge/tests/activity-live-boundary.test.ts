import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerActivity, type RoutingEnvironment } from '../src/routing';

const env = {
  PUBLIC_ORIGIN: 'https://example.test',
  RUNNERS: JSON.stringify([
    { slug: 'runner', lease_owner: 'fixture-user', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' },
  ]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
} as RoutingEnvironment;

test('owner Activity SSE forwards resume metadata and streams without buffering', async () => {
  const original = globalThis.fetch;
  let controller: ReadableStreamDefaultController<Uint8Array> | null = null;
  globalThis.fetch = async (input, options) => {
    assert.equal(
      String(input),
      'https://runner.example.test/r/runner/activity?project=Alpha&after=rev-1',
    );
    assert.equal(options?.method, 'GET');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    assert.equal(headers.get('Accept'), 'text/event-stream');
    assert.equal(headers.get('Last-Event-ID'), 'rev-1');
    assert.equal(headers.get('Origin'), 'https://example.test');
    const body = new ReadableStream<Uint8Array>({
      start(value) {
        controller = value;
        value.enqueue(
          new TextEncoder().encode(
            'id: rev-2\nevent: activity.snapshot\ndata: {"contract_version":1,"project":"Alpha","revision":"rev-2"}\n\n',
          ),
        );
      },
    });
    return new Response(body, {
      headers: { 'Content-Type': 'text/event-stream; charset=utf-8' },
    });
  };
  try {
    const response = await routeOwnerActivity(
      new Request(
        'https://example.test/r/runner/activity?project=Alpha&after=rev-1',
        {
          headers: {
            Accept: 'text/event-stream',
            'Last-Event-ID': 'rev-1',
            Origin: 'https://example.test',
          },
        },
      ),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('Content-Type'), 'text/event-stream');
    assert.match(response.headers.get('Cache-Control') ?? '', /no-transform/);
    const reader = response.body!.getReader();
    const first = await reader.read();
    assert.equal(first.done, false);
    assert.match(new TextDecoder().decode(first.value), /id: rev-2/);
    await reader.cancel();
    controller = null;
  } finally {
    globalThis.fetch = original;
  }
});

test('owner Activity origin failure is explicit and does not masquerade as tunnel health', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async () => {
    throw new TypeError('origin unavailable');
  };
  try {
    const response = await routeOwnerActivity(
      new Request('https://example.test/r/runner/activity?project=Alpha'),
      env,
      'runner',
    );
    assert.equal(response.status, 502);
    assert.deepEqual(await response.json(), { error: 'ActivityOriginUnavailable' });
  } finally {
    globalThis.fetch = original;
  }
});

test('ordinary Activity snapshot uses only the registered Runner origin', async () => {
  const original = globalThis.fetch;
  const requests: string[] = [];
  globalThis.fetch = async (input, options) => {
    requests.push(String(input));
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    return Response.json({
      contract_version: 1,
      project: 'Alpha',
      repository: 'C:\\Repos\\Alpha',
      revision: 'rev-1',
      selected: null,
      current: null,
      sessions: [],
      spans: [],
      checkpoints: [],
      operations: [],
      live: false,
      degraded: false,
      enabled: true,
      ending: null,
      jobs: [],
      transport: [],
    });
  };
  try {
    const response = await routeOwnerActivity(
      new Request('https://example.test/r/runner/activity?project=Alpha'),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('Content-Type'), 'application/json');
    assert.deepEqual(requests, [
      'https://runner.example.test/r/runner/activity?project=Alpha',
    ]);
  } finally {
    globalThis.fetch = original;
  }
});
