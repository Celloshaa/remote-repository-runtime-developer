param(
  [Parameter(Mandatory=$true)][string]$InstallRoot,
  [Parameter(Mandatory=$true)][string]$CandidateRoot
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
if (-not $install -or -not (Test-Path -LiteralPath $install -PathType Container)) {
  throw "Developer install root is invalid or missing: $InstallRoot"
}
if (-not $candidate -or -not (Test-Path -LiteralPath $candidate -PathType Container)) {
  throw "Developer candidate root is invalid or missing: $CandidateRoot"
}
if (-not (Is-UnderRoot $candidate $install)) {
  throw "Developer candidate root must be inside the stable install root."
}

function Get-OldDeveloperProcesses {
  @(Get-CimInstance Win32_Process | Where-Object {
    $exe = Normalize-Path $_.ExecutablePath
    if (-not $exe -or -not (Is-UnderRoot $exe $install) -or (Is-UnderRoot $exe $candidate)) {
      return $false
    }
    $name = [IO.Path]::GetFileName($exe)
    return $name -in @('Developer.exe','repository-runner.exe')
  })
}

$old = @(Get-OldDeveloperProcesses)
$desktops = @($old | Where-Object { [IO.Path]::GetFileName((Normalize-Path $_.ExecutablePath)) -eq 'Developer.exe' })

foreach ($process in $desktops) {
  $desktop = Get-Process -Id $process.ProcessId -ErrorAction SilentlyContinue
  if ($desktop) {
    [void]$desktop.CloseMainWindow()
  }
}

$deadline = [DateTime]::UtcNow.AddSeconds(8)
do {
  $remaining = @(Get-OldDeveloperProcesses)
  if ($remaining.Count -eq 0) {
    Write-Output "Developer previous release drained gracefully."
    exit 0
  }
  Start-Sleep -Milliseconds 150
} while ([DateTime]::UtcNow -lt $deadline)

# Cutover has already completed before this helper is called. Force termination is therefore
# only a bounded post-cutover fallback for exact old Developer/Runner executables.
$remaining = @(Get-OldDeveloperProcesses)
foreach ($process in $remaining) {
  if (Get-Process -Id $process.ProcessId -ErrorAction SilentlyContinue) {
    & "$env:SystemRoot\System32\taskkill.exe" /PID $process.ProcessId /T /F | Out-Null
    if ($LASTEXITCODE -ne 0 -and (Get-Process -Id $process.ProcessId -ErrorAction SilentlyContinue)) {
      throw "Unable to drain previous Developer process $($process.Name):$($process.ProcessId)."
    }
  }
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
