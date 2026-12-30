@echo off
cd /d "%~dp0"
powershell.exe -NoProfile -File "%~dp0tools\prepare_models.ps1" -Destination "%~dp0"
if errorlevel 1 echo Model setup failed. See the error above.
pause
