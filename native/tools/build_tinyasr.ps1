param([string]$AppDir = (Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference = 'Stop'
# Explicit optional build, not called by the app or installer.
$revision = 'c2e03f26442ab2e4b9e14c3919a85eede2f86d84'
$destination = Join-Path $AppDir 'tinyasr_runtime'
$source = Join-Path $destination 'upstream'
New-Item -ItemType Directory -Force $destination | Out-Null
if (Test-Path $source) { throw "Separate build directory already exists: $source. Use a fresh directory." }
git clone --filter=blob:none --sparse --no-checkout https://github.com/dkaraush/tinyasr.git $source
if ($LASTEXITCODE) { throw 'TinyASR source clone failed' }
git -C $source sparse-checkout set src include
if ($LASTEXITCODE) { throw 'TinyASR sparse checkout failed' }
git -C $source checkout --detach $revision
if ($LASTEXITCODE) { throw 'TinyASR revision checkout failed' }
if ((git -C $source rev-parse HEAD) -ne $revision) { throw 'TinyASR source revision mismatch' }
New-Item -ItemType Directory -Force "$source\src\bin" | Out-Null
Copy-Item "$PSScriptRoot\smart_tinyasr.rs" "$source\src\bin\smart_tinyasr.rs"
# Pinned upstream has no checked-in lockfile and no dependencies; generate it offline first.
cargo generate-lockfile --manifest-path "$source\Cargo.toml" --offline
if ($LASTEXITCODE) { throw 'TinyASR lockfile generation failed' }
cargo build --manifest-path "$source\Cargo.toml" --locked --release --bin smart_tinyasr
if ($LASTEXITCODE) { throw 'TinyASR build failed' }
Copy-Item "$source\target\release\smart_tinyasr.exe" $destination
Copy-Item "$source\LICENSE" "$destination\LICENSE-TinyASR.txt"
& "$destination\smart_tinyasr.exe" --version
if ($LASTEXITCODE) { throw 'TinyASR runtime test failed' }
