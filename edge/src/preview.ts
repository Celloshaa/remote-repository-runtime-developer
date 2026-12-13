import {verifyAccess} from './auth';
import {isSlug,runnerMappings,runnerTransportHeaders,type MachineBinding} from './runners';
import type {Environment} from './worker';

export interface PreviewEnvironment extends Environment { PREVIEW_ACCESS_AUD?: string }

export async function previewOrigin(publicOrigin:string,id:string):Promise<string> {
  if(!/^[a-f0-9]{32}$/.test(id))throw new Error('Invalid preview identity');
  return `https://p-${id}.${new URL(publicOrigin).hostname}`;
}

async function readyLinks(request:Request,env:Environment,binding:MachineBinding):Promise<string[]> {
  const response=await fetch(`${binding.origin}/r/${binding.slug}/previews`,{headers:runnerTransportHeaders(env,binding.slug),redirect:'manual',signal:request.signal});
  if(!response.ok)throw new Error('Selected Runner preview directory is unavailable');
  const value=await response.json() as {previews?:Array<{public_url?:unknown}>};
  if(!Array.isArray(value.previews))throw new Error('Invalid Runner preview directory');
  return value.previews.flatMap(p=>typeof p.public_url==='string'?[p.public_url]:[]);
}

function appHeaders(request:Request,env:Environment,slug:string):Headers {
  const headers=new Headers(request.headers);
  for(const name of [...headers.keys()]) {
    if(name.toLowerCase().startsWith('cf-') || name.toLowerCase().startsWith('x-developer-') || name.toLowerCase()==='host')headers.delete(name);
  }
  const cookies=headers.get('Cookie');
  if(cookies!==null) {
    const safe=cookies.split(';').map(s=>s.trim()).filter(s=>!s.startsWith('CF_Authorization=')&&!s.startsWith('__cf')&&!s.startsWith('cf_')).join('; ');
    headers.delete('Cookie');if(safe)headers.set('Cookie',safe);
  }
  for(const [name,value] of Object.entries(runnerTransportHeaders(env,slug)))headers.set(name,value);
  return headers;
}

function browserHeaders(request:Request,env:Environment,slug:string):Headers {
  const headers=new Headers(request.headers);
  for(const name of [...headers.keys()]) {
    const lower=name.toLowerCase();
    if(lower.startsWith('cf-')||lower.startsWith('x-developer-')||lower.startsWith('x-forwarded-')||lower==='forwarded'||lower==='host'||lower==='cookie'||lower==='authorization')headers.delete(name);
  }
  for(const [name,value] of Object.entries(runnerTransportHeaders(env,slug)))headers.set(name,value);
  return headers;
}

async function app(request:Request,env:Environment,binding:MachineBinding,id:string):Promise<Response> {
  const url=new URL(request.url);
  try {
    return await fetch(`${binding.origin}/r/${binding.slug}/preview/${id}${url.pathname}${url.search}`,{
      method:request.method,headers:appHeaders(request,env,binding.slug),redirect:'manual',signal:request.signal,
      ...(request.method==='GET'||request.method==='HEAD'?{}:{body:request.body}),
    });
  } catch {
    return Response.json({error:'PreviewUnavailable',message:'The selected app or machine is unavailable.'},{status:502,headers:{'Cache-Control':'no-store'}});
  }
}

async function browserOwners(request:Request,env:Environment,id:string):Promise<MachineBinding[]> {
  const expectedOrigin=new URL(env.PUBLIC_ORIGIN).origin,expectedPath=`/browser/${id}/`;
  const bindings=runnerMappings(env).filter(binding=>binding.transport==='server');
  const results=await Promise.allSettled(bindings.map(async binding=>({binding,links:await readyLinks(request,env,binding)})));
  return results.flatMap(result=>{
    if(result.status!=='fulfilled')return [];
    const owns=result.value.links.some(link=>{try{const url=new URL(link);return url.origin===expectedOrigin&&url.pathname===expectedPath;}catch{return false;}});
    return owns?[result.value.binding]:[];
  });
}

async function browser(request:Request,env:Environment,id:string,suffix:string):Promise<Response> {
  const owners=await browserOwners(request,env,id);
  if(owners.length!==1)return Response.json({error:owners.length?'PreviewOwnershipConflict':'PreviewExpired'},{status:owners.length?409:404,headers:{'Cache-Control':'no-store'}});
  const binding=owners[0],url=new URL(request.url);
  try {
    return await fetch(`${binding.origin}/r/${binding.slug}/browser/${id}${suffix}${url.search}`,{
      method:request.method,headers:browserHeaders(request,env,binding.slug),redirect:'manual',signal:request.signal,
      ...(request.method==='GET'||request.method==='HEAD'?{}:{body:request.body}),
    });
  } catch {
    return Response.json({error:'PreviewUnavailable',message:'The selected Browser tab or machine is unavailable.'},{status:502,headers:{'Cache-Control':'no-store'}});
  }
}

/** One live-preview path. All app/socket ownership and actual proxying are Runner-owned. */
export async function routePreview(request:Request,env:PreviewEnvironment):Promise<Response|null> {
  const url=new URL(request.url),publicHost=new URL(env.PUBLIC_ORIGIN).hostname;
  if(url.hostname!==publicHost) {
    if(!url.hostname.endsWith(`.${publicHost}`))return Response.json({error:'UnknownPublicOrigin'},{status:404});
    const label=url.hostname.slice(0,-publicHost.length-1);
    const match=/^p-([a-f0-9]{32})$/.exec(label);
    if(!match)return Response.json({error:'PreviewNotFound'},{status:404});
    if(!env.PREVIEW_ACCESS_AUD || !await verifyAccess(request,{...env,ACCESS_AUD_BROWSER:env.PREVIEW_ACCESS_AUD})) {
      return Response.json({error:'Forbidden'},{status:403});
    }
    // Resolve opaque ownership from Runner-owned live directories, never infer a port,
    // retry app traffic elsewhere, persist a duplicate mapping or call an unavailable app.
    const bindings=runnerMappings(env).filter(b=>b.transport==='server');
    const results=await Promise.allSettled(bindings.map(async binding=>({binding,links:await readyLinks(request,env,binding)})));
    const owners=results.flatMap(result=>result.status==='fulfilled'&&result.value.links.some(link=>new URL(link).origin===url.origin)?[result.value.binding]:[]);
    if(owners.length!==1)return Response.json({error:owners.length?'PreviewOwnershipConflict':'PreviewExpired'},{status:owners.length?409:404});
    return app(request,env,owners[0],match[1]);
  }
  const browserEntry=/^\/browser\/([a-f0-9]{32})(\/.*)?$/.exec(url.pathname);
  if(browserEntry) {
    if(!await verifyAccess(request,env))return Response.json({error:'Forbidden'},{status:403});
    const expectedOrigin=new URL(env.PUBLIC_ORIGIN).origin;
    if(request.headers.has('Origin')&&request.headers.get('Origin')!==expectedOrigin)return Response.json({error:'Forbidden'},{status:403});
    return browser(request,env,browserEntry[1],browserEntry[2]??'/');
  }
  const entry=/^\/srv\/([^/]+)\/localhost:([0-9]{1,5})(\/.*)?$/.exec(url.pathname);
  if(entry) {
    if(!['GET','HEAD'].includes(request.method))return new Response(null,{status:405,headers:{Allow:'GET, HEAD'}});
    if(!await verifyAccess(request,env))return Response.json({error:'Forbidden'},{status:403});
    const port=Number(entry[2]),slug=entry[1];
    if(!isSlug(slug)||port===0||port>65535)return Response.json({error:'PreviewNotFound'},{status:404});
    const binding=runnerMappings(env).find(r=>r.slug===slug);
    if(!binding)return Response.json({error:'RunnerNotRegistered'},{status:404});
    if(binding.transport!=='server')return Response.json({error:'PreviewUnsupported',message:'This installed machine does not advertise Server previews.'},{status:409});
    // Legacy convenience entry resolves the current ready app; canonical links are opaque.
    const response=await fetch(`${binding.origin}/r/${slug}/previews`,{headers:runnerTransportHeaders(env,slug),redirect:'manual',signal:request.signal});
    if(!response.ok)return Response.json({error:'PreviewUnavailable'},{status:502});
    const directory=await response.json() as {previews?:Array<{public_url:string;local_url:string}>};
    const current=directory.previews?.find(p=>{try{return Number(new URL(p.local_url).port)===port;}catch{return false;}});
    if(!current)return Response.json({error:'PreviewUnavailable'},{status:404});
    const target=new URL(current.public_url);
    if(!/^p-[a-f0-9]{32}$/.test(target.hostname.slice(0,-publicHost.length-1))||!target.hostname.endsWith(`.${publicHost}`)||target.protocol!=='https:'||target.port||target.username||target.password)return Response.json({error:'InvalidPreviewDescriptor'},{status:502});
    return new Response(null,{status:307,headers:{Location:`${target.origin}${entry[3]??'/'}${url.search}`,'Cache-Control':'no-store'}});
  }
  const lifecycle=/^\/r\/([^/]+)\/previews\/([a-f0-9]{32})\/(open|close|close-tab)$/.exec(url.pathname);
  if(lifecycle) {
    if(request.method!=='POST')return new Response(null,{status:405,headers:{Allow:'POST'}});
    if(!await verifyAccess(request,env))return Response.json({error:'Forbidden'},{status:403});
    if(request.headers.has('Origin')&&request.headers.get('Origin')!==env.PUBLIC_ORIGIN)return Response.json({error:'Forbidden'},{status:403});
    const binding=runnerMappings(env).find(r=>r.slug===lifecycle[1]);
    if(!binding||binding.transport!=='server')return Response.json({error:'PreviewUnsupported'},{status:409});
    return fetch(`${binding.origin}${url.pathname}`,{
      method:'POST',headers:runnerTransportHeaders(env,binding.slug),redirect:'manual',signal:request.signal,
    });
  }
  const listing=/^\/r\/([^/]+)\/previews$/.exec(url.pathname);
  if(listing) {
    if(request.method!=='GET')return new Response(null,{status:405,headers:{Allow:'GET'}});
    if(!await verifyAccess(request,env))return Response.json({error:'Forbidden'},{status:403});
    if(request.headers.has('Origin')&&request.headers.get('Origin')!==env.PUBLIC_ORIGIN)return Response.json({error:'Forbidden'},{status:403});
    const binding=runnerMappings(env).find(r=>r.slug===listing[1]);
    if(!binding||binding.transport!=='server')return Response.json({error:'PreviewUnsupported'},{status:409});
    return fetch(`${binding.origin}${url.pathname}${url.search}`,{headers:runnerTransportHeaders(env,binding.slug),redirect:'manual',signal:request.signal});
  }
  return null;
}
