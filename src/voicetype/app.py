"""Main application controller coordinating hotkeys, audio, Whisper, VRAM auto-unload, updates, UI, and injection."""

from __future__ import annotations

import logging
import threading
import time
from typing import List, Optional

from PySide6.QtCore import QObject, QPoint, QTimer, Signal
from PySide6.QtWidgets import QApplication, QMessageBox, QProgressDialog

from voicetype import APP_NAME, APP_VERSION, GITHUB_REPO
from voicetype.core.audio import AudioRecorder, play_cue, resolve_device_index
from voicetype.config import APP_DIR, IS_FROZEN, AppConfig
from voicetype.core.extras import History, Profiles
from voicetype.system.hotkeys import GlobalHotkeyManager, format_hotkey
from voicetype.system.text_input import (
    get_foreground_hwnd,
    resolve_dictation_language,
    inject_text,
    is_valid_target_hwnd,
    set_autostart,
    focus_hwnd, app_basename, native_password_field, inject_unicode, voice_command,
)
from voicetype.core.speech import WhisperTranscriber
from voicetype.ui.floating_button import FloatingMicButton
from voicetype.ui.settings_dialog import SettingsDialog
from voicetype.ui.tray import VoiceTray
from voicetype.system.uninstall import delete_whisper_models, format_size, schedule_self_uninstall
from voicetype.system.updater import UpdateInfo, check_for_update, download_and_launch_installer

log = logging.getLogger("voicetype")


class VoiceController(QObject):
    """Thread-safe Qt controller wiring all VoiceType subsystems together."""

    # Cross-thread signals (from pynput / audio / worker threads into Qt main thread)
    _sig_start_recording = Signal()
    _sig_stop_recording = Signal()
    _sig_cancel_recording = Signal()
    _sig_toggle_recording = Signal()
    _sig_audio_level = Signal(float)
    _sig_model_status = Signal(str)
    _sig_model_ready = Signal(str, bool)  # (backend_label, show_toast)
    _sig_model_error = Signal(str)
    _sig_transcription_status = Signal(str)
    _sig_transcription_done = Signal(str, float, str)
    _sig_transcription_error = Signal(str)
    _sig_update_found = Signal(object, bool)       # (UpdateInfo | None, manual)
    _sig_update_error = Signal(str, bool)          # (err, manual)
    _sig_update_progress = Signal(int)
    _sig_update_launched = Signal()

    def __init__(self, app: QApplication) -> None:
        super().__init__()
        self._app = app
        self._config = AppConfig.load()
        self._history: List[str] = []
        try:
            self._saved_history = History(APP_DIR / "history-python.json", self._config.history_enabled, self._config.history_days)
        except (OSError, ValueError):
            self._config.history_enabled = False
            self._saved_history = History(APP_DIR / "history-python.json")
        self._cancel = threading.Event()
        self._record_target = 0
        self._record_focus = 0
        self._record_app = ""
        self._record_private = False
        self._state: str = "loading"
        self._target_hwnd: Optional[int] = None
        self._settings_dialog: Optional[SettingsDialog] = None
        self._update_progress_dlg: Optional[QProgressDialog] = None
        self._transcribing: bool = False
        self._recording_started_at: float = 0.0
        self._recording_language: str = "auto"
        self._last_activity: float = time.monotonic()

        # Core components
        device_idx = resolve_device_index(self._config.input_device, self._config.input_device_name)
        self._recorder = AudioRecorder(
            device=device_idx,
            on_level=lambda lvl: self._sig_audio_level.emit(lvl),
        )
        self._transcriber = WhisperTranscriber()

        # UI: Floating button + System tray
        self._floating = FloatingMicButton(hotkey_label=format_hotkey(self._config.hotkey))
        self._floating.restore_position(self._config.floating_x, self._config.floating_y)
        self._floating.clicked.connect(self._on_floating_clicked)
        self._floating.hide_requested.connect(self._on_floating_hide_clicked)
        self._floating.flash_finished.connect(self._on_flash_finished)
        self._floating.right_clicked.connect(self._on_floating_right_click)
        self._floating.position_changed.connect(self._on_floating_moved)

        self._tray = VoiceTray(
            on_toggle_recording=self.toggle_recording,
            on_open_settings=self.open_settings,
            on_toggle_floating=self.toggle_floating_visibility,
            on_set_floating_mode=self.set_floating_mode,
            on_toggle_auto_enter=self.toggle_auto_enter,
            on_unload_vram=lambda: self.unload_model_now(auto=False),
            on_check_updates=lambda: self.check_updates_async(manual=True),
            on_replay_history=self._replay_history_item,
            on_quit=self.shutdown,
            parent=self,
        )
        self._tray.show()
        self._sync_floating_visibility()

        # Wire cross-thread signals
        self._sig_start_recording.connect(self.start_recording)
        self._sig_stop_recording.connect(self.stop_recording_and_transcribe)
        self._sig_cancel_recording.connect(self.cancel_recording)
        self._sig_toggle_recording.connect(self.toggle_recording)
        self._sig_audio_level.connect(self._floating.set_audio_level)
        self._sig_model_status.connect(self._on_model_status)
        self._sig_model_ready.connect(self._on_model_ready)
        self._sig_model_error.connect(self._on_model_error)
        self._sig_transcription_status.connect(self._on_transcription_status)
        self._sig_transcription_done.connect(self._on_transcription_done)
        self._sig_transcription_error.connect(self._on_transcription_error)
        self._sig_update_found.connect(self._on_update_check_result)
        self._sig_update_error.connect(self._on_update_check_error)
        self._sig_update_progress.connect(self._on_update_download_progress)
        self._sig_update_launched.connect(self._on_update_installer_launched)

        # Global hotkey manager
        self._hotkeys = GlobalHotkeyManager(
            hotkey=self._config.hotkey,
            mode=self._config.trigger_mode,
            on_press_start=lambda: self._sig_start_recording.emit(),
            on_release_stop=lambda: self._sig_stop_recording.emit(),
            on_toggle=lambda: self._sig_toggle_recording.emit(),
            on_cancel=lambda: self._sig_cancel_recording.emit(),
        )
        self._hotkeys.start()

        # Track last external active window ONLY after history has items (zero idle polling on boot)
        self._fg_timer = QTimer(self)
        self._fg_timer.setInterval(1500)
        self._fg_timer.timeout.connect(self._track_external_foreground)

        # Idle VRAM auto-unload watchdog (checks every 15s while model is loaded or recording)
        self._idle_timer = QTimer(self)
        self._idle_timer.setInterval(15_000)
        self._idle_timer.timeout.connect(self._check_idle_unload)
        self._idle_timer.start()

        # Begin loading Whisper model asynchronously
        self._load_model_async(show_toast=True, skip_warmup=False)

        # Background GitHub update check (after 8 seconds)
        if self._config.auto_check_updates and self._effective_github_repo():
            QTimer.singleShot(8_000, lambda: self.check_updates_async(manual=False))

    def _effective_github_repo(self) -> str:
        return (self._config.github_repo or GITHUB_REPO or "").strip()

    def _own_hwnds(self) -> tuple[int, ...]:
        hwnds = [int(self._floating.winId())]
        if self._settings_dialog is not None:
            try:
                hwnds.append(int(self._settings_dialog.winId()))
            except Exception:
                pass
        return tuple(hwnds)

    def _effective_floating_mode(self) -> str:
        if self._config.floating_mode in ("always", "recording", "hidden"):
            return self._config.floating_mode
        return "always" if self._config.show_floating_button else "hidden"

    def _sync_floating_visibility(self) -> None:
        mode = self._effective_floating_mode()
        if mode == "always":
            should_show = True
        elif mode == "recording":
            should_show = self._state != "idle"
        else:
            should_show = False

        if should_show:
            if not self._floating.isVisible():
                self._floating.show()
        else:
            if self._floating.isVisible():
                self._floating.hide()

        self._tray.sync_checks(mode, self._floating.isVisible(), self._config.auto_enter)
        self._tray.set_unload_enabled(self._transcriber.is_loaded)

    def _set_ui_state(self, state: str, short_msg: str = "", flash_ms: int = 0) -> None:
        self._state = state
        log.info("State: %s", state)
        self._floating.set_state(state, short_msg, flash_ms=flash_ms)
        self._sync_floating_visibility()

        hk = format_hotkey(self._config.hotkey)
        mode_ru = "удержание" if self._config.trigger_mode == "hold" else "переключение"
        backend = self._transcriber.backend_label

        if state == "loading":
            status_line = short_msg or "Загрузка модели..."
            tooltip = f"{APP_NAME} — {status_line}"
        elif state == "recording":
            status_line = "Идёт запись голоса..."
            tooltip = f"{APP_NAME} — Запись... ({hk})"
        elif state == "transcribing":
            status_line = short_msg or "Распознавание речи..."
            tooltip = f"{APP_NAME} — {status_line}"
        elif state == "error":
            status_line = f"Ошибка: {short_msg}"
            tooltip = f"{APP_NAME} — {status_line}"
        else:
            status_line = f"Готов • {backend}"
            tooltip = f"{APP_NAME} — Готов ({hk}, {mode_ru})\n{backend}"

        self._tray.set_state(state, tooltip, status_line)

    # --- Model loading & VRAM auto-unload ---

    def _load_model_async(self, *, show_toast: bool = False, skip_warmup: bool = False, silent_ui: bool = False) -> None:
        if not silent_ui:
            self._set_ui_state("loading", "Загрузка ИИ...")

        model_size = self._config.model_size
        device = self._config.device
        compute_type = self._config.compute_type

        def worker() -> None:
            try:
                backend = self._transcriber.load(
                    model_size=model_size,
                    device=device,
                    compute_type=compute_type,
                    on_status=(None if silent_ui else (lambda s: self._sig_model_status.emit(s))),
                    skip_warmup=skip_warmup,
                )
                self._sig_model_ready.emit(backend, show_toast)
            except Exception as exc:
                log.exception("Failed to load Whisper model")
                self._sig_model_error.emit(str(exc))

        threading.Thread(target=worker, daemon=True).start()

    def _on_model_status(self, msg: str) -> None:
        if self._recorder.is_recording or self._transcribing:
            return
        if "CUDA" in msg or "Распаковка" in msg:
            short = msg
        elif "Загрузка" in msg:
            short = "Загрузка ИИ..."
        else:
            short = msg
        self._set_ui_state("loading", short)

    def _on_model_ready(self, backend: str, show_toast: bool) -> None:
        log.info("Whisper ready: %s", backend)
        self._last_activity = time.monotonic()
        if not self._idle_timer.isActive():
            self._idle_timer.start()
        if not self._recorder.is_recording and not self._transcribing:
            self._set_ui_state("idle")
        else:
            self._tray.set_unload_enabled(True)

        if show_toast:
            hk = format_hotkey(self._config.hotkey)
            mode_hint = "удерживай" if self._config.trigger_mode == "hold" else "нажми"
            self._tray.showMessage(
                f"{APP_NAME} готов к работе",
                f"Нажми кнопку микрофона или {mode_hint} {hk} в любом поле ввода.\nДвижок: {backend}",
                self._tray.icon(),
                3500,
            )

    def _on_model_error(self, err: str) -> None:
        self._set_ui_state("error", "Ошибка модели", flash_ms=4000)
        self._tray.showMessage(
            f"{APP_NAME} — Ошибка загрузки модели",
            err[:220],
            self._tray.MessageIcon.Warning,
            5000,
        )

    def _track_external_foreground(self) -> None:
        fg = get_foreground_hwnd()
        if is_valid_target_hwnd(fg, self._own_hwnds()):
            self._target_hwnd = fg

    def _check_idle_unload(self) -> None:
        if self._recorder.is_recording and (time.monotonic() - self._recording_started_at) > 300.0:
            self.stop_recording_and_transcribe()
            return
        mins = int(self._config.idle_unload_minutes or 0)
        if mins <= 0:
            return
        if self._recorder.is_recording or self._transcribing or not self._transcriber.is_loaded:
            return
        idle_sec = time.monotonic() - self._last_activity
        if idle_sec >= mins * 60:
            self.unload_model_now(auto=True)

    def unload_model_now(self, *, auto: bool = False) -> None:
        if self._recorder.is_recording or self._transcribing:
            return
        if self._transcriber.unload():
            self._idle_timer.stop()
            self._set_ui_state("idle")
            if not auto:
                self._tray.showMessage(
                    f"{APP_NAME} — видеопамять освобождена",
                    "Модель выгружена из VRAM. При следующей записи она подгрузится автоматически, пока ты говоришь.",
                    self._tray.icon(),
                    3000,
                )

    # --- Recording & Transcription lifecycle ---

    def start_recording(self) -> None:
        if self._recorder.is_recording or self._transcribing:
            return

        # Allow instant recording even if model was auto-unloaded (parallel wake-up!)
        if not self._transcriber.is_loaded:
            if not self._transcriber.has_loaded_once:
                self._floating.set_state("loading", "Ждём модель...")
                return
            # Start reloading model in background WHILE the user speaks!
            if not self._transcriber.is_loading:
                self._load_model_async(show_toast=False, skip_warmup=True, silent_ui=True)

        # Snapshot the external window's layout at the start of this utterance.
        self._track_external_foreground()
        self._record_target = self._target_hwnd or 0
        if not is_valid_target_hwnd(self._record_target, self._own_hwnds()) or get_foreground_hwnd() != self._record_target:
            self._set_ui_state("error", "Выберите поле ввода", flash_ms=2200)
            return
        self._record_focus = focus_hwnd(self._record_target)
        self._record_private = native_password_field(self._record_focus)
        self._record_app = app_basename(self._record_target) if not self._record_private and (self._config.profiles_enabled or self._config.history_enabled) else ""
        self._cancel = threading.Event()
        self._recording_language = resolve_dictation_language(self._config.language, self._target_hwnd)
        if self._config.language == "keyboard_layout" and self._recording_language == "auto":
            self._recording_language = self._config.priority_language
        self._floating.set_language(self._recording_language)

        try:
            self._recorder.start()
        except Exception as exc:
            log.exception("Mic start failed")
            play_cue("error", self._config.sound_effects)
            self._set_ui_state("error", "Нет микрофона", flash_ms=2500)
            self._tray.showMessage(
                f"{APP_NAME} — Ошибка микрофона",
                f"Не удалось открыть микрофон: {exc}",
                self._tray.MessageIcon.Warning,
                4000,
            )
            return

        now = time.monotonic()
        self._recording_started_at = now
        self._last_activity = now
        if not self._idle_timer.isActive():
            self._idle_timer.start()
        play_cue("start", self._config.sound_effects)
        self._set_ui_state("recording")

    def cancel_recording(self) -> None:
        if self._transcribing:
            self._cancel.set()
            self._set_ui_state("transcribing", "Отмена...")
            return
        if not self._recorder.is_recording:
            return
        self._cancel.set()
        self._recorder.cancel()
        self._set_ui_state("idle")

    def stop_recording_and_transcribe(self) -> None:
        if not self._recorder.is_recording:
            return

        audio = self._recorder.stop()
        play_cue("stop", self._config.sound_effects)

        if audio.size < 3200:  # < 0.2 sec
            self._set_ui_state("idle")
            return

        self._transcribing = True
        self._last_activity = time.monotonic()
        initial_msg = "Просыпаюсь" if not self._transcriber.is_loaded else "Распознаю"
        self._set_ui_state("transcribing", initial_msg)

        lang = self._recording_language
        prompt = self._config.initial_prompt
        cancel = self._cancel

        def worker() -> None:
            try:
                if not self._transcriber.is_loaded:
                    if not self._transcriber.is_loading:
                        self._transcriber.load(
                            model_size=self._config.model_size,
                            device=self._config.device,
                            compute_type=self._config.compute_type,
                            skip_warmup=True,
                        )
                    else:
                        self._transcriber.wait_until_loaded()
                    self._sig_transcription_status.emit("Распознаю")

                res = self._transcriber.transcribe(audio, language=lang, initial_prompt=prompt, cancel=cancel)
                self._sig_transcription_done.emit(res.text, res.elapsed_sec, res.language)
            except Exception as exc:
                log.exception("Transcription error")
                self._sig_transcription_error.emit(str(exc))

        threading.Thread(target=worker, daemon=True).start()

    def _on_transcription_status(self, msg: str) -> None:
        if self._transcribing:
            self._set_ui_state("transcribing", msg)

    def toggle_recording(self) -> None:
        if self._recorder.is_recording:
            self.stop_recording_and_transcribe()
        else:
            self.start_recording()

    def _on_floating_clicked(self) -> None:
        self.toggle_recording()

    def _on_floating_right_click(self, global_pos: QPoint) -> None:
        self._track_external_foreground()
        self._tray.context_menu().popup(global_pos)

    def _on_floating_moved(self, x: int, y: int) -> None:
        self._config.floating_x = x
        self._config.floating_y = y
        self._config.save()

    def _on_transcription_done(self, text: str, elapsed: float, lang: str) -> None:
        self._transcribing = False
        self._last_activity = time.monotonic()
        if self._cancel.is_set():
            self._set_ui_state("idle")
            return
        if not text:
            self._set_ui_state("error", "Речь не обнаружена", flash_ms=1800)
            return
        cfg = self._config
        target, focus = self._record_target, self._record_focus
        if (get_foreground_hwnd() != target or focus_hwnd(target) != focus
                or not is_valid_target_hwnd(target, self._own_hwnds())):
            self._set_ui_state("error", "Фокус изменился", flash_ms=1800)
            return
        try:
            if cfg.voice_commands and not self._record_private and voice_command(text, target):
                self._set_ui_state("done", "Команда выполнена", flash_ms=1300)
                return
            if cfg.profiles_enabled and not self._record_private:
                path = APP_DIR / "profiles-python.txt"
                if path.exists():
                    if path.stat().st_size > 65536:
                        raise ValueError("Dictionary exceeds 64 KiB")
                    text = Profiles(path.read_text(encoding="utf-8-sig")).apply(text, self._record_app)
            if not inject_unicode(text, target, focus, trailing_space=cfg.trailing_space,
                                  auto_enter=cfg.auto_enter, cancel=self._cancel):
                self._set_ui_state("error", "Вставка отменена", flash_ms=2000)
                return
        except (OSError, ValueError, RuntimeError) as exc:
            self._set_ui_state("error", str(exc)[:65], flash_ms=2600)
            return
        if not self._record_private:
            self._add_history(text)
            try:
                self._saved_history.record(text, self._record_app)
            except OSError:
                self._tray.showMessage(APP_NAME, "Не удалось сохранить историю")
        log.info("Transcribed in %.2fs (lang=%s, chars=%d)", elapsed, lang or "auto", len(text))
        play_cue("done", cfg.sound_effects)
        self._set_ui_state("done", "Вставлено", flash_ms=1300)

    def _on_transcription_error(self, err: str) -> None:
        self._transcribing = False
        if self._cancel.is_set():
            self._set_ui_state("idle")
            return
        play_cue("error", self._config.sound_effects)
        self._set_ui_state("error", "Ошибка ИИ", flash_ms=2600)
        self._tray.showMessage(
            f"{APP_NAME} — Ошибка распознавания",
            err[:220],
            self._tray.MessageIcon.Warning,
            4000,
        )

    def _clear_recent_history(self):
        self._history.clear()
        self._tray.update_history([])

    def _add_history(self, text: str) -> None:
        if text in self._history:
            self._history.remove(text)
        self._history.insert(0, text)
        self._history = self._history[:(12 if self._config.history_enabled else 1)]
        self._tray.update_history(self._history)
        if not self._fg_timer.isActive():
            self._fg_timer.start()

    def _replay_history_item(self, text: str) -> None:
        cfg = self._config
        target = self._target_hwnd
        own = self._own_hwnds()
        threading.Thread(
            target=lambda: inject_text(
                text,
                auto_enter=cfg.auto_enter,
                trailing_space=cfg.trailing_space,
                restore_clipboard=cfg.restore_clipboard,
                paste_delay_ms=120,
                target_hwnd=target,
                own_hwnds=own,
                force_restore_target=True,
            ),
            daemon=True,
        ).start()
        self._set_ui_state("done", "Вставлено", flash_ms=1100)

    # --- Floating visibility & quick toggles ---

    def _on_flash_finished(self) -> None:
        if self._state in ("done", "error"):
            self._set_ui_state("idle")

    def _on_floating_hide_clicked(self) -> None:
        self.set_floating_mode("hidden", notify=True)

    def set_floating_mode(self, mode: str, notify: bool = False) -> None:
        self._config.floating_mode = mode
        self._config.show_floating_button = mode != "hidden"
        self._config.save()
        self._sync_floating_visibility()
        if notify and mode == "hidden":
            hk = format_hotkey(self._config.hotkey)
            self._tray.showMessage(
                f"{APP_NAME} — кнопка скрыта",
                f"Голосовой ввод продолжает работать по клавише {hk}.\nКликни по значку в трее, чтобы вернуть кнопку.",
                self._tray.icon(),
                3000,
            )

    def toggle_floating_visibility(self) -> None:
        if self._floating.isVisible() and self._effective_floating_mode() == "always":
            self.set_floating_mode("hidden")
        elif self._effective_floating_mode() == "hidden":
            self.set_floating_mode("always")
        elif self._floating.isVisible():
            self.set_floating_mode("hidden")
        else:
            self.set_floating_mode("always")

    def toggle_auto_enter(self) -> None:
        self._config.auto_enter = not self._config.auto_enter
        self._config.save()
        self._sync_floating_visibility()

    # --- GitHub Auto-Updater ---

    def check_updates_async(self, *, manual: bool = False) -> None:
        repo = self._effective_github_repo()
        if not repo:
            if manual:
                QMessageBox.information(
                    self._settings_dialog,
                    f"{APP_NAME} — Обновления",
                    f"Текущая версия: v{APP_VERSION}\n\n"
                    "Автообновление подключается автоматически, когда проект выложен на GitHub "
                    "и собран через GitHub Actions (или когда указан GITHUB_REPO в src/voicetype/__init__.py).",
                )
            return

        def worker() -> None:
            try:
                info = check_for_update(
                    repo,
                    APP_VERSION,
                    project_dir=APP_DIR,
                    is_frozen=IS_FROZEN,
                )
                self._sig_update_found.emit(info, manual)
            except Exception as exc:
                log.warning("Update check failed: %s", exc)
                self._sig_update_error.emit(str(exc), manual)

        threading.Thread(target=worker, daemon=True).start()

    def _on_update_check_result(self, info: Optional[UpdateInfo], manual: bool) -> None:
        if info is None:
            if manual:
                QMessageBox.information(
                    self._settings_dialog,
                    f"{APP_NAME} — Обновления",
                    f"У вас уже установлена последняя версия (v{APP_VERSION}).",
                )
            return

        size_str = f" ({format_size(info.size_bytes)})" if info.size_bytes else ""
        notes_preview = f"\n\nЧто нового:\n{info.notes[:400]}" if info.notes else ""
        if info.kind == "restart":
            prompt = (
                f"Новая версия v{info.version} уже загружена в папку программы (сейчас запущена v{APP_VERSION}).\n"
                "Перезапустить SMART ymnaya govorilka сейчас, чтобы применить обновление?"
            )
        elif info.kind == "git":
            prompt = (
                f"Найдена новая версия: v{info.version} (у вас v{APP_VERSION}).\n"
                f"Обновить код из GitHub (git pull) и перезапустить?{notes_preview}\n\n"
                "Настройки и скачанные модели Whisper сохранятся."
            )
        else:
            prompt = (
                f"Найдена новая версия: v{info.version} (у вас v{APP_VERSION}).\n"
                f"Скачать и обновить автоматически{size_str}?{notes_preview}\n\n"
                "Настройки и скачанные модели Whisper сохранятся."
            )

        ans = QMessageBox.question(
            self._settings_dialog,
            f"Доступно обновление {APP_NAME}",
            prompt,
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
            QMessageBox.StandardButton.Yes,
        )
        if ans == QMessageBox.StandardButton.Yes:
            self._start_update_download(info)

    def _on_update_check_error(self, err: str, manual: bool) -> None:
        if self._update_progress_dlg is not None:
            self._update_progress_dlg.close()
            self._update_progress_dlg = None
        if manual:
            QMessageBox.warning(
                self._settings_dialog,
                f"{APP_NAME} — Ошибка проверки обновлений",
                f"Не удалось проверить обновления на GitHub:\n{err}",
            )

    def _start_update_download(self, info: UpdateInfo) -> None:
        if info.kind == "restart":
            label = f"Перезапуск {APP_NAME} (v{info.version})..."
        elif info.kind == "git":
            label = f"Обновление {APP_NAME} из GitHub (v{info.version})..."
        else:
            label = f"Скачивание {APP_NAME} v{info.version}..."
        dlg = QProgressDialog(label, None, 0, 100, self._settings_dialog)
        dlg.setWindowTitle(f"Обновление {APP_NAME}")
        dlg.setMinimumDuration(0)
        dlg.setValue(0)
        dlg.show()
        self._update_progress_dlg = dlg

        def worker() -> None:
            try:
                download_and_launch_installer(
                    info,
                    on_progress=lambda pct: self._sig_update_progress.emit(pct),
                    project_dir=APP_DIR,
                )
                self._sig_update_launched.emit()
            except Exception as exc:
                log.exception("Update download failed")
                self._sig_update_error.emit(str(exc), True)

        threading.Thread(target=worker, daemon=True).start()

    def _on_update_download_progress(self, pct: int) -> None:
        if self._update_progress_dlg is not None:
            self._update_progress_dlg.setValue(pct)

    def _on_update_installer_launched(self) -> None:
        if self._update_progress_dlg is not None:
            self._update_progress_dlg.close()
            self._update_progress_dlg = None
        self.shutdown()

    # --- Settings & Uninstall ---

    def open_settings(self) -> None:
        if self._settings_dialog is not None and self._settings_dialog.isVisible():
            self._settings_dialog.raise_()
            self._settings_dialog.activateWindow()
            return

        if self._transcribing:
            self.cancel_recording()
            return
        if self._recorder.is_recording:
            self.cancel_recording()
        self._hotkeys.set_paused(True)
        dlg = SettingsDialog(self._config, self._transcriber.backend_label, history=self._saved_history)
        self._settings_dialog = dlg
        dlg.config_saved.connect(self._apply_new_config)
        dlg.uninstall_requested.connect(self._handle_uninstall_request)
        dlg.history_cleared.connect(self._clear_recent_history)
        dlg.check_updates_requested.connect(lambda: self.check_updates_async(manual=True))
        dlg.finished.connect(self._on_settings_closed)
        dlg.show()
        dlg.raise_()
        dlg.activateWindow()

    def _on_settings_closed(self) -> None:
        self._settings_dialog = None
        self._hotkeys.set_paused(False)

    def _apply_new_config(self, new_cfg: AppConfig) -> None:
        old_model = self._config.model_size
        old_device = self._config.device

        new_cfg.floating_x = self._config.floating_x
        new_cfg.floating_y = self._config.floating_y
        self._config = new_cfg
        try:
            self._saved_history.configure(new_cfg.history_enabled, new_cfg.history_days)
        except (OSError, ValueError):
            new_cfg.history_enabled = False
            self._saved_history.configure(False, new_cfg.history_days)
        if not new_cfg.history_enabled:
            self._history = self._history[:1]
            self._tray.update_history(self._history)
        self._config.save()

        self._hotkeys.update(new_cfg.hotkey, new_cfg.trigger_mode)
        self._floating.set_hotkey_label(format_hotkey(new_cfg.hotkey))
        self._sync_floating_visibility()

        dev_idx = resolve_device_index(new_cfg.input_device, new_cfg.input_device_name)
        self._recorder.set_device(dev_idx)
        set_autostart(new_cfg.autostart, APP_DIR)

        if new_cfg.model_size != old_model or new_cfg.device != old_device:
            self._load_model_async(show_toast=False, skip_warmup=False)
        elif not self._transcriber.is_loading and not self._recorder.is_recording and not self._transcribing:
            self._set_ui_state("idle")

    def _handle_uninstall_request(self, remove_models: bool, remove_app_dir: bool) -> None:
        if remove_app_dir:
            schedule_self_uninstall(remove_models=remove_models, remove_app_dir=True)
            self.shutdown()
        elif remove_models:
            delete_whisper_models()
            self._tray.showMessage(
                f"{APP_NAME} — модели удалены",
                "Скачанные модели Whisper удалены с диска. При следующем запуске модель скачается заново.",
                self._tray.icon(),
                3500,
            )

    def shutdown(self) -> None:
        self._fg_timer.stop()
        self._idle_timer.stop()
        self._hotkeys.stop()
        self._cancel.set()
        self._recorder.cancel()
        self._transcriber.unload()
        self._tray.hide()
        self._floating.close()
        self._app.quit()
