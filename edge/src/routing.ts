// Thin Edge routing. Authentication happens in worker.ts. Runner-bound MCP
// requests are selected only from standard MCP routing headers and forwarded
// byte-for-byte to Runner/rmcp; this module never parses Runner-bound JSON-RPC.

import {
  CONTRACT_HEADER,
  CONTRACT_IDENTITY,
  CONTRACT_SHA256,
  HEADER_ACCEPT,
  HEADER_CONTENT_TYPE,
  HEADER_MCP_METHOD,
  HEADER_MCP_NAME,
  HEADER_MCP_PARAM_LEASE,
  HEADER_MCP_PARAM_RUNNER,
  HEADER_MCP_PROTOCOL_VERSION,
  MCP_REVISION,
  PUBLIC_TOOL_ORDER,
  type PublicToolName,
  type TransportErrorName,
} from './contract';
import { ContractGenerationMismatch, verifyRunnerContract } from './contract-generation';
import {
  isSlug,
  isLeaseOwner,
  runnerMappings,
  runnerOrigin,
  runnerTransportHeaders,
  runnerSlugForLeaseOwner,
  connectionRunner,
  type RunnerEnvironment,
} from './runners';
import {
  tunnelState,
  type ObservabilityEnvironment,
} from './observability';
import {
  probeRunner,
  routeControlMcp,
  type ControlAuthContext,
  type RunnerProbe,
} from './control-mcp';
import { deriveConnectionHealth } from './connection-health';

const ACTIVITY_EDGE_HEADER = 'x-developer-activity-edge';
const ACTIVITY_CONTEXT_HEADER = 'x-developer-activity-context';
const TOOLS_CALL_METHOD = 'tools/call';
const ACTIVITY_RECEIPT_TIMEOUT_MS = 1_000;
const RUNNER_REQUEST_TIMEOUT_MS = 40_000;
const PRE_LEASE_TOOLS: readonly PublicToolName[] = [
  'runner_memory',
  'manage_projects',
  'manage_artifacts',
  'manage_mcp',
  'manage_skills',
  'manage_components',
  'manage_workspaces',
  'open_repository',
  'open_ephemeral_workspace',
];
const LEASE_TOOLS: readonly PublicToolName[] = [
  'query_history',
  'read_log_item',
  'invoke',
  'close_repository',
  'finalize_turn',
];

export interface PublicMcpAuthContext extends ControlAuthContext {}

export interface RoutingEnvironment extends RunnerEnvironment, ObservabilityEnvironment {
  PUBLIC_ORIGIN: string;
  CF_VERSION_METADATA?: { id: string };
  RUNNER_ACCESS_CLIENT_ID: string;
  RUNNER_ACCESS_CLIENT_SECRET: string;
}

export const OWNER_ROUTE_MANIFEST = {
  '/usage': 'proxied',
  '/onboarding': 'proxied',
  '/projects': 'proxied',
  '/history': 'proxied',
  '/history/log': 'proxied',
  '/history/observe': 'proxied',
  '/runs': 'proxied',
  '/execution': 'proxied',
  '/network': 'proxied',
  '/network/test': 'proxied',
  '/memory': 'proxied',
  '/components': 'proxied',
  '/artifacts': 'proxied',
  '/artifacts/content': 'proxied',
  '/capabilities': 'proxied',
  '/credentials': 'proxied',
  '/workers-ai': 'proxied',
  '/activity': 'proxied',
  '/events': 'internal',
  '/activity/receipt': 'internal',
  '/connection': 'composed',
  '/connection-machine': 'composed',
} as const;

function decodedHeader(value: string | null): string | null {
  if (value === null) return null;
  if (!value.startsWith('=?base64?') || !value.endsWith('?=')) return value;
  const encoded = value.slice(9, -2);
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(encoded)) {
    return null;
  }
  try {
    return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(
      Uint8Array.from(atob(encoded), (character) => character.charCodeAt(0)),
    );
  } catch {
    return null;
  }
}

function isPublicTool(name: string | null): name is PublicToolName {
  return name !== null && (PUBLIC_TOOL_ORDER as readonly string[]).includes(name);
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
    isPublicTool(name)
    && LEASE_TOOLS.includes(name)
    && decodedHeader(request.headers.get(HEADER_MCP_PARAM_LEASE)) === null
  ) {
    return 'HeaderMismatch';
  }
  return null;
}

function routingFailure(
  error: string,
  status: number,
  details: Record<string, unknown> = {},
): Response {
  return Response.json(
    { error, ...details },
    { status, headers: { 'Cache-Control': 'no-store' } },
  );
}

export function leaseOwner(lease: string | null): string | null {
  if (lease === null) return null;
  const separator = lease.indexOf(':');
  if (separator <= 0 || separator === lease.length - 1) return null;
  const owner = lease.slice(0, separator);
  return isLeaseOwner(owner) ? owner : null;
}


const TASK_METHODS = new Set(['tasks/get', 'tasks/update', 'tasks/cancel']);
async function sha256Hex(bytes: Uint8Array): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return [...new Uint8Array(digest)]
    .map((byte) => byte.toString(16).padStart(2, '0'))
    .join('');
}

async function forward(
  request: Request,
  slug: string,
  env: RoutingEnvironment,
  auth?: PublicMcpAuthContext,
): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (origin === null) {
    return routingFailure('RunnerNotRegistered', 404, { runner: slug });
  }

  const receivedAt = Date.now();
  const requestBytes = new Uint8Array(await request.arrayBuffer());
  const headers = new Headers();
  for (const header of [
    HEADER_MCP_PROTOCOL_VERSION,
    HEADER_MCP_METHOD,
    HEADER_MCP_NAME,
    HEADER_MCP_PARAM_LEASE,
    HEADER_MCP_PARAM_RUNNER,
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
  for (const [name, value] of request.headers) {
    if (name.toLowerCase().startsWith('mcp-param-')) headers.set(name, value);
  }
  for (const [name, value] of Object.entries(runnerTransportHeaders(env, slug))) headers.set(name, value);
  // Legacy installed Windows still requires its exact release digest. Server mode
  // validates routing/MCP compatibility, not a mirrored product capability catalog.
  if(runnerMappings(env).find(binding=>binding.slug===slug)?.transport!=='server') headers.set(CONTRACT_HEADER, CONTRACT_SHA256);
  headers.set(ACTIVITY_EDGE_HEADER, JSON.stringify({
    received_at: receivedAt,
    forwarded_at: Date.now(),
    sha256: await sha256Hex(requestBytes),
    bytes: requestBytes.byteLength,
    ...(auth ? { authenticated_subject_hash: await sha256Hex(new TextEncoder().encode(auth.subject)) } : {}),
  }));

  console.log({
    mcp_method: request.headers.get(HEADER_MCP_METHOD),
    mcp_name: decodedHeader(request.headers.get(HEADER_MCP_NAME)),
    runner_slug: slug,
  });

  try {
    await verifyRunnerContract(env, slug, request.signal);
    const downstream = await fetch(`${origin}/r/${slug}`, {
      method: 'POST',
      headers,
      body: requestBytes,
      redirect: 'manual',
      signal: AbortSignal.timeout(RUNNER_REQUEST_TIMEOUT_MS),
    });
    const responseHeaders = new Headers(downstream.headers);
    const activityContext = responseHeaders.get(ACTIVITY_CONTEXT_HEADER);
    responseHeaders.delete(ACTIVITY_CONTEXT_HEADER);
    responseHeaders.delete('Set-Cookie');

    const mediaType = responseHeaders.get('Content-Type')?.split(';', 1)[0]?.trim().toLowerCase();
    if (mediaType === 'text/event-stream') {
      return new Response(downstream.body, {
        status: downstream.status,
        statusText: downstream.statusText,
        headers: responseHeaders,
      });
    }

    const responseBytes = new Uint8Array(await downstream.arrayBuffer());
    if (activityContext !== null) {
      try {
        await fetch(`${origin}/r/${slug}/activity/receipt`, {
          method: 'POST',
          headers: {
            ...runnerTransportHeaders(env, slug),
            'Content-Type': 'application/json',
          },
          body: JSON.stringify({
            context: activityContext,
            sha256: await sha256Hex(responseBytes),
            bytes: responseBytes.byteLength,
            status: downstream.status,
            returned_at: Date.now(),
          }),
          redirect: 'manual',
          signal: AbortSignal.timeout(ACTIVITY_RECEIPT_TIMEOUT_MS),
        });
      } catch {
        // Activity receipt is fail-open; the Runner MCP response remains authoritative.
      }
    }

    return new Response(responseBytes, {
      status: downstream.status,
      statusText: downstream.statusText,
      headers: responseHeaders,
    });
  } catch (error) {
    if (error instanceof ContractGenerationMismatch) {
      return routingFailure('ContractGenerationMismatch', 409, {
        runner: slug, expected: CONTRACT_IDENTITY, actual: error.actual,
      });
    }
    const name = error instanceof Error ? error.name : '';
    const timedOut = name === 'TimeoutError' || name === 'AbortError';
    if (timedOut) {
      return routingFailure('RunnerUnreachable', 504, {
        runner: slug,
        classification: 'transport_timeout',
        source: 'edge.downstream_fetch_timeout',
        cause: error instanceof Error ? error.message : String(error),
      });
    }
    return routingFailure('RunnerUnreachable', 502, {
      runner: slug,
      classification: 'transport_down',
      source: 'edge.downstream_fetch',
      cause: error instanceof Error ? error.message : String(error),
    });
  }
}

function selectedRunnerFromHeader(request: Request, env: RoutingEnvironment): string | null {
  const selected = decodedHeader(request.headers.get(HEADER_MCP_PARAM_RUNNER));
  if (selected === null || !isSlug(selected)) return null;
  return runnerMappings(env).some(({ slug }) => slug === selected) ? selected : null;
}

function selectedRunnerFromTaskName(name: string | null, env: RoutingEnvironment): string | null {
  if (name === null || !name.startsWith('runner:')) return null;
  const routed = name.slice('runner:'.length);
  const separator = routed.indexOf(':');
  if (separator <= 0 || separator === routed.length - 1) return null;
  const slug = routed.slice(0, separator);
  if (!isSlug(slug)) return null;
  return runnerMappings(env).some(({ slug: registered }) => registered === slug) ? slug : null;
}

export async function routePublicMcp(
  request: Request,
  env: RoutingEnvironment,
  auth?: PublicMcpAuthContext,
): Promise<Response> {
  const headerFailure = validateRoutingHeaders(request);
  if (headerFailure) {
    return routingFailure(headerFailure, headerFailure === 'UnsupportedProtocolVersion' ? 400 : 400);
  }

  const method = request.headers.get(HEADER_MCP_METHOD);
  const name = decodedHeader(request.headers.get(HEADER_MCP_NAME));

  // A selected Server owns every product method, including discovery and future
  // tool names that Edge has never seen. Lease ownership takes precedence.
  const leaseHeader=decodedHeader(request.headers.get(HEADER_MCP_PARAM_LEASE));
  const explicit=request.headers.has(HEADER_MCP_PARAM_RUNNER);
  const connection=connectionRunner(request);
  if(leaseHeader!==null || explicit || connection!==null) {
    const owner=leaseHeader===null?null:leaseOwner(leaseHeader);
    const selected=leaseHeader!==null?(owner===null?null:runnerSlugForLeaseOwner(env,owner)):explicit?selectedRunnerFromHeader(request,env):runnerMappings(env).find(binding=>binding.slug===connection)?.slug??null;
    if(selected===null)return routingFailure(leaseHeader!==null?'LeaseInvalid':'RunnerNotRegistered',400);
    const binding=runnerMappings(env).find(binding=>binding.slug===selected);
    if(binding?.transport==='server' && !(method===TOOLS_CALL_METHOD && (name==='manage_runners'||name==='get_logs'))) {
      return forward(request,selected,env,auth);
    }
  }

  if (method === TOOLS_CALL_METHOD && name !== null) {
    if (name === 'capabilities' || name === 'manage_runners' || name === 'get_logs') {
      return routeControlMcp(request, env, auth);
    }
    if (isPublicTool(name) && LEASE_TOOLS.includes(name)) {
      const owner = leaseOwner(decodedHeader(request.headers.get(HEADER_MCP_PARAM_LEASE)));
      const slug = owner === null ? null : runnerSlugForLeaseOwner(env, owner);
      return slug === null
        ? routingFailure('LeaseInvalid', 400)
        : forward(request, slug, env, auth);
    }
    if (isPublicTool(name) && PRE_LEASE_TOOLS.includes(name)) {
      const slug = selectedRunnerFromHeader(request, env);
      return slug === null
        ? routingFailure('RunnerNotRegistered', 404)
        : forward(request, slug, env, auth);
    }
    return routeControlMcp(request, env, auth);
  }

  if (method !== null && TASK_METHODS.has(method)) {
    const slug = selectedRunnerFromTaskName(name, env);
    return slug === null
      ? routingFailure('RunnerNotRegistered', 404)
      : forward(request, slug, env, auth);
  }

  if (method === 'subscriptions/listen') {
    const slug = selectedRunnerFromHeader(request, env);
    return slug === null
      ? routingFailure('RunnerNotRegistered', 404)
      : forward(request, slug, env, auth);
  }

  return routeControlMcp(request, env, auth);
}

export async function routeManagedRunnerMcp(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  const headerFailure = validateRoutingHeaders(request);
  if (headerFailure) return routingFailure(headerFailure, 400);

  const lease = decodedHeader(request.headers.get(HEADER_MCP_PARAM_LEASE));
  if (lease !== null) {
    const owner = leaseOwner(lease);
    if (owner === null || runnerSlugForLeaseOwner(env, owner) !== slug) {
      return routingFailure('LeaseInvalid', 400, { runner: slug });
    }
  }

  const method = request.headers.get(HEADER_MCP_METHOD);
  const name = decodedHeader(request.headers.get(HEADER_MCP_NAME));
  if (method === TOOLS_CALL_METHOD && name === 'get_logs') {
    const headers = new Headers(request.headers);
    headers.set(HEADER_MCP_PARAM_RUNNER, slug);
    return routeControlMcp(new Request(request, { headers }), env);
  }
  return forward(request, slug, env);
}

export async function routeMachineConnection(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  if (request.method !== 'GET') {
    return new Response(null, { status: 405, headers: { Allow: 'GET' } });
  }
  const binding=runnerMappings(env).find(entry=>entry.slug===slug);
  const expected=binding?.transport==='server'
    ? runnerTransportHeaders(env,slug)['X-Developer-Transport-Token']
    : env.CLOUDFLARE_API_TOKEN;
  if (!binding || !expected || request.headers.get('Authorization') !== `Bearer ${expected}`) {
    return Response.json({ error: 'Forbidden' }, { status: 403 });
  }
  if (new URL(request.url).searchParams.get('contract') === 'identity') {
    return Response.json({ ...CONTRACT_IDENTITY, build_id: env.CF_VERSION_METADATA?.id }, { headers: { 'Cache-Control': 'no-store' } });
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

  if (runner.transport === 'server') {
    const probe = await probeRunner(env, slug);
    const state = probe.ok ? 'ready' : 'offline';
    const reachable = {state, message: probe.ok ? 'Authenticated direct HTTPS MCP probe succeeded.' : (probe.cause ?? 'Direct HTTPS is unavailable.')};
    return Response.json({
      kind: 'connection_health', runner: slug, transport: 'server',
      state: probe.ok ? 'online' : 'offline', summary: probe.ok ? 'MCP healthy' : 'Direct HTTPS MCP unavailable',
      remote_configured: true,
      layers: {agent: reachable, host: reachable, runner: reachable, edge: {state:'ready',message:'Public ingress is responding.'},
        mcp: reachable, auth: {state:probe.ok?'ready':'unknown',message:probe.ok?'Transport authentication accepted.':'Transport authentication not proven.'},
        network: reachable, tunnel:{state:'not_configured',message:'Server mode uses direct HTTPS; no Tunnel is configured.'}},
      actions:['retry','diagnose'], evidence:{mcp_http_status:probe.http_status,cloudflare_observability:'unavailable'},
    }, {headers:{'Cache-Control':'no-store'}});
  }

  const deepDiagnostics = new URL(request.url).searchParams.get('diagnostics') === 'tunnel';
  const [tunnelResult, probeResult] = await Promise.allSettled([
    deepDiagnostics ? tunnelState(env, runner) : Promise.resolve(null),
    probeRunner(env, slug),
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
  });
  return Response.json(health, { headers: { 'Cache-Control': 'no-store' } });
}

async function routeOwnerSimple(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
  suffix: string,
  bodyLimit = 256 * 1024,
): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });

  const headers = new Headers({
    ...runnerTransportHeaders(env, slug),
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  for (const name of ['Accept', 'Last-Event-ID']) {
    const value = request.headers.get(name);
    if (value) headers.set(name, value);
  }

  let body: Uint8Array | undefined;
  if (!['GET', 'HEAD'].includes(request.method)) {
    body = new Uint8Array(await request.arrayBuffer());
    if (body.byteLength > bodyLimit) {
      return Response.json(
        { error: 'Owner request exceeds the route body limit' },
        { status: 413, headers: { 'Cache-Control': 'no-store' } },
      );
    }
    const contentType = request.headers.get('Content-Type');
    if (contentType) headers.set('Content-Type', contentType);
  }

  try {
    const downstream = await fetch(`${origin}/r/${slug}${suffix}`, {
      method: request.method,
      headers,
      ...(body === undefined ? {} : { body }),
      redirect: 'manual',
    });
    const responseHeaders = new Headers(downstream.headers);
    responseHeaders.delete('Set-Cookie');
    responseHeaders.set('Cache-Control', 'no-store');
    return new Response(downstream.body, {
      status: downstream.status,
      statusText: downstream.statusText,
      headers: responseHeaders,
    });
  } catch {
    return Response.json(
      { error: 'Runner owner route unavailable' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export function routeOwnerArtifacts(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  const url = new URL(request.url);
  const suffix = url.pathname.endsWith('/artifacts/content') ? '/artifacts/content' : '/artifacts';
  return routeOwnerSimple(request, env, slug, `${suffix}${url.search}`);
}

export function routeOwnerComponents(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  return routeOwnerSimple(request, env, slug, '/components');
}

export function routeOwnerHistory(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  const url = new URL(request.url);
  const suffix = url.pathname.endsWith('/history/observe')
    ? '/history/observe'
    : url.pathname.endsWith('/history/log')
      ? '/history/log'
      : '/history';
  return routeOwnerSimple(request, env, slug, `${suffix}${url.search}`);
}

export function routeOwnerRuns(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  return routeOwnerSimple(request, env, slug, `/runs${new URL(request.url).search}`);
}

export function routeOwnerOnboarding(
  request: Request,
  env: RoutingEnvironment,
  slug: string,
): Promise<Response> {
  return routeOwnerSimple(request, env, slug, '/onboarding');
}

// Private owner UI data, deliberately outside MCP discovery/tool execution.
export async function routeOwnerUsage(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    ...runnerTransportHeaders(env, slug),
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
    ...runnerTransportHeaders(env, slug),
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  const mutation = request.method === 'PUT' || request.method === 'POST';
  if (mutation) headers.set('Content-Type', request.headers.get('Content-Type') ?? 'application/json');
  try {
    const downstream = await fetch(`${origin}/r/${slug}/projects`, {
      method: request.method,
      headers,
      ...(mutation ? { body: await request.text() } : {}),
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
    ...runnerTransportHeaders(env, slug),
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
    ...runnerTransportHeaders(env, slug),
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

export async function routeOwnerMemory(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    ...runnerTransportHeaders(env, slug),
  });
  const ownerOrigin = request.headers.get('Origin');
  if (ownerOrigin) headers.set('Origin', ownerOrigin);
  if (request.method === 'PUT') headers.set('Content-Type', 'application/json');
  try {
    const suffix = request.method === 'DELETE' ? new URL(request.url).search : '';
    const downstream = await fetch(`${origin}/r/${slug}/memory${suffix}`, {
      method: request.method,
      headers,
      ...(request.method === 'PUT' ? { body: await request.text() } : {}),
      redirect: 'manual',
    });
    if (!downstream.headers.get('Content-Type')?.includes('application/json')) {
      return Response.json({ error: 'RunnerMemoryUnavailable' }, { status: 502 });
    }
    return new Response(downstream.body, {
      status: downstream.status,
      headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json(
      { error: 'Runner Memory outcome unknown. Refresh before changing it again.' },
      { status: 502, headers: { 'Cache-Control': 'no-store' } },
    );
  }
}

export async function routeOwnerCapabilities(request: Request, env: RoutingEnvironment, slug: string): Promise<Response> {
  const origin = runnerOrigin(env, slug);
  if (!origin) return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
  const headers = new Headers({
    ...runnerTransportHeaders(env, slug),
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
    ...runnerTransportHeaders(env, slug),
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
    ...runnerTransportHeaders(env, slug),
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
    ...runnerTransportHeaders(env, slug),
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
