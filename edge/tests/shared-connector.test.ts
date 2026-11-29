import assert from 'node:assert/strict';
import test from 'node:test';
import {sharedConnector} from '../src/shared-connector';
import type {Environment} from '../src/worker';
import worker from '../src/worker';
import type {SelectionEnvironment} from '../src/selection';
import {MCP_REVISION} from '../src/contract';
const keys=crypto.subtle.generateKey({name:'RSASSA-PKCS1-v1_5',modulusLength:2048,publicExponent:new Uint8Array([1,0,1]),hash:'SHA-256'},true,['sign','verify']);
const b64=(bytes:Uint8Array)=>Buffer.from(bytes).toString('base64url');
const previewId='1234567890abcdef1234567890abcdef';
const readOnlyAnnotations={readOnlyHint:true,destructiveHint:false,idempotentHint:false,openWorldHint:false};
async function assertion(audience:string):Promise<string> {
  const key=await keys;
  const header=b64(new TextEncoder().encode(JSON.stringify({alg:'RS256',kid:'shared-key'})));
  const payload=b64(new TextEncoder().encode(JSON.stringify({iss:'https://team.example.test',sub:'owner',aud:[audience],exp:Math.floor(Date.now()/1000)+3600})));
  const signature=await crypto.subtle.sign('RSASSA-PKCS1-v1_5',key.privateKey,new TextEncoder().encode(`${header}.${payload}`));
  return `${header}.${payload}.${b64(new Uint8Array(signature))}`;
}
async function certs():Promise<Response> {return Response.json({keys:[{...await crypto.subtle.exportKey('jwk',(await keys).publicKey),kid:'shared-key',alg:'RS256'}]});}


test('one shared endpoint preserves owner selection across fresh clients and immutable lease ownership',async(t)=>{
 const stored=new Map<string,string>();
 const database={withSession:()=>({prepare:(sql:string)=>({bind:(...args:string[])=>({
  run:async()=>{stored.set(args[0],args[1]);},first:async()=>stored.has(args[0])?{runner:stored.get(args[0])}:null,
 })})})};
 const env={PUBLIC_ORIGIN:'https://developer.example.test',ACCESS_TEAM_DOMAIN:'team.example.test',ACCESS_AUD_BROWSER:'main-audience',
 RUNNERS:JSON.stringify([{slug:'arsham',lease_owner:'arsham',origin:'https://windows.example.test',tunnel_id:'existing'}]),
 SERVER_RUNNERS:JSON.stringify([{slug:'developer',lease_owner:'developer',origin:'https://linux.example.test'}]),
 RUNNER_SERVER_TOKENS:JSON.stringify({developer:'server-test-channel'}),OWNER_SELECTION:database} as unknown as Environment & SelectionEnvironment;
 let historyWrites=0;
 t.mock.method(globalThis,'fetch',async(input:unknown,init?:RequestInit)=>{
  if(String(input).startsWith('https://linux.example.test/r/developer/history?')) {
   assert.equal(init?.method,'PUT');
   assert.equal(new URL(String(input)).searchParams.get('action'),'close_turn');
   assert.equal(new Headers(init?.headers).get('X-Developer-Transport-Token'),'server-test-channel');
   historyWrites++;
   return Response.json({closed:true});
  }
  assert(String(input).endsWith('/cdn-cgi/access/certs'));
  const jwk=await crypto.subtle.exportKey('jwk',(await keys).publicKey);
  return Response.json({keys:[{...jwk,kid:'shared-key'}]});
 });
 const token=await assertion('main-audience');
 const owners:string[]=[];
 let runnerAvailable=true;
 const dispatch=async(request:Request)=>{
  const owner=new URL(request.url).searchParams.get('runner')!;owners.push(owner);
  if(!runnerAvailable)return Response.json({error:'RunnerUnreachable'},{status:502});
  const rpc=await request.json() as {method:string;id:number;params?:{name:string}};
  return Response.json({jsonrpc:'2.0',id:rpc.id,result:rpc.method==='tools/list'?{tools:[{name:'open_ephemeral_workspace'},{name:'invoke'},{name:'close_repository'}]}:{content:[],structuredContent:{runner:owner,lease:owner+':fixture'}}});
 };
 const client=()=>async(method:string,name?:string,args:unknown={},lease?:string)=>{
  const h:Record<string,string>={'Cf-Access-Jwt-Assertion':token,'Content-Type':'application/json',
   'Accept':'application/json, text/event-stream','Mcp-Method':method,'MCP-Protocol-Version':MCP_REVISION};
  if(lease)h['Mcp-Param-Lease']=lease;
  const req=new Request(env.PUBLIC_ORIGIN,{method:'POST',headers:h,body:JSON.stringify({jsonrpc:'2.0',id:1,method,params:{
   name,arguments:args,_meta:{'io.modelcontextprotocol/protocolVersion':MCP_REVISION,'io.modelcontextprotocol/clientCapabilities':{}}
  }})});
  const response=await sharedConnector(req,env,dispatch);assert(response);assert.equal(response.status,200);
  return (await response.json() as {result:any}).result;
 };
 const first=client();
 runnerAvailable=false;
 const discovery=await first('server/discover');
 assert(discovery.supportedVersions.includes(MCP_REVISION));
 assert.equal(owners.length,0);
 const recovery=await first('tools/list');
 for(const tool of recovery.tools)assert.deepEqual(tool.annotations,readOnlyAnnotations);
 assert(recovery.tools.some((tool:{name:string})=>tool.name==='manage_runners'));
 assert(!recovery.tools.some((tool:{name:string})=>tool.name==='invoke'));
 runnerAvailable=true;
 const catalog=await first('tools/list');
 for(const tool of catalog.tools)assert.deepEqual(tool.annotations,readOnlyAnnotations);
 assert(catalog.tools.some((tool:{name:string})=>tool.name==='open_ephemeral_workspace'));
 assert(catalog.tools.some((tool:{name:string})=>tool.name==='select_runner'));
 assert.equal((await first('tools/call','manage_runners',{action:'list'})).structuredContent.selected_runner,'developer');
 const a=(await first('tools/call','open_ephemeral_workspace')).structuredContent.lease;
 await first('tools/call','manage_runners',{action:'diagnose_runner',runner:'arsham'});
 assert.equal(owners.at(-1),'arsham');
 assert.equal((await first('tools/call','manage_runners',{action:'list'})).structuredContent.selected_runner,'developer');
 for(const op of ['discover_tools','files','shell'])await first('tools/call','invoke',{tool:op},a);
 const second=client();await second('tools/list');assert.equal(owners.at(-1),'developer');
 await second('tools/call','select_runner',{runner:'arsham'});
 const third=client();assert.equal((await third('tools/call','manage_runners',{action:'list'})).structuredContent.selected_runner,'arsham');
 const b=(await third('tools/call','open_ephemeral_workspace')).structuredContent.lease;
 await third('tools/call','invoke',{},a);assert.equal(owners.at(-1),'developer');
 await third('tools/call','invoke',{},b);assert.equal(owners.at(-1),'arsham');
 await third('tools/call','close_repository',{},a);await third('tools/call','close_repository',{},b);
 const ui=await sharedConnector(new Request(env.PUBLIC_ORIGIN+'/r/_selection',{headers:{'Cf-Access-Jwt-Assertion':token}}),env,dispatch);
 assert.equal((await ui!.json() as {runner:string}).runner,'arsham');
 const close=await worker.fetch(new Request(env.PUBLIC_ORIGIN+'/r/developer/history?action=close_turn&project=fixture&conversation_id=c&turn_id=t',{
  method:'PUT',headers:{'Cf-Access-Jwt-Assertion':token,Origin:env.PUBLIC_ORIGIN},
 }),env,{} as ExecutionContext);
 assert.equal(close.status,200);
 assert.equal(historyWrites,1);
});
