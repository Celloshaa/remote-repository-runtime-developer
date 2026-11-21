[CmdletBinding()]
param(
  [ValidateSet("Production","Preview","V7","V8")][string]$Channel="Preview",
  [ValidateRange(0,65535)][int]$PackageRevision=0,
  [ValidateSet("x64","arm64")][string[]]$Architectures=@("x64"),
  [Parameter(Mandatory=$true)][string]$SigningCertificateThumbprint,
  [Parameter(Mandatory=$true)][string]$ComponentCatalogSigningKeyPath,
  [Parameter(Mandatory=$true)][ValidatePattern("^https?://")][string]$TimestampUri,
  [ValidatePattern("^https://")][string]$ComponentBaseUri,
  [string]$TerminalComponentBundle=$env:DEVELOPER_TERMINAL_COMPONENT_BUNDLE,
  [string]$PublisherDisplayName="Developer",
  [string]$BuildRoot=$env:DEVELOPER_BUILD_ROOT,
  [string]$UpdateFromInstallRoot,
  [string]$UpdateFromMediaRoot,
  [switch]$CreateInstaller,
  [ValidateSet("Windows11","Windows10")][string]$WindowsTarget="Windows11"
)

$ErrorActionPreference="Stop"
Set-StrictMode -Version Latest
$Root=(Resolve-Path (Join-Path $PSScriptRoot "../..")).ProviderPath
# Build entrypoints such as cargo xtask resolve workspace configuration relative to the current
# directory. Make the release script independent of the caller's working directory.
Set-Location -LiteralPath $Root
$Dist=Join-Path $Root "dist/windows"
$SourceSnapshotName=Split-Path -Leaf $Root
if(-not $BuildRoot) {
  $BuildRoot=if(Test-Path -LiteralPath "D:\") {"D:\DeveloperBuild"} else {Join-Path $env:LOCALAPPDATA "DeveloperBuild"}
}
$BuildRoot=[IO.Path]::GetFullPath($BuildRoot)
$minimumWindowsVersion=if($WindowsTarget -eq "Windows10") {"10.0.19041.0"} else {"10.0.22000.0"}
$minimumWindowsVersionInno=if($WindowsTarget -eq "Windows10") {"10.0.19041"} else {"10.0.22000"}
$variantSuffix=if($WindowsTarget -eq "Windows10") {"-win10"} else {""}
$artifactVariant=if($WindowsTarget -eq "Windows10") {"-WIN10"} else {""}
# Shared caches remain BuildRoot-scoped, but mutable release staging must never overlap
# any serving sparse-package generation. Every package revision, including revision 0,
# therefore gets its own deterministic Work/MSBuild leaf.
$WorkIdentity="$SourceSnapshotName-r$PackageRevision$variantSuffix"
# xtask dependency packagers use this authority for their deterministic caches.
$env:DEVELOPER_BUILD_ROOT=$BuildRoot
$Work=Join-Path $BuildRoot ("windows-release/"+$WorkIdentity)
$MsbuildRoot=Join-Path $BuildRoot ("windows-release-msbuild/"+$WorkIdentity)

$releaseMutex=[Threading.Mutex]::new($false,"Local\OpenAI.Developer.WindowsRelease")
$releaseMutexAcquired=$false
try {
  $releaseMutexAcquired=$releaseMutex.WaitOne(0)
} catch [Threading.AbandonedMutexException] {
  $releaseMutexAcquired=$true
}
if(-not $releaseMutexAcquired) {
  $releaseMutex.Dispose()
  throw "Another Developer Windows release build is already running; release staging is single-writer."
}

try {

function Read-Pins([string]$Path) {
  $result=@{}; $section=""
  foreach($raw in Get-Content -LiteralPath $Path) {
    $line=($raw -split "#",2)[0].Trim()
    if(-not $line){continue}
    if($line -match '^\[(.+)\]$'){$section=$Matches[1];continue}
    if($line -match '^([A-Za-z0-9_]+)\s*=\s*"([^"]*)"$'){$result["$section.$($Matches[1])"]=$Matches[2]}
  }
  return $result
}
function Require([string]$Name) {
  $c=Get-Command $Name -ErrorAction SilentlyContinue
  if(-not $c){throw "Required release tool is missing: $Name"}
  return $c.Source
}
function Run([string]$File,[string[]]$Arguments) {
  & $File @Arguments
  if($LASTEXITCODE -ne 0){throw "$File failed with exit code $LASTEXITCODE"}
}
function Run-WithRetry(
  [string]$File,
  [string[]]$Arguments,
  [ValidateRange(1,10)][int]$Attempts=3,
  [ValidateRange(0,60)][int]$DelaySeconds=2
) {
  for($attempt=1;$attempt -le $Attempts;$attempt++) {
    & $File @Arguments
    if($LASTEXITCODE -eq 0){return}
    if($attempt -eq $Attempts) {
      throw "$File failed with exit code $LASTEXITCODE after $Attempts attempts"
    }
    Write-Warning "$File failed with exit code $LASTEXITCODE on attempt $attempt/$Attempts; retrying"
    if($DelaySeconds -gt 0){Start-Sleep -Seconds $DelaySeconds}
  }
}

function Resolve-PythonBuildTool {
  $candidates=New-Object Collections.Generic.List[string]
  if($env:PYTHON){$candidates.Add($env:PYTHON)}
  foreach($hive in @("HKCU:","HKLM:")) {
    $root="$hive\Software\Python\PythonCore"
    if(-not(Test-Path -LiteralPath $root)){continue}
    foreach($versionKey in @(Get-ChildItem -LiteralPath $root -ErrorAction SilentlyContinue | Sort-Object {[version]$_.PSChildName} -Descending)) {
      try {
        $install=(Get-ItemProperty -LiteralPath (Join-Path $versionKey.PSPath "InstallPath") -ErrorAction Stop)."(default)"
        if($install){$candidates.Add((Join-Path $install "python.exe"))}
      } catch {}
    }
  }
  foreach($candidate in $candidates | Select-Object -Unique) {
    if(-not(Test-Path -LiteralPath $candidate -PathType Leaf)){continue}
    $versionText=(& $candidate --version 2>&1 | Out-String).Trim()
    if($LASTEXITCODE -eq 0 -and $versionText -match '^Python\s+(\d+)\.(\d+)(?:\.(\d+))?$') {
      $major=[int]$Matches[1]; $minor=[int]$Matches[2]
      if($major -gt 3 -or ($major -eq 3 -and $minor -ge 8)){return [IO.Path]::GetFullPath($candidate)}
    }
  }
  throw "Python 3.8+ build tool is required for node-gyp; no runnable PythonCore installation was found."
}
function Get-NpmAuditReceiptPath([string]$Destination) {
  $lock=Join-Path $Destination "package-lock.json"
  if(-not(Test-Path -LiteralPath $lock)){throw "npm audit requires package-lock.json: $Destination"}
  $lockSha=Sha $lock
  $cacheRoot=Join-Path $BuildRoot "npm-audit-cache"
  return [pscustomobject]@{
    LockSha=$lockSha
    CacheRoot=$cacheRoot
    Path=(Join-Path $cacheRoot ($lockSha+".json"))
  }
}
function Write-NpmAuditReceipt([string]$Destination) {
  $receipt=Get-NpmAuditReceiptPath $Destination
  New-Item -ItemType Directory -Force -Path $receipt.CacheRoot|Out-Null
  [ordered]@{
    schema=1
    lock_sha256=$receipt.LockSha
    command="npm audit --omit=dev"
    audited_at_utc=[DateTime]::UtcNow.ToString("o")
  } | ConvertTo-Json | Set-Content -LiteralPath $receipt.Path -Encoding UTF8
}
function Test-FreshNpmAuditReceipt([string]$Destination,[int]$MaxAgeMinutes=120) {
  $receipt=Get-NpmAuditReceiptPath $Destination
  if(-not(Test-Path -LiteralPath $receipt.Path)){return $false}
  try {
    $data=Get-Content -Raw -LiteralPath $receipt.Path|ConvertFrom-Json
    if($data.schema -ne 1 -or $data.lock_sha256 -ne $receipt.LockSha -or $data.command -ne "npm audit --omit=dev"){
      return $false
    }
    $audited=[DateTime]::Parse(
      [string]$data.audited_at_utc,
      [Globalization.CultureInfo]::InvariantCulture,
      [Globalization.DateTimeStyles]::RoundtripKind
    ).ToUniversalTime()
    $age=[DateTime]::UtcNow-$audited
    return ($age.TotalMinutes -ge 0 -and $age.TotalMinutes -le $MaxAgeMinutes)
  } catch {
    return $false
  }
}
function Run-NpmAudit([string]$Npm,[string]$Destination) {
  try {
    Run-WithRetry $Npm @("audit","--omit=dev","--prefix",$Destination) 3 2
    Write-NpmAuditReceipt $Destination
    return
  } catch {
    $windowsFailure=$_
  }

  if(Test-FreshNpmAuditReceipt $Destination 120) {
    $receipt=Get-NpmAuditReceiptPath $Destination
    Write-Warning "npm advisory service is unavailable; reusing a successful Windows npm audit receipt for identical lock SHA $($receipt.LockSha)."
    return
  }
  throw "npm audit failed on Windows and no fresh identical-lock audit receipt exists: $windowsFailure"
}
function Install-NodeToolComponent(
  [string]$NodeRoot,
  [string]$Package,
  [string]$Version,
  [object]$Overrides,
  [string]$Destination,
  [hashtable]$AdditionalDependencies=@{},
  [switch]$PatchShrimp
) {
  Remove-Item -Recurse -Force $Destination -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $Destination|Out-Null
  $dependencies=[ordered]@{}
  $dependencies[$Package]=$Version
  foreach($entry in $AdditionalDependencies.GetEnumerator()) {
    $dependencies[[string]$entry.Key]=[string]$entry.Value
  }
  [ordered]@{
    name=("developer-component-"+($Package -replace '[^A-Za-z0-9_.-]','-'))
    private=$true
    dependencies=$dependencies
    overrides=$Overrides
  } | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $Destination "package.json") -Encoding UTF8
  $npm=Join-Path $NodeRoot "npm.cmd"
  Run $npm @("install","--omit=dev","--ignore-scripts","--no-audit","--no-fund","--prefix",$Destination)
  if($PatchShrimp) {
    Copy-Item (Join-Path $Root "setup/tooling/patch-shrimp-zod4.mjs") $Destination -Force
    Run (Join-Path $NodeRoot "node.exe") @((Join-Path $Destination "patch-shrimp-zod4.mjs"))
  }
  Run-NpmAudit $npm $Destination
}
function Assert-CleanSource([string]$Stage) {
  $status=& git -C $Root status --porcelain=v1 --untracked-files=all
  if($LASTEXITCODE -ne 0){throw "git status failed while checking clean source at $Stage"}
  if($status){
    throw "Installable Windows packaging requires one clean committed source snapshot; source became dirty at ${Stage}:`n$($status -join [Environment]::NewLine)"
  }
}
function Sha([string]$Path){return (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()}
function Directory-Manifest([string]$Path) {
  if(-not(Test-Path -LiteralPath $Path -PathType Container)){throw "Directory manifest root is missing: $Path"}
  $root=[IO.Path]::GetFullPath($Path).TrimEnd([char[]]"\/")
  return @(
    Get-ChildItem -LiteralPath $root -Recurse -File |
      ForEach-Object {
        $relative=$_.FullName.Substring($root.Length).TrimStart([char[]]"\/").Replace('\','/')
        "$relative`t$(Sha $_.FullName)"
      } |
      Sort-Object
  )
}
function Directory-Digest([string]$Path) {
  $manifest=(Directory-Manifest $Path) -join "`n"
  $sha256=[Security.Cryptography.SHA256]::Create()
  try {
    return ([BitConverter]::ToString($sha256.ComputeHash([Text.Encoding]::UTF8.GetBytes($manifest)))).Replace("-","").ToLowerInvariant()
  } finally {
    $sha256.Dispose()
  }
}
function Assert-SameTree([string]$Left,[string]$Right,[string]$Label) {
  $leftManifest=@(Directory-Manifest $Left)
  $rightManifest=@(Directory-Manifest $Right)
  $difference=Compare-Object -ReferenceObject $leftManifest -DifferenceObject $rightManifest
  if($difference){
    throw "$Label must be byte-for-byte identical:`n$($difference | Out-String)"
  }
}
function Download([string]$Uri,[string]$Path,[string]$ExpectedSha) {
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Path)|Out-Null

  $cacheRoot=Join-Path $BuildRoot "download-cache"
  New-Item -ItemType Directory -Force -Path $cacheRoot|Out-Null
  $sha=[Security.Cryptography.SHA256]::Create()
  try {
    $uriHash=([BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Uri)))).Replace("-","").ToLowerInvariant()
  } finally {
    $sha.Dispose()
  }
  $cacheName=$uriHash+"-"+(Split-Path -Leaf $Path)
  $cache=Join-Path $cacheRoot $cacheName
  foreach($candidate in @($Path,$cache)) {
    if(Test-Path -LiteralPath $candidate) {
      if($ExpectedSha -and (Sha $candidate) -ne $ExpectedSha.ToLowerInvariant()) {
        throw "Cached SHA-256 mismatch for $candidate"
      }
      if([IO.Path]::GetFullPath($candidate) -ne [IO.Path]::GetFullPath($Path)) {
        Copy-Item -LiteralPath $candidate -Destination $Path -Force
      }
      return
    }
  }

  $partial="$cache.partial"
  $curlArgs=@("-fL","--retry","4","--retry-all-errors","--continue-at","-","-o",$partial)
  $proxy=if($env:HTTPS_PROXY){$env:HTTPS_PROXY}elseif($env:HTTP_PROXY){$env:HTTP_PROXY}else{$null}
  if($proxy){$curlArgs+=@("--proxy",$proxy)}
  $curlArgs+=$Uri
  & curl.exe @curlArgs
  if($LASTEXITCODE -ne 0){throw "curl.exe failed with exit code $LASTEXITCODE for $Uri"}
  if($ExpectedSha -and (Sha $partial) -ne $ExpectedSha.ToLowerInvariant()) {
    throw "Downloaded SHA-256 mismatch for $Uri"
  }
  Move-Item -LiteralPath $partial -Destination $cache -Force
  Copy-Item -LiteralPath $cache -Destination $Path -Force
}
function Assert-Signer([string]$Path,[string]$Contains) {
  $s=Get-AuthenticodeSignature -LiteralPath $Path
  if($s.Status -ne "Valid"){throw "Authenticode verification failed for ${Path}: $($s.Status)"}
  if($s.SignerCertificate.Subject -notlike ("*" + $Contains + "*")){
    throw "Unexpected signer for ${Path}: $($s.SignerCertificate.Subject)"
  }
}
function Node-Archive([string]$Version,[string]$Name,[string]$Path) {
  $base="https://nodejs.org/dist/v$Version"
  $sums=Join-Path $Work "node-$Version-SHASUMS256.txt"
  if(-not(Test-Path $sums)){Download "$base/SHASUMS256.txt" $sums}
  $line=Get-Content $sums|Where-Object{$_ -match ("\s+"+[regex]::Escape($Name)+"$")}|Select-Object -First 1
  if(-not $line -or $line -notmatch '^([0-9a-fA-F]{64})\s+'){throw "Node checksum missing for $Name"}
  $expected=$Matches[1].ToLowerInvariant()
  Download "$base/$Name" $Path $expected
  if((Sha $Path)-ne $expected){throw "Node SHA-256 mismatch for $Name"}
}
function Git-Minig([string]$Version,[string]$Arch,[string]$ExpectedSha,[string]$Destination) {
  $assetVersion=$Version.Replace(".windows.",".")
  $suffix=if($Arch -eq "x64"){"64-bit"}else{"arm64"}
  $asset="MinGit-$assetVersion-$suffix.zip"
  $uri="https://github.com/git-for-windows/git/releases/download/v$Version/$asset"
  $archive=Join-Path $Work $asset
  Download $uri $archive $ExpectedSha
  if((Sha $archive)-ne $ExpectedSha.ToLowerInvariant()){throw "Git for Windows SHA-256 mismatch for $asset"}
  Remove-Item -Recurse -Force $Destination -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $Destination|Out-Null
  Expand-Archive $archive $Destination -Force
  $git=Join-Path $Destination "cmd/git.exe"
  if(-not(Test-Path $git)){throw "MinGit payload is missing cmd/git.exe"}
  $versionText=(& $git --version).Trim()
  if($LASTEXITCODE -ne 0 -or $versionText -notlike "git version $Version*"){
    throw "MinGit version verification failed: $versionText"
  }
}

function Stage-ManifestDownloads([string]$Root,[object]$Manifest,[string]$Arch,[string]$Stage,[hashtable]$Pins) {
  foreach($component in @($Manifest.components)) {
    if(-not ($component.PSObject.Properties.Name -contains "download")){continue}
    $download=$component.download
    $versionKey=[string]$download.version_pin
    $version=[string]$Pins[$versionKey]
    if([string]::IsNullOrWhiteSpace($version)){throw "Missing release pin $versionKey for component $($component.id)"}
    $asset=$download.$Arch
    if($null -eq $asset){throw "Component $($component.id) has no $Arch download definition"}
    $shaKey=[string]$asset.sha_pin
    $expected=[string]$Pins[$shaKey]
    if($expected -notmatch '^[0-9a-fA-F]{64}$'){throw "Missing SHA-256 pin $shaKey for component $($component.id)"}
    $uri=([string]$asset.url_template).Replace("{version}",$version)
    $destination=Join-Path $Stage ([string]$download.stage)
    Remove-Item -LiteralPath $destination -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $destination|Out-Null
    $leaf=[IO.Path]::GetFileName(([Uri]$uri).AbsolutePath)
    $payload=Join-Path $Work ("baseline-"+$component.id+"-"+$Arch+"-"+$leaf)
    Download $uri $payload $expected
    $archive=[string]$asset.archive
    if($archive -eq "file") {
      $file=@($download.files)[0]
      if($null -eq $file){throw "Component $($component.id) file download has no target mapping"}
      Copy-Item -LiteralPath $payload -Destination (Join-Path $destination ([string]$file.target)) -Force
      continue
    }
    if($archive -ne "zip"){throw "Unsupported baseline component archive $archive for $($component.id)"}
    $expanded=Join-Path $Work ("baseline-expand-"+$component.id+"-"+$Arch)
    Remove-Item -LiteralPath $expanded -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $expanded|Out-Null
    Expand-Archive -LiteralPath $payload -DestinationPath $expanded -Force
    foreach($file in @($download.files)) {
      $find=if($file.PSObject.Properties.Name -contains "find"){[string]$file.find}else{[string]$file.target}
      $source=Get-ChildItem -LiteralPath $expanded -Recurse -File -Filter $find|Select-Object -First 1
      if(-not $source){throw "Component $($component.id) archive does not contain $find"}
      Copy-Item -LiteralPath $source.FullName -Destination (Join-Path $destination ([string]$file.target)) -Force
    }
    Remove-Item -LiteralPath $expanded -Recurse -Force
  }
}
function Mcpls([string]$Version,[string]$Asset,[string]$Destination) {
  $base="https://github.com/bug-ops/mcpls/releases/download/v$Version"
  $assetPath=Join-Path $Work $Asset
  $sumPath="$assetPath.sha256"
  Download "$base/$Asset" $assetPath
  Download "$base/$Asset.sha256" $sumPath
  $text=(Get-Content -Raw $sumPath).Trim()
  if($text -notmatch '([0-9a-fA-F]{64})'){throw "mcpls checksum invalid for $Asset"}
  if((Sha $assetPath)-ne $Matches[1].ToLowerInvariant()){throw "mcpls SHA-256 mismatch for $Asset"}
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Destination)|Out-Null
  $tmp=Join-Path $Work ("mcpls-"+[guid]::NewGuid())
  New-Item -ItemType Directory -Force -Path $tmp|Out-Null
  if($Asset.EndsWith(".zip")){
    Expand-Archive $assetPath $tmp
    $binary=Get-ChildItem $tmp -Recurse -File -Filter "mcpls.exe"|Select-Object -First 1
  } else {
    Run "tar.exe" @("-xzf",$assetPath,"-C",$tmp)
    $binary=Get-ChildItem $tmp -Recurse -File -Filter "mcpls"|Select-Object -First 1
  }
  if(-not $binary){throw "mcpls binary missing from $Asset"}
  Copy-Item $binary.FullName $Destination -Force
  Remove-Item -Recurse -Force $tmp
}
function Octofs([string]$Version,[string]$Target,[string]$ExpectedSha,[string]$Destination) {
  $asset="octofs-$Version-$Target.zip"
  $archive=Join-Path $Work $asset
  Download "https://github.com/Muvon/octofs/releases/download/$Version/$asset" $archive $ExpectedSha
  $tmp=Join-Path $Work ("octofs-"+[guid]::NewGuid())
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $tmp|Out-Null
  Expand-Archive $archive $tmp
  $binary=Get-ChildItem $tmp -Recurse -File -Filter "octofs.exe"|Select-Object -First 1
  if(-not $binary){throw "Octofs binary missing from $asset"}
  New-Item -ItemType Directory -Force (Split-Path -Parent $Destination)|Out-Null
  Copy-Item $binary.FullName $Destination -Force
  Remove-Item -Recurse -Force $tmp
}

function Expand-TerminalSource([string]$Version,[string]$ExpectedSha,[string]$Destination) {
  $archive=Join-Path $Work "mcp-shell-server-$Version.tgz"
  Download "https://registry.npmjs.org/@mako10k/mcp-shell-server/-/mcp-shell-server-$Version.tgz" $archive $ExpectedSha
  Remove-Item -Recurse -Force $Destination -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $Destination|Out-Null
  Run "tar.exe" @("-xzf",$archive,"--strip-components=1","-C",$Destination)
  Copy-Item (Join-Path $Root "setup/terminal/package.json") (Join-Path $Destination "package.json") -Force
  Copy-Item (Join-Path $Root "setup/terminal/package-lock.json") (Join-Path $Destination "package-lock.json") -Force
  $package=Get-Content -Raw (Join-Path $Destination "package.json")|ConvertFrom-Json
  if($package.name -ne "@mako10k/mcp-shell-server" -or $package.version -ne $Version){
    throw "mcp-shell-server package identity mismatch"
  }

  # Keep mcp-shell-server 2.8.1 behavior while consuming the patched Zod 4 package.
  # Zod 4 ships its official v3 compatibility API at zod/v3, and zod-to-json-schema
  # uses the same subpath. Patch only the nine pinned runtime imports and fail closed
  # if the immutable upstream archive ever stops matching the reviewed shape.
  $zodV3ImportFiles=@(
    "dist/server.js",
    "dist/core/config-manager.js",
    "dist/security/chat-completion-adapter.js",
    "dist/security/evaluator-types.js",
    "dist/types/enhanced-security.js",
    "dist/types/index.js",
    "dist/types/quick-schemas.js",
    "dist/types/response-schemas.js",
    "dist/types/schemas.js"
  )
  foreach($relative in $zodV3ImportFiles){
    $path=Join-Path $Destination $relative
    if(-not(Test-Path $path)){throw "Pinned mcp-shell-server runtime file is missing: $relative"}
    $source=[IO.File]::ReadAllText($path)
    $single="from 'zod';"
    $double='from "zod";'
    $singleCount=([regex]::Matches($source,[regex]::Escape($single))).Count
    $doubleCount=([regex]::Matches($source,[regex]::Escape($double))).Count
    if(($singleCount+$doubleCount) -ne 1){
      throw "Pinned mcp-shell-server Zod import changed unexpectedly: $relative"
    }
    $source=$source.Replace($single,"from 'zod/v3';").Replace($double,'from "zod/v3";')
    [IO.File]::WriteAllText($path,$source,(New-Object Text.UTF8Encoding($false)))
  }
}

function Restore-TerminalNativeAddons([string]$Bundle,[string]$ExpectedSha,[string]$Arch,[string]$NodePtyVersion,[string]$Destination) {
  if($Arch -ne "x64"){throw "Pinned terminal native cache is currently x64-only"}
  if(-not(Test-Path -LiteralPath $Bundle)){throw "Pinned terminal native cache is missing: $Bundle"}
  $actual=Sha $Bundle
  if($actual -ne $ExpectedSha){throw "Pinned terminal native cache SHA mismatch: $actual"}
  $tmp=Join-Path $Work ("terminal-native-cache-"+[guid]::NewGuid())
  Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $tmp|Out-Null
  Run "tar.exe" @("-xzf",$Bundle,"-C",$tmp)
  try {
    $cachedPty=Join-Path $tmp "terminal/node_modules/node-pty"
    $cachedPackage=Get-Content -Raw (Join-Path $cachedPty "package.json")|ConvertFrom-Json
    if($cachedPackage.version -ne $NodePtyVersion){throw "Pinned terminal native cache node-pty version mismatch"}
    $target=Join-Path $Destination "node_modules/node-pty/build/Release"
    New-Item -ItemType Directory -Force $target|Out-Null
    foreach($required in @("conpty.node","conpty_console_list.node")){
      $source=Join-Path $cachedPty ("build/Release/"+$required)
      if(-not(Test-Path -LiteralPath $source)){throw "Pinned terminal native cache is incomplete: $required"}
      Copy-Item -LiteralPath $source -Destination (Join-Path $target $required) -Force
    }
  } finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
  }
}

function Install-WindowsTerminal([string]$NodeRoot,[string]$Version,[string]$ExpectedSha,[string]$NodePtyVersion,[string]$Arch,[string]$Destination,[string]$NativeBundle,[string]$NativeBundleSha) {
  Expand-TerminalSource $Version $ExpectedSha $Destination
  $npm=Join-Path $NodeRoot "npm.cmd"
  Run $npm @("ci","--omit=dev","--ignore-scripts","--no-audit","--prefix",$Destination)

  $ptyRoot=Join-Path $Destination "node_modules/node-pty"
  $ptyPackage=Get-Content -Raw (Join-Path $ptyRoot "package.json")|ConvertFrom-Json
  if($ptyPackage.version -ne $NodePtyVersion){throw "node-pty version mismatch in Windows terminal runtime"}
  $node=Join-Path $NodeRoot "node.exe"
  if($NativeBundle) {
    Restore-TerminalNativeAddons $NativeBundle $NativeBundleSha $Arch $NodePtyVersion $Destination
  } else {

  # node-pty 1.0.0 conditionally set _WIN32_WINNT only for old Node ABIs. Modern Windows SDKs
  # define PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE themselves, which skips node-pty local PFN
  # compatibility typedefs. Current upstream sets this target unconditionally before Windows
  # headers; backport that compatibility policy to the pinned source before configuring.
  $conptySourcePath=Join-Path $ptyRoot "src/win/conpty.cc"
  $conptySource=[IO.File]::ReadAllText($conptySourcePath)
  $legacyPattern='(?m)// node versions lower than 10 define this as 0x502 which disables many of the definitions needed to compile\r?\n#include <node_version\.h>\r?\n#if NODE_MODULE_VERSION <= 57\r?\n  #define _WIN32_WINNT 0x600\r?\n#endif'
  $legacyMatches=[regex]::Matches($conptySource,$legacyPattern)
  if($legacyMatches.Count -ne 1){
    throw "Pinned node-pty ConPTY compatibility source changed unexpectedly; refusing an unreviewed patch"
  }
  $replacement="#define _WIN32_WINNT 0x600"+[Environment]::NewLine+"#include <node_version.h>"
  $conptySource=[regex]::Replace($conptySource,$legacyPattern,$replacement,1)
  [IO.File]::WriteAllText($conptySourcePath,$conptySource,(New-Object Text.UTF8Encoding($false)))

  $nodeGyp=Join-Path $NodeRoot "node_modules/npm/node_modules/node-gyp/bin/node-gyp.js"
  if(-not(Test-Path $nodeGyp)){throw "Developer-owned Node runtime is missing node-gyp"}

  $previousArch=$env:npm_config_arch
  $previousPython=$env:PYTHON
  try {
    $env:npm_config_arch=$Arch
    $env:PYTHON=Resolve-PythonBuildTool
    Push-Location $ptyRoot
    try {
      Run $node @($nodeGyp,"configure","--msvs_version=2022")
    } finally {
      Pop-Location
    }
  } finally {
    $env:npm_config_arch=$previousArch
    $env:PYTHON=$previousPython
  }

  $programFilesX86=[Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFilesX86)
  $vswhere=Join-Path $programFilesX86 "Microsoft Visual Studio/Installer/vswhere.exe"
  if(-not(Test-Path $vswhere)){throw "Visual Studio Build Tools discovery is missing vswhere.exe"}
  $msbuild=(& $vswhere -all -products "*" -requires Microsoft.Component.MSBuild -find "MSBuild\**\Bin\MSBuild.exe" | Select-Object -First 1)
  if(-not $msbuild) {
    # node-gyp can discover a valid Build Tools instance through the VS registry even when the
    # installed vswhere component metadata does not satisfy the -requires filter. Fall back only
    # to the standard BuildTools MSBuild location and still require the executable to exist.
    $fallback=Join-Path $programFilesX86 "Microsoft Visual Studio/2022/BuildTools/MSBuild/Current/Bin/MSBuild.exe"
    if(Test-Path $fallback){$msbuild=$fallback}
  }
  if(-not $msbuild -or -not(Test-Path $msbuild)){throw "Visual Studio Build Tools MSBuild.exe was not found"}
  $platform=if($Arch -eq "arm64"){"ARM64"}else{"x64"}
  # node-pty's generated C++ projects enable compiler multiprocess builds. On Windows this can
  # intermittently race creation of nested obj directories (for example src\win\path_util.obj).
  # Build these two tiny native addons deterministically: one MSBuild worker and one CL worker.
  $previousClAppend=$env:_CL_
  try {
    $env:_CL_="/MP1"
    foreach($project in @("conpty.vcxproj","conpty_console_list.vcxproj")){
      Run $msbuild @(
        (Join-Path $ptyRoot ("build/"+$project)),
        "/nologo",
        "/m:1",
        "/p:Configuration=Release",
        ("/p:Platform="+$platform)
      )
    }
  } finally {
    $env:_CL_=$previousClAppend
  }
  }

  # Windows packages intentionally follow current upstream node-pty policy: ConPTY only.
  # Do not build the obsolete winpty fallback, whose pty.vcxproj is incompatible with modern MSVC.
  foreach($required in @("conpty.node","conpty_console_list.node")){
    if(-not(Test-Path (Join-Path $ptyRoot ("build/Release/"+$required)))){
      throw "Windows terminal runtime is missing node-pty ConPTY addon: $required"
    }
  }
  # A hash-pinned native cache may outlive the surrounding JS dependency tree. Always install
  # the current lockfile above, then prove the cached addons load against the current packaged Node ABI.
  Run $node @("-e","const p=require(process.argv[1]);if(typeof p.spawn!=='function')process.exit(2);console.log('node-pty-native-ok')",$ptyRoot)
  if(-not(Test-Path (Join-Path $Destination "dist/index.js"))){throw "Windows terminal runtime is missing mcp-shell-server"}
  # npm's bulk advisory endpoint can transiently reset a healthy Windows connection.
  # The audit remains mandatory: retry on Windows, then run the same official npm audit
  # against the same lockfile through WSL only if the Windows transport still fails.
  Run-NpmAudit $npm $Destination
}


function Sdk-Tool([string]$Name,[string]$Version) {
  $kits=Join-Path ([Environment]::GetFolderPath([Environment+SpecialFolder]::ProgramFilesX86)) "Windows Kits/10/bin"
  if(Test-Path $kits) {
    $installed=Get-ChildItem $kits -Directory|Sort-Object Name -Descending|ForEach-Object{Join-Path $_.FullName "x64/$Name"}|Where-Object{Test-Path $_}|Select-Object -First 1
    if($installed) {
      Assert-Signer $installed "Microsoft"
      return $installed
    }
  }

  $cache=Join-Path $BuildRoot "windows-sdk-buildtools/$Version"
  $package=Join-Path $cache "Microsoft.Windows.SDK.BuildTools.$Version.nupkg"
  $expanded=Join-Path $cache "package"
  if(-not(Test-Path $expanded)) {
    New-Item -ItemType Directory -Force -Path $cache|Out-Null
    Download "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.buildtools/$Version/microsoft.windows.sdk.buildtools.$Version.nupkg" $package
    $zip=Join-Path $cache "package.zip"
    Copy-Item $package $zip -Force
    Expand-Archive $zip $expanded -Force
    Remove-Item $zip -Force
  }
  $tool=Get-ChildItem $expanded -Recurse -File -Filter $Name |
    Where-Object {$_.FullName -match '[\\/]x64[\\/]'} |
    Select-Object -First 1
  if(-not $tool){throw "Microsoft.Windows.SDK.BuildTools $Version does not contain x64/$Name"}
  Assert-Signer $tool.FullName "Microsoft"
  return $tool.FullName
}
function Sign([string]$Path,[string]$SignTool,[string]$Thumb,[string]$Timestamp) {
  Run $SignTool @("sign","/fd","SHA256","/sha1",$Thumb,"/tr",$Timestamp,"/td","SHA256",$Path)
  Run $SignTool @("verify","/pa","/all",$Path)
}
function Assert-InnoVersion([string]$Compiler,[string]$Version) {
  $output=(& $Compiler --version 2>&1 | Out-String).Trim()
  if($LASTEXITCODE -ne 0 -or $output -notmatch [Regex]::Escape($Version)){
    throw "Pinned Inno Setup compiler version mismatch: expected $Version, received $output"
  }
}

function Inno-Compiler([string]$Version,[string]$ExpectedSha) {
  $root=Join-Path $BuildRoot ("tools/inno-"+$Version)
  $compiler=Join-Path $root "ISCC.exe"
  if(Test-Path -LiteralPath $compiler -PathType Leaf) {
    Assert-InnoVersion $compiler $Version
    return $compiler
  }

  $tag="is-"+($Version.Replace(".","_"))
  $name="innosetup-$Version-x64.exe"
  $installer=Join-Path $Work $name
  Download ("https://github.com/jrsoftware/issrc/releases/download/$tag/$name") $installer $ExpectedSha
  Assert-Signer $installer "Pyrsys B.V."
  New-Item -ItemType Directory -Force -Path $root|Out-Null
  $installProcess=Start-Process -FilePath $installer -ArgumentList @(
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/CURRENTUSER",
    ("/DIR="+$root)
  ) -Wait -PassThru
  if($installProcess.ExitCode -ne 0){
    throw "Pinned Inno Setup installer failed with exit code $($installProcess.ExitCode)"
  }
  if(-not(Test-Path -LiteralPath $compiler -PathType Leaf)){
    throw "Pinned Inno Setup installation did not produce ISCC.exe"
  }
  Assert-InnoVersion $compiler $Version
  return $compiler
}

function Escape([string]$Value){return [Security.SecurityElement]::Escape($Value)}
function Render-DesktopIdentityManifest(
  [string]$Source,
  [string]$Destination,
  [string]$Publisher,
  [string]$PackageName,
  [string]$ApplicationId
) {
  $manifest=[IO.File]::ReadAllText($Source)
  if($manifest -match '<msix\b'){
    throw "Desktop application manifest already contains package identity metadata"
  }
  $closing='</assembly>'
  if(([regex]::Matches($manifest,[regex]::Escape($closing))).Count -ne 1){
    throw "Desktop application manifest shape changed unexpectedly"
  }
  $identity=(
    '  <msix xmlns="urn:schemas-microsoft-com:msix.v1"'+
    ' publisher="'+(Escape $Publisher)+'"'+
    ' packageName="'+(Escape $PackageName)+'"'+
    ' applicationId="'+(Escape $ApplicationId)+'" />'
  )
  $rendered=$manifest.Replace($closing,$identity+[Environment]::NewLine+$closing)
  [IO.File]::WriteAllText($Destination,$rendered,[Text.UTF8Encoding]::new($false))
}
function Logo([string]$Path,[int]$Width,[int]$Height) {
  Add-Type -AssemblyName System.Drawing
  $bitmap=New-Object Drawing.Bitmap $Width,$Height
  $graphics=[Drawing.Graphics]::FromImage($bitmap)
  try {
    $graphics.SmoothingMode=[Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.Clear([Drawing.Color]::Transparent)
    $side=[Math]::Min($Width,$Height)
    $box=[int]($side*.72)
    $x=[int](($Width-$box)/2)
    $y=[int](($Height-$box)/2)
    $brush=New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(255,24,24,27))
    $graphics.FillRectangle($brush,$x,$y,$box,$box)
    $brush.Dispose()
    $pen=New-Object Drawing.Pen ([Drawing.Color]::White),([Math]::Max(2,[int]($box*.085)))
    $left=$x+[int]($box*.34); $top=$y+[int]($box*.24); $bottom=$y+[int]($box*.76)
    $graphics.DrawLine($pen,$left,$top,$left,$bottom)
    $graphics.DrawArc($pen,$left-[int]($box*.02),$top,[int]($box*.40),$bottom-$top,-90,180)
    $pen.Dispose()
    $bitmap.Save($Path,[Drawing.Imaging.ImageFormat]::Png)
  } finally {
    $graphics.Dispose()
    $bitmap.Dispose()
  }
}

$pins=Read-Pins (Join-Path $Root "release.toml")
$Version=$pins["release.version"]
$PackageVersion=$pins["release.package_version"]
if(-not $ComponentBaseUri) {
  $ComponentBaseUri="https://github.com/Celloshaa/remote-repository-runtime-developer/releases/download/v$Version"
}
$ComponentBaseUri=$ComponentBaseUri.TrimEnd('/')
$NodeVersion=$pins["toolchain.node_build"]
$PnpmVersion=$pins["toolchain.pnpm_build"]
$RustToolchainVersion=$pins["toolchain.rust"]
$McplsVersion=$pins["upstream.mcpls_release"]
$CloudflaredVersion=$pins["cloudflared.release"]
$WindowsAppSdkVersion=$pins["windows.windows_app_sdk"]
$WebView2SdkVersion=$pins["windows.webview2_sdk"]
$WindowsSdkBuildToolsVersion=$pins["windows.sdk_build_tools"]
$GitForWindowsVersion=$pins["windows.git_for_windows"]
$GitForWindowsX64Sha=$pins["windows.git_for_windows_x64_sha256"]
$GitForWindowsArm64Sha=$pins["windows.git_for_windows_arm64_sha256"]
$OctofsVersion=$pins["upstream.octofs_release"]
$OctofsWindowsX64Sha=$pins["windows.octofs_x64_sha256"]
$OctofsWindowsArm64Sha=$pins["windows.octofs_arm64_sha256"]
$McpShellVersion=$pins["upstream.mcp_shell_server_release"]
$McpShellSha=$pins["windows.mcp_shell_server_sha256"]
$TerminalComponentX64Sha=$pins["windows.terminal_component_x64_sha256"]
$InnoSetupVersion=$pins["windows.inno_setup"]
$InnoSetupX64Sha=$pins["windows.inno_setup_x64_sha256"]
$NodePtyVersion=$pins["upstream.node_pty_release"]
if(-not $Version -or -not $PackageVersion -or -not $NodeVersion -or -not $RustToolchainVersion -or -not $McplsVersion -or -not $WindowsSdkBuildToolsVersion -or -not $GitForWindowsVersion -or -not $GitForWindowsX64Sha -or -not $GitForWindowsArm64Sha -or -not $OctofsVersion -or -not $OctofsWindowsX64Sha -or -not $OctofsWindowsArm64Sha -or -not $McpShellVersion -or -not $McpShellSha -or -not $TerminalComponentX64Sha -or -not $InnoSetupVersion -or -not $InnoSetupX64Sha -or -not $NodePtyVersion){throw "release.toml Windows pins are incomplete"}
$packageVersionParts=$PackageVersion -split '\.'
if($packageVersionParts.Count -eq 3){
  $MsixVersion="$PackageVersion.$PackageRevision"
} elseif($packageVersionParts.Count -eq 4) {
  if($PackageRevision -ne 0){throw "PackageRevision can only be used with a three-part release.package_version"}
  $MsixVersion=$PackageVersion
} else {
  throw "release.package_version must have three or four numeric components"
}

$dotnet=Require "dotnet"
$cargo=Require "cargo"
$rustup=Require "rustup"
$pnpm=Require "pnpm"
$tar=Require "tar.exe"
$makeappx=Sdk-Tool "makeappx.exe" $WindowsSdkBuildToolsVersion
$signtool=Sdk-Tool "signtool.exe" $WindowsSdkBuildToolsVersion
$coreUpdate = -not [string]::IsNullOrWhiteSpace($UpdateFromInstallRoot)
$iscc=if($coreUpdate -and -not $CreateInstaller){$null}else{Inno-Compiler $InnoSetupVersion $InnoSetupX64Sha}

if($Architectures.Count -ne 1 -or $Architectures[0] -ne "x64"){
  throw "Commercial DeveloperSetup.exe currently ships one x64-compatible Windows payload; request x64 only."
}

Assert-CleanSource "packaging start"
$branch=(& git -C $Root branch --show-current).Trim()
if(-not $branch){throw "Installable Windows packaging requires an attached source branch; detached HEAD is not a release authority."}
if($Channel -eq "V8" -and $branch -ne "main"){
  throw "Developer D8 releases must be built from the single final source branch main; current branch is $branch."
}
$commit=(& git -C $Root rev-parse HEAD).Trim()
$tree=(& git -C $Root rev-parse 'HEAD^{tree}').Trim()

$cert=Get-ChildItem "Cert:\CurrentUser\My\$SigningCertificateThumbprint" -ErrorAction SilentlyContinue
if(-not $cert){$cert=Get-ChildItem "Cert:\LocalMachine\My\$SigningCertificateThumbprint" -ErrorAction SilentlyContinue}
if(-not $cert -or -not $cert.HasPrivateKey){throw "Accessible code-signing certificate/private key is required."}
$codeSigningEkus=@(
  $cert.Extensions |
    Where-Object { $_.Oid.Value -eq "2.5.29.37" } |
    ForEach-Object {
      ([Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension]$_).EnhancedKeyUsages |
        ForEach-Object { $_.Value }
    }
)
if($codeSigningEkus -notcontains "1.3.6.1.5.5.7.3.3"){throw "Certificate is not valid for code signing."}
$Publisher=$cert.Subject

$csproj=Get-Content -Raw (Join-Path $Root "desktop/Developer.Desktop/Developer.Desktop.csproj")
$windowsSdkPattern='Microsoft\.WindowsAppSDK"\s+Version="' + [regex]::Escape($WindowsAppSdkVersion) + '"'
$webviewPattern='Microsoft\.Web\.WebView2"\s+Version="' + [regex]::Escape($WebView2SdkVersion) + '"'
if($csproj -notmatch $windowsSdkPattern){throw "Windows App SDK pin differs from release.toml."}
if($csproj -notmatch $webviewPattern){throw "WebView2 SDK pin differs from release.toml."}
if(-not $csproj.Contains("<WindowsAppSDKSelfContained>true</WindowsAppSDKSelfContained>")){throw "Windows App SDK must be self-contained."}
if((& node --version).TrimStart("v") -ne $NodeVersion){throw "Release requires Node $NodeVersion."}
if((& pnpm --version).Trim() -ne $PnpmVersion){throw "Release requires pnpm $PnpmVersion."}
$toolingManifest=Get-Content -Raw (Join-Path $Root "setup/tooling/package.json")|ConvertFrom-Json
$toolingOverrides=$toolingManifest.overrides
$componentManifest=Get-Content -Raw (Join-Path $Root "desktop/packaging/components.manifest.json")|ConvertFrom-Json

Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue
# Keep MSBuild intermediates across release attempts. MSBuild's own incremental graph invalidates
# changed inputs, while the disposable release staging tree above is still recreated from scratch.
New-Item -ItemType Directory -Force $Work,$Dist,$MsbuildRoot|Out-Null
Run $pnpm @("--dir",(Join-Path $Root "ui"),"exec","tsc","-p","tsconfig.json","--noEmit")

if($coreUpdate -ne (-not [string]::IsNullOrWhiteSpace($UpdateFromMediaRoot))){
  throw "Core update requires both UpdateFromInstallRoot and UpdateFromMediaRoot."
}
if($coreUpdate){
  $UpdateFromInstallRoot=(Resolve-Path -LiteralPath $UpdateFromInstallRoot).ProviderPath
  $UpdateFromMediaRoot=(Resolve-Path -LiteralPath $UpdateFromMediaRoot).ProviderPath
  $existingCatalog=Join-Path $UpdateFromInstallRoot "component-catalog.json"
  if((Sha $existingCatalog) -ne (Sha (Join-Path $UpdateFromMediaRoot "component-catalog.json"))){
    throw "Installed component catalog differs from the supplied existing media."
  }
  $envelope=Get-Content -Raw -LiteralPath $existingCatalog | ConvertFrom-Json
  $catalog=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($envelope.payload)) | ConvertFrom-Json
  if([version]$Version -lt [version]$catalog.core_min -or [version]$Version -ge [version]$catalog.core_max_exclusive){
    throw "Existing components are incompatible with core release $Version."
  }
}
$webview=Join-Path $Work "MicrosoftEdgeWebview2Setup.exe"
if($coreUpdate){
  Copy-Item -LiteralPath (Join-Path $UpdateFromInstallRoot "MicrosoftEdgeWebview2Setup.exe") -Destination $webview
} else {
  Download "https://go.microsoft.com/fwlink/p/?LinkId=2124703" $webview
}
Assert-Signer $webview "Microsoft"

$rows=@(
  @{Arch="x64";Rid="win-x64";Rust="x86_64-pc-windows-msvc";Node="win-x64";Cloudflared="amd64"},
  @{Arch="arm64";Rid="win-arm64";Rust="aarch64-pc-windows-msvc";Node="win-arm64";Cloudflared="arm64"}
) | Where-Object { $Architectures -contains $_.Arch }
if(-not $rows){throw "At least one Windows package architecture is required"}
$packageName=switch($Channel){"Preview"{"Developer.Preview"};"V7"{"Developer.V7"};"V8"{"Developer.D8"};default{"Developer"}}
$displayName=switch($Channel){"Preview"{"Developer Desktop"};"V7"{"Developer v7"};"V8"{"Developer D8"};default{"Developer"}}
$setupDisplayName=switch($Channel){"V7"{"Developer v7"};"V8"{"Developer D8"};default{"Developer"}}
$installDirName=switch($Channel){"V7"{"Developer v7"};"V8"{"Developer D8"};default{"Developer"}}
$setupOutputBaseName=switch($Channel){"V8"{"DeveloperSetup-D8"};default{"DeveloperSetup"}}
if($WindowsTarget -eq "Windows10"){$setupOutputBaseName+="-Win10"}
$applicationId="Developer"
$setupStage=$null
$identityPackage=$null
$uiSurfaceSha=$null
foreach($row in $rows){
  $arch=$row.Arch
  $rustTarget=$row.Rust
  if(-not((& $rustup target list --installed)-contains $rustTarget)){
    throw "Rust target $rustTarget is required. Install it explicitly before release packaging."
  }

  $stage=Join-Path $Work "package-$arch"
  $publish=Join-Path $Work "desktop-$arch"
  $msbuildArch=Join-Path $MsbuildRoot $arch
  $msbuildObj=(Join-Path $msbuildArch "obj")+[IO.Path]::DirectorySeparatorChar
  $msbuildBin=(Join-Path $msbuildArch "bin")+[IO.Path]::DirectorySeparatorChar
  New-Item -ItemType Directory -Force $stage,$publish,$msbuildObj,$msbuildBin|Out-Null

  $desktopManifest=Join-Path $Work ("Developer.Desktop."+$Channel+"."+$arch+".manifest")
  Render-DesktopIdentityManifest (Join-Path $Root "desktop/Developer.Desktop/app.manifest") $desktopManifest $Publisher $packageName $applicationId
  # Build the Worker and UI exactly once. The helper embeds this exact ui/dist for Online,
  # and the Desktop publish below copies the same bytes into wwwroot.
  Run $cargo @("xtask","edge-build","--target",$rustTarget)

  Run $dotnet @(
    "publish",
    (Join-Path $Root "desktop/Developer.Desktop/Developer.Desktop.csproj"),
    "-c","Release",
    "-r",$row.Rid,
    "--self-contained","true",
    "-p:PublishSingleFile=false",
    ("-p:ApplicationManifest="+$desktopManifest),
    ("-p:TargetPlatformMinVersion="+$minimumWindowsVersion),
    ("-p:BaseIntermediateOutputPath="+$msbuildObj),
    ("-p:MSBuildProjectExtensionsPath="+$msbuildObj),
    ("-p:BaseOutputPath="+$msbuildBin),
    "-o",$publish
  )
  Assert-CleanSource "Desktop publish ($arch)"
  $onlineUi=Join-Path $Root "setup/payload/assets"
  $desktopUi=Join-Path $publish "wwwroot"
  Assert-SameTree $onlineUi $desktopUi "Desktop and Online UI"
  $uiSurfaceSha=Directory-Digest $desktopUi
  Copy-Item (Join-Path $publish "*") $stage -Recurse -Force

  Run $cargo @("build","--release","--locked","-p","repository-runner","--target",$rustTarget)
  $runner=Join-Path $Root "target/$rustTarget/release/repository-runner.exe"
  if(-not(Test-Path $runner)){throw "Runner build is missing for $rustTarget"}
  Copy-Item $runner (Join-Path $stage "repository-runner.exe") -Force

  # edge-build above produced the verified setup helper and embedded the same UI bytes
  # already copied into the Desktop payload; never rebuild the UI on a second release path.
  $setup=Join-Path $Root "target/$rustTarget/release/repository-setup.exe"
  if(-not(Test-Path $setup)) {
    $hostSetup=Join-Path $Root "target/release/repository-setup.exe"
    if(Test-Path $hostSetup){$setup=$hostSetup}
  }
  if(-not(Test-Path $setup)){throw "Onboarding helper build is missing for $rustTarget"}
  Copy-Item $setup (Join-Path $stage "repository-setup.exe") -Force

  if(-not $coreUpdate){
  $cloudflared=Join-Path $stage "cloudflared.exe"
  Run $cargo @(
    "run","--quiet","-p","xtask","--bin","cloudflared-package","--",
    "--root",$Root,
    "--goarch",$row.Cloudflared,
    "--output",$cloudflared
  )
  $cloudflaredVersionText=(& $cloudflared --version).Trim()
  if($LASTEXITCODE -ne 0 -or $cloudflaredVersionText -notlike "*$CloudflaredVersion+developer.proxy1*"){
    throw "Proxy-aware Windows cloudflared verification failed: $cloudflaredVersionText"
  }
  Copy-Item $webview (Join-Path $stage "MicrosoftEdgeWebview2Setup.exe") -Force

  # Developer-owned Node runtime. This removes accidental dependence on a user's Node install.
  $nodeName="node-v$NodeVersion-$($row.Node).zip"
  $nodeZip=Join-Path $Work $nodeName
  Node-Archive $NodeVersion $nodeName $nodeZip
  $nodeTmp=Join-Path $Work "node-win-$arch"
  Remove-Item -Recurse -Force $nodeTmp -ErrorAction SilentlyContinue
  Expand-Archive $nodeZip $nodeTmp
  $nodeSource=Get-ChildItem $nodeTmp -Directory|Select-Object -First 1
  if(-not $nodeSource){throw "Node archive has no root directory: $nodeName"}
  $nodeRuntime=Join-Path $stage "runtime/node"
  New-Item -ItemType Directory -Force $nodeRuntime|Out-Null
  Copy-Item (Join-Path $nodeSource.FullName "*") $nodeRuntime -Recurse -Force

  # Rust language support is a managed language pack. Materialize rust-analyzer from the exact
  # official Rust toolchain at build time so a fresh Windows machine never needs rustup/PATH.
  $rustAnalyzerToolchain="$RustToolchainVersion-$rustTarget"
  $rustAnalyzer=& $rustup which --toolchain $rustAnalyzerToolchain rust-analyzer 2>$null
  if($LASTEXITCODE -ne 0 -or -not $rustAnalyzer -or -not(Test-Path -LiteralPath $rustAnalyzer.Trim())) {
    Run $rustup @("toolchain","install",$rustAnalyzerToolchain,"--profile","minimal","--component","rust-analyzer","--no-self-update")
    $rustAnalyzer=& $rustup which --toolchain $rustAnalyzerToolchain rust-analyzer
  }
  if($LASTEXITCODE -ne 0 -or -not $rustAnalyzer){
    throw "Official rust-analyzer is unavailable for $rustAnalyzerToolchain"
  }
  $rustAnalyzer=$rustAnalyzer.Trim()
  if(-not(Test-Path -LiteralPath $rustAnalyzer)){
    throw "Official rust-analyzer is unavailable for $rustAnalyzerToolchain"
  }
  $rustAnalyzerRoot=Join-Path $stage "runtime/rust-analyzer"
  New-Item -ItemType Directory -Force $rustAnalyzerRoot|Out-Null
  Copy-Item -LiteralPath $rustAnalyzer -Destination (Join-Path $rustAnalyzerRoot "rust-analyzer.exe") -Force
  $rustAnalyzerBin=Split-Path -Parent $rustAnalyzer
  $rustDriver=Get-ChildItem -LiteralPath $rustAnalyzerBin -Filter "rustc_driver-*.dll" -File
  if(-not $rustDriver){throw "Official rust-analyzer companion rustc_driver DLL is unavailable for $rustAnalyzerToolchain"}
  Copy-Item -LiteralPath $rustDriver.FullName -Destination $rustAnalyzerRoot -Force

  # Git is release-owned on Windows; do not depend on a user's PATH or Git install.
  $gitSha=if($arch -eq "x64"){$GitForWindowsX64Sha}else{$GitForWindowsArm64Sha}
  Git-Minig $GitForWindowsVersion $arch $gitSha (Join-Path $stage "runtime/git")

  Stage-ManifestDownloads $Root $componentManifest $arch $stage $pins
  # Storage-bound file operations remain host-native in this Windows-only release.
  $octofsTarget=if($arch -eq "x64"){"x86_64-pc-windows-msvc"}else{"aarch64-pc-windows-msvc"}
  $octofsSha=if($arch -eq "x64"){$OctofsWindowsX64Sha}else{$OctofsWindowsArm64Sha}
  Octofs $OctofsVersion $octofsTarget $octofsSha (Join-Path $stage "runtime/octofs/octofs.exe")

  # Interactive PTY is a separate pinned Windows provider tree because mcp-shell-server
  # retains its own MCP SDK/Zod dependency graph and a native Windows node-pty addon. Reuse only
  # the two hash-pinned native addons; the JS tree is always installed from the current lockfile.
  $windowsTerminalRoot=Join-Path $stage "runtime/terminal"
  $terminalNativeBundle=$TerminalComponentBundle
  if(-not $terminalNativeBundle -and $arch -eq "x64") {
    $candidate=Join-Path $BuildRoot "cache/terminal-component-x64.tar.gz"
    if(Test-Path -LiteralPath $candidate){$terminalNativeBundle=$candidate}
  }
  Install-WindowsTerminal $nodeRuntime $McpShellVersion $McpShellSha $NodePtyVersion $arch $windowsTerminalRoot $terminalNativeBundle $TerminalComponentX64Sha

  # Materialize npm-backed providers as independent component trees from the official registry.
  # The signed component hash freezes the complete dependency closure; no provider artifact carries
  # another provider's package tree.
  $nodeTools=Join-Path $stage "runtime/node-tools"
  New-Item -ItemType Directory -Force $nodeTools|Out-Null
  $gitnexusTools=Join-Path $nodeTools "gitnexus"
  $shrimpTools=Join-Path $nodeTools "shrimp"
  $pyrightTools=Join-Path $nodeTools "pyright"
  $typescriptTools=Join-Path $nodeTools "typescript"
  $browserTools=Join-Path $nodeTools "chrome-devtools"
  Install-NodeToolComponent $nodeRuntime "gitnexus" ([string]$toolingManifest.dependencies.gitnexus) $toolingOverrides $gitnexusTools
  Install-NodeToolComponent $nodeRuntime "mcp-shrimp-task-manager" ([string]$toolingManifest.dependencies.'mcp-shrimp-task-manager') $toolingOverrides $shrimpTools -PatchShrimp
  Install-NodeToolComponent $nodeRuntime "pyright" ([string]$toolingManifest.dependencies.pyright) $toolingOverrides $pyrightTools
  Install-NodeToolComponent $nodeRuntime "typescript-language-server" ([string]$toolingManifest.dependencies.'typescript-language-server') $toolingOverrides $typescriptTools -AdditionalDependencies @{ typescript=([string]$toolingManifest.dependencies.typescript) }
  Install-NodeToolComponent $nodeRuntime "chrome-devtools-mcp" ([string]$toolingManifest.dependencies.'chrome-devtools-mcp') $toolingOverrides $browserTools

  Run (Join-Path $nodeRuntime "node.exe") @(
    (Join-Path $gitnexusTools "node_modules/gitnexus/dist/cli/index.js"),
    "--version"
  )

  foreach($required in @(
    (Join-Path $shrimpTools "node_modules/mcp-shrimp-task-manager/dist/index.js"),
    (Join-Path $pyrightTools "node_modules/pyright/langserver.index.js"),
    (Join-Path $typescriptTools "node_modules/typescript-language-server/lib/cli.mjs"),
    (Join-Path $typescriptTools "node_modules/typescript/lib/tsserver.js"),
    (Join-Path $browserTools "node_modules/chrome-devtools-mcp/build/src/bin/chrome-devtools-mcp.js"),
    (Join-Path $gitnexusTools "node_modules/tree-sitter-python/prebuilds/win32-x64"),
    (Join-Path $gitnexusTools "node_modules/tree-sitter-python/prebuilds/win32-arm64")
  )){
    if(-not(Test-Path $required)){
      throw "Signed Developer Windows component runtime is incomplete: $required"
    }
  }

  # Windows-only mcpls runtime. Linux/WSL release payloads are intentionally not built or packaged.
  $mcplsWindowsAsset=if($arch -eq "x64"){
    "mcpls-x86_64-pc-windows-msvc.zip"
  } else {
    "mcpls-aarch64-pc-windows-msvc.zip"
  }
  Mcpls $McplsVersion $mcplsWindowsAsset (Join-Path $stage "runtime/mcpls.exe")

  }
  if($coreUpdate){Copy-Item -LiteralPath $webview -Destination (Join-Path $stage "MicrosoftEdgeWebview2Setup.exe")}
  $skillsStage=Join-Path $stage "skills"
  New-Item -ItemType Directory -Force $skillsStage|Out-Null
  Copy-Item (Join-Path $Root "skills/chrome-devtools") (Join-Path $skillsStage "chrome-devtools") -Recurse -Force
  Copy-Item (Join-Path $Root "skills/developer-workflow") (Join-Path $skillsStage "developer-workflow") -Recurse -Force
  Copy-Item (Join-Path $Root "skills/efficient-continuous-delivery") (Join-Path $skillsStage "efficient-continuous-delivery") -Recurse -Force

  $channelFile=switch($Channel){"Preview"{"channel.preview.json"};"V7"{"channel.v7.json"};"V8"{"channel.v8.json"};default{"channel.production.json"}}
  if($Channel -eq "V8"){
    $v7Channel=Get-Content -Raw (Join-Path $Root "desktop/packaging/channel.v7.json")|ConvertFrom-Json
    $v8Channel=Get-Content -Raw (Join-Path $Root "desktop/packaging/channel.v8.json")|ConvertFrom-Json
    foreach($field in @("state_root","preferred_port")){
      if([string]$v8Channel.$field -eq [string]$v7Channel.$field){
        throw "D8 release identity collides with V7 on $field"
      }
    }
  }
  Copy-Item (Join-Path $Root "desktop/packaging/$channelFile") (Join-Path $stage "channel.json") -Force


  # Freeze only the core product in the commercial Setup stage. Secondary runtimes are
  # emitted as independently versioned, SHA-verified component bundles; the signed catalog and
  # trust root stay with the core payload while sparse MSIX carries identity only.
  if($coreUpdate){
    Copy-Item -LiteralPath $existingCatalog -Destination (Join-Path $stage "component-catalog.json")
    $existingChannel=Get-Content -Raw (Join-Path $UpdateFromInstallRoot "channel.json")|ConvertFrom-Json
    $candidateChannel=Get-Content -Raw (Join-Path $stage "channel.json")|ConvertFrom-Json
    foreach($field in @('component_catalog_public_key','component_catalog_uri')){
      $value=[string]$existingChannel.$field
      if([string]::IsNullOrWhiteSpace($value)){throw "Existing component catalog authority is missing $field"}
      $candidateChannel|Add-Member -NotePropertyName $field -NotePropertyValue $value -Force
    }
    [IO.File]::WriteAllText((Join-Path $stage "channel.json"),($candidateChannel|ConvertTo-Json),(New-Object Text.UTF8Encoding($false)))
  } else {
  Run "powershell.exe" @(
    "-NoProfile",
    "-ExecutionPolicy","Bypass",
    "-File",(Join-Path $Root "desktop/packaging/Build-ComponentCatalog.ps1"),
    "-Root",$Root,
    "-Stage",$stage,
    "-OutputRoot",$Dist,
    "-Channel",$Channel,
    "-Arch",$arch,
    "-Version",$Version,
    "-ComponentBaseUri",$ComponentBaseUri,
    "-SigningKeyPath",$ComponentCatalogSigningKeyPath,
    "-Dotnet",$dotnet,
    "-Tar",$tar
  )
  }

  $assets=Join-Path $stage "Assets"
  New-Item -ItemType Directory -Force $assets|Out-Null
  Logo (Join-Path $assets "StoreLogo.png") 50 50
  Logo (Join-Path $assets "Square44x44Logo.png") 44 44
  Logo (Join-Path $assets "Square150x150Logo.png") 150 150
  Logo (Join-Path $assets "Square310x310Logo.png") 310 310
  Logo (Join-Path $assets "Wide310x150Logo.png") 310 150

  # Build a sparse identity package only. Executables/assets stay in the owner-selected external
  # install directory controlled by DeveloperSetup.exe.
  $identityStage=Join-Path $Work ("identity-"+$arch)
  Remove-Item -LiteralPath $identityStage -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $identityStage|Out-Null
  $manifest=Get-Content -Raw (Join-Path $Root "desktop/packaging/SparseAppxManifest.xml.in")
  $manifest=$manifest.Replace("__PACKAGE_NAME__",(Escape $packageName))
  $manifest=$manifest.Replace("__PUBLISHER__",(Escape $Publisher))
  $manifest=$manifest.Replace("__VERSION__",$MsixVersion)
  $manifest=$manifest.Replace("__ARCH__",$arch)
  $manifest=$manifest.Replace("__DISPLAY_NAME__",(Escape $displayName))
  $manifest=$manifest.Replace("__PUBLISHER_DISPLAY_NAME__",(Escape $PublisherDisplayName))
  $manifest=$manifest.Replace("__MIN_WINDOWS_VERSION__",$minimumWindowsVersion)
  [IO.File]::WriteAllText((Join-Path $identityStage "AppxManifest.xml"),$manifest,[Text.UTF8Encoding]::new($false))

  # Sign release-owned executables before packaging. Third-party payload signatures remain intact.
  foreach($owned in @(
    "Developer.exe",
    "repository-runner.exe",
    "repository-setup.exe"
  )){
    $ownedPath=Join-Path $stage $owned
    if(-not(Test-Path $ownedPath)){throw "Release-owned executable is missing: $owned"}
    Sign $ownedPath $signtool $SigningCertificateThumbprint $TimestampUri
  }

  # Core package gate: secondary capabilities must not be frozen in the app payload.
  if(Test-Path -LiteralPath (Join-Path $stage "runtime")){
    throw "Windows core package must not contain the secondary runtime tree"
  }
  if(Test-Path -LiteralPath (Join-Path $stage "cloudflared.exe")){
    throw "Windows core package must not freeze cloudflared; it belongs to remote-access component"
  }

  foreach($required in @(
    "Developer.exe",
    "repository-runner.exe",
    "repository-setup.exe",
    "MicrosoftEdgeWebview2Setup.exe",
    "component-catalog.json",
    "skills/chrome-devtools/SKILL.md",
    "skills/developer-workflow/SKILL.md",
    "skills/efficient-continuous-delivery/SKILL.md",
    "wwwroot/index.html",
    "channel.json"
  )){
    if(-not(Test-Path (Join-Path $stage $required))){
      throw "Windows release payload is missing capability material: $required"
    }
  }

  $identityPackage=Join-Path $Dist "Developer.Identity-$Version-$Channel$artifactVariant-$arch.msix"
  Remove-Item $identityPackage -Force -ErrorAction SilentlyContinue
  Run $makeappx @("pack","/o","/nv","/d",$identityStage,"/p",$identityPackage)
  Sign $identityPackage $signtool $SigningCertificateThumbprint $TimestampUri

  $identityDir=Join-Path $stage "Identity"
  New-Item -ItemType Directory -Force -Path $identityDir|Out-Null
  Copy-Item -LiteralPath $identityPackage -Destination (Join-Path $identityDir "Developer.Identity.msix") -Force
  Copy-Item -LiteralPath (Join-Path $Root "desktop/packaging/Register-DeveloperIdentity.ps1") -Destination $identityDir -Force
  Copy-Item -LiteralPath (Join-Path $Root "desktop/packaging/Unregister-DeveloperIdentity.ps1") -Destination $identityDir -Force
  $setupStage=$stage
  Copy-Item -LiteralPath (Join-Path $Root "desktop/packaging/Drain-DeveloperForUpdate.ps1") -Destination $identityDir -Force
  Copy-Item -LiteralPath (Join-Path $Root "desktop/packaging/Activate-DeveloperRelease.ps1") -Destination $identityDir -Force
  Copy-Item -LiteralPath (Join-Path $Root "desktop/packaging/Invoke-DeveloperPersonalBootstrap.ps1") -Destination $identityDir -Force
}

if(-not $setupStage -or -not $identityPackage){
  throw "Windows release did not prepare the commercial Setup payload"
}

if($coreUpdate){
  $update=[ordered]@{
    schema=1; release=$Version; channel=$Channel; mode="existing-instance-core-update"
    source_commit=$commit; source_tree=$tree; source_branch=$branch
    candidate_root=$setupStage; media_root=$UpdateFromMediaRoot
    component_catalog_sha256=(Sha $existingCatalog); ui_surface_sha256=$uiSurfaceSha
  }
  $updatePath=Join-Path $Dist ("Developer-"+$Version+"-"+$Channel+"-update.json")
  [IO.File]::WriteAllText($updatePath,($update|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))
  Write-Host "Signed core update complete: $updatePath"
  if(-not $CreateInstaller){return}
}

$setupTemplate=Get-Content -Raw (Join-Path $Root "desktop/packaging/DeveloperSetup.iss.in")
$setupChannel=Get-Content -Raw (Join-Path $setupStage "channel.json") | ConvertFrom-Json
$stateRoot=[string]$setupChannel.state_root
if([string]::IsNullOrWhiteSpace($stateRoot) -or $stateRoot -match '[\\/]'){
  throw "Windows release channel state_root is invalid for installer provisioning"
}
$appId=switch($Channel){"Preview"{"Developer.Preview"};"V7"{"Developer.V7"};"V8"{"Developer.D8"};default{"Developer"}}
$setupTemplate=$setupTemplate.Replace("__VERSION__",$Version)
$setupTemplate=$setupTemplate.Replace("__FILE_VERSION__",$MsixVersion)
$setupTemplate=$setupTemplate.Replace("__PACKAGE_VERSION__",$MsixVersion)
$setupTemplate=$setupTemplate.Replace("__APP_ID__",$appId)
$setupTemplate=$setupTemplate.Replace("__PACKAGE_NAME__",$packageName)
$setupTemplate=$setupTemplate.Replace("__STATE_ROOT__",$stateRoot)
$setupTemplate=$setupTemplate.Replace("__SETUP_DISPLAY_NAME__",$setupDisplayName)
$setupTemplate=$setupTemplate.Replace("__INSTALL_DIR_NAME__",$installDirName)
$setupTemplate=$setupTemplate.Replace("__OUTPUT_BASE_FILENAME__",$setupOutputBaseName)
$setupTemplate=$setupTemplate.Replace("__MIN_WINDOWS_VERSION_INNO__",$minimumWindowsVersionInno)
$setupTemplate=$setupTemplate.Replace("__PUBLISHER_DISPLAY_NAME__",$PublisherDisplayName.Replace('"','""'))
$setupTemplate=$setupTemplate.Replace("__STAGE__",$setupStage)
$setupTemplate=$setupTemplate.Replace("__OUTPUT_DIR__",$Dist)
$iss=Join-Path $Work "DeveloperSetup.iss"
[IO.File]::WriteAllText($iss,$setupTemplate,[Text.UTF8Encoding]::new($false))

$signCommand=(
  $signtool+
  " sign /fd SHA256 /sha1 "+$SigningCertificateThumbprint+
  " /tr "+$TimestampUri+
  ' /td SHA256 $f'
)
Run $iscc @("--no-ide-signtools",("--signtool=developer="+$signCommand),$iss)

$setup=Join-Path $Dist ($setupOutputBaseName+".exe")
if(-not(Test-Path -LiteralPath $setup -PathType Leaf)){
  throw "Inno Setup did not produce $setupOutputBaseName.exe"
}
Run $signtool @("verify","/pa","/all",$setup)

$release=[ordered]@{
  schema=1
  product="Developer"
  channel=$Channel
  version=$Version
  package_version=$MsixVersion
  package_name=$packageName
  publisher=$Publisher
  source_commit=$commit
  source_tree=$tree
  source_branch=$branch
  ui_surface_sha256=$uiSurfaceSha
  installer=[ordered]@{
    file=[IO.Path]::GetFileName($setup)
    sha256=Sha $setup
    format="inno-setup-exe"
    inno_setup=$InnoSetupVersion
    selectable_install_directory=$true
  }
  identity=[ordered]@{
    file=[IO.Path]::GetFileName($identityPackage)
    package_version=$MsixVersion
    sha256=Sha $identityPackage
    mode="sparse-external-location"
    runtime_behavior="win32App"
  }
  architectures=@($Architectures)
  minimum_windows_version=$minimumWindowsVersion
  windows_target=$WindowsTarget
  runtime=[ordered]@{
    windows_app_sdk=$WindowsAppSdkVersion
    webview2_sdk=$WebView2SdkVersion
  }
  components=[ordered]@{
    delivery="signed-online-marketplace-with-offline-fallback"
    catalog_uri=($ComponentBaseUri.TrimEnd('/')+"/component-catalog.json")
    distribution_base_uri=$ComponentBaseUri
    catalog_signature="ecdsa-p256-sha256-p1363"
    catalog_version=$(if($coreUpdate){$catalog.catalog_version}else{$Version})
    packaging="independent-versioned-tar-gz"
  }
  signed=$true
  certificate_thumbprint=$SigningCertificateThumbprint
}
$releasePath=Join-Path $Dist "Developer-$Version-$Channel$artifactVariant-release.json"
[IO.File]::WriteAllText($releasePath,($release|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))

$mediaRoot=if($WindowsTarget -eq "Windows10") {Join-Path $Dist ("Developer-"+$Version+"-windows10-x64")} else {Join-Path $Dist ("Developer-"+$Version+"-windows-x64")}
Remove-Item -LiteralPath $mediaRoot -Recurse -Force -ErrorAction SilentlyContinue
$mediaComponents=Join-Path $mediaRoot "components"
$mediaArtifacts=Join-Path $mediaRoot "artifacts"
New-Item -ItemType Directory -Force -Path $mediaRoot,$mediaComponents,$mediaArtifacts|Out-Null
Copy-Item -LiteralPath $setup -Destination (Join-Path $mediaRoot "DeveloperSetup.exe") -Force
Copy-Item -LiteralPath (Join-Path $setupStage "component-catalog.json") -Destination (Join-Path $mediaRoot "component-catalog.json") -Force
Copy-Item -LiteralPath $releasePath -Destination (Join-Path $mediaRoot "release.json") -Force

$componentSource=Join-Path $Dist ("components/"+$Channel+"/x64")
if($coreUpdate){$componentSource=Join-Path $UpdateFromMediaRoot "components"}
if(-not(Test-Path -LiteralPath $componentSource -PathType Container)){
  throw "Portable component media source is missing: $componentSource"
}
Get-ChildItem -LiteralPath $componentSource -File |
  Where-Object { $_.Name -ne "artifact-manifest.json" } |
  ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $mediaComponents $_.Name) -Force }
$artifactManifest=if($coreUpdate){Join-Path $UpdateFromMediaRoot "artifacts/manifest.json"}else{Join-Path $componentSource "artifact-manifest.json"}
Copy-Item -LiteralPath $artifactManifest -Destination (Join-Path $mediaArtifacts "manifest.json") -Force

Write-Host "Signed commercial Windows release complete:"
Write-Host "  $setup"
Write-Host "  $identityPackage"
Write-Host "  $releasePath"
Write-Host "  $mediaRoot"

} finally {
  if($releaseMutexAcquired) {
    try { $releaseMutex.ReleaseMutex() } catch [ApplicationException] {}
  }
  $releaseMutex.Dispose()
}


