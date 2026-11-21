[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$PackagePath,
  [Parameter(Mandatory=$true)][string]$ExternalLocation,
  [Parameter(Mandatory=$true)][string]$PackageName,
  [string]$ExpectedVersion = '',
  [switch]$RequireCurrent
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$package = [IO.Path]::GetFullPath($PackagePath)
$external = [IO.Path]::GetFullPath($ExternalLocation)
if (-not (Test-Path -LiteralPath $package -PathType Leaf)) {
  throw "Developer identity package is missing."
}
if (-not (Test-Path -LiteralPath (Join-Path $external "Developer.exe") -PathType Leaf)) {
  throw "Developer install directory is incomplete."
}
if ([string]::IsNullOrWhiteSpace($PackageName)) {
  throw "Developer package name is required."
}

# Owner/runtime state lives outside the sparse package identity. Prepare the candidate
# registration without unregistering the currently serving release. When the existing
# packaged app is in use, Windows defers the registration switch until that process exits.
Add-AppxPackage -Path $package -ExternalLocation $external -ForceUpdateFromAnyVersion -DeferRegistrationWhenPackagesAreInUse -ErrorAction Stop

$registered = @(Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue)
if ($registered.Count -eq 0) {
  throw "Developer package identity registration did not preserve or prepare $PackageName."
}
if ($RequireCurrent) {
  if ([string]::IsNullOrWhiteSpace($ExpectedVersion)) {
    throw 'Developer current identity verification requires ExpectedVersion.'
  }
  $current = @($registered | Where-Object { [string]$_.Version -eq $ExpectedVersion })
  if ($current.Count -eq 0) {
    $actual = @($registered | ForEach-Object { [string]$_.Version }) -join ', '
    throw "Developer package identity did not converge to expected version $ExpectedVersion; registered=$actual"
  }
}
