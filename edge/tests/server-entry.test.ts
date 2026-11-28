import assert from 'node:assert/strict';
import test from 'node:test';
import entry from '../src/server-entry';
import type {Environment} from '../src/worker';

const env={
  PUBLIC_ORIGIN:'https://public.example.test',
  RUNNERS:JSON.stringify([{slug:'windows',lease_owner:'windows',origin:'https://windows.example.test',tunnel_id:'existing'}]),
  SERVER_RUNNERS:JSON.stringify([{slug:'linux',lease_owner:'linux',origin:'https://linux.example.test'}]),
} as Environment;
const ctx={} as ExecutionContext;

for(const [name,path,headers] of [
  ['connection query','/?runner=windows',{}],
  ['owner route','/r/windows/artifacts',{}],
  ['explicit runner','/',{'Mcp-Param-Runner':'windows'}],
  ['lease ownership','/',{'Mcp-Param-Lease':'windows:00000000-0000-4000-8000-000000000001','Mcp-Param-Runner':'linux'}],
] as const) {
  test(`temporary Windows dispatch preserves ${name} request without interpreting product data`,async(t)=>{
    const request=new Request('https://public.example.test'+path,{method:'POST',headers,body:'opaque unchanged body'});
    let calls=0;
    t.mock.method(globalThis,'fetch',async()=>{assert.fail('Legacy dispatch must use its service binding, not same-zone HTTP');});
    const selectedEnv={...env,ASSETS:{fetch:async(input:Request)=>{
      calls++;assert.equal(input,request);
      assert.equal(await (input as Request).text(),'opaque unchanged body');
      return new Response('legacy result');
    }}};
    const response=await entry.fetch(request,selectedEnv,ctx);
    assert.equal(await response.text(),'legacy result');assert.equal(calls,1);
  });
}

test('unknown machine never dispatches to the legacy Worker',async(t)=>{
  t.mock.method(globalThis,'fetch',async()=>{assert.fail('Unknown owner must not select a fallback');});
  const response=await entry.fetch(new Request('https://public.example.test/r/missing/artifacts'),env,ctx);
  assert.equal(response.status,403);
});
