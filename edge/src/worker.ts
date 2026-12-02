// One public origin for both the owner UI and MCP. /r/<slug> remains an internal
// owner/Runner API namespace and is never the URL an owner or MCP client enters.

import { isSlug, registeredRunners, runnerMappings } from './runners';
import { routeMachineConnection, routeManagedRunnerMcp, routeOwnerActivity, routeOwnerArtifacts, routeOwnerCapabilities, routeOwnerComponents, routeOwnerConnection, routeOwnerExecution, routeOwnerHistory, routeOwnerMemory, routeOwnerNetwork, routeOwnerOnboarding, routeOwnerProjects, routeOwnerRuns, routeOwnerUsage, routeOwnerWorkersAi, routeOwnerCredentials, routePublicMcp, type RoutingEnvironment } from './routing';
import { verifyAccess, type AccessEnvironment } from './auth';
import { routeOwnerPush, routeRunnerPushEvent, type PushEnvironment } from './push';

export interface Environment extends AccessEnvironment, RoutingEnvironment, PushEnvironment {
  ASSETS: { fetch(request: Request): Promise<Response> };
  PUBLIC_ORIGIN: string;
}

const RUNNER_PATH = /^\/r\/([^/]+)$/;
const RUNNER_LIST_PATH = '/r/_runners';
const CONNECTION_MACHINE_PATH = /^\/r\/([^/]+)\/connection-machine$/;

function forbidden(): Response {
  return Response.json({ error: 'Forbidden' }, { status: 403 });
}

function invalidSlug(): Response {
  return Response.json({ error: 'InvalidSlug' }, { status: 400 });
}

function runnerNotRegistered(): Response {
  return Response.json({ error: 'RunnerNotRegistered' }, { status: 404 });
}

export default {
  async fetch(request: Request, env: Environment, ctx: ExecutionContext): Promise<Response> {
    const url = new URL(request.url);

    const accept = request.headers.get('Accept') ?? '';
    const browserNavigation = request.headers.get('Sec-Fetch-Mode') === 'navigate' ||
      (accept.includes('text/html') && !accept.includes('text/event-stream'));

    if (url.pathname === '/') {
      const identity = await verifyAccess(request, env);
      if (!identity) return forbidden();

      if (request.method === 'GET' && browserNavigation) {
        return env.ASSETS.fetch(new Request(new URL('/', request.url), request));
      }

      if (request.method === 'POST') {
        const origin = request.headers.get('Origin');
        if (origin !== null && origin !== env.PUBLIC_ORIGIN) return forbidden();
        return routePublicMcp(request, env, {
          subject: identity.subject,
          expiresAt: identity.expiresAt,
        });
      }

      return new Response(null, { status: 405, headers: { Allow: 'GET, POST' } });
    }

    if (url.pathname === RUNNER_LIST_PATH) {
      if (request.method !== 'GET') return new Response(null, { status: 405 });
      const identity = await verifyAccess(request, env);
      if (!identity) return forbidden();
      return Response.json({
        runners: runnerMappings(env).map(({ slug, origin }) => ({ slug, origin })),
      });
    }

    const pushEvent = /^\/r\/([^/]+)\/push\/event$/.exec(url.pathname);
    if (pushEvent) {
      const slug = pushEvent[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeRunnerPushEvent(request, env, slug, ctx);
    }

    const push = /^\/r\/([^/]+)\/push$/.exec(url.pathname);
    if (push) {
      if (!['GET', 'PUT', 'DELETE'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT, DELETE' } });
      }
      const identity = await verifyAccess(request, env);
      if (!identity) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method !== 'GET' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = push[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerPush(request, env, slug, identity.subject);
    }

    const connectionMachine = CONNECTION_MACHINE_PATH.exec(url.pathname);
    if (connectionMachine) {
      const slug = connectionMachine[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeMachineConnection(request, env, slug);
    }

    const credentials = /^\/r\/([^/]+)\/credentials$/.exec(url.pathname);
    if (credentials) {
      if (!['GET','POST'].includes(request.method)) return new Response(null,{status:405,headers:{Allow:'GET, POST'}});
      if (!await verifyAccess(request,env)) return forbidden();
      const origin=request.headers.get('Origin');
      if ((request.method==='POST'||origin!==null)&&origin!==env.PUBLIC_ORIGIN) return forbidden();
      const slug=credentials[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerCredentials(request,env,slug);
    }

    const onboarding = /^\/r\/([^/]+)\/onboarding$/.exec(url.pathname);
    if (onboarding) {
      if (!['GET', 'PUT'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method === 'PUT' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = onboarding[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerOnboarding(request, env, slug);
    }

    const components = /^\/r\/([^/]+)\/components$/.exec(url.pathname);
    if (components) {
      if (!['GET', 'PUT'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method === 'PUT' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = components[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerComponents(request, env, slug);
    }

    const artifacts = /^\/r\/([^/]+)\/artifacts(?:\/content)?$/.exec(url.pathname);
    if (artifacts) {
      const content = url.pathname.endsWith('/artifacts/content');
      const allowed = content ? request.method === 'GET' : ['GET', 'PUT'].includes(request.method);
      if (!allowed) {
        return new Response(null, { status: 405, headers: { Allow: content ? 'GET' : 'GET, PUT' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method !== 'GET' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = artifacts[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerArtifacts(request, env, slug);
    }

    const projects = /^\/r\/([^/]+)\/projects$/.exec(url.pathname);
    if (projects) {
      if (!['GET', 'PUT', 'POST'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT, POST' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method !== 'GET' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = projects[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerProjects(request, env, slug);
    }

    const history = /^\/r\/([^/]+)\/history(?:\/(?:log|observe))?$/.exec(url.pathname);
    if (history) {
      const historySuffix = url.pathname.endsWith('/history/log') || url.pathname.endsWith('/history/observe');
      const methodAllowed = request.method === 'GET' || (!historySuffix && ['POST', 'PUT', 'DELETE'].includes(request.method));
      if (!methodAllowed) {
        return new Response(null, {
          status: 405,
          headers: { Allow: historySuffix ? 'GET' : 'GET, POST, PUT, DELETE' },
        });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if (origin !== null && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = history[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerHistory(request, env, slug);
    }

    const runs = /^\/r\/([^/]+)\/runs$/.exec(url.pathname);
    if (runs) {
      if (request.method !== 'GET') {
        return new Response(null, { status: 405, headers: { Allow: 'GET' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if (origin !== null && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = runs[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerRuns(request, env, slug);
    }

    const connection = /^\/r\/([^/]+)\/connection$/.exec(url.pathname);
    if (connection) {
      if (request.method !== 'GET') {
        return new Response(null, { status: 405, headers: { Allow: 'GET' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if (origin !== null && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = connection[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerConnection(request, env, slug);
    }

    const networkTest = /^\/r\/([^/]+)\/network\/test$/.exec(url.pathname);
    if (networkTest) {
      if (request.method !== 'POST') {
        return new Response(null, { status: 405, headers: { Allow: 'POST' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      if (request.headers.get('Origin') !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = networkTest[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerNetwork(request, env, slug, true);
    }

    const network = /^\/r\/([^/]+)\/network$/.exec(url.pathname);
    if (network) {
      if (request.method !== 'GET') {
        return new Response(null, { status: 405, headers: { Allow: 'GET' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if (origin !== null && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = network[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerNetwork(request, env, slug);
    }

    const execution = /^\/r\/([^/]+)\/execution$/.exec(url.pathname);
    if (execution) {
      if (!['GET', 'PUT', 'POST'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT, POST' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method !== 'GET' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = execution[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerExecution(request, env, slug);
    }

    const memory = /^\/r\/([^/]+)\/memory$/.exec(url.pathname);
    if (memory) {
      if (!['GET', 'PUT', 'DELETE'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT, DELETE' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method !== 'GET' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = memory[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerMemory(request, env, slug);
    }

    const activity = /^\/r\/([^/]+)\/activity$/.exec(url.pathname);
    if (activity) {
      if (!['GET', 'PUT', 'DELETE'].includes(request.method)) return new Response(null, { status: 405, headers: { Allow: 'GET, PUT, DELETE' } });
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method === 'PUT' || request.method === 'DELETE' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = activity[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerActivity(request, env, slug);
    }

    const capabilities = /^\/r\/([^/]+)\/capabilities$/.exec(url.pathname);
    if (capabilities) {
      if (!['GET', 'PUT'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const origin = request.headers.get('Origin');
      if ((request.method === 'PUT' || origin !== null) && origin !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = capabilities[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerCapabilities(request, env, slug);
    }

    const usage = /^\/r\/([^/]+)\/usage$/.exec(url.pathname);
    if (usage) {
      if (request.method !== 'GET') {
        return new Response(null, { status: 405, headers: { Allow: 'GET' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      const slug = usage[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerUsage(request, env, slug);
    }

    const workersAi = /^\/r\/([^/]+)\/workers-ai$/.exec(url.pathname);
    if (workersAi) {
      if (!['GET', 'PUT'].includes(request.method)) {
        return new Response(null, { status: 405, headers: { Allow: 'GET, PUT' } });
      }
      if (!await verifyAccess(request, env)) return forbidden();
      if (request.method === 'PUT' && request.headers.get('Origin') !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = workersAi[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeOwnerWorkersAi(request, env, slug);
    }

    const managed = RUNNER_PATH.exec(url.pathname);
    if (managed) {
      if (request.method !== 'POST') return new Response(null, { status: 405 });
      const identity = await verifyAccess(request, env);
      if (!identity) return forbidden();
      if (request.headers.get('Origin') !== env.PUBLIC_ORIGIN) return forbidden();
      const slug = managed[1];
      if (!isSlug(slug)) return invalidSlug();
      if (!registeredRunners(env).includes(slug)) return runnerNotRegistered();
      return routeManagedRunnerMcp(request, env, slug);
    }

    return new Response(null, { status: 404 });
  },
};
