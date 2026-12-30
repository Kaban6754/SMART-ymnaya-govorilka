@echo off
setlocal
cd /d "%~dp0"
echo SMART - Telegram TinyASR model setup
echo Bundled models are checked by SHA-256; only missing or damaged models need a download.
echo This does not start the microphone or alter the Python edition.
rem Process-scoped only; does not change Windows execution policy.
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\prepare_models.ps1" -Destination "%~dp0."
if errorlevel 1 (
  echo Model setup failed. Review the error above.
  pause
  exit /b 1
)
echo Model setup complete.
pause
