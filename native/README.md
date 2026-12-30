# SMART ymnaya govorilka · Rust preview

Native Windows x64 development preview (1.5.0). The stable Python 1.4.8
release remains available and unchanged. This is a new Windows Rust client,
not a wrapper that starts Python.

## Run the portable ZIP

1. Extract the entire archive into a writable folder.
2. Run **Install-models.cmd** once. It downloads the pinned Telegram
   TinyASR multilingual model, VAD and language detector (about 37.4 MiB
   compressed). Each download is checked against its SHA-256 before extraction.
3. Run **SMART.exe**, focus a normal text field, hold the right Ctrl key,
   speak, then release it. The floating overlay displays the input language
   and status. Close its console to exit.
4. The text is sent as Unicode keyboard input to the original foreground
   window only if that window is still active. The clipboard is never read
   or modified. Elevated windows and some applications can reject input.

The target application's keyboard layout selects Russian, English or
Ukrainian at press time. The runtime runs locally on CPU; no recordings or
transcripts are sent over the network. AMD, Intel and NVIDIA graphics
hardware is not required. Unlike the stable Whisper Vulkan backend, this
TinyASR preview does not use GPU acceleration.

This preview uses the default Windows microphone at 16 kHz/mono and has a
two-minute recording cap. Right Ctrl still behaves as a normal modifier.
The hotkey cannot yet be customized; there is no settings UI, tray control,
microphone selector, GPU backend, updater or Android client. Model weights
are loaded for each transcription. Live microphone, global hotkey, graphical
overlay and target-window insertion need an interactive Windows acceptance
test. Offline WAV recognition in English and Russian was verified.

## Build from source

Install the MSVC Rust toolchain, Git and Visual Studio C++ Build Tools, then:
 
```powershell
cd native
cargo test --locked
cargo build --locked --release
powershell -File tools/build_tinyasr.ps1
powershell -File tools/prepare_models.ps1
$env:SMART_NATIVE_HOME = (Get-Location).Path
& .\target\release\smart-govorilka.exe --transcribe "sample.wav" ru
& .\target\release\smart-govorilka.exe
```

The WAV command accepts PCM16 or float32 mono/stereo WAV, resampled to
16 kHz. Languages: en, ru, uk, auto (en/ru/uk). No live microphone is required
for the WAV command. The graphical client runs only on Windows.

Build a portable archive using `tools/package.ps1`. The GitHub workflow
**Windows Rust preview** is manual; it uploads its ZIP as a workflow
artifact and does not create tags or releases. It must not be used to replace
the stable release.

## Attribution and licensing

- Kaban6754 — Lead Developer & Prompt Engineer
- Щебень — Rust client implementation and testing
- Fobrog — original VoiceType project and attribution retained in root README.
- Telegram TinyASR: [upstream pinned source](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84), Apache-2.0. Its license accompanies the compiled adapter.
- [Telegram model artifacts](https://huggingface.co/TelegramMessenger/TinyASR/tree/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239), Apache-2.0 as declared by the upstream model repository; Silero VAD is obtained from the Telegram model repository and originates from [Silero VAD (MIT)](https://github.com/snakers4/silero-vad).
  Model files are not included in the ZIP; the setup script fetches them.
- windows-sys / windows-targets are offered under MIT or Apache-2.0.
  This preview uses the MIT terms; the dependency MIT notices accompany the ZIP.
- This does not relicense the original VoiceType project.
