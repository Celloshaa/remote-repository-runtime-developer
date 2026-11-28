import { SLUG_PATTERN } from './contract';

const SLUG_RE = new RegExp(SLUG_PATTERN);
const LEASE_OWNER_RE = /^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;

export interface RunnerEnvironment {
  RUNNERS: string;
  SERVER_RUNNERS?: string;
  RUNNER_SERVER_TOKENS?: string;
}

/** Explicit connection selection for discovery, before any product tool exists. */
export function connectionRunner(request: Request): string | null {
  const values = new URL(request.url).searchParams.getAll('runner');
  return values.length === 0 ? null : values.length === 1 ? values[0] : '';
}

export interface RunnerBinding {
  slug: string;
  lease_owner: string;
  origin: string;
  tunnel_id: string;
  transport?: 'tunnel';
}

export interface ServerRunnerBinding {
  slug: string;
  lease_owner: string;
  origin: string;
  transport: 'server';
  tunnel_id?: never;
}

export type MachineBinding = RunnerBinding | ServerRunnerBinding;

export function isSlug(value: unknown): value is string {
  return typeof value === 'string' && SLUG_RE.test(value);
}

export function isLeaseOwner(value: unknown): value is string {
  return typeof value === 'string' && value.length <= 64 && LEASE_OWNER_RE.test(value);
}

function isExactHttpsOrigin(value: unknown): value is string {
  if (typeof value !== 'string') return false;
  try {
    const url = new URL(value);
    return (
      url.protocol === 'https:' &&
      url.username === '' &&
      url.password === '' &&
      url.port === '' &&
      url.pathname === '/' &&
      url.search === '' &&
      url.hash === '' &&
      url.origin === value
    );
  } catch {
    return false;
  }
}

export function runnerMappings(env: RunnerEnvironment): MachineBinding[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(env.RUNNERS);
  } catch (error) {
    throw new Error(`RUNNERS is not valid JSON: ${error instanceof Error ? error.message : String(error)}`);
  }
  if (!Array.isArray(parsed)) throw new Error('RUNNERS must be a JSON array');

  const runners: MachineBinding[] = [];
  const slugs = new Set<string>();
  const leaseOwners = new Set<string>();
  const tunnels = new Set<string>();
  for (const entry of parsed) {
    if (typeof entry !== 'object' || entry === null || Array.isArray(entry)) {
      throw new Error('RUNNERS entries must be objects');
    }
    const candidate = entry as Record<string, unknown>;
    if (Object.keys(candidate).sort().join(',') !== 'lease_owner,origin,slug,tunnel_id') {
      throw new Error('RUNNERS entries must contain exactly slug, lease_owner, origin and tunnel_id');
    }
    if (
      !isSlug(candidate.slug) ||
      !isLeaseOwner(candidate.lease_owner) ||
      !isExactHttpsOrigin(candidate.origin) ||
      typeof candidate.tunnel_id !== 'string' ||
      candidate.tunnel_id === ''
    ) {
      throw new Error('RUNNERS contains an invalid slug, lease_owner, origin or tunnel_id');
    }
    if (candidate.slug !== candidate.lease_owner) {
      throw new Error('RUNNERS slug and lease_owner must both equal the exact OS username');
    }
    if (
      slugs.has(candidate.slug)
      || leaseOwners.has(candidate.lease_owner)
      || tunnels.has(candidate.tunnel_id)
    ) {
      throw new Error('RUNNERS must contain unique slug, lease_owner and tunnel_id values');
    }
    slugs.add(candidate.slug);
    leaseOwners.add(candidate.lease_owner);
    tunnels.add(candidate.tunnel_id);
    runners.push({
      slug: candidate.slug,
      lease_owner: candidate.lease_owner,
      origin: candidate.origin,
      tunnel_id: candidate.tunnel_id,
    });
  }
  const servers: unknown = JSON.parse(env.SERVER_RUNNERS ?? '[]');
  if (!Array.isArray(servers)) throw new Error('SERVER_RUNNERS must be a JSON array');
  for (const entry of servers) {
    if (!entry || typeof entry !== 'object' || Array.isArray(entry)
      || Object.keys(entry).sort().join(',') !== 'lease_owner,origin,slug'
      || !isSlug(entry.slug) || !isLeaseOwner(entry.lease_owner) || !isExactHttpsOrigin(entry.origin)) {
      throw new Error('SERVER_RUNNERS requires exact slug, lease_owner and HTTPS origin');
    }
    if (slugs.has(entry.slug) || leaseOwners.has(entry.lease_owner)) {
      throw new Error('Machine slug and lease_owner must be unique across transports');
    }
    slugs.add(entry.slug);
    leaseOwners.add(entry.lease_owner);
    runners.push({slug: entry.slug, lease_owner: entry.lease_owner, origin: entry.origin, transport: 'server'});
  }
  return runners;
}

/** Exactly one registered transport/authentication path; never retries another machine. */
export function runnerTransportHeaders(
  env: RunnerEnvironment & { RUNNER_ACCESS_CLIENT_ID: string; RUNNER_ACCESS_CLIENT_SECRET: string },
  slug: string,
): Record<string, string> {
  const binding = runnerMappings(env).find((entry) => entry.slug === slug);
  if (!binding) throw new Error('Runner mapping is absent');
  if (binding.transport !== 'server') {
    return {'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID, 'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET};
  }
  const tokens: unknown = JSON.parse(env.RUNNER_SERVER_TOKENS ?? '{}');
  if (!tokens || typeof tokens !== 'object' || Array.isArray(tokens)) throw new Error('Invalid Server transport credential registry');
  const token = (tokens as Record<string, unknown>)[slug];
  if (typeof token !== 'string' || token === '' || /[\r\n]/.test(token)) throw new Error('Server transport credential is unavailable');
  return {'X-Developer-Transport-Token': token};
}

export function registeredRunners(env: RunnerEnvironment): string[] {
  return runnerMappings(env).map((runner) => runner.slug);
}

export function runnerOrigin(env: RunnerEnvironment, slug: string): string | null {
  return runnerMappings(env).find((runner) => runner.slug === slug)?.origin ?? null;
}

export function runnerSlugForLeaseOwner(env: RunnerEnvironment, leaseOwner: string): string | null {
  return runnerMappings(env).find((runner) => runner.lease_owner === leaseOwner)?.slug ?? null;
}
