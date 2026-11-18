import assert from 'node:assert/strict';
import test from 'node:test';
import { CONTRACT_HEADER, CONTRACT_IDENTITY, CONTRACT_SHA256, MCP_REVISION, SERVER_DISCOVER_RESULT } from '../src/contract';
import { routePublicMcp, routeMachineConnection, type RoutingEnvironment } from '../src/routing';
const env = {RUNNERS:JSON.stringify([{slug:'runner',lease_owner:'runner',origin:'https://runner.example.test',tunnel_id:'fixture'}]),RUNNER_ACCESS_CLIENT_ID:'service-id',RUNNER_ACCESS_CLIENT_SECRET:'service-secret',CLOUDFLARE_API_TOKEN:'machine-token'} as RoutingEnvironment;
function request() { return new Request('https://public.example.test/', {method:'POST',headers:{'Content-Type':'application/json',Accept:'application/json, text/event-stream','MCP-Protocol-Version':MCP_REVISION,'Mcp-Method':'tools/call','Mcp-Name':'open_repository','Mcp-Param-Runner':'runner'},body:'{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"open_repository","arguments":{"runner":"runner","repository":"repo","user_prompt":"exact prompt"}}}'}); }
for (const changed of ['contract_sha256','release_version','mcp_revision'] as const) {
 test(`incompatible ${changed} fails before repository dispatch`,async(t)=>{
  const calls:string[]=[];
  t.mock.method(globalThis,'fetch',async(input:unknown,init?:RequestInit)=> {calls.push(String(input));const rpc=JSON.parse(String(init?.body));assert.equal(rpc.method,'server/discover');return Response.json({jsonrpc:'2.0',id:rpc.id,result:{...SERVER_DISCOVER_RESULT,capabilities:{...SERVER_DISCOVER_RESULT.capabilities,extensions:{'ir.7x0.developer/contractGeneration':{...CONTRACT_IDENTITY,[changed]:'stale'}}}}});});
  const result=await routePublicMcp(request(),env);
  assert.equal(result.status,409);assert.equal((await result.json()).error,'ContractGenerationMismatch');
  assert.deepEqual(calls,['https://runner.example.test/r/runner']);
 });
}
test('compatible dispatch preserves body and pins the checked contract',async(t)=>{
 const original=request();const body=await original.clone().text();let posts=0;
 t.mock.method(globalThis,'fetch',async(input:unknown,init?:RequestInit)=>{
  if(new Headers(init?.headers).get('Mcp-Method') === 'server/discover') return Response.json({jsonrpc:'2.0',id:JSON.parse(String(init?.body)).id,result:SERVER_DISCOVER_RESULT});
  posts++;assert.equal(await new Response(init?.body).text(),body);
  assert.equal(new Headers(init?.headers).get(CONTRACT_HEADER),CONTRACT_SHA256);
  return Response.json({error:'ContractGenerationMismatch'},{status:409});
 });
 const result=await routePublicMcp(original,env);
 assert.equal(result.status,409);assert.equal(posts,1);assert.equal((await result.json()).error,'ContractGenerationMismatch');
});
test('authenticated candidate readiness obtains Edge identity without probing the serving Runner',async(t)=>{
 t.mock.method(globalThis,'fetch',async()=>{assert.fail('identity must not depend on serving Runner readiness');});
 const url='https://public.example.test/r/runner/connection-machine?contract=identity';
 const denied=await routeMachineConnection(new Request(url),env,'runner');assert.equal(denied.status,403);
 const result=await routeMachineConnection(new Request(url,{headers:{Authorization:'Bearer machine-token'}}),env,'runner');
 assert.equal(result.status,200);assert.deepEqual(await result.json(),CONTRACT_IDENTITY);
});
