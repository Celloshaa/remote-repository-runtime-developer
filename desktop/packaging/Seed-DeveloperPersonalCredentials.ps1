[CmdletBinding()]
param([Parameter(Mandatory=$true)][string]$MediaRoot,[Parameter(Mandatory=$true)][string]$ConfigDirectory)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$bundle=$MediaRoot
$releasePath = Join-Path $bundle 'release.json'
if (-not (Test-Path -LiteralPath $releasePath -PathType Leaf)) {
    throw 'Canonical media release.json is missing.'
}
$release = Get-Content -LiteralPath $releasePath -Raw | ConvertFrom-Json
$releaseVersion = [string]$release.version
$packageVersion = [string]$release.package_version
if ($releaseVersion -notmatch '^\d+(?:\.\d+){2,3}$' -or $packageVersion -notmatch '^\d+(?:\.\d+){3}$') {
    throw 'Canonical product/package version metadata is invalid.'
}
$seedPath = Join-Path $bundle 'personal-bootstrap.json'
if (-not (Test-Path -LiteralPath $seedPath -PathType Leaf)) {
    throw 'Personal Developer credential bootstrap is missing from this Win10 media.'
}
$seed = Get-Content -LiteralPath $seedPath -Raw | ConvertFrom-Json
$seedRelease = [string]$seed.release
if ($seed.schema -ne 3 -or $seedRelease -cne $releaseVersion) {
    throw 'Personal Developer credential bootstrap metadata does not match release.json.'
}
$allowedSeedFields = @('schema','release','cloudflare_api_b64','cloudflare_owner_b64','github_token_b64','workers_ai','cloudflare_accounts','network')
if (@($seed.PSObject.Properties.Name | Where-Object { $_ -notin $allowedSeedFields }).Count) {
    throw 'Personal media must contain shared credentials only, never host identity or tunnel state.'
}
Add-Type -AssemblyName System.Security
$configDir = $ConfigDirectory
$settingsPath=Join-Path $configDir 'instance-settings.json'
if(-not(Test-Path -LiteralPath $settingsPath) -and $seed.PSObject.Properties['network']) {
    New-Item -ItemType Directory -Force -Path $configDir | Out-Null
    [IO.File]::WriteAllText($settingsPath,(@{network=$seed.network}|ConvertTo-Json -Depth 10),[Text.UTF8Encoding]::new($false))
}
$credentialsDir = Join-Path $configDir 'credentials'
New-Item -ItemType Directory -Force -Path $configDir, $credentialsDir | Out-Null

function Get-SeedText([string]$PropertyName) {
    $encoded = [string]$seed.$PropertyName
    if ([string]::IsNullOrWhiteSpace($encoded)) { throw "Personal bootstrap field is missing: $PropertyName" }
    $bytes = [Convert]::FromBase64String($encoded)
    try {
        $value = [Text.Encoding]::UTF8.GetString($bytes).Trim()
        if ([string]::IsNullOrWhiteSpace($value)) { throw "Personal bootstrap field is empty: $PropertyName" }
        return $value
    } finally {
        [Array]::Clear($bytes, 0, $bytes.Length)
    }
}

function Write-UserProtectedText([string]$Path, [string]$Value) {
    $plain = [Text.Encoding]::UTF8.GetBytes($Value)
    try {
        $protected = [Security.Cryptography.ProtectedData]::Protect(
            $plain,
            $null,
            [Security.Cryptography.DataProtectionScope]::CurrentUser
        )
        try {
            [IO.File]::WriteAllBytes($Path, $protected)
        } finally {
            [Array]::Clear($protected, 0, $protected.Length)
        }
    } finally {
        [Array]::Clear($plain, 0, $plain.Length)
    }
}

$cloudflareApi = Get-SeedText 'cloudflare_api_b64'
$cloudflareOwner = Get-SeedText 'cloudflare_owner_b64'
$githubToken = Get-SeedText 'github_token_b64'
Write-UserProtectedText (Join-Path $configDir 'cloudflare-api.dpapi') $cloudflareApi
$cloudflareOwnerPath = Join-Path $credentialsDir 'cloudflare.owner.dpapi'
$githubOwnerPath = Join-Path $credentialsDir 'github.owner.dpapi'
Write-UserProtectedText $cloudflareOwnerPath $cloudflareOwner
Write-UserProtectedText $githubOwnerPath $githubToken
$vaultPath = Join-Path $configDir 'vault.json'
$vaultEntries = New-Object System.Collections.Generic.List[object]
function Add-VaultMetadataEntries($Candidate) {
    foreach ($entry in @($Candidate)) {
        if ($null -eq $entry) { continue }
        if ($entry.PSObject.Properties['id']) {
            $vaultEntries.Add($entry)
            continue
        }
        if ($entry.PSObject.Properties['value']) {
            foreach ($nested in @($entry.value)) {
                if ($nested -and $nested.PSObject.Properties['id']) {
                    $vaultEntries.Add($nested)
                }
            }
        }
    }
}
if (Test-Path -LiteralPath $vaultPath -PathType Leaf) {
    Add-VaultMetadataEntries (Get-Content -LiteralPath $vaultPath -Raw | ConvertFrom-Json)
}
$canonicalVault = New-Object System.Collections.Generic.List[object]
foreach ($entry in $vaultEntries) {
    if ([string]$entry.id -notin (@('cloudflare.owner', 'github.owner') + @($seed.cloudflare_accounts | ForEach-Object { $_.credential_id }))) {
        $canonicalVault.Add([pscustomobject]@{
            id = [string]$entry.id
            provider = [string]$entry.provider
            label = [string]$entry.label
            source_path = [string]$entry.source_path
        })
    }
}
$canonicalVault.Add([pscustomobject]@{
    id = 'cloudflare.owner'
    provider = 'cloudflare'
    label = 'Cloudflare main API token'
    source_path = $cloudflareOwnerPath
})
$canonicalVault.Add([pscustomobject]@{
    id = 'github.owner'
    provider = 'github'
    label = 'Developer GitHub token'
    source_path = $githubOwnerPath
})
foreach ($account in $seed.cloudflare_accounts) {
    if ([string]$account.account_id -cnotmatch '^[a-fA-F0-9]{32}$' -or [string]$account.credential_id -notmatch '^(cloudflare[.]owner|workers_ai[.]backup(?:[.][0-9]+)?)$') {
        throw 'Invalid portable Cloudflare account metadata.'
    }
    $bytes = [Convert]::FromBase64String([string]$account.token_b64)
    try { $token = [Text.Encoding]::UTF8.GetString($bytes).Trim() }
    finally { [Array]::Clear($bytes, 0, $bytes.Length) }
    if ([string]::IsNullOrWhiteSpace($token)) { throw 'Portable Cloudflare account token is empty.' }
    $path = Join-Path $credentialsDir ($account.credential_id + '.dpapi')
    Write-UserProtectedText $path $token
    if ($account.credential_id -ne 'cloudflare.owner') {
        $canonicalVault.Add([pscustomobject]@{id=$account.credential_id;provider='cloudflare';label='Cloudflare backup API token';source_path=$path})
    } elseif ($token -cne $cloudflareOwner) { throw 'Cloudflare primary Vault token disagrees with account metadata.' }
}
[IO.File]::WriteAllText((Join-Path $configDir 'workers-ai.json'), ($seed.workers_ai | ConvertTo-Json -Depth 8), [Text.UTF8Encoding]::new($false))
$vaultJson = ConvertTo-Json -InputObject ([object[]]$canonicalVault.ToArray()) -Depth 8
[IO.File]::WriteAllText(
    $vaultPath,
    $vaultJson,
    [Text.UTF8Encoding]::new($false)
)

[pscustomobject]@{cloudflare_accounts=@($seed.cloudflare_accounts).Count;github_configured=(Test-Path $githubOwnerPath)}
