import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { mutateComponent, readComponents } from '../src/api/components';

function snapshot() {
  return {
    kind: 'component_snapshot' as const,
    supported: true,
    catalog_version: '20.5.3',
    core_version: '20.5.3',
    update_count: 1,
    recommended_selected: 2,
    components: [{
      id: 'browser',
      name: 'Browser automation',
      description: 'Chrome and DevTools',
      class: 'recommended' as const,
      publisher: 'Developer',
      upstream: ['https://googlechromelabs.github.io/chrome-for-testing/'],
      providers: ['chrome-devtools'],
      status: 'update_available' as const,
      installed_version: '20.5.2',
      available_version: '20.5.3',
      management: 'developer' as const,
      source: 'Developer-managed verified package',
      update_available: true,
      compatible: true,
      selected: true,
      in_use: false,
      dependencies: ['node-runtime'],
    }],
  };
}

test('component API is owner-scoped and mutation actions are explicit', async () => {
  const original = globalThis.fetch;
  const calls: Array<{ url: string; method: string; body: string }> = [];
  try {
    globalThis.fetch = async (input, init) => {
      calls.push({
        url: String(input),
        method: init?.method ?? 'GET',
        body: typeof init?.body === 'string' ? init.body : '',
      });
      if (init?.method === 'PUT') {
        return Response.json({
          kind: 'component_mutation',
          action: 'update',
          changed: true,
          downloaded: 0,
          reused: 0,
          activated: ['browser'],
        });
      }
      return Response.json(snapshot());
    };

    const current = await readComponents('desktop');
    assert.equal(current.components[0].management, 'developer');
    const result = await mutateComponent('desktop', 'install', 'browser');
    assert.equal(result.changed, true);
    assert.deepEqual(calls.map(call => [call.url, call.method]), [
      ['/r/desktop/components', 'GET'],
      ['/r/desktop/components', 'PUT'],
    ]);
    assert.deepEqual(JSON.parse(calls[1].body), { action: 'install', id: 'browser' });
  } finally {
    globalThis.fetch = original;
  }
});

test('shared UI exposes first-run review plus Settings component lifecycle states', () => {
  const setup = readFileSync('ui/src/features/onboarding/SetupWizard.tsx', 'utf8');
  const panel = readFileSync('ui/src/features/machine/ComponentsPanel.tsx', 'utf8');
  const store = readFileSync('ui/src/app/store.ts', 'utf8');

  assert.match(setup, /Developer components/);
  assert.match(setup, /Install or repair required components before setup can be completed/);
  assert.match(setup, /Required components ready/);
  assert.match(setup, /<ComponentsPanel store={props\.store}/);
  assert.match(panel, /Check marketplace/);
  assert.match(panel, /Update all/);
  assert.match(panel, /Search marketplace/);
  assert.match(panel, /Browse/);
  assert.match(panel, /Installed/);
  assert.match(panel, /Updates/);
  assert.match(panel, /standard offline media/);
  assert.match(panel, /known artifact folders/);
  assert.match(panel, /local cache/);
  assert.match(panel, /Publisher:/);
  assert.match(panel, /Upstream:/);
  assert.match(panel, /Repair/);
  assert.match(panel, /Compatible system installation/);
  assert.match(panel, /Developer-managed/);
  assert.match(panel, /Active work keeps this captured version/);
  assert.match(panel, /component\.class !== 'core'/);
  assert.match(store, /Existing work keeps its captured component versions/);
  assert.match(store, /local component files were reused/);
});

test('Windows package freezes core only and emits signed component artifacts', () => {
  const release = readFileSync('desktop/packaging/Build-WindowsRelease.ps1', 'utf8');
  const components = readFileSync('desktop/packaging/Build-ComponentCatalog.ps1', 'utf8');
  const manifest = readFileSync('desktop/packaging/components.manifest.json', 'utf8');
  const signer = readFileSync('desktop/packaging/ComponentCatalogSigner/Program.cs', 'utf8');

  assert.match(release, /ComponentCatalogSigningKeyPath/);
  assert.match(release + components, /ComponentBaseUri/);
  assert.match(components, /component_catalog_uri/);
  const manager = readFileSync("runner/src/components.rs", "utf8");
  assert.match(manager, /network::client_builder/);
  assert.match(manager, /component_catalog_uri/);
  assert.match(manager, /components_root\(config_dir\)\s*\.join\("bundles"\)/);
  assert.match(manager, /asset\.url/);
  assert.match(release, /Build-ComponentCatalog\.ps1/);
  assert.match(release, /Windows core package must not contain the secondary runtime tree/);
  assert.match(release, /Windows core package must not freeze cloudflared/);
  assert.doesNotMatch(
    release.slice(release.indexOf('# Core package gate:'), release.indexOf('$msix=', release.indexOf('# Core package gate:'))),
    /runtime\/node\/node\.exe|runtime\/browser\/chrome\.exe|cloudflared\.exe",/,
  );

  assert.match(components, /components\.manifest\.json/);
  assert.match(components, /foreach\(\$definition in \$manifest\.components\)/);
  for (const id of [
    'node-runtime',
    'git',
    'ripgrep',
    'fd',
    'jq',
    'git-lfs',
    'browser',
    'gitnexus',
    'shrimp',
    'lsp-core',
    'lsp-python',
    'lsp-rust',
    'octofs',
    'terminal',
    'remote-access',
  ]) {
    assert.match(manifest, new RegExp(`"id"\\s*:\\s*"${id}"`));
  }

  const nodeBlock = manifest.slice(manifest.indexOf('"id": "node-runtime"'), manifest.indexOf('"id": "git"'));
  const gitBlock = manifest.slice(manifest.indexOf('"id": "git"'), manifest.indexOf('"id": "ripgrep"'));
  assert.match(nodeBlock, /"class"\s*:\s*"baseline"/);
  assert.match(nodeBlock, /"path_resources"\s*:\s*\[[\s\S]*"node"/);
  assert.doesNotMatch(gitBlock, /"system_probe"/);
  assert.match(gitBlock, /"path_resources"\s*:\s*\[[\s\S]*"git"/);
  assert.match(components, /Remove-Item -LiteralPath \(Join-Path \$Stage "runtime"\)/);
  assert.match(components, /component_catalog_public_key/);
  assert.match(components, /component_catalog_uri/);
  assert.match(components, /publisher="Developer"/);
  assert.match(components, /upstream=@\(\$Upstream\)/);
  assert.match(manifest, /runtime\/node-tools\/gitnexus/);
  assert.match(manifest, /runtime\/node-tools\/shrimp/);
  assert.match(manifest, /runtime\/node-tools\/pyright/);
  assert.match(manifest, /runtime\/node-tools\/chrome-devtools/);
  assert.match(components, /component-catalog\.json/);
  assert.match(signer, /ECDSA P-256/);
  assert.match(signer, /IeeeP1363FixedFieldConcatenation/);
  assert.match(signer, /VerifyData/);
});

test('runtime activation identity is immutable and legacy release identities are migrated only when owned', () => {
  const source = readFileSync('runner/src/windows_release.rs', 'utf8');
  const runtime = readFileSync('runner/src/runtime.rs', 'utf8');
  const agent = readFileSync('runner/src/agent_lifecycle.rs', 'utf8');

  assert.match(source, /developer-component:/);
  assert.match(source, /write_activation/);
  assert.match(source, /read_activation/);
  assert.match(source, /strip_prefix\("developer-release:"\)/);
  assert.match(runtime, /parse_logical_command\(command_name\)/);
  assert.match(runtime, /activation,/);
  assert.match(agent, /resource_resolver::Resolver::new\(&self\.config_dir\)/);
  assert.match(agent, /"component\.remote-access\.cloudflared"/);
  assert.match(agent, /"remote-access"/);
  assert.match(agent, /"cloudflared"/);
});
