param(
  [Parameter(Mandatory=$true)][string]$InstallRoot
)

$ErrorActionPreference='Stop'

function Normalize-ExecutablePath([string]$Path) {
  if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
  return [IO.Path]::GetFullPath($Path).TrimEnd('\')
}

$root = (Normalize-ExecutablePath $InstallRoot)
if ([string]::IsNullOrWhiteSpace($root) -or -not (Test-Path -LiteralPath $root -PathType Container)) {
  throw "Developer install root is invalid or missing: $InstallRoot"
}

$targetPaths = @(
  (Normalize-ExecutablePath (Join-Path $root 'Developer.exe')),
  (Normalize-ExecutablePath (Join-Path $root 'repository-runner.exe'))
)

$all = @(Get-CimInstance Win32_Process)
$roots = @(
  $all | Where-Object {
    $exe = Normalize-ExecutablePath $_.ExecutablePath
    $exe -and ($targetPaths -contains $exe)
  }
)

if ($roots.Count -eq 0) {
  Write-Output 'No running Developer D8 install-root processes require shutdown.'
  exit 0
}

$known = New-Object 'System.Collections.Generic.HashSet[int]'
foreach ($process in $roots) { [void]$known.Add([int]$process.ProcessId) }

$changed = $true
while ($changed) {
  $changed = $false
  foreach ($process in $all) {
    if ($known.Contains([int]$process.ParentProcessId) -and $known.Add([int]$process.ProcessId)) {
      $changed = $true
    }
  }
}

foreach ($process in $roots) {
  if (Get-Process -Id $process.ProcessId -ErrorAction SilentlyContinue) {
    & "$env:SystemRoot\System32\taskkill.exe" /PID $process.ProcessId /T /F | Out-Null
    if ($LASTEXITCODE -ne 0 -and (Get-Process -Id $process.ProcessId -ErrorAction SilentlyContinue)) {
      throw "Unable to stop Developer process tree rooted at PID $($process.ProcessId)."
    }
  }
}

$deadline = [DateTime]::UtcNow.AddSeconds(12)
do {
  $remainingRoot = @(
    Get-CimInstance Win32_Process | Where-Object {
      $exe = Normalize-ExecutablePath $_.ExecutablePath
      $exe -and ($targetPaths -contains $exe)
    }
  )
  $remainingKnown = @(
    foreach ($knownPid in $known) {
      if (Get-Process -Id $knownPid -ErrorAction SilentlyContinue) { $knownPid }
    }
  )
  if ($remainingRoot.Count -eq 0 -and $remainingKnown.Count -eq 0) {
    Write-Output "Stopped Developer update process tree for $root"
    exit 0
  }
  Start-Sleep -Milliseconds 150
} while ([DateTime]::UtcNow -lt $deadline)

$remaining = @($remainingRoot | ForEach-Object { "$($_.Name):$($_.ProcessId)" }) -join ', '
throw "Developer update shutdown timed out; remaining install-root processes: $remaining"
