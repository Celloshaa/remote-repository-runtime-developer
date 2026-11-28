// Transitional dispatch for the unchanged installed Windows release.
// Each registered transport has exactly one explicit owner; errors never select another owner.
import worker, {type Environment} from './worker';
import {HEADER_MCP_PARAM_LEASE, HEADER_MCP_PARAM_RUNNER} from './contract';
import {connectionRunner,runnerMappings} from './runners';
import {routePreview} from './preview';

export default {
  async fetch(request: Request, env: Environment, ctx: ExecutionContext): Promise<Response> {
    const preview=await routePreview(request,env);
    if(preview)return preview;
    const url=new URL(request.url);
    if(url.pathname.startsWith('/_assets/')) return env.ASSETS.fetch(request);
    const owner=/^\/r\/([^/]+)(?:\/|$)/.exec(url.pathname)?.[1];
    const lease=request.headers.get(HEADER_MCP_PARAM_LEASE);
    const leaseOwner=lease?.includes(':') ? lease.slice(0,lease.indexOf(':')) : undefined;
    const selected=owner ?? leaseOwner ?? request.headers.get(HEADER_MCP_PARAM_RUNNER) ?? (url.pathname==='/'&&request.method==='POST'?connectionRunner(request):null);
    if(selected) {
      const binding=runnerMappings(env).find(x=>x.slug===selected || x.lease_owner===selected);
      if(binding && binding.transport!=='server') {
        // ASSETS is a service binding to the unchanged legacy Worker during transition.
        // Direct service dispatch avoids same-zone HTTP recursion and preserves bytes/auth.
        return env.ASSETS.fetch(request);
      }
    }
    return worker.fetch(request,env,ctx);
  },
};
