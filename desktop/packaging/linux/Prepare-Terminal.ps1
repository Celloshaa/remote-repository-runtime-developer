param([Parameter(Mandatory)][string]$Root,[Parameter(Mandatory)][string]$Work,[Parameter(Mandatory)][string]$Version,[Parameter(Mandatory)][string]$ExpectedSha)
$ErrorActionPreference='Stop'
if(-not $IsLinux){throw 'Linux component preparation runs on the hosted Linux builder'}
$Root=[IO.Path]::GetFullPath($Root)
$Work=[IO.Path]::GetFullPath($Work)
$destination=[IO.Path]::GetFullPath((Join-Path $Work 'runtime/terminal'))
if(-not $destination.StartsWith($Work+[IO.Path]::DirectorySeparatorChar)){throw 'Terminal staging escaped the owned workspace'}
function Run([string]$Tool,[string[]]$Arguments){
  if($Tool -eq 'tar.exe'){$Tool='tar'}
  & $Tool @Arguments
  if($LASTEXITCODE -ne 0){throw "Component command failed: $Tool"}
}
function Download([string]$Uri,[string]$Path,[string]$ExpectedSha){
  Invoke-WebRequest -Uri $Uri -OutFile $Path
  if((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $ExpectedSha){throw 'Terminal archive integrity mismatch'}
}
# Reuse the existing platform-independent source extraction/Zod repair exactly;
# do not execute the Windows build script or duplicate its reviewed source patches.
$tokens=$null;$errors=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $Root 'desktop/packaging/Build-WindowsRelease.ps1'),[ref]$tokens,[ref]$errors)
if($errors.Count){throw 'Canonical packaging source could not be parsed'}
$definitions=@($ast.FindAll({param($node) $node -is [Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Expand-TerminalSource'},$false))
if($definitions.Count -ne 1){throw 'Canonical terminal extraction function is ambiguous'}
. ([ScriptBlock]::Create($definitions[0].Extent.Text))
Expand-TerminalSource $Version $ExpectedSha $destination
