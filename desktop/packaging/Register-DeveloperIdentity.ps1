[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$PackagePath,
  [Parameter(Mandatory=$true)][string]$ExternalLocation
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$package = [IO.Path]::GetFullPath($PackagePath)
$external = [IO.Path]::GetFullPath($ExternalLocation)
if (-not (Test-Path -LiteralPath $package -PathType Leaf)) {
  throw "Developer identity package is missing."
}
if (-not (Test-Path -LiteralPath (Join-Path $external "Developer.Desktop.exe") -PathType Leaf)) {
  throw "Developer install directory is incomplete."
}

# The external location is the exact folder selected by the owner in DeveloperSetup.exe.
# No credentials or onboarding values cross this process boundary.
Add-AppxPackage -Path $package -ExternalLocation $external -ForceUpdateFromAnyVersion -ErrorAction Stop
