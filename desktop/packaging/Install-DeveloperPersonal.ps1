[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$bundle = $PSScriptRoot
$releasePath = Join-Path $bundle 'release.json'
if (-not (Test-Path -LiteralPath $releasePath -PathType Leaf)) { throw 'Canonical media release.json is missing.' }
$release = Get-Content -LiteralPath $releasePath -Raw | ConvertFrom-Json
$productVersion = [string]$release.version
$packageVersion = [string]$release.package_version
if ($productVersion -notmatch '^\d+(?:\.\d+){2,3}$' -or $packageVersion -notmatch '^\d+(?:\.\d+){3}$') {
    throw 'Canonical product/package version metadata is invalid.'
}
$personalInstallLog = Join-Path $env:TEMP ("Developer-$productVersion-personal-install.log")
Start-Transcript -Path $personalInstallLog -Force | Out-Null
try {
Set-StrictMode -Version Latest
$env:USERNAME = [Environment]::UserName.ToLowerInvariant()
$os=[Environment]::OSVersion.Version
if ($os.Major -lt 10 -or ($os.Major -eq 10 -and $os.Build -lt 19041)) { throw "Developer $productVersion Win10 media requires Windows 10 build 19041 or newer." }
$bundle = $PSScriptRoot
$manifest = Get-Content -LiteralPath (Join-Path $bundle 'SHA256.json') -Raw | ConvertFrom-Json
Write-Host "Verifying Developer $productVersion USB installer files..."
foreach ($entry in $manifest.files) {
    $path = [IO.Path]::GetFullPath((Join-Path $bundle $entry.path))
    if (-not $path.StartsWith($bundle + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Invalid bundle manifest path.'
    }
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $entry.sha256) {
        throw "USB file checksum mismatch: $($entry.path)"
    }
}

$publisher = [string]$release.certificate_thumbprint
$certificatePath = Join-Path $bundle 'Developer-Publisher.cer'
$certificate = New-Object Security.Cryptography.X509Certificates.X509Certificate2($certificatePath)
if ($certificate.Thumbprint -ne $publisher) { throw 'Unexpected Developer publisher certificate.' }
$setup = Join-Path $bundle 'DeveloperCoreSetup.exe'
$signature = Get-AuthenticodeSignature -LiteralPath $setup
if (-not $signature.SignerCertificate -or $signature.SignerCertificate.Thumbprint -ne $publisher) {
    throw 'The installer is not signed by the expected Developer publisher.'
}
if (-not (Test-Path -LiteralPath ('Cert:\LocalMachine\TrustedPeople\' + $publisher))) {
    Write-Host 'Windows will request administrator approval to trust this Developer publisher for its signed package.'
    $quoted = $certificatePath.Replace("'", "''")
    $command = "Import-Certificate -FilePath '$quoted' -CertStoreLocation Cert:\LocalMachine\TrustedPeople -ErrorAction Stop | Out-Null"
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
    $trust = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -ArgumentList @('-NoProfile', '-NonInteractive', '-EncodedCommand', $encoded) -Verb RunAs -WindowStyle Hidden -Wait -PassThru
    if ($trust.ExitCode -ne 0) { throw 'Developer publisher trust was not installed.' }
}
if ((Get-AuthenticodeSignature -LiteralPath $setup).Status -ne 'Valid') {
    throw 'Windows could not validate the Developer installer signature.'
}

$configDir = Join-Path $env:LOCALAPPDATA 'DeveloperD8\instance'
$identityPaths = @(
    (Join-Path $configDir 'install.json'),
    (Join-Path $configDir 'startup.json'),
    (Join-Path $configDir 'tunnel-token.dpapi')
)
$identityMarkerCount = @($identityPaths | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }).Count
if ($identityMarkerCount -gt 0) {
    if ($identityMarkerCount -ne $identityPaths.Count) {
        throw 'Existing Developer identity is incomplete; refusing to overwrite target credentials or state.'
    }
    $existingTargetIdentity = Get-Content -LiteralPath $identityPaths[0] -Raw | ConvertFrom-Json
    $targetUsername = [Environment]::UserName.ToLowerInvariant()
    if ([string]$existingTargetIdentity.slug -cne $targetUsername -or [string]::IsNullOrWhiteSpace([string]$existingTargetIdentity.tunnel_id)) {
        throw 'Existing Developer identity does not match this Windows user; refusing to seed or replace credentials.'
    }
    $requiredExistingFiles = @(
        (Join-Path $configDir 'vault.json'),
        (Join-Path $configDir 'workers-ai.json'),
        (Join-Path $configDir 'cloudflare-api.dpapi'),
        (Join-Path $configDir 'credentials\cloudflare.owner.dpapi'),
        (Join-Path $configDir 'credentials\github.owner.dpapi')
    )
    foreach ($required in $requiredExistingFiles) {
        if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
            throw "Existing Developer credential/state file is missing; refusing to seed: $required"
        }
    }
    $vault = Get-Content -LiteralPath (Join-Path $configDir 'vault.json') -Raw | ConvertFrom-Json
    $workersAi = Get-Content -LiteralPath (Join-Path $configDir 'workers-ai.json') -Raw | ConvertFrom-Json
    $cloudflareAccounts = @(@($workersAi.primary) + @($workersAi.backups))
    if ($cloudflareAccounts.Count -lt 2) {
        throw 'Existing Developer Cloudflare account metadata is incomplete; refusing to seed over current state.'
    }
    foreach ($account in $cloudflareAccounts) {
        $entry = @($vault | Where-Object { [string]$_.id -eq [string]$account.credential_id })
        if ($entry.Count -ne 1 -or -not (Test-Path -LiteralPath ([string]$entry[0].source_path) -PathType Leaf)) {
            throw 'Existing Developer Cloudflare Vault credential is missing; refusing to seed over current state.'
        }
    }
    $githubOwner = @($vault | Where-Object { [string]$_.id -eq 'github.owner' })
    if ($githubOwner.Count -ne 1) {
        throw 'Existing Developer GitHub Vault credential is missing; refusing to seed over current state.'
    }
    $githubPath = [string]$githubOwner[0].source_path
    if (-not (Test-Path -LiteralPath $githubPath -PathType Leaf)) {
        throw 'Existing Developer GitHub DPAPI credential file is missing; refusing to seed over current state.'
    }
    Add-Type -AssemblyName System.Security
    $githubBytes = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($githubPath), $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)
    try { $githubToken = [Text.Encoding]::UTF8.GetString($githubBytes).Trim() }
    finally { [Array]::Clear($githubBytes, 0, $githubBytes.Length) }
    $seedResult = [pscustomobject]@{cloudflare_accounts=$cloudflareAccounts.Count;github_configured=$true}
    Write-Host 'Existing target credentials and owner state retained; personal media seed skipped.'
} else {
    $seedResult = & (Join-Path $bundle 'bootstrap\Seed-DeveloperPersonalCredentials.ps1') -MediaRoot $bundle -ConfigDirectory $configDir
    if ($seedResult.cloudflare_accounts -lt 2 -or -not $seedResult.github_configured) { throw 'Personal shared credentials were not persisted completely.' }
    $githubBytes = [Convert]::FromBase64String([string](Get-Content (Join-Path $bundle 'personal-bootstrap.json') -Raw | ConvertFrom-Json).github_token_b64)
    try { $githubToken = [Text.Encoding]::UTF8.GetString($githubBytes).Trim() }
    finally { [Array]::Clear($githubBytes, 0, $githubBytes.Length) }
}
if ([string]::IsNullOrWhiteSpace($githubToken)) { throw 'Personal GitHub credential is empty.' }

$vcRuntimeDll = Join-Path $env:SystemRoot 'System32\VCRUNTIME140.dll'
if (-not (Test-Path -LiteralPath $vcRuntimeDll -PathType Leaf)) {
    $vcRedist = Join-Path $bundle 'prerequisites\vc_redist.x64.exe'
    if (-not (Test-Path -LiteralPath $vcRedist -PathType Leaf)) {
        throw 'Bundled Microsoft Visual C++ x64 Redistributable is missing.'
    }
    $vcRedistSignature = Get-AuthenticodeSignature -LiteralPath $vcRedist
    if ($vcRedistSignature.Status -ne 'Valid' -or
        -not $vcRedistSignature.SignerCertificate -or
        $vcRedistSignature.SignerCertificate.Subject -notmatch 'Microsoft Corporation') {
        throw 'The bundled Microsoft Visual C++ x64 Redistributable signature is invalid.'
    }
    Write-Host 'Installing the bundled Microsoft Visual C++ x64 Runtime required by Developer bootstrap...'
    $vcInstall = Start-Process -FilePath $vcRedist -ArgumentList @('/install', '/quiet', '/norestart') -WindowStyle Hidden -Wait -PassThru
    if ($vcInstall.ExitCode -notin @(0, 3010)) {
        throw "Microsoft Visual C++ x64 Runtime installation failed: $($vcInstall.ExitCode)"
    }
    if (-not (Test-Path -LiteralPath $vcRuntimeDll -PathType Leaf)) {
        throw 'Microsoft Visual C++ x64 Runtime did not install VCRUNTIME140.dll.'
    }
}

$clients = @(
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\*',
    'HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\*',
    'HKCU:\Software\Microsoft\EdgeUpdate\Clients\*'
)
$webview = Get-ItemProperty -Path $clients -ErrorAction SilentlyContinue |
    Where-Object { $_.PSObject.Properties['name'] -and $_.name -like '*WebView2*' -and $_.PSObject.Properties['pv'] -and $_.pv -ne '0.0.0.0' }
if (-not $webview) {
    $runtime = Join-Path $bundle 'prerequisites\MicrosoftEdgeWebView2RuntimeInstallerX64.exe'
    $runtimeSignature = Get-AuthenticodeSignature -LiteralPath $runtime
    if ($runtimeSignature.Status -ne 'Valid' -or $runtimeSignature.SignerCertificate.Subject -notmatch 'Microsoft Corporation') {
        throw 'The offline WebView2 installer signature is invalid.'
    }
    Write-Host 'Installing the bundled Microsoft WebView2 Runtime because it is missing...'
    $installed = Start-Process -FilePath $runtime -ArgumentList @('/silent', '/install') -WindowStyle Hidden -Wait -PassThru
    if ($installed.ExitCode -notin @(0, 3010)) { throw "WebView2 installation failed: $($installed.ExitCode)" }
}
# Same-version sparse AppX packages cannot move to a new ExternalLocation.
# Rebind only the same user-scoped identity version; keep generation-host/tunnel alive.
$identityVersion = [string]$release.identity.package_version
$existingIdentity = Get-AppxPackage -Name 'Developer.D8' -ErrorAction SilentlyContinue | Select-Object -First 1
if ($existingIdentity -and [string]$existingIdentity.Version -eq $identityVersion) {
    $desktopProcesses = @(Get-Process Developer -ErrorAction SilentlyContinue)
    foreach ($process in $desktopProcesses) {
        Stop-Process -Id $process.Id -ErrorAction SilentlyContinue
    }
    foreach ($process in $desktopProcesses) {
        Wait-Process -Id $process.Id -Timeout 30 -ErrorAction SilentlyContinue
    }

    Write-Host "Rebinding existing Developer.D8 $identityVersion sparse identity to the installed release path..."
    Remove-AppxPackage -Package $existingIdentity.PackageFullName -ErrorAction Stop
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    do {
        $remainingIdentity = Get-AppxPackage -Name 'Developer.D8' -ErrorAction SilentlyContinue | Select-Object -First 1
        if (-not $remainingIdentity) { break }
        Start-Sleep -Milliseconds 500
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($remainingIdentity) {
        throw 'Existing Developer.D8 current sparse identity did not unregister before rebind.'
    }
}

Write-Host "Installing Developer $productVersion automatically. Keep this entire USB folder together."
$setupLog = Join-Path $env:TEMP ("Developer-$productVersion-Win10-Setup-" + (Get-Date -Format 'yyyyMMdd-HHmmss') + '.log')
. (Join-Path $bundle 'bootstrap\Invoke-DeveloperPersonalBootstrap.ps1') -CandidateRoot $bundle -ConfigDirectory $configDir -MediaRoot $bundle -ConfigureProxyOnly
$installer = Start-Process -FilePath $setup -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-', ('/LOG="' + $setupLog + '"')) -Wait -PassThru
if ($installer.ExitCode -ne 0) { throw "Developer Setup returned $($installer.ExitCode). Setup log: $setupLog" }
$installation = Get-ItemProperty 'HKCU:\Software\OpenAI\Developer\Installations\Developer.D8' -ErrorAction Stop
$candidateRoot = Join-Path ([string]$installation.InstallDirectory) ('releases\' + $productVersion)
& (Join-Path $candidateRoot 'Identity\Activate-DeveloperRelease.ps1') -CandidateRoot $candidateRoot -ConfigDirectory $configDir -MediaRoot $bundle -PackageName 'Developer.D8'
if ($LASTEXITCODE -ne 0) { throw 'Developer activation did not complete; see the personal installation transcript.' }
# Verify that the personal install is fully operational, not merely copied.
$deadline = [DateTime]::UtcNow.AddSeconds(60)
do {
    $cloudflareReady =
        (Test-Path -LiteralPath (Join-Path $configDir 'credentials\cloudflare.owner.dpapi')) -and
        (Test-Path -LiteralPath (Join-Path $configDir 'cloudflare-api.dpapi')) -and
        (Test-Path -LiteralPath (Join-Path $configDir 'tunnel-token.dpapi'))
    $githubReady = Test-Path -LiteralPath (Join-Path $configDir 'credentials\github.owner.dpapi')
    if ($cloudflareReady -and $githubReady) { break }
    Start-Sleep -Milliseconds 750
} while ([DateTime]::UtcNow -lt $deadline)
if (-not $cloudflareReady -or -not $githubReady) {
    throw 'Personal Developer credential bootstrap did not persist all Cloudflare/GitHub credentials.'
}

$installationKey = 'HKCU:\Software\OpenAI\Developer\Installations\Developer.D8'
$installation = Get-ItemProperty -Path $installationKey -ErrorAction Stop
$installDirectory = [string]$installation.InstallDirectory
if ([string]::IsNullOrWhiteSpace($installDirectory)) {
    throw 'Developer installation directory was not registered.'
}
$releaseRoot = Join-Path $installDirectory ('releases\' + $productVersion)
$runner = Join-Path $releaseRoot 'repository-runner.exe'
$installedSetupHelper = Join-Path $releaseRoot 'repository-setup.exe'
$desktopExe = Join-Path $releaseRoot 'Developer.exe'
foreach ($required in @($runner, $installedSetupHelper, $desktopExe)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw "Developer $productVersion installed payload is incomplete: $required"
    }
}

$generation = $null
$deadline = [DateTime]::UtcNow.AddSeconds(60)
do {
    $previousPreference = $ErrorActionPreference
    try {
        # First installation can reach this check before Desktop starts its host.
        $ErrorActionPreference = 'SilentlyContinue'
        $generationText = (& $runner windows-generation --config-dir $configDir status 2>$null | Out-String).Trim()
    } finally { $ErrorActionPreference = $previousPreference }
    if ($LASTEXITCODE -eq 0 -and -not [string]::IsNullOrWhiteSpace($generationText)) {
        try {
            $generation = $generationText | ConvertFrom-Json
        } catch {
            $generation = $null
        }
        if ($generation -and [string]$generation.active_release -eq $productVersion -and $null -eq $generation.candidate_generation) {
            break
        }
    }
    Start-Sleep -Milliseconds 750
} while ([DateTime]::UtcNow -lt $deadline)
if (-not $generation -or [string]$generation.active_release -ne $productVersion -or $null -ne $generation.candidate_generation) {
    throw "Developer generation host did not converge to active release $productVersion."
}

$contractText = (& $runner contract-readiness --config-dir $configDir 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    throw "Developer $productVersion contract readiness failed: $contractText"
}
$contract = $contractText | ConvertFrom-Json
if ([string]$contract.release_version -ne $productVersion) {
    throw "Developer contract release mismatch after install: $($contract.release_version)"
}

[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try {
    $githubUser = Invoke-RestMethod @DeveloperWebProxy -Method Get -Uri 'https://api.github.com/user' -Headers @{
        Authorization = ('Bearer ' + $githubToken)
        'User-Agent' = "Developer-$productVersion-Installer"
        Accept = 'application/vnd.github+json'
    } -TimeoutSec 30
    if (-not $githubUser -or [string]::IsNullOrWhiteSpace([string]$githubUser.login)) {
        throw 'GitHub API did not return an authenticated user.'
    }
} catch {
    throw ('Developer GitHub credential validation failed after install: ' + $_.Exception.Message)
}

& (Join-Path $bundle 'bootstrap\Complete-DeveloperPersonalSetup.ps1') -ConfigDirectory $configDir -MediaRoot $bundle -RunnerExecutable $runner

# Reload the setup screen after canonical onboarding changes, preserving the Agent.
$handoff = Start-Process -FilePath $desktopExe -ArgumentList @('--config-dir', ('"' + $configDir + '"'), '--release-handoff') -PassThru -Wait
if ($handoff.ExitCode -ne 0) { throw 'Desktop setup completion handoff failed.' }
foreach ($window in @(Get-Process Developer -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $desktopExe -and $_.MainWindowHandle -ne 0 })) {
    [void]$window.CloseMainWindow()
    if (-not $window.WaitForExit(8000)) { throw 'Desktop did not finish its setup-screen handoff.' }
}
Start-Process -FilePath $desktopExe -ArgumentList @('--config-dir', ('"' + $configDir + '"')) | Out-Null

$desktop = $null
$deadline = [DateTime]::UtcNow.AddSeconds(45)
do {
    $desktop = Get-Process Developer -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $desktopExe -and $_.MainWindowHandle -ne 0 } |
        Select-Object -First 1
    if ($desktop) { break }
    Start-Sleep -Milliseconds 750
} while ([DateTime]::UtcNow -lt $deadline)
if (-not $desktop) {
    throw "Developer $productVersion Desktop did not become visible after installation."
}


$installedIdentity = Get-Content (Join-Path $configDir 'install.json') -Raw | ConvertFrom-Json
$healthUrl = 'http://' + $installedIdentity.listen + '/r/' + $installedIdentity.slug + '/connection'
$connection = Invoke-RestMethod $healthUrl -TimeoutSec 30
if ($connection.layers.mcp.state -ne 'ready') {
    throw "Developer is installed and onboarded, but public MCP is not online: HTTP $($connection.evidence.mcp_http_status). Check the local proxy and Cloudflare Tunnel connectivity."
}

$githubToken = $null
Write-Host "Developer $productVersion is installed, active, onboarded, online-ready, and GitHub/Cloudflare credentials are ready. Repository registration may be done later."

} catch {
    Write-Host ('Personal installation failed: ' + $_.Exception.Message)
    throw
} finally { Stop-Transcript | Out-Null }
