param(
  [Parameter(Mandatory=$true)][string]$InstallRoot,
  [Parameter(Mandatory=$true)][string]$CandidateRoot,
  [Parameter(Mandatory=$true)][string]$ConfigDirectory
)

$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest

function Normalize-Path([string]$Path) {
  if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
  return [IO.Path]::GetFullPath($Path).TrimEnd('\')
}

function Is-UnderRoot([string]$Path,[string]$Root) {
  $candidate = Normalize-Path $Path
  $rootPath = Normalize-Path $Root
  if (-not $candidate -or -not $rootPath) { return $false }
  if ($candidate.Equals($rootPath,[StringComparison]::OrdinalIgnoreCase)) { return $true }
  return $candidate.StartsWith($rootPath + '\',[StringComparison]::OrdinalIgnoreCase)
}

$install = Normalize-Path $InstallRoot
$candidate = Normalize-Path $CandidateRoot
$config = Normalize-Path $ConfigDirectory
if (-not $install -or -not (Test-Path -LiteralPath $install -PathType Container)) {
  throw "Developer install root is invalid or missing: $InstallRoot"
}
if (-not $candidate -or -not (Test-Path -LiteralPath $candidate -PathType Container)) {
  throw "Developer candidate root is invalid or missing: $CandidateRoot"
}
if (-not $config -or -not (Test-Path -LiteralPath $config -PathType Container)) {
  throw "Developer config directory is invalid or missing: $ConfigDirectory"
}
if (-not (Is-UnderRoot $candidate $install)) {
  throw "Developer candidate root must be inside the stable install root."
}

$candidateRunner = Join-Path $candidate 'repository-runner.exe'
$generationHostAvailable = $false
if (Test-Path -LiteralPath $candidateRunner -PathType Leaf) {
  $previousPreference = $ErrorActionPreference
  try {
    # Fresh installation has no host until Desktop starts. Native stderr must not
    # terminate Windows PowerShell 5 before its exit status can be inspected.
    $ErrorActionPreference = 'SilentlyContinue'
    & $candidateRunner windows-generation --config-dir $config status *> $null
    $generationHostAvailable = $LASTEXITCODE -eq 0
  } finally { $ErrorActionPreference = $previousPreference }
}

function Get-OldDeveloperProcesses {
  @(Get-CimInstance Win32_Process | Where-Object {
    $exe = Normalize-Path $_.ExecutablePath
    if (-not $exe -or -not (Is-UnderRoot $exe $install) -or (Is-UnderRoot $exe $candidate)) {
      return $false
    }
    $name = [IO.Path]::GetFileName($exe)
    if ($generationHostAvailable -and $name -eq 'repository-runner.exe') {
      # The stable generation host owns both its own old executable and draining private cores.
      # Killing either here would bypass affinity/job blockers and violate zero-downtime cutover.
      return $false
    }
    return $name -in @('Developer.exe','repository-runner.exe')
  })
}

$old = @(Get-OldDeveloperProcesses)
$desktops = @($old | Where-Object { [IO.Path]::GetFileName((Normalize-Path $_.ExecutablePath)) -eq 'Developer.exe' })
$releaseHandoffDelivered = $false

function Stop-ExactProcess([int]$ProcessId,[string]$Description) {
  if (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue) {
    # A Desktop may parent the stable generation host and Tunnel. Stop only this PID;
    # descendant lifetime belongs to generation/affinity gates, not Desktop force drain.
    & "$env:SystemRoot\System32\taskkill.exe" /PID $ProcessId /F | Out-Null
    if ($LASTEXITCODE -ne 0 -and (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue)) {
      throw "Unable to stop $Description ($ProcessId)."
    }
  }
}

if ($generationHostAvailable -and $desktops.Count -gt 0) {
  $candidateDesktop = Join-Path $candidate 'Developer.exe'
  if (-not (Test-Path -LiteralPath $candidateDesktop -PathType Leaf)) {
    throw "Developer candidate Desktop is missing for release handoff: $candidateDesktop"
  }
  $handoff = Start-Process -FilePath $candidateDesktop -ArgumentList @('--config-dir',('"{0}"' -f $config),'--release-handoff') -PassThru
  if ($handoff.WaitForExit(3000)) {
    if ($handoff.ExitCode -ne 0) {
      throw "Developer Desktop release handoff failed with exit code $($handoff.ExitCode)."
    }
    $releaseHandoffDelivered = $true
  } else {
    Stop-ExactProcess $handoff.Id 'Developer candidate release-handoff probe'
    Write-Output "Developer candidate release handoff did not redirect within 3 seconds; using Desktop-only force drain while preserving the generation host."
  }
}

if ($releaseHandoffDelivered -or -not $generationHostAvailable) {
  foreach ($process in $desktops) {
    $desktop = Get-Process -Id $process.ProcessId -ErrorAction SilentlyContinue
    if ($desktop) {
      [void]$desktop.CloseMainWindow()
    }
  }
} else {
  # A candidate that remained primary did not detach the old Desktop. Force-stopping only the
  # old Desktop bypasses MainWindow_Closed and therefore cannot request generation-host shutdown.
  foreach ($process in $desktops) {
    Stop-ExactProcess $process.ProcessId 'previous Developer Desktop'
  }
}

$deadline = [DateTime]::UtcNow.AddSeconds(8)
do {
  $remaining = @(Get-OldDeveloperProcesses)
  if ($remaining.Count -eq 0) {
    Write-Output "Developer previous release drained successfully."
    exit 0
  }
  Start-Sleep -Milliseconds 150
} while ([DateTime]::UtcNow -lt $deadline)

# Cutover has already completed before this helper is called. When a generation host is present,
# repository-runner.exe processes are deliberately excluded above; this bounded fallback therefore
# applies only to old Desktop processes. Legacy one-time migration retains the previous exact
# Runner/Desktop fallback.
$remaining = @(Get-OldDeveloperProcesses)
foreach ($process in $remaining) {
  Stop-ExactProcess $process.ProcessId "previous Developer process $($process.Name)"
}

$deadline = [DateTime]::UtcNow.AddSeconds(4)
do {
  $remaining = @(Get-OldDeveloperProcesses)
  if ($remaining.Count -eq 0) {
    Write-Output "Developer previous release drained after bounded fallback."
    exit 0
  }
  Start-Sleep -Milliseconds 150
} while ([DateTime]::UtcNow -lt $deadline)

$left = @($remaining | ForEach-Object { "$($_.Name):$($_.ProcessId)" }) -join ', '
throw "Developer previous release drain timed out; remaining processes: $left"
