import assert from 'node:assert/strict';
import test from 'node:test';
import { operationalHealth, observeConnectionHealth, type ConnectionHealthSnapshot } from '../src/api/connection.ts';

const health = (): ConnectionHealthSnapshot => ({
  kind:'connection_health',runner:'fixture',state:'online',summary:'Public MCP verified',remote_configured:true,
  layers:Object.fromEntries(['host','agent','runner','edge','tunnel','auth','mcp','network','runtime']
    .map(layer=>[layer,{state:'ready',message:`${layer} verified`}])) as ConnectionHealthSnapshot['layers'],
  runtime_targets:[],actions:[],evidence:{cloudflare_observability:'ready'},
});
test('Online requires public path and runtime; local control never substitutes',()=>{
  const ready=operationalHealth(health(),null,false,null);
  assert.equal(ready.label,'Online');
  assert.equal(ready.detail,'MCP healthy');
  for(const layer of ['runner','tunnel','edge','auth','mcp','network','runtime'] as const){
    const value=health();value.layers[layer]={state:'unknown',message:'Not verified'};
    assert.notEqual(operationalHealth(value,null,false,null).label,'Online',layer);
  }
  const local=health();local.state='local_only';local.remote_configured=false;
  assert.equal(operationalHealth(local,null,false,null).label,'Needs setup/attention');
  assert.equal(operationalHealth(health(),'Connection unavailable',false,null).label,'Offline');
  const authLike=operationalHealth(health(),'HTTP 401 Unauthorized',false,null);
  assert.equal(authLike.label,'Needs attention');
  assert.equal(authLike.detail,'Connection verification failed.');
  assert.doesNotMatch(`${authLike.label} ${authLike.detail}`,/authentication required|sign in/i);
});
test('proxy, Tunnel/Edge and Runner/public MCP diagnoses stay distinct',()=>{
  const layer={state:'failed' as const,message:'HTTP proxy rejected authentication'};
  const proxy=operationalHealth(health(),null,false,{mode:'manual',application_http:layer,windows_host:layer,wsl:layer,tunnel:layer});
  assert.equal(proxy.label,'Degraded');assert.match(proxy.detail,/manual proxy mode.*proxy rejected/);
  for(const name of ['tunnel','edge','runner','mcp'] as const){
    const value=health();value.layers[name]={state:'offline',message:`${name} unavailable`};
    assert.match(operationalHealth(value,null,false,null).detail,new RegExp(name+':'));
  }
});
test('shared observer retains one existing cadence and cleans up listeners',()=>{
  const previousWindow=globalThis.window;const previousDocument=globalThis.document;
  let callback:(()=>void)|undefined;let refreshed=0;let cleared=false;const listeners=new Map<string,()=>void>();
  Object.assign(globalThis,{window:{setInterval:(fn:()=>void,ms:number)=>{assert.equal(ms,30_000);callback=fn;return 1;},clearInterval:()=>{cleared=true;},addEventListener:(name:string,fn:()=>void)=>listeners.set(name,fn),removeEventListener:(name:string)=>listeners.delete(name)},document:{visibilityState:'visible',addEventListener:(name:string,fn:()=>void)=>listeners.set(name,fn),removeEventListener:(name:string)=>listeners.delete(name)}});
  try{
    const stop=observeConnectionHealth(()=>refreshed++);callback!();assert.equal(refreshed,1);
    (globalThis.document as unknown as {visibilityState:string}).visibilityState='hidden';callback!();assert.equal(refreshed,1);
    stop();assert.equal(cleared,true);assert.equal(listeners.size,0);
  }finally{Object.assign(globalThis,{window:previousWindow,document:previousDocument});}
});
