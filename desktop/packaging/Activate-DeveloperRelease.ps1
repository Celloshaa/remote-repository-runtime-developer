param(
  [Parameter(Mandatory=$true)][string]$CandidateRoot,
  [Parameter(Mandatory=$true)][string]$ConfigDirectory,
  [Parameter(Mandatory=$true)][string]$MediaRoot,
  [Parameter(Mandatory=$true)][string]$PackageName
)

$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest

$candidate = [IO.Path]::GetFullPath($CandidateRoot).TrimEnd('\')
$config = [IO.Path]::GetFullPath($ConfigDirectory).TrimEnd('\')
$media = [IO.Path]::GetFullPath($MediaRoot).TrimEnd('\')
$desktop = Join-Path $candidate 'Developer.exe'
$setup = Join-Path $candidate 'repository-setup.exe'
$runner = Join-Path $candidate 'repository-runner.exe'
$register = Join-Path $candidate 'Identity\Register-DeveloperIdentity.ps1'
$identity = Join-Path $candidate 'Identity\Developer.Identity.msix'
$startup = Join-Path $config 'startup.json'

foreach ($required in @($desktop,$setup,$runner,$register,$identity)) {
  if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
    throw "Developer candidate activation input is missing: $required"
  }
}
if (-not (Test-Path -LiteralPath $media -PathType Container)) {
  throw "Developer artifact media root is unavailable: $media"
}

$previousStartup = if (Test-Path -LiteralPath $startup -PathType Leaf) {
  [IO.File]::ReadAllBytes($startup)
} else {
  $null
}
$previousStartupJson = if ($null -ne $previousStartup) {
  [Text.Encoding]::UTF8.GetString($previousStartup) | ConvertFrom-Json
} else {
  $null
}
$previousRunner = if ($null -ne $previousStartupJson) {
  [string]$previousStartupJson.resources.'core.runner'.path
} else {
  $null
}
$cutoverCommitted = $false
$generationPrepared = $false
$generationCommitted = $false
$generationHostAvailable = $false
$privatePrepareSupported = $false
$hostBridgeActivated = $false
$remoteReleaseReconciled = $false

function Invoke-SetupStep([string]$Action) {
  & $setup $Action --config-dir $config --install-root $candidate --media-root $media
  if ($LASTEXITCODE -ne 0) {
    throw "Developer $Action failed with exit code $LASTEXITCODE."
  }
}

function Assert-SignedCore {
  foreach ($core in @($desktop,$runner,$setup)) {
    $signature = Get-AuthenticodeSignature -LiteralPath $core
    if ($signature.Status -ne [Management.Automation.SignatureStatus]::Valid) {
      throw "Developer candidate core executable is not validly signed before startup hashing: $core ($($signature.Status))."
    }
  }
}

function Assert-StartupCoreHashes {
  if (-not (Test-Path -LiteralPath $startup -PathType Leaf)) {
    throw "Developer startup authority is missing after desktop-bootstrap: $startup"
  }
  $document = Get-Content -Raw -LiteralPath $startup | ConvertFrom-Json
  foreach ($core in @(
    @{ Id='core.desktop'; Path=$desktop },
    @{ Id='core.runner'; Path=$runner },
    @{ Id='core.setup'; Path=$setup }
  )) {
    $property = $document.resources.PSObject.Properties[$core.Id]
    if ($null -eq $property) {
      throw "Developer startup authority is missing required resource $($core.Id)."
    }
    $resource = $property.Value
    $expectedPath = [IO.Path]::GetFullPath($core.Path)
    $recordedPath = [IO.Path]::GetFullPath([string]$resource.path)
    if ($recordedPath -ne $expectedPath) {
      throw "Developer startup authority path mismatch for $($core.Id): $recordedPath"
    }
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $core.Path).Hash.ToLowerInvariant()
    $recorded = ([string]$resource.sha256).ToLowerInvariant()
    if ($recorded -ne $actual) {
      throw "Developer startup authority SHA-256 mismatch for $($core.Id): recorded=$recorded actual=$actual"
    }
  }
}

function Get-GenerationHostStatus {
  $previousPreference = $ErrorActionPreference
  try {
    # An absent host is expected for first activation and during bounded host handoff.
    # Windows PowerShell 5 treats native stderr as an error before LASTEXITCODE.
    $ErrorActionPreference = 'SilentlyContinue'
    $text = (& $runner windows-generation --config-dir $config status 2>$null | Out-String).Trim()
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($text)) { return $null }
    return $text | ConvertFrom-Json
  } catch {
    return $null
  } finally {
    $ErrorActionPreference = $previousPreference
  }
}

function Wait-GenerationHost([string]$ExpectedMode,[int]$Attempts=100) {
  for ($attempt=0; $attempt -lt $Attempts; $attempt++) {
    $status = Get-GenerationHostStatus
    if ($status -and (
      [string]::IsNullOrWhiteSpace($ExpectedMode) -or
      [string]$status.contract_prepare_mode -eq $ExpectedMode
    )) {
      return $status
    }
    Start-Sleep -Milliseconds 50
  }
  throw "Developer generation host did not reach expected mode '$ExpectedMode'."
}

function Start-GenerationHostBridge {
  if ([string]::IsNullOrWhiteSpace($previousRunner) -or -not (Test-Path -LiteralPath $previousRunner -PathType Leaf)) {
    throw 'Legacy generation host cannot be bridged because the previous Runner startup path is unavailable.'
  }

  & $runner windows-generation --config-dir $config shutdown
  if ($LASTEXITCODE -ne 0) {
    throw "Developer legacy generation host shutdown failed with exit code $LASTEXITCODE."
  }

  for ($attempt=0; $attempt -lt 100; $attempt++) {
    if ($null -eq (Get-GenerationHostStatus)) { break }
    Start-Sleep -Milliseconds 50
  }
  if ($null -ne (Get-GenerationHostStatus)) {
    throw 'Developer legacy generation host did not stop for bridge handoff.'
  }

  try {
    Start-Process -FilePath $runner -ArgumentList @('generation-host-bridge','--config-dir',('"{0}"' -f $config)) -WindowStyle Hidden | Out-Null
    [void](Wait-GenerationHost 'private_identity')
  } catch {
    Start-Process -FilePath $previousRunner -ArgumentList @('generation-host','--config-dir',('"{0}"' -f $config)) -WindowStyle Hidden | Out-Null
    try { [void](Wait-GenerationHost '') } catch { }
    throw
  }
}

function Restore-PreviousGenerationHost {
  if (-not $hostBridgeActivated) { return }
  try {
    & $runner windows-generation --config-dir $config shutdown
  } catch { }
  for ($attempt=0; $attempt -lt 100; $attempt++) {
    if ($null -eq (Get-GenerationHostStatus)) { break }
    Start-Sleep -Milliseconds 50
  }
  Start-Process -FilePath $previousRunner -ArgumentList @('generation-host','--config-dir',('"{0}"' -f $config)) -WindowStyle Hidden | Out-Null
  [void](Wait-GenerationHost '')
  $hostBridgeActivated = $false
}

function Invoke-Generation([string]$Action,[string]$Candidate='') {
  if ($Action -eq 'prepare') {
    & $runner windows-generation --config-dir $config prepare --candidate $Candidate
  } else {
    & $runner windows-generation --config-dir $config $Action
  }
  if ($LASTEXITCODE -ne 0) {
    throw "Developer generation $Action failed with exit code $LASTEXITCODE."
  }
}

function Confirm-CandidateRemoteReconciliation([string]$Response) {
  $result = $Response | ConvertFrom-Json
  if ($result.kind -ne 'reconciled' -or $result.changed -isnot [bool]) {
    throw 'Candidate release reconciliation did not confirm the existing remote identity.'
  }
}

function Invoke-RemoteReleaseReconcile {
  foreach ($required in @('install.json','cloudflare-api.dpapi','tunnel-token.dpapi')) {
    if (-not (Test-Path -LiteralPath (Join-Path $config $required) -PathType Leaf)) {
      Write-Output 'No configured online Developer surface requires reconciliation.'
      return
    }
  }
  # The old serving Agent deliberately resolves resources for its own release. During cutover
  # only this transaction owns the verified candidate helper and the new startup authority.
  Add-Type -AssemblyName System.Security
  $protected = [IO.File]::ReadAllBytes((Join-Path $config 'cloudflare-api.dpapi'))
  $secret = [Security.Cryptography.ProtectedData]::Unprotect($protected,$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
  $request = $null
  try {
    $request = @{action='reconcile';api_token=([Text.Encoding]::UTF8.GetString($secret)).Trim()} | ConvertTo-Json -Compress
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $setup
    $start.Arguments = 'desktop-onboarding --config-dir "' + $config + '"'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.WindowStyle = [Diagnostics.ProcessWindowStyle]::Hidden
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    # Once the provider starts, a failed/unknown response cannot prove remote state unchanged.
    # Preserve the prepared candidate for readiness/commit recovery in that case.
    $script:remoteReleaseReconciled = $true
    $process = [Diagnostics.Process]::Start($start)
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    $process.StandardInput.Write($request)
    $process.StandardInput.Close()
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) {
      throw "Verified candidate release reconciliation failed with exit code $($process.ExitCode)."
    }
    Confirm-CandidateRemoteReconciliation $stdout.Result
    Write-Output 'Online Developer reconciled using the verified candidate setup provider.'
  } finally {
    [Array]::Clear($secret,0,$secret.Length)
    $request = $null
  }
}

function Restore-StartupAuthority {
  if (-not $cutoverCommitted) { return }
  if ($null -eq $previousStartup) {
    Remove-Item -LiteralPath $startup -Force -ErrorAction SilentlyContinue
    return
  }

  $temporary = Join-Path $config ('.startup.rollback.' + [Guid]::NewGuid().ToString('N') + '.tmp')
  $rollbackBackup = Join-Path $config ('.startup.rollback.backup.' + [Guid]::NewGuid().ToString('N') + '.tmp')
  [IO.File]::WriteAllBytes($temporary,$previousStartup)
  try {
    if (Test-Path -LiteralPath $startup -PathType Leaf) {
      [IO.File]::Replace($temporary,$startup,$rollbackBackup,$true)
    } else {
      [IO.File]::Move($temporary,$startup)
    }
  } finally {
    Remove-Item -LiteralPath $temporary -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $rollbackBackup -Force -ErrorAction SilentlyContinue
  }
}

try {
  Assert-SignedCore
  Invoke-SetupStep 'desktop-readiness'

  # V2+ hosts advertise private candidate preparation. A pre-V2 generation host is bridged
  # in place first while keeping the verified previous-release core active and Edge unchanged.
  $generationStatus = Get-GenerationHostStatus
  $generationHostAvailable = $null -ne $generationStatus
  if ($generationHostAvailable) {
    $prepareModeProperty = $generationStatus.PSObject.Properties['contract_prepare_mode']
    $privatePrepareSupported = $null -ne $prepareModeProperty -and [string]$prepareModeProperty.Value -eq 'private_identity'
    if (-not $privatePrepareSupported) {
      Start-GenerationHostBridge
      $hostBridgeActivated = $true
      $generationStatus = Wait-GenerationHost 'private_identity'
      $privatePrepareSupported = $true
    }
    Invoke-Generation 'prepare' $runner
    $generationPrepared = $true
  } else {
    & $runner contract-readiness --config-dir $config
    if ($LASTEXITCODE -ne 0) {
      throw 'ContractGenerationMismatch: no generation host can bridge this candidate contract before startup cutover.'
    }
  }

  # Commit startup authority atomically before switching the serving generation. The old host
  # remains the canonical listener throughout this interval, so failure is still rollback-safe.
  Invoke-SetupStep 'desktop-bootstrap'
  $cutoverCommitted = $true
  Assert-StartupCoreHashes

  $preserveExistingIdentity = $false
  try {
    $previousDesktop = if ($null -ne $previousStartupJson) {
      [string]$previousStartupJson.resources.'core.desktop'.path
    } else {
      $null
    }
    $existingIdentity = Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue | Select-Object -First 1
    if (
      $existingIdentity -and
      -not [string]::IsNullOrWhiteSpace($previousDesktop) -and
      (Test-Path -LiteralPath $previousDesktop -PathType Leaf) -and
      (Test-Path -LiteralPath $desktop -PathType Leaf)
    ) {
      $previousDesktopHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $previousDesktop).Hash
      $candidateDesktopHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $desktop).Hash
      $previousDesktopPath = [IO.Path]::GetFullPath($previousDesktop)
      $candidateDesktopPath = [IO.Path]::GetFullPath($desktop)
      $preserveExistingIdentity = (
        $previousDesktopPath -eq $candidateDesktopPath -and
        $previousDesktopHash -eq $candidateDesktopHash
      )
    }
  } catch {
    $preserveExistingIdentity = $false
  }

  if ($preserveExistingIdentity) {
    Write-Output 'Sparse package identity already resolves to a byte-identical Desktop binary; preserving the existing same-version registration.'
  } else {
    & $register -PackagePath $identity -ExternalLocation $candidate -PackageName $PackageName
    if ($LASTEXITCODE -ne 0) {
      throw "Developer sparse identity activation failed with exit code $LASTEXITCODE."
    }
  }

  # For generation-capable hosts the public Edge change is deliberately after all local
  # startup/hash/identity checks and before commit. Once remote reconcile succeeds, the prepared
  # candidate may receive new-contract traffic and must never be aborted automatically.
  if ($generationHostAvailable) {
    Invoke-RemoteReleaseReconcile
    $remoteReleaseReconciled = $true

    & $runner contract-readiness --config-dir $config
    if ($LASTEXITCODE -ne 0) {
      throw 'ContractGenerationMismatch: reconciled public Edge does not match the prepared candidate.'
    }

    Invoke-Generation 'commit'
    $generationCommitted = $true
  }
} catch {
  if ($remoteReleaseReconciled -and -not $generationCommitted) {
    Write-Warning 'Remote Edge already targets the prepared candidate contract; preserving candidate generation and startup authority for commit recovery.'
    throw
  }
  if ($generationPrepared -and -not $generationCommitted) {
    try { Invoke-Generation 'abort' } catch { }
  }
  Restore-StartupAuthority
  if ($hostBridgeActivated) {
    Restore-PreviousGenerationHost
  }
  throw
}

Write-Output "Developer candidate release authority activated: $candidate"
