import assert from 'node:assert/strict';
import test from 'node:test';
import entry from '../src/server-entry';
import type {Environment} from '../src/worker';

const env={
  PUBLIC_ORIGIN:'https://public.example.test',
  RUNNERS:JSON.stringify([{slug:'windows',lease_owner:'windows',origin:'https://windows.example.test',tunnel_id:'existing'}]),
  SERVER_RUNNERS:JSON.stringify([{slug:'linux',lease_owner:'linux',origin:'https://linux.example.test'}]),
  ASSETS: {fetch: async () => new Response('owner UI')},
  LEGACY_WINDOWS: {fetch: async () => {assert.fail('Unexpected legacy dispatch');}},
} as Environment & {LEGACY_WINDOWS: {fetch(request:Request):Promise<Response>}};
const ctx={} as ExecutionContext;

for(const [name,path,headers] of [
  ['owner route','/r/windows/artifacts',{}],
  ['explicit runner','/r/windows',{'Mcp-Param-Runner':'windows'}],
  ['lease ownership','/r/windows',{'Mcp-Param-Lease':'windows:00000000-0000-4000-8000-000000000001','Mcp-Param-Runner':'linux'}],
] as const) {
  test(`temporary Windows dispatch preserves ${name} request without interpreting product data`,async(t)=>{
    const request=new Request('https://public.example.test'+path,{method:'POST',headers,body:'opaque unchanged body'});
    let calls=0;
    t.mock.method(globalThis,'fetch',async()=>{assert.fail('Legacy dispatch must use its service binding, not same-zone HTTP');});
    const selectedEnv={...env,LEGACY_WINDOWS:{fetch:async(input:Request)=>{
      calls++;assert.equal(input,request);
      assert.equal(await (input as Request).text(),'opaque unchanged body');
      return new Response('legacy result');
    }}};
    const response=await entry.fetch(request,selectedEnv,ctx);
    assert.equal(await response.text(),'legacy result');assert.equal(calls,1);
  });
}

test('Windows connection discovery and calls reach the legacy authenticated Runner route',async()=>{
  const paths:string[]=[];
  const selectedEnv={...env,LEGACY_WINDOWS:{fetch:async(input:Request)=>{
    paths.push(new URL(input.url).pathname);
    assert.equal(input.headers.get('Origin'),env.PUBLIC_ORIGIN);
    assert.equal(input.headers.get('Cf-Access-Jwt-Assertion'),'unchanged-assertion');
    assert.equal(await input.text(),'opaque body');
    return new Response('runner');
  }}};
  for(const method of ['server/discover','tools/list','tools/call','tools/list']) {
    const response=await entry.fetch(new Request(`${env.PUBLIC_ORIGIN}/?runner=windows`,{
      method:'POST',body:'opaque body',headers:{'Mcp-Method':method,'Cf-Access-Jwt-Assertion':'unchanged-assertion'},
    }),selectedEnv,ctx);
    assert.equal(await response.text(),'runner');
  }
  assert.deepEqual(paths,Array(4).fill('/r/windows'));
});

test('Windows public dispatch refuses a foreign Origin',async()=>{
  const response=await entry.fetch(new Request(`${env.PUBLIC_ORIGIN}/?runner=windows`,{
    method:'POST',headers:{Origin:'https://other.example.test'},
  }),env,ctx);
  assert.equal(response.status,403);
});

test('unknown machine never dispatches to the legacy Worker',async(t)=>{
  t.mock.method(globalThis,'fetch',async()=>{assert.fail('Unknown owner must not select a fallback');});
  const response=await entry.fetch(new Request('https://public.example.test/r/missing/artifacts'),env,ctx);
  assert.equal(response.status,403);
});

test('machine-qualified MCP connection rejects a foreign Runner or lease before dispatch',async(t)=>{
  t.mock.method(globalThis,'fetch',async()=>{assert.fail('Conflicting selectors must not reach a Runner');});
  for(const headers of [
    {'Mcp-Param-Runner':'windows'},
    {'Mcp-Param-Lease':'windows:00000000-0000-4000-8000-000000000001'},
    {'Mcp-Param-Lease':'windows%3A00000000-0000-4000-8000-000000000001'},
  ]) {
    const response=await entry.fetch(new Request('https://public.example.test/?runner=linux',{
      method:'POST',headers:new Headers(Object.entries(headers).map(([name,value])=>[name,value??''])),
    }),env,ctx);
    assert.equal(response.status,409);
    assert.deepEqual(await response.json(),{error:'MachineSelectionConflict'});
  }
});

test('owner assets are served from the current UI bundle', async () => {
  const response = await entry.fetch(new Request('https://public.example.test/_assets/owner.js'), env, ctx);
  assert.equal(await response.text(), 'owner UI');
});
