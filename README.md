<div align="center">

# 🎙️ SMART ymnaya govorilka

**English** · [Русский](README.ru.md)

### Fast, offline voice typing into Windows input fields
### Быстрый офлайн-голосовой ввод в Windows

**Speak, don't type.**

Local voice typing for Windows: hold a key, speak, release.  
Your text appears in the active application.

[![Windows](https://img.shields.io/badge/WINDOWS-10%20%2F%2011%20X64-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0)
[![Rust Release](https://img.shields.io/badge/RUST-1.5.0-6366F1?style=for-the-badge&logo=rust&logoColor=white)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0)
[![Downloads](https://img.shields.io/github/downloads/Kaban6754/SMART-ymnaya-govorilka/total?style=for-the-badge&color=10B981)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases)
[![GPU](https://img.shields.io/badge/ENGINE-TINYASR%20CPU%20%7C%20WHISPER%20VULKAN-F59E0B?style=for-the-badge)](https://github.com/Kaban6754/SMART-ymnaya-govorilka/tree/main/native)
[![Privacy](https://img.shields.io/badge/PRIVACY-LOCAL%20RECOGNITION-22C55E?style=for-the-badge)](#privacy)

### [⬇ Download SMART 1.5.0 — Dark Installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0.1/SMART-1.5.0.1-rust-setup-win-x64.exe)

[Installer revision & SHA-256](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.5.0.1) · ~42 MB · VM verified · [Portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0/SMART-1.5.0.0-rust-win-x64.zip) · [Changelog](CHANGELOG.md).

**Previous Rust:** [PHOENIX 1.4.9.0](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.4.9.0). **Legacy Python edition:** [v1.4.8 installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/v1.4.8/SMARTYmnayaGovorilka_Setup.exe) (91.1 MB) retained separately.

[Features](#features) · [Quick start](#quick-start) · [Settings](#settings) · [Credits](#credits) · [Website](https://kaban6754.github.io/SMART-ymnaya-govorilka/en.html)

![SMART 1.5 settings dashboard](docs/1.5.0/general.png)

*Actual SMART 1.5.0 release screenshot.*

</div>

---

## Features

**No oversized windows while you're dictating.** A compact floating overlay shows your audio waveform, recording timer and recognition state.

| | |
| --- | --- |
| **⌨️ Three languages, one hotkey** | The target window's keyboard layout selects Russian, English or Ukrainian recognition. |
| **🎙️ Talk instead of typing** | Hold Right Ctrl, say your phrase and release to insert the text into the active field. |
| **⚡ AMD support** | TinyASR CPU, and optional Whisper.cpp Vulkan for compatible GPUs. |
| **🔒 Local speech recognition** | Audio stays on your device. TinyASR models are bundled; only optional Whisper requires a download. |
| **🛠️ Flexible workflow** | Configurable hotkey, hold or toggle mode, microphone and model selection. Optional voice commands. |

### Recognition acceleration

| Mode | Recommended for |
| --- | --- |
| **Auto** | Automatically select a supported GPU with CPU fallback. |
| **GPU Vulkan** | AMD Radeon, Intel and compatible Vulkan devices. |
| **TinyASR CPU** | Lightweight default; no GPU required. |
| **CPU** | Systems without a supported GPU. |

Tested on **AMD Radeon RX 7700 XT**: an 11-second English clip was recognized in 7.70 seconds using Whisper Vulkan; TinyASR CPU took 0.63 s. This is a single test, not a universal performance guarantee.

## New in 1.5.0
- **Faster repeated dictation:** TinyASR keeps models loaded in a private local worker. Windows CI measured median 0.34 s warm versus 0.62 s cold, on paired public clips.
- **New dashboard:** General, Output, History and Labs; configurable bindings with hold, toggle and double-tap.
- **Local history and app profiles:** opt-in history, retention and custom substitutions.
- **Full-loop acceptance:** actual GUI, virtual microphone, keyboard-layout selection, text insertion and cancellation tested on Windows Server 2022 and 2025.

<details><summary>More settings screenshots</summary>

![Output](docs/1.5.0/output.png)
![History](docs/1.5.0/history.png)
![Labs](docs/1.5.0/labs.png)

</details>

## Dark setup

![Actual English SMART dark installer](docs/installer-1.5.0.1/english-welcome.png)

Installer 1.5.0.1 is a themed revision with byte-identical SMART 1.5.0 application files. Tested on clean install and upgrade.

## Quick start

**Recommended: [download the Rust 1.5.0 Windows installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.5.0.1/SMART-1.5.0.1-rust-setup-win-x64.exe).**

Close previous SMART instances, run the installer, open SMART, select your microphone and hotkey, then save. Version 1.5 uses a separate settings profile; old settings and optional downloaded models remain. The installer is unsigned; verify the checksum. Default TinyASR is bundled and ready offline; optional Whisper Turbo needs a separate download.

**Run the legacy Python edition from source** (alternative):

1. Install Python 3.11+ and download this fork.
2. Run `scripts/install_dev.bat` to prepare the environment.
3. Open **`Запустить SMART ymnaya govorilka.vbs`** (Launch SMART).
4. Place the cursor in a text field, hold <kbd>Right Ctrl</kbd>, speak and release.

You can also click the floating overlay to start recording and press its white stop button to finish.

> For AMD/Intel, select **Auto** or **GPU Vulkan**. On the first run, Whisper.cpp runtime and the model will be downloaded (large-v3-turbo Q5 ≈ 547 MiB). Vulkan video memory is released after each dictation.

## Settings

<div align="center">

<img src="docs/1.5.0/output.png" alt="Actual SMART settings: hotkeys, microphone, models and language" width="460">

*Actual 1.5.0 text output settings.*

</div>

- Drag the floating overlay to move it.
- Right-click to open settings and quick actions.
- Set a recognition language manually or use keyboard-layout detection.
- Choose your model and GPU/CPU mode.

## Privacy

Audio is processed locally. Vulkan uses a temporary WAV file that is deleted after recognition. The [Whisper.cpp Vulkan runtime](https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/tag/v1.8.4) is downloaded with SHA-256 verification. The original VoiceType and Python SMART installations and settings are unaffected. The Rust client does not yet include CUDA, the full upstream model catalog or an integrated updater. CI validates native hotkey polling and Unicode insertion in a test-owned window, plus normal and quiet speech. Physical microphone behavior may differ. If recording fails, check Windows microphone privacy access for desktop applications.

## New in Rust

[Changelog](CHANGELOG.md) · [Native source and detailed instructions](native/README.md).

## Credits

- **[Kaban6754](https://github.com/Kaban6754)** — **Lead Developer & Prompt Engineer**, SMART's creator and project lead, defining the concept, architecture and features.
- **Щебень (AI)** — overlay design, RU/EN keyboard-layout mode, Vulkan support, testing and documentation.
- **[Fobrog](https://github.com/Fobrog)** — creator of the original [VoiceType](https://github.com/Fobrog/VoiceType), the foundation of this fork.

SMART is an independent fork inspired by Skydive's compact interface. It is not affiliated with OpenAI and does not use OpenAI's branding.
