@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0.."

echo ==================================================
echo   Установка окружения разработчика VoiceType
echo ==================================================

where python >nul 2>&1
if errorlevel 1 (
    echo [ОШИБКА] Python не найден в PATH. Установите Python 3.11+ с python.org
    pause
    exit /b 1
)

if not exist ".venv\Scripts\python.exe" (
    echo [1/3] Создание виртуального окружения .venv...
    python -m venv .venv
    if errorlevel 1 exit /b 1
)

echo [2/3] Установка базовых пакетов (без лишнего кэша pip)...
".venv\Scripts\python.exe" -m pip install --no-cache-dir --upgrade pip
".venv\Scripts\python.exe" -m pip install --no-cache-dir faster-whisper sounddevice numpy PySide6-Essentials pywin32 pynput
if errorlevel 1 exit /b 1

echo [3/3] Проверка видеокарты NVIDIA...
nvidia-smi --query-gpu=name --format=csv,noheader >nul 2>&1
if not errorlevel 1 (
    echo Обнаружена видеокарта NVIDIA — установка библиотек CUDA / cuDNN...
    ".venv\Scripts\python.exe" -m pip install --no-cache-dir nvidia-cublas-cu12 nvidia-cudnn-cu12
) else (
    echo Видеокарта NVIDIA не обнаружена — настроен лёгкий режим CPU.
)

echo.
echo Готово! Запускайте приложение через "Запустить SMART ymnaya govorilka.vbs".
pause
