[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$PackageName
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

Get-AppxPackage -Name $PackageName -ErrorAction SilentlyContinue |
  Remove-AppxPackage -ErrorAction Stop
