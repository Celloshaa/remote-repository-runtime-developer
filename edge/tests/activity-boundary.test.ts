import assert from 'node:assert/strict';
import test from 'node:test';
import worker from '../src/worker';
import { routeOwnerActivity } from '../src/routing';
import type { Environment } from '../src/worker';
const env = { PUBLIC_ORIGIN: 'https://example.test' } as Environment;
const ctx = {waitUntil() {}} as unknown as ExecutionContext;
test('owner Activity never accepts a public OAuth bearer in place of browser Access', async () => {
  for (const method of ['GET','PUT','DELETE']) {
    const response=await worker.fetch(new Request('https://example.test/r/runner/activity?project=%2Fprivate', {method,headers:{Authorization:'Bearer oauth-resource-token',Origin:env.PUBLIC_ORIGIN}}),env,ctx);
    assert.equal(response.status,403);
  }
  const invalid=await worker.fetch(new Request('https://example.test/r/runner/activity',{method:'POST'}),env,ctx);
  assert.equal(invalid.status,405);assert.equal(invalid.headers.get('Allow'),'GET, PUT, DELETE');
});
test('Activity PUT forwards its owner setting body through the existing tunnel boundary', async () => {
  const original=globalThis.fetch;
  const runtime={...env,RUNNERS:JSON.stringify([{slug:'runner',lease_owner:'fixture-user',origin:'https://runner.example.test',tunnel_id:'fixture-tunnel'}]),RUNNER_ACCESS_CLIENT_ID:'service-id',RUNNER_ACCESS_CLIENT_SECRET:'service-secret'} as Environment;
  globalThis.fetch=async (input,options)=>{
    assert.equal(String(input),'https://runner.example.test/r/runner/activity?project=project');
    assert.equal(options?.method,'PUT');assert.equal(options?.redirect,'manual');
    const headers=new Headers(options?.headers);assert.equal(headers.get('Origin'),env.PUBLIC_ORIGIN);assert.equal(headers.get('Content-Type'),'application/json');
    assert.equal(await new Response(options?.body).text(),'{"enabled":false}');
    return Response.json({enabled:false});
  };
  try {
    const response=await routeOwnerActivity(new Request('https://example.test/r/runner/activity?project=project',{method:'PUT',headers:{Origin:env.PUBLIC_ORIGIN,'Content-Type':'application/json'},body:'{"enabled":false}'}),runtime,'runner');
    assert.equal(response.status,200);
  } finally {globalThis.fetch=original;}
});
test('Activity forwarding uses the existing tunnel service credential and strips provider cookies/redirects', async () => {
  const original=globalThis.fetch;
  const runtime={...env,RUNNERS:JSON.stringify([{slug:'runner',lease_owner:'fixture-user',origin:'https://runner.example.test',tunnel_id:'fixture-tunnel'}]),RUNNER_ACCESS_CLIENT_ID:'service-id',RUNNER_ACCESS_CLIENT_SECRET:'service-secret'} as Environment;
  let seen=false;
  globalThis.fetch=async (input,options)=>{
    assert.equal(String(input),'https://runner.example.test/r/runner/activity?project=%2Fprivate');
    assert.equal(options?.method,'GET');assert.equal(options?.redirect,'manual');
    const headers=new Headers(options?.headers);assert.equal(headers.get('CF-Access-Client-Secret'),'service-secret');assert.equal(headers.get('Authorization'),null);
    seen=true;return new Response('{}',{headers:{'Content-Type':'application/json','Set-Cookie':'private-cookie','X-Internal':'secret'}});
  };
  try {
    const response=await routeOwnerActivity(new Request('https://example.test/r/runner/activity?project=%2Fprivate'),runtime,'runner');
    assert.equal(response.status,200);assert.equal(response.headers.get('Set-Cookie'),null);assert.equal(response.headers.get('X-Internal'),null);assert.equal(response.headers.get('Cache-Control'),'no-store');assert.ok(seen);
    globalThis.fetch=async()=>Response.redirect('https://private-access.example.test',302);
    assert.equal((await routeOwnerActivity(new Request('https://example.test/r/runner/activity'),runtime,'runner')).status,502);
  } finally {globalThis.fetch=original;}
});
