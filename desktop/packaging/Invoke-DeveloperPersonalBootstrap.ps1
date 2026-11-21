[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$CandidateRoot,
    [Parameter(Mandatory=$true)][string]$ConfigDirectory,
    [Parameter(Mandatory=$true)][string]$MediaRoot
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Security
$setup = Join-Path $CandidateRoot 'repository-setup.exe'
$username = [Environment]::UserName
if ($username -cnotmatch '^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$') {
    throw 'The exact Windows username must be a lowercase DNS-safe Runner name. Developer will not alias, hash or suffix it.'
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
