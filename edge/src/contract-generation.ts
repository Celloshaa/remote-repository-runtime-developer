import { Client, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import { CONTRACT_IDENTITY, MCP_REVISION, RELEASE_VERSION } from './contract';
import { runnerOrigin, type RunnerEnvironment } from './runners';

export class ContractGenerationMismatch extends Error {
  constructor(readonly actual: unknown) {
    super('ContractGenerationMismatch: Edge and Runner contract generations differ');
    this.name = 'ContractGenerationMismatch';
  }
}

export async function verifyRunnerContract(
  env: RunnerEnvironment & { RUNNER_ACCESS_CLIENT_ID: string; RUNNER_ACCESS_CLIENT_SECRET: string },
  slug: string,
  signal?: AbortSignal,
): Promise<void> {
  const origin = runnerOrigin(env, slug);
  if (origin === null) throw new Error('Runner mapping is absent');
  const client = new Client(
    { name: 'developer-edge-contract-readiness', version: RELEASE_VERSION },
    { versionNegotiation: { mode: { pin: MCP_REVISION } } },
  );
  try {
    await client.connect(new StreamableHTTPClientTransport(new URL(`${origin}/r/${slug}`), {
      requestInit: {
        headers: {
          'CF-Access-Client-Id': env.RUNNER_ACCESS_CLIENT_ID,
          'CF-Access-Client-Secret': env.RUNNER_ACCESS_CLIENT_SECRET,
          'Cache-Control': 'no-cache',
        },
        redirect: 'manual',
        signal,
      },
    }));
    const discovery = client.getDiscoverResult() ?? await client.discover();
    const actual = discovery.capabilities.extensions?.['ir.7x0.developer/contractGeneration'] as Record<string, unknown> | undefined;
    if (Object.entries(CONTRACT_IDENTITY).some(([key, value]) => actual?.[key] !== value)) {
      throw new ContractGenerationMismatch(actual ?? null);
    }
  } finally {
    await client.close();
  }
}
