[CmdletBinding()]
param(
  [Parameter(Mandatory=$true)][string]$Root,
  [Parameter(Mandatory=$true)][string]$Stage,
  [Parameter(Mandatory=$true)][string]$OutputRoot,
  [Parameter(Mandatory=$true)][ValidateSet("Production","Preview","V7","V8")][string]$Channel,
  [Parameter(Mandatory=$true)][ValidateSet("x64","arm64")][string]$Arch,
  [Parameter(Mandatory=$true)][string]$Version,
  [Parameter(Mandatory=$true)][ValidatePattern("^https://")][string]$ComponentBaseUri,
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
    # Avoid PowerShell recursive-copy races on large npm trees. Archive/extract with the
    # pinned tar implementation so directory structure and links are captured consistently.
    $transfer=Join-Path $Work ("copy-"+[Guid]::NewGuid().ToString("N")+".tar")
    try {
      Run $Tar @("-cf",$transfer,"-C",$Source,".")
      Run $Tar @("-xf",$transfer,"-C",$target)
    } finally {
      Remove-Item -LiteralPath $transfer -Force -ErrorAction SilentlyContinue
    }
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
  [object]$SystemProbe,
  [string[]]$Upstream=@()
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
    url=($ComponentBaseUri.TrimEnd('/')+"/"+$file)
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
    publisher="Developer"
    upstream=@($Upstream)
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
Remove-Item -LiteralPath $ComponentOutput -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Work,$ComponentOutput|Out-Null

$node=New-ComponentBundle "node-runtime" "Node runtime" "Shared Windows Node runtime used by Developer-managed JavaScript capabilities." "recommended" @() @("gitnexus","shrimp","lsp","chrome-devtools","terminal") @(
  @{Source=(Join-Path $Stage "runtime/node");Relative="node"}
) @{node="node/node.exe"} $null @("https://nodejs.org/dist/")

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
) @{git="git/cmd/git.exe"} $gitProbe @("https://github.com/git-for-windows/git/releases")

$browser=New-ComponentBundle "browser" "Browser automation" "Official Chrome DevTools MCP runtime attached to a Developer-owned Google Chrome Stable process and dedicated persistent profile." "recommended" @("node-runtime") @("chrome-devtools") @(
  @{Source=(Join-Path $Stage "runtime/node-tools/chrome-devtools");Relative="node-tools"}
) @{
  entry="node-tools/node_modules/chrome-devtools-mcp/build/src/bin/chrome-devtools-mcp.js"
} $null @("https://registry.npmjs.org/chrome-devtools-mcp","https://developer.chrome.com/docs/devtools/")

$gitnexus=New-ComponentBundle "gitnexus" "GitNexus" "Repository graph and code-intelligence provider." "recommended" @("node-runtime","git") @("gitnexus") @(
  @{Source=(Join-Path $Stage "runtime/node-tools/gitnexus");Relative="node-tools"}
) @{entry="node-tools/node_modules/gitnexus/dist/cli/index.js"} $null @("https://registry.npmjs.org/gitnexus")

$shrimp=New-ComponentBundle "shrimp" "Task planner" "Shrimp task-state provider used by Developer planning workflows." "recommended" @("node-runtime") @("shrimp") @(
  @{Source=(Join-Path $Stage "runtime/node-tools/shrimp");Relative="node-tools"}
) @{entry="node-tools/node_modules/mcp-shrimp-task-manager/dist/index.js"} $null @("https://registry.npmjs.org/mcp-shrimp-task-manager")

$lspCore=New-ComponentBundle "lsp-core" "Language intelligence core" "Windows mcpls broker used by installable language packs." "recommended" @() @("lsp") @(
  @{Source=(Join-Path $Stage "runtime/mcpls.exe");Relative="mcpls.exe"}
) @{
  mcpls="mcpls.exe"
} $null @("https://github.com/bug-ops/mcpls/releases")

$lspPython=New-ComponentBundle "lsp-python" "Python language pack" "Pyright language server pack for Python repositories." "recommended" @("lsp-core","node-runtime") @("lsp") @(
  @{Source=(Join-Path $Stage "runtime/node-tools/pyright");Relative="node-tools"}
) @{
  pyright="node-tools/node_modules/pyright/langserver.index.js"
} $null @("https://registry.npmjs.org/pyright")

$lspRust=New-ComponentBundle "lsp-rust" "Rust language pack" "Managed rust-analyzer for clean Windows repositories." "recommended" @("lsp-core") @("lsp") @(
  @{Source=(Join-Path $Stage "runtime/rust-analyzer");Relative="rust-analyzer"}
) @{
  rust_analyzer="rust-analyzer/rust-analyzer.exe"
} $null @("https://static.rust-lang.org/")

$octofs=New-ComponentBundle "octofs" "Host file tools" "Host-native Octofs provider for repository file reads and edits." "core" @() @("octofs") @(
  @{Source=(Join-Path $Stage "runtime/octofs");Relative="octofs"}
) @{exe="octofs/octofs.exe"} $null @("https://github.com/Muvon/octofs/releases")

$terminal=New-ComponentBundle "terminal" "Interactive terminal (PTY)" "Interactive PTY provider with the pinned Windows node-pty runtime." "recommended" @("node-runtime") @("terminal") @(
  @{Source=(Join-Path $Stage "runtime/terminal");Relative="terminal"}
) @{
  entry="terminal/dist/index.js"
} $null @("https://registry.npmjs.org/@mako10k/mcp-shell-server","https://registry.npmjs.org/node-pty")

$remote=New-ComponentBundle "remote-access" "Remote access" "Proxy-aware cloudflared runtime used only when remote access is configured." "optional" @() @("remote-access") @(
  @{Source=(Join-Path $Stage "cloudflared.exe");Relative="cloudflared.exe"}
) @{cloudflared="cloudflared.exe"} $null @("https://github.com/cloudflare/cloudflared")

$catalog=[ordered]@{
  schema=1
  catalog_version=$Version
  core_min=$CoreMin
  core_max_exclusive=$CoreMax
  components=@($node,$git,$browser,$gitnexus,$shrimp,$lspCore,$lspPython,$lspRust,$octofs,$terminal,$remote)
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
$channelDocument | Add-Member -NotePropertyName component_catalog_uri -NotePropertyValue ($ComponentBaseUri.TrimEnd('/')+"/component-catalog.json") -Force
[IO.File]::WriteAllText($channelPath,($channelDocument|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))

# Secondary capability bytes are now component artifacts. The signed core package retains only
# the trust root, baseline catalog, shared UI/Agent/setup helper, secure state and product skills.
Remove-Item -LiteralPath (Join-Path $Stage "runtime") -Recurse -Force
Remove-Item -LiteralPath (Join-Path $Stage "cloudflared.exe") -Force

$portableArtifacts=@(
  $catalog.components | ForEach-Object {
    $asset=$_.assets[0]
    [ordered]@{
      id=$_.id
      version=$_.version
      sha256=$asset.sha256
      relative_path=("components/"+$asset.file)
      package_type=("component/"+$asset.archive)
      provenance=$asset.url
    }
  }
)
$portableManifest=[ordered]@{
  schema=1
  artifacts=$portableArtifacts
}
[IO.File]::WriteAllText(
  (Join-Path $ComponentOutput "artifact-manifest.json"),
  ($portableManifest|ConvertTo-Json -Depth 8),
  [Text.UTF8Encoding]::new($false)
)
[IO.File]::WriteAllText(
  (Join-Path $ComponentOutput "OFFLINE-INSTALL.txt"),
  "Keep this component folder beside DeveloperSetup.exe, or choose its parent folder in Developer when prompted. Developer checks known local artifact paths before downloading; no manual copy into the instance directory is required.",
  [Text.UTF8Encoding]::new($false)
)

$result=[ordered]@{
  kind="component_catalog_build"
  catalog=(Join-Path $Stage "component-catalog.json")
  publish_catalog=$envelope
  public_key=$key
  component_count=$catalog.components.Count
  artifacts=@($catalog.components | ForEach-Object {$_.assets[0].file})
}
$result | ConvertTo-Json -Depth 8
