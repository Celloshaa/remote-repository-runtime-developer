[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$ConfigDirectory,
    [Parameter(Mandatory=$true)][string]$MediaRoot,
    [Parameter(Mandatory=$true)][string]$RunnerExecutable
)
$ErrorActionPreference = 'Stop'
$install = Get-Content (Join-Path $ConfigDirectory 'install.json') -Raw | ConvertFrom-Json
$base = 'http://' + $install.listen + '/r/' + $install.slug
$onboarding = Invoke-RestMethod "$base/onboarding"
if (-not $onboarding.requirements.workspace_ready) {
    # A target-local default works regardless of the USB or source machine drive.
    $root = Join-Path $env:USERPROFILE 'Developer\Repositories'
    New-Item -ItemType Directory -Path $root -Force | Out-Null
    $body = @{repository_root=$root} | ConvertTo-Json
    Invoke-RestMethod "$base/projects" -Method Put -ContentType 'application/json' -Body $body | Out-Null
}

$snapshot = Invoke-RestMethod "$base/components"
$signedCatalog = Get-Content (Join-Path $MediaRoot 'component-catalog.json') -Raw | ConvertFrom-Json
$catalog = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($signedCatalog.payload)) | ConvertFrom-Json
$manifest = Get-Content (Join-Path $MediaRoot 'artifacts/manifest.json') -Raw | ConvertFrom-Json
$needed = @($snapshot.components | Where-Object { $_.class -in @('core','baseline') -or $_.id -eq 'remote-access' })
foreach ($component in $needed) {
    if ($component.installed_version -and -not $component.update_available) { continue }
    if ($component.status -eq 'provided_by_system') { continue }
    $definition = @($catalog.components | Where-Object id -eq $component.id)[0]
    $asset = @($definition.assets | Where-Object { $_.os -eq 'windows' -and $_.arch -eq 'x64' })[0]
    $artifact = @($manifest.artifacts | Where-Object { $_.id -eq $component.id -and $_.sha256 -eq $asset.sha256 })[0]
    if (-not $artifact) { throw "Required local component missing from USB: $($component.id)" }
    $path = Join-Path $MediaRoot $artifact.relative_path
    if (-not (Test-Path -LiteralPath $path -PathType Leaf) -or (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $asset.sha256) {
        throw "Required USB component failed verification: $($component.id)"
    }
}
$requests = @(@{action='install-baseline'}) + @($needed | Where-Object { $_.class -eq 'core' -or $_.id -eq 'remote-access' } | ForEach-Object { @{action='install';id=$_.id} })
foreach ($request in $requests) {
    $mutation = Invoke-RestMethod "$base/components" -Method Put -ContentType 'application/json' -Body ($request | ConvertTo-Json)
    if ($mutation.downloaded -ne 0) { throw 'Personal setup unexpectedly downloaded a component instead of reusing USB media.' }
    Write-Host "Components: $($request.action), reused=$($mutation.reused), downloaded=$($mutation.downloaded)."
}
& $RunnerExecutable windows-control --config-dir $ConfigDirectory reconnect-tunnel | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Could not start the dedicated Runner Tunnel.' }
$completed = Invoke-RestMethod "$base/onboarding" -Method Put -ContentType 'application/json' -Body '{"complete_step":"review","completed":true}'
if (-not $completed.completed) { throw 'Canonical target onboarding did not complete.' }
Write-Host 'Target-local workspace and offline components are ready; canonical onboarding completed.'
