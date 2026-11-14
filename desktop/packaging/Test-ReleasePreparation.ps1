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
  $componentManifest=Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot "components.manifest.json")|ConvertFrom-Json
  $browserComponent=@($componentManifest.components)|Where-Object {$_.id -eq "browser"}|Select-Object -First 1
  Check ($browserComponent -and $browserComponent.description -match 'Developer-owned Google Chrome Stable') "Browser component must describe the Chrome Stable attach lifecycle"
  Check ($componentScriptText -notmatch 'chrome="browser/chrome\.exe"|runtime/browser|Chrome for Testing') "Browser component must package only the MCP runtime, not Chrome for Testing"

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
  $issText=Get-Content -Raw (Join-Path $PSScriptRoot "DeveloperSetup.iss.in")
  Check ($issText -match 'DefaultDirName=\{autopf\}\\__INSTALL_DIR_NAME__') "Installer template must use channel-specific install directory"
  Check ($issText -match 'OutputBaseFilename=__OUTPUT_BASE_FILENAME__') "Installer template must use channel-specific output artifact name"

  Check ($issText -match "PortableRoot := AddBackslash\(SourceRoot\) \+ 'Developer-\{#MyAppVersion\}-windows-x64'") "Root installer must probe the adjacent versioned portable media directory"
  Check ($issText -match "FileExists\(AddBackslash\(Root\) \+ 'artifacts\\manifest\.json'\)") "Automatic artifact media must require a portable manifest"
  Check ($issText -notmatch "DirExists\(AddBackslash\(Root\) \+ 'components'\)") "A parent components directory alone must never be accepted as verified offline media"
  Check ($issText -match '\[InstallDelete\][\s\S]*Type:\s*filesandordirs;\s*Name:\s*"\{app\}\\wwwroot"') "Installer upgrades must delete the release-owned wwwroot tree before copying the new UI"
  Check (([regex]::Matches($issText,'Type:\s*filesandordirs;\s*Name:\s*"\{app\}\\wwwroot"')).Count -eq 1) "Installer must have exactly one scoped wwwroot replacement rule"
  Check ($issText -match 'UsePreviousAppDir=yes') "Installer upgrades must preserve the previous install directory"
  Check ($issText -match 'ValueName:\s*"InstallDirectory";\s*ValueData:\s*"\{app\}"') "Installer must persist the canonical install root"
  Check ($issText -match 'PrepareToInstall[\s\S]*Upgrades must preserve that install root and owner state') "Installer must fail closed before copying when an upgrade targets a different directory"
  Check ($issText -match 'PageID = wpSelectDir[\s\S]*ExistingInstallRoot') "Installer must suppress directory relocation during an existing installation upgrade"
  Check ($issText -match 'Register-DeveloperIdentity\.ps1[\s\S]*-PackageName ""__PACKAGE_NAME__""') "Installer must pass the package identity into the refresh step"
  Check ($issText -match 'Filename:\s*"\{app\}\\Developer\.exe"[\s\S]*Flags:\s*nowait runasoriginaluser') "Installer must relaunch Developer after both interactive and silent upgrades"
  Check ($issText -notmatch 'skipifsilent') "Silent upgrades must never leave Developer stopped"
  Check ($issText -match 'RestartApplications=no') "Installer must not independently restart processes; explicit post-bootstrap Developer relaunch is the single restart authority"
  Check ($issText -match "ExtractTemporaryFile\('Stop-DeveloperForUpdate\.ps1'\)") "Existing-install upgrades must extract the bundled pre-copy shutdown helper"
  Check ($issText -match 'Stop-DeveloperForUpdate\.ps1[\s\S]*-InstallRoot "'' \+ ExistingInstallRoot') "Update shutdown must receive the exact preserved install root"
  Check ($scriptText -match 'Stop-DeveloperForUpdate\.ps1') "Windows release staging must package the update shutdown helper"

  $updateShutdownText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "Stop-DeveloperForUpdate.ps1"))
  Check ($updateShutdownText -match 'Join-Path \$root ''Developer\.exe''') "Update shutdown must target Developer.exe only under the selected install root"
  Check ($updateShutdownText -match 'Join-Path \$root ''repository-runner\.exe''') "Update shutdown must target repository-runner.exe only under the selected install root"
  Check ($updateShutdownText -match 'taskkill\.exe.*?/PID.*?/T.*?/F') "Update shutdown must terminate the exact selected process tree, including Runner-owned children"
  Check ($updateShutdownText -match 'if \(\$remainingRoot\.Count -eq 0\)') "Update shutdown success must depend on install-root executables being gone"
  Check ($updateShutdownText -notmatch '\$remainingKnown') "Update shutdown must not fail merely because an external descendant survives or reparents"
  Check ($updateShutdownText -notmatch 'DeveloperD8\\instance|Remove-Item') "Update shutdown must never delete or reset owner state"

  $identityRegistrationText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "Register-DeveloperIdentity.ps1"))
  Check ($identityRegistrationText -match 'Get-AppxPackage -Name \$PackageName') "Identity refresh must find the current user's prior sparse identity"
  Check ($identityRegistrationText -match 'Remove-AppxPackage -Package \$_\.PackageFullName') "Identity refresh must remove the prior sparse identity before registering the new version"
  Check ($identityRegistrationText -match 'Add-AppxPackage .* -ForceUpdateFromAnyVersion') "Identity refresh must register the signed new sparse package against the preserved external location"
  $desktopProgramText=[IO.File]::ReadAllText((Join-Path $PSScriptRoot "../Developer.Desktop/Program.cs"))
  $singleInstanceGate=$desktopProgramText.IndexOf('if (!instance.IsCurrent)',[StringComparison]::Ordinal)
  $agentStart=$desktopProgramText.IndexOf('AgentProcessHost.EnsureStarted(configuration)',[StringComparison]::Ordinal)
  Check ($singleInstanceGate -ge 0 -and $agentStart -ge 0 -and $singleInstanceGate -lt $agentStart) "Secondary Desktop instances must redirect before the primary Agent lifecycle is touched"
  Check ($desktopProgramText -match 'secondary-instance-redirect') "Desktop must retain diagnostic evidence for secondary-instance redirect"

  Write-Output "PASS: release script parses; acquisition/cache reuse, Windows-only runtime payloads, exact Desktop/Online UI identity, mandatory audit retry, side-by-side identity isolation, and primary-only Agent ownership (zero build/signing)"
} finally {
  Remove-Item -LiteralPath $testRoot -Recurse -Force -ErrorAction SilentlyContinue
}
