export interface BrowserRunner {
  slug: string;
  origin: string;
}

export async function selectedRunner(runner?: string): Promise<string> {
  const response = await fetch('/r/_selection', {
    method: runner === undefined ? 'GET' : 'PUT', cache: 'no-store',
    ...(runner === undefined ? {} : {headers: {'Content-Type':'application/json'},body:JSON.stringify({runner})}),
  });
  if (!response.ok) throw new Error(`Runner selection failed (HTTP ${response.status}).`);
  const value = await response.json() as {runner:string};
  return value.runner;
}

export type RunnerListOutcome =
  | { kind: 'ok'; runners: BrowserRunner[] }
  | { kind: 'error'; error: string };

const PATH = '/r/_runners';

export async function readRunners(): Promise<RunnerListOutcome> {
  const response = await fetch(PATH, { cache: 'no-store' });
  let body: { runners?: unknown; error?: unknown };
  try {
    body = await response.json() as { runners?: unknown; error?: unknown };
  } catch {
    return { kind: 'error', error: `HTTP ${response.status}` };
  }
  if (!response.ok) {
    return {
      kind: 'error',
      error: typeof body.error === 'string' ? body.error : `HTTP ${response.status}`,
    };
  }
  if (!Array.isArray(body.runners)) return { kind: 'error', error: 'malformed response' };
  const runners = body.runners.flatMap((value) => {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) return [];
    const candidate = value as Record<string, unknown>;
    return typeof candidate.slug === 'string' && typeof candidate.origin === 'string'
      ? [{ slug: candidate.slug, origin: candidate.origin }]
      : [];
  });
  return runners.length === body.runners.length
    ? { kind: 'ok', runners }
    : { kind: 'error', error: 'malformed response' };
}
