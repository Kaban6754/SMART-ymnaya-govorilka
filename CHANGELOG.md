<div align="center">

# SMART · CHANGELOG

**1.4.8.9 RUST NATIVE EDITION**  
December 30, 2026 · Windows x64

[Download installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-setup-win-x64.exe) · [Portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-win-x64.zip) · [Release notes & checksums](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.4.8.9)

</div>

---

## 🇬🇧 English / [Русский ниже](#-русский)

### 🚀 1.4.8.9 — The native edition

The Rust client graduates from a command-line preview to a real Windows desktop application. It installs alongside the original Python edition and never overwrites its configuration.

| Area | What's new |
| --- | --- |
| **Desktop** | Console-free native Windows GUI, notification-area icon, movable floating pill and audio-level animation |
| **Recognition** | Lightweight Telegram TinyASR CPU, plus optional Whisper Turbo Q5_0 on Vulkan or CPU |
| **Languages** | English, Russian and Ukrainian; keyboard-layout mode, fallback priority language, fixed or automatic selection |
| **Control** | Configurable microphone and hotkey, hold/toggle dictation, always-visible or recording-only pill |
| **Voice commands** | Opt-in prefix `command` / `команда`; open Calculator/Notepad/Settings, minimize/maximize/restore active window |
| **Reliability** | WAV validation, silence handling, bounded inference, temporary-audio cleanup and original-window focus protection |
| **Packaging** | Native EXE setup and portable ZIP, pinned and SHA-256-verified model assets, versioned checksums |

### 📊 One real speech sample — 11 seconds, RX 7700 XT system

| Tested engine | Time |
| --- | ---: |
| TinyASR CPU | **0.63 s** |
| Whisper Turbo Vulkan | **7.70 s** |
| Whisper Turbo CPU | **93.12 s** |

Single-sample measurements, including model startup; not a universal performance guarantee. Default is TinyASR. Choose Whisper Turbo when accuracy/compatibility warrants the heavier model.

**Validation:** 14 automated tests passed; hidden GUI initialization passed; English and Russian WAV files recognized; actual Vulkan and CPU paths exercised; the extracted ZIP and installer contain identical files. Interactive microphone/hotkey/insertion still require desktop acceptance testing. CUDA, the full upstream nine-model catalog, and other upstream parity features are not included yet.

### Previous milestones

- [Rust 1.5.0 Preview](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-preview-1.5.0) — initial Rust/TinyASR implementation, CLI and prototype pill.
- [Python v1.4.8](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/v1.4.8) — legacy installer, compact UI, RU/EN keyboard-layout recognition, Whisper Vulkan/CUDA/CPU. Retained separately.

---

## 🇷🇺 Русский

### 🚀 1.4.8.9 — Умная говорилка на Rust

Превью превратилось в нативное приложение Windows с обычным установщиком. Старая версия на Python сохранена отдельно; её настройки не перезаписываются.

| Раздел | Что изменилось |
| --- | --- |
| **Интерфейс** | Окно настроек без консоли, трей, перетаскиваемая панель и индикатор уровня голоса |
| **Модели** | Telegram TinyASR на CPU по умолчанию; опциональный Whisper Turbo Q5_0 с Vulkan/CPU |
| **Языки** | RU/EN/UK; выбор по раскладке, приоритетный язык, фиксированный или авто |
| **Диктовка** | Выбор микрофона и клавиши, удержание/переключение, постоянная панель или только запись |
| **Команды** | Отдельный режим с префиксом «команда»: калькулятор, блокнот, настройки, свернуть/развернуть окно |
| **Надёжность** | Проверка WAV, отбрасывание тишины, тайм-ауты, очистка аудио, защита от вставки в чужое окно |
| **Установка** | EXE ≈ 2,76 МБ, ZIP ≈ 0,99 МБ; веса скачиваются отдельно с проверкой SHA-256 |

**На одном 11-секундном английском фрагменте:** TinyASR CPU — 0,63 с; Whisper Turbo Vulkan на RX 7700 XT — 7,70 с; Whisper Turbo CPU — 93,12 с.

**Проверки:** 14 автоматических тестов, запуск скрытого GUI, распознавание реальных WAV на русском и английском, фактическое Vulkan/CPU-распознавание, совпадение файлов установщика и ZIP. Живая диктовка требует отдельной проверки. CUDA, все девять моделей и полное соответствие новейшему VoiceType пока не реализованы.

**Разработка и архитектура:** [Kaban6754](https://github.com/Kaban6754) — Lead Developer & Prompt Engineer · **Реализация и тестирование:** Щебень (AI) · **Исходный проект:** Fobrog / VoiceType.
