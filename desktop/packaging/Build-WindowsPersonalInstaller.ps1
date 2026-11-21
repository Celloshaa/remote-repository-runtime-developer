[CmdletBinding()]
param(
    [string]$PayloadRoot = 'D:/DeveloperBuild/windows-release/p3b-v7-r28-win10/package-x64'
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../..')).ProviderPath
$final=Join-Path $repo 'dist/windows/Developer-2.4.11-WIN10-USB-FINAL'
$identity=[Guid]::NewGuid().ToString('N')
$work=Join-Path $repo ('target/win10-personal-'+$identity)
$stage=Join-Path $work 'payload'
$output=Join-Path $repo ('dist/windows/.Developer-2.4.11-WIN10-USB-FINAL-'+$identity)
New-Item -ItemType Directory -Path $work|Out-Null
Copy-Item -LiteralPath $PayloadRoot -Destination $stage -Recurse
Copy-Item -LiteralPath $final -Destination $output -Recurse
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Invoke-DeveloperPersonalBootstrap.ps1') -Destination (Join-Path $stage 'Identity/Invoke-DeveloperPersonalBootstrap.ps1')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Drain-DeveloperForUpdate.ps1') -Destination (Join-Path $stage 'Identity/Drain-DeveloperForUpdate.ps1') -Force
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Install-DeveloperPersonal.ps1') -Destination (Join-Path $output 'Install.ps1')
New-Item -ItemType Directory -Path (Join-Path $output 'bootstrap') -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Complete-DeveloperPersonalSetup.ps1') -Destination (Join-Path $output 'bootstrap/Complete-DeveloperPersonalSetup.ps1') -Force
$core=@{}
foreach($file in @('Developer.exe','repository-runner.exe','repository-setup.exe','Identity/Developer.Identity.msix')) {
    $core[$file]=(Get-FileHash (Join-Path $PayloadRoot $file) -Algorithm SHA256).Hash.ToLowerInvariant()
    if((Get-AuthenticodeSignature (Join-Path $stage $file)).Status -ne 'Valid'){throw "Invalid verified payload signature: $file"}
    if((Get-FileHash (Join-Path $stage $file) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $core[$file]){throw "Payload changed: $file"}
}

# Win10 requires this capability for the existing sparse win32App identity.
# Re-sign only the identity; the verified r28 executables remain unchanged.
$sdk='D:/DeveloperBuild/windows-sdk-buildtools/10.0.28000.2705/package/bin/10.0.28000.0/x64'
$identityVersion='9.0.13.29'
$identitySourceSha=$core['Identity/Developer.Identity.msix']
$core.Remove('Identity/Developer.Identity.msix')
$identityStage=Join-Path $work 'identity'
New-Item -ItemType Directory -Path $identityStage|Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive=[IO.Compression.ZipFile]::OpenRead((Join-Path $stage 'Identity/Developer.Identity.msix'))
try {
    $reader=[IO.StreamReader]::new($archive.GetEntry('AppxManifest.xml').Open())
    try {$manifest=$reader.ReadToEnd()} finally {$reader.Dispose()}
} finally {$archive.Dispose()}
$manifest=$manifest.Replace('Version="9.0.13.28"',('Version="'+$identityVersion+'"'))
$manifest=$manifest.Replace('<rescap:Capability Name="runFullTrust" />','<rescap:Capability Name="runFullTrust" /><rescap:Capability Name="unvirtualizedResources" />')
[IO.File]::WriteAllText((Join-Path $identityStage 'AppxManifest.xml'),$manifest,[Text.UTF8Encoding]::new($false))
$identityPackage=Join-Path $work 'Developer.Identity.msix'
& (Join-Path $sdk 'makeappx.exe') pack /d $identityStage /p $identityPackage /nv /o > (Join-Path $work 'identity-pack.log')
if($LASTEXITCODE){throw 'Win10 sparse identity packaging failed'}
& (Join-Path $sdk 'signtool.exe') sign /fd SHA256 /sha1 ECB51654AC97D9CD02DC636ECC922320065A8B66 /tr http://timestamp.digicert.com /td SHA256 $identityPackage > (Join-Path $work 'identity-sign.log')
if($LASTEXITCODE -or (Get-AuthenticodeSignature $identityPackage).Status -ne 'Valid'){throw 'Win10 sparse identity signature failed'}
Copy-Item -LiteralPath $identityPackage -Destination (Join-Path $stage 'Identity/Developer.Identity.msix') -Force
Copy-Item -LiteralPath $identityPackage -Destination (Join-Path $output 'Developer.Identity-2.4.11-V8-WIN10-x64.msix') -Force

# Only these shared credentials are portable. No machine identity or tunnel secret
# is exported, including indirectly through a host install.json.
Add-Type -AssemblyName System.Security
$instance=Join-Path $env:LOCALAPPDATA 'DeveloperD8/instance'
$vault=Get-Content (Join-Path $instance 'vault.json') -Raw|ConvertFrom-Json
$seed=[ordered]@{schema=2;release='2.4.11'}
foreach($entry in @(
    @{field='cloudflare_api_b64';path=(Join-Path $instance 'cloudflare-api.dpapi')},
    @{field='cloudflare_owner_b64';path=(@($vault|Where-Object id -eq 'cloudflare.owner')[0].source_path)},
    @{field='github_token_b64';path=(@($vault|Where-Object id -eq 'github.owner')[0].source_path)}
)) {
    $plain=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($entry.path),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser)
    try {$seed[$entry.field]=[Convert]::ToBase64String($plain)}finally{[Array]::Clear($plain,0,$plain.Length)}
}
[IO.File]::WriteAllText((Join-Path $output 'personal-bootstrap.json'),($seed|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
$seed=$null
$template=Get-Content (Join-Path $PSScriptRoot 'DeveloperSetup.iss.in') -Raw
$tokens=@{'__VERSION__'='2.4.11';'__FILE_VERSION__'=$identityVersion;'__PACKAGE_VERSION__'=$identityVersion;'__APP_ID__'='Developer.D8';'__PACKAGE_NAME__'='Developer.D8';'__STATE_ROOT__'='DeveloperD8';'__SETUP_DISPLAY_NAME__'='Developer D8';'__INSTALL_DIR_NAME__'='Developer D8';'__OUTPUT_BASE_FILENAME__'='DeveloperSetup';'__PUBLISHER_DISPLAY_NAME__'='Developer';'__STAGE__'=$stage;'__OUTPUT_DIR__'=$output;'__MIN_WINDOWS_VERSION_INNO__'='10.0.19041'}
foreach($token in $tokens.Keys){$template=$template.Replace($token,$tokens[$token])}
$extra='Source: "D:/DeveloperBuild/chrome-for-testing/extract-156.0.8078.47/chrome-win64\*"; DestDir: "{app}\releases\{#MyAppVersion}\browser"; Flags: ignoreversion recursesubdirs createallsubdirs'
$template=$template.Replace('[Registry]',$extra+"`r`n`r`n[Registry]")
$hook=@'
  Params := '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' +
    AddBackslash(CandidateRoot) + 'Identity\Invoke-DeveloperPersonalBootstrap.ps1" ' +
    '-CandidateRoot "' + CandidateRoot + '" -ConfigDirectory "' + ConfigDir + '" -MediaRoot "' + GetArtifactRoot('') + '"';
  RunOriginalChecked(PowerShell, Params, CandidateRoot, 'Developer target bootstrap and dedicated Runner provisioning');

'@
$marker="  Params :=`r`n    '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File"
if(-not $template.Contains($marker)){$marker=$marker.Replace("`r`n","`n")}
if(-not $template.Contains($marker)){throw 'Canonical activation insertion point unavailable'}
$template=$template.Insert($template.IndexOf($marker),$hook+"`r`n")
if(([regex]::Matches($template,'Identity\\Invoke-DeveloperPersonalBootstrap\.ps1')).Count -ne 1){throw 'Personal provisioning must run exactly once before candidate activation'}
if($template -match '__[A-Z_]+__'){throw 'Unresolved installer template token'}
$iss=Join-Path $work 'DeveloperSetup.iss'
[IO.File]::WriteAllText($iss,$template,[Text.UTF8Encoding]::new($false))
# Never overwrite the old final installer while Inno is building the replacement.
Remove-Item -LiteralPath (Join-Path $output 'DeveloperSetup.exe')
$sig='D:/DeveloperBuild/windows-sdk-buildtools/10.0.28000.2705/package/bin/10.0.28000.0/x64/signtool.exe'
$start=[Diagnostics.ProcessStartInfo]::new()
$start.FileName='D:/DeveloperBuild/tools/inno-7.1.0/ISCC.exe'
$start.Arguments='--no-ide-signtools "--signtool=developer='+$sig+' sign /fd SHA256 /sha1 ECB51654AC97D9CD02DC636ECC922320065A8B66 /tr http://timestamp.digicert.com /td SHA256 $f" "'+$iss+'"'
$start.UseShellExecute=$false;$start.CreateNoWindow=$true;$start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
$process=[Diagnostics.Process]::Start($start);$stdout=$process.StandardOutput.ReadToEndAsync();$stderr=$process.StandardError.ReadToEndAsync();$process.WaitForExit()
[IO.File]::WriteAllText((Join-Path $work 'build.log'),$stdout.Result+"`n"+$stderr.Result)
if($process.ExitCode -ne 0){throw "Installer packaging failed; see $work/build.log"}
$release=Get-Content (Join-Path $output 'release.json') -Raw|ConvertFrom-Json
$release.package_version=$identityVersion
$release.installer.sha256=(Get-FileHash (Join-Path $output 'DeveloperSetup.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
$release.identity.package_version=$identityVersion
$release.identity.sha256=(Get-FileHash $identityPackage -Algorithm SHA256).Hash.ToLowerInvariant()
$release|Add-Member -Force win10_identity ([ordered]@{package_version=$identityVersion;capability='unvirtualizedResources';source_sha256=$identitySourceSha})
$release|Add-Member -Force personal_bootstrap ([ordered]@{schema=2;shared_credentials_only=$true;target_identity='exact Windows username';remote_action='provision';shared_worker='developer';core_rebuilt=$false;core_sha256=$core})
[IO.File]::WriteAllText((Join-Path $output 'release.json'),($release|ConvertTo-Json -Depth 15),[Text.UTF8Encoding]::new($false))
$readme=@'
DEVELOPER 2.4.11 - PERSONAL WINDOWS 10 x64 USB INSTALLER
Windows 10 build19041+ / LTSC2021 or newer. Copy this entire folder; run Install.cmd.
Uses verified r28 core/Desktop unchanged; all dependencies are local.
The empty repository folder defaults to %USERPROFILE%\Developer\Repositories on the target machine.
Win10 sparse identity package 9.0.13.29 declares unvirtualizedResources.

PRIVATE PERSONAL MEDIA: contains your shared Cloudflare API/owner and GitHub owner
credentials. Keep the folder private. It contains NO host installation identity,
Runner configuration or tunnel token. The exact target Windows username must be
lowercase DNS-safe and unique among active Runners; names are never aliased.

After extraction, canonical desktop-bootstrap creates target-local identity.
Canonical onboarding provisions a dedicated Tunnel/DNS/token for that Runner,
preserves arsha in the shared developer Worker, stores credentials with target-user
DPAPI and activates2.4.11. No repositories are pre-registered. Network access is
required for Cloudflare/GitHub provisioning; packaged components need no download.
'@
[IO.File]::WriteAllText((Join-Path $output 'README.txt'),$readme,[Text.UTF8Encoding]::new($false))
& (Join-Path $PSScriptRoot 'Finalize-DeveloperPersonalMedia.ps1') -MediaRoot $output
$release=Get-Content (Join-Path $output 'release.json') -Raw|ConvertFrom-Json
$files=@(Get-ChildItem $output -Recurse -File|Where-Object Name -notin @('SHA256.json','SHA256.txt')|Sort-Object FullName|ForEach-Object {[ordered]@{path=$_.FullName.Substring($output.Length+1).Replace('\','/');sha256=(Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant();bytes=$_.Length}})
[IO.File]::WriteAllText((Join-Path $output 'SHA256.json'),(@{schema=1;files=$files}|ConvertTo-Json -Depth 5),[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllLines((Join-Path $output 'SHA256.txt'),@($files|ForEach-Object {$_.sha256+'  '+$_.path}),[Text.UTF8Encoding]::new($false))
foreach($file in $files){if((Get-FileHash (Join-Path $output $file.path) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $file.sha256){throw "Media checksum mismatch: $($file.path)"}}
foreach($file in @('DeveloperSetup.exe','Developer.Identity-2.4.11-V8-WIN10-x64.msix','prerequisites/MicrosoftEdgeWebView2RuntimeInstallerX64.exe','prerequisites/vc_redist.x64.exe')){if((Get-AuthenticodeSignature (Join-Path $output $file)).Status -ne 'Valid'){throw "Media signature invalid: $file"}}
$previous=Join-Path $work 'previous-final'
Move-Item -LiteralPath $final -Destination $previous
try{Move-Item -LiteralPath $output -Destination $final}catch{Move-Item -LiteralPath $previous -Destination $final;throw}
$receipt=@{release='2.4.11';work=$work;output=$final;core_rebuilt=$false;core_sha256=$core;payload_files=$files.Count;setup_sha256=$release.installer.sha256;seed_fields=@('schema','release','cloudflare_api_b64','cloudflare_owner_b64','github_token_b64','workers_ai','cloudflare_accounts')}
[IO.File]::WriteAllText((Join-Path $repo 'target/2411-win10-personal-build.json'),($receipt|ConvertTo-Json -Depth 8),[Text.UTF8Encoding]::new($false))
Write-Output 'Verified personal Win10 installer replaced atomically; core/Desktop unchanged.'
