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
$setup = Join-Path $candidate 'repository-setup.exe'
$runner = Join-Path $candidate 'repository-runner.exe'
$register = Join-Path $candidate 'Identity\Register-DeveloperIdentity.ps1'
$identity = Join-Path $candidate 'Identity\Developer.Identity.msix'
$startup = Join-Path $config 'startup.json'

foreach ($required in @($setup,$runner,$register,$identity)) {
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

function Invoke-SetupStep([string]$Action) {
  & $setup $Action --config-dir $config --install-root $candidate --media-root $media
  if ($LASTEXITCODE -ne 0) {
    throw "Developer $Action failed with exit code $LASTEXITCODE."
  }
}

function Test-GenerationHost {
  & $runner windows-generation --config-dir $config status *> $null
  return $LASTEXITCODE -eq 0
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

function Restore-StartupAuthority {
  if (-not $cutoverCommitted) { return }
  if ($null -eq $previousStartup) {
    Remove-Item -LiteralPath $startup -Force -ErrorAction SilentlyContinue
    return
  }

  $temporary = Join-Path $config ('.startup.rollback.' + [Guid]::NewGuid().ToString('N') + '.tmp')
  [IO.File]::WriteAllBytes($temporary,$previousStartup)
  try {
    if (Test-Path -LiteralPath $startup -PathType Leaf) {
      [IO.File]::Replace($temporary,$startup,$null,$true)
    } else {
      [IO.File]::Move($temporary,$startup)
    }
  } finally {
    Remove-Item -LiteralPath $temporary -Force -ErrorAction SilentlyContinue
  }
}

try {
  Invoke-SetupStep 'desktop-readiness'

  # A generation-capable serving host keeps the current core untouched while the candidate
  # starts privately and proves /version readiness. Legacy direct Runner upgrades skip this
  # block once; the candidate Desktop then starts the first generation host.
  $generationHostAvailable = Test-GenerationHost
  if ($generationHostAvailable) {
    Invoke-Generation 'prepare' $runner
    $generationPrepared = $true
  }

  # Commit startup authority atomically before switching the serving generation. The old host
  # remains the canonical listener throughout this interval, so failure is still rollback-safe.
  Invoke-SetupStep 'desktop-bootstrap'
  $cutoverCommitted = $true

  & $register -PackagePath $identity -ExternalLocation $candidate -PackageName $PackageName
  if ($LASTEXITCODE -ne 0) {
    throw "Developer sparse identity activation failed with exit code $LASTEXITCODE."
  }

  # This is intentionally the final failure-producing cutover step. After commit, new work may
  # enter the candidate and automatic rollback is no longer safe.
  if ($generationHostAvailable) {
    Invoke-Generation 'commit'
    $generationCommitted = $true
  }
} catch {
  if ($generationPrepared -and -not $generationCommitted) {
    try { Invoke-Generation 'abort' } catch { }
  }
  Restore-StartupAuthority
  throw
}

Write-Output "Developer candidate release authority activated: $candidate"
