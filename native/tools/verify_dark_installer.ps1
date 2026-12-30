param([Parameter(Mandatory)][string]$PackageRoot,[Parameter(Mandatory)][ValidateSet('clean','upgrade')][string]$Mode,[Parameter(Mandatory)][ValidateSet('russian','english')][string]$Language)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows'){throw 'Disposable Windows QA only'}
$root=(Resolve-Path $PackageRoot).Path
$zip=Join-Path $root 'SMART-1.5.0.0-rust-win-x64.zip'
$setup=Join-Path $root 'SMART-1.5.0.1-rust-setup-win-x64.exe'
$sha=(Get-Content -LiteralPath (Join-Path $root 'SMART-1.5.0.1-rust-SHA256SUMS.txt')).Split(' ')[0]
if((Get-FileHash $setup -Algorithm SHA256).Hash.ToLowerInvariant() -ne $sha){throw 'Installer hash mismatch'}
if((Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant() -ne '08aa14546c38cf8864a0ae88c84ef8534322c42e017b8e88d53f78a8cf34b352'){throw 'Original portable hash mismatch'}
$portable=Join-Path $env:RUNNER_TEMP 'smart-original-payload'
$dest=Join-Path $env:RUNNER_TEMP 'smart-dark-installed'
Expand-Archive -LiteralPath $zip -DestinationPath $portable
function Install-App($file,$log) {
    $arg="/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LANG=$Language /DIR=`"$dest`" /LOG=`"$log`""
    $p=Start-Process -FilePath $file -ArgumentList $arg -Wait -PassThru
    if($p.ExitCode -ne 0 -or !(Test-Path -LiteralPath (Join-Path $dest 'SMART.exe'))){throw "Install failed: $($p.ExitCode)"}
}
$profile=Join-Path $env:LOCALAPPDATA 'SMART-Govorilka-Rust-1.5'
New-Item -ItemType Directory -Force $profile | Out-Null
Set-Content -LiteralPath (Join-Path $profile 'settings.ini') -Value 'hotkey=2'
$profileFile=Join-Path $profile 'settings.ini'
$profileHash=(Get-FileHash $profileFile).Hash
if($Mode -eq 'upgrade'){
    $old=Join-Path $env:RUNNER_TEMP 'smart-150-setup.exe'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0/SMART-1.5.0.0-rust-setup-win-x64.exe' -OutFile $old
    if((Get-FileHash $old -Algorithm SHA256).Hash.ToLowerInvariant() -ne '80ee4f4f7ba352f5871452a308a71e4fca7e088e4da0f72c446407e078cd5162'){throw 'Original setup hash mismatch'}
    Install-App $old (Join-Path $env:RUNNER_TEMP 'old-install.log')
    Set-Content -LiteralPath (Join-Path $dest 'models\qa-extra-model.txt') -Value 'preserve'
}
Install-App $setup (Join-Path $env:RUNNER_TEMP 'dark-install.log')
foreach($file in Get-ChildItem -LiteralPath $portable -Recurse -File){
    $rel=$file.FullName.Substring($portable.Length+1)
    $installed=Join-Path $dest $rel
    if(!(Test-Path -LiteralPath $installed -PathType Leaf) -or (Get-FileHash $installed).Hash -ne (Get-FileHash $file.FullName).Hash){throw "Installed payload changed: $rel"}
}
if((Get-FileHash $profileFile).Hash -ne $profileHash){throw 'Settings overwritten'}
if($Mode -eq 'upgrade' -and (Get-Content -LiteralPath (Join-Path $dest 'models\qa-extra-model.txt')) -ne 'preserve'){throw 'Extra model overwritten'}
$p=Start-Process -FilePath (Join-Path $dest 'SMART.exe') -ArgumentList '--self-test' -Wait -PassThru
if($p.ExitCode -ne 0){throw 'Installed app self-test failed'}
$un=Get-ChildItem -LiteralPath $dest -Filter 'unins*.exe' -File|Select-Object -First 1
$p=Start-Process -FilePath $un.FullName -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
if($p.ExitCode -ne 0 -or (Test-Path -LiteralPath (Join-Path $dest 'SMART.exe'))){throw 'Uninstall failed'}
if((Get-FileHash $profileFile).Hash -ne $profileHash -or !(Test-Path -LiteralPath (Join-Path $dest 'models\en-ru-uk.tzf'))){throw 'Uninstall removed profile/models'}
Write-Host "Passed $Mode installation, exact stable payload identity, app launch and uninstall in $Language."
