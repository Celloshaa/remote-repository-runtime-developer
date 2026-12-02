import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

test('commercial setup is one signed Inno EXE with owner-selectable install directory', () => {
  const release = readFileSync('desktop/packaging/Build-WindowsRelease.ps1', 'utf8');
  const script = readFileSync('desktop/packaging/DeveloperSetup.iss.in', 'utf8');
  const pins = readFileSync('release.toml', 'utf8');

  assert.match(pins, /inno_setup = "7\.1\.0"/);
  assert.match(pins, /inno_setup_x64_sha256 = "0362a383ed217d4c4239b5933866dd96d3eb2102737da92f80f6057a4b40df2f"/);
  assert.match(release, /Inno-Compiler/);
  assert.match(release, /Assert-Signer \$installer "Pyrsys B\.V\."/);
  assert.match(release, /--version/);
  assert.match(release, /--no-ide-signtools/);
  assert.match(release, /--signtool=developer=/);
  assert.match(release, /DeveloperSetup\.exe/);
  assert.doesNotMatch(release, /\.msixbundle/);
  assert.doesNotMatch(release, /\.appinstaller/);

  assert.match(script, /DisableDirPage=no/);
  assert.match(script, /OutputBaseFilename=__OUTPUT_BASE_FILENAME__/);
  assert.match(script, /SignedUninstaller=yes/);
  assert.match(script, /SignTool=developer/);
  assert.match(script, /DefaultDirName=\{autopf\}\\__INSTALL_DIR_NAME__/);
  assert.match(script, /SetupArchitecture=x64/);
  assert.match(script, /ArchitecturesInstallIn64BitMode=x64compatible/);
  assert.match(script, /runasoriginaluser/);
  assert.match(script, /Register-DeveloperIdentity\.ps1/);
  assert.match(script, /-ExternalLocation ""\{app\}""/);
  assert.doesNotMatch(script, /api[_ -]?token|tunnel[_ -]?token|password/i);
});

test('D8 release uses one final branch and one UI artifact for Desktop and Online', () => {
  const release = readFileSync('desktop/packaging/Build-WindowsRelease.ps1', 'utf8');
  const edgeBuild = readFileSync('xtask/src/build_release.rs', 'utf8');

  assert.match(release, /Developer D8 releases must be built from the single final source branch main/);
  assert.match(release, /source_branch=\$branch/);
  assert.match(release, /ui_surface_sha256=\$uiSurfaceSha/);
  assert.match(release, /Assert-SameTree \$onlineUi \$desktopUi "Desktop and Online UI"/);
  assert.doesNotMatch(release, /"exec","vite","build"/);
  assert.match(edgeBuild, /ui\/scripts\/generate-pwa-icons\.mjs/);
  assert.match(edgeBuild, /"repository-runtime-ui"[\s\S]*"vite"[\s\S]*"build"/);
  assert.ok(
    edgeBuild.indexOf('ui/scripts/generate-pwa-icons.mjs') < edgeBuild.indexOf('"repository-runtime-ui"'),
    'PWA raster icons must be generated before the canonical Vite build',
  );

  const edgeBuildIndex = release.indexOf('"xtask","edge-build"');
  const desktopPublishIndex = release.indexOf('"publish",');
  assert.ok(edgeBuildIndex >= 0 && desktopPublishIndex >= 0 && edgeBuildIndex < desktopPublishIndex);
});

test('sparse identity preserves package identity without owning install location', () => {
  const manifest = readFileSync('desktop/packaging/SparseAppxManifest.xml.in', 'utf8');
  const register = readFileSync('desktop/packaging/Register-DeveloperIdentity.ps1', 'utf8');

  assert.match(manifest, /AllowExternalContent>true/);
  assert.match(manifest, /RuntimeBehavior="win32App"/);
  assert.match(manifest, /TrustLevel="mediumIL"/);
  assert.match(manifest, /Executable="Developer\.exe"/);
  assert.doesNotMatch(manifest, /StartupTask/);
  assert.match(register, /Add-AppxPackage -Path \$package -ExternalLocation \$external/);
  assert.doesNotMatch(register, /token|password|secret/i);
});

test('phase 2 credential contract preserves V7 first-run and one post-install Cloudflare authority', () => {
  const wizard = readFileSync('ui/src/features/onboarding/SetupWizard.tsx', 'utf8');
  const cloudflareOnboarding = readFileSync('ui/src/features/machine/CloudflareOnboardingPanel.tsx', 'utf8');
  const githubTokenPanel = readFileSync('ui/src/features/machine/GitHubTokenPanel.tsx', 'utf8');
  const cloudflareAccounts = readFileSync('ui/src/features/machine/CloudflareAccountsPanel.tsx', 'utf8');
  const connectionPanel = readFileSync('ui/src/features/machine/ConnectionHealthPanel.tsx', 'utf8');
  const credentialsApi = readFileSync('ui/src/api/credentials.ts', 'utf8');
  const ownerCredentials = readFileSync('runner/src/owner_credentials.rs', 'utf8');
  const windowsRelease = readFileSync('runner/src/windows_release.rs', 'utf8');

  const orderedSteps = [
    "{ id: 'network', label: 'Network' }",
    "{ id: 'cloudflare', label: 'Cloudflare' }",
    "{ id: 'github', label: 'GitHub' }",
    "{ id: 'workspace', label: 'Workspace' }",
    "{ id: 'components', label: 'Components' }",
    "{ id: 'review', label: 'Review' }",
  ];
  let previous = -1;
  for (const step of orderedSteps) {
    const index = wizard.indexOf(step);
    assert.ok(index > previous, `setup step must remain ordered: ${step}`);
    previous = index;
  }

  assert.match(wizard, /CloudflareOnboardingPanel store=\{props\.store\} editableCredentials/);
  assert.match(wizard, /GitHubTokenPanel store=\{props\.store\}/);
  assert.match(cloudflareOnboarding, /Cloudflare Account ID/);
  assert.match(cloudflareOnboarding, /API token/);
  assert.match(cloudflareOnboarding, /action:\s*'save_cloudflare_primary'/);
  assert.match(githubTokenPanel, /<textarea/);
  assert.match(githubTokenPanel, /action:\s*'save'/);
  assert.match(githubTokenPanel, /Validate & save/);

  assert.match(credentialsApi, /save_cloudflare_primary/);
  assert.match(ownerCredentials, /Mutation::SaveCloudflarePrimary/);
  assert.match(cloudflareAccounts, /action:\s*'save_cloudflare_primary'/);

  assert.match(cloudflareAccounts, /settings\.backups\.map/);
  assert.match(cloudflareAccounts, /backupCredentialId\(index\)/);
  assert.match(cloudflareAccounts, /<For each=\{pairs\(\)\}>/);
  assert.match(cloudflareAccounts, /type="text"/);
  assert.doesNotMatch(cloudflareAccounts, /Reveal|Hide|type=\{.*password/);
  assert.match(connectionPanel, /workersAiSettings\(runner\)/);
  assert.match(connectionPanel, /state\.credentialsVersion/);
  assert.doesNotMatch(windowsRelease, /install\.slug\s*!=\s*"d8"/);
});


test('shared onboarding is resumable and reuses existing product authorities', () => {
  const wizard = readFileSync('ui/src/features/onboarding/SetupWizard.tsx', 'utf8');
  const manage = readFileSync('ui/src/pages/ManagePage.tsx', 'utf8');
  const workspace = readFileSync('ui/src/features/workspace/WorkspacePanel.tsx', 'utf8');
  const projectsApi = readFileSync('ui/src/api/projects.ts', 'utf8');
  const state = readFileSync('runner/src/onboarding.rs', 'utf8');
  const githubTokenPanel = readFileSync('ui/src/features/machine/GitHubTokenPanel.tsx', 'utf8');
  const cloudflareOnboarding = readFileSync('ui/src/features/machine/CloudflareOnboardingPanel.tsx', 'utf8');
  const cloudflareAccounts = readFileSync('ui/src/features/machine/CloudflareAccountsPanel.tsx', 'utf8');
  const connectionPanel = readFileSync('ui/src/features/machine/ConnectionHealthPanel.tsx', 'utf8');
  const credentialCenter = readFileSync('ui/src/features/machine/CredentialCenterPanel.tsx', 'utf8');
  const windowsRelease = readFileSync('runner/src/windows_release.rs', 'utf8');

  for (const step of ['network', 'cloudflare', 'github', 'workspace', 'components', 'review', 'ready']) {
    assert.match(state, new RegExp(`"${step}"`));
  }
  assert.match(state, /onboarding\.json/);
  assert.match(state, /OnboardingRequirements/);
  assert.match(state, /remote_configured/);
  assert.match(state, /github_credential_ready/);
  assert.match(state, /workspace_ready/);
  assert.match(state, /components_ready/);
  assert.match(state, /install_path/);
  assert.match(wizard, /Progress saves automatically/);
  assert.match(wizard, /state\.onboarding\?\.install_path/);
  assert.match(wizard, /state\.onboarding\?\.updated_at/);
  assert.match(state, /assert!\(!serialized\.contains\("token"\)\)/);
  assert.match(state, /assert!\(!serialized\.contains\("password"\)\)/);
  assert.match(wizard, /NetworkProxyPanel store=\{props\.store\}/);
  assert.match(wizard, /CloudflareOnboardingPanel store=\{props\.store\}/);
  assert.match(wizard, /GitHubTokenPanel store=\{props\.store\}/);
  assert.match(wizard, /WorkspacePanel store=\{props\.store\} mode="storage"/);
  assert.match(wizard, /ExecutionEnvironmentPanel store=\{props\.store\}/);
  assert.match(wizard, /ComponentsPanel store=\{props\.store\}/);
  assert.match(wizard, /Cannot start yet/);
  assert.match(wizard, /Verify & finish/);
  assert.doesNotMatch(wizard, /This step is optional/);
  assert.match(manage, /resolveManageSurface/);
  assert.match(manage, /surface\(\) === 'setup-wizard'/);
  assert.doesNotMatch(manage, /state\.runnersLoaded && state\.selectedRunner/);
  assert.match(workspace, /mode\?: 'all' \| 'storage' \| 'github'/);
  assert.match(workspace, /catalogAutoLoadedRunner/);
  assert.match(workspace, /void loadCatalog\(1\)/);
  assert.match(workspace, /Browse for repository…/);
  assert.match(workspace, /Prepare &amp; register/);
  assert.match(workspace, /Developer inspects it first/);
  assert.match(workspace, /Developer will initialize Git here/);
  assert.match(workspace, /inspectExistingRepository/);
  assert.match(workspace, /inspection\(\)\.origin/);
  assert.match(workspace, /inspection\(\)\.branch/);
  assert.match(projectsApi, /action: 'inspect_repository'/);
  assert.match(projectsApi, /action: 'initialize_repository'/);
  assert.doesNotMatch(workspace, /label="Name"/);
  assert.match(wizard, /CloudflareOnboardingPanel store=\{props\.store\} editableCredentials/);
  assert.match(wizard, /GitHubTokenPanel store=\{props\.store\}/);
  assert.match(cloudflareOnboarding, /Cloudflare Account ID/);
  assert.match(cloudflareOnboarding, /action:\s*'save_cloudflare_primary'/);
  assert.match(githubTokenPanel, /ownerCredentials/);
  assert.match(githubTokenPanel, /<textarea/);
  assert.match(githubTokenPanel, /action:\s*'save'/);
  assert.match(githubTokenPanel, /Validate & save/);
  assert.match(cloudflareAccounts, /action:\s*'save_cloudflare_primary'/);
  assert.match(cloudflareAccounts, /type="text"/);
  assert.doesNotMatch(cloudflareAccounts, /type=\{.*password|Reveal|Hide/);
  assert.doesNotMatch(windowsRelease, /install\.slug\s*!=\s*"d8"/);
  assert.match(connectionPanel, /workersAiSettings\(runner\)/);
  assert.match(connectionPanel, /state\.credentialsVersion/);
  assert.match(credentialCenter, /ownerCredentials/);
  assert.match(credentialCenter, /loadOnboarding\(\)/);
});

test('Cloudflare discovery enumerates accounts, zones and tunnels before mutation', () => {
  const onboarding = readFileSync('setup/src/onboarding.rs', 'utf8');
  const tunnel = readFileSync('setup/src/tunnel.rs', 'utf8');
  const panel = readFileSync('ui/src/features/machine/CloudflareOnboardingPanel.tsx', 'utf8');
  const bridge = readFileSync('desktop/Developer.Desktop/DesktopBridge.cs', 'utf8');

  assert.match(onboarding, /Request::Accounts/);
  assert.match(onboarding, /tunnel::inventory/);
  assert.match(onboarding, /selected_tunnel_id/);
  assert.match(tunnel, /pub async fn inventory/);
  assert.match(tunnel, /reusable: owned \|\| empty/);
  assert.match(tunnel, /selected_empty/);
  assert.match(tunnel, /explicitly select an empty Tunnel/);
  assert.match(panel, /Verify & discover/);
  assert.match(panel, /Create a new Developer Tunnel/);
  assert.match(panel, /Developer-owned/);
  assert.match(panel, /empty, reusable/);
  assert.match(panel, /in use, unavailable/);
  assert.match(panel, /editableCredentials/);
  assert.match(panel, /save_cloudflare_primary/);
  assert.match(bridge, /onboarding\.accounts/);
  assert.match(bridge, /cloudflare_profile_activate/);
});

test('Cloudflare profiles keep secrets out of UI and switch through Agent control', () => {
  const remote = readFileSync('runner/src/remote_access.rs', 'utf8');
  const agent = readFileSync('runner/src/agent_lifecycle.rs', 'utf8');
  const desktop = readFileSync('ui/src/app/desktop.ts', 'utf8');

  assert.match(remote, /cloudflare-profiles\.json/);
  assert.match(remote, /api\.dpapi/);
  assert.match(remote, /tunnel\.dpapi/);
  assert.match(remote, /protect_secret/);
  assert.match(remote, /unprotect_secret/);
  assert.match(agent, /CloudflareProfileActivate/);
  assert.match(agent, /apply_remote_access/);
  assert.match(desktop, /activateCloudflareProfile/);
  assert.doesNotMatch(
    desktop.slice(
      desktop.indexOf('export interface CloudflareProfileSummary'),
      desktop.indexOf('export interface CloudflareProfilesSnapshot'),
    ),
    /token|secret|password/i,
  );
});
