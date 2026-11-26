[CmdletBinding()]
param()

$ErrorActionPreference="Stop"
Set-StrictMode -Version Latest
$scriptPath=Join-Path $PSScriptRoot "Build-WindowsRelease.ps1"
$tokens=$null; $parseErrors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($scriptPath,[ref]$tokens,[ref]$parseErrors)
if($parseErrors.Count){throw ($parseErrors | Out-String)}
# Load the actual preparation helpers without invoking builds, signing or packaging.
foreach($name in @("Sha","Directory-Manifest","Directory-Digest","Assert-SameTree","Download","Run-WithRetry","Resolve-PythonBuildTool","Get-NpmAuditReceiptPath","Write-NpmAuditReceipt","Test-FreshNpmAuditReceipt","Run-NpmAudit")) {
  $definition=$ast.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name},$true)
  if(-not $definition){throw "Missing helper $name"}
  . ([scriptblock]::Create($definition.Extent.Text))
}

$testRoot=Join-Path $env:TEMP ("Developer-release-preparation-test-"+[guid]::NewGuid())
$BuildRoot=Join-Path $testRoot "D-build"
$script:Downloads=0
$script:DownloadText="verified fixture"
function curl.exe {
  $script:Downloads++
  $output=$args[[Array]::IndexOf($args,"-o")+1]
  [IO.File]::WriteAllText($output,$script:DownloadText)
  $global:LASTEXITCODE=0
}
function Check([bool]$Condition,[string]$Message) {
  if(-not $Condition){throw $Message}
}

$script:RetryAttempts=0
function Invoke-AuditFixture {
  $script:RetryAttempts++
  if($script:RetryAttempts -lt 3) {
    $global:LASTEXITCODE=1
    return
  }
  $global:LASTEXITCODE=0
}

try {
  New-Item -ItemType Directory -Force -Path $testRoot | Out-Null
  $fixture=Join-Path $testRoot "fixture.bin"
  [IO.File]::WriteAllText($fixture,$script:DownloadText)
  $expected=Sha $fixture
  $leftUi=Join-Path $testRoot "ui-left"
  $rightUi=Join-Path $testRoot "ui-right"
  New-Item -ItemType Directory -Force -Path (Join-Path $leftUi "_assets"),(Join-Path $rightUi "_assets") | Out-Null
  [IO.File]::WriteAllText((Join-Path $leftUi "index.html"),"same-index")
  [IO.File]::WriteAllText((Join-Path $rightUi "index.html"),"same-index")
  [IO.File]::WriteAllText((Join-Path $leftUi "_assets/app.js"),"same-js")
  [IO.File]::WriteAllText((Join-Path $rightUi "_assets/app.js"),"same-js")
  Assert-SameTree $leftUi $rightUi "UI fixture"
  Check ((Directory-Digest $leftUi) -eq (Directory-Digest $rightUi)) "Identical UI trees must have the same release digest"
  [IO.File]::WriteAllText((Join-Path $rightUi "_assets/app.js"),"different-js")
  $treeRejected=$false
  try {Assert-SameTree $leftUi $rightUi "UI fixture"} catch {$treeRejected=$true}
  Check $treeRejected "Desktop/Online UI tree mismatch must fail release preparation"

  # Model the installer's scoped [InstallDelete] + copy behavior without building an installer.
  # A prior Vite hash must disappear while data outside the release-owned wwwroot tree survives.
  $upgradeRoot=Join-Path $testRoot "upgrade-install"
  $installedUi=Join-Path $upgradeRoot "wwwroot"
  $persistent=Join-Path $upgradeRoot "persistent-state"
  New-Item -ItemType Directory -Force -Path (Join-Path $installedUi "_assets"),$persistent | Out-Null
  [IO.File]::WriteAllText((Join-Path $installedUi "_assets/owner-oldhash.js"),"stale")
  [IO.File]::WriteAllText((Join-Path $persistent "keep.txt"),"owner-state")
  Remove-Item -LiteralPath $installedUi -Recurse -Force
  Copy-Item -LiteralPath $leftUi -Destination $installedUi -Recurse
  Assert-SameTree $leftUi $installedUi "Installer upgrade UI replacement fixture"
  Check (-not(Test-Path -LiteralPath (Join-Path $installedUi "_assets/owner-oldhash.js"))) "Installer upgrade must remove stale hashed UI assets"
  Check ((Get-Content -Raw -LiteralPath (Join-Path $persistent "keep.txt")) -eq "owner-state") "Scoped UI replacement must not delete persistent state outside wwwroot"

  $uri="https://example.invalid/pinned/fixture.bin"
  $destination=Join-Path $testRoot "stage/fixture.bin"
  Download $uri $destination $expected
  Check ($script:Downloads -eq 1) "Missing artifact must be acquired once"
  Check ((Sha $destination) -eq $expected) "Downloaded artifact must match the expected hash"
  Download $uri $destination $expected
  Check ($script:Downloads -eq 1) "Repeated preparation must reuse the valid staged artifact"

  Remove-Item -LiteralPath $destination
  Download $uri $destination $expected
  Check ($script:Downloads -eq 1) "Recreated staging must reuse the persistent cache"

  [IO.File]::WriteAllText($destination,"corrupt")
  $rejected=$false
  try {Download $uri $destination $expected} catch {
    if($_.Exception.Message -notlike "Cached SHA-256 mismatch*"){throw}
    $rejected=$true
  }
  Check $rejected "Corrupt staged artifacts must be rejected"
  Check ($script:Downloads -eq 1) "Corruption must not silently initiate a download"

  Remove-Item -LiteralPath $destination
  $script:DownloadText="incorrect upstream bytes"
  $rejected=$false
  $cacheCountBefore=@(Get-ChildItem (Join-Path $BuildRoot "download-cache") -File | Where-Object {$_.Extension -ne ".partial"}).Count
  try {Download "https://example.invalid/other/fixture.bin" $destination $expected} catch {
    if($_.Exception.Message -notlike "Downloaded SHA-256 mismatch*"){throw}
    $rejected=$true
  }
  Check $rejected "Incorrect downloaded bytes must be rejected before cache activation"
  Check (-not(Test-Path $destination)) "Incorrect download must never reach staging"
  Check (@(Get-ChildItem (Join-Path $BuildRoot "download-cache") -File | Where-Object {$_.Extension -ne ".partial"}).Count -eq $cacheCountBefore) "Incorrect download must never activate a new cache entry"

  Run-WithRetry "Invoke-AuditFixture" @() 3 0
  Check ($script:RetryAttempts -eq 3) "Transient audit failures must be retried but remain bounded"

  $auditFixture=Join-Path $testRoot "audit-fixture"
  New-Item -ItemType Directory -Force -Path $auditFixture|Out-Null
  [IO.File]::WriteAllText((Join-Path $auditFixture "package-lock.json"),'{"lockfileVersion":3}')
  Write-NpmAuditReceipt $auditFixture
  Check (Test-FreshNpmAuditReceipt $auditFixture 120) "Fresh audit receipt must validate for the identical package lock"
  $receipt=Get-NpmAuditReceiptPath $auditFixture
  $receiptData=Get-Content -Raw -LiteralPath $receipt.Path|ConvertFrom-Json
  Check ($receiptData.lock_sha256 -eq (Sha (Join-Path $auditFixture "package-lock.json"))) "Audit receipt must bind to package-lock SHA"
  [IO.File]::WriteAllText((Join-Path $auditFixture "package-lock.json"),'{"lockfileVersion":3,"changed":true}')
  Check (-not(Test-FreshNpmAuditReceipt $auditFixture 120)) "Audit receipt must not validate after package-lock changes"

  $scriptText=[IO.File]::ReadAllText($scriptPath)
  Check ($scriptText -match 'Run-NpmAudit\s+\$npm\s+\$Destination') "Windows terminal audit must remain mandatory"
  Check ($scriptText -match 'Run-WithRetry\s+\$Npm\s+@\("audit","--omit=dev","--prefix",\$Destination\)\s+3\s+2') "Windows npm audit must use bounded retry"
  Check ($scriptText -match 'Test-FreshNpmAuditReceipt \$Destination 120') "Network outage fallback must require a fresh identical-lock Windows audit receipt"
  Check ($scriptText -match 'Write-NpmAuditReceipt \$Destination') "Successful official audit must persist a lock-bound receipt"
  Check ($scriptText -match '\$npm=Join-Path \$NodeRoot "npm\.cmd"') "Node-tools audit must use the packaged Windows npm client"
  Check (([regex]::Matches($scriptText,'--no-audit')).Count -ge 2) "Windows npm install/ci staging must not duplicate the explicit mandatory audit gates"
  Check ($scriptText -notmatch 'wsl\.exe|runtime/wsl|unknown-linux|linux-x64|Install-WslTerminal') "Windows release must not build or package Linux/WSL runtime payloads"
  Check ($scriptText -match 'Windows-only mcpls runtime') "Windows release must explicitly retain only the Windows mcpls payload"
  Check ($scriptText -notmatch 'Chrome-For-Testing|chrome_for_testing|runtime/browser') "Windows release must not package a second Chrome authority; Developer Browser attaches to system Chrome Stable"

  $pythonBuildTool=Resolve-PythonBuildTool
  Check (Test-Path -LiteralPath $pythonBuildTool -PathType Leaf) "node-gyp Python resolver must return an existing executable"
  $pythonVersion=(& $pythonBuildTool --version 2>&1 | Out-String).Trim()
  Check ($pythonVersion -match '^Python\s+3\.(?:[89]|[1-9][0-9])(?:\.|$)') "node-gyp Python resolver must return Python 3.8+"
  Check ($scriptText -match '\$previousPython=\$env:PYTHON') "Windows terminal build must preserve caller PYTHON state"
  Check ($scriptText -match '\$env:PYTHON=Resolve-PythonBuildTool') "Windows terminal node-gyp configure must receive the resolved Python executable explicitly"
  Check ($scriptText -match '\$env:PYTHON=\$previousPython') "Windows terminal build must restore caller PYTHON state"
  $componentScriptText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "Build-ComponentCatalog.ps1"))
  $shrimpPatchText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../../setup/tooling/patch-shrimp-zod4.mjs"))
  Check ($shrimpPatchText -match 'rootPath = fileURLToPath\(firstFileRoot\.uri\);') "Shrimp Windows packaging must decode MCP file roots with fileURLToPath"
  Check ($shrimpPatchText -notmatch 'process\.exit\(0\)') "Shrimp compatibility stages must not skip later patches after an earlier patch is already applied"
  Check ($shrimpPatchText -match 'root URI decoder changed upstream; expected one legacy decoder') "Shrimp Windows root patch must fail closed on upstream source drift"
  Check ($shrimpPatchText -match 'return path\.resolve\(process\.cwd\(\), process\.env\.DATA_DIR\);') "Shrimp repository-bound relative DATA_DIR must resolve from the child process repository cwd"
  Check ($shrimpPatchText -match 'replaceAll\(rootPathDataDir, repositoryCwdDataDir\)') "Shrimp DATA_DIR must ignore stale MCP roots when repository binding is explicit"
  Check ($shrimpPatchText -match 'replace\(absoluteRootDataDir, exactAbsoluteDataDir\)') "Shrimp absolute DATA_DIR must not be suffixed by a stale MCP root basename"
  Check ($shrimpPatchText -match 'Shrimp DATA_DIR resolution changed upstream') "Shrimp repository DATA_DIR patch must fail closed on upstream path-resolution drift"
  $componentManifest=Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot "components.manifest.json")|ConvertFrom-Json
  $browserComponent=@($componentManifest.components)|Where-Object {$_.id -eq "browser"}|Select-Object -First 1
  Check ($browserComponent -and $browserComponent.description -match 'Developer-owned Google Chrome Stable') "Browser component must describe the Chrome Stable attach lifecycle"
  Check ($componentScriptText -notmatch 'chrome="browser/chrome\.exe"|runtime/browser|Chrome for Testing') "Browser component must package only the MCP runtime, not Chrome for Testing"
  $releasePinsText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../../release.toml"))
  $toolingManifest=Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot "../../setup/tooling/package.json")|ConvertFrom-Json
  foreach($pair in @(
    @{ Pin="typescript_language_server_release"; Dependency="typescript-language-server" },
    @{ Pin="typescript_release"; Dependency="typescript" }
  )) {
    $match=[regex]::Match($releasePinsText,"(?m)^"+[regex]::Escape($pair.Pin)+'\s*=\s*"([^"]+)"\s*$')
    Check $match.Success ("release.toml must pin "+$pair.Pin)
    Check (([string]$toolingManifest.dependencies.($pair.Dependency)) -eq $match.Groups[1].Value) ("Tooling dependency "+$pair.Dependency+" must match release.toml "+$pair.Pin)
  }
  $typescriptLspComponent=@($componentManifest.components)|Where-Object {$_.id -eq "lsp-typescript"}|Select-Object -First 1
  Check ($typescriptLspComponent -and $typescriptLspComponent.class -eq "recommended") "TypeScript LSP must be a recommended managed component"
  Check (@($typescriptLspComponent.dependencies) -contains "lsp-core") "TypeScript LSP must depend on lsp-core"
  Check (@($typescriptLspComponent.dependencies) -contains "node-runtime") "TypeScript LSP must depend on node-runtime"
  Check ([string]$typescriptLspComponent.resources.typescript_language_server -match 'typescript-language-server/lib/cli\.mjs$') "TypeScript LSP component must expose the language-server entrypoint"
  Check ([string]$typescriptLspComponent.resources.typescript_tsserver -match 'typescript/lib/tsserver\.js$') "TypeScript LSP component must carry the compatible TypeScript tsserver runtime"

  Check ($scriptText -match 'ValidateSet\("Production","Preview","V7","V8"\)') "Release channel validation must include isolated V7 and V8 channels"
  $componentScriptText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "Build-ComponentCatalog.ps1"))
  Check ($componentScriptText -match 'ValidateSet\("Production","Preview","V7","V8"\)') "Component catalog release channel validation must include V8"
  Check ($scriptText -match '"V7"\{"Developer\.V7"\}') "V7 package/app identity must be Developer.V7"
  Check ($scriptText -match '"V8"\{"Developer\.D8"\}') "D8 package/app identity must be Developer.D8"
  Check ($scriptText -match '"V7"\{"channel\.v7\.json"\}') "V7 release must load channel.v7.json"
  Check ($scriptText -match '"V8"\{"channel\.v8\.json"\}') "D8 release must load channel.v8.json"
  $v7Channel=Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot "channel.v7.json")|ConvertFrom-Json
  $v8Channel=Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot "channel.v8.json")|ConvertFrom-Json
  Check ($v7Channel.state_root -eq "DeveloperV7") "V7 state root must be independent"
  Check ($v7Channel.PSObject.Properties.Name -notcontains "slug") "V7 channel metadata must not define Machine/Runner identity; bootstrap derives exact OS username"
  Check ($v7Channel.preferred_port -eq 57724) "V7 preferred local port must not collide with existing channels"
  Check ($v8Channel.state_root -eq "DeveloperD8") "D8 state root must be independent"
  Check ($v8Channel.PSObject.Properties.Name -notcontains "slug") "D8 channel metadata must not define Machine/Runner identity; bootstrap derives exact OS username"
  Check ($v8Channel.preferred_port -eq 58724) "D8 preferred local port must be independent from D7"
  Check ($v8Channel.state_root -ne $v7Channel.state_root) "D8 and V7 must never share state roots"
  Check ($scriptText -match 'foreach\(\$field in @\("state_root","preferred_port"\)\)') "V7/D8 release collision checks must stay limited to channel-owned state/port identity, not Machine/Runner username"
  Check ($v8Channel.preferred_port -ne $v7Channel.preferred_port) "D8 and V7 must never share preferred ports"
  Check ($scriptText -match '\$setupDisplayName=switch\(\$Channel\).*"V7"\{"Developer v7"\}.*"V8"\{"Developer D8"\}') "V7 and D8 installer display identities must remain independent"
  Check ($scriptText -match '\$installDirName=switch\(\$Channel\).*"V7"\{"Developer v7"\}.*"V8"\{"Developer D8"\}') "V7 and D8 install directories must remain independent"
  Check ($scriptText -match '\$setupOutputBaseName=switch\(\$Channel\).*"V8"\{"DeveloperSetup-D8"\}') "D8 installer artifact name must not overwrite D7"
  Check ($scriptText -match 'D8 release identity collides with V7') "D8 packaging must fail closed on local identity collision"
  Check ($scriptText -match 'Developer D8 releases must be built from the single final source branch main') "D8 packaging must require the main final source branch"
  Check ($scriptText -match 'Assert-SameTree \$onlineUi \$desktopUi "Desktop and Online UI"') "D8 packaging must compare exact Desktop and Online UI trees"
  Check ($scriptText -notmatch '"exec","vite","build"') "Windows release script must not run an independent second UI build"
  Check ($scriptText -match 'Local\\OpenAI\.Developer\.WindowsRelease') "Windows release staging must be protected by a global single-writer mutex"
  Check ($scriptText -match '\.WaitOne\(0\)') "Concurrent Windows release builds must fail fast before staging mutation"
  Check ($scriptText -match 'finally\s*\{[\s\S]*ReleaseMutex\(\)[\s\S]*Dispose\(\)') "Windows release mutex must be released and disposed from a script-level finally block"
  Check (([regex]::Matches($scriptText,'ReleaseMutex\(\)')).Count -eq 1) "Windows release mutex release must have one finally-owned authority"
  Check ($scriptText -match '\$WorkIdentity="\$SourceSnapshotName-r\$PackageRevision\$variantSuffix"') "Every package revision and Windows target must use a deterministic revision-specific staging identity"
  Check ($scriptText -match '\("windows-release/"\+\$WorkIdentity\)') "Windows release staging must use the revision-specific Work identity"
  Check ($scriptText -match '\("windows-release-msbuild/"\+\$WorkIdentity\)') "Windows MSBuild staging must use the revision-specific Work identity"
  Check ($scriptText -match '\$PackageVersion=\$pins\["release\.package_version"\]') "Windows packaging must read the monotonic package version from release.toml"
  Check ($scriptText -match '\$MsixVersion="\$PackageVersion\.\$PackageRevision"') "MSIX identity must derive from release.package_version, not the public product version"
  Check ($scriptText -match 'package_version=\$MsixVersion') "Signed release metadata must carry the resolved package version"
  Check ($scriptText -match '\$setupTemplate=\$setupTemplate\.Replace\("__PACKAGE_VERSION__",\$MsixVersion\)') "Installer must receive the exact resolved sparse package version for post-drain identity verification"
  $issText=Get-Content -Raw (Join-Path $PSScriptRoot "DeveloperSetup.iss.in")
  Check ($issText -match 'DefaultDirName=\{autopf\}\\__INSTALL_DIR_NAME__') "Installer template must use channel-specific install directory"
  Check ($issText -match 'OutputBaseFilename=__OUTPUT_BASE_FILENAME__') "Installer template must use channel-specific output artifact name"

  Check ($issText -match "PortableRoot := AddBackslash\(SourceRoot\) \+ 'Developer-\{#MyAppVersion\}-windows-x64'") "Root installer must probe the adjacent versioned portable media directory"
  Check ($issText -match "FileExists\(AddBackslash\(Root\) \+ 'artifacts\\manifest\.json'\)") "Automatic artifact media must require a portable manifest"
  Check ($issText -notmatch "DirExists\(AddBackslash\(Root\) \+ 'components'\)") "A parent components directory alone must never be accepted as verified offline media"
  Check ($issText -notmatch '\[InstallDelete\][\s\S]*\{app\}\\wwwroot') "Installer updates must never delete the serving release UI before cutover"
  Check ($issText -match 'CloseApplications=no') "Installer must leave the serving Developer process running during candidate staging"
  Check ($issText -match 'RestartApplications=no') "Installer must use the explicit release handoff as the only restart authority"
  Check ($issText -match 'DestDir:\s*"\{app\}\\releases\\\{#MyAppVersion\}"') "Installer must stage each core payload in a versioned side-by-side release directory"
  Check ($issText -notmatch 'DestDir:\s*"\{app\}"') "Installer must never overwrite the active core payload in place"
  Check ($issText -match 'UsePreviousAppDir=yes') "Installer upgrades must preserve the stable install container"
  Check ($issText -match 'ValueName:\s*"InstallDirectory";\s*ValueData:\s*"\{app\}"') "Installer must persist the stable install container"
  Check ($issText -match 'PrepareToInstall[\s\S]*Upgrades must preserve that install root and owner state') "Installer must fail closed before copy when an upgrade targets a different directory"
  Check ($issText -match 'PageID = wpSelectDir[\s\S]*ExistingInstallRoot') "Installer must suppress directory relocation during an existing installation upgrade"
  Check ($issText -notmatch 'Stop-DeveloperForUpdate\.ps1|ExtractTemporaryFile') "Installer must not contain a pre-copy shutdown path"
  Check ($scriptText -notmatch 'Stop-DeveloperForUpdate\.ps1') "Windows release staging must not package the obsolete pre-copy stop helper"
  Check ($scriptText -match 'Drain-DeveloperForUpdate\.ps1') "Windows release staging must package the post-cutover drain helper"
  Check ($scriptText -match 'Activate-DeveloperRelease\.ps1') "Windows release staging must package the activation transaction helper"
  $ownedSignIndex=$scriptText.IndexOf('Sign $ownedPath $signtool $SigningCertificateThumbprint $TimestampUri',[StringComparison]::Ordinal)
  $setupStageIndex=$scriptText.IndexOf('$setupStage=$stage',[StringComparison]::Ordinal)
  Check ($ownedSignIndex -ge 0 -and $setupStageIndex -gt $ownedSignIndex) "Release-owned core executables must be signed before the installer stage is selected"

  $activationIndex=$issText.IndexOf('Activate-DeveloperRelease.ps1',[StringComparison]::Ordinal)
  $shortcutIndex=$issText.IndexOf('CreateReleaseShortcuts(CandidateRoot, ConfigDir)',[StringComparison]::Ordinal)
  $drainIndex=$issText.IndexOf('Drain-DeveloperForUpdate.ps1',[StringComparison]::Ordinal)
  $identityFinalizeIndex=$issText.IndexOf('Developer sparse identity finalization',$drainIndex,[StringComparison]::Ordinal)
  $launchIndex=$issText.IndexOf("AddBackslash(CandidateRoot) + 'Developer.exe'",$identityFinalizeIndex,[StringComparison]::Ordinal)
  Check ($activationIndex -ge 0 -and $shortcutIndex -gt $activationIndex -and $drainIndex -gt $shortcutIndex -and $identityFinalizeIndex -gt $drainIndex -and $launchIndex -gt $identityFinalizeIndex) "Installer handoff must be activation -> shortcut switch -> old-release drain -> exact identity finalization -> candidate launch"
  Check ($issText -match '-ExpectedVersion\s+"\{#MyPackageVersion\}"\s+-RequireCurrent') "Post-drain identity finalization must require the exact build-resolved sparse package version"
  Check ($issText -match 'ExecAsOriginalUser') "Candidate activation/drain/identity-finalization/launch must execute in the original user context"
  Check ($issText -match 'CreateShellLink') "Shortcuts must be switched explicitly only after candidate activation"

  $activationPath=Join-Path $PSScriptRoot "Activate-DeveloperRelease.ps1"
  $activationTokens=$null; $activationErrors=$null
  [void][Management.Automation.Language.Parser]::ParseFile($activationPath,[ref]$activationTokens,[ref]$activationErrors)
  Check ($activationErrors.Count -eq 0) "Activation transaction helper must parse as PowerShell"
  $activationText=[IO.File]::ReadAllText($activationPath)
  $activationAst=[Management.Automation.Language.Parser]::ParseFile($activationPath,[ref]$activationTokens,[ref]$activationErrors)
  $responseCheck=$activationAst.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Confirm-CandidateRemoteReconciliation'},$true)
  . ([scriptblock]::Create($responseCheck.Extent.Text))
  Confirm-CandidateRemoteReconciliation '{"kind":"reconciled","changed":true}'
  Confirm-CandidateRemoteReconciliation '{"kind":"reconciled","changed":false}'
  foreach($invalid in @('{"kind":"provisioned","changed":true}','{"kind":"reconciled"}')) {
    $rejected=$false
    try { Confirm-CandidateRemoteReconciliation $invalid } catch { $rejected=$true }
    Check $rejected 'Activation must reject identity migration or an unconfirmed reconciliation response'
  }
  $normalizePathFunction=$activationAst.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Normalize-WindowsPath'},$true)
  $samePathFunction=$activationAst.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Test-SameWindowsPath'},$true)
  . ([scriptblock]::Create($normalizePathFunction.Extent.Text))
  . ([scriptblock]::Create($samePathFunction.Extent.Text))
  Check (Test-SameWindowsPath '\\?\D:\DeveloperBuild\candidate\repository-runner.exe' 'D:\DeveloperBuild\candidate\repository-runner.exe') 'Activation path identity must treat extended-length and normal Windows paths as the same executable'
  Check (Test-SameWindowsPath '\\?\UNC\server\share\candidate\repository-runner.exe' '\\server\share\candidate\repository-runner.exe') 'Activation path identity must normalize extended-length UNC paths'
  Check (-not (Test-SameWindowsPath 'D:\DeveloperBuild\candidate-a\repository-runner.exe' 'D:\DeveloperBuild\candidate-b\repository-runner.exe')) 'Activation path identity must still reject different candidate executables'
  Check ($activationText -match '\$start.FileName = \$setup') 'Remote reconciliation must execute the signed candidate helper, not resolve it through a draining old Agent'
  Check ($activationText -match '\$start.RedirectStandardInput = \$true') 'Cloudflare credentials must pass through stdin, never command arguments'
  Check ($activationText -notmatch '& \$runner windows-control --config-dir \$config reconcile-remote-release') 'Activation must not route cross-version resource resolution through the old serving Agent'
  $signedCoreIndex=$activationText.IndexOf("  Assert-SignedCore",[StringComparison]::Ordinal)
  $readinessIndex=$activationText.IndexOf("Invoke-SetupStep 'desktop-readiness'",[StringComparison]::Ordinal)
  $prepareIndex=$activationText.IndexOf("Invoke-Generation 'prepare'",[StringComparison]::Ordinal)
  $bootstrapIndex=$activationText.IndexOf("Invoke-SetupStep 'desktop-bootstrap'",[StringComparison]::Ordinal)
  $cutoverIndex=$activationText.IndexOf('$cutoverCommitted = $true',[StringComparison]::Ordinal)
  $startupHashIndex=$activationText.IndexOf("  Assert-StartupCoreHashes",[StringComparison]::Ordinal)
  $identityIndex=$activationText.IndexOf('& $register -PackagePath',[StringComparison]::Ordinal)
  $legacyReadinessIndex=$activationText.IndexOf("if (-not (Test-ContractReadiness))",$prepareIndex,[StringComparison]::Ordinal)
  $reconcileIndex=$activationText.IndexOf("    Invoke-RemoteReleaseReconcile",[StringComparison]::Ordinal)
  $convergenceIndex=$activationText.IndexOf('[void](Complete-ReconciledGenerationCommit $expectedCandidateGeneration)',$reconcileIndex,[StringComparison]::Ordinal)
  Check ($signedCoreIndex -ge 0 -and $readinessIndex -gt $signedCoreIndex -and $prepareIndex -gt $readinessIndex -and $bootstrapIndex -gt $prepareIndex -and $cutoverIndex -gt $bootstrapIndex -and $startupHashIndex -gt $cutoverIndex -and $identityIndex -gt $startupHashIndex -and $reconcileIndex -gt $identityIndex -and $convergenceIndex -gt $reconcileIndex) "Generation activation must be signed-core check -> readiness -> private prepare/reuse -> startup bootstrap -> rollback marker -> startup hashes -> identity -> secure Edge reconcile -> status-aware convergence"
  Check ($legacyReadinessIndex -ge 0 -and $legacyReadinessIndex -lt $bootstrapIndex) "Legacy hosts must fail closed on contract compatibility before startup authority changes"
  Check ($activationText -match 'ProtectedData\]::Unprotect') "Generation activation must reuse the current owner's DPAPI credential through the verified candidate provider"
  Check ($activationText -match 'Get-AuthenticodeSignature -LiteralPath \$core') "Activation must verify release-owned core signatures before startup hashing"
  Check ($activationText -match 'Get-FileHash -Algorithm SHA256 -LiteralPath \$core\.Path') "Activation must verify startup SHA-256 values against the signed candidate bytes"
  Check ($activationText -match '\$generationPrepared') "Activation transaction must track prepared candidate generation state"
  Check ($activationText -match '\$remoteReleaseReconciled') "Activation transaction must track the remote-release point of no automatic rollback"
  Check ($activationText -match 'function Test-ContractReadiness') "Activation must centralize candidate-vs-public contract verification for retry-safe use"
  Check ($activationText -match 'function Complete-ReconciledGenerationCommit') "Activation must have an explicit post-reconcile convergence helper"
  Check ($activationText -match 'for \(\$attempt=0; \$attempt -lt \$Attempts; \$attempt\+\+\)') "Post-reconcile generation convergence must retry within an explicit bounded loop"
  Check ($activationText -match 'Test-PreparedCandidateIdentity') "Activation must validate an existing prepared candidate before resuming it"
  Check ($activationText -match 'resuming prepared generation') "Activation must explicitly support resuming the same prepared candidate after interruption"
  Check ($activationText -match 'refusing to replace or abort unrelated work') "Activation must fail closed when a different generation candidate is already prepared"
  Check ($activationText -notmatch 'releaseMetadataPath|releaseMetadata\.version') "Activation must not bind candidate release identity to reused component-media release metadata"
  Check ($activationText -match '\$candidateRelease\s*=\s*\[string\]\$generationStatus\.active_release') "Activation recovery must bind an already-active candidate to generation-host release identity"
  Check ($activationText -match '\$candidateRelease\s*=\s*\[string\]\$generationStatus\.candidate_release') "Activation recovery must bind a resumed candidate to generation-host release identity"
  Check ($activationText -match '\$candidateRelease\s*=\s*\[string\]\$releaseProperty\.Value') "Activation preparation must bind a new candidate to generation-host release identity"
  Check ($activationText -match "Invoke-Generation 'abort'") "Pre-remote-reconcile activation failure must abort the prepared candidate generation"
  $remoteGuardIndex=$activationText.IndexOf('if ($remoteReleaseReconciled -and -not $generationCommitted)',[StringComparison]::Ordinal)
  $abortIndex=$activationText.IndexOf("Invoke-Generation 'abort'",[StringComparison]::Ordinal)
  Check ($remoteGuardIndex -ge 0 -and $abortIndex -gt $remoteGuardIndex) "Post-reconcile activation failure must preserve the prepared candidate before any abort path"
  Check ($activationText -match 'preserving candidate generation and startup authority for commit recovery') "Post-reconcile failure must explicitly preserve candidate/startup authority for recovery"
  Check ($activationText -match '\$previousStartup') "Activation transaction must retain the prior startup authority in memory for rollback"
  Check ($activationText -match '\[IO\.File\]::Replace\(\$temporary,\$startup,\$rollbackBackup,\$true\)') "Activation rollback must restore startup authority atomically with a valid backup path"
  Check ($activationText -notmatch '\[IO\.File\]::Replace\(\$temporary,\$startup,\$null') "Activation rollback must never pass a null backup path to File.Replace on Windows PowerShell"
  Check ($activationText -match 'Restore-StartupAuthority') "Pre-remote-reconcile activation failure must restore prior startup authority"
  Check ($activationText -match 'contract_prepare_mode') "Activation must capability-detect private-prepare generation hosts rather than infer support from release numbers"
  Check ($activationText -match 'Start-GenerationHostBridge') "Activation must bridge pre-V2 generation hosts before preparing a new-contract candidate"
  Check ($activationText -match 'generation-host-bridge') "Legacy host migration must start the dedicated verified generation-host bridge mode"
  Check ($activationText -match 'Restore-PreviousGenerationHost') "Pre-reconcile bridge failure must restore the previous generation host"
  $generationHostText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../../runner/src/generation_host.rs"))
  Check ($generationHostText -match 'contract_prepare_mode:\s*"private_identity"') "V2 generation status must advertise private candidate preparation capability"
  Check ($generationHostText -match 'candidate_executable:\s*Option<String>') "V2 generation status must expose prepared candidate executable identity for exact recovery checks"
  Check ($generationHostText -match 'generation-host-bridge') "Runner must expose the internal one-time generation host bridge command"
  Check ($generationHostText -match 'reconcile_registered_release') "Bridge host startup must reconcile packaged capabilities against the startup registry release"
  $resolverText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../../runner/src/resource_resolver.rs"))
  Check ($resolverText -match 'startup_registered_release') "Bridge startup must resolve the previous active core through verified startup registry authority"
  Check ($activationText -match '\$preserveExistingIdentity') "Same-version activation must explicitly track the byte-identical sparse identity preservation decision"
  Check ($activationText -match 'Get-AppxPackage -Name \$PackageName') "Same-version identity preservation must require an existing registered package"
  Check ($activationText -match 'Get-FileHash -Algorithm SHA256 -LiteralPath \$previousDesktop') "Same-version identity preservation must verify the previous Desktop bytes"
  Check ($activationText -match 'Get-FileHash -Algorithm SHA256 -LiteralPath \$desktop') "Same-version identity preservation must verify the candidate Desktop bytes"
  Check ($activationText -match '\$previousDesktopPath\s*-eq\s*\$candidateDesktopPath') "Sparse identity preservation must require the existing registration to already target the candidate Desktop path"

  $drainPath=Join-Path $PSScriptRoot "Drain-DeveloperForUpdate.ps1"
  $drainTokens=$null; $drainErrors=$null
  [void][Management.Automation.Language.Parser]::ParseFile($drainPath,[ref]$drainTokens,[ref]$drainErrors)
  Check ($drainErrors.Count -eq 0) "Post-cutover drain helper must parse as PowerShell"
  $drainText=[IO.File]::ReadAllText($drainPath)
  $handoffIndex=$drainText.IndexOf('--release-handoff',[StringComparison]::Ordinal)
  $closeIndex=$drainText.IndexOf('CloseMainWindow()',[StringComparison]::Ordinal)
  Check ($handoffIndex -ge 0 -and $closeIndex -gt $handoffIndex) "Old Desktop must detach generation-host ownership before graceful window close"
  Check ($drainText -notmatch '-PassThru\s+-Wait') "Candidate Desktop handoff must never wait indefinitely for a cross-identity redirect"
  Check ($drainText -match '\.WaitForExit\(3000\)') "Candidate Desktop handoff must use a bounded redirect probe"
  Check ($drainText -match '\$releaseHandoffDelivered') "Drain must track whether the old Desktop actually received release ownership detach"
  Check ($drainText -match 'Stop-ExactProcess \$handoff\.Id') "A candidate handoff probe that remains primary must be terminated before old-Desktop drain"
  Check ($drainText -match 'if \(\$releaseHandoffDelivered -or -not \$generationHostAvailable\)') "Graceful old-Desktop close is allowed only after detach or in legacy no-host mode"
  Check ($drainText -match 'previous Developer Desktop') "Missing handoff delivery must use a Desktop-only force drain that bypasses shutdown callbacks"
  Check ($drainText -match 'taskkill\.exe" /PID \$ProcessId /F' -and $drainText -notmatch 'taskkill\.exe[^\r\n]* /T(?: |$)') "Old Desktop/legacy force fallback must target only the selected PID"
  Check ($drainText -match 'windows-generation --config-dir \$config status') "Post-cutover drain must detect the serving generation host through its canonical management surface"
  Check ($drainText -match '\$generationHostAvailable -and \$name -eq ''repository-runner\.exe''') "Generation-aware drain must exclude host-owned Runner/core processes from packaging taskkill"
  Check ($drainText -match 'Is-UnderRoot \$exe \$candidate') "Old release drain must explicitly exclude the candidate release tree"
  Check ($drainText -notmatch 'Remove-Item') "Old release drain must never delete or reset owner state"

  $identityRegistrationText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "Register-DeveloperIdentity.ps1"))
  Check ($identityRegistrationText -notmatch 'Remove-AppxPackage') "Identity activation must never unregister the serving sparse package before the candidate registration succeeds"
  Check ($identityRegistrationText -match 'Add-AppxPackage .* -ForceUpdateFromAnyVersion -DeferRegistrationWhenPackagesAreInUse') "Identity activation must defer registration while the serving app is in use"
  Check ($identityRegistrationText -match '\[switch\]\$RequireCurrent') "Identity helper must expose an explicit fail-closed current-registration verification mode"
  Check ($identityRegistrationText -match '\$ExpectedVersion') "Identity helper must accept the expected sparse package version"
  Check ($identityRegistrationText -match '\[string\]\$_.Version -eq \$ExpectedVersion') "Current identity verification must require an exact registered package version match"
  Check ($identityRegistrationText -match 'did not converge to expected version') "Identity helper must fail closed when deferred registration remains stale after drain"

  $bootstrapText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../../setup/src/desktop_bootstrap.rs"))
  Check ($bootstrapText -match 'pub\(crate\) fn readiness') "Setup helper must expose side-effect-free candidate readiness"
  Check ($bootstrapText -match 'MoveFileExW') "Startup authority activation must use Windows atomic replacement"
  Check ($bootstrapText -match 'atomic_write\(&path, text\.as_bytes\(\)\)') "desktop-bootstrap must atomically commit startup authority as its final write"
  $desktopProgramText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../Developer.Desktop/Program.cs"))
  $singleInstanceGate=$desktopProgramText.IndexOf('if (!instance.IsCurrent)',[StringComparison]::Ordinal)
  $agentStart=$desktopProgramText.IndexOf('AgentProcessHost.EnsureStarted(configuration)',[StringComparison]::Ordinal)
  Check ($singleInstanceGate -ge 0 -and $agentStart -ge 0 -and $singleInstanceGate -lt $agentStart) "Secondary Desktop instances must redirect before the primary Agent lifecycle is touched"
  Check ($desktopProgramText -match 'secondary-instance-redirect') "Desktop must retain diagnostic evidence for secondary-instance redirect"
  $agentHostText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../Developer.Desktop/AgentProcessHost.cs"))
  Check ($agentHostText -match '"generation-host"') "Desktop must launch the stable generation host rather than a semantic core directly"
  Check ($agentHostText -match '"windows-generation"') "Desktop restart/shutdown must use generation-host management"
  Check ($agentHostText -match 'DetachForReleaseHandoff') "Desktop must support explicit release ownership detach before installer drain"
  Check ($agentHostText -match '_releaseHandoff') "ShutdownOwned must preserve the stable host after release ownership detach"
  Check ($agentHostText -notmatch 'CreateJobObject|AssignProcessToJobObject|JobObjectLimitKillOnJobClose') "Desktop must not kill the stable generation host through a Desktop-lifetime Job Object"

  $personalFinalizerPath=Join-Path $PSScriptRoot "Finalize-DeveloperPersonalMedia.ps1"
  $personalInstallPath=Join-Path $PSScriptRoot "Install-DeveloperPersonal.ps1"
  $personalSeedPath=Join-Path $PSScriptRoot "Seed-DeveloperPersonalCredentials.ps1"
  $personalBootstrapPath=Join-Path $PSScriptRoot "Invoke-DeveloperPersonalBootstrap.ps1"
  foreach($personalPath in @($personalFinalizerPath,$personalInstallPath,$personalSeedPath)) {
    $personalTokens=$null; $personalErrors=$null
    [void][Management.Automation.Language.Parser]::ParseFile($personalPath,[ref]$personalTokens,[ref]$personalErrors)
    Check ($personalErrors.Count -eq 0) ("Personal media PowerShell script must parse: "+[IO.Path]::GetFileName($personalPath))
  }
  $personalFinalizerText=[IO.File]::ReadAllText($personalFinalizerPath)
  $personalInstallText=[IO.File]::ReadAllText($personalInstallPath)
  $personalSeedText=[IO.File]::ReadAllText($personalSeedPath)
  $personalBootstrapText=[IO.File]::ReadAllText($personalBootstrapPath)
  Check ($personalFinalizerText -match '\$productVersion\s*=\s*\[string\]\$release\.version') "Personal media finalizer must use release.json.version as product-version authority"
  Check ($personalFinalizerText -match '\$packageVersion\s*=\s*\[string\]\$release\.package_version') "Personal media finalizer must use release.json.package_version as installer file-version authority"
  Check ($personalFinalizerText -match 'release=\$productVersion') "Personal bootstrap seed must carry the canonical product version"
  Check ($personalFinalizerText -match 'AppVersion=__PRODUCT_VERSION__') "Personal Inno AppVersion must derive from the canonical product version"
  Check ($personalFinalizerText -match 'VersionInfoVersion=__PACKAGE_VERSION__') "Personal Inno VersionInfoVersion must derive from the canonical package version"
  Check ($personalFinalizerText -match '\$template\.Replace\([\s\S]*__PRODUCT_VERSION__[\s\S]*\$productVersion[\s\S]*Replace\([\s\S]*__PACKAGE_VERSION__[\s\S]*\$packageVersion') "Personal Inno template must substitute both canonical release versions"
  Check ($personalFinalizerText -match '\$readme="Developer \$productVersion') "Personal USB README must report the canonical product version"
  Check ($personalSeedText -match '\$releaseVersion\s*=\s*\[string\]\$release\.version') "Personal seed must read release.json.version"
  Check ($personalSeedText -match '\$seedRelease\s*-cne\s*\$releaseVersion') "Personal seed must reject a bootstrap release that does not match release.json"
  Check ($personalSeedText -match 'ProtectedData\]::Protect') "Personal seed must retain DPAPI protection"
  Check ($personalSeedText -match 'DataProtectionScope\]::CurrentUser') "Personal seed must protect credentials for the target Windows user"
  Check ($personalSeedText -match '\$allowedSeedFields\s*=\s*@\(' -and $personalSeedText -match 'cloudflare_api_b64.*cloudflare_owner_b64.*github_token_b64.*workers_ai.*cloudflare_accounts.*network') "Personal media must retain the exact shared-credential allowlist"
  Check ($personalInstallText -match '\$productVersion\s*=\s*\[string\]\$release\.version') "Personal installer must use release.json.version as product-version authority"
  Check ($personalInstallText -match '\$packageVersion\s*=\s*\[string\]\$release\.package_version') "Personal installer must validate the canonical package version"
  Check ($personalInstallText -match '\$candidateRoot\s*=\s*Join-Path[\s\S]*releases\\[\s\S]*\+\s*\$productVersion') "Personal installer must activate the side-by-side release directory selected by release.json.version"
  Check ($personalInstallText -match '\$generation\.active_release\s*-eq\s*\$productVersion') "Personal installer must verify the active generation against release.json.version"
  Check ($personalInstallText -match '\$contract\.release_version\s*-ne\s*\$productVersion') "Personal installer must verify contract release_version against release.json.version"
  Check ($personalInstallText -match 'Developer-\$productVersion-Installer') "Personal installer GitHub User-Agent must use the canonical product version"
  $existingSeedSkipIndex=$personalInstallText.IndexOf('Existing target credentials and owner state retained; personal media seed skipped.',[StringComparison]::Ordinal)
  $existingSeedElseIndex=if($existingSeedSkipIndex -ge 0){$personalInstallText.IndexOf('} else {',$existingSeedSkipIndex,[StringComparison]::Ordinal)}else{-1}
  $seedInvocationIndex=$personalInstallText.IndexOf('$seedResult = & (Join-Path $bundle', [StringComparison]::Ordinal)
  $existingBranchStart=$personalInstallText.IndexOf('if ($identityMarkerCount -gt 0)',[StringComparison]::Ordinal)
  Check ($existingSeedSkipIndex -ge 0 -and $existingSeedElseIndex -gt $existingSeedSkipIndex -and $seedInvocationIndex -gt $existingSeedElseIndex) "Existing personal installs must skip the media Seed call; Seed is reserved for fresh targets"
  Check ($existingBranchStart -ge 0 -and $existingSeedSkipIndex -gt $existingBranchStart) "Existing-target identity detection must run before the Seed decision"
  $existingBranchText=if($existingBranchStart -ge 0 -and $existingSeedSkipIndex -gt $existingBranchStart){$personalInstallText.Substring($existingBranchStart,$existingSeedSkipIndex-$existingBranchStart)}else{''}
  Check ($existingBranchText -notmatch 'Seed-DeveloperPersonalCredentials|WriteAllBytes|WriteAllText|Set-Content') "Existing-target preservation branch must not seed or write credential/state files"
  Check ($personalInstallText -match '\$identityMarkerCount\s*-ne\s*\$identityPaths\.Count[\s\S]*Existing Developer identity is incomplete; refusing to overwrite') "Partial existing identity markers must fail closed before seeding"
  Check ($personalInstallText -match '\$existingTargetIdentity\.slug\s*-cne\s*\$targetUsername[\s\S]*Existing Developer identity does not match this Windows user') "Existing identity must match the normalized target Windows username"
  Check ($personalInstallText -match '\$githubPath\s*=\s*\[string\]\$githubOwner\[0\]\.source_path') "Existing target GitHub validation must resolve the current Vault source path"
  Check ($personalInstallText -match 'ProtectedData\]::Unprotect[\s\S]*\$githubPath[\s\S]*DataProtectionScope\]::CurrentUser') "Existing target GitHub validation must decrypt its current-user DPAPI credential, not the USB seed"
  foreach($personalText in @($personalFinalizerText,$personalInstallText,$personalSeedText)) {
    Check ($personalText -notmatch '2\.4\.12|9\.0\.14\.0') "Personal media scripts must not hardcode the previous product or package version"
  }
  $existingReturnIndex=$personalBootstrapText.IndexOf("Write-Host 'Existing target Runner and tunnel retained; activation owns the startup cutover.'",[StringComparison]::Ordinal)
  $existingReturnBodyIndex=-1
  if($existingReturnIndex -ge 0) {
    $existingReturnBodyIndex=$personalBootstrapText.IndexOf('return',$existingReturnIndex,[StringComparison]::Ordinal)
  }
  $freshTargetBootstrapIndex=$personalBootstrapText.IndexOf('& $setup desktop-bootstrap',[StringComparison]::Ordinal)
  Check ($existingReturnIndex -ge 0 -and $existingReturnBodyIndex -gt $existingReturnIndex -and $freshTargetBootstrapIndex -gt $existingReturnBodyIndex) "Existing personal installs must return before fresh-target identity/tunnel provisioning"
  Write-Output "PASS: release script parses; side-by-side generation activation, personal-media release.json version authority, preserve-first credential seeding, and Desktop/SCM shared host ownership are enforced (zero build/signing)"
} finally {
  Remove-Item -LiteralPath $testRoot -Recurse -Force -ErrorAction SilentlyContinue
}
