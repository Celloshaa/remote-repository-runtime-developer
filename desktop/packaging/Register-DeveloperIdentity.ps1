[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$PackagePath,
  [Parameter(Mandatory=$true)][string]$ExternalLocation,
  [Parameter(Mandatory=$true)][string]$PackageName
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

$registered = Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue
if (-not $registered) {
  throw "Developer package identity registration did not preserve or prepare $PackageName."
}
