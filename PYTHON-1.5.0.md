# SMART Python 1.5.0 — parallel edition / Параллельная версия

This branch ports the user-facing functionality of SMART Rust 1.5.0 to the existing Python/PySide application. The Rust desktop binaries and release tags are unchanged. The Python client uses the **same hash-verified native Telegram TinyASR helper** for fast offline RU/EN/UK; the UI, device selection, hotkeys and controller remain Python. Existing Whisper CUDA, Vulkan and CPU functionality is retained. The Python speech fallback is never an implicit cloud request.

- General / Output / History / Labs dashboard with the compact movable overlay.
- Keyboard-layout language including Ukrainian, fallback priority, manual languages (Whisper supports more).
- Custom key/chord and mouse side buttons, hold/toggle/double-tap and Escape cancellation; Unicode insertion targets the original focused control without modifying the clipboard.
- Opt-in local history, retention, search, copy and clear; dictionary with per-executable profiles, explicit built-in voice commands. Native EDIT password controls are excluded from history. Browser password fields may not expose native password metadata; disable history for sensitive use.
- TinyASR models and helper packaged from SHA-256 verified Rust 1.5.0 asset (no internet needed on first launch). Whisper models are optional downloads.
- Dark installer and portable ZIP. Existing Python configuration is preserved on upgrade. Both editions must not listen to the same hotkey simultaneously.

## Проверка / Validation

The branch is a **candidate**, not a stable release until Windows acceptance passes. The workflow tests Python logic, real RU/EN speech including quiet input, packaged GUI screenshots, installation and virtual microphone/hotkey/insertion on disposable Windows 2022 and 2025 machines. Physical microphone and hardware GPU behavior are not inferred from VM results. Existing releases remain intact.
