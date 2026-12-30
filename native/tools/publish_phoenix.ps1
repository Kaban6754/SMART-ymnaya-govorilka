[CmdletBinding()]
param([Parameter(Mandatory)][string]$Root)
$ErrorActionPreference = 'Stop'
if (!$env:GH_TOKEN -or !$env:GITHUB_REPOSITORY -or !$env:GITHUB_SHA -or !$env:GITHUB_RUN_ID) {throw 'Expected authenticated CI environment'}
if ($env:GITHUB_REPOSITORY -ne 'Kaban6754/SMART-ymnaya-govorilka') {throw 'Unexpected repository'}
$tag='rust-1.4.9.0'
$names=@('SMART-1.4.9.0-rust-win-x64.zip','SMART-1.4.9.0-rust-setup-win-x64.exe','SMART-1.4.9.0-rust-SHA256SUMS.txt')
$manifest=@(Get-Content -LiteralPath (Join-Path $Root $names[2]))
if ($manifest.Count -ne 2) {throw 'Expected two checksums'}
$seen=@{}
foreach ($line in $manifest) {
  if ($line -notmatch '^([a-f0-9]{64})  (.+)$') {throw 'Invalid manifest'}
  $expected=$Matches[1]; $name=$Matches[2]
  if (($name -notin $names[0..1]) -or $seen.ContainsKey($name)) {throw 'Unexpected or duplicate artifact'}
  $seen[$name]=$true
  if ((Get-FileHash -LiteralPath (Join-Path $Root $name) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expected) {throw "Digest mismatch: $name"}
}
$api="https://api.github.com/repos/$env:GITHUB_REPOSITORY"
$headers=@{Authorization="Bearer $env:GH_TOKEN";Accept='application/vnd.github+json';'X-GitHub-Api-Version'='2022-11-28'}
# Explicit verified private draft ID; never infer or modify another release.
$releaseApi="$api/releases/503305211"
$draft=Invoke-RestMethod -Uri $releaseApi -Headers $headers
if ($draft.id -ne 503305211 -or !$draft.draft -or $draft.tag_name -ne $tag) {throw 'Expected the designated private PHOENIX draft; no public release will be modified.'}
function Get-DraftAssets {
  $items=Invoke-RestMethod -Uri "$releaseApi/assets?per_page=100" -Headers $headers
  foreach ($item in $items) { $item }
}
$oldDigests=@{
  'SMART-1.4.9.0-rust-setup-win-x64.exe'='5c1758060005e4bd9468db4b30b12f2cc3a4dc8768038dd6935f4389f6df5964'
  'SMART-1.4.9.0-rust-win-x64.zip'='ba2ea7f640e8328f968ed6539de8180f5e106b99adba5295f0b23a86bc3684be'
  'SMART-1.4.9.0-rust-SHA256SUMS.txt'='045cc13ea59f3dec07e1da254ae4c97a1e340466af17348db7169a950455cacb'
}
$oldAssets=@(Get-DraftAssets)
if ($oldAssets.Count -ne 3) {throw "Unexpected draft asset count $($oldAssets.Count); refusing replacement"}
$oldSizes=@{
  'SMART-1.4.9.0-rust-setup-win-x64.exe'=41461904
  'SMART-1.4.9.0-rust-win-x64.zip'=40133468
  'SMART-1.4.9.0-rust-SHA256SUMS.txt'=202
}
foreach ($oldAsset in $oldAssets) {
  if (!$oldDigests.ContainsKey($oldAsset.name) -or $oldAsset.size -ne $oldSizes[$oldAsset.name] -or ($oldAsset.digest -and $oldAsset.digest -ne "sha256:$($oldDigests[$oldAsset.name])")) {throw "Unexpected or changed draft asset: $($oldAsset.name), size $($oldAsset.size)"}
}
# Stage verified files before replacing the old private draft assets.
$upload=$draft.upload_url.Split('{')[0]
if (!$upload.StartsWith("https://uploads.github.com/repos/$env:GITHUB_REPOSITORY/releases/")) {throw 'Unexpected upload destination'}
$uploaded=@{}
foreach ($name in $names) {
  $file=Join-Path $Root $name
  $tempName="verified-$env:GITHUB_RUN_ID-$name"
  $newAsset=Invoke-RestMethod -Method Post -Uri ($upload+'?name='+[uri]::EscapeDataString($tempName)) -Headers $headers -ContentType 'application/octet-stream' -InFile $file
  $hex=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($newAsset.name -ne $tempName -or $newAsset.size -ne (Get-Item -LiteralPath $file).Length -or $newAsset.digest -ne "sha256:$hex") {throw "Staged artifact failed digest or name verification: $name"}
  $uploaded[$name]=$newAsset
}
$fresh=Invoke-RestMethod -Uri $releaseApi -Headers $headers
if (!$fresh.draft -or $fresh.tag_name -ne $tag -or @(Get-DraftAssets).Count -ne 6) {throw 'Draft changed unexpectedly; refusing publication'}
# Old binaries remain archived locally and in earlier CI. Replace only the named draft copies.
foreach ($oldAsset in $oldAssets) {
  Invoke-RestMethod -Method Delete -Uri "$api/releases/assets/$($oldAsset.id)" -Headers $headers | Out-Null
}
foreach ($name in $names) {
  $newAsset=$uploaded[$name]
  $renamed=Invoke-RestMethod -Method Patch -Uri "$api/releases/assets/$($newAsset.id)" -Headers $headers -ContentType 'application/json' -Body (@{name=$name}|ConvertTo-Json -Compress)
  if ($renamed.name -ne $name -or $renamed.digest -ne $newAsset.digest) {throw "Draft asset rename verification failed: $name"}
}
$notes=@'
## SMART 1.4.9.0 — PHOENIX
Classic SMART settings and compact floating pill restored. Quiet-speech handling fixed; no-speech and insertion failures are visible. Custom hotkeys, microphone test, optional voice commands, trailing space/Enter, local sound cues. TinyASR models bundled, optional Whisper Vulkan/CPU and vocabulary prompt.

**Verified on clean Windows CI:** 24 automatic tests, native hotkey and Unicode insertion in a test-owned window, eight normal/quiet English and Russian recognitions, installation/uninstall and verified SHA-256 assets. Live dictation on individual physical microphones and elevated apps can still differ. The installer is unsigned.

## Русский
Восстановлены классические настройки и плавающая панель. Исправлено распознавание тихой речи, доступны свои горячие клавиши и понятные сообщения об ошибках. TinyASR работает офлайн сразу после установки; Whisper с Vulkan и словарём-подсказкой устанавливается отдельно. Проверены 24 теста, вставка Unicode и хоткей в тестовом окне, 8 вариантов распознавания RU/EN, установка и удаление. Работу на каждом физическом микрофоне гарантировать нельзя. Автозапуск и автоматическая проверка обновлений пока недоступны. Предыдущая Python-версия сохранена.

Kaban6754 — Lead Developer & Prompt Engineer · Щебень — implementation and testing · VoiceType by Fobrog.
'@
$fresh=Invoke-RestMethod -Uri $releaseApi -Headers $headers
if (!$fresh.draft -or $fresh.tag_name -ne $tag -or @(Get-DraftAssets).Count -ne 3) {throw 'Draft state changed; do not publish'}
foreach ($name in $names) {
  $a=@(Get-DraftAssets|Where-Object {$_.name -eq $name})
  if ($a.Count -ne 1 -or $a[0].digest -ne $uploaded[$name].digest) {throw "Final draft digest mismatch: $name"}
}
$body=@{tag_name=$tag;target_commitish=$env:GITHUB_SHA;name='SMART 1.4.9.0 — PHOENIX';body=$notes;draft=$false;prerelease=$false;make_latest='false'}|ConvertTo-Json -Compress
$published=Invoke-RestMethod -Method Patch -Uri $releaseApi -Headers $headers -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($body))
if ($published.draft -or $published.prerelease -or $published.tag_name -ne $tag) {throw 'Release state verification failed'}
Write-Host "Published verified PHOENIX: $($published.html_url)"
