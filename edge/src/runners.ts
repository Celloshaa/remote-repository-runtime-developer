import { SLUG_PATTERN } from './contract';

const SLUG_RE = new RegExp(SLUG_PATTERN);

export interface RunnerEnvironment {
  RUNNERS: string;
}

export interface RunnerBinding {
  slug: string;
  origin: string;
  tunnel_id: string;
}

export function isSlug(value: unknown): value is string {
  return typeof value === 'string' && SLUG_RE.test(value);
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

export function runnerMappings(env: RunnerEnvironment): RunnerBinding[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(env.RUNNERS);
  } catch (error) {
    throw new Error(`RUNNERS is not valid JSON: ${error instanceof Error ? error.message : String(error)}`);
  }
  if (!Array.isArray(parsed)) throw new Error('RUNNERS must be a JSON array');

  const runners: RunnerBinding[] = [];
  const slugs = new Set<string>();
  const tunnels = new Set<string>();
  for (const entry of parsed) {
    if (typeof entry !== 'object' || entry === null || Array.isArray(entry)) {
      throw new Error('RUNNERS entries must be objects');
    }
    const candidate = entry as Record<string, unknown>;
    if (Object.keys(candidate).sort().join(',') !== 'origin,slug,tunnel_id') {
      throw new Error('RUNNERS entries must contain exactly slug, origin and tunnel_id');
    }
    if (
      !isSlug(candidate.slug) ||
      !isExactHttpsOrigin(candidate.origin) ||
      typeof candidate.tunnel_id !== 'string' ||
      candidate.tunnel_id === ''
    ) {
      throw new Error('RUNNERS contains an invalid slug, origin or tunnel_id');
    }
    if (slugs.has(candidate.slug) || tunnels.has(candidate.tunnel_id)) {
      throw new Error('RUNNERS must contain unique slugs and tunnel_id values');
    }
    slugs.add(candidate.slug);
    tunnels.add(candidate.tunnel_id);
    runners.push({
      slug: candidate.slug,
      origin: candidate.origin,
      tunnel_id: candidate.tunnel_id,
    });
  }
  return runners;
}

export function registeredRunners(env: RunnerEnvironment): string[] {
  return runnerMappings(env).map((runner) => runner.slug);
}

export function runnerOrigin(env: RunnerEnvironment, slug: string): string | null {
  return runnerMappings(env).find((runner) => runner.slug === slug)?.origin ?? null;
}
