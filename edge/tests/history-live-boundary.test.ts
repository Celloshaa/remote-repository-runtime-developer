import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOwnerHistory, type RoutingEnvironment } from '../src/routing';

const env = {
  PUBLIC_ORIGIN: 'https://example.test',
  RUNNERS: JSON.stringify([
    { slug: 'runner', lease_owner: 'runner', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' },
  ]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
} as RoutingEnvironment;

test('owner history observe preserves EventSource negotiation and resume headers', async () => {
  const original = globalThis.fetch;
  let controller: ReadableStreamDefaultController<Uint8Array> | null = null;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner/history/observe?project=Alpha&conversation_id=conversation-1&turn_id=turn-1');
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
        value.enqueue(new TextEncoder().encode('id: rev-2\nevent: repository.history.changed\ndata: {"project":"Alpha","conversation_id":"conversation-1","turn_id":"turn-1"}\n\n'));
      },
    });
    return new Response(body, { headers: { 'Content-Type': 'text/event-stream; charset=utf-8' } });
  };
  try {
    const response = await routeOwnerHistory(
      new Request('https://example.test/r/runner/history/observe?project=Alpha&conversation_id=conversation-1&turn_id=turn-1', {
        headers: { Accept: 'text/event-stream', 'Last-Event-ID': 'rev-1', Origin: 'https://example.test' },
      }),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('Content-Type'), 'text/event-stream; charset=utf-8');
    const reader = response.body!.getReader();
    const first = await reader.read();
    assert.equal(first.done, false);
    assert.match(new TextDecoder().decode(first.value), /repository\.history\.changed/);
    await reader.cancel();
    controller = null;
  } finally {
    globalThis.fetch = original;
  }
});


test('owner Guidance uses existing authenticated history proxy and preserves ordered message body', async () => {
  const original = globalThis.fetch;
  const message = {owner_text:'Keep this simple',close_after_response:false};
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner/history?project=Alpha&action=guidance&conversation_id=chat&turn_id=turn');
    assert.equal(options?.method, 'POST');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'),'service-id');
    assert.deepEqual(JSON.parse(await new Response(options?.body).text()),message);
    return Response.json({message:{guidance_id:'g1',...message}});
  };
  try {
    const response = await routeOwnerHistory(new Request('https://example.test/r/runner/history?project=Alpha&action=guidance&conversation_id=chat&turn_id=turn',{
      method:'POST',headers:{Origin:'https://example.test','Content-Type':'application/json'},body:JSON.stringify(message),
    }),env,'runner');
    assert.equal(response.status,200);
  } finally {globalThis.fetch=original;}
});
