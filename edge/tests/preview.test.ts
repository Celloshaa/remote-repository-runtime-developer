import assert from 'node:assert/strict';
import test from 'node:test';
import {previewOrigin,routePreview,type PreviewEnvironment} from '../src/preview';

const env={PUBLIC_ORIGIN:'https://developer.example.test',ACCESS_TEAM_DOMAIN:'team.example.test',ACCESS_AUD_BROWSER:'main-audience',PREVIEW_ACCESS_AUD:'preview-audience',
  RUNNERS:'[]',SERVER_RUNNERS:JSON.stringify([{slug:'linux',lease_owner:'linux',origin:'https://linux.example.test'}]),
  RUNNER_SERVER_TOKENS:JSON.stringify({linux:'transport-fixture'}),RUNNER_ACCESS_CLIENT_ID:'unused',RUNNER_ACCESS_CLIENT_SECRET:'unused'} as PreviewEnvironment;
const keys=crypto.subtle.generateKey({name:'RSASSA-PKCS1-v1_5',modulusLength:2048,publicExponent:new Uint8Array([1,0,1]),hash:'SHA-256'},true,['sign','verify']);
const b64=(bytes:Uint8Array)=>Buffer.from(bytes).toString('base64url');
const previewId='1234567890abcdef1234567890abcdef';
async function assertion(audience:string):Promise<string> {
  const key=await keys;
  const header=b64(new TextEncoder().encode(JSON.stringify({alg:'RS256',kid:'preview-test-key'})));
  const payload=b64(new TextEncoder().encode(JSON.stringify({iss:'https://team.example.test',sub:'owner',aud:[audience],exp:Math.floor(Date.now()/1000)+3600})));
  const signature=await crypto.subtle.sign('RSASSA-PKCS1-v1_5',key.privateKey,new TextEncoder().encode(`${header}.${payload}`));
  return `${header}.${payload}.${b64(new Uint8Array(signature))}`;
}
async function certs():Promise<Response> {return Response.json({keys:[{...await crypto.subtle.exportKey('jwk',(await keys).publicKey),kid:'preview-test-key',alg:'RS256'}]});}

test('preview origin is stable and isolated for every valid machine identifier',async()=>{
  const url=await previewOrigin(env.PUBLIC_ORIGIN,previewId);
  assert.equal(url,await previewOrigin(env.PUBLIC_ORIGIN,previewId));
  assert.match(new URL(url).hostname,/^p-[a-f0-9]{32}\.preview\.developer\.example\.test$/);
  await assert.rejects(previewOrigin(env.PUBLIC_ORIGIN,'18888'));
});

test('entry requires owner login and preserves deep path and query',async(t)=>{
  t.mock.method(globalThis,'fetch',async(input:unknown)=>{
    if(String(input).endsWith('/certs'))return certs();
    assert.equal(String(input),'https://linux.example.test/r/linux/previews');
    return Response.json({previews:[{public_url:(await previewOrigin(env.PUBLIC_ORIGIN,previewId))+'/',local_url:'http://localhost:18888/'}]});
  });
  const url=env.PUBLIC_ORIGIN+'/srv/linux/localhost:18888/page1?q=value';
  assert.equal((await routePreview(new Request(url),env))?.status,403);
  const response=await routePreview(new Request(url,{headers:{'Cf-Access-Jwt-Assertion':await assertion('main-audience')}}),env);
  assert.equal(response?.status,307);
  assert.equal(response?.headers.get('Location'),(await previewOrigin(env.PUBLIC_ORIGIN,previewId))+'/page1?q=value');
});

test('isolated app uses its own audience, streams bytes and strips Developer credentials',async(t)=>{
  const origin=await previewOrigin(env.PUBLIC_ORIGIN,previewId);
  t.mock.method(globalThis,'fetch',async(input:unknown,options?:RequestInit)=>{
    if(String(input).endsWith('/certs'))return certs();
    if(String(input).endsWith('/previews'))return Response.json({previews:[{public_url:origin+'/'}]});
    assert.equal(String(input),`https://linux.example.test/r/linux/preview/${previewId}/page1?x=1`);
    const headers=new Headers(options?.headers);
    assert.equal(headers.get('X-Developer-Transport-Token'),'transport-fixture');
    assert.equal(headers.has('Cf-Access-Jwt-Assertion'),false);
    assert.equal(headers.get('Cookie'),'app_session=own');
    assert.equal(headers.get('Authorization'),'Bearer application-token');
    return new Response('interactive app bytes');
  });
  const wrong=await routePreview(new Request(origin+'/page1',{headers:{'Cf-Access-Jwt-Assertion':await assertion('main-audience')}}),env);
  assert.equal(wrong?.status,403);
  const response=await routePreview(new Request(origin+'/page1?x=1',{headers:{'Cf-Access-Jwt-Assertion':await assertion('preview-audience'),'Cookie':'CF_Authorization=private; app_session=own','Authorization':'Bearer application-token'}}),env);
  assert.equal(await response?.text(),'interactive app bytes');
});

test('ordinary Developer requests do not enter the app proxy',async()=>{
  assert.equal(await routePreview(new Request(env.PUBLIC_ORIGIN+'/r/_runners'),env),null);
});

test('expired opaque preview never dispatches to a newly reused localhost port',async(t)=>{
  const old=await previewOrigin(env.PUBLIC_ORIGIN,previewId);
  const replacement=await previewOrigin(env.PUBLIC_ORIGIN,'abcdef0123456789abcdef0123456789');
  t.mock.method(globalThis,'fetch',async(input:unknown)=>{
    if(String(input).endsWith('/certs'))return certs();
    assert.equal(String(input),'https://linux.example.test/r/linux/previews');
    return Response.json({previews:[{public_url:replacement+'/',local_url:'http://localhost:18888/'}]});
  });
  const response=await routePreview(new Request(old+'/',{headers:{'Cf-Access-Jwt-Assertion':await assertion('preview-audience')}}),env);
  assert.equal(response?.status,404);
});
