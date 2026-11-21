[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$CandidateRoot,
    [Parameter(Mandatory=$true)][string]$ConfigDirectory,
    [Parameter(Mandatory=$true)][string]$MediaRoot,
    [switch]$ConfigureProxyOnly
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Security

function Set-DeveloperProcessProxy([string]$ConfigDirectory) {
    $script:DeveloperWebProxy = @{}
    $settingsPath = Join-Path $ConfigDirectory 'instance-settings.json'
    if (-not (Test-Path -LiteralPath $settingsPath)) { return }
    $settings = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
    if (-not $settings.PSObject.Properties['network']) { return }
    $network = $settings.network
    if ($network.mode -eq 'system') { return }
    foreach ($name in @('HTTP_PROXY','HTTPS_PROXY','ALL_PROXY','NO_PROXY','TUNNEL_EDGE_PROXY')) {
        [Environment]::SetEnvironmentVariable($name, $null, 'Process')
    }
    if ($network.mode -eq 'direct') {
        $env:NO_PROXY = '*'
        [Net.WebRequest]::DefaultWebProxy = $null
        return
    }
    if ($network.mode -ne 'manual') { throw 'Invalid saved Developer proxy mode.' }
    $manual = $network.manual
    $uri = [UriBuilder]::new([string]$manual.scheme,[string]$manual.host,[int]$manual.port)
    $proxy = [Net.WebProxy]::new($uri.Uri, $true)
    if ($manual.PSObject.Properties['username'] -and $manual.username) {
        $vault = Get-Content (Join-Path $ConfigDirectory 'vault.json') -Raw | ConvertFrom-Json
        $entry = @($vault | Where-Object id -eq 'network.proxy.password')
        if ($entry.Count -ne 1) { throw 'Saved proxy credential is missing from Developer Vault.' }
        $plain = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($entry[0].source_path),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
        try {
            $password = [Text.Encoding]::UTF8.GetString($plain)
            $proxy.Credentials = [Net.NetworkCredential]::new([string]$manual.username,$password)
            $uri.UserName = [string]$manual.username
            $uri.Password = $password
        } finally { [Array]::Clear($plain,0,$plain.Length); $password=$null }
        $script:DeveloperWebProxy.ProxyCredential = $proxy.Credentials
    }
    [Net.WebRequest]::DefaultWebProxy = $proxy
    $script:DeveloperWebProxy.Proxy = $proxy.Address
    foreach ($name in @('HTTP_PROXY','HTTPS_PROXY','ALL_PROXY')) {
        [Environment]::SetEnvironmentVariable($name,$uri.Uri.AbsoluteUri.TrimEnd('/'),'Process')
    }
    $env:NO_PROXY = (@('localhost','127.0.0.1','::1') + @($manual.bypass) | Select-Object -Unique) -join ','
}

Set-DeveloperProcessProxy $ConfigDirectory
if ($ConfigureProxyOnly) { return }
$setup = Join-Path $CandidateRoot 'repository-setup.exe'
$username = [Environment]::UserName.ToLowerInvariant()
$env:USERNAME = $username
if ($username -cnotmatch '^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$') {
    throw 'The Windows username must be DNS-safe after case normalization.'
}

function Read-ProtectedText([string]$Path) {
    $plain = [Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($Path), $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)
    try { return [Text.Encoding]::UTF8.GetString($plain).Trim() }
    finally { [Array]::Clear($plain, 0, $plain.Length) }
}

function Write-ProtectedText([string]$Path, [string]$Value) {
    $plain = [Text.Encoding]::UTF8.GetBytes($Value)
    try {
        $protected = [Security.Cryptography.ProtectedData]::Protect($plain, $null, [Security.Cryptography.DataProtectionScope]::CurrentUser)
        try { [IO.File]::WriteAllBytes($Path, $protected) }
        finally { [Array]::Clear($protected, 0, $protected.Length) }
    } finally { [Array]::Clear($plain, 0, $plain.Length) }
}

function Invoke-Onboarding($Request) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $setup
    $start.Arguments = 'desktop-onboarding --config-dir "' + $ConfigDirectory + '"'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($start)
    $stdout = $process.StandardOutput.ReadToEndAsync()
    $stderr = $process.StandardError.ReadToEndAsync()
    try {
        $process.StandardInput.Write(($Request | ConvertTo-Json -Depth 10 -Compress))
        $process.StandardInput.Close()
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) {
            # Provider diagnostics contain no request credentials; never print stdout,
            # which carries the newly provisioned tunnel token.
            throw ('Canonical Developer onboarding failed: ' + $stderr.Result.Trim())
        }
        return ($stdout.Result | ConvertFrom-Json)
    } finally { $process.Dispose() }
}

# An upgrade must retain its live identity and startup authority until activation
# prepares the replacement generation. Provisioning here is for a fresh target.
$existingInstall = Join-Path $ConfigDirectory 'install.json'
if ((Test-Path -LiteralPath $existingInstall) -and
    (Test-Path -LiteralPath (Join-Path $ConfigDirectory 'startup.json')) -and
    (Test-Path -LiteralPath (Join-Path $ConfigDirectory 'tunnel-token.dpapi'))) {
    $existing = Get-Content -LiteralPath $existingInstall -Raw | ConvertFrom-Json
    if ([string]$existing.slug -ceq $username -and -not [string]::IsNullOrWhiteSpace([string]$existing.tunnel_id)) {
        Write-Host 'Existing target Runner and tunnel retained; activation owns the startup cutover.'
        return
    }
}

# Identity and listener are target-local facts. Never import a source install.json.
& $setup desktop-bootstrap --config-dir $ConfigDirectory --install-root $CandidateRoot --media-root $MediaRoot
if ($LASTEXITCODE -ne 0) { throw 'Target-local Developer desktop-bootstrap failed.' }
$local = Get-Content (Join-Path $ConfigDirectory 'install.json') -Raw | ConvertFrom-Json
foreach ($field in @('instance','slug','lease_owner')) {
    if ([string]$local.$field -cne $username) { throw "Target-local identity mismatch: $field" }
}
$api = Read-ProtectedText (Join-Path $ConfigDirectory 'cloudflare-api.dpapi')
try {
    $accounts = Invoke-Onboarding @{action='accounts';api_token=$api}
    $selected = $null
    foreach ($account in $accounts.accounts) {
        $discovery = Invoke-Onboarding @{action='discover';credentials=@{account_id=$account.id;api_token=$api}}
        $zone = @($discovery.zones | Where-Object { $_.name -ceq '7x0.ir' })
        if ($zone.Count -eq 1) { $selected = @{account_id=$account.id;zone_id=$zone[0].id}; break }
    }
    if ($null -eq $selected) { throw 'The shared credential does not expose the canonical 7x0.ir Cloudflare zone.' }
    $result = Invoke-Onboarding @{
        action='provision'
        credentials=@{account_id=$selected.account_id;api_token=$api}
        zone_id=$selected.zone_id
    }
    if ($result.kind -ne 'provisioned' -or -not $result.previous_resources_preserved) {
        throw 'Canonical onboarding did not confirm provisioning with existing resources preserved.'
    }
    foreach ($field in @('instance','slug','lease_owner')) {
        if ([string]$result.install.$field -cne $username) { throw "Provisioned identity mismatch: $field" }
    }
    if ($result.install.worker_script -cne 'developer' -or
        $result.install.public_origin -cne 'https://developer.7x0.ir' -or
        $result.install.runner_origin -cne "https://runner-$username.7x0.ir" -or
        $result.install.tunnel_name -cne $username -or
        [string]::IsNullOrWhiteSpace($result.install.tunnel_id) -or
        [string]::IsNullOrWhiteSpace($result.tunnel_token)) {
        throw 'Provisioned Runner transport does not match the canonical dedicated-Tunnel architecture.'
    }
    Write-ProtectedText (Join-Path $ConfigDirectory 'tunnel-token.dpapi') $result.tunnel_token
    $temporary = Join-Path $ConfigDirectory ('.install-provision-' + [Guid]::NewGuid().ToString('N') + '.tmp')
    [IO.File]::WriteAllText($temporary, ($result.install | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    [IO.File]::Replace($temporary, (Join-Path $ConfigDirectory 'install.json'), [NullString]::Value)
    $result.tunnel_token = $null
    Write-Host "Developer provisioned dedicated Runner '$username' on the shared developer Worker."
} finally { $api = $null }
