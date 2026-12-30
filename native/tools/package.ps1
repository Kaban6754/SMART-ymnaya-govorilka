[CmdletBinding()]
param(
    [string]$Native = (Split-Path -Parent $PSScriptRoot),
    [string]$Version = '1.4.9.0',
    [string]$Iscc = '',
    [switch]$PortableOnly,
    [switch]$Development
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') { throw 'Version must be numeric major.minor.patch.revision.' }
if ($Development -and (!$PortableOnly -or $Version -ne '1.5.0.0')) {throw 'Development packages are portable-only, version 1.5.0.0.'}
$Native = (Resolve-Path -LiteralPath $Native).Path
$root = Join-Path $Native 'target'
$stage = Join-Path $root "portable-$([Guid]::NewGuid().ToString('N'))"
$variant = if ($Development) {'dev'} else {'rust'}
$zip = Join-Path $root "SMART-$Version-$variant-win-x64.zip"
$installer = Join-Path $root "SMART-$Version-rust-setup-win-x64.exe"
New-Item -ItemType Directory -Force "$stage\tinyasr_runtime","$stage\tools","$stage\licenses" | Out-Null
$required = [ordered]@{
  'target\release\smart-govorilka.exe' = 'SMART.exe'
  'target\release\smart-cli.exe' = 'SMART-cli.exe'
  'tinyasr_runtime\smart_tinyasr.exe' = 'tinyasr_runtime\smart_tinyasr.exe'
  'tinyasr_runtime\LICENSE-TinyASR.txt' = 'licenses\LICENSE-TinyASR.txt'
  'tools\prepare_models.ps1' = 'tools\prepare_models.ps1'
  'tools\prepare_whisper.ps1' = 'tools\prepare_whisper.ps1'
  'tools\Install-models.cmd' = 'Install-models.cmd'
  'README.md' = 'README.md'
  'tools\TINYASR-MODEL-NOTICES.txt' = 'licenses\TINYASR-MODEL-NOTICES.txt'
  '..\packaging\icon.ico' = 'SMART.ico'
}
foreach ($source in $required.Keys) {
  $path = Join-Path $Native $source
  if (!(Test-Path -LiteralPath $path -PathType Leaf)) { throw "Required package file not found: $path" }
  Copy-Item -LiteralPath $path -Destination (Join-Path $stage $required[$source])
}
# Bundle only the default TinyASR official pinned models. The staging
# folder is freshly created by this invocation; neither users' downloaded
# model files nor compressed source caches are altered.
$modelStage = Join-Path $stage 'models'
New-Item -ItemType Directory -Force $modelStage | Out-Null
$modelFiles = @('en-ru-uk.tzf','silero_vad.onnx','tinylid.bin')
foreach ($model in $modelFiles) {
  $archiveName = "$model.gz"
  $cached = Join-Path "$Native\models" $archiveName
  if (Test-Path -LiteralPath $cached -PathType Leaf) {
    Copy-Item -LiteralPath $cached -Destination (Join-Path $modelStage $archiveName)
  }
}
& "$stage\tools\prepare_models.ps1" -Destination $stage
# These decompressed hashes were independently derived from the verified
# upstream compressed archives and checked against the extracted installer.
$expectedModels = @{
  'en-ru-uk.tzf' = '78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69'
  'silero_vad.onnx' = 'f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31'
  'tinylid.bin' = 'fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc'
}
$modelNotices = Join-Path "$stage\licenses" 'TINYASR-MODEL-SHA256SUMS.txt'
$modelDigests = foreach ($model in $modelFiles) {
  $output = Join-Path $modelStage $model
  if (!(Test-Path -LiteralPath $output -PathType Leaf) -or (Get-Item -LiteralPath $output).Length -le 0) {throw "Missing or empty verified model: $model"}
  $hash=(Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($hash -ne $expectedModels[$model]) {throw "Decompressed model checksum mismatch: $model"}
  "$hash  $model"
  Remove-Item -LiteralPath (Join-Path $modelStage "$model.gz")
}
$modelDigests | Set-Content -LiteralPath $modelNotices -Encoding ASCII
# Record direct and transitive Cargo dependency license metadata and include their
# actual license/notice files. The target filter prevents unrelated platform packages.
$metadataJson = & cargo metadata --manifest-path "$Native\Cargo.toml" --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE) {throw 'Cannot resolve Cargo dependency notices.'}
$metadata = ($metadataJson -join [Environment]::NewLine) | ConvertFrom-Json
$versionParts = $Version.Split('.')
$expectedCargo = "$($versionParts[0]).$($versionParts[1]).$($versionParts[2])+${variant}.$($versionParts[3])"
$ownPackage = $metadata.packages | Where-Object {$_.name -eq 'smart-govorilka' -and !$_.source} | Select-Object -First 1
if (!$ownPackage -or $ownPackage.version -ne $expectedCargo) {throw "Cargo package version must be $expectedCargo"}
$resolved = @($metadata.resolve.nodes | ForEach-Object {$_.id})
$notices = [System.Collections.Generic.List[string]]::new()
$notices.Add("SMART $Version - Rust dependency notices")
$notices.Add('Licenses below reflect published dependency crate metadata. See individual files for terms.')
foreach ($pkg in ($metadata.packages | Where-Object { $_.source -and ($resolved -contains $_.id) } | Sort-Object name,version)) {
  $id = "$($pkg.name)-$($pkg.version)"
  $notices.Add("$id : $($pkg.license) $($pkg.license_file)")
  $sourceDir = Split-Path -Parent $pkg.manifest_path
  $destDir = Join-Path "$stage\licenses" $id
  $files = @(Get-ChildItem -LiteralPath $sourceDir -File | Where-Object {$_.Name -match '(?i)^(copying|licen[sc]e|notice|copyright)([._-].*)?$'})
  if ($pkg.license_file) {
    $explicit = Join-Path $sourceDir $pkg.license_file
    if (Test-Path -LiteralPath $explicit -PathType Leaf) { $files += Get-Item -LiteralPath $explicit }
  }
  if (!$files -and !$pkg.license) {throw "Dependency lacks notice/license metadata: $id"}
  if ($files) {
    New-Item -ItemType Directory -Force $destDir | Out-Null
    foreach ($f in ($files | Sort-Object FullName -Unique)) {
      Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $destDir $f.Name)
    }
  } else {
    $notices.Add('  No separate license file was supplied in the published crate package.')
  }
}
$notices | Set-Content -LiteralPath "$stage\licenses\CARGO-DEPENDENCIES.txt" -Encoding UTF8
# Zip timestamps must be representable. Touch only the newly staged copies.
Get-ChildItem -LiteralPath $stage -Recurse -File | Where-Object {$_.LastWriteTime.Year -lt 1980} | ForEach-Object {
  $_.LastWriteTime = [datetime]'1980-01-01T00:00:00'
}
function Get-PeSubsystem([string]$Path) {
  $stream=[IO.File]::OpenRead($Path)
  $reader=[IO.BinaryReader]::new($stream)
  try {
    if ($reader.ReadUInt16() -ne 0x5A4D) {throw "Invalid PE executable: $Path"}
    $stream.Position=0x3C
    $peOffset=$reader.ReadUInt32()
    $stream.Position=$peOffset
    if ($reader.ReadUInt32() -ne 0x4550) {throw "Invalid PE signature: $Path"}
    $stream.Position=$peOffset+24+68
    return $reader.ReadUInt16()
  } finally {$reader.Dispose();$stream.Dispose()}
}
if ((Get-PeSubsystem "$stage\SMART.exe") -ne 2) {throw 'SMART.exe is not a native Windows GUI executable.'}
if ((Get-PeSubsystem "$stage\SMART-cli.exe") -ne 3) {throw 'SMART-cli.exe is not a Windows console executable.'}
# Do not launch the GUI or access microphone on the build host.
$cliHelp = & "$stage\SMART-cli.exe" --help
if ($LASTEXITCODE) {throw 'SMART native CLI entry-point test failed'}
$expectedHelp = if ($Development) {'SMART 1.5.0 DEV'} else {$Version}
if (($cliHelp -join ' ') -notmatch [regex]::Escape($expectedHelp)) {throw "CLI help does not report version $expectedHelp"}
$cliHelp | Write-Output
if ((Get-FileHash "$stage\SMART.exe").Hash -eq (Get-FileHash "$stage\SMART-cli.exe").Hash) {throw 'GUI and CLI binaries must be separate.'}
& "$stage\tinyasr_runtime\smart_tinyasr.exe" --version
if ($LASTEXITCODE) {throw 'TinyASR entry-point test failed'}
Compress-Archive -Path "$stage\*" -DestinationPath $zip -Force
$artifacts = @($zip)
if (!$PortableOnly) {
  if (!$Iscc) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $Iscc = $cmd.Source }
    else {
      $candidates = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe")
      $Iscc = $candidates | Where-Object {Test-Path -LiteralPath $_ -PathType Leaf} | Select-Object -First 1
    }
  }
  if (!$Iscc -or !(Test-Path -LiteralPath $Iscc -PathType Leaf)) {throw 'Inno Setup 6 compiler not found. Use -PortableOnly or set -Iscc to a verified compiler.'}
  & $Iscc "/DStageDir=$stage" "/DOutputDir=$root" "/DAppVersion=$Version" "$Native\tools\installer.iss"
  if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $installer -PathType Leaf)) {throw 'Installer compilation failed.'}
  $artifacts += $installer
}
$checksums = @($artifacts | ForEach-Object {
    $hash = (Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $([IO.Path]::GetFileName($_))"
})
$checksums | Set-Content -LiteralPath (Join-Path $root "SMART-$Version-$variant-SHA256SUMS.txt") -Encoding ASCII
$checksums | Write-Output
