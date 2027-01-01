"""Entry point for VoiceType — local GPU voice typing for any Windows input field."""

from __future__ import annotations

import ctypes
import logging
from logging.handlers import RotatingFileHandler
import sys
import time
from pathlib import Path

# Ensure project root is on sys.path even when launched from elsewhere
IS_FROZEN = bool(getattr(sys, "frozen", False))
SRC_DIR = Path(__file__).resolve().parent
PROJECT_DIR = Path(sys.executable).resolve().parent if IS_FROZEN else SRC_DIR.parent
if not IS_FROZEN and str(SRC_DIR) not in sys.path:
    sys.path.insert(0, str(SRC_DIR))

# Register CUDA/cuDNN DLLs BEFORE any native library loads
from voicetype.core.cuda import register_cuda_dlls  # noqa: E402

register_cuda_dlls()

from PySide6.QtCore import Qt  # noqa: E402
from PySide6.QtWidgets import QApplication, QMessageBox  # noqa: E402

from voicetype import APP_NAME  # noqa: E402
from voicetype.app import VoiceController  # noqa: E402

LOG_PATH = PROJECT_DIR / "voicetype.log"
MUTEX_NAME = "Global\\SMARTYmnayaGovorilkaSingleInstanceMutex_v1"
ERROR_ALREADY_EXISTS = 183


def _setup_logging() -> None:
    handlers: list[logging.Handler] = [
        RotatingFileHandler(
            LOG_PATH,
            maxBytes=1_000_000,
            backupCount=1,
            encoding="utf-8",
        )
    ]
    if sys.stdout is not None:
        handlers.append(logging.StreamHandler(sys.stdout))
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s [%(levelname)s] %(name)s: %(message)s",
        handlers=handlers,
    )


def _acquire_single_instance_mutex(wait_seconds: float = 0.0):
    kernel32 = ctypes.windll.kernel32
    deadline = time.monotonic() + max(0.0, wait_seconds)
    while True:
        handle = kernel32.CreateMutexW(None, False, MUTEX_NAME)
        if kernel32.GetLastError() != ERROR_ALREADY_EXISTS:
            return handle
        if handle:
            kernel32.CloseHandle(handle)
        if time.monotonic() >= deadline:
            return None
        time.sleep(0.15)


def main() -> int:
    _setup_logging()
    log = logging.getLogger("voicetype")

    if "--self-test" in sys.argv[1:]:
        import numpy as np
        from voicetype.config import AppConfig
        from voicetype.ui.settings_dialog import SettingsDialog
        from voicetype.core.tinyasr import TinyASRWorker
        app = QApplication(sys.argv)
        worker = TinyASRWorker(PROJECT_DIR)
        try:
            worker.warm()
            assert worker.recognize(np.zeros(16000, dtype=np.float32), "ru")[0] == ""
            dialog = SettingsDialog(AppConfig(), "Telegram TinyASR • CPU")
            dialog.show()
            app.processEvents()
            capture = next((v.split("=", 1)[1] for v in sys.argv if v.startswith("--capture-dir=")), "")
            if capture:
                from PySide6.QtWidgets import QTabWidget
                directory = Path(capture)
                directory.mkdir(parents=True, exist_ok=True)
                tabs = dialog.findChild(QTabWidget)
                for i in range(tabs.count()):
                    tabs.setCurrentIndex(i)
                    app.processEvents()
                    if not dialog.grab().save(str(directory / f"python-page-{i}.png")):
                        raise RuntimeError("Screenshot failed")
            dialog.close()
            app.processEvents()
            return 0
        finally:
            worker.close()
    is_restarting = "--restarting" in sys.argv[1:]
    mutex = _acquire_single_instance_mutex(wait_seconds=8.0 if is_restarting else 0.0)
    if mutex is None:
        app = QApplication(sys.argv)
        QMessageBox.information(
            None,
            APP_NAME,
            f"{APP_NAME} уже запущен!\nПроверь значок микрофона в трее (возле часов) или плавающую кнопку на экране.",
        )
        return 0

    try:
        QApplication.setHighDpiScaleFactorRoundingPolicy(
            Qt.HighDpiScaleFactorRoundingPolicy.PassThrough
        )
    except Exception:
        pass

    app = QApplication(sys.argv)
    app.setApplicationName(APP_NAME)
    app.setQuitOnLastWindowClosed(False)

    log.info("Starting %s from %s", APP_NAME, PROJECT_DIR)
    controller = VoiceController(app)  # noqa: F841

    rc = app.exec()
    ctypes.windll.kernel32.CloseHandle(mutex)
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
