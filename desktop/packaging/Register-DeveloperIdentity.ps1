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

# Owner/runtime state lives outside the sparse package identity. Refresh the current-user
# identity transactionally so upgrades cannot leave an old package version registered
# against newly copied Program Files bytes.
Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue |
  ForEach-Object {
    Remove-AppxPackage -Package $_.PackageFullName -ErrorAction Stop
  }

Add-AppxPackage -Path $package -ExternalLocation $external -ForceUpdateFromAnyVersion -ErrorAction Stop

$registered = Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue
if (-not $registered) {
  throw "Developer package identity registration did not produce $PackageName."
}
