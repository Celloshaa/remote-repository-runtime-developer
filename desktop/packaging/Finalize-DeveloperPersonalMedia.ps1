[CmdletBinding()]
param(
 [Parameter(Mandatory=$true)][string]$MediaRoot,
 [string]$SigningCertificateThumbprint,
 [string]$SignToolPath,
 [string]$InnoCompilerPath
)
$ErrorActionPreference='Stop'
$releasePath=Join-Path $MediaRoot 'release.json'
if(-not(Test-Path -LiteralPath $releasePath -PathType Leaf)){throw 'Canonical media release.json is missing.'}
$release=Get-Content -LiteralPath $releasePath -Raw|ConvertFrom-Json
$productVersion=[string]$release.version
$packageVersion=[string]$release.package_version
if($productVersion -notmatch '^\d+(?:\.\d+){2,3}$' -or $packageVersion -notmatch '^\d+(?:\.\d+){3}$'){throw 'Canonical product/package version metadata is invalid.'}
if(-not $SigningCertificateThumbprint){$SigningCertificateThumbprint=[string]$release.certificate_thumbprint}
if(-not $SignToolPath){$SignToolPath=(Get-Command signtool.exe -ErrorAction Stop).Source}
if(-not $InnoCompilerPath){$InnoCompilerPath=(Get-Command ISCC.exe -ErrorAction Stop).Source}
Add-Type -AssemblyName System.Security
$config=Join-Path $env:LOCALAPPDATA 'DeveloperD8/instance'
$vault=Get-Content (Join-Path $config 'vault.json') -Raw | ConvertFrom-Json
$ai=Get-Content (Join-Path $config 'workers-ai.json') -Raw | ConvertFrom-Json
$seed=[ordered]@{schema=3;release=$productVersion}
foreach($entry in @(
    @{field='cloudflare_api_b64';path=(Join-Path $config 'cloudflare-api.dpapi')},
    @{field='cloudflare_owner_b64';path=(@($vault|Where-Object id -eq 'cloudflare.owner')[0].source_path)},
    @{field='github_token_b64';path=(@($vault|Where-Object id -eq 'github.owner')[0].source_path)}
)) {
    $plain=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($entry.path),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    try {$seed[$entry.field]=[Convert]::ToBase64String($plain)} finally {[Array]::Clear($plain,0,$plain.Length)}
}
$accounts=@()
foreach($account in (@($ai.primary)+@($ai.backups))) {
    if([string]$account.account_id -cnotmatch '^[a-fA-F0-9]{32}$'){throw 'Cloudflare account ID is missing or invalid.'}
    $credential=@($vault|Where-Object id -eq $account.credential_id)
    if($credential.Count -ne 1){throw 'Cloudflare account credential is missing from the current Vault.'}
    $plain=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($credential[0].source_path),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    try {
        if(-not $plain.Length){throw 'Cloudflare account token is empty.'}
        $accounts+=@{account_id=$account.account_id;credential_id=$account.credential_id;token_b64=[Convert]::ToBase64String($plain)}
    } finally {[Array]::Clear($plain,0,$plain.Length)}
}
if($accounts.Count -lt 2){throw 'Both configured Cloudflare accounts are required for this personal media.'}
$seed.workers_ai=@{schema=3;state=$ai.state;primary=$ai.primary;backups=@($ai.backups)}
$seed.cloudflare_accounts=$accounts
$network=(Get-Content (Join-Path $config 'instance-settings.json') -Raw|ConvertFrom-Json).network
$seed.network=$network
[IO.File]::WriteAllText((Join-Path $MediaRoot 'personal-bootstrap.json'),($seed|ConvertTo-Json -Depth 10),[Text.UTF8Encoding]::new($false))
New-Item -ItemType Directory -Path (Join-Path $MediaRoot 'bootstrap') -Force | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'Seed-DeveloperPersonalCredentials.ps1') (Join-Path $MediaRoot 'bootstrap/Seed-DeveloperPersonalCredentials.ps1') -Force
foreach($script in @('Invoke-DeveloperPersonalBootstrap.ps1','Complete-DeveloperPersonalSetup.ps1')){Copy-Item (Join-Path $PSScriptRoot $script) (Join-Path $MediaRoot ('bootstrap/'+$script)) -Force}
Copy-Item (Join-Path $PSScriptRoot 'Install-DeveloperPersonal.ps1') (Join-Path $MediaRoot 'Install.ps1') -Force
$core=Join-Path $MediaRoot 'DeveloperCoreSetup.exe'
if(-not(Test-Path $core)){Move-Item (Join-Path $MediaRoot 'DeveloperSetup.exe') $core}
if((Get-AuthenticodeSignature $core).Status -ne 'Valid'){throw 'The reused core installer signature is invalid.'}
$work=Join-Path (Resolve-Path (Join-Path $PSScriptRoot '../..')).ProviderPath ('target/personal-launcher-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work|Out-Null
$template=@'
[Setup]
AppId=Developer.Personal.Win10.Bootstrap
AppName=Developer __PRODUCT_VERSION__ Personal Installer
AppVersion=__PRODUCT_VERSION__
VersionInfoVersion=__PACKAGE_VERSION__
CreateAppDir=no
Uninstallable=no
PrivilegesRequired=lowest
MinVersion=10.0.19041
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
OutputDir=__OUTPUT__
OutputBaseFilename=DeveloperSetup
SignTool=developer
DisableWelcomePage=no
WizardStyle=modern
[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
  Media: String;
begin
  if CurStep <> ssPostInstall then exit;
  Media := ExtractFilePath(ExpandConstant('{srcexe}'));
  if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -ExecutionPolicy Bypass -File "' + Media + 'Install.ps1"',
    Media, SW_SHOWNORMAL, ewWaitUntilTerminated, ResultCode) then
    RaiseException('Could not start personal credential/setup flow: ' + SysErrorMessage(ResultCode));
  if ResultCode <> 0 then
    RaiseException('Personal installation failed. Details: %TEMP%\Developer-__PRODUCT_VERSION__-personal-install.log');
end;
'@
$iss=Join-Path $work 'Personal.iss'
$resolvedTemplate=$template.Replace('__PRODUCT_VERSION__',$productVersion).Replace('__PACKAGE_VERSION__',$packageVersion).Replace('__OUTPUT__',$MediaRoot)
[IO.File]::WriteAllText($iss,$resolvedTemplate,[Text.UTF8Encoding]::new($false))
$sig=$SignToolPath
& $InnoCompilerPath '--no-ide-signtools' ('--signtool=developer='+$sig+' sign /fd SHA256 /sha1 '+$SigningCertificateThumbprint+' /tr http://timestamp.digicert.com /td SHA256 $f') $iss > (Join-Path $work 'build.log')
if($LASTEXITCODE -ne 0){throw "Personal launcher build failed: $work/build.log"}
if((Get-AuthenticodeSignature (Join-Path $MediaRoot 'DeveloperSetup.exe')).Status -ne 'Valid'){throw 'Personal launcher signature invalid.'}

$release.installer.sha256=(Get-FileHash (Join-Path $MediaRoot 'DeveloperSetup.exe')).Hash.ToLowerInvariant()
$release|Add-Member -Force personal_installer_revision 2
$release|Add-Member -Force core_installer @{file='DeveloperCoreSetup.exe';sha256=(Get-FileHash $core).Hash.ToLowerInvariant();reused=$true}
if(-not $release.PSObject.Properties['personal_bootstrap']){$release|Add-Member personal_bootstrap ([pscustomobject]@{schema=3})}
$release.personal_bootstrap.schema=3
$release.personal_bootstrap|Add-Member -Force cloudflare_account_count $accounts.Count
[IO.File]::WriteAllText((Join-Path $MediaRoot 'release.json'),($release|ConvertTo-Json -Depth 15),[Text.UTF8Encoding]::new($false))
$readme="Developer $productVersion Win10 personal USB installer - revision 2`r`nRun DeveloperSetup.exe or Install.cmd. Keep this whole folder together.`r`nBoth Cloudflare account IDs/tokens and GitHub credentials are seeded with target-user DPAPI protection.`r`nNo host Runner/Tunnel identity is copied. The target Windows username is normalized to lowercase and must be unique and DNS-safe.`r`nDefault repository folder: %USERPROFILE%\Developer\Repositories. No repositories are registered automatically.`r`nIf setup fails, see %TEMP%\Developer-$productVersion-personal-install.log.`r`nPersonal media contains credentials; keep it private.`r`n"
[IO.File]::WriteAllText((Join-Path $MediaRoot 'README.txt'),$readme,[Text.UTF8Encoding]::new($false))
Write-Output "Personal EXE entry point signed; Cloudflare accounts=$($accounts.Count); verified core installer reused."
