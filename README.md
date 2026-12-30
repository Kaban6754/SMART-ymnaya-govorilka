<div align="center">

# SMART ymnaya govorilka

**English** · [Русский](README.ru.md)

**Speak, don't type.**

Native offline voice typing for Windows 10/11 x64.

**1.4.8.9 RUST · TINYASR · WHISPER VULKAN · VOICE COMMANDS**

### [⬇ Download SMART 1.4.8.9 Rust installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-setup-win-x64.exe)

[Portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-win-x64.zip) · [Release & SHA-256](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/rust-1.4.8.9) · [Changelog](CHANGELOG.md) · [Website](https://kaban6754.github.io/SMART-ymnaya-govorilka/en.html)

2.76 MB installer · models downloaded separately · 14 tests passed

</div>

---

## What's new

| Feature | Native Rust edition |
| --- | --- |
| **Desktop experience** | Settings, tray, draggable floating pill, recording timer and audio level. No console or Python runtime. |
| **Speech engines** | Telegram TinyASR CPU by default; optional Whisper Turbo Vulkan with CPU fallback. |
| **Languages** | RU / EN / UK, keyboard-layout detection, automatic or manual language and priority fallback. |
| **Voice control** | Optional allowlisted Windows actions: calculator, notepad, settings and window management. |
| **Privacy** | Local inference, no clipboard read/modify, insertion only into the original focused target. |

## Quick start

1. Download and run the [native Windows installer](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-setup-win-x64.exe) or extract the [portable ZIP](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/rust-1.4.8.9/SMART-1.4.8.9-rust-win-x64.zip).
2. Open SMART, select a backend and microphone, apply settings, then click **Install selected model**.
3. Focus a text field and hold **Right Ctrl** (or your chosen key); speak and release.
4. For voice commands, enable them in Settings and say `command open calculator` or `command minimize window`.

[Full native instructions and model details](native/README.md).

## Models & performance

TinyASR downloads about 37.4 MiB. The optional Whisper large-v3-turbo Q5_0 model is ~547 MiB, plus runtime. On one 11-second English clip, local TinyASR CPU took 0.63 s and Whisper Vulkan on RX 7700 XT took 7.70 s. Results vary. Live microphone, global hotkey and insertion still need interactive acceptance testing. CUDA and the complete upstream nine-model catalog are not yet available in Rust.

## Legacy Python edition

[Download v1.4.8](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/download/v1.4.8/SMARTYmnayaGovorilka_Setup.exe) · [Release notes](https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases/tag/v1.4.8). The native installer does not overwrite the legacy version.

![Legacy Python v1.4.8 floating overlay](preview.png)

*The legacy Python interface is shown for reference. It is not a screenshot of the new Rust GUI.*

<details><summary>Legacy Python settings screenshot</summary>

<img src="settings-preview.png" alt="Legacy Python v1.4.8 settings" width="460">

</details>

## Credits

- **[Kaban6754](https://github.com/Kaban6754)** — **Lead Developer & Prompt Engineer**, SMART's creator and project lead, defining concept, architecture and features.
- **Щебень (AI)** — Rust implementation, design, testing and documentation.
- **[Fobrog](https://github.com/Fobrog)** — creator of the original [VoiceType](https://github.com/Fobrog/VoiceType).

SMART is an independent fork inspired by Skydive's compact interface. It is not affiliated with OpenAI.
