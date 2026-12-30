$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:SMART_VM_QA -ne '1' -or !$env:SMART_QA_INSTALLED){throw 'Disposable QA only'}
$dest=$env:SMART_QA_INSTALLED
$uninstall=Get-ChildItem -LiteralPath $dest -Filter 'unins*.exe' -File | Select-Object -First 1
if(!$uninstall){throw 'Uninstaller missing'}
$extra=Join-Path $dest 'models\qa-extra-model.txt'
Set-Content -LiteralPath $extra -Value 'preserve'
$profile=Join-Path $env:SMART_VM_HOME 'SMART-Govorilka-Rust-1.5\settings.ini'
$hash=(Get-FileHash $profile).Hash
$p=Start-Process -FilePath $uninstall.FullName -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
if($p.ExitCode -ne 0 -or (Test-Path -LiteralPath (Join-Path $dest 'SMART.exe'))){throw 'Uninstall failed'}
if((Get-Content -LiteralPath $extra) -ne 'preserve' -or (Get-FileHash $profile).Hash -ne $hash){throw 'Uninstall modified settings or extra models'}
if(!(Test-Path -LiteralPath (Join-Path $dest 'models\en-ru-uk.tzf'))){throw 'Uninstall removed retained model'}
Write-Host 'Uninstaller removed executable and preserved the profile and models.'
