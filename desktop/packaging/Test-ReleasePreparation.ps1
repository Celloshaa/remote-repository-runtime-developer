[CmdletBinding()]
param()

$ErrorActionPreference="Stop"
Set-StrictMode -Version Latest
$scriptPath=Join-Path $PSScriptRoot "Build-WindowsRelease.ps1"
$tokens=$null; $parseErrors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile($scriptPath,[ref]$tokens,[ref]$parseErrors)
if($parseErrors.Count){throw ($parseErrors | Out-String)}
# Load the actual preparation helpers without invoking builds, signing or packaging.
foreach($name in @("Sha","Download","Run-WithRetry","Get-NpmAuditReceiptPath","Write-NpmAuditReceipt","Test-FreshNpmAuditReceipt","Run-NpmAudit")) {
  $definition=$ast.Find({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $name},$true)
  if(-not $definition){throw "Missing helper $name"}
  . ([scriptblock]::Create($definition.Extent.Text))
}

$testRoot=Join-Path $env:TEMP ("Developer-release-preparation-test-"+[guid]::NewGuid())
$BuildRoot=Join-Path $testRoot "D-build"
$LegacyBuildRoot=Join-Path $testRoot "legacy-build"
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
  $cache=Get-ChildItem (Join-Path $BuildRoot "download-cache") -File
  $legacyCache=Join-Path $LegacyBuildRoot "download-cache"
  New-Item -ItemType Directory -Force -Path $legacyCache | Out-Null
  Move-Item -LiteralPath $cache.FullName -Destination $legacyCache
  Remove-Item -LiteralPath $destination
  Download $uri $destination $expected
  Check ($script:Downloads -eq 1) "Moving future builds to D: must reuse the existing cache"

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
  try {Download "https://example.invalid/other/fixture.bin" $destination $expected} catch {
    if($_.Exception.Message -notlike "Downloaded SHA-256 mismatch*"){throw}
    $rejected=$true
  }
  Check $rejected "Incorrect downloaded bytes must be rejected before cache activation"
  Check (-not(Test-Path $destination)) "Incorrect download must never reach staging"
  Check (@(Get-ChildItem (Join-Path $BuildRoot "download-cache") -File | Where-Object {$_.Extension -ne ".partial"}).Count -eq 0) "Incorrect download must never become a cache entry"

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
  Check ($scriptText -match '--exec /usr/bin/timeout 30s /usr/bin/npm audit --omit=dev --prefix \$linuxDestination') "WSL fallback audit must use explicit Linux executables with a finite deadline"
  Check ($scriptText -match 'Test-FreshNpmAuditReceipt \$Destination 120') "Network outage fallback must require a fresh identical-lock audit receipt"
  Check ($scriptText -match 'Write-NpmAuditReceipt \$Destination') "Successful official audit must persist a lock-bound receipt"
  Check ($scriptText -match 'Run-NpmAudit\s+\(Join-Path \$nodeRuntime "npm\.cmd"\)\s+\$nodeTools') "Node-tools audit must use the same mandatory transport fallback"
  Check (([regex]::Matches($scriptText,'--no-audit')).Count -ge 3) "npm ci must not duplicate the explicit mandatory audit gates"
  Check ($scriptText -match '\$terminalAuditLockSha=Sha \(Join-Path \$windowsTerminalRoot "package-lock\.json"\)') "Audited Windows terminal lock hash must be captured"
  Check ($scriptText -match 'lock_sha=\$\(sha256sum "\$terminal_root/package-lock\.json"') "WSL terminal must verify its rebuilt dependency lock hash"
  Check ($scriptText -match 'test "\$lock_sha" = "\$4"') "WSL terminal must match the exact audited lock hash"
  Check ($scriptText -notmatch 'while ! timeout 30s "\$node" "\$npm" audit --omit=dev --prefix "\$terminal_root"') "Identical WSL dependency graph must not repeat the external advisory request"

  Check ($scriptText -match 'ValidateSet\("Production","Preview","V7"\)') "Release channel validation must include V7"
  Check ($scriptText -match '"V7"\{"Developer\.V7"\}') "V7 package/app identity must be Developer.V7"
  Check ($scriptText -match '"V7"\{"channel\.v7\.json"\}') "V7 release must load channel.v7.json"
  $v7Channel=Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot "channel.v7.json")|ConvertFrom-Json
  Check ($v7Channel.state_root -eq "DeveloperV7") "V7 state root must be independent"
  Check ($v7Channel.slug -eq "mcp") "V7 Runner slug must use the canonical independent network identity"
  Check ($v7Channel.preferred_port -eq 57724) "V7 preferred local port must not collide with existing channels"
  Check ($scriptText -match '\$setupDisplayName=switch\(\$Channel\).*"V7"\{"Developer v7"\}') "V7 installer display identity must be independent"
  Check ($scriptText -match '\$installDirName=switch\(\$Channel\).*"V7"\{"Developer v7"\}') "V7 default install directory must be independent"
  $issText=Get-Content -Raw (Join-Path $PSScriptRoot "DeveloperSetup.iss.in")
  Check ($issText -match 'DefaultDirName=\{autopf\}\\__INSTALL_DIR_NAME__') "Installer template must use channel-specific install directory"

  Write-Output "PASS: release script parses; acquisition/cache reuse, mandatory audit retry, audited-lock WSL reuse, and V7 side-by-side identity (zero build/signing)"
} finally {
  Remove-Item -LiteralPath $testRoot -Recurse -Force -ErrorAction SilentlyContinue
}
