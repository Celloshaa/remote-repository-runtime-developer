import assert from 'node:assert/strict';
import test from 'node:test';
import { MCP_REVISION, REQUEST_META_KEYS, SERVER_DISCOVER_RESULT } from '../src/contract';
import { routeMachineConnection, routeManagedRunnerMcp, routeOwnerConnection, routePublicMcp } from '../src/routing';
import type { Environment } from '../src/worker';

const env = {
  PUBLIC_ORIGIN: 'https://example.test',
  RUNNERS: JSON.stringify([{ slug: 'runner', lease_owner: 'runner', origin: 'https://runner.example.test', tunnel_id: 'fixture-tunnel' }]),
  RUNNER_ACCESS_CLIENT_ID: 'service-id',
  RUNNER_ACCESS_CLIENT_SECRET: 'service-secret',
  CLOUDFLARE_ACCOUNT_ID: 'account',
  CLOUDFLARE_API_TOKEN: 'observability-token',
  WORKER_SCRIPT: 'worker',
} as Environment;

async function modernDiscoverResponse(options?: RequestInit): Promise<Response> {
  const raw = await new Response(options?.body).text();
  const request = JSON.parse(raw) as { id?: unknown };
  return Response.json({ jsonrpc: '2.0', id: request.id ?? null, result: SERVER_DISCOVER_RESULT });
}

test('owner connection projection combines provider and E2E auth evidence without execution-readiness probes or secrets', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, options) => {
    const url = String(input);
    if (url.includes('/accounts/account/cfd_tunnel/fixture-tunnel/connections')) {
      const headers = new Headers(options?.headers);
      assert.equal(headers.get('Authorization'), 'Bearer observability-token');
      return Response.json({
        success: true,
        result: [{ version: '2026.10', conns: [{ colo_name: 'IAD', opened_at: '2026-10-24T00:00:00Z' }] }],
      });
    }
    if (url.endsWith('/accounts/account/cfd_tunnel/fixture-tunnel')) {
      return Response.json({
        success: true,
        result: {
          name: 'runner',
          status: 'healthy',
          conns_active_at: '2026-10-24T00:00:00Z',
          conns_inactive_at: null,
        },
      });
    }
    if (url === 'https://runner.example.test/r/runner') {
      const headers = new Headers(options?.headers);
      assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
      assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
      return modernDiscoverResponse(options);
    }
    throw new Error(`unexpected fetch ${url}`);
  };

  try {
    const response = await routeOwnerConnection(
      new Request('https://example.test/r/runner/connection?diagnostics=tunnel', { headers: { Origin: env.PUBLIC_ORIGIN } }),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    const health = await response.json() as Record<string, unknown>;
    assert.equal(health['kind'], 'connection_health');
    assert.equal(health['state'], 'online');
    assert.equal(JSON.stringify(health).includes('observability-token'), false);
    assert.equal(JSON.stringify(health).includes('service-secret'), false);
    assert.equal(response.headers.get('Cache-Control'), 'no-store');
  } finally {
    globalThis.fetch = original;
  }
});

test('connection projection remains available when Cloudflare observability is unavailable', async () => {
  const original = globalThis.fetch;
  globalThis.fetch = async (input) => {
    const url = String(input);
    if (url.startsWith('https://api.cloudflare.com/')) throw new Error('provider unavailable');
    if (url.endsWith('/execution')) throw new Error('connection health must not request execution diagnostics');
    if (url === 'https://runner.example.test/r/runner') throw new Error('runner unavailable');
    throw new Error(`unexpected fetch ${url}`);
  };
  try {
    const response = await routeOwnerConnection(
      new Request('https://example.test/r/runner/connection'),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    const health = await response.json() as {
      state: string;
      evidence: { cloudflare_observability: string };
    };
    assert.equal(health.state, 'offline');
    assert.equal(health.evidence.cloudflare_observability, 'unavailable');
  } finally {
    globalThis.fetch = original;
  }
});

test('machine connection route requires the installed Cloudflare credential and returns the shared projection', async () => {
  const denied = await routeMachineConnection(
    new Request('https://example.test/r/runner/connection-machine'),
    env,
    'runner',
  );
  assert.equal(denied.status, 403);

  const original = globalThis.fetch;
  globalThis.fetch = async (input, options) => {
    const url = String(input);
    if (url.includes('/accounts/account/cfd_tunnel/fixture-tunnel/connections')) {
      return Response.json({
        success: true,
        result: [{ version: '2026.10', conns: [{ colo_name: 'IAD', opened_at: '2026-10-24T00:00:00Z' }] }],
      });
    }
    if (url.endsWith('/accounts/account/cfd_tunnel/fixture-tunnel')) {
      return Response.json({
        success: true,
        result: {
          name: 'runner',
          status: 'healthy',
          conns_active_at: '2026-10-24T00:00:00Z',
          conns_inactive_at: null,
        },
      });
    }
    if (url === 'https://runner.example.test/r/runner') {
      const headers = new Headers(options?.headers);
      assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
      assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
      return modernDiscoverResponse(options);
    }
    throw new Error(`unexpected fetch ${url}`);
  };

  try {
    const response = await routeMachineConnection(
      new Request('https://example.test/r/runner/connection-machine', {
        headers: { Authorization: 'Bearer observability-token' },
      }),
      env,
      'runner',
    );
    assert.equal(response.status, 200);
    const health = await response.json() as Record<string, unknown>;
    assert.equal(health['kind'], 'connection_health');
    assert.equal(health['state'], 'online');
    assert.equal(JSON.stringify(health).includes('observability-token'), false);
  } finally {
    globalThis.fetch = original;
  }
});

test('routine owner and machine health refreshes never call execution diagnostics or the Cloudflare control plane', async () => {
  const original = globalThis.fetch;
  const calls: string[] = [];
  globalThis.fetch = async (input, options) => {
    const url = String(input);
    calls.push(url);
    if (url.endsWith('/execution')) throw new Error('connection health must not request execution diagnostics');
    if (url === 'https://runner.example.test/r/runner') {
      return modernDiscoverResponse(options);
    }
    throw new Error(`unexpected fetch ${url}`);
  };
  try {
    for (const machine of [false, true]) {
      const request = new Request(`https://example.test/r/runner/connection${machine ? '-machine' : ''}`, {
        headers: machine ? { Authorization: 'Bearer observability-token' } : {},
      });
      const response = machine
        ? await routeMachineConnection(request, env, 'runner')
        : await routeOwnerConnection(request, env, 'runner');
      assert.equal((await response.json() as { state: string }).state, 'online');
    }
    assert.equal(calls.filter(url => url === 'https://runner.example.test/r/runner').length, 2);
    assert.equal(calls.filter(url => url.endsWith('/execution')).length, 0);
    assert.equal(calls.some(url => url.startsWith('https://api.cloudflare.com/')), false);
  } finally {
    globalThis.fetch = original;
  }
});

test('deep diagnostics distinguish a Healthy tunnel from an unavailable origin', async () => {
  const original = globalThis.fetch;
  const calls: string[] = [];
  globalThis.fetch = async (input) => {
    const url = String(input);
    calls.push(url);
    if (url.endsWith('/connections')) return Response.json({ success: true, result: [{ conns: [{}] }] });
    if (url.startsWith('https://api.cloudflare.com/')) return Response.json({ success: true, result: { status: 'healthy' } });
    return new Response('origin unavailable', { status: 502 });
  };
  try {
    const response = await routeOwnerConnection(new Request('https://example.test/r/runner/connection?diagnostics=tunnel'), env, 'runner');
    const health = await response.json() as {
      state: string; layers: { tunnel: { state: string }; mcp: { state: string } };
      evidence: { mcp_http_status: number };
    };
    assert.equal(health.layers.tunnel.state, 'ready');
    assert.equal(health.layers.mcp.state, 'degraded');
    assert.notEqual(health.state, 'online');
    assert.equal(health.evidence.mcp_http_status, 502);
    assert.equal(calls.filter(url => url.startsWith('https://api.cloudflare.com/')).length, 2);
  } finally {
    globalThis.fetch = original;
  }
});

test('N ordinary MCP calls make exactly N Runner forwards preserving raw body, extensions and correlation', async () => {
  const original = globalThis.fetch;
  const calls: string[] = [];
  const payload = JSON.stringify({
    jsonrpc: '2.0', id: 'correlated-call', method: 'tools/call',
    params: { name: 'invoke', arguments: { lease: 'runner:00000000-0000-4000-8000-000000000001', tool: 'fixture', arguments: {} },
      _meta: { [REQUEST_META_KEYS[0]]: MCP_REVISION, [REQUEST_META_KEYS[1]]: {}, 'example.test/extension': { opaque: true } } },
  });
  const reply = '{"jsonrpc":"2.0","id":"correlated-call","result":{"_meta":{"extension":true}}}';
  const traceparent = '00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01';
  globalThis.fetch = async (input, options) => {
    calls.push(String(input));
    assert.equal(String(input), 'https://runner.example.test/r/runner');
    assert.equal(await new Response(options?.body).text(), payload);
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('traceparent'), traceparent);
    assert.equal(headers.get('tracestate'), 'vendor=opaque');
    assert.equal(headers.get('X-Request-Id'), 'request-fixture');
    assert.equal(headers.get('Mcp-Param-Extension'), 'opaque');
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('Authorization'), null);
    return new Response(reply, { headers: { 'Content-Type': 'application/json', 'X-Request-Id': 'request-fixture', 'Set-Cookie': 'provider=secret' } });
  };
  try {
    for (let i = 0; i < 3; i++) {
      const response = await routePublicMcp(new Request('https://example.test/', {
        method: 'POST', body: payload, headers: {
          'Content-Type': 'application/json', Accept: 'application/json, text/event-stream',
          'MCP-Protocol-Version': MCP_REVISION, 'Mcp-Method': 'tools/call', 'Mcp-Name': 'invoke',
          'Mcp-Param-Lease': 'runner:00000000-0000-4000-8000-000000000001', 'Mcp-Param-Extension': 'opaque',
          traceparent, tracestate: 'vendor=opaque', 'X-Request-Id': 'request-fixture', Authorization: 'Bearer owner-secret',
        },
      }), env);
      assert.equal(await response.text(), reply);
      assert.equal(response.headers.get('X-Request-Id'), 'request-fixture');
      assert.equal(response.headers.get('Set-Cookie'), null);
    }
    assert.equal(calls.length, 3);
  } finally {
    globalThis.fetch = original;
  }
});

test('Activity Edge evidence proves exact request and response byte continuity without exposing internal context', async () => {
  const original = globalThis.fetch;
  const payload = JSON.stringify({
    jsonrpc: '2.0', id: 'activity-call', method: 'tools/call',
    params: {
      name: 'invoke',
      arguments: { lease: 'runner:00000000-0000-4000-8000-000000000001', tool: 'fixture', arguments: {} },
      _meta: {
        [REQUEST_META_KEYS[0]]: MCP_REVISION,
        [REQUEST_META_KEYS[1]]: { tasks: {} },
        'io.modelcontextprotocol/clientInfo': { name: 'fixture-client', version: '1.0' },
        'openai/session': 'host-session-fixture',
      },
    },
  });
  const reply = '{"jsonrpc":"2.0","id":"activity-call","result":{"ok":true}}';
  const context = 'project=repo&session=11111111-1111-4111-8111-111111111111&correlation=22222222-2222-4222-8222-222222222222&request_id=%22activity-call%22';
  const encoder = new TextEncoder();
  const digest = async (value: string) => {
    const hash = await crypto.subtle.digest('SHA-256', encoder.encode(value));
    return [...new Uint8Array(hash)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
  };
  let forwards = 0;
  let receipts = 0;

  globalThis.fetch = async (input, options) => {
    const url = String(input);
    if (url === 'https://runner.example.test/r/runner') {
      forwards++;
      assert.equal(await new Response(options?.body).text(), payload);
      const headers = new Headers(options?.headers);
      const evidence = JSON.parse(headers.get('X-Developer-Activity-Edge') ?? '{}') as {
        received_at: number; forwarded_at: number; sha256: string; bytes: number;
      };
      assert.equal(evidence.sha256, await digest(payload));
      assert.equal(evidence.bytes, encoder.encode(payload).byteLength);
      assert.ok(evidence.received_at <= evidence.forwarded_at);
      return new Response(reply, {
        status: 200,
        headers: {
          'Content-Type': 'application/json',
          'X-Developer-Activity-Context': context,
        },
      });
    }
    if (url === 'https://runner.example.test/r/runner/activity/receipt') {
      receipts++;
      const headers = new Headers(options?.headers);
      assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
      assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
      const receipt = JSON.parse(String(options?.body)) as {
        context: string; sha256: string; bytes: number; status: number; returned_at: number;
      };
      assert.equal(receipt.context, context);
      assert.equal(receipt.sha256, await digest(reply));
      assert.equal(receipt.bytes, encoder.encode(reply).byteLength);
      assert.equal(receipt.status, 200);
      assert.equal(typeof receipt.returned_at, 'number');
      return Response.json({ recorded: true });
    }
    throw new Error(`unexpected fetch ${url}`);
  };

  try {
    const response = await routePublicMcp(new Request('https://example.test/', {
      method: 'POST',
      body: payload,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': MCP_REVISION,
        'Mcp-Method': 'tools/call',
        'Mcp-Name': 'invoke',
        'Mcp-Param-Lease': 'runner:00000000-0000-4000-8000-000000000001',
      },
    }), env);
    assert.equal(await response.text(), reply);
    assert.equal(response.headers.get('X-Developer-Activity-Context'), null);
    assert.equal(forwards, 1);
    assert.equal(receipts, 1);
  } finally {
    globalThis.fetch = original;
  }
});

test('self-routing Task IDs forward tasks/get to the owning Runner', async () => {
  const original = globalThis.fetch;
  const payload = JSON.stringify({
    jsonrpc: '2.0',
    id: 'task-get',
    method: 'tasks/get',
    params: {
      taskId: 'runner:runner:job:job-1',
      _meta: {
        [REQUEST_META_KEYS[0]]: MCP_REVISION,
        [REQUEST_META_KEYS[1]]: { tasks: {} },
      },
    },
  });
  let forwards = 0;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner');
    assert.equal(await new Response(options?.body).text(), payload);
    forwards++;
    return Response.json({
      jsonrpc: '2.0',
      id: 'task-get',
      result: {
        task: {
          taskId: 'runner:runner:job:job-1',
          status: 'working',
          createdAt: '2026-10-24T00:00:00.000Z',
          lastUpdatedAt: '2026-10-24T00:00:00.000Z',
        },
        status: 'working',
      },
    });
  };
  try {
    const response = await routePublicMcp(new Request('https://example.test/', {
      method: 'POST',
      body: payload,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': MCP_REVISION,
        'Mcp-Method': 'tasks/get',
        'Mcp-Name': 'runner:runner:job:job-1',
      },
    }), env);
    assert.equal(response.status, 200);
    assert.equal(forwards, 1);
  } finally {
    globalThis.fetch = original;
  }
});

test('self-routing Task IDs forward tasks/update and tasks/cancel to the owning Runner', async () => {
  const original = globalThis.fetch;
  let forwards = 0;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner');
    const forwarded = JSON.parse(await new Response(options?.body).text()) as {
      id: string;
      method: string;
      params: { taskId: string };
    };
    assert.match(forwarded.method, /^tasks\/(update|cancel)$/);
    assert.equal(forwarded.params.taskId, 'runner:runner:job:job-1');
    forwards++;
    return Response.json({ jsonrpc: '2.0', id: forwarded.id, result: {} });
  };
  try {
    for (const [method, extra] of [
      ['tasks/update', { inputResponses: {} }],
      ['tasks/cancel', {}],
    ] as const) {
      const payload = JSON.stringify({
        jsonrpc: '2.0',
        id: method,
        method,
        params: {
          taskId: 'runner:runner:job:job-1',
          ...extra,
          _meta: {
            [REQUEST_META_KEYS[0]]: MCP_REVISION,
            [REQUEST_META_KEYS[1]]: { tasks: {} },
          },
        },
      });
      const response = await routePublicMcp(new Request('https://example.test/', {
        method: 'POST',
        body: payload,
        headers: {
          'Content-Type': 'application/json',
          Accept: 'application/json, text/event-stream',
          'MCP-Protocol-Version': MCP_REVISION,
          'Mcp-Method': method,
          'Mcp-Name': 'runner:runner:job:job-1',
        },
      }), env);
      assert.equal(response.status, 200);
    }
    assert.equal(forwards, 2);
  } finally {
    globalThis.fetch = original;
  }
});

test('events/subscribe routes authenticated principal metadata to one Runner without bearer-token leakage', async () => {
  const original = globalThis.fetch;
  const payload = JSON.stringify({
    jsonrpc: '2.0',
    id: 'event-subscribe',
    method: 'events/subscribe',
    params: {
      name: 'operation.completed',
      arguments: { runner: 'runner', project: 'repo' },
      delivery: {
        mode: 'webhook',
        url: 'https://callback.example.test/events',
        secret: 'whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD',
      },
      _meta: {
        [REQUEST_META_KEYS[0]]: MCP_REVISION,
        [REQUEST_META_KEYS[1]]: { events: {} },
      },
    },
  });
  let forwards = 0;
  globalThis.fetch = async (input, options) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner/events');
    const headers = new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Id'), 'service-id');
    assert.equal(headers.get('CF-Access-Client-Secret'), 'service-secret');
    assert.equal(headers.get('Authorization'), null);
    assert.equal(headers.get('X-Developer-Event-Auth-Expires'), '1893456000');
    const principal = headers.get('X-Developer-Event-Principal');
    assert.match(principal ?? '', /^[0-9a-f]{64}$/);
    assert.notEqual(principal, 'owner-subject');
    const forwarded = JSON.parse(await new Response(options?.body).text()) as { method: string; params: Record<string, unknown> };
    assert.equal(forwarded.method, 'events/subscribe');
    const originalParams = (JSON.parse(payload) as { params: Record<string, unknown> }).params;
    assert.equal(forwarded.params.name, originalParams.name);
    assert.deepEqual(forwarded.params.arguments, originalParams.arguments);
    assert.deepEqual(forwarded.params.delivery, originalParams.delivery);
    forwards++;
    return Response.json({
      jsonrpc: '2.0',
      id: 'event-subscribe',
      result: {
        id: 'sub_fixture',
        refreshBefore: '2030-01-01T00:00:00Z',
        truncated: false,
      },
    });
  };

  try {
    const response = await routePublicMcp(new Request('https://example.test/', {
      method: 'POST',
      body: payload,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': MCP_REVISION,
        'Mcp-Method': 'events/subscribe',
        Authorization: 'Bearer must-not-forward',
      },
    }), env, {
      subject: 'owner-subject',
      expiresAt: 1893456000,
    });
    assert.equal(response.status, 200);
    assert.equal(forwards, 1);
    assert.equal((await response.json() as any).result.id, 'sub_fixture');
  } finally {
    globalThis.fetch = original;
  }
});

test('public task subscriptions route to the owning Runner and preserve the stream', async () => {
  const original = globalThis.fetch;
  const encoder = new TextEncoder();
  let streamController: ReadableStreamDefaultController<Uint8Array> | undefined;
  let forwards = 0;
  let receipts = 0;
  globalThis.fetch = async (input) => {
    const url = String(input);
    if (url.endsWith('/activity/receipt')) {
      receipts += 1;
      return Response.json({ recorded: true });
    }
    assert.equal(url, 'https://runner.example.test/r/runner');
    forwards += 1;
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        streamController = controller;
        controller.enqueue(encoder.encode('event: message\ndata: working\n\n'));
      },
    });
    return new Response(stream, {
      headers: {
        'Content-Type': 'text/event-stream',
        'X-Developer-Activity-Context': 'must-not-leak',
      },
    });
  };
  try {
    const payload = JSON.stringify({
      jsonrpc: '2.0',
      id: 'task-listen',
      method: 'subscriptions/listen',
      params: {
        notifications: {
          taskIds: ['runner:runner:job:job-1'],
        },
        _meta: {
          [REQUEST_META_KEYS[0]]: MCP_REVISION,
          [REQUEST_META_KEYS[1]]: { tasks: {} },
        },
      },
    });
    const responsePromise = routePublicMcp(new Request('https://example.test/', {
      method: 'POST',
      body: payload,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': MCP_REVISION,
        'Mcp-Method': 'subscriptions/listen',
        'Mcp-Param-Runner': 'runner',
      },
    }), env);
    const returnedBeforeClose = await Promise.race([
      responsePromise.then(() => true),
      new Promise<boolean>((resolve) => setTimeout(() => resolve(false), 75)),
    ]);
    assert.equal(returnedBeforeClose, true);
    const response = await responsePromise;
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('X-Developer-Activity-Context'), null);
    streamController?.enqueue(encoder.encode('event: message\ndata: terminal\n\n'));
    streamController?.close();
    const streamed = await response.text();
    assert.match(streamed, /working/);
    assert.match(streamed, /terminal/);
    assert.equal(forwards, 1);
    assert.equal(receipts, 0);
  } finally {
    globalThis.fetch = original;
  }
});

test('public task subscription routing is header-driven and never parses mixed taskIds', async () => {
  const original = globalThis.fetch;
  let forwards = 0;
  globalThis.fetch = async (input) => {
    assert.equal(String(input), 'https://runner.example.test/r/runner');
    forwards += 1;
    return Response.json({ error: 'HeaderMismatch' }, { status: 400 });
  };
  try {
    const payload = JSON.stringify({
      jsonrpc: '2.0',
      id: 'mixed-task-listen',
      method: 'subscriptions/listen',
      params: {
        notifications: {
          taskIds: [
            'runner:runner:job:job-1',
            'runner:other:job:job-2',
          ],
        },
        _meta: {
          [REQUEST_META_KEYS[0]]: MCP_REVISION,
          [REQUEST_META_KEYS[1]]: { tasks: {} },
        },
      },
    });
    const response = await routePublicMcp(new Request('https://example.test/', {
      method: 'POST',
      body: payload,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': MCP_REVISION,
        'Mcp-Method': 'subscriptions/listen',
        'Mcp-Param-Runner': 'runner',
      },
    }), env);
    assert.equal(response.status, 400);
    assert.equal((await response.json() as { error?: string }).error, 'HeaderMismatch');
    assert.equal(forwards, 1);
  } finally {
    globalThis.fetch = original;
  }
});


test('managed Runner subscriptions stream without Edge buffering or Activity receipt', async () => {
  const original = globalThis.fetch;
  const encoder = new TextEncoder();
  let streamController: ReadableStreamDefaultController<Uint8Array> | undefined;
  let forwards = 0;
  let receipts = 0;
  globalThis.fetch = async (input, options) => {
    const url = String(input);
    if (url.endsWith('/activity/receipt')) {
      receipts += 1;
      return Response.json({ recorded: true });
    }
    assert.equal(url, 'https://runner.example.test/r/runner');
    forwards += 1;
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        streamController = controller;
        controller.enqueue(encoder.encode('event: message\ndata: first\n\n'));
      },
    });
    return new Response(stream, {
      headers: {
        'Content-Type': 'text/event-stream',
        'X-Developer-Activity-Context': 'must-not-leak',
      },
    });
  };
  try {
    const payload = JSON.stringify({
      jsonrpc: '2.0',
      id: 'managed-listen',
      method: 'subscriptions/listen',
      params: {
        notifications: { tools: true },
        _meta: {
          [REQUEST_META_KEYS[0]]: MCP_REVISION,
          [REQUEST_META_KEYS[1]]: {},
        },
      },
    });
    const responsePromise = routeManagedRunnerMcp(new Request('https://example.test/r/runner', {
      method: 'POST',
      body: payload,
      headers: {
        'Content-Type': 'application/json',
        Accept: 'application/json, text/event-stream',
        'MCP-Protocol-Version': MCP_REVISION,
        'Mcp-Method': 'subscriptions/listen',
      },
    }), env, 'runner');
    const returnedBeforeClose = await Promise.race([
      responsePromise.then(() => true),
      new Promise<boolean>((resolve) => setTimeout(() => resolve(false), 75)),
    ]);
    assert.equal(returnedBeforeClose, true);
    const response = await responsePromise;
    assert.equal(response.headers.get('X-Developer-Activity-Context'), null);
    streamController?.enqueue(encoder.encode('event: message\ndata: terminal\n\n'));
    streamController?.close();
    assert.match(await response.text(), /terminal/);
    assert.equal(forwards, 1);
    assert.equal(receipts, 0);
  } finally {
    globalThis.fetch = original;
  }
});
