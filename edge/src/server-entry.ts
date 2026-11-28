// Transitional dispatch for the unchanged installed Windows release.
// Each registered transport has exactly one explicit owner; errors never select another owner.
import worker, {type Environment} from './worker';
import {HEADER_MCP_METHOD, HEADER_MCP_NAME, HEADER_MCP_PARAM_LEASE, HEADER_MCP_PARAM_RUNNER} from './contract';
import {connectionRunner,runnerMappings} from './runners';
import {routePreview} from './preview';
import {sharedConnector} from './shared-connector';
import type {SelectionEnvironment} from './selection';

interface ServerEnvironment extends Environment, SelectionEnvironment {
  LEGACY_WINDOWS: { fetch(request: Request): Promise<Response> };
}

export default {
  async fetch(request: Request, env: ServerEnvironment, ctx: ExecutionContext): Promise<Response> {
    const shared=await sharedConnector(request,env,next=>this.fetch(next,env,ctx));
    if(shared)return shared;
    const preview=await routePreview(request,env);
    if(preview)return preview;
    const url=new URL(request.url);
    if(url.pathname.startsWith('/_assets/')) return env.ASSETS.fetch(request);
    const owner=/^\/r\/([^/]+)(?:\/|$)/.exec(url.pathname)?.[1];
    const connection=url.pathname==='/'&&request.method==='POST'?connectionRunner(request):null;
    let lease=request.headers.get(HEADER_MCP_PARAM_LEASE);
    let explicit=request.headers.get(HEADER_MCP_PARAM_RUNNER);
    try {
      if(lease!==null)lease=decodeURIComponent(lease);
      if(explicit!==null)explicit=decodeURIComponent(explicit);
    } catch {
      return Response.json({error:'InvalidMachineSelector'},{status:400});
    }
    const leaseOwner=lease?.includes(':') ? lease.slice(0,lease.indexOf(':')) : undefined;
    if(connection!==null && (!connection || (lease!==null && leaseOwner!==connection)
      || (explicit!==null && explicit!==connection))) {
      return Response.json({error:'MachineSelectionConflict'},{status:409});
    }
    const selected=owner ?? leaseOwner ?? explicit ?? connection;
    if(selected) {
      const binding=runnerMappings(env).find(x=>x.slug===selected || x.lease_owner===selected);
      if(binding && binding.transport!=='server') {
        if (connection !== null) {
          const origin = request.headers.get('Origin');
          if (origin !== null && origin !== env.PUBLIC_ORIGIN) {
            return Response.json({error:'Forbidden'},{status:403});
          }
          const name = request.headers.get(HEADER_MCP_NAME);
          const control = request.headers.get(HEADER_MCP_METHOD) === 'tools/call'
            && (name === 'manage_runners' || name === 'get_logs');
          if (!control) {
            // Legacy root discovery serves its control catalog. Its authenticated
            // managed route already forwards the full Runner catalog and requests.
            url.pathname = `/r/${binding.slug}`;
            url.searchParams.delete('runner');
            const headers = new Headers(request.headers);
            headers.set('Origin', env.PUBLIC_ORIGIN);
            return env.LEGACY_WINDOWS.fetch(new Request(new Request(url, request), { headers }));
          }
        }
        // Direct service dispatch avoids same-zone HTTP recursion and preserves bytes/auth.
        return env.LEGACY_WINDOWS.fetch(request);
      }
    }
    return worker.fetch(request,env,ctx);
  },
};
