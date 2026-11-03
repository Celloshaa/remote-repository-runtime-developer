// Stateless Edge routing. RUNNERS is setup-owned deployment inventory; no
// global active Runner, database, Durable Object, retry route, or fallback exists.

import {
  HEADER_ACCEPT,
  HEADER_CONTENT_TYPE,
  HEADER_MCP_METHOD,
  HEADER_MCP_NAME,
  HEADER_MCP_PARAM_LEASE,
  HEADER_MCP_PROTOCOL_VERSION,
  EDGE_PUBLIC_TOOL_ORDER,
  MCP_REVISION,
  MCP_EVENT_DEFINITIONS,
  PUBLIC_TOOL_ORDER,
  REQUEST_META_KEYS,
} from './contract';
import type {
  EdgePublicToolName,
  ManageRunnersOutputRunnerDiagnosis,
  PublicToolName,
  TransportErrorName,
} from './contract';
import {
  isSlug,
  runnerMappings,
  runnerOrigin,
  type RunnerEnvironment,
} from './runners';
import {
  recentLogs,
  recoveryCommands,
  tunnelState,
  type ObservabilityEnvironment,
} from './observability';
import {
  DISCOVER_METHOD,
  TOOLS_CALL_METHOD,
  TOOLS_LIST_METHOD,
  discoverResponse,
  parseBody,
  decodedHeader,
  malformedBodyError,
  parseRunnerDiscoverProbe,
  structuredToolResponse,
  toolErrorResponse,
  toolsListResponse,
  transportError,
  validateEnvelope,
} from './mcp-static';
import type { EnvelopeError } from './mcp-static';
import { deriveConnectionHealth } from './connection-health';

const MANAGE_RUNNERS_TOOL: EdgePublicToolName = 'manage_runners';
const GET_LOGS_TOOL: EdgePublicToolName = 'get_logs';
const ACTIVITY_EDGE_HEADER = 'x-developer-activity-edge';
const ACTIVITY_CONTEXT_HEADER = 'x-developer-activity-context';

async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}
const PRE_LEASE_TOOLS: readonly PublicToolName[] = ['manage_projects', 'manage_workspaces', 'open_repository', 'open_ephemeral_workspace'];
const LEASE_TOOLS: readonly PublicToolName[] = ['invoke', 'close_repository'];
const TASK_METHODS = ['tasks/get', 'tasks/update', 'tasks/cancel'] as const;
const TASK_SUBSCRIPTION_METHOD = 'subscriptions/listen';
const EVENTS_LIST_METHOD = 'events/list';
const EVENTS_SUBSCRIBE_METHOD = 'events/subscribe';
const EVENTS_UNSUBSCRIBE_METHOD = 'events/unsubscribe';
const EVENT_PRINCIPAL_HEADER = 'X-Developer-Event-Principal';
const EVENT_AUTH_EXPIRES_HEADER = 'X-Developer-Event-Auth-Expires';

export interface PublicMcpAuthContext {
  subject: string;
  expiresAt?: number;
}

export interface RoutingEnvironment extends RunnerEnvironment, ObservabilityEnvironment {
  RUNNER_ACCESS_CLIENT_ID: string;
  RUNNER_ACCESS_CLIENT_SECRET: string;
}

function isPublicTool(name: string | null): name is PublicToolName {
  return name !== null && (PUBLIC_TOOL_ORDER as readonly string[]).includes(name);
}

function isEdgePublicTool(name: string | null): name is EdgePublicToolName {
  return name !== null && (EDGE_PUBLIC_TOOL_ORDER as readonly string[]).includes(name);
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function acceptsRequiredMedia(request: Request): boolean {
  const accept = request.headers.get(HEADER_ACCEPT) ?? '';
  return accept.includes('application/json') && accept.includes('text/event-stream');
}

export function validateRoutingHeaders(request: Request): TransportErrorName | null {
  const version = request.headers.get(HEADER_MCP_PROTOCOL_VERSION);
  if (version === null) return 'HeaderMismatch';
  if (version !== MCP_REVISION) return 'UnsupportedProtocolVersion';
  if (request.headers.get(HEADER_CONTENT_TYPE)?.split(';')[0].trim() !== 'application/json') {
    return 'HeaderMismatch';
  }
  if (!acceptsRequiredMedia(request)) return 'HeaderMismatch';

  const method = request.headers.get(HEADER_MCP_METHOD);
  if (method === null) return 'HeaderMismatch';
  if (method !== TOOLS_CALL_METHOD) return null;

  const name = decodedHeader(request.headers.get(HEADER_MCP_NAME));
  if (name === null) return 'HeaderMismatch';
  if (
    isPublicTool(name) &&
    LEASE_TOOLS.includes(name) &&
    request.headers.get(HEADER_MCP_PARAM_LEASE) === null
  ) {
    return 'HeaderMismatch';
  }
  return null;
}

export function leaseSlug(lease: string | null): string | null {
  if (lease === null) return null;
  const separator = lease.indexOf('.');
  if (separator <= 0) return null;
  const slug = lease.slice(0, separator);
  return isSlug(slug) ? slug : null;
}

function taskRunnerSlug(taskId: unknown): string | null {
  if (typeof taskId !== 'string' || !taskId.startsWith('runner:')) return null;
  const routed = taskId.slice('runner:'.length);
  const separator = routed.indexOf(':');
  if (separator <= 0) return null;
  const slug = routed.slice(0, separator);
  return isSlug(slug) ? slug : null;
}

function routedTaskRunner(body: string, method: string): string | null {
  const parsed = parseBody(body);
  const params = parsed && isObject(parsed.params) ? parsed.params : null;
  if (params === null) return null;

  if ((TASK_METHODS as readonly string[]).includes(method)) {
    return taskRunnerSlug(params.taskId);
  }
  if (method !== TASK_SUBSCRIPTION_METHOD) return null;

  const notifications = isObject(params.notifications) ? params.notifications : null;
  const taskIds = notifications && Array.isArray(notifications.taskIds)
    ? notifications.taskIds
    : null;
  if (!taskIds || taskIds.length === 0) return null;
  const slugs = taskIds.map(taskRunnerSlug);
  if (slugs.some((slug) => slug === null)) return null;
  const first = slugs[0];
  return slugs.every((slug) => slug === first) ? first : null;
}


async function forward(
  request: Request,
  slug: string,
  env: RoutingEnvironment,
  body: string,
): Promise<Response> {
  const receivedAt = Date.now();
  const headers = new Headers();
  for (const header of [
    HEADER_MCP_PROTOCOL_VERSION,
    HEADER_MCP_METHOD,
    HEADER_MCP_NAME,
    HEADER_MCP_PARAM_LEASE,
    HEADER_CONTENT_TYPE,
    HEADER_ACCEPT,
    'Origin',
    'traceparent',
    'tracestate',
    'X-Request-Id',
  ]) {
    const value = request.headers.get(header);
    if (value !== null) headers.set(header, value);
  }
  // Preserve extension parameter headers even when Edge does not recognize them.
  for (const [name, value] of request.headers) {
    if (name.toLowerCase().startsWith('mcp-param-')) headers.set(name, value);
  }
  headers.set('CF-Access-Client-Id', env.RUNNER_ACCESS_CLIENT_ID);
  headers.set('CF-Access-Client-Secret', env.RUNNER_ACCESS_CLIENT_SECRET);

  const requestBytes = new TextEncoder().encode(body);
  const requestSha256 = await sha256Hex(requestBytes);
  headers.set(ACTIVITY_EDGE_HEADER, JSON.stringify({
    received_at: receivedAt,
    forwarded_at: Date.now(),
    sha256: requestSha256,
    bytes: requestBytes.byteLength,
  }));

  console.log({
    mcp_method: request.headers.get(HEADER_MCP_METHOD),
    mcp_name: decodedHeader(request.headers.get(HEADER_MCP_NAME)),
    runner_slug: slug,
  });

  const origin = runnerOrigin(env, slug);
  if (origin === null) throw new Error(`Runner mapping for ${slug} is absent`);
  const downstream = await fetch(`${origin}/r/${slug}`, {
    method: 'POST',
    headers,
    body,
  });
  const responseHeaders = new Headers(downstream.headers);
  const activityContext = responseHeaders.get(ACTIVITY_CONTEXT_HEADER);
  responseHeaders.delete(ACTIVITY_CONTEXT_HEADER);
  responseHeaders.delete('Set-Cookie');

  let subscriptionListen = false;
  try {
    subscriptionListen = (JSON.parse(body) as { method?: unknown }).method === 'subscriptions/listen';
  } catch {
    subscriptionListen = false;
  }
  if (subscriptionListen) {
    return new Response(downstream.body, {
      status: downstream.status,
      statusText: downstream.statusText,
      headers: responseHeaders,
    });
  }

  const responseBytes = new Uint8Array(await downstream.arrayBuffer());
  if (activityContext !== null) {
    try {
      const receiptHeaders = new Headers({
        'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
        'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
        'Content-Type': 'application/json',
      });
      await fetch(`${origin}/r/${slug}/activity/receipt`, {
        method: 'POST',
        headers: receiptHeaders,
        body: JSON.stringify({
          context: activityContext,
          sha256: await sha256Hex(responseBytes),
          bytes: responseBytes.byteLength,
          status: downstream.status,
          returned_at: Date.now(),
        }),
      });
    } catch {
      // Activity is fail-open; delivery of the actual MCP response remains authoritative.
    }
  }
  return new Response(responseBytes, {
    status: downstream.status,
    statusText: downstream.statusText,
    headers: responseHeaders,
  });
}

async function envelope(
  request: Request,
  body: string,
): Promise<{ id: unknown } | { error: EnvelopeError; id: unknown }> {
  const parsed = parseBody(body);
  if (!parsed) return { error: malformedBodyError(body), id: undefined };
  const failure = validateEnvelope(parsed, request);
  return failure ? { error: failure, id: parsed.id } : { id: parsed.id };
}

function runnerUnreachable(
  id: unknown,
  slug: string,
  details: Record<string, unknown>,
): Response {
  return toolErrorResponse(
    'RunnerUnreachable',
    'Runner cannot be reached. Call manage_runners with action diagnose_runner.',
    id,
    {
      ...details,
      classification: 'transport_down',
      runner: slug,
      next_action: {
        tool: 'manage_runners',
        arguments: { action: 'diagnose_runner', runner: slug },
      },
    },
  );
}

async function forwardToRunner(
  request: Request,
  env: RoutingEnvironment,
  slug: string | null,
  body: string,
): Promise<Response> {
  if (slug === null || runnerOrigin(env, slug) === null) {
    const checked = await envelope(request, body);
    if ('error' in checked) return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
    return toolErrorResponse(
      'LeaseInvalid',
      'lease is missing, malformed, or names an unknown Runner',
      checked.id,
    );
  }

  try {
    const downstream = await forward(request, slug, env, body);
    if (downstream.status >= 500) {
      const checked = await envelope(request, body);
      if ('error' in checked) return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
      return runnerUnreachable(checked.id, slug, {
        source: 'edge.downstream_http',
        http_status: downstream.status,
      });
    }
    return downstream;
  } catch (error) {
    const checked = await envelope(request, body);
    if ('error' in checked) return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
    return runnerUnreachable(checked.id, slug, {
      source: 'edge.downstream_fetch',
      cause: error instanceof Error ? error.message : String(error),
    });
  }
}

type ExplicitRunnerRequest =
  | { ok: true; id: unknown; runner: string; body: string }
  | { ok: false; response: Response };

function explicitRunnerRequest(
  request: Request,
  env: RoutingEnvironment,
  body: string,
): ExplicitRunnerRequest {
  const parsed = parseBody(body);
  if (!parsed) return { ok: false, response: transportError(malformedBodyError(body)) };
  const failure = validateEnvelope(parsed, request);
  if (failure) return { ok: false, response: transportError(failure, parsed.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION)) };

  const params = isObject(parsed.params) ? parsed.params : null;
  const args = params && isObject(params.arguments) ? params.arguments : null;
  if (!args || !isSlug(args.runner)) {
    return {
      ok: false,
      response: toolErrorResponse(
        'InvalidConfig',
        'runner is required on the public Edge for repository opening and project management',
        parsed.id,
      ),
    };
  }

  let registered: boolean;
  try {
    registered = runnerMappings(env).some(({ slug }) => slug === args.runner);
  } catch (error) {
    return {
      ok: false,
      response: toolErrorResponse(
        'InternalError',
        'Runner inventory could not be resolved',
        parsed.id,
        { source: 'edge.runners', cause: error instanceof Error ? error.message : String(error) },
      ),
    };
  }
  if (!registered) {
    return {
      ok: false,
      response: toolErrorResponse(
        'RunnerNotRegistered',
        'requested Runner is not registered',
        parsed.id,
        { runner: args.runner },
      ),
    };
  }

  const forwardedArgs = { ...args };
  const runner = forwardedArgs.runner as string;
  delete forwardedArgs.runner;
  const forwarded = {
    ...parsed,
    params: {
      ...params,
      arguments: forwardedArgs,
    },
  };
  return { ok: true, id: parsed.id, runner, body: JSON.stringify(forwarded) };
}

export interface RunnerProbe {
  ok: boolean;
  http_status: number | null;
  cause: string | null;
}

type FailureLayer = 'none' | 'transport' | 'runner_process';

async function probeRunner(
  env: RoutingEnvironment,
  slug: string,
): Promise<RunnerProbe> {
  const origin = runnerOrigin(env, slug);
  if (origin === null) {
    return { ok: false, http_status: null, cause: 'Runner mapping is absent' };
  }
  const [protocolVersionKey, clientCapabilitiesKey] = REQUEST_META_KEYS;
  const body = JSON.stringify({
    jsonrpc: '2.0',
    id: 'edge-diagnose-runner',
    method: DISCOVER_METHOD,
    params: {
      _meta: {
        [protocolVersionKey]: MCP_REVISION,
        [clientCapabilitiesKey]: {},
      },
    },
  });
  const headers = new Headers({
    [HEADER_MCP_PROTOCOL_VERSION]: MCP_REVISION,
    [HEADER_MCP_METHOD]: DISCOVER_METHOD,
    [HEADER_CONTENT_TYPE]: 'application/json',
    [HEADER_ACCEPT]: 'application/json, text/event-stream',
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });

  try {
    const response = await fetch(`${origin}/r/${slug}`, { method: 'POST', headers, body });
    const status = response.status;
    const text = await response.text();
    if (status !== 200) {
      return { ok: false, http_status: status, cause: `HTTP ${status}` };
    }
    const { supportedVersions, cause } = parseRunnerDiscoverProbe(text);
    if (cause !== null || supportedVersions === null) {
      return { ok: false, http_status: status, cause };
    }
    if (!supportedVersions.includes(MCP_REVISION)) {
      return {
        ok: false,
        http_status: status,
        cause: `Runner server/discover does not advertise MCP ${MCP_REVISION}`,
      };
    }
    return { ok: true, http_status: status, cause: null };
  } catch (error) {
    return {
      ok: false,
      http_status: null,
      cause: error instanceof Error ? error.message : String(error),
    };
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

async function probeExecutionEnvironment(
  env: RoutingEnvironment,
  slug: string,
): Promise<Array<{
  project?: unknown;
  effective_target?: unknown;
  readiness?: unknown;
  readiness_message?: unknown;
}>> {
  const origin = runnerOrigin(env, slug);
  if (origin === null) return [];
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const response = await fetch(`${origin}/r/${slug}/execution`, {
    method: 'GET',
    headers,
    redirect: 'manual',
  });
  if (!response.ok || !response.headers.get('Content-Type')?.includes('application/json')) {
    return [];
  }
  const body = await response.json() as unknown;
  if (!isObject(body) || !Array.isArray(body.projects)) return [];
  return body.projects.filter(isObject);
}

export async function routeMachineConnection(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  if (request.method !== 'GET') {
    return new Response(null, { status: 405, headers: { Allow: 'GET' } });
  }
  if (request.headers.get('Authorization') !== `Bearer ${env.CLOUDFLARE_API_TOKEN}`) {
    return Response.json({ error: 'Forbidden' }, { status: 403 });
  }
  return routeOwnerConnection(request, env, slug, true);
}

export async function routeOwnerConnection(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
  canReconnectTunnel = false,
): Promise<Response> {
  const runner = runnerMappings(env).find((entry) => entry.slug === slug);
  if (!runner) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });

  // Routine owner refreshes use the actual end-to-end path. Cloudflare control-plane
  // reads are reserved for an explicit deep diagnostic, never ordinary navigation.
  const deepDiagnostics = new URL(request.url).searchParams.get('diagnostics') === 'tunnel';
  const [tunnelResult, probeResult, executionResult] = await Promise.allSettled([
    deepDiagnostics ? tunnelState(env, runner) : Promise.resolve(null),
    probeRunner(env, slug),
    probeExecutionEnvironment(env, slug),
  ]);

  const tunnel = tunnelResult.status === 'fulfilled' ? tunnelResult.value : null;
  const probe: RunnerProbe = probeResult.status === 'fulfilled'
    ? probeResult.value
    : {
        ok: false,
        http_status: null,
        cause: probeResult.reason instanceof Error
          ? probeResult.reason.message
          : 'End-to-end MCP probe failed',
      };
  const executionProjects = executionResult.status === 'fulfilled'
    ? executionResult.value
    : [];
  const tunnelStatus = typeof tunnel?.tunnel['status'] === 'string'
    ? tunnel.tunnel['status']
    : undefined;
  const tunnelWasActive = typeof tunnel?.tunnel['conns_active_at'] === 'string'
    && tunnel.tunnel['conns_active_at'] !== '';

  const health = deriveConnectionHealth({
    runner: slug,
    remoteConfigured: true,
    canReconnectTunnel,
    observabilityReady: tunnel !== null,
    tunnelStatus,
    tunnelConnections: tunnel?.connections.length,
    tunnelWasActive,
    mcpOk: probe.ok,
    mcpHttpStatus: probe.http_status,
    mcpCause: probe.cause,
    executionProjects,
  });
  return Response.json(health, {
    headers: { 'Cache-Control': 'no-store' },
  });
}

async function handleEdgeGetLogs(
  request: Request,
  env: RoutingEnvironment,
  body: string,
  slug: string,
): Promise<Response> {
  const parsed = parseBody(body);
  if (!parsed) return transportError(malformedBodyError(body));
  const failure = validateEnvelope(parsed, request);
  if (failure) return transportError(failure, parsed.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));

  const params = isObject(parsed.params) ? parsed.params : null;
  const args = params && isObject(params.arguments) ? params.arguments : {};
  const positiveInteger = (value: unknown): number | null | undefined => {
    if (value === undefined) return undefined;
    return typeof value === 'number' && Number.isSafeInteger(value) && value > 0
      ? value
      : null;
  };
  const lookbackMs = positiveInteger(args.lookback_ms);
  const limit = positiveInteger(args.limit);
  if (lookbackMs === null || limit === null
    || Object.keys(args).some((key) => !['runner', 'lookback_ms', 'limit'].includes(key))) {
    return toolErrorResponse(
      'InvalidConfig',
      'get_logs lookback_ms and limit must be positive integers when supplied',
      parsed.id,
    );
  }

  const runner = runnerMappings(env).find((entry) => entry.slug === slug);
  if (!runner) {
    return toolErrorResponse(
      'RunnerNotRegistered',
      'requested Runner is not registered',
      parsed.id,
      { runner: slug },
    );
  }
  try {
    return structuredToolResponse(
      parsed.id,
      await recentLogs(env, runner, { lookbackMs, limit }),
    );
  } catch (error) {
    return toolErrorResponse(
      'ObservabilityUnavailable',
      'Cloudflare observability could not be read from the Edge',
      parsed.id,
      {
        source: 'edge.cloudflare_observability',
        cause: error instanceof Error ? error.message : String(error),
        runner: slug,
      },
    );
  }
}

async function handleManageRunners(
  request: Request,
  env: RoutingEnvironment,
  body: string,
): Promise<Response> {
  const parsed = parseBody(body);
  if (!parsed) return transportError(malformedBodyError(body));
  const failure = validateEnvelope(parsed, request);
  if (failure) return transportError(failure, parsed.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));

  const params = isObject(parsed.params) ? parsed.params : null;
  const args = params && isObject(params.arguments) ? params.arguments : null;
  if (!args) {
    return toolErrorResponse('InvalidConfig', 'manage_runners arguments are invalid', parsed.id);
  }

  const keys = Object.keys(args).sort().join(',');
  if (args.action === 'list' && keys === 'action') {
    try {
      return structuredToolResponse(parsed.id, {
        runners: runnerMappings(env).map(({ slug, origin }) => ({ slug, origin })),
      });
    } catch (error) {
      return toolErrorResponse(
        'InternalError',
        'Runner inventory could not be resolved',
        parsed.id,
        { source: 'edge.runners', cause: error instanceof Error ? error.message : String(error) },
      );
    }
  }

  if (args.action === 'diagnose_runner' && keys === 'action,runner' && isSlug(args.runner)) {
    const runner = runnerMappings(env).find(({ slug }) => slug === args.runner);
    if (!runner) {
      return toolErrorResponse(
        'RunnerNotRegistered',
        'requested Runner is not registered',
        parsed.id,
        { runner: args.runner },
      );
    }
    try {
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
      return structuredToolResponse(parsed.id, output);
    } catch (error) {
      return toolErrorResponse(
        'ObservabilityUnavailable',
        'Cloudflare Runner diagnostics could not be read from the Edge',
        parsed.id,
        {
          source: 'edge.cloudflare_observability',
          cause: error instanceof Error ? error.message : String(error),
          runner: runner.slug,
        },
      );
    }
  }

  return toolErrorResponse('InvalidConfig', 'manage_runners arguments are invalid', parsed.id);
}


function eventListResponse(id: unknown): Response {
  return Response.json({
    jsonrpc: '2.0',
    id: id ?? null,
    result: { events: MCP_EVENT_DEFINITIONS },
  });
}

function jsonRpcErrorResponse(id: unknown, code: number, message: string): Response {
  return Response.json({
    jsonrpc: '2.0',
    id: id ?? null,
    error: { code, message },
  });
}

function eventRunnerFromBody(body: string): string | null {
  try {
    const document = JSON.parse(body) as { params?: unknown };
    const params = isObject(document.params) ? document.params : null;
    const args = params && isObject(params.arguments) ? params.arguments : null;
    return args && isSlug(args.runner) ? args.runner : null;
  } catch {
    return null;
  }
}

async function forwardEventMethod(
  request: Request,
  env: RoutingEnvironment,
  body: string,
  auth: PublicMcpAuthContext | undefined,
): Promise<Response> {
  const checked = await envelope(request, body);
  if ('error' in checked) {
    return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
  }
  const slug = eventRunnerFromBody(body);
  if (slug === null || runnerOrigin(env, slug) === null) {
    return jsonRpcErrorResponse(checked.id, -32602, 'event arguments require a registered runner');
  }
  if (!auth || auth.subject.length === 0 || auth.expiresAt === undefined) {
    return jsonRpcErrorResponse(checked.id, -32600, 'authenticated event principal is unavailable');
  }
  const origin = runnerOrigin(env, slug);
  if (origin === null) return jsonRpcErrorResponse(checked.id, -32602, 'Runner is not registered');
  const principal = await sha256Hex(new TextEncoder().encode(auth.subject));
  const headers = new Headers({
    'Content-Type': 'application/json',
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
    [EVENT_PRINCIPAL_HEADER]: principal,
    [EVENT_AUTH_EXPIRES_HEADER]: String(Math.floor(auth.expiresAt)),
  });
  try {
    const downstream = await fetch(`${origin}/r/${slug}/events`, {
      method: 'POST',
      headers,
      body,
      redirect: 'error',
    });
    const responseHeaders = new Headers(downstream.headers);
    responseHeaders.delete('Set-Cookie');
    return new Response(downstream.body, {
      status: downstream.status,
      statusText: downstream.statusText,
      headers: responseHeaders,
    });
  } catch {
    return jsonRpcErrorResponse(checked.id, -32603, 'Runner event adapter is unavailable');
  }
}

export async function routePublicMcp(
  request: Request,
  env: RoutingEnvironment,
  auth?: PublicMcpAuthContext,
): Promise<Response> {
  const headerFailure = validateRoutingHeaders(request);
  if (headerFailure) return transportError(headerFailure, undefined, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));

  const body = await request.text();
  const method = request.headers.get(HEADER_MCP_METHOD);

  if (method === DISCOVER_METHOD || method === TOOLS_LIST_METHOD) {
    const checked = await envelope(request, body);
    if ('error' in checked) return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
    return method === DISCOVER_METHOD
      ? discoverResponse(checked.id)
      : toolsListResponse(checked.id);
  }

  if (method === EVENTS_LIST_METHOD) {
    const checked = await envelope(request, body);
    if ('error' in checked) {
      return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
    }
    return eventListResponse(checked.id);
  }

  if (method === EVENTS_SUBSCRIBE_METHOD || method === EVENTS_UNSUBSCRIBE_METHOD) {
    return forwardEventMethod(request, env, body, auth);
  }

  if ((TASK_METHODS as readonly string[]).includes(method ?? '') || method === TASK_SUBSCRIPTION_METHOD) {
    const checked = await envelope(request, body);
    if ('error' in checked) return transportError(checked.error, checked.id, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
    const slug = method === null ? null : routedTaskRunner(body, method);
    if (slug === null || runnerOrigin(env, slug) === null) {
      return transportError('InvalidParams', checked.id);
    }
    return forwardToRunner(request, env, slug, body);
  }

  if (method !== TOOLS_CALL_METHOD) {
    const checked = await envelope(request, body);
    if ('error' in checked) return transportError(checked.error, checked.id);
    return transportError('MethodNotFound', checked.id);
  }

  const name = decodedHeader(request.headers.get(HEADER_MCP_NAME));
  if (!isEdgePublicTool(name)) {
    const checked = await envelope(request, body);
    if ('error' in checked) return transportError(checked.error, checked.id);
    return transportError('InvalidParams', checked.id);
  }
  if (name === MANAGE_RUNNERS_TOOL) return handleManageRunners(request, env, body);

  if (name === GET_LOGS_TOOL) {
    const selected = explicitRunnerRequest(request, env, body);
    if (!selected.ok) return selected.response;
    return handleEdgeGetLogs(request, env, selected.body, selected.runner);
  }

  if (!isPublicTool(name)) return transportError('MethodNotFound');
  if (LEASE_TOOLS.includes(name)) {
    return forwardToRunner(
      request,
      env,
      leaseSlug(decodedHeader(request.headers.get(HEADER_MCP_PARAM_LEASE))),
      body,
    );
  }
  if (!PRE_LEASE_TOOLS.includes(name)) return transportError('MethodNotFound');

  const selected = explicitRunnerRequest(request, env, body);
  if (!selected.ok) return selected.response;
  return forwardToRunner(request, env, selected.runner, selected.body);
}

export async function routeManagedRunnerMcp(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  const headerFailure = validateRoutingHeaders(request);
  if (headerFailure) return transportError(headerFailure, undefined, request.headers.get(HEADER_MCP_PROTOCOL_VERSION));
  const body = await request.text();

  const lease = decodedHeader(request.headers.get(HEADER_MCP_PARAM_LEASE));
  if (lease !== null && leaseSlug(lease) !== slug) {
    return forwardToRunner(request, env, null, body);
  }

  const method = request.headers.get(HEADER_MCP_METHOD);
  const name = decodedHeader(request.headers.get(HEADER_MCP_NAME));
  if (method === TOOLS_CALL_METHOD && name === GET_LOGS_TOOL) {
    return handleEdgeGetLogs(request, env, body, slug);
  }
  return forwardToRunner(request, env, slug, body);
}

// Private owner UI data, deliberately outside MCP discovery/tool execution.
export async function routeOwnerUsage(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  try {
    const downstream = await fetch(`${origin}/r/${slug}/usage`, {
      method: 'GET',
      headers,
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'UsageUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'UsageUnavailable' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

const OWNER_CAPABILITY_BODY_LIMIT = 16 * 1024;

export async function routeOwnerProjects(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  if (request.method === 'PUT') headers.set('Content-Type', 'application/json');
  try {
    const downstream = await fetch(`${origin}/r/${slug}/projects`, {
      method: request.method,
      headers,
      ...(request.method === 'PUT' ? { body: await request.text() } : {}),
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'RepositoryDirectoryUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'Repository visibility outcome unknown. Refresh before changing it again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerNetwork(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
  test = false,
): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  try {
    const downstream = await fetch(`${origin}/r/${slug}/network${test ? '/test' : ''}`, {
      method: test ? 'POST' : 'GET',
      headers,
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'NetworkSettingsUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: test ? 'Network diagnostic unavailable. Try again.' : 'Network settings unavailable. Refresh and try again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerExecution(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  const mutation = request.method === 'PUT' || request.method === 'POST';
  if (mutation) headers.set('Content-Type', 'application/json');
  try {
    let body: string | undefined;
    if (mutation) {
      body = await request.text();
      if (new TextEncoder().encode(body).byteLength > OWNER_CAPABILITY_BODY_LIMIT) {
        return Response.json(
          { error: 'Execution environment operation exceeds the owner request limit' },
          { status: 413, headers: { 'Cache-Control': 'no-store' } },
        );
      }
    }
    const downstream = await fetch(`${origin}/r/${slug}/execution`, {
      method: request.method,
      headers,
      ...(body === undefined ? {} : { body }),
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'ExecutionEnvironmentUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'Execution environment outcome unknown. Refresh before changing it again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerLearnings(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  if (request.method === 'PUT') headers.set('Content-Type', 'application/json');
  try {
    const suffix = request.method === 'DELETE' ? new URL(request.url).search : '';
    const downstream = await fetch(`${origin}/r/${slug}/learnings${suffix}`, {
      method: request.method,
      headers,
      ...(request.method === 'PUT' ? { body: await request.text() } : {}),
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'LearningUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'Learning outcome unknown. Refresh before changing it again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerCapabilities(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  if (request.method === 'PUT') headers.set('Content-Type', 'application/json');
  try {
    let body: string | undefined;
    if (request.method === 'PUT') {
      body = await request.text();
      if (new TextEncoder().encode(body).byteLength > OWNER_CAPABILITY_BODY_LIMIT) {
        return Response.json(
          { error: 'Capability operation exceeds the owner request limit' },
          { status: 413, headers: { 'Cache-Control': 'no-store' } },
        );
      }
    }
    const downstream = await fetch(`${origin}/r/${slug}/capabilities${new URL(request.url).search}`, {
      method: request.method,
      headers,
      ...(body === undefined ? {} : { body }),
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'CapabilitiesUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'Capability outcome unknown. Refresh before changing capabilities again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerWorkersAi(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
    'Content-Type': 'application/json',
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  try {
    const downstream = await fetch(`${origin}/r/${slug}/workers-ai`, {
      method: request.method,
      headers,
      ...(request.method === 'PUT' ? { body: await request.text() } : {}),
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'Workers AI settings unavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'Settings outcome unknown. Refresh before saving again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerActivity(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  for (const name of ['Accept', 'Content-Type', 'Last-Event-ID']) {
    const value = request.headers.get(name);
    if (value) headers.set(name, value);
  }
  try {
    const downstream = await fetch(`${origin}/r/${slug}/activity${new URL(request.url).search}`, {
      method: request.method,
      headers,
      body: request.method === 'PUT' ? request.body : undefined,
      redirect: 'manual',
    });
    // Whitelist response metadata; provider auth redirects/cookies are never relayed.
    const contentType = downstream.headers.get('Content-Type') ?? '';
    const isJson = contentType.includes('application/json');
    const isEventStream = contentType.includes('text/event-stream');
    if (!isJson && !isEventStream) {
      return Response.json(
        { error: 'ActivityOriginUnavailable' },
        { status: 502, headers: { 'Cache-Control': 'no-store' } },
      );
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: {
        'Content-Type': isEventStream ? 'text/event-stream' : 'application/json',
        'Cache-Control': isEventStream ? 'no-store, no-cache, no-transform' : 'no-store',
      },
    });
  } catch {
    return Response.json(
      { error: 'ActivityOriginUnavailable' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

/** Owner-only credential bytes. This route never enters MCP dispatch or Activity. */
export async function routeOwnerCredentials(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
    'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
    'Content-Type': 'application/json',
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  try {
    const response = await fetch(`${origin}/r/${slug}/credentials`, {
      method: request.method, headers, redirect: 'manual',
      ...(request.method === 'POST' ? { body: await request.text() } : {}),
    });
    if (!response.headers.get('Content-Type')?.includes('application/json')) throw new Error('Invalid owner credential response');
    return new Response(response.body, {status: response.status, headers:{'Content-Type':'application/json','Cache-Control':'no-store'}});
  } catch {
    return Response.json({error:'Credential outcome unknown. Refresh before trying again.'},{status:502,headers:{'Cache-Control':'no-store'}});
  }
}
