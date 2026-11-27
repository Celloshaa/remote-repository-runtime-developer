// Transitional dispatch for the unchanged installed Windows release.
// Each registered transport has exactly one explicit owner; errors never select another owner.
import worker, {type Environment} from './worker';
import {HEADER_MCP_PARAM_LEASE, HEADER_MCP_PARAM_RUNNER} from './contract';
import {runnerMappings} from './runners';

export default {
  async fetch(request: Request, env: Environment, ctx: ExecutionContext): Promise<Response> {
    const url=new URL(request.url);
    if(url.pathname.startsWith('/_assets/')) return env.ASSETS.fetch(request);
    const owner=/^\/r\/([^/]+)(?:\/|$)/.exec(url.pathname)?.[1];
    const lease=request.headers.get(HEADER_MCP_PARAM_LEASE);
    const leaseOwner=lease?.includes(':') ? lease.slice(0,lease.indexOf(':')) : undefined;
    const selected=owner ?? leaseOwner ?? request.headers.get(HEADER_MCP_PARAM_RUNNER);
    if(selected) {
      const binding=runnerMappings(env).find(x=>x.slug===selected || x.lease_owner===selected);
      if(binding && binding.transport!=='server') {
        // A Route fetch targets the existing Custom Domain Worker, not this Route again.
        // Preserve the request bytes, installed protocol generation and authorization.
        return fetch(request);
      }
    }
    return worker.fetch(request,env,ctx);
  },
};
