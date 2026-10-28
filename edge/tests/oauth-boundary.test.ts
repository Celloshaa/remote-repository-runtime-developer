import assert from 'node:assert/strict';
import test from 'node:test';
import { routeOAuth, OAUTH_ACCESS_TOKEN_TTL, OAUTH_REFRESH_TOKEN_TTL, OAUTH_CLIENT_REGISTRATION_TTL, OAUTH_REVOKE_EXISTING_GRANTS, type OAuthEnvironment } from '../src/oauth';
import { verifyAccess } from '../src/auth';
const env = {PUBLIC_ORIGIN:'https://example.test', ACCESS_TEAM_DOMAIN:'team.cloudflareaccess.com', ACCESS_AUD_AUTHORIZE:'owner', ACCESS_AUD_BROWSER:'browser'} as OAuthEnvironment;
const ctx = {waitUntil() {}} as unknown as ExecutionContext;
test('resource and issuer metadata advertise exact provider-native audience and PKCE', async () => {
 for (const path of ['/.well-known/oauth-protected-resource','/.well-known/oauth-authorization-server']) {
  const response = await routeOAuth(new Request(env.PUBLIC_ORIGIN+path),env,ctx);
  assert.equal(response.status,200); const metadata = await response.json() as any;
  if(metadata.resource) {assert.equal(metadata.resource,env.PUBLIC_ORIGIN);assert.deepEqual(metadata.authorization_servers,[env.PUBLIC_ORIGIN]);}
  else {assert.equal(metadata.issuer,env.PUBLIC_ORIGIN);assert.ok(metadata.code_challenge_methods_supported.includes('S256'));assert.ok(metadata.registration_endpoint);}
 }
});
test('OAuth policy keeps concurrent grants and owner-required fixed lifetimes', () => {
 assert.equal(OAUTH_REVOKE_EXISTING_GRANTS,false);
 assert.equal(OAUTH_ACCESS_TOKEN_TTL,90*24*60*60);
 assert.equal(OAUTH_REFRESH_TOKEN_TTL,365*24*60*60);
 assert.equal(OAUTH_CLIENT_REGISTRATION_TTL,365*24*60*60);
});
test('public resource rejects hostile Origin and challenges missing bearer with PRM', async () => {
 const hostile = await routeOAuth(new Request(env.PUBLIC_ORIGIN,{method:'POST',headers:{Origin:'https://evil.test'}}),env,ctx);
 assert.equal(hostile.status,403);
 const missing = await routeOAuth(new Request(env.PUBLIC_ORIGIN,{method:'POST'}),env,ctx);
 assert.equal(missing.status,401);assert.match(missing.headers.get('WWW-Authenticate')!,/resource_metadata/);
});
test('authorization owner boundary and malformed Access assertions fail closed', async () => {
 const response = await routeOAuth(new Request(env.PUBLIC_ORIGIN+'/authorize'),env,ctx);assert.equal(response.status,403);
 for(const token of ['bad',`${btoa('null')}.${btoa('null')}.AA`,`${btoa('[]')}.${btoa('{}')}.AA`]) {
  assert.equal(await verifyAccess(new Request(env.PUBLIC_ORIGIN,{headers:{'Cf-Access-Jwt-Assertion':token}}),'authorize',env),null);
 }
});
