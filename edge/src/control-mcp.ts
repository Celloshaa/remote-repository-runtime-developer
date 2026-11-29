import { Client, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import { Server, createMcpHandler, type ListToolsResult } from '@modelcontextprotocol/server';
import { z } from 'zod';

import {
  CONTRACT_HEADER,
  CONTRACT_SHA256,
  EDGE_PUBLIC_TOOLS,
  MCP_EVENT_DEFINITIONS,
  MCP_REVISION,
  RELEASE_VERSION,
  SERVER_DISCOVER_RESULT,
  SERVER_INFO,
  type ManageRunnersOutputRunnerDiagnosis,
} from './contract';
import { verifyRunnerContract } from './contract-generation';
import {
  isSlug,
  runnerMappings,
  runnerOrigin,
  runnerTransportHeaders,
  type RunnerEnvironment,
} from './runners';
import {
  recentLogs,
  recoveryCommands,
  tunnelState,
  type ObservabilityEnvironment,
} from './observability';

const EVENT_PRINCIPAL_HEADER = 'X-Developer-Event-Principal';
const EVENT_AUTH_EXPIRES_HEADER = 'X-Developer-Event-Auth-Expires';

export interface ControlEnvironment extends RunnerEnvironment, ObservabilityEnvironment {
  PUBLIC_ORIGIN: string;
  CF_VERSION_METADATA?: { id: string };
  RUNNER_ACCESS_CLIENT_ID: string;
  RUNNER_ACCESS_CLIENT_SECRET: string;
}

export interface ControlAuthContext {
  subject: string;
  expiresAt?: number;
}

export interface RunnerProbe {
  ok: boolean;
  http_status: number | null;
  cause: string | null;
}

type FailureLayer = 'none' | 'transport' | 'runner_process';

function textContent(value: unknown): Array<{ type: 'text'; text: string }> {
  return [{ type: 'text', text: JSON.stringify(value) }];
}

function runnerMemoryReview(runner: string) {
  const text = `Runner Memory review [${runner}]: Did this call reveal or revise a verified stable machine-specific fact or procedure that would prevent future rediscovery or trial-and-error? If yes, search runner_memory on this Runner for an existing record, then record-or-update it. If no, do nothing.`;
  return {
    text,
    meta: {
      runner,
      scope: 'runner_only',
      question: 'Did this call reveal or revise a verified stable machine-specific fact or procedure that would prevent future rediscovery or trial-and-error?',
      action: 'If yes, search runner_memory on this Runner for an existing record, then record-or-update it. If no, do nothing.',
      record_only: 'verified stable machine-specific facts/procedures; never transient output, noise, credentials or secrets',
    },
  };
}

function toolSuccess(value: Record<string, unknown>, runner?: string) {
  const review = runner ? runnerMemoryReview(runner) : null;
  return {
    content: review ? [{ type: 'text' as const, text: review.text }] : [],
    structuredContent: value,
    ...(review ? { _meta: { 'developer/runnerMemoryReview': review.meta } } : {}),
  };
}

function toolFailure(code: string, message: string, details: Record<string, unknown> = {}, runner?: string) {
  const structuredContent = { code, message, ...details };
  const review = runner ? runnerMemoryReview(runner) : null;
  return {
    isError: true,
    content: review
      ? [...textContent(structuredContent), { type: 'text' as const, text: review.text }]
      : textContent(structuredContent),
    structuredContent,
    ...(review ? { _meta: { 'developer/runnerMemoryReview': review.meta } } : {}),
  };
}

function positiveInteger(value: unknown): number | null | undefined {
  if (value === undefined) return undefined;
  return typeof value === 'number' && Number.isSafeInteger(value) && value > 0
    ? value
    : null;
}

async function sha256Hex(value: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(value));
  return [...new Uint8Array(digest)]
    .map((byte) => byte.toString(16).padStart(2, '0'))
    .join('');
}

export async function probeRunner(
  env: ControlEnvironment,
  slug: string,
): Promise<RunnerProbe> {
  const origin = runnerOrigin(env, slug);
  if (origin === null) {
    return { ok: false, http_status: null, cause: 'Runner mapping is absent' };
  }

  const client = new Client(
    { name: 'repository-runtime-edge-diagnostics', version: RELEASE_VERSION },
    {
      versionNegotiation: {
        mode: { pin: MCP_REVISION },
        probe: { timeoutMs: 8_000, maxRetries: 0 },
      },
    },
  );
  const transport = new StreamableHTTPClientTransport(new URL(`${origin}/r/${slug}`), {
    requestInit: {
      headers: {
        ...runnerTransportHeaders(env, slug),
      },
      redirect: 'manual',
    },
  });

  try {
    await verifyRunnerContract(env, slug);
    await client.connect(transport);
    const discovery = client.getDiscoverResult() ?? await client.discover();
    const supported = Array.isArray(discovery.supportedVersions)
      ? discovery.supportedVersions
      : [];
    if (!supported.includes(MCP_REVISION)) {
      return {
        ok: false,
        http_status: 200,
        cause: `Runner server/discover does not advertise MCP ${MCP_REVISION}`,
      };
    }
    return { ok: true, http_status: 200, cause: null };
  } catch (error) {
    const status = typeof error === 'object'
      && error !== null
      && 'status' in error
      && typeof (error as { status?: unknown }).status === 'number'
      ? (error as { status: number }).status
      : null;
    return {
      ok: false,
      http_status: status,
      cause: error instanceof Error ? error.message : String(error),
    };
  } finally {
    try {
      await client.close();
    } catch {
      // A diagnostic close failure does not replace the protocol-health result.
    }
  }
}

async function restartRunner(env: ControlEnvironment, slug: string) {
  const origin = runnerOrigin(env, slug);
  if (origin === null) throw new Error('Runner mapping is absent');
  const client = new Client(
    { name: 'repository-runtime-edge-control', version: RELEASE_VERSION },
    { versionNegotiation: { mode: { pin: MCP_REVISION }, probe: { timeoutMs: 8_000, maxRetries: 0 } } },
  );
  const transport = new StreamableHTTPClientTransport(new URL(`${origin}/r/${slug}`), {
    requestInit: {
      headers: {
        [CONTRACT_HEADER]: CONTRACT_SHA256,
        ...runnerTransportHeaders(env, slug),
      },
      redirect: 'manual',
    },
  });
  try {
    await verifyRunnerContract(env, slug);
    await client.connect(transport);
    return await client.callTool({ name: 'manage_runners', arguments: { action: 'restart_runner', runner: slug } });
  } finally {
    try { await client.close(); } catch { /* restart may close the Runner after its response is delivered */ }
  }
}

function failureLayer(connections: unknown[], probe: RunnerProbe): FailureLayer {
  if (connections.length === 0 || probe.http_status === 403) return 'transport';
  if (!probe.ok) return 'runner_process';
  return 'none';
}

function diagnosisSummary(layer: FailureLayer, probe: RunnerProbe): string {
  if (layer === 'transport') {
    return probe.http_status === 403
      ? 'Cloudflare transport is present, but downstream Access rejected the authenticated MCP probe.'
      : 'Cloudflare reports no active Tunnel connection for this Runner.';
  }
  if (layer === 'runner_process') {
    return `Cloudflare transport is active, but the Runner MCP path is unhealthy${probe.http_status === null ? '' : ` (HTTP ${probe.http_status})`}.`;
  }
  return 'Runner protocol health and Cloudflare transport are healthy.';
}

async function manageRunners(env: ControlEnvironment, args: Record<string, unknown>) {
  const keys = Object.keys(args).sort().join(',');
  if (args.action === 'list' && keys === 'action') {
    try {
      return toolSuccess({
        runners: runnerMappings(env).map(({ slug, origin }) => {
          const endpoint = new URL(env.PUBLIC_ORIGIN);
          endpoint.searchParams.set('runner', slug);
          return { slug, origin, mcp_url: endpoint.href };
        }),
      });
    } catch (error) {
      return toolFailure(
        'InternalError',
        'Runner inventory could not be resolved',
        { source: 'edge.runners', cause: error instanceof Error ? error.message : String(error) },
      );
    }
  }

  if (args.action === 'restart_runner' && keys === 'action,runner' && isSlug(args.runner)) {
    const runner = runnerMappings(env).find(({ slug }) => slug === args.runner);
    if (!runner) {
      return toolFailure('RunnerNotRegistered', 'requested Runner is not registered', { runner: args.runner });
    }
    try {
      return await restartRunner(env, runner.slug);
    } catch (error) {
      return toolFailure(
        'RunnerRestartFailed',
        error instanceof Error ? error.message : 'Runner restart request failed',
        { runner: runner.slug },
        runner.slug,
      );
    }
  }

  if (args.action === 'diagnose_runner' && keys === 'action,runner' && isSlug(args.runner)) {
    const runner = runnerMappings(env).find(({ slug }) => slug === args.runner);
    if (!runner) {
      return toolFailure(
        'RunnerNotRegistered',
        'requested Runner is not registered',
        { runner: args.runner },
      );
    }

    try {
      if (runner.transport === 'server') {
        const probe = await probeRunner(env, runner.slug);
        return toolSuccess({
          kind: 'runner_diagnosis', runner: runner.slug,
          summary: probe.ok ? 'Direct HTTPS MCP is ready.' : (probe.cause ?? 'Direct HTTPS MCP is unavailable.'),
          reachable: probe.ok, failure_layer: probe.ok ? null : 'transport', probe,
          tunnel: {applicable: false, transport: 'server'}, connections: [], recovery_commands: [],
        }, runner.slug);
      }
      const [state, probe] = await Promise.all([
        tunnelState(env, runner),
        probeRunner(env, runner.slug),
      ]);
      const layer = failureLayer(state.connections, probe);
      const output: ManageRunnersOutputRunnerDiagnosis = {
        kind: 'runner_diagnosis',
        runner: runner.slug,
        summary: diagnosisSummary(layer, probe),
        reachable: probe.ok,
        failure_layer: layer,
        probe,
        tunnel: state.tunnel,
        connections: state.connections,
        recovery_commands: recoveryCommands(runner.slug),
      };
      return toolSuccess(output as unknown as Record<string, unknown>, runner.slug);
    } catch (error) {
      return toolFailure(
        'ObservabilityUnavailable',
        'Cloudflare Runner diagnostics could not be read from the Edge',
        {
          source: 'edge.cloudflare_observability',
          cause: error instanceof Error ? error.message : String(error),
          runner: runner.slug,
        },
        runner.slug,
      );
    }
  }

  return toolFailure('InvalidConfig', 'manage_runners arguments are invalid');
}

async function getLogs(env: ControlEnvironment, args: Record<string, unknown>) {
  const slug = typeof args.runner === 'string' ? args.runner : null;
  const lookbackMs = positiveInteger(args.lookback_ms);
  const limit = positiveInteger(args.limit);
  if (
    slug === null
    || !isSlug(slug)
    || lookbackMs === null
    || limit === null
    || Object.keys(args).some((key) => !['runner', 'lookback_ms', 'limit'].includes(key))
  ) {
    return toolFailure(
      'InvalidConfig',
      'get_logs requires a registered runner; lookback_ms and limit must be positive integers when supplied',
    );
  }

  const runner = runnerMappings(env).find((entry) => entry.slug === slug);
  if (!runner) {
    return toolFailure(
      'RunnerNotRegistered',
      'requested Runner is not registered',
      { runner: slug },
    );
  }

  try {
    const logs = await recentLogs(env, runner, { lookbackMs, limit });
    return toolSuccess(logs as unknown as Record<string, unknown>, runner.slug);
  } catch (error) {
    return toolFailure(
      'ObservabilityUnavailable',
      'Cloudflare observability could not be read from the Edge',
      {
        source: 'edge.cloudflare_observability',
        cause: error instanceof Error ? error.message : String(error),
        runner: slug,
      },
      runner.slug,
    );
  }
}

async function forwardEvent(
  env: ControlEnvironment,
  auth: ControlAuthContext | undefined,
  method: 'events/subscribe' | 'events/unsubscribe',
  params: Record<string, unknown>,
): Promise<Record<string, unknown>> {
  const args = params.arguments;
  const slug = typeof args === 'object'
    && args !== null
    && !Array.isArray(args)
    && isSlug((args as Record<string, unknown>).runner)
    ? String((args as Record<string, unknown>).runner)
    : null;
  if (slug === null || runnerOrigin(env, slug) === null) {
    throw new Error('event arguments require a registered runner');
  }
  if (!auth || auth.subject.length === 0 || auth.expiresAt === undefined) {
    throw new Error('authenticated event principal is unavailable');
  }

  const origin = runnerOrigin(env, slug);
  if (origin === null) throw new Error('Runner is not registered');
  const principal = await sha256Hex(auth.subject);
  const headers = new Headers({
    'Content-Type': 'application/json',
    ...runnerTransportHeaders(env, slug),
    [EVENT_PRINCIPAL_HEADER]: principal,
    [EVENT_AUTH_EXPIRES_HEADER]: String(Math.floor(auth.expiresAt)),
  });
  const response = await fetch(`${origin}/r/${slug}/events`, {
    method: 'POST',
    headers,
    body: JSON.stringify({
      jsonrpc: '2.0',
      id: 'edge-control',
      method,
      params,
    }),
    redirect: 'error',
  });
  const body = await response.json() as {
    result?: unknown;
    error?: { message?: unknown };
  };
  if (!response.ok || body.error) {
    throw new Error(
      typeof body.error?.message === 'string'
        ? body.error.message
        : `Runner event adapter failed with HTTP ${response.status}`,
    );
  }
  return body.result !== null && typeof body.result === 'object' && !Array.isArray(body.result)
    ? body.result as Record<string, unknown>
    : {};
}

function createControlServer(
  env: ControlEnvironment,
  auth: ControlAuthContext | undefined,
): Server {
  const server = new Server(
    SERVER_INFO,
    {
      capabilities: { ...SERVER_DISCOVER_RESULT.capabilities,
        extensions: { ...SERVER_DISCOVER_RESULT.capabilities.extensions,
          'ir.7x0.developer/contractGeneration': {
            ...SERVER_DISCOVER_RESULT.capabilities.extensions['ir.7x0.developer/contractGeneration'],
            ...(env.CF_VERSION_METADATA ? { build_id: env.CF_VERSION_METADATA.id } : {}),
          },
        },
      },
      instructions: 'Use select_runner with a registered machine name to change the owner default for future work. Open a repository or workspace, then use its lease for subsequent operations. Existing leases retain their original Runner. After a restart or lease loss, diagnose the same Runner and reopen the same repository and conversation to obtain a fresh lease. For a timed-out update, inspect the active release and existing updater result before retrying. Reconnect never authorizes another deployment.',
    },
  );

  server.setRequestHandler('tools/list', async () => ({
    tools: EDGE_PUBLIC_TOOLS as unknown as ListToolsResult['tools'],
  }));

  server.setRequestHandler('tools/call', async (request) => {
    const args = request.params.arguments;
    const input = args !== null && typeof args === 'object' && !Array.isArray(args)
      ? args as Record<string, unknown>
      : {};
    switch (request.params.name) {
      case 'manage_runners':
        return manageRunners(env, input);
      case 'get_logs':
        return getLogs(env, input);
      default:
        return toolFailure(
          'ToolNotFound',
          'Runner-bound tools are executed only by the selected Runner',
          { tool: request.params.name },
        );
    }
  });

  const emptyParams = z.object({}).catchall(z.unknown());
  server.setRequestHandler(
    'events/list',
    { params: emptyParams, result: z.object({ events: z.array(z.unknown()) }) },
    async () => ({ events: [...MCP_EVENT_DEFINITIONS] }),
  );
  server.setRequestHandler(
    'events/subscribe',
    { params: emptyParams, result: emptyParams },
    async (params) => forwardEvent(env, auth, 'events/subscribe', params),
  );
  server.setRequestHandler(
    'events/unsubscribe',
    { params: emptyParams, result: emptyParams },
    async (params) => forwardEvent(env, auth, 'events/unsubscribe', params),
  );

  return server;
}


export async function routeControlMcp(
  request: Request,
  env: ControlEnvironment,
  auth?: ControlAuthContext,
): Promise<Response> {
  const handler = createMcpHandler(
    () => createControlServer(env, auth),
    {
      legacy: 'reject',
      maxRequestBodySize: 1024 * 1024,
    },
  );
  return handler.fetch(request);
}
