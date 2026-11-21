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

# Activation also runs independently of Desktop and the personal wrapper.
# Project the same saved network settings before invoking remote setup helpers.
$proxyBootstrap = Join-Path $candidate 'Identity\Invoke-DeveloperPersonalBootstrap.ps1'
if (Test-Path -LiteralPath $proxyBootstrap -PathType Leaf) {
  . $proxyBootstrap -CandidateRoot $candidate -ConfigDirectory $config -MediaRoot $media -ConfigureProxyOnly
}
$env:USERNAME = [Environment]::UserName.ToLowerInvariant()

foreach ($required in @($desktop,$setup,$runner,$register,$identity)) {
  if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
    throw "Developer candidate activation input is missing: $required"
  }
}
if (-not (Test-Path -LiteralPath $media -PathType Container)) {
  throw "Developer artifact media root is unavailable: $media"
}

$candidateRelease = ''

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
$expectedCandidateGeneration = ''

function Normalize-WindowsPath([string]$Value) {
  if ([string]::IsNullOrWhiteSpace($Value)) { return '' }
  $full = [IO.Path]::GetFullPath($Value).TrimEnd('\')
  if ($full.StartsWith('\\?\UNC\',[StringComparison]::OrdinalIgnoreCase)) {
    return '\\' + $full.Substring(8)
  }
  if ($full.StartsWith('\\?\',[StringComparison]::OrdinalIgnoreCase)) {
    return $full.Substring(4)
  }
  return $full
}

function Test-SameWindowsPath([string]$Left,[string]$Right) {
  return [string]::Equals(
    (Normalize-WindowsPath $Left),
    (Normalize-WindowsPath $Right),
    [StringComparison]::OrdinalIgnoreCase
  )
}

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

function Test-ContractReadiness {
  $previousPreference = $ErrorActionPreference
  try {
    $ErrorActionPreference = 'SilentlyContinue'
    & $runner contract-readiness --config-dir $config 2>$null | Out-Null
    return $LASTEXITCODE -eq 0
  } catch {
    return $false
  } finally {
    $ErrorActionPreference = $previousPreference
  }
}

function Test-PreparedCandidateIdentity([object]$Status) {
  if ($null -eq $Status) { return $false }
  $generationProperty = $Status.PSObject.Properties['candidate_generation']
  $releaseProperty = $Status.PSObject.Properties['candidate_release']
  if ($null -eq $generationProperty -or $null -eq $generationProperty.Value -or $null -eq $releaseProperty) { return $false }
  if (-not [string]::IsNullOrWhiteSpace($candidateRelease) -and [string]$releaseProperty.Value -ne $candidateRelease) { return $false }

  $executableProperty = $Status.PSObject.Properties['candidate_executable']
  if ($null -ne $executableProperty -and -not [string]::IsNullOrWhiteSpace([string]$executableProperty.Value)) {
    return Test-SameWindowsPath ([string]$executableProperty.Value) $runner
  }

  if ([string]::IsNullOrWhiteSpace($previousRunner)) { return $false }
  return Test-SameWindowsPath $previousRunner $runner
}

function Test-ActiveCandidateIdentity([object]$Status) {
  if ($null -eq $Status) { return $false }
  $releaseProperty = $Status.PSObject.Properties['active_release']
  $executableProperty = $Status.PSObject.Properties['active_executable']
  if ($null -eq $releaseProperty -or $null -eq $executableProperty) { return $false }
  if (-not [string]::IsNullOrWhiteSpace($candidateRelease) -and [string]$releaseProperty.Value -ne $candidateRelease) { return $false }
  return Test-SameWindowsPath ([string]$executableProperty.Value) $runner
}

function Complete-ReconciledGenerationCommit([string]$ExpectedGeneration,[int]$Attempts=120) {
  if ([string]::IsNullOrWhiteSpace($ExpectedGeneration)) {
    throw 'Developer generation recovery is missing the expected candidate generation.'
  }
  $lastFailure = 'candidate did not converge'
  for ($attempt=0; $attempt -lt $Attempts; $attempt++) {
    $status = Get-GenerationHostStatus
    if ($null -eq $status) {
      $lastFailure = 'generation host unavailable'
      Start-Sleep -Milliseconds 250
      continue
    }

    $activeGeneration = [string]$status.active_generation
    $candidateProperty = $status.PSObject.Properties['candidate_generation']
    $candidateGeneration = if ($null -ne $candidateProperty -and $null -ne $candidateProperty.Value) { [string]$candidateProperty.Value } else { '' }
    if ($activeGeneration -eq $ExpectedGeneration) {
      if (-not [string]::IsNullOrWhiteSpace($candidateGeneration)) {
        throw "Developer generation recovery reached expected active generation $ExpectedGeneration but another candidate remains prepared."
      }
      return $status
    }

    if ($candidateGeneration -ne $ExpectedGeneration) {
      throw "Developer prepared candidate changed during post-reconcile recovery: expected=$ExpectedGeneration actual=$candidateGeneration active=$activeGeneration"
    }
    $releaseProperty = $status.PSObject.Properties['candidate_release']
    if ($null -eq $releaseProperty -or [string]$releaseProperty.Value -ne $candidateRelease) {
      throw "Developer prepared candidate release changed during post-reconcile recovery."
    }
    $executableProperty = $status.PSObject.Properties['candidate_executable']
    if ($null -ne $executableProperty -and -not [string]::IsNullOrWhiteSpace([string]$executableProperty.Value)) {
      if (-not (Test-SameWindowsPath ([string]$executableProperty.Value) $runner)) {
        throw 'Developer prepared candidate executable changed during post-reconcile recovery.'
      }
    }

    if (Test-ContractReadiness) {
      try {
        Invoke-Generation 'commit'
      } catch {
        $lastFailure = $_.Exception.Message
      }
    } else {
      $lastFailure = 'public Edge identity has not converged to the prepared candidate contract yet'
    }
    Start-Sleep -Milliseconds 250
  }
  throw "Developer generation commit did not converge after public Edge reconciliation: $lastFailure"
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

    $candidateProperty = $generationStatus.PSObject.Properties['candidate_generation']
    $hasPreparedCandidate = $null -ne $candidateProperty -and $null -ne $candidateProperty.Value
    if (Test-ActiveCandidateIdentity $generationStatus) {
      if ($hasPreparedCandidate) {
        throw 'Developer active candidate identity matches this release but an unexpected prepared candidate also exists.'
      }
      $candidateRelease = [string]$generationStatus.active_release
      if ([string]::IsNullOrWhiteSpace($candidateRelease)) {
        throw 'Developer active candidate generation does not declare a release identity.'
      }
      $generationCommitted = $true
      $expectedCandidateGeneration = [string]$generationStatus.active_generation
      $remoteReleaseReconciled = Test-ContractReadiness
      Write-Output "Developer generation $expectedCandidateGeneration is already active for candidate release $candidateRelease; revalidating remaining release authority."
    } elseif ($hasPreparedCandidate) {
      if (-not (Test-PreparedCandidateIdentity $generationStatus)) {
        throw 'Developer generation host already has a different prepared candidate; refusing to replace or abort unrelated work.'
      }
      $candidateRelease = [string]$generationStatus.candidate_release
      if ([string]::IsNullOrWhiteSpace($candidateRelease)) {
        throw 'Developer prepared candidate generation does not declare a release identity.'
      }
      $generationPrepared = $true
      $expectedCandidateGeneration = [string]$candidateProperty.Value
      $remoteReleaseReconciled = Test-ContractReadiness
      Write-Output "Developer is resuming prepared generation $expectedCandidateGeneration for candidate release $candidateRelease."
    } else {
      Invoke-Generation 'prepare' $runner
      $generationPrepared = $true
      $generationStatus = Get-GenerationHostStatus
      if ($null -eq $generationStatus) {
        throw 'Developer generation host became unavailable after candidate preparation.'
      }
      $candidateProperty = $generationStatus.PSObject.Properties['candidate_generation']
      $releaseProperty = $generationStatus.PSObject.Properties['candidate_release']
      if ($null -eq $candidateProperty -or $null -eq $candidateProperty.Value -or $null -eq $releaseProperty -or [string]::IsNullOrWhiteSpace([string]$releaseProperty.Value)) {
        throw 'Developer generation host did not retain a candidate release identity after preparation.'
      }
      $candidateRelease = [string]$releaseProperty.Value
      if (-not (Test-PreparedCandidateIdentity $generationStatus)) {
        throw 'Developer generation host did not retain the expected prepared candidate identity.'
      }
      $expectedCandidateGeneration = [string]$candidateProperty.Value
    }
  } else {
    if (-not (Test-ContractReadiness)) {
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

    if (-not $generationCommitted) {
      [void](Complete-ReconciledGenerationCommit $expectedCandidateGeneration)
      $generationCommitted = $true
    } elseif (-not (Test-ContractReadiness)) {
      throw 'ContractGenerationMismatch: active generation is correct but public Edge identity no longer matches the candidate contract.'
    }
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
