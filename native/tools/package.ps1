param([string]$Native = (Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference = 'Stop'
$root = Join-Path $Native 'target'
$stage = Join-Path $root "portable-$([Guid]::NewGuid().ToString('N'))"
$zip = Join-Path $root 'SMART-1.5.0-rust-preview-win-x64.zip'
New-Item -ItemType Directory -Force "$stage\tinyasr_runtime","$stage\tools","$stage\licenses" | Out-Null
Copy-Item "$Native\target\release\smart-govorilka.exe" "$stage\SMART.exe"
Copy-Item "$Native\tinyasr_runtime\smart_tinyasr.exe" "$stage\tinyasr_runtime"
Copy-Item "$Native\tinyasr_runtime\LICENSE-TinyASR.txt" "$stage\licenses"
Copy-Item "$Native\tools\prepare_models.ps1" "$stage\tools"
Copy-Item "$Native\tools\Install-models.cmd" "$stage"
Copy-Item "$Native\README.md" "$stage"
$registry = if ($env:CARGO_HOME) {Join-Path $env:CARGO_HOME 'registry\src'} else {Join-Path $HOME '.cargo\registry\src'}
foreach ($crate in 'windows-sys-0.52.0','windows-targets-0.52.6','windows_x86_64_msvc-0.52.6') {
    $source=Get-ChildItem -LiteralPath $registry -Directory | ForEach-Object {Join-Path $_.FullName "$crate\license-mit"} | Where-Object {Test-Path -LiteralPath $_} | Select-Object -First 1
    if (!$source) {throw "Required dependency license not found: $crate"}
    Copy-Item -LiteralPath $source -Destination "$stage\licenses\$crate-MIT.txt"
}
& "$stage\SMART.exe" --help
if ($LASTEXITCODE) {throw 'SMART native entry-point test failed'}
& "$stage\tinyasr_runtime\smart_tinyasr.exe" --version
if ($LASTEXITCODE) {throw 'TinyASR entry-point test failed'}
Compress-Archive -Path "$stage\*" -DestinationPath $zip -Force
Get-FileHash -LiteralPath $zip -Algorithm SHA256
