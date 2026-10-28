// Out-of-band Cloudflare observability used by Edge-owned diagnostics.
//
// Public/managed `get_logs` and `manage_runners(diagnose_runner)` must remain usable when
// the selected Runner/device is offline. The Worker therefore reads only official
// Cloudflare APIs with the setup-provisioned encrypted secret binding. No event is persisted
// by this product and no health registry, queue, retry or fallback exists here.

import type { GetLogsOutput, JsonObject } from './contract';
import type { RunnerBinding } from './runners';

const CLOUDFLARE_API = 'https://api.cloudflare.com/client/v4';

export interface ObservabilityEnvironment {
  CLOUDFLARE_ACCOUNT_ID: string;
  CLOUDFLARE_API_TOKEN: string;
  WORKER_SCRIPT: string;
}

interface CloudflareEnvelope<T> {
  success?: boolean;
  errors?: unknown[];
  result?: T;
}

interface TelemetryQueryResult {
  invocations?: Record<string, unknown[]>;
}

async function cloudflare<T>(
  env: ObservabilityEnvironment,
  path: string,
  init: RequestInit = {},
): Promise<T> {
  if (!env.CLOUDFLARE_ACCOUNT_ID || !env.CLOUDFLARE_API_TOKEN || !env.WORKER_SCRIPT) {
    throw new Error('Edge observability bindings are incomplete');
  }
  const headers = new Headers(init.headers);
  headers.set('Authorization', `Bearer ${env.CLOUDFLARE_API_TOKEN}`);
  if (init.body !== undefined) headers.set('Content-Type', 'application/json');
  const response = await fetch(`${CLOUDFLARE_API}${path}`, { ...init, headers });
  let envelope: CloudflareEnvelope<T>;
  try {
    envelope = (await response.json()) as CloudflareEnvelope<T>;
  } catch {
    throw new Error(`Cloudflare API ${path} returned non-JSON HTTP ${response.status}`);
  }
  if (!response.ok || envelope.success !== true || envelope.result === undefined) {
    throw new Error(`Cloudflare API ${path} failed with HTTP ${response.status}`);
  }
  return envelope.result;
}

function asObject(value: unknown): JsonObject | null {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as JsonObject) : null;
}

function pick(object: JsonObject | null, keys: readonly string[]): JsonObject {
  const selected: JsonObject = {};
  if (!object) return selected;
  for (const key of keys) {
    const value = object[key];
    if (value !== undefined) selected[key] = value;
  }
  return selected;
}

/** Model-visible Worker telemetry is a diagnostic projection, never raw request telemetry. */
function safeWorkerEvent(value: unknown): JsonObject | null {
  const event = asObject(value);
  if (!event) return null;

  const workers = asObject(event['$workers']);
  const workerEvent = asObject(workers?.['event']);
  const request = asObject(workerEvent?.['request']);
  const response = asObject(workerEvent?.['response']);
  const scriptVersion = asObject(workers?.['scriptVersion']);
  const metadata = asObject(event['$metadata']);
  const source = asObject(event['source']);

  const safeWorkers = pick(workers, [
    'scriptName',
    'eventType',
    'executionModel',
    'requestId',
    'traceId',
    'outcome',
    'wallTimeMs',
    'cpuTimeMs',
  ]);
  const safeRequest = pick(request, ['method', 'path']);
  const safeResponse = pick(response, ['status']);
  const safeEvent: JsonObject = {};
  if (Object.keys(safeRequest).length > 0) safeEvent['request'] = safeRequest;
  if (Object.keys(safeResponse).length > 0) safeEvent['response'] = safeResponse;
  if (Object.keys(safeEvent).length > 0) safeWorkers['event'] = safeEvent;
  const safeVersion = pick(scriptVersion, ['id']);
  if (Object.keys(safeVersion).length > 0) safeWorkers['scriptVersion'] = safeVersion;

  const safe: JsonObject = pick(event, ['timestamp', 'dataset']);
  const safeSource = pick(source, ['level', 'mcp_method', 'mcp_name', 'runner_slug']);
  if (Object.keys(safeSource).length > 0) safe['source'] = safeSource;
  if (Object.keys(safeWorkers).length > 0) safe['$workers'] = safeWorkers;
  const safeMetadata = pick(metadata, [
    'id',
    'requestId',
    'rayId',
    'traceId',
    'trigger',
    'service',
    'level',
    'type',
    'origin',
  ]);
  if (Object.keys(safeMetadata).length > 0) safe['$metadata'] = safeMetadata;
  return safe;
}

function fillMissing(target: JsonObject, source: JsonObject | null): void {
  if (!source) return;
  for (const [key, value] of Object.entries(source)) {
    if (target[key] === undefined) target[key] = value;
  }
}

/** One model-visible record per Cloudflare invocation; grouped by Cloudflare request ID. */
function safeWorkerInvocations(invocations: Record<string, unknown[]> | undefined): JsonObject[] {
  if (!invocations) return [];
  return Object.values(invocations).flatMap((values) => {
    const events: JsonObject[] = [];
    for (const value of values) {
      const event = safeWorkerEvent(value);
      if (event) events.push(event);
    }
    if (events.length === 0) return [];

    const canonical =
      events.find((event) => {
        const workers = asObject(event['$workers']);
        const workerEvent = asObject(workers?.['event']);
        return workers?.['outcome'] !== undefined || asObject(workerEvent?.['response']) !== null;
      }) ?? events[0];

    const merged: JsonObject = { ...canonical };
    const source = { ...(asObject(canonical['source']) ?? {}) };
    const workers = { ...(asObject(canonical['$workers']) ?? {}) };
    const metadata = { ...(asObject(canonical['$metadata']) ?? {}) };
    const workerEvent = { ...(asObject(workers['event']) ?? {}) };
    const request = { ...(asObject(workerEvent['request']) ?? {}) };
    const response = { ...(asObject(workerEvent['response']) ?? {}) };
    const scriptVersion = { ...(asObject(workers['scriptVersion']) ?? {}) };

    for (const event of events) {
      fillMissing(source, asObject(event['source']));
      const eventWorkers = asObject(event['$workers']);
      if (eventWorkers) {
        const eventBody = asObject(eventWorkers['event']);
        fillMissing(request, asObject(eventBody?.['request']));
        fillMissing(response, asObject(eventBody?.['response']));
        fillMissing(scriptVersion, asObject(eventWorkers['scriptVersion']));
        const safeWorkers = { ...eventWorkers };
        delete safeWorkers['event'];
        delete safeWorkers['scriptVersion'];
        fillMissing(workers, safeWorkers);
      }
      fillMissing(metadata, asObject(event['$metadata']));
    }

    if (Object.keys(request).length > 0) workerEvent['request'] = request;
    if (Object.keys(response).length > 0) workerEvent['response'] = response;
    if (Object.keys(workerEvent).length > 0) workers['event'] = workerEvent;
    if (Object.keys(scriptVersion).length > 0) workers['scriptVersion'] = scriptVersion;
    if (Object.keys(source).length > 0) merged['source'] = source;
    if (Object.keys(workers).length > 0) merged['$workers'] = workers;
    if (Object.keys(metadata).length > 0) merged['$metadata'] = metadata;
    return [merged];
  });
}

/** Model-visible Tunnel state is diagnostic-only and excludes client/session/IP identifiers. */
function safeTunnelConnections(values: unknown[] | undefined): JsonObject[] {
  if (!values) return [];
  return values.flatMap((value) => {
    const connection = asObject(value);
    return connection ? [pick(connection, ['colo_name', 'opened_at'])] : [];
  });
}

function safeTunnel(tunnel: JsonObject): JsonObject {
  const safe = pick(tunnel, [
    'name',
    'status',
    'created_at',
    'deleted_at',
    'conns_active_at',
    'conns_inactive_at',
    'tun_type',
    'remote_config',
    'config_src',
  ]);
  const connections = Array.isArray(tunnel['connections'])
    ? safeTunnelConnections(tunnel['connections'])
    : [];
  if (connections.length > 0) safe['connections'] = connections;
  return safe;
}

function safeTunnelClients(values: unknown[] | undefined): JsonObject[] {
  if (!values) return [];
  return values.flatMap((value) => {
    const client = asObject(value);
    if (!client) return [];
    const safe = pick(client, ['version', 'arch', 'run_at', 'ha_status']);
    const connections = Array.isArray(client['conns'])
      ? safeTunnelConnections(client['conns'])
      : [];
    if (connections.length > 0) safe['conns'] = connections;
    return [safe];
  });
}

export async function tunnelState(
  env: ObservabilityEnvironment,
  runner: RunnerBinding,
): Promise<{ tunnel: JsonObject; connections: JsonObject[] }> {
  const account = env.CLOUDFLARE_ACCOUNT_ID;
  const tunnelId = runner.tunnel_id;
  const [tunnel, connections] = await Promise.all([
    cloudflare<JsonObject>(env, `/accounts/${account}/cfd_tunnel/${tunnelId}`),
    cloudflare<unknown[]>(env, `/accounts/${account}/cfd_tunnel/${tunnelId}/connections`),
  ]);
  return { tunnel: safeTunnel(tunnel), connections: safeTunnelClients(connections) };
}

export interface LogQuery {
  lookbackMs?: number;
  limit?: number;
}

export async function recentLogs(
  env: ObservabilityEnvironment,
  runner: RunnerBinding,
  queryControl: LogQuery,
): Promise<GetLogsOutput> {
  const now = Date.now();
  const account = env.CLOUDFLARE_ACCOUNT_ID;
  const query: Record<string, unknown> = {
    queryId: 'repository-runtime-get-logs',
    view: 'invocations',
    dry: true,
    parameters: {
      datasets: ['cloudflare-workers'],
      filters: [
        {
          key: '$workers.scriptName',
          operation: 'eq',
          type: 'string',
          value: env.WORKER_SCRIPT,
        },
      ],
    },
    timeframe: {
      from: queryControl.lookbackMs === undefined ? 0 : Math.max(0, now - queryControl.lookbackMs),
      to: now,
    },
  };
  if (queryControl.limit !== undefined) query.limit = queryControl.limit;
  const [state, telemetry] = await Promise.all([
    tunnelState(env, runner),
    cloudflare<TelemetryQueryResult>(
      env,
      `/accounts/${account}/workers/observability/telemetry/query`,
      { method: 'POST', body: JSON.stringify(query) },
    ),
  ]);
  return {
    worker_events: safeWorkerInvocations(telemetry.invocations),
    tunnel: state.tunnel,
    connections: state.connections,
  };
}

function instanceDiscovery(slug: string): string {
  return `INSTANCE="$(for f in "$HOME"/.config/repository-runtime/instances/*/install.json; do [ -f "$f" ] || continue; grep -Eq '\"slug\"[[:space:]]*:[[:space:]]*\"${slug}\"' "$f" && { basename "$(dirname "$f")"; break; }; done)"; test -n "$INSTANCE" && printf 'instance=%s\\n' "$INSTANCE"`;
}

export function recoveryCommands(slug: string): { termux: string[]; linux_systemd: string[] } {
  const discover = instanceDiscovery(slug);
  return {
    termux: [
      'export SVDIR="${PREFIX:-/data/data/com.termux/files/usr}/var/service" LOGDIR="${PREFIX:-/data/data/com.termux/files/usr}/var/log"; service-daemon start',
      discover,
      'sv status "repository-runner-$INSTANCE" "repository-tunnel-$INSTANCE"',
      'sv up "repository-runner-$INSTANCE" && sv up "repository-tunnel-$INSTANCE"',
      'sv status "repository-runner-$INSTANCE" "repository-tunnel-$INSTANCE"',
      'ps -ef | grep -E "repository-runner|cloudflared" | grep -v grep',
    ],
    linux_systemd: [
      discover,
      'sudo systemctl status "repository-runner@$INSTANCE.service" "repository-tunnel@$INSTANCE.service" --no-pager',
      'sudo systemctl start "repository-runner@$INSTANCE.service" && sudo systemctl start "repository-tunnel@$INSTANCE.service"',
      'sudo systemctl status "repository-runner@$INSTANCE.service" "repository-tunnel@$INSTANCE.service" --no-pager',
      'sudo journalctl -u "repository-runner@$INSTANCE.service" -u "repository-tunnel@$INSTANCE.service" -n 120 --no-pager',
    ],
  };
}
