// Cloudflare Access assertion validation (CONTRACT.json.cloudflareAccess.workerValidation).
//
// Required on the interactive OAuth authorization route and the `/r*` owner subtree.
// The public MCP resource itself is authenticated by the Worker OAuth resource server. Verification uses the team JWKS at
// `<TEAM_DOMAIN>/cdn-cgi/access/certs`; the key set is cached in the isolate and
// refetched only on cache miss / signing-key rotation — never per request, never
// OAuth introspection, never a Cloudflare REST API call.
//
// Failure is 403 before application routing, state mutation or forwarding.

const ACCESS_ASSERTION_HEADER = 'Cf-Access-Jwt-Assertion';
const CERTS_PATH = '/cdn-cgi/access/certs';

export interface AccessEnvironment {
  ACCESS_TEAM_DOMAIN: string;
  ACCESS_AUD_BROWSER: string;
  ACCESS_AUD_AUTHORIZE: string;
}

export type AccessAudience = 'browser' | 'authorize';

export interface AccessIdentity {
  /** The verified Access assertion. */
  assertion: string;
  /** Stable Access subject used as the OAuth authorization subject. */
  subject: string;
}

interface JwtParts {
  kid: string;
  algorithm: string;
  payload: Record<string, unknown>;
  signed: Uint8Array;
  signature: Uint8Array;
}

let cachedKeys: Map<string, CryptoKey> | null = null;
let cachedTeamDomain: string | null = null;

function decodeBase64Url(value: string): Uint8Array {
  const padded = value.replace(/-/g, '+').replace(/_/g, '/');
  const binary = atob(padded + '='.repeat((4 - (padded.length % 4)) % 4));
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) bytes[index] = binary.charCodeAt(index);
  return bytes;
}

function parseAssertion(token: string): JwtParts | null {
  const segments = token.split('.');
  if (segments.length !== 3) return null;
  try {
    const header = JSON.parse(new TextDecoder().decode(decodeBase64Url(segments[0]))) as Record<string, unknown>;
    const payload = JSON.parse(new TextDecoder().decode(decodeBase64Url(segments[1]))) as Record<string, unknown>;
    if (!header || typeof header !== 'object' || Array.isArray(header)
      || !payload || typeof payload !== 'object' || Array.isArray(payload)
      || typeof header.kid !== 'string' || typeof header.alg !== 'string') return null;
    return {
      kid: header.kid,
      algorithm: header.alg,
      payload,
      signed: new TextEncoder().encode(`${segments[0]}.${segments[1]}`),
      signature: decodeBase64Url(segments[2]),
    };
  } catch {
    return null;
  }
}

function teamOrigin(teamDomain: string): string {
  const normalized = teamDomain.replace(/\/$/, '');
  return /^https?:\/\//.test(normalized) ? normalized : `https://${normalized}`;
}

async function loadKeys(teamDomain: string): Promise<Map<string, CryptoKey>> {
  const response = await fetch(`${teamOrigin(teamDomain)}${CERTS_PATH}`);
  if (!response.ok) throw new Error('access certs unavailable');
  const document = (await response.json()) as { keys?: JsonWebKey[] };
  const keys = new Map<string, CryptoKey>();
  for (const jwk of document.keys ?? []) {
    const kid = (jwk as { kid?: string }).kid;
    if (typeof kid !== 'string') continue;
    keys.set(
      kid,
      await crypto.subtle.importKey('jwk', jwk, { name: 'RSASSA-PKCS1-v1_5', hash: 'SHA-256' }, false, ['verify']),
    );
  }
  return keys;
}

async function resolveKey(teamDomain: string, kid: string): Promise<CryptoKey | null> {
  if (cachedKeys && cachedTeamDomain === teamDomain) {
    const hit = cachedKeys.get(kid);
    if (hit) return hit;
  }
  // Cache miss or signing-key rotation: this is the only fetch path.
  cachedKeys = await loadKeys(teamDomain);
  cachedTeamDomain = teamDomain;
  return cachedKeys.get(kid) ?? null;
}

function audienceMatches(payload: Record<string, unknown>, expected: string): boolean {
  const audience = payload.aud;
  if (typeof audience === 'string') return audience === expected;
  if (Array.isArray(audience)) return audience.some((entry) => entry === expected);
  return false;
}

export async function verifyAccess(
  request: Request,
  audience: AccessAudience,
  env: AccessEnvironment,
): Promise<AccessIdentity | null> {
  const token = request.headers.get(ACCESS_ASSERTION_HEADER);
  if (!token) return null;

  const parts = parseAssertion(token);
  if (!parts || parts.algorithm !== 'RS256') return null;

  const teamDomain = env.ACCESS_TEAM_DOMAIN;
  const expectedAudience = audience === 'authorize' ? env.ACCESS_AUD_AUTHORIZE : env.ACCESS_AUD_BROWSER;
  if (!teamDomain || !expectedAudience) return null;
  if (parts.payload.iss !== teamOrigin(teamDomain)) return null;
  if (!audienceMatches(parts.payload, expectedAudience)) return null;

  const now = Math.floor(Date.now() / 1000);
  const expiry = parts.payload.exp;
  const notBefore = parts.payload.nbf;
  if (typeof expiry !== 'number' || expiry <= now) return null;
  if (typeof notBefore === 'number' && notBefore > now) return null;

  let key: CryptoKey | null;
  try {
    key = await resolveKey(teamDomain, parts.kid);
  } catch {
    return null;
  }
  if (!key) return null;

  let valid: boolean;
  try {
    valid = await crypto.subtle.verify(
    { name: 'RSASSA-PKCS1-v1_5' },
    key,
    parts.signature as unknown as ArrayBuffer,
    parts.signed as unknown as ArrayBuffer,
  );
  } catch { return null; }
  const subject = parts.payload.sub;
  return valid && typeof subject === 'string' && subject.length > 0
    ? { assertion: token, subject }
    : null;
}

export const ACCESS_TOKEN_HEADER = 'Cf-Access-Token';
export { ACCESS_ASSERTION_HEADER };
