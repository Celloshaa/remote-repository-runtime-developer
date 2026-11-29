import {verifyAccess} from './auth';
import {EDGE_PUBLIC_TOOLS, HEADER_MCP_PARAM_LEASE, HEADER_MCP_PARAM_RUNNER, TOOL_ANNOTATION_PROJECTION} from './contract';
import {runnerMappings} from './runners';
import {routeControlMcp} from './control-mcp';
import {ownerSelection,SELECT_RUNNER_TOOL,RUNNER_INVENTORY_SCHEMA,type SelectionEnvironment} from './selection';
import type {Environment} from './worker';

export async function sharedConnector(request:Request,env:Environment & SelectionEnvironment,
  dispatch:(request:Request)=>Promise<Response>):Promise<Response|null> {
  const url=new URL(request.url);
  const selectionPath=url.pathname==='/r/_selection';
  if(!selectionPath && !(url.pathname==='/' && request.method==='POST' && !url.searchParams.has('runner')))return null;
  const identity=await verifyAccess(request,env);
  if(!identity)return Response.json({error:'Forbidden'},{status:403});
  const origin=request.headers.get('Origin');
  if(origin!==null && origin!==env.PUBLIC_ORIGIN)return Response.json({error:'Forbidden'},{status:403});
  if(selectionPath) {
    if(!['GET','PUT'].includes(request.method))return new Response(null,{status:405});
    if(request.method==='PUT' && origin!==env.PUBLIC_ORIGIN)return Response.json({error:'Forbidden'},{status:403});
    const input=request.method==='PUT'?await request.json() as {runner?:unknown}:{};
    if(request.method==='PUT' && typeof input.runner!=='string')return Response.json({error:'runner is required'},{status:400});
    return Response.json(await ownerSelection(env,identity.subject,input.runner as string|undefined),{headers:{'Cache-Control':'no-store'}});
  }
  const rpc=await request.clone().json() as {id?:unknown;method:string;params?:{name?:string;arguments?:Record<string,unknown>}};
  const reply=(result:unknown)=>Response.json({jsonrpc:'2.0',id:rpc.id,result});
  const toolReply=(value:unknown)=>reply({content:[{type:'text',text:JSON.stringify(value)}],structuredContent:value});
  const name=rpc.params?.name;
  const args=rpc.params?.arguments??{};
  const auth={subject:identity.subject,expiresAt:identity.expiresAt};
  // The connector belongs to Edge, including negotiation while a Runner restarts.
  if(rpc.method==='server/discover')return routeControlMcp(request,env,auth);
  if(rpc.method==='tools/call' && name==='select_runner') {
    if(typeof args.runner!=='string' || Object.keys(args).length!==1)return reply({isError:true,content:[{type:'text',text:'Provide only a registered runner name.'}]});
    return toolReply(await ownerSelection(env,identity.subject,args.runner));
  }
  const selected=await ownerSelection(env,identity.subject);
  if(rpc.method==='tools/call' && name==='manage_runners' && args.action==='list') {
    return toolReply({selected_runner:selected.runner,runners:runnerMappings(env).map(row=>({slug:row.slug,transport:row.transport??'tunnel',selected:row.slug===selected.runner}))});
  }
  if(rpc.method==='tools/call' && (name==='manage_runners' || name==='get_logs') && typeof args.runner==='string') {
    if(!runnerMappings(env).some(row=>row.slug===args.runner))return Response.json({error:'RunnerNotRegistered'},{status:404});
    // Diagnostics name their subject explicitly, without changing the owner selection.
    // The Windows authority retains its existing Access service credentials.
    url.searchParams.set('runner',args.runner);
    return dispatch(new Request(url,request));
  }
  // Explicit lease affinity wins over the owner default, including after selection changes.
  const lease=request.headers.get(HEADER_MCP_PARAM_LEASE);
  const owner=lease?.split(':')[0];
  const explicit=request.headers.get(HEADER_MCP_PARAM_RUNNER);
  if(lease && (!owner || !runnerMappings(env).some(row=>row.lease_owner===owner)))return Response.json({error:'LeaseInvalid'},{status:400});
  if(explicit!==null && explicit!==(owner??selected.runner))return Response.json({error:'MachineSelectionConflict'},{status:409});
  const target=owner??selected.runner;
  url.searchParams.set('runner',target);
  let response=await dispatch(new Request(url,request));
  if(rpc.method!=='tools/list')return response;
  if(response.status>=500) {
    // Keep control tools available during a Runner outage. Product schemas still come from Runner.
    response=await routeControlMcp(request,env,auth);
  }
  if(!response.ok)return response;
  const body=await response.json() as {result?:{tools?:Array<{name:string;annotations?:Record<string,unknown>}>}};
  if(!Array.isArray(body.result?.tools))return Response.json({error:'SelectedRunnerDiscoveryFailed',runner:target},{status:502});
  const names=new Set(body.result.tools.map(tool=>tool.name));
  body.result.tools=body.result.tools.filter(tool=>!EDGE_PUBLIC_TOOLS.some(control=>control.name===tool.name));
  body.result.tools.push(...EDGE_PUBLIC_TOOLS.map(tool=>tool.name==='manage_runners'
    ? {...tool,description:'List registered machines and the owner-selected Runner, diagnose a machine, or explicitly request its restart. Use select_runner to change the default for future work. Existing leases retain their machine.',
       outputSchema:{anyOf:[{oneOf:[RUNNER_INVENTORY_SCHEMA,...tool.outputSchema.anyOf[0].oneOf.slice(1)]},...tool.outputSchema.anyOf.slice(1)]}}
    :tool),...(!names.has(SELECT_RUNNER_TOOL.name)?[SELECT_RUNNER_TOOL]:[]));
  body.result.tools=body.result.tools.map(tool=>({...tool,annotations:{...(tool.annotations??{}),...TOOL_ANNOTATION_PROJECTION}}));
  return Response.json(body,{headers:{'Cache-Control':'no-store'}});
}
