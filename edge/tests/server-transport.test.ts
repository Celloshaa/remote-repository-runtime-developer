import assert from 'node:assert/strict';
import test from 'node:test';
import { runnerMappings, runnerTransportHeaders } from '../src/runners';
import { routeMachineConnection, routeOwnerArtifacts, routeOwnerConnection } from '../src/routing';
import { SERVER_DISCOVER_RESULT } from '../src/contract';

const env = {
  RUNNERS: JSON.stringify([{slug:'windows',lease_owner:'windows',origin:'https://windows.example.test',tunnel_id:'existing-tunnel'}]),
  SERVER_RUNNERS: JSON.stringify([{slug:'linux',lease_owner:'linux',origin:'https://linux.example.test'}]),
  RUNNER_SERVER_TOKENS: JSON.stringify({linux:'linux-test-transport-token'}),
  RUNNER_ACCESS_CLIENT_ID:'existing-service-id', RUNNER_ACCESS_CLIENT_SECRET:'existing-service-secret',
  CLOUDFLARE_ACCOUNT_ID:'account', CLOUDFLARE_API_TOKEN:'api-test-token', WORKER_SCRIPT:'worker',
};

test('Server machine health requires its scoped credential, not the Cloudflare owner token',async(t)=>{
  t.mock.method(globalThis,'fetch',async()=>{assert.fail('Identity check does not probe the Runner');});
  const url='https://public.example.test/r/linux/connection-machine?contract=identity';
  const broad=await routeMachineConnection(new Request(url,{headers:{Authorization:'Bearer api-test-token'}}),env,'linux');
  assert.equal(broad.status,403);
  const scoped=await routeMachineConnection(new Request(url,{headers:{Authorization:'Bearer linux-test-transport-token'}}),env,'linux');
  assert.equal(scoped.status,200);
});

test('server registration carries no Tunnel identity and preserves legacy registration', () => {
  const bindings=runnerMappings(env);
  assert.equal(bindings.length,2);
  assert.equal(bindings[0].tunnel_id,'existing-tunnel');
  assert.equal(bindings[1].transport,'server');
  assert.equal('tunnel_id' in bindings[1],false);
  assert.deepEqual(runnerTransportHeaders(env,'windows'),{'CF-Access-Client-Id':'existing-service-id','CF-Access-Client-Secret':'existing-service-secret'});
  assert.deepEqual(runnerTransportHeaders(env,'linux'),{'X-Developer-Transport-Token':'linux-test-transport-token'});
});

test('unknown machine or missing server credential fails without another transport', () => {
  assert.throws(()=>runnerTransportHeaders(env,'absent'),/mapping is absent/);
  assert.throws(()=>runnerTransportHeaders({...env,RUNNER_SERVER_TOKENS:'{}'},'linux'),/credential is unavailable/);
});

test('machine ownership collisions across transports are rejected', () => {
  assert.throws(()=>runnerMappings({...env,SERVER_RUNNERS:JSON.stringify([{slug:'linux',lease_owner:'windows',origin:'https://linux.example.test'}])}),/unique across transports/);
});

test('server registry rejects caller credentials, URL paths and Tunnel-shaped records', () => {
  for(const entry of [
    {slug:'linux',lease_owner:'linux',origin:'https://u:p@linux.example.test'},
    {slug:'linux',lease_owner:'linux',origin:'https://linux.example.test/path'},
    {slug:'linux',lease_owner:'linux',origin:'https://linux.example.test',tunnel_id:'fake'},
  ]) assert.throws(()=>runnerMappings({...env,SERVER_RUNNERS:JSON.stringify([entry])}),/exact slug/);
});

test('server owner probe uses authenticated HTTPS without querying Tunnel APIs',async(t)=>{
  let calls=0;
  t.mock.method(globalThis,'fetch',async(input:unknown,init?:RequestInit)=>{
    calls++;
    assert.equal(String(input),'https://linux.example.test/r/linux');
    const headers=new Headers(init?.headers);
    assert.equal(headers.get('X-Developer-Transport-Token'),'linux-test-transport-token');
    assert.equal(headers.has('CF-Access-Client-Secret'),false);
    const rpc=JSON.parse(String(init?.body));
    return Response.json({jsonrpc:'2.0',id:rpc.id,result:SERVER_DISCOVER_RESULT});
  });
  const response=await routeOwnerConnection(new Request('https://public.example.test/r/linux/connection?diagnostics=tunnel'),env,'linux');
  assert.equal(response.status,200);
  const health=await response.json() as {state:string;layers:{tunnel:{state:string}}};
  assert.equal(health.state,'online');
  assert.equal(health.layers.tunnel.state,'not_configured');
  assert.ok(calls>0);
});

test('server artifact stream uses the same scoped transport credential',async(t)=>{
  t.mock.method(globalThis,'fetch',async(input:unknown,init?:RequestInit)=>{
    assert.equal(String(input),'https://linux.example.test/r/linux/artifacts/content?id=registered');
    const headers=new Headers(init?.headers);
    assert.equal(headers.get('X-Developer-Transport-Token'),'linux-test-transport-token');
    assert.equal(headers.has('CF-Access-Client-Secret'),false);
    return new Response('artifact bytes',{headers:{'Content-Type':'text/plain','X-Content-Type-Options':'nosniff'}});
  });
  const response=await routeOwnerArtifacts(new Request('https://public.example.test/r/linux/artifacts/content?id=registered'),env,'linux');
  assert.equal(await response.text(),'artifact bytes');
});
