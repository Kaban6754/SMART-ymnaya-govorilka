@echo off
setlocal
cd /d "%~dp0"
echo SMART - Telegram TinyASR model setup
echo Models are downloaded from the pinned upstream and verified by SHA-256.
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
