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
  const page = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  const panel = readFileSync('ui/src/features/machine/ComponentsPanel.tsx', 'utf8');
  const store = readFileSync('ui/src/app/store.ts', 'utf8');

  assert.match(page, /Developer core is ready/);
  assert.match(page, /Review components/);
  assert.match(page, /Install selected/);
  assert.match(page, /<ComponentsPanel store={props\.store}/);
  assert.match(panel, /Refresh local inventory/);
  assert.doesNotMatch(panel, /Check for updates|Update all/);
  assert.match(panel, /local offline bundles/);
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
  const signer = readFileSync('desktop/packaging/ComponentCatalogSigner/Program.cs', 'utf8');

  assert.match(release, /ComponentCatalogSigningKeyPath/);
  assert.doesNotMatch(release + components, /ComponentBaseUri|component_catalog_uri/);
  const manager = readFileSync("runner/src/components.rs", "utf8");
  assert.doesNotMatch(manager, /mcp_client_builder|reqwest|https:\/\/components/);
  assert.match(release, /Build-ComponentCatalog\.ps1/);
  assert.match(release, /Windows core package must not contain the secondary runtime tree/);
  assert.match(release, /Windows core package must not freeze cloudflared/);
  assert.doesNotMatch(
    release.slice(release.indexOf('# Core package gate:'), release.indexOf('$msix=', release.indexOf('# Core package gate:'))),
    /runtime\/node\/node\.exe|runtime\/browser\/chrome\.exe|cloudflared\.exe",/,
  );

  for (const id of [
    'node-runtime',
    'git',
    'browser',
    'gitnexus',
    'shrimp',
    'lsp',
    'octofs',
    'terminal',
    'remote-access',
  ]) {
    assert.match(components, new RegExp(`"${id}"`));
  }
  assert.match(components, /Remove-Item -LiteralPath \(Join-Path \$Stage "runtime"\)/);
  assert.match(components, /component_catalog_public_key/);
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
  assert.match(agent, /components::resource\(&self\.config_dir, "remote-access", None, "cloudflared"\)/);
});
