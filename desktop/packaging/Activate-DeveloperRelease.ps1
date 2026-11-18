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
$cutoverCommitted = $false
$generationPrepared = $false
$generationCommitted = $false
$generationHostAvailable = $false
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

function Test-GenerationHost {
  $previousPreference = $ErrorActionPreference
  try {
    # An absent host is expected for first activation and a stopped legacy host.
    # Windows PowerShell 5 treats native stderr as an error before LASTEXITCODE.
    $ErrorActionPreference = 'SilentlyContinue'
    & $runner windows-generation --config-dir $config status *> $null
    return $LASTEXITCODE -eq 0
  } finally {
    $ErrorActionPreference = $previousPreference
  }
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

function Invoke-RemoteReleaseReconcile {
  & $runner windows-control --config-dir $config reconcile-remote-release
  if ($LASTEXITCODE -ne 0) {
    throw "Developer remote release reconcile failed with exit code $LASTEXITCODE."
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

  # A generation-capable serving host can stage a different contract privately. Legacy hosts
  # cannot bridge contract generations, so they retain the strict pre-cutover readiness guard.
  $generationHostAvailable = Test-GenerationHost
  if ($generationHostAvailable) {
    Invoke-Generation 'prepare' $runner
    $generationPrepared = $true
  } else {
    & $runner contract-readiness --config-dir $config
    if ($LASTEXITCODE -ne 0) {
      throw 'ContractGenerationMismatch: legacy host cannot stage a candidate whose contract differs from the live Edge.'
    }
  }

  # Commit startup authority atomically before switching the serving generation. The old host
  # remains the canonical listener throughout this interval, so failure is still rollback-safe.
  Invoke-SetupStep 'desktop-bootstrap'
  $cutoverCommitted = $true
  Assert-StartupCoreHashes

  $preserveExistingIdentity = $false
  try {
    $previousStartupJson = [Text.Encoding]::UTF8.GetString($previousStartup) | ConvertFrom-Json
    $previousDesktop = [string]$previousStartupJson.resources.'core.desktop'.path
    $existingIdentity = Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue | Select-Object -First 1
    if (
      $existingIdentity -and
      -not [string]::IsNullOrWhiteSpace($previousDesktop) -and
      (Test-Path -LiteralPath $previousDesktop -PathType Leaf) -and
      (Test-Path -LiteralPath $desktop -PathType Leaf)
    ) {
      $previousDesktopHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $previousDesktop).Hash
      $candidateDesktopHash = (Get-FileHash -Algorithm SHA256 -LiteralPath $desktop).Hash
      $preserveExistingIdentity = $previousDesktopHash -eq $candidateDesktopHash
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
  throw
}

Write-Output "Developer candidate release authority activated: $candidate"
