import {
  AuthorizationError,
  CimdFetchError,
  OAuthAuthorizationServer,
  OAuthResourceServer,
  type ConsentDescription,
} from '@cloudflare/workers-oauth-provider';

import { verifyAccess, type AccessEnvironment } from './auth';
import { routePublicMcp, type RoutingEnvironment } from './routing';

export interface OAuthEnvironment extends AccessEnvironment, RoutingEnvironment {
  OAUTH_KV: KVNamespace;
  PUBLIC_ORIGIN: string;
}

interface OAuthProps {
  subject: string;
}

export const OAUTH_ACCESS_TOKEN_TTL = 7_776_000;
export const OAUTH_REFRESH_TOKEN_TTL = 31_536_000;
export const OAUTH_CLIENT_REGISTRATION_TTL = 31_536_000;
export const OAUTH_REVOKE_EXISTING_GRANTS = false;

function authorizationServer(env: OAuthEnvironment): OAuthAuthorizationServer<OAuthEnvironment> {
  return new OAuthAuthorizationServer<OAuthEnvironment>({
    issuer: env.PUBLIC_ORIGIN,
    resources: [env.PUBLIC_ORIGIN],
    clientRegistrationEndpoint: '/oauth/register',
    clientIdMetadataDocumentEnabled: true,
    accessTokenTTL: OAUTH_ACCESS_TOKEN_TTL,
    refreshTokenTTL: OAUTH_REFRESH_TOKEN_TTL,
    clientRegistrationTTL: OAUTH_CLIENT_REGISTRATION_TTL,
  });
}

function resourceServer(env: OAuthEnvironment): OAuthResourceServer<OAuthEnvironment, OAuthProps> {
  const server = authorizationServer(env);
  return new OAuthResourceServer<OAuthEnvironment, OAuthProps>({
    resourceMetadata: {
      resource: env.PUBLIC_ORIGIN,
      authorization_servers: [env.PUBLIC_ORIGIN],
      resource_name: 'Developer MCP',
    },
    validateToken: () => (resource, token) => server.validateToken<OAuthProps>(resource, token, env),
    handler: {
      fetch(request, handlerEnv, ctx) {
        const url = new URL(request.url);
        if (url.pathname !== '/') return new Response(null, { status: 404 });
        if (request.method !== 'POST') return new Response(null, { status: 405 });
        return routePublicMcp(request, handlerEnv, {
          subject: ctx.props.subject,
          expiresAt: ctx.auth.expiresAt,
        });
      },
    },
  });
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (character) => `&#${character.charCodeAt(0)};`);
}

function consentPage(details: ConsentDescription, handle: string): string {
  const name = escapeHtml(details.clientName);
  const publisher = details.clientDomain
    ? `Published by <strong>${escapeHtml(details.clientDomain)}</strong>.`
    : 'This app registered itself; its name is not independently verified.';
  const redirect = escapeHtml(details.redirectHost);
  const scopes =
    details.scope.length === 0
      ? '<p>No additional OAuth scopes were requested.</p>'
      : details.scope
          .map(
            (scope) =>
              `<label><input type="checkbox" name="scope" value="${escapeHtml(scope)}" checked> ${escapeHtml(scope)}</label><br>`,
          )
          .join('');
  const loopback = details.redirectIsLoopback
    ? '<p><strong>This sends access to an application running on this computer.</strong></p>'
    : '';

  return `<!doctype html>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Authorize ${name}</title>
<h1>Allow ${name} to access Developer?</h1>
<p>${publisher}</p>
<p>Access will be returned to <strong>${redirect}</strong>.</p>
${loopback}
<form method="post">
  <input type="hidden" name="handle" value="${escapeHtml(handle)}">
  ${scopes}
  <p><button name="decision" value="approve">Allow</button> <button name="decision" value="deny">Deny</button></p>
</form>`;
}

function localAuthorizationError(error: AuthorizationError | CimdFetchError): Response {
  const message =
    error instanceof AuthorizationError ? error.description : 'This OAuth client could not be verified.';
  return new Response(escapeHtml(message), {
    status: 400,
    headers: { 'Content-Type': 'text/plain; charset=utf-8' },
  });
}

async function authorize(
  request: Request,
  env: OAuthEnvironment,
): Promise<Response> {
  const identity = await verifyAccess(request, 'authorize', env);
  if (!identity) return Response.json({ error: 'Forbidden' }, { status: 403 });

  const oauth = authorizationServer(env).getOAuthApi(env);
  try {
    if (request.method === 'GET') {
      const authRequest = await oauth.parseAuthRequest(request);
      const details = await oauth.describeConsent(authRequest);
      const consent = await oauth.beginConsent(authRequest);
      consent.headers.set('Content-Type', 'text/html; charset=utf-8');
      return new Response(consentPage(details, consent.handle), { headers: consent.headers });
    }

    if (request.method !== 'POST') return new Response(null, { status: 405 });

    const form = await request.formData();
    const handle = String(form.get('handle') ?? '');
    if (!handle) return new Response('Missing authorization handle', { status: 400 });

    if (form.get('decision') !== 'approve') {
      const denied = await oauth.denyConsent(request, handle);
      denied.headers.set('Location', denied.redirectTo);
      return new Response(null, { status: 302, headers: denied.headers });
    }

    const approved = await oauth.approveConsent(request, handle, {
      scope: form.getAll('scope').map(String),
    });
    const { redirectTo } = await oauth.completeAuthorization({
      request: approved.request,
      userId: identity.subject,
      metadata: {},
      scope: approved.request.scope,
      props: { subject: identity.subject },
      revokeExistingGrants: OAUTH_REVOKE_EXISTING_GRANTS,
    });
    approved.headers.set('Location', redirectTo);
    return new Response(null, { status: 302, headers: approved.headers });
  } catch (error) {
    if (error instanceof AuthorizationError && error.redirectTo) {
      return Response.redirect(error.redirectTo, 302);
    }
    if (error instanceof AuthorizationError || error instanceof CimdFetchError) {
      return localAuthorizationError(error);
    }
    throw error;
  }
}

export async function routeOAuth(
  request: Request,
  env: OAuthEnvironment,
  ctx: ExecutionContext,
): Promise<Response> {
  const url = new URL(request.url);
  if (url.pathname === '/' && request.headers.has('Origin')
    && request.headers.get('Origin') !== env.PUBLIC_ORIGIN) {
    return new Response('Forbidden Origin', { status: 403 });
  }
  if (url.pathname === '/authorize') return authorize(request, env);

  if (
    url.pathname === '/' ||
    url.pathname === '/.well-known/oauth-protected-resource' ||
    url.pathname === '/.well-known/oauth-protected-resource/'
  ) {
    return resourceServer(env).fetch(request, env, ctx);
  }

  return authorizationServer(env).fetch(request, env, ctx);
}
