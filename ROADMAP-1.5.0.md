# SMART 1.5.0 — development brief

**Source:** PHOENIX 1.4.9.0, release commit 02e4e133fa66b073ecce312a4e06840fe48e24eb. This development branch is separate. No released binary, legacy Python version, or existing settings are modified.

## Design

Original SMART desktop experience: a spacious dark settings dashboard with four views, mint status accent, compact floating dictation overlay, obvious microphone and recognition states. Inspired by the interaction patterns in [Hex](https://github.com/anomalyco/hex), not copied branding or assets. Hex is MIT-licensed; any reused code must retain attribution.

- **General:** real microphone test, model/device/language, arbitrary hotkey and hold/toggle/double-tap.
- **Output:** clipboard-preserving insertion, optional Enter/space, speech hints and app-specific text profiles.
- **History:** optional local text history, search, retention, explicit clear, recent-phrase recovery.
- **Labs:** opt-in allowlisted voice commands and experimental controls, never arbitrary shell execution.

## First vertical slice

1. Preserve verified PHOENIX recognition (including quiet speech) and native keyboard/Unicode insertion.
2. New settings navigation and independent developer configuration directory.
3. Deterministic hotkey state tests, with Escape cancellation and modifier conflict protection.
4. Offline history, off by default; never persist audio. Local opt-in profile dictionary.
5. Clean CI unit tests + explicit synthetic hotkey window/Unicode insertion + real RU/EN sample recognition. No publication.

## Persistent TinyASR worker (development milestone)

- A private, framed stdin/stdout process keeps verified TinyASR models and language detection in memory between phrases. Every phrase has a fresh decoder, not a shared transcription context. No network listener and no intermediate audio/text files in the warm path.
- Desktop dictation uses this path and falls back to the existing one-shot recognizer on a failed worker; Escape cancellation kills only the owned worker and never falls back or inserts stale text.
- Benchmark on an independent Linux CPU with the same pinned public Russian/English WAV fixtures: median after first phrase **0.361 s** versus **0.779 s** per cold request (4 paired samples; about 54% lower latency, 2.16x faster). Transcriptions matched exactly, including Russian speech attenuated by 40 dB. First request remains cold. On Windows CI the 4 warm pairs measured **0.347 s** vs **0.604 s** cold (43% lower latency); crash fallback, cancellation and repeated RU/EN output passed. Twelve alternating Linux worker requests stayed within 81-88 MiB RSS after loading both models. These are CPU runner results, not an RX 7700 XT or a real microphone test.

## Later milestones

Benchmark live streaming and memory use with TinyASR/Whisper before adopting; compare cold/warm latency, cancellation, Russian/English quality and GPU/CPU fallback. Add real user-visible feedback for missing devices, no speech and failed insertion. A release must have its version-specific installer, clean install/upgrade/uninstall tests, verified digests and evidence of real functionality. No claim of stable before acceptance.

**Privacy:** local settings and text history only when user opts in; no audio retention or network transcription; text history retention configurable, clear available. User is free to disable/remove history. No arbitrary computer commands.

## Native interface previews (development build)

![General](docs/1.5.0/general.png)
![Output](docs/1.5.0/output.png)
![History](docs/1.5.0/history.png)
![Labs](docs/1.5.0/labs.png)

These are actual hidden Win32 settings-window renders, not mockups. All four pages are validated by a native self-test. A preview is not a stable release.

