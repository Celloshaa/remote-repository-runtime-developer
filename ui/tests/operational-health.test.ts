import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { operationalHealth, type ConnectionHealthSnapshot } from '../src/api/connection.ts';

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
test('shared owner observer refreshes connection state by domain without polling cadence',()=>{
  const app=readFileSync('ui/src/app/App.tsx','utf8');
  const live=readFileSync('ui/src/api/live.ts','utf8');
  const store=readFileSync('ui/src/app/store.ts','utf8');

  assert.match(app,/observeOwnerState\(runner/);
  assert.match(app,/onChanged: change => store\.refreshLiveState\(change\.domains\)/);
  assert.match(live,/observeDesktopOwner\(runner/);
  assert.match(store,/requested\.has\('connection'\)/);
  assert.match(store,/tasks\.push\(loadConnectionHealth\(true\)\)/);
  assert.doesNotMatch(app+live+store,/setInterval\([^)]*30_000|PeriodicTimer/);
});
