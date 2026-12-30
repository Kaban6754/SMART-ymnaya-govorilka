@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0.."
echo [1/3] Генерация иконки...
"%CD%\.venv\Scripts\python.exe" "%CD%\packaging\make_icon.py"
if errorlevel 1 exit /b 1
echo [2/3] Сборка SMARTYmnayaGovorilka.exe (PyInstaller)...
"%CD%\.venv\Scripts\pyinstaller.exe" --noconfirm --clean "%CD%\packaging\pyinstaller.spec"
if errorlevel 1 exit /b 1
echo [3/3] Сборка SMARTYmnayaGovorilka_Setup.exe (Inno Setup)...
set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if not exist "%ISCC%" set "ISCC=C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
"%ISCC%" "%CD%\packaging\setup.iss"
if errorlevel 1 exit /b 1
echo Очистка временных папок build и dist...
if exist "%CD%\build" rmdir /s /q "%CD%\build"
if exist "%CD%\dist" rmdir /s /q "%CD%\dist"
echo.
echo Готово! Установщик: %CD%\setup\SMARTYmnayaGovorilka_Setup.exe
pause
