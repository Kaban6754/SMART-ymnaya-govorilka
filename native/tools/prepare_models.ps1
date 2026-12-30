param([string]$Destination = (Split-Path -Parent $PSScriptRoot))
$ErrorActionPreference = 'Stop'
# Explicit asset download from a fixed revision. No automatic download on launch.
$revision='0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239'
$files=[ordered]@{
  'en-ru-uk.tzf.gz'='5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53'
  'silero_vad.onnx.gz'='4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13'
  'tinylid.bin.gz'='40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876'
}
# Verify installed decompressed artifacts too. PHOENIX bundles these exact
# bytes, so invoking the optional repair helper on an intact installation
# requires no internet access.
$unpacked=[ordered]@{
  'en-ru-uk.tzf.gz'='78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69'
  'silero_vad.onnx.gz'='f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31'
  'tinylid.bin.gz'='fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc'
}
$dir=Join-Path $Destination 'models'
New-Item -ItemType Directory -Force $dir | Out-Null
foreach ($name in $files.Keys) {
  $archive=Join-Path $dir $name
  $temp="$archive.part"
  $output=$archive.Substring(0,$archive.Length-3)
  if ((Test-Path -LiteralPath $output -PathType Leaf) -and (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant() -eq $unpacked[$name]) {continue}
  if (!(Test-Path -LiteralPath $archive) -or (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $files[$name]) {
    Invoke-WebRequest -UseBasicParsing -Uri "https://huggingface.co/TelegramMessenger/TinyASR/resolve/$revision/models/$name" -OutFile $temp
    if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash.ToLowerInvariant() -ne $files[$name]) {throw "Digest mismatch: $name"}
    Move-Item -Force -LiteralPath $temp -Destination $archive
  }
  $inputStream=[IO.File]::OpenRead($archive)
  try {
    $gzip=[IO.Compression.GzipStream]::new($inputStream,[IO.Compression.CompressionMode]::Decompress)
    try {
      $outputStream=[IO.File]::Create("$output.part")
      try {$gzip.CopyTo($outputStream)} finally {$outputStream.Dispose()}
    } finally {$gzip.Dispose()}
    if ((Get-FileHash -LiteralPath "$output.part" -Algorithm SHA256).Hash.ToLowerInvariant() -ne $unpacked[$name]) {throw "Decompressed model checksum mismatch: $name"}
    Move-Item -Force -LiteralPath "$output.part" -Destination $output
  } finally {$inputStream.Dispose()}
}
Write-Host "Verified and extracted Telegram TinyASR assets into $dir"
