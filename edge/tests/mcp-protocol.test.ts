import assert from 'node:assert/strict';
import test from 'node:test';

import {
  CONTRACT_IDENTITY,
  EDGE_PUBLIC_TOOLS,
  MCP_REVISION,
  PUBLIC_TOOLS,
  REQUEST_META_KEYS,
  SERVER_DISCOVER_RESULT,
} from '../src/contract';
import { routePublicMcp, type RoutingEnvironment } from '../src/routing';

const env = {
  RUNNERS: JSON.stringify([
    { slug: 'runner', lease_owner: 'runner', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' },
  ]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
} as RoutingEnvironment;

function payload(method: string, id: string | number = 7, name?: string, args?: unknown): string {
  return JSON.stringify({
    jsonrpc: '2.0',
    id,
    method,
    params: {
      ...(name ? { name, arguments: args ?? {} } : {}),
      _meta: {
        [REQUEST_META_KEYS[0]]: MCP_REVISION,
        [REQUEST_META_KEYS[1]]: {},
      },
    },
  });
}

function request(
  method: string,
  body: string,
  headers: Record<string, string> = {},
): Request {
  return new Request('https://example.test/', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json, text/event-stream',
      'MCP-Protocol-Version': MCP_REVISION,
      'Mcp-Method': method,
      ...headers,
    },
    body,
  });
}

test('contract exposes SDK-valid top-level public Runner-header projections without mutating Runner-local schemas', () => {
  const publicOpen = PUBLIC_TOOLS.find(tool => tool.name === 'open_repository')!;
  const edgeOpen = EDGE_PUBLIC_TOOLS.find(tool => tool.name === 'open_repository')!;
  assert.deepEqual(publicOpen.inputSchema.required, ['repository', 'user_prompt']);
  assert.deepEqual(edgeOpen.inputSchema.required, ['repository', 'user_prompt', 'runner']);
  assert.equal(
    (edgeOpen.inputSchema.properties.runner as { 'x-mcp-header'?: string })['x-mcp-header'],
    'Runner',
  );
  assert.equal(
    (publicOpen.inputSchema.properties.runner as { 'x-mcp-header'?: string })['x-mcp-header'],
    undefined,
  );

  for (const name of ['manage_projects', 'manage_mcp', 'manage_skills', 'manage_components', 'manage_workspaces'] as const) {
    const tool = EDGE_PUBLIC_TOOLS.find(candidate => candidate.name === name)!;
    const schema = tool.inputSchema as {
      properties?: { runner?: { 'x-mcp-header'?: string } };
      required?: string[];
      oneOf?: Array<{ properties?: { runner?: { 'x-mcp-header'?: string } } }>;
    };
    assert.equal(schema.properties?.runner?.['x-mcp-header'], 'Runner');
    assert.ok(schema.required?.includes('runner'));
    assert.ok(schema.oneOf?.every(branch => branch.properties?.runner?.['x-mcp-header'] === undefined));
  }
});

test('Thin Router forwards public pre-lease Runner calls byte-for-byte from Mcp-Param-Runner', async () => {
  const original = globalThis.fetch;
  const body = '{ "jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":"open_repository","arguments":{"runner":"runner","repository":"repo"},"_meta":{"io.modelcontextprotocol/clientCapabilities":{"extensions":{"io.modelcontextprotocol/tasks":{}}}}} }';
  let seen = false;
  globalThis.fetch = async (input, options) => {
    if (new Headers(options?.headers).get('Mcp-Method') === 'server/discover') return Response.json({jsonrpc:'2.0',id:JSON.parse(String(options?.body)).id,result:SERVER_DISCOVER_RESULT});
    seen = true;
    assert.equal(String(input), 'https://runner.example.test/r/runner');
    assert.equal(await new Response(options?.body).text(), body);
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('Mcp-Param-Runner'), 'runner');
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    assert.equal(headers.get('Authorization'), null);
    const ingress = JSON.parse(headers.get('x-developer-activity-edge')!);
    const subjectDigest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode('verified-owner'));
    assert.equal(ingress.authenticated_subject_hash,
      Array.from(new Uint8Array(subjectDigest), byte => byte.toString(16).padStart(2, '0')).join(''));
    assert.notEqual(ingress.authenticated_subject_hash, 'forged-subject');
    return new Response('{"jsonrpc":"2.0","id":1,"result":{"ok":true}}', {
      headers: { 'Content-Type': 'application/json', 'Set-Cookie': 'private=1' },
    });
  };
  try {
    const response = await routePublicMcp(request('tools/call', body, {
      'Mcp-Name': 'open_repository',
      'Mcp-Param-Runner': 'runner',
      'x-developer-activity-edge': JSON.stringify({ authenticated_subject_hash: 'forged-subject' }),
    }), env, { subject: 'verified-owner' });
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('Set-Cookie'), null);
    assert.equal(await response.text(), '{"jsonrpc":"2.0","id":1,"result":{"ok":true}}');
    assert.ok(seen);
  } finally {
    globalThis.fetch = original;
  }
});

test('Thin Router selects by headers without parsing malformed Runner-bound JSON', async () => {
  const original = globalThis.fetch;
  let seenBody = '';
  globalThis.fetch = async (_input, options) => {
    if (new Headers(options?.headers).get('Mcp-Method') === 'server/discover') return Response.json({jsonrpc:'2.0',id:JSON.parse(String(options?.body)).id,result:SERVER_DISCOVER_RESULT});
    seenBody = await new Response(options?.body).text();
    return new Response('runner-response', { status: 200 });
  };
  try {
    const response = await routePublicMcp(request('tools/call', '{', {
      'Mcp-Name': 'open_repository',
      'Mcp-Param-Runner': 'runner',
    }), env);
    assert.equal(response.status, 200);
    assert.equal(seenBody, '{');
  } finally {
    globalThis.fetch = original;
  }
});

test('missing public Runner header fails at routing layer without body interpretation', async () => {
  const original = globalThis.fetch;
  let called = false;
  globalThis.fetch = async () => {
    called = true;
    throw new Error('must not forward');
  };
  try {
    const response = await routePublicMcp(request('tools/call', '{', {
      'Mcp-Name': 'open_repository',
    }), env);
    assert.equal(response.status, 404);
    assert.deepEqual(await response.json(), { error: 'RunnerNotRegistered' });
    assert.equal(called, false);
  } finally {
    globalThis.fetch = original;
  }
});

test('lease-bound and task calls route only from standard mirrored headers', async () => {
  const original = globalThis.fetch;
  const urls: string[] = [];
  globalThis.fetch = async (input, options) => {
    if (new Headers(options?.headers).get('Mcp-Method') === 'server/discover') return Response.json({jsonrpc:'2.0',id:JSON.parse(String(options?.body)).id,result:SERVER_DISCOVER_RESULT});
    urls.push(String(input));
    return new Response('{}', { headers: { 'Content-Type': 'application/json' } });
  };
  try {
    for (const name of ['query_history', 'read_log_item', 'invoke'] as const) {
      await routePublicMcp(request('tools/call', payload('tools/call', 2, name), {
        'Mcp-Name': name,
        'Mcp-Param-Lease': 'runner:00000000-0000-4000-8000-000000000001',
      }), env);
    }
    await routePublicMcp(request('tasks/get', '{', {
      'Mcp-Name': 'runner:runner:task-123',
    }), env);
    assert.deepEqual(urls, [
      'https://runner.example.test/r/runner',
      'https://runner.example.test/r/runner',
      'https://runner.example.test/r/runner',
      'https://runner.example.test/r/runner',
    ]);
  } finally {
    globalThis.fetch = original;
  }
});

test('SDK-backed Control MCP owns discovery and generated catalog', async () => {
  const discovery = await routePublicMcp(
    request('server/discover', payload('server/discover', 'discover')),
    env,
  );
  assert.equal(discovery.status, 200);
  const discovered = await discovery.json() as {
    result?: {
      supportedVersions?: string[];
      capabilities?: {
        tools?: Record<string, unknown>;
        events?: Record<string, unknown>;
        extensions?: Record<string, unknown>;
      };
      _meta?: Record<string, unknown>;
    };
  };
  assert.ok(discovered.result?.supportedVersions?.includes(MCP_REVISION));
  assert.deepEqual(discovered.result?.capabilities?.tools, {});
  assert.deepEqual(discovered.result?.capabilities?.events, {});
  assert.deepEqual(discovered.result?.capabilities?.extensions?.['ir.7x0.developer/contractGeneration'], CONTRACT_IDENTITY);

  const listed = await routePublicMcp(
    request('tools/list', payload('tools/list', 'list')),
    env,
  );
  assert.equal(listed.status, 200);
  const value = await listed.json() as { result?: { tools?: Array<{ name: string }> } };
  assert.deepEqual(
    value.result?.tools?.map(tool => tool.name),
    EDGE_PUBLIC_TOOLS.map(tool => tool.name),
  );
});

test('unsupported protocol version is rejected by Thin Router before Control or Runner dispatch', async () => {
  const response = await routePublicMcp(new Request('https://example.test/', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json, text/event-stream',
      'MCP-Protocol-Version': '1900-01-01',
      'Mcp-Method': 'server/discover',
    },
    body: '{',
  }), env);
  assert.equal(response.status, 400);
  assert.deepEqual(await response.json(), { error: 'UnsupportedProtocolVersion' });
});
