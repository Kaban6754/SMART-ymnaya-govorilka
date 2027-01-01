# SMART 1.5.0 — Python Edition

The classic Python client and the Rust edition now have parallel release lines. This release adds the 1.5 features to the Python/PySide client; its default offline TinyASR engine uses the same native inference helper as the tested Rust 1.5.0. Whisper remains available for CPU, NVIDIA CUDA and AMD/Intel Vulkan.

## What's new
- Persistent Telegram TinyASR worker for RU/EN/UK; keyboard-layout language selection and configurable fallback.
- Bounded quiet-speech gain; explicit cancellation, no late insertion into another window.
- Configurable keyboard/mouse bindings; hold, toggle and double-tap modes.
- Unicode text insertion without changing the clipboard.
- Opt-in local history, retention, search, copy and clear; local dictionary and application profiles.
- Optional explicit voice commands for calculator, Notepad, Settings and window controls.
- Dark interface and bilingual installer. All inference is local; history is off by default.

## Проверки / Validation
- 36 automated tests; real Russian and English recognition.
- Installed executable tested on disposable Windows Server 2022 and 2025 virtual machines: 12 real virtual-microphone dictations, including speech at 3% volume, Right Ctrl and custom F7, plus four cancellations.
- Verified package and installer checksums, four actual GUI screenshots, installations and uninstallations.
- Physical microphones and AMD/NVIDIA hardware acceleration have not been independently tested on those VMs.

[Verified CI run](https://github.com/Kaban6754/SMART-ymnaya-govorilka/actions/runs/53079509897)

## Скачать / Download
Windows x64: choose the setup EXE or portable ZIP below. The Python and Rust editions are separately tagged; this release does not replace older versions or GitHub's Latest alias. Avoid launching both editions at once to prevent global hotkey conflicts.

## Что нового
Классический Python-клиент получил функции 1.5.0: постоянный TinyASR-воркер, распознавание по раскладке RU/EN/UK, усиление тихой речи, свои бинды, режимы удержания/переключения/двойного нажатия, Unicode-вставку, локальную историю, словарь, профили приложений и базовые голосовые команды. Whisper сохраняется. Rust-ветка продолжает жить отдельно. 

**Roman / Kaban — Lead Developer & Prompt Engineer.** Contributor: Щебень. Based on Fobrog/VoiceType.
