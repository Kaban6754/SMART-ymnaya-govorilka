param([Parameter(Mandatory)][string]$PackageRoot,[Parameter(Mandatory)][string]$Mode)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:SMART_VM_QA -ne '1' -or $env:RUNNER_OS -ne 'Windows') {throw 'Disposable Windows QA only'}
$root=(Resolve-Path $PackageRoot).Path
$zip=Join-Path $root 'SMART-1.5.0.0-rust-win-x64.zip'
$setup=Join-Path $root 'SMART-1.5.0.0-rust-setup-win-x64.exe'
$manifest=Join-Path $root 'SMART-1.5.0.0-rust-SHA256SUMS.txt'
$files=@{}
foreach($line in Get-Content -LiteralPath $manifest) {
  if($line -notmatch '^([a-f0-9]{64})  (SMART-1\.5\.0\.0-rust-(?:win-x64\.zip|setup-win-x64\.exe))$'){throw 'Invalid manifest'}
  $files[$Matches[2]]=$Matches[1]
}
if($files.Count -ne 2){throw 'Missing package hashes'}
foreach($f in $files.Keys){if((Get-FileHash (Join-Path $root $f) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $files[$f]){throw "Digest mismatch: $f"}}
$portable=Join-Path $env:RUNNER_TEMP 'smart-stable-portable'
$dest=Join-Path $env:RUNNER_TEMP 'smart-stable-installed'
Expand-Archive -LiteralPath $zip -DestinationPath $portable
function Install-App($file,$log) {
   $args="/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR=`"$dest`" /LOG=`"$log`""
   $proc=Start-Process -FilePath $file -ArgumentList $args -Wait -PassThru
   if($proc.ExitCode -ne 0){throw "Installer failed: $($proc.ExitCode)"}
   if(!(Test-Path -LiteralPath (Join-Path $dest 'SMART.exe'))){throw 'Missing installed desktop app'}
}
# Verify both clean install and actual upgrade from the previous Phoenix installer.
if($Mode -eq 'upgrade'){
 $old=Join-Path $env:RUNNER_TEMP 'phoenix-setup.exe'
 Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.9.0/SMART-1.4.9.0-rust-setup-win-x64.exe' -OutFile $old
 if((Get-FileHash $old -Algorithm SHA256).Hash.ToLowerInvariant() -ne '209b581714e9f50a16d9a51e335e915c5df9de9432b660d3a65944d27f38bd20'){throw 'Phoenix setup hash mismatch'}
 Install-App $old (Join-Path $env:RUNNER_TEMP 'phoenix-install.log')
 $oldHome=Join-Path $env:LOCALAPPDATA 'SMART-Govorilka-Rust'
 New-Item -ItemType Directory -Force $oldHome | Out-Null
 Set-Content -LiteralPath (Join-Path $oldHome 'settings.ini') -Value 'hotkey=2'
 Set-Content -LiteralPath (Join-Path $dest 'models\qa-extra-model.txt') -Value 'preserve'
}
Install-App $setup (Join-Path $env:RUNNER_TEMP 'smart-150-install.log')
foreach($f in Get-ChildItem -LiteralPath $portable -Recurse -File) {
 $rel=$f.FullName.Substring($portable.Length+1)
 $installed=Join-Path $dest $rel
 if(!(Test-Path -LiteralPath $installed -PathType Leaf)){throw "Installer omitted $rel"}
 if((Get-FileHash $installed).Hash -ne (Get-FileHash $f.FullName).Hash){throw "Installed content differs: $rel"}
}
if($Mode -eq 'upgrade'){
 if((Get-Content -LiteralPath (Join-Path $oldHome 'settings.ini')) -ne 'hotkey=2'){throw 'Phoenix settings changed'}
 if((Get-Content -LiteralPath (Join-Path $dest 'models\qa-extra-model.txt')) -ne 'preserve'){throw 'Existing extra model changed'}
}
# Test real GUI self-test after installing; no microphone in this step.
$proc=Start-Process -FilePath (Join-Path $dest 'SMART.exe') -ArgumentList '--self-test' -Wait -PassThru
if($proc.ExitCode -ne 0){throw 'Installed GUI self-test failed'}
# Package paths for the subsequent real GUI test.
"SMART_VM_EXE=$dest\SMART.exe" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
"SMART_VM_HOME=$(Join-Path $env:RUNNER_TEMP 'smart-vm-test-home')" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
"SMART_QA_INSTALLED=$dest" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
Write-Host "Verified $Mode install and identical portable files."
