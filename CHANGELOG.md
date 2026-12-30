<div align="center">

# SMART · CHANGELOG

**1.5.0 — RUST**  
December 30, 2026 · Windows x64

[Download installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0/SMART-1.5.0.0-rust-setup-win-x64.exe) · [Portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0/SMART-1.5.0.0-rust-win-x64.zip) · [Release notes & checksums](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0)

</div>

## 1.5.0 — Rust

The next major SMART desktop release: a redesigned settings dashboard, faster offline Telegram TinyASR and more control over dictation. No Python runtime is required.

| What's new | What it means |
|---|---|
| ⚡ Persistent local TinyASR worker | Repeat phrases reuse loaded models. Windows CI measured median 0.34 s warm vs 0.62 s cold on paired public clips (~45% lower inference time); first phrase still cold. |
| 🎛️ Four-page dashboard | General, Output, History and Labs; movable compact overlay retained. |
| ⌨️ Flexible bindings | Custom keys/chords, side buttons, hold, toggle and double-tap. Esc cancels; focus changes prevent unintended insertion. |
| 🌐 RU / EN / UK | Language from the active keyboard layout or fixed selection. TinyASR is bundled; optional Whisper Turbo uses compatible Vulkan GPUs or CPU. |
| 🔏 Privacy-first extras | Local optional history (off by default), retention and app profiles; no clipboard replacement. Safe optional voice commands. |

**Release gate:** 45 ordinary tests, paired normal/quiet speech, GUI renders, verified installer and portable files, real installed GUI dictation via virtual microphone on Windows Server 2022 and 2025, including fresh install, Phoenix upgrade and uninstall. Physical microphone behavior and GPU performance may vary. The installer is unsigned.

## 🇷🇺 Что нового

- Новый интерфейс с четырьмя разделами и привычной компактной плавающей панелью.
- TinyASR держит модель в памяти между фразами: медиана **0,34 с вместо 0,62 с** на Windows CI. Первое распознавание по-прежнему включает загрузку модели.
- Свои клавиши, сочетания, удержание, переключение и двойное нажатие. Отмена по Esc; текст не отправляется в другое окно.
- Русский, английский и украинский по раскладке. TinyASR работает офлайн сразу после установки; Whisper Turbo с Vulkan/CPU доступен отдельно.
- Локальная история и профили приложений, опциональные безопасные команды, сохранение буфера обмена.
- Полный сценарий записи и вставки проверяется на двух виртуалках с реальным виртуальным микрофоном, включая очень тихую речь, 2 бинда и отмену.


---

### 1.4.9.0 — PHOENIX

- Restored the familiar 549×946 settings design and 270×50 floating overlay.
- Corrected quiet speech handling with bounded, clip-safe gain; empty recognition is now explicitly reported.
- Custom keys and chords, mouse side buttons, microphone test, speech-language selection, optional voice controls.
- Bundled offline Telegram TinyASR assets; optional Whisper Vulkan/CPU and vocabulary prompt.
- Restored text output options: trailing space, Enter and subtle audio cues. Clipboard is preserved.
- 24 ordinary automated tests, eight real RU/EN normal/quiet recognitions, native test-window hotkey and Unicode insertion, clean installation and uninstall.
- Known limits: no complete CUDA/model catalog; automatic startup and auto-update checks unavailable; no guarantee for every physical microphone.

### 1.4.9.0 — ФЕНИКС

- Возвращены исходные настройки SMART и компактная плавающая панель.
- Исправлено распознавание тихой речи; понятная диагностика вместо молчаливого «успеха».
- Свои клавиши, сочетания и боковые кнопки мыши; тест микрофона; выбор языка и движка.
- TinyASR полностью локальный и уже в установщике; опциональный Whisper Vulkan/CPU со словарём-подсказкой.
- Пробел, Enter и сигналы после записи; содержимое буфера обмена сохраняется.
- Проверены 24 автоматических теста, 8 распознаваний RU/EN обычной и тихой речи, хоткей и вставка в тестовое окно, установка и удаление. Конкретный физический микрофон требует отдельной проверки.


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

- Rust 1.5.0 Preview — initial Rust/TinyASR implementation, CLI and prototype pill (superseded and removed from Releases).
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
