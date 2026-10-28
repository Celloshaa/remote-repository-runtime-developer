import assert from 'node:assert/strict';
import test from 'node:test';
import { MCP_REVISION, REQUEST_META_KEYS } from '../src/contract';
import { routePublicMcp, type RoutingEnvironment } from '../src/routing';
import { decodedHeader, structuredToolResponse, validateEnvelope } from '../src/mcp-static';

const env = {} as RoutingEnvironment;
function body(method = 'tools/list', id: unknown = 7, argumentsValue?: unknown) {
  return { jsonrpc: '2.0', id, method, params: {
    ...(method === 'tools/call' ? { name: 'call_session_tool', arguments: argumentsValue } : {}),
    _meta: { [REQUEST_META_KEYS[0]]: MCP_REVISION, [REQUEST_META_KEYS[1]]: {} },
  } };
}
function request(payload: ReturnType<typeof body>, extra: Record<string, string> = {}) {
  return new Request('https://example.test/', { method: 'POST', headers: {
    'Content-Type': 'application/json', Accept: 'application/json, text/event-stream',
    'MCP-Protocol-Version': MCP_REVISION, 'Mcp-Method': payload.method,
    ...(payload.method === 'tools/call' ? { 'Mcp-Name': payload.params.name! } : {}), ...extra,
  }, body: JSON.stringify(payload) });
}

test('Edge structured success does not duplicate structuredContent into text content', async () => {
  const response = structuredToolResponse('structured', { nested: { value: 'sentinel' } });
  const value = await response.json() as any;
  assert.deepEqual(value.result.structuredContent, { nested: { value: 'sentinel' } });
  assert.deepEqual(value.result.content, []);
});

test('Edge discovery emits mandatory cache hints', async () => {
  const response = await routePublicMcp(request(body()), env);
  const value = await response.json() as any;
  assert.equal(response.status, 200);
  assert.equal(value.id, 7);
  assert.equal(value.result.resultType, 'complete');
  assert.equal(value.result.ttlMs, 0);
  assert.equal(value.result.cacheScope, 'private');
});

test('server/discover advertises MCP Events and events/list returns contract definitions', async () => {
  const discovery = await routePublicMcp(request(body('server/discover', 'discover-events')), env);
  const discovered = await discovery.json() as any;
  assert.deepEqual(discovered.result.capabilities.events, {});

  const listed = await routePublicMcp(request(body('events/list', 'events-list')), env);
  const value = await listed.json() as any;
  assert.equal(listed.status, 200);
  assert.equal(value.id, 'events-list');
  assert.deepEqual(
    value.result.events.map((event: { name: string }) => event.name),
    ['operation.completed', 'operation.failed', 'operation.input_required', 'watch.triggered'],
  );
  for (const event of value.result.events) {
    assert.deepEqual(event.delivery, ['webhook']);
    assert.equal(event.inputSchema.properties.runner.type, 'string');
    assert.equal(event.inputSchema.properties.project.type, 'string');
  }
});

test('unsupported version names both requested and supported revisions', async () => {
  const response = await routePublicMcp(request(body(), { 'MCP-Protocol-Version': '1900-01-01' }), env);
  const value = await response.json() as any;
  assert.equal(response.status, 400);
  assert.equal(value.error.code, -32022);
  assert.deepEqual(value.error.data, { supported: [MCP_REVISION], requested: '1900-01-01' });
  assert.equal('id' in value, false);
});

test('malformed JSON and malformed request shapes have distinct standard errors', async () => {
  for (const [text, code] of [['{', -32700], ['[]', -32600], ['null', -32600]] as const) {
    const original = request(body());
    const response = await routePublicMcp(new Request(original.url, {
      method: 'POST', headers: original.headers, body: text,
    }), env);
    assert.equal((await response.json() as any).error.code, code);
  }
});

test('invalid request identifiers and parameter shapes never yield success', async () => {
  for (const id of [null, {}, [], 1.5, undefined]) {
    const payload = body('tools/list', id);
    if (id === undefined) delete (payload as any).id;
    const response = await routePublicMcp(request(payload), env);
    assert.equal((await response.json() as any).error.code, -32600);
  }
  const payload = body();
  (payload as any).params = [];
  assert.equal(validateEnvelope(payload, request(payload)), 'InvalidRequest');
});

test('metadata must be carried within params, not accepted from the top level', () => {
  const payload = body();
  (payload as any)._meta = payload.params._meta;
  delete (payload.params as any)._meta;
  assert.equal(validateEnvelope(payload, request(payload)), 'MissingRequiredClientCapability');
});

test('mirrored tool and lease headers support UTF-8 Base64 sentinel encoding', () => {
  const payload = body('tools/call', 7, { session_ref: 'developer.lease', tool: 'shell', arguments: {} });
  assert.equal(validateEnvelope(payload, request(payload, {
    'Mcp-Name': '=?base64?Y2FsbF9zZXNzaW9uX3Rvb2w=?=',
    'Mcp-Param-Session-Ref': '=?base64?ZGV2ZWxvcGVyLmxlYXNl?=',
  })), null);
  assert.equal(validateEnvelope(payload, request(payload, { 'Mcp-Param-Session-Ref': 'other.lease' })), 'HeaderMismatch');
  assert.equal(decodedHeader('=?base64?!!?='), null);
  assert.equal(decodedHeader('=?base64?/w==?='), null);
});

test('unknown tool differs from unknown RPC method and preserves request ID', async () => {
  const payload = body('tools/call', 'unknown', {});
  payload.params.name = 'unknown_tool';
  const unknownTool = await routePublicMcp(request(payload), env);
  assert.equal((await unknownTool.json() as any).error.code, -32602);
  const unknownMethod = await routePublicMcp(request(body('unknown/method', 'unknown')), env);
  const value = await unknownMethod.json() as any;
  assert.equal(unknownMethod.status, 404);
  assert.equal(value.error.code, -32601);
  assert.equal(value.id, 'unknown');
});

test('Edge-owned request failures validate leased headers before responding', async () => {
  const payload = body('tools/call', 7, { session_ref: 'developer.lease', tool: 'shell', arguments: {} });
  const response = await routePublicMcp(request(payload, { 'Mcp-Param-Session-Ref': 'malformed' }), env);
  assert.equal(response.status, 400);
  assert.equal((await response.json() as any).error.code, -32020);
});


test('session references for an unregistered Runner fail without forwarding', async () => {
  const payload = body('tools/call', 19, { session_ref: 'missing.runner-token:session-id', tool: 'shell', arguments: {} });
  const response = await routePublicMcp(request(payload, { 'Mcp-Param-Session-Ref': 'missing.runner-token:session-id' }), { ...env, RUNNERS: '[]' });
  const value = await response.json() as any;
  assert.equal(value.result.isError, true);
  assert.equal(value.result.structuredContent.code, 'SessionMismatch');
  assert.equal(value.id, 19);
});
