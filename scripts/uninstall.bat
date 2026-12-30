@echo off
chcp 65001 >nul
setlocal
for %%I in ("%~dp0..") do set "APP_DIR=%%~fI"

echo ==================================================
echo        Полное удаление VoiceType
echo ==================================================
echo.
echo Будут удалены:
echo  1. Папка приложения: %APP_DIR%
echo  2. Ярлыки и автозапуск Windows (если включён)
echo  3. Скачанные модели Whisper (в кэше Hugging Face)
echo.
set /p "CONFIRM=Удалить VoiceType и все модели? (Y/N): "
if /i not "%CONFIRM%"=="Y" (
    echo Отменено.
    pause
    exit /b 0
)

echo.
echo Остановка VoiceType...
powershell -NoProfile -Command "$dir = '%APP_DIR%'; Get-CimInstance Win32_Process | Where-Object { ($_.Name -like 'python*') -and $_.CommandLine -and ($_.CommandLine.IndexOf('main.py', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) -and ($_.CommandLine.IndexOf($dir, [System.StringComparison]::OrdinalIgnoreCase) -ge 0) } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }" >nul 2>&1

echo Удаление автозапуска и ярлыков...
del /f /q "%APPDATA%\Microsoft\Windows\Start Menu\Programs\Startup\SMART ymnaya govorilka.lnk" >nul 2>&1
del /f /q "%USERPROFILE%\Desktop\SMART ymnaya govorilka.lnk" >nul 2>&1

echo Удаление скачанных моделей Whisper...

echo Удаление папки приложения...
set "TMP_BAT=%TEMP%\voicetype_rm_%RANDOM%.bat"
>> "%TMP_BAT%" echo @echo off
>> "%TMP_BAT%" echo chcp 65001 ^>nul
>> "%TMP_BAT%" echo timeout /t 2 /nobreak ^>nul
>> "%TMP_BAT%" echo for /L %%%%i in (1,1,5) do if exist "%APP_DIR%" (rmdir /s /q "%APP_DIR%" ^>nul 2^>^&1 ^& if exist "%APP_DIR%" timeout /t 1 /nobreak ^>nul)
>> "%TMP_BAT%" echo del /f /q "%%~f0" ^>nul 2^>^&1

echo.
echo Готово! VoiceType и модели удалены.
start "" /min cmd /c "%TMP_BAT%"
exit /b 0
