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
$register = Join-Path $candidate 'Identity\Register-DeveloperIdentity.ps1'
$identity = Join-Path $candidate 'Identity\Developer.Identity.msix'
$startup = Join-Path $config 'startup.json'

foreach ($required in @($setup,$register,$identity)) {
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

function Invoke-SetupStep([string]$Action) {
  & $setup $Action --config-dir $config --install-root $candidate --media-root $media
  if ($LASTEXITCODE -ne 0) {
    throw "Developer $Action failed with exit code $LASTEXITCODE."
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
  Invoke-SetupStep 'desktop-bootstrap'
  $cutoverCommitted = $true

  & $register -PackagePath $identity -ExternalLocation $candidate -PackageName $PackageName
  if ($LASTEXITCODE -ne 0) {
    throw "Developer sparse identity activation failed with exit code $LASTEXITCODE."
  }
} catch {
  Restore-StartupAuthority
  throw
}

Write-Output "Developer candidate release authority activated: $candidate"
