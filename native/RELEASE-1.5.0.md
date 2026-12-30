# 🎙️ SMART 1.5.0 · Rust

**Speak, don't type. / Говори, а не печатай.**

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

## 📦 Download / Скачать

- **SMART-1.5.0.0-rust-setup-win-x64.exe** — Windows installer / установщик.
- **SMART-1.5.0.0-rust-win-x64.zip** — portable version / без установки.
- **SMART-1.5.0.0-rust-SHA256SUMS.txt** — verify the files / контрольные суммы.

Close previous SMART instances before installation. The Rust installer upgrades its application files; Python remains separate, Phoenix and DEV settings remain untouched. Version 1.5 has a new settings profile. Select your microphone and hotkey after updating. If Windows reports microphone access failure, allow desktop microphone access in Windows privacy settings.

Установщик без цифровой подписи. Старые релизы [PHOENIX](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.4.9.0) и [Python v1.4.8](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/v1.4.8) доступны отдельно. CUDA, полный каталог Whisper, автоматический запуск и автоматическое обновление пока не реализованы в Rust.

**Kaban6754** — Lead Developer & Prompt Engineer · **Щебень** — Rust implementation and testing · **Fobrog** — original VoiceType.
