import assert from 'node:assert/strict';
import test from 'node:test';
import worker, { type Environment } from '../src/worker';
import { routeOwnerCredentials } from '../src/routing';

const env = {
  PUBLIC_ORIGIN:'https://owner.test', ACCESS_TEAM_DOMAIN:'https://team.test', ACCESS_AUD_BROWSER:'owner-aud',
  RUNNERS:JSON.stringify([{slug:'runner',lease_owner:'fixture-user',origin:'https://runner.test',tunnel_id:'fixture'}]),
  RUNNER_ACCESS_CLIENT_ID:'service-id',RUNNER_ACCESS_CLIENT_SECRET:'service-secret',
} as Environment;
const ctx={} as ExecutionContext;

test('owner credentials use only the Runner body boundary, never redirects or upstream headers',async()=>{
  const original=globalThis.fetch;
  const body=JSON.stringify({action:'save',id:'fixture.owner',provider:'fixture',label:'Fixture',value:'full-synthetic-token'});
  let seen=0;
  globalThis.fetch=async(input,options)=>{
    assert.equal(String(input),'https://runner.test/r/runner/credentials');
    assert.equal(String(input).includes('full-synthetic-token'),false);
    assert.equal(options?.body,body);
    assert.equal(options?.redirect,'manual');
    const headers=new Headers(options?.headers);
    assert.equal(headers.get('CF-Access-Client-Secret'),'service-secret');
    assert.equal(headers.get('Origin'),env.PUBLIC_ORIGIN);
    seen++;
    return new Response('{"entries":[]}',{headers:{'Content-Type':'application/json','Set-Cookie':'private','X-Internal':'private'}});
  };
  try {
    const response=await routeOwnerCredentials(new Request('https://owner.test/r/runner/credentials',{method:'POST',headers:{Origin:env.PUBLIC_ORIGIN},body}),env,'runner');
    assert.equal(response.status,200);assert.equal(seen,1);
    assert.equal(response.headers.get('Cache-Control'),'no-store');
    assert.equal(response.headers.get('Set-Cookie'),null);assert.equal(response.headers.get('X-Internal'),null);
    globalThis.fetch=async()=>Response.redirect('https://foreign.test',302);
    assert.equal((await routeOwnerCredentials(new Request('https://owner.test/r/runner/credentials'),env,'runner')).status,502);
  } finally {globalThis.fetch=original;}
});

test('non-owner credential requests and the old machine token route never forward or disclose values',async()=>{
  const original=globalThis.fetch;let calls=0;
  globalThis.fetch=async()=>{calls++;throw new Error('must not forward');};
  try {
    for(const path of ['/r/runner/credentials','/r/_github-token','/r/_github-token-machine']) {
      const response=await worker.fetch(new Request(env.PUBLIC_ORIGIN+path),env,ctx);
      assert.ok(response.status>=400);assert.equal((await response.text()).includes('full-synthetic-token'),false);
    }
    assert.equal(calls,0);
  } finally {globalThis.fetch=original;}
});

test('verified owner still requires same origin and registered slug before forwarding',async()=>{
  const original=globalThis.fetch;
  const pair=await crypto.subtle.generateKey({name:'RSASSA-PKCS1-v1_5',modulusLength:2048,publicExponent:new Uint8Array([1,0,1]),hash:'SHA-256'},true,['sign','verify']);
  const key=await crypto.subtle.exportKey('jwk',pair.publicKey);
  const encode=(value:unknown)=>Buffer.from(JSON.stringify(value)).toString('base64url');
  const signed=encode({alg:'RS256',kid:'p2-owner'})+'.'+encode({iss:'https://team.test',aud:'owner-aud',exp:Math.floor(Date.now()/1000)+60,sub:'owner'});
  const signature=await crypto.subtle.sign('RSASSA-PKCS1-v1_5',pair.privateKey,new TextEncoder().encode(signed));
  const token=signed+'.'+Buffer.from(signature).toString('base64url');
  let forwarded=0;
  globalThis.fetch=async(input)=>{
    if(String(input)==='https://team.test/cdn-cgi/access/certs')return Response.json({keys:[{...key,kid:'p2-owner'}]});
    forwarded++;return Response.json({entries:[{value:'full-synthetic-token'}]});
  };
  const request=(path:string,origin:string,method='GET')=>new Request(env.PUBLIC_ORIGIN+path,{method,headers:{Origin:origin,'Cf-Access-Jwt-Assertion':token}});
  try {
    assert.equal((await worker.fetch(request('/r/runner/credentials','https://foreign.test','POST'),env,ctx)).status,403);
    assert.equal((await worker.fetch(request('/r/unregistered/credentials',env.PUBLIC_ORIGIN),env,ctx)).status,404);
    assert.equal(forwarded,0);
    const response=await worker.fetch(request('/r/runner/credentials',env.PUBLIC_ORIGIN),env,ctx);
    assert.equal(response.status,200);assert.equal(response.headers.get('Cache-Control'),'no-store');
    assert.ok((await response.text()).includes('full-synthetic-token'));assert.equal(forwarded,1);
  } finally {globalThis.fetch=original;}
});
