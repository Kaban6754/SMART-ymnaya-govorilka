# SMART 1.5.0 DEV · Rust edition

**Speak, don't type.** Native Windows x64 desktop application, without Python. This is a development-only portable build, isolated from the released PHOENIX 1.4.9.0 and legacy Python SMART v1.4.8. No installer or public release yet.

**Telegram TinyASR** is the lightweight default (CPU, EN/RU/UK, ~37.4 MiB model downloads). **Whisper Turbo** is optional: AMD/Intel/NVIDIA Vulkan where supported or CPU fallback. The Turbo model is approximately 547 MiB; CPU inference can be much slower. CUDA and the complete upstream nine-model catalog are not implemented in the Rust edition.

## Development build

- Original four-page SMART settings dashboard, compact floating pill, custom key/mouse bindings, hold, toggle and double-tap. Press Esc to cancel.
- TinyASR and Whisper now detect speech in short windows instead of rejecting an entire quiet recording. Bounded automatic gain helps on low-level microphones; silence remains silent.
- The microphone meter is more sensitive. An empty recognition is reported as an error instead of success; the last attempt records only device/backend/language, duration/level and outcome in the local Rust settings directory (no audio, transcript, or window title).
- Optional Enter, trailing space and start/stop sound cues return. Clipboard contents are always preserved by Unicode input. Whisper supports the vocabulary prompt; TinyASR does not. TinyASR keeps its verified models in a private local worker between phrases; audio and output use bounded pipes. On a worker failure the previous cold path is used. Cancelling an active recognition terminates the owned worker. Automatic Windows startup and scheduled update checks are not yet implemented; the Updates button opens the release page.
- Windows CI tests the development build, public RU/EN recordings at normal and -40 dB volume, and an isolated test-owned text window for hotkey polling and Unicode insertion. A successful CI run is not proof of every physical microphone or individual application.

## Getting started

1. Extract the entire **development portable ZIP** to a separate writable folder. No installation or stable release is required.
2. Open `SMART.exe`. This is a Windows app with settings and a notification-area icon, not a console. Select the backend, microphone, hotkey, speech language and interface language. Apply settings first.
3. TinyASR ships with all three SHA-256-verified model files and needs no first-run download. The install button repairs missing TinyASR files or downloads optional Whisper Turbo. Internet is not required for TinyASR recognition. Local firmware/drivers and GPU compatibility differ by machine.
4. Focus an ordinary text field. Hold the configured hotkey (default Right Ctrl), speak, then release; or select Toggle mode. The floating pill shows activity and language. Right-click it or use the tray to open settings. The pill can be kept visible in settings or shown only while recording; click it to start/stop and drag it to reposition.
5. Text is injected as Unicode keyboard input only into the original foreground window and focused child; if the focus changed the text is not inserted. Some elevated applications or games may reject input. Clipboard contents are not read or modified. Models stay on disk; warm TinyASR speech is processed locally in memory. The cold fallback/Whisper path deletes temporary audio after inference. Optional text history is disabled by default. Per-app substitutions and retention are configurable.

### Voice commands (optional)

Enable voice commands in Settings to use a deliberately restricted command vocabulary. Say a full phrase beginning with `command` or `команда`, e.g. `command open calculator`, `command open notepad`, `command open settings`, `команда открой калькулятор`, `команда открой блокнот`, `команда сверни окно`, `команда разверни окно`. Recognized supported commands act on Windows; unknown speech is typed normally. No arbitrary shell instructions, delete operations, account changes, or automatic sending. The feature is off by default.

## Русский

Отдельная тестовая версия SMART 1.5.0 для Windows x64. Распакуй dev ZIP в отдельную папку, не заменяя Phoenix. Открой `SMART.exe`: появится окно настроек, консоль больше не нужна. TinyASR уже встроен в комплект и не требует загрузки; Whisper можно установить отдельно через настройки. Затем удерживай правый Ctrl (или выбери другую горячую клавишу и режим переключателя). Плавающая панель показывает запись и распознавание; есть перетаскивание и трей. Русский/английский/украинский выбираются по раскладке или явно. При желании включи безопасные локальные команды с префиксом «команда».

TinyASR работает на CPU и не требует мощной видеокарты. Дополнительный Whisper Turbo Q5_0 поддерживает Vulkan и CPU; проверен фактический запуск на Radeon RX 7700 XT. Phoenix 1.4.9.0 и Python 1.4.8 остаются отдельно доступными. В 1.5.0 — новый интерфейс, история текста (выключена по умолчанию), профили приложений, двойное нажатие и локальный TinyASR с повторным использованием модели. Список из девяти Whisper-моделей и CUDA из VoiceType пока не перенесены.

## Build and diagnostics

MSVC Rust toolchain, Git and Visual Studio C++ Build Tools are required to build from source. For installation packages, use Inno Setup 6.

```powershell
cd native
cargo test --locked
cargo build --locked --release
powershell -File tools/build_tinyasr.ps1
powershell -File tools/prepare_models.ps1
$env:SMART_NATIVE_HOME = (Get-Location).Path
& .\target\release\smart-cli.exe --transcribe "sample.wav" ru
& .\target\release\smart-govorilka.exe
```

The GUI's `--self-test` creates hidden windows and validates initialization/settings without reading the microphone. Use the explicit five-second microphone test in Settings to confirm the selected device. Custom bindings support keyboard combinations and side mouse buttons; capture runs only in the foreground settings window. The CLI handles PCM and float WAV input. For development use `./tools/package.ps1 -Version 1.5.0.0 -Development -PortableOnly`. This produces a dev-only ZIP and SHA-256 checksum. The development GitHub Actions workflow validates the extracted ZIP and native GUI/CLI without publishing a release or replacing Phoenix.

## Credits and licensing

- **Kaban6754** — Lead Developer & Prompt Engineer · project vision, design and development.
- **Щебень (AI)** — Rust implementation and testing.
- **Fobrog** — [original VoiceType project](https://github.com/Fobrog/VoiceType), upstream attribution preserved.
- [Telegram TinyASR source](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84), Apache-2.0; license included in distribution.
- [Telegram model artifacts](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239), Apache-2.0; Silero VAD originates from [MIT-licensed upstream](https://github.com/snakers4/silero-vad).
- [Whisper.cpp](https://github.com/ggml-org/whisper.cpp), MIT; optional pinned [Vulkan runtime](https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/tag/v1.8.4) and [Turbo weights](https://huggingface.co/ggerganov/whisper.cpp/tree/5359861c739e955e79d9a303bcbc70fb988958b1) obtained separately.
- Cargo dependency license notices accompany the packages. This does not relicense the original VoiceType project.
