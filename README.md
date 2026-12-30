<div align="center">

# SMART ymnaya govorilka

**English** · [Русский](README.ru.md)

**Speak, don't type.**

Local voice typing for Windows: hold a key, speak, release.  
Your text appears in the active application.

![SMART's compact dictation overlay and its states](preview.png)

**WINDOWS 10/11** · **RU / EN** · **AMD / NVIDIA / INTEL** · **LOCAL WHISPER**

### [⬇ Download SMART v1.4.8 for Windows](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/v1.4.8/SMARTYmnayaGovorilka_Setup.exe)

[Release & SHA-256](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/v1.4.8) · 91.1 MB · 32 tests passed in GitHub Actions.

**Experimental:** [Rust 1.5.0 Preview](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-preview-1.5.0) · [Download ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-preview-1.5.0/SMART-1.5.0-rust-preview-win-x64.zip) · Telegram TinyASR (CPU, offline, EN/RU/UK; models downloaded separately).

[Features](#features) · [Quick start](#quick-start) · [Settings](#settings) · [Credits](#credits) · [Website](https://kaban6754.github.io/SMART-ymnaya-govorilka/en.html)

</div>

---

## Features

**No oversized windows while you're dictating.** A compact floating overlay shows your audio waveform, recording timer and recognition state.

| | |
| --- | --- |
| **⌨️ Two languages, one hotkey** | The target window's keyboard layout selects Russian or English recognition. |
| **🎙️ Talk instead of typing** | Hold Right Ctrl, say your phrase and release to insert the text into the active field. |
| **⚡ AMD support** | Whisper.cpp Vulkan for compatible AMD and Intel GPUs; CUDA for NVIDIA. |
| **🔒 Local speech recognition** | Audio stays on your device. Internet access is required for the initial model/runtime download. |
| **🛠️ Flexible workflow** | Configurable hotkey, hold or toggle mode, microphone and model selection. |

### Recognition acceleration

| Mode | Recommended for |
| --- | --- |
| **Auto** | Automatically select a supported GPU with CPU fallback. |
| **GPU Vulkan** | AMD Radeon, Intel and compatible Vulkan devices. |
| **CUDA** | NVIDIA GPUs with a compatible CUDA environment. |
| **CPU** | Systems without a supported GPU. |

Tested on **AMD Radeon RX 7700 XT**: an 11-second English clip was recognized in 7.4 seconds including model loading. This is a single test, not a universal performance guarantee.

## Quick start

**Recommended: [download the Windows v1.4.8 installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/v1.4.8/SMARTYmnayaGovorilka_Setup.exe).**

Run `SMARTYmnayaGovorilka_Setup.exe`, choose an installation folder and open SMART. The app downloads the selected runtime and model on first use.

**Run from source** (alternative):

1. Install Python 3.11+ and download this fork.
2. Run `scripts/install_dev.bat` to prepare the environment.
3. Open **`Запустить SMART ymnaya govorilka.vbs`** (Launch SMART).
4. Place the cursor in a text field, hold <kbd>Right Ctrl</kbd>, speak and release.

You can also click the floating overlay to start recording and press its white stop button to finish.

> For AMD/Intel, select **Auto** or **GPU Vulkan**. On the first run, Whisper.cpp runtime and the model will be downloaded (large-v3-turbo Q5 ≈ 547 MiB). Vulkan video memory is released after each dictation.

## Settings

<div align="center">

<img src="settings-preview.png" alt="Actual SMART settings: hotkeys, microphone, models and language" width="460">

*Screenshots show real application widgets in the Russian interface, rendered without microphone access. English and Russian speech recognition are supported.*

</div>

- Drag the floating overlay to move it.
- Right-click to open settings and quick actions.
- Set a recognition language manually or use keyboard-layout detection.
- Choose your model and GPU/CPU mode.

## Privacy

Audio is processed locally. Vulkan uses a temporary WAV file that is deleted after recognition. The [Whisper.cpp Vulkan runtime](https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/tag/v1.8.4) is downloaded with SHA-256 verification. The release installer checks SMART's repository for updates; the unbuilt source version keeps its updater disabled. The original VoiceType installation and settings are unaffected.

## Credits

- **[Kaban6754](https://github.com/Kaban6754)** — **Lead Developer & Prompt Engineer**, SMART's creator and project lead, defining the concept, architecture and features.
- **Щебень (AI)** — overlay design, RU/EN keyboard-layout mode, Vulkan support, testing and documentation.
- **[Fobrog](https://github.com/Fobrog)** — creator of the original [VoiceType](https://github.com/Fobrog/VoiceType), the foundation of this fork.

SMART is an independent fork inspired by Skydive's compact interface. It is not affiliated with OpenAI and does not use OpenAI's branding.
