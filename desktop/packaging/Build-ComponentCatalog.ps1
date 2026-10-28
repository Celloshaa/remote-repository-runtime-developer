[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$Root,
  [Parameter(Mandatory=$true)][string]$Stage,
  [Parameter(Mandatory=$true)][string]$OutputRoot,
  [Parameter(Mandatory=$true)][ValidateSet("Production","Preview","V7")][string]$Channel,
  [Parameter(Mandatory=$true)][ValidateSet("x64","arm64")][string]$Arch,
  [Parameter(Mandatory=$true)][string]$Version,
  [Parameter(Mandatory=$true)][string]$SigningKeyPath,
  [Parameter(Mandatory=$true)][string]$Dotnet,
  [Parameter(Mandatory=$true)][string]$Tar
)

$ErrorActionPreference="Stop"
Set-StrictMode -Version Latest

function Sha([string]$Path) {
  return (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash.ToLowerInvariant()
}

function Run([string]$File,[string[]]$Arguments) {
  & $File @Arguments
  if($LASTEXITCODE -ne 0){throw "$File failed with exit code $LASTEXITCODE"}
}

function Copy-ComponentItem([string]$Source,[string]$DestinationRoot,[string]$Relative) {
  if(-not(Test-Path -LiteralPath $Source)){throw "Component source is missing: $Source"}
  $target=Join-Path $DestinationRoot $Relative
  New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target)|Out-Null
  if((Get-Item -LiteralPath $Source).PSIsContainer) {
    New-Item -ItemType Directory -Force -Path $target|Out-Null
    Copy-Item (Join-Path $Source "*") $target -Recurse -Force
  } else {
    Copy-Item -LiteralPath $Source -Destination $target -Force
  }
}

function New-ComponentBundle(
  [string]$Id,
  [string]$Name,
  [string]$Description,
  [string]$Class,
  [string[]]$Dependencies,
  [string[]]$Providers,
  [hashtable[]]$Mappings,
  [hashtable]$Resources,
  [object]$SystemProbe
) {
  if($Id -notmatch '^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$'){throw "Invalid component id: $Id"}
  $componentRoot=Join-Path $Work "components/$Id"
  Remove-Item -LiteralPath $componentRoot -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $componentRoot|Out-Null
  foreach($mapping in $Mappings) {
    Copy-ComponentItem $mapping.Source $componentRoot $mapping.Relative
  }

  foreach($resource in $Resources.GetEnumerator()) {
    $path=Join-Path $componentRoot $resource.Value
    if(-not(Test-Path -LiteralPath $path -PathType Leaf)){
      throw "Component $Id resource $($resource.Key) is missing at $path"
    }
  }

  $file="$Id-$Version-windows-$Arch.tar.gz"
  $publish=Join-Path $ComponentOutput $file
  Remove-Item -LiteralPath $publish -Force -ErrorAction SilentlyContinue
  Run $Tar @("-czf",$publish,"-C",$componentRoot,".")
  $digest=Sha $publish
  $asset=[ordered]@{
    os="windows"
    arch=$Arch
    file=$file
    sha256=$digest
    signature="catalog:ecdsa-p256-sha256-p1363"
    archive="tar.gz"
    resources=$Resources
  }

  $entry=[ordered]@{
    id=$Id
    name=$Name
    description=$Description
    class=$Class
    version=($Version+"+"+$digest)
    dependencies=@($Dependencies)
    providers=@($Providers)
    core_min=$CoreMin
    core_max_exclusive=$CoreMax
    assets=@($asset)
  }
  if($null -ne $SystemProbe){$entry.system_probe=$SystemProbe}
  return $entry
}

if(-not(Test-Path -LiteralPath $SigningKeyPath -PathType Leaf)){
  throw "Component catalog ECDSA P-256 private key is missing: $SigningKeyPath"
}
if(-not(Test-Path -LiteralPath (Join-Path $Stage "channel.json"))){
  throw "channel.json must exist before component catalog generation"
}

$parts=$Version -split '\.'
if($parts.Count -lt 3 -or $parts[0] -notmatch '^\d+$'){
  throw "Developer release version must be semver-compatible for component catalogs"
}
$major=[int]$parts[0]
$CoreMin="$major.0.0"
$CoreMax="$(1+$major).0.0"

$Work=Join-Path $OutputRoot "_component-work-$Arch"
$ComponentOutput=Join-Path $OutputRoot "components/$Channel/$Arch"
Remove-Item -LiteralPath $Work -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Work,$ComponentOutput|Out-Null

$node=New-ComponentBundle "node-runtime" "Node runtime" "Shared Node runtime used by Developer-managed JavaScript capabilities." "core" @() @("gitnexus","shrimp","lsp","chrome-devtools","terminal") @(
  @{Source=(Join-Path $Stage "runtime/node");Relative="node"},
  @{Source=(Join-Path $Stage "runtime/wsl/x64/node");Relative="wsl/x64/node"}
) @{node="node/node.exe";wsl_node="wsl/x64/node"} $null

$gitProbe=[ordered]@{
  resource="git"
  commands=@("git")
  args=@("--version")
  version_prefix="git version "
  min_version="2.40.0"
  max_version_exclusive="3.0.0"
}
$git=New-ComponentBundle "git" "Git" "Git client used for repository clone, fetch, pull, and product-managed repository operations." "recommended" @() @() @(
  @{Source=(Join-Path $Stage "runtime/git");Relative="git"}
) @{git="git/cmd/git.exe"} $gitProbe

$browser=New-ComponentBundle "browser" "Browser automation" "Windows-host Chrome for Testing and Chrome DevTools MCP runtime." "core" @("node-runtime") @("chrome-devtools") @(
  @{Source=(Join-Path $Stage "runtime/browser");Relative="browser"},
  @{Source=(Join-Path $Stage "runtime/node-tools");Relative="node-tools"}
) @{
  chrome="browser/chrome.exe"
  entry="node-tools/node_modules/chrome-devtools-mcp/build/src/bin/chrome-devtools-mcp.js"
} $null

$gitnexus=New-ComponentBundle "gitnexus" "GitNexus" "Repository graph and code-intelligence provider." "core" @("node-runtime") @("gitnexus") @(
  @{Source=(Join-Path $Stage "runtime/node-tools");Relative="node-tools"}
) @{entry="node-tools/node_modules/gitnexus/dist/cli/index.js"} $null

$shrimp=New-ComponentBundle "shrimp" "Task planner" "Shrimp task-state provider used by Developer planning workflows." "core" @("node-runtime") @("shrimp") @(
  @{Source=(Join-Path $Stage "runtime/node-tools");Relative="node-tools"}
) @{entry="node-tools/node_modules/mcp-shrimp-task-manager/dist/index.js"} $null

$lsp=New-ComponentBundle "lsp" "Language intelligence" "mcpls and Pyright adapters for repository language-server diagnostics." "core" @("node-runtime") @("lsp") @(
  @{Source=(Join-Path $Stage "runtime/mcpls.exe");Relative="mcpls.exe"},
  @{Source=(Join-Path $Stage "runtime/wsl/x64/mcpls");Relative="wsl/x64/mcpls"},
  @{Source=(Join-Path $Stage "runtime/node-tools");Relative="node-tools"}
) @{
  mcpls="mcpls.exe"
  wsl_mcpls="wsl/x64/mcpls"
  pyright="node-tools/node_modules/pyright/langserver.index.js"
} $null

$octofs=New-ComponentBundle "octofs" "Host file tools" "Host-native Octofs provider for repository file reads and edits." "core" @() @("octofs") @(
  @{Source=(Join-Path $Stage "runtime/octofs");Relative="octofs"}
) @{exe="octofs/octofs.exe"} $null

$terminal=New-ComponentBundle "terminal" "Interactive terminal (PTY)" "Interactive PTY provider with pinned node-pty runtimes for Windows and WSL." "core" @("node-runtime") @("terminal") @(
  @{Source=(Join-Path $Stage "runtime/terminal");Relative="terminal"},
  @{Source=(Join-Path $Stage "runtime/wsl/x64/terminal");Relative="wsl/x64/terminal"}
) @{
  entry="terminal/dist/index.js"
  wsl_entry="wsl/x64/terminal/dist/index.js"
} $null

$remote=New-ComponentBundle "remote-access" "Remote access" "Proxy-aware cloudflared runtime used only when remote access is configured." "optional" @() @("remote-access") @(
  @{Source=(Join-Path $Stage "cloudflared.exe");Relative="cloudflared.exe"}
) @{cloudflared="cloudflared.exe"} $null

$catalog=[ordered]@{
  schema=1
  catalog_version=$Version
  core_min=$CoreMin
  core_max_exclusive=$CoreMax
  components=@($node,$git,$browser,$gitnexus,$shrimp,$lsp,$octofs,$terminal,$remote)
}

$payload=Join-Path $Work "component-catalog.payload.json"
$envelope=Join-Path $ComponentOutput "component-catalog.json"
$publicKey=Join-Path $Work "component-catalog-public-key.txt"
[IO.File]::WriteAllText($payload,($catalog|ConvertTo-Json -Depth 14),[Text.UTF8Encoding]::new($false))

$signer=Join-Path $Root "desktop/packaging/ComponentCatalogSigner/ComponentCatalogSigner.csproj"
Run $Dotnet @("run","--project",$signer,"--configuration","Release","--",$payload,$SigningKeyPath,$envelope,$publicKey)

$key=(Get-Content -Raw -LiteralPath $publicKey).Trim()
if($key -notmatch '^[A-Za-z0-9+/]+={0,2}$'){throw "Component catalog public key output is invalid"}

Copy-Item -LiteralPath $envelope -Destination (Join-Path $Stage "component-catalog.json") -Force

$channelPath=Join-Path $Stage "channel.json"
$channelDocument=Get-Content -Raw -LiteralPath $channelPath | ConvertFrom-Json
$channelDocument | Add-Member -NotePropertyName component_catalog_public_key -NotePropertyValue $key -Force
[IO.File]::WriteAllText($channelPath,($channelDocument|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))

# Secondary capability bytes are now component artifacts. The signed core package retains only
# the trust root, baseline catalog, shared UI/Agent/setup helper, secure state and product skills.
Remove-Item -LiteralPath (Join-Path $Stage "runtime") -Recurse -Force
Remove-Item -LiteralPath (Join-Path $Stage "cloudflared.exe") -Force

[IO.File]::WriteAllText((Join-Path $ComponentOutput "OFFLINE-INSTALL.txt"), "Copy the .tar.gz bundles from this folder to the Developer instance components/bundles folder. Then choose Install selected in Developer. The signed catalog shipped with Developer verifies each bundle before activation. No HTTP component server or update service is used.", [Text.UTF8Encoding]::new($false))

$result=[ordered]@{
  kind="component_catalog_build"
  catalog=(Join-Path $Stage "component-catalog.json")
  publish_catalog=$envelope
  public_key=$key
  component_count=$catalog.components.Count
  artifacts=@($catalog.components | ForEach-Object {$_.assets[0].file})
}
$result | ConvertTo-Json -Depth 8
