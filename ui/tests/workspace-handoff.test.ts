import assert from 'node:assert/strict';
import test from 'node:test';
import { handoffWorkspace, SourceUnavailable, syncBlock } from '../src/features/workspace/handoff.ts';
import type { HandoffPorts } from '../src/features/workspace/handoff.ts';
import type { ManageProjectsOutputRepositorySyncStatus as SyncStatus, OpenRepositoryOutput } from '../src/types/contract.ts';
const status = (overrides: Partial<SyncStatus> = {}): SyncStatus => ({kind:'repository_sync_status', state:'ready', reason:'clean',canonical_origin:'https://github.com/example/repo.git',project:'repo',repository:'/repo',branch:'main',upstream:'refs/remotes/origin/main',dirty:false,ahead:0,behind:0,active_operations:false,lease_held:false,...overrides});
const input = {source:'source', target:'target', project:'repo', cachedIdentity:status(), allowSourceUnverified:false};
function fixture(source: SyncStatus, target: SyncStatus) {
 const actions: string[]=[];let closed=false;let currentSource=source;let currentTarget=target;
 const ports:HandoffPorts={
  inspect:async(runner)=>{actions.push(`${runner}:inspect`);return runner==='source'?{...currentSource,lease_held:!closed}:currentTarget;},
  fetchRepository:async(runner)=>{actions.push(`${runner}:fetch`);},
  clone:async(runner)=>{actions.push(`${runner}:clone`);currentTarget=status();return {project:'repo'};},
  pushRepository:async(runner)=>{actions.push(`${runner}:push`);if(runner==='source')currentSource=status();},
  pull:async(runner)=>{actions.push(`${runner}:pull`);currentTarget=status();},
  closeSource:async()=>{actions.push('source:end');closed=true;},
  openTarget:async()=>{actions.push('target:start');return {lease:'target:00000000-0000-4000-8000-000000000001',repository:'/target',project:'repo'} as OpenRepositoryOutput;},
  progress:()=>{},
 };return {ports,actions};
}
test('unsafe source/target state families block without destructive Git action',async()=>{
 const sourceFamily=[
  status({dirty:true}),status({ahead:1,behind:1}),status({upstream:null}),
  status({active_operations:true}),status({canonical_origin:null}),status({branch:null}),status({ahead:null}),
 ];
 for(const unsafe of sourceFamily){
  assert(syncBlock(unsafe,'source'));const f=fixture(unsafe,status());
  const result=await handoffWorkspace(input,f.ports);assert.equal(result.state,'blocked');assert(result.reason);
  assert(!f.actions.includes('target:start'));assert(!f.actions.some(a=>/commit|push|reset|rebase|merge|discard/.test(a)));
  assert(!f.actions.includes('source:end'));
 }
 const targetFamily=[...sourceFamily,status({ahead:1})];
 for(const unsafe of targetFamily){
  assert(syncBlock(unsafe,'target'));const f=fixture(status(),unsafe);
  const result=await handoffWorkspace(input,f.ports);assert.equal(result.state,'blocked');assert(result.reason);
  assert(!f.actions.includes('target:start'));assert(!f.actions.some(a=>/commit|push|reset|rebase|merge|discard/.test(a)));
 }
});
test('clean committed-ahead source is safely published before source closure',async()=>{
 const f=fixture(status({state:'blocked',reason:'ahead',ahead:2}),status());
 const r=await handoffWorkspace(input,f.ports);
 assert.equal(r.state,'ready');
 assert(f.actions.includes('source:push'));
 assert(f.actions.indexOf('source:fetch')<f.actions.indexOf('source:push'));
 assert(f.actions.indexOf('source:push')<f.actions.indexOf('source:end'));
 assert(f.actions.indexOf('source:end')<f.actions.indexOf('target:start'));
});
test('missing target clones after source closure and opens a new target handle',async()=>{
 const f=fixture(status(),status({state:'missing',project:null,repository:null}));const r=await handoffWorkspace(input,f.ports);
 assert.equal(r.state,'ready');assert.equal(r.targetSession?.lease,'target:00000000-0000-4000-8000-000000000001');
 assert(f.actions.indexOf('source:end')<f.actions.indexOf('target:clone'));assert(f.actions.indexOf('target:fetch')<f.actions.indexOf('target:start'));
});
test('only a clean matching behind target emits fast-forward pull',async()=>{
 const f=fixture(status(),status({state:'behind',behind:2}));const r=await handoffWorkspace(input,f.ports);
 assert.equal(r.state,'ready');assert(f.actions.includes('target:pull'));assert(f.actions.indexOf('source:end')<f.actions.indexOf('target:pull'));
 for(const variant of [{branch:'feature'},{upstream:'refs/remotes/origin/other'},{canonical_origin:'https://github.com/else/repo.git'},{lease_held:true}]){
  const b=fixture(status(),status(variant));assert.equal((await handoffWorkspace(input,b.ports)).state,'blocked');assert(!b.actions.includes('target:pull'));
 }
});
test('source-unavailable needs verified identity and explicit continuation; never claims source closure',async()=>{
 const f=fixture(status(),status());f.ports.inspect=async runner=>{if(runner==='source')throw new SourceUnavailable('offline');return status();};
 assert.equal((await handoffWorkspace(input,f.ports)).state,'source-unverified');assert.deepEqual(f.actions,[]);
 assert.equal((await handoffWorkspace({...input,cachedIdentity:null},f.ports)).state,'blocked');
 const accepted=await handoffWorkspace({...input,allowSourceUnverified:true},f.ports);
 assert.equal(accepted.state,'ready');assert.equal(accepted.sourceUnverified,true);assert(!f.actions.includes('source:end'));assert.match(accepted.reason,/unverified/);
});
test('ordinary Git/auth errors cannot turn into source-unverified fallback',async()=>{
 const f=fixture(status(),status());f.ports.fetchRepository=async()=>{throw new Error('Git auth failed');};
 assert.equal((await handoffWorkspace({...input,allowSourceUnverified:true},f.ports)).state,'blocked');assert(!f.actions.includes('source:end'));
});
test('closure conflict and post-fetch branch drift cannot open target',async()=>{
 const f=fixture(status(),status());f.ports.closeSource=async()=>{throw new Error('ExecutionInProgress');};assert.equal((await handoffWorkspace(input,f.ports)).state,'blocked');assert(!f.actions.includes('target:start'));
 const drift=fixture(status(),status());let reads=0;const inspect=drift.ports.inspect;drift.ports.inspect=async(r,s)=>r==='source'&&++reads===2?status({branch:'changed'}):inspect(r,s);
 assert.equal((await handoffWorkspace(input,drift.ports)).state,'blocked');assert(!drift.actions.includes('source:end'));
});
