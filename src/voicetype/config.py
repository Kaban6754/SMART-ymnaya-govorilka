"""Configuration persistence for VoiceType."""

from __future__ import annotations

import json
import os
import sys
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Optional

IS_FROZEN = bool(getattr(sys, "frozen", False))
APP_DIR = Path(sys.executable).resolve().parent if IS_FROZEN else Path(__file__).resolve().parent.parent.parent
CONFIG_PATH = APP_DIR / "config.json"
MODELS_DIR = APP_DIR / "models"
CUDA_LIBS_DIR = APP_DIR / "cuda_libs"


@dataclass
class AppConfig:
    # Hotkey & trigger settings
    hotkey: str = "ctrl_r"              # Default: Right Ctrl (works in RU & EN, no conflicts)
    trigger_mode: str = "hold"          # "hold" (push-to-talk) or "toggle" (click start/stop)
    show_floating_button: bool = True
    floating_mode: str = "always"       # "always", "recording" (auto-hide when idle), "hidden"
    floating_x: Optional[int] = None
    floating_y: Optional[int] = None

    # Speech recognition settings
    model_size: str = "tinyasr"  # large-v3-turbo, medium, small, base
    device: str = "auto"                # "auto", "cuda", "vulkan", "cpu"
    compute_type: str = "auto"          # "auto", "float16", "int8_float16", "int8"
    language: str = "keyboard_layout"   # RU/EN from target window, or manual/auto
    priority_language: str = "ru"       # Unknown layout fallback for keyboard mode
    initial_prompt: str = ""            # Optional vocabulary hint (names, terms)
    idle_unload_minutes: int = 5        # Auto-unload from VRAM/RAM after N min idle (0 = never)

    # Audio settings
    input_device: Optional[int] = None  # None = system default microphone
    input_device_name: str = ""         # Saved name to re-match if device indices shift
    sound_effects: bool = True          # Subtle start/stop feedback tones

    # Text insertion settings
    auto_enter: bool = False            # Press Enter after inserting text
    trailing_space: bool = False        # Append a space after inserted text
    restore_clipboard: bool = True      # Restore previous clipboard text after paste
    paste_delay_ms: int = 80            # Small delay before Ctrl+V

    # Local 1.5 extras (disabled until explicitly selected)
    history_enabled: bool = False
    history_days: int = 7
    profiles_enabled: bool = False
    voice_commands: bool = False

    # System & updates settings
    autostart: bool = False             # Launch with Windows
    auto_check_updates: bool = False     # Check GitHub Releases on startup
    github_repo: str = ""               # Optional override ("owner/repo")

    @classmethod
    def load(cls, path: Path = CONFIG_PATH) -> "AppConfig":
        if not path.exists():
            cfg = cls()
            cfg.save(path)
            return cfg
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            valid_fields = {f.name for f in cls.__dataclass_fields__.values()}
            filtered = {k: v for k, v in data.items() if k in valid_fields}
            return cls(**filtered)
        except Exception:
            return cls()

    def save(self, path: Path = CONFIG_PATH) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_suffix(".tmp")
        tmp.write_text(
            json.dumps(asdict(self), ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
        os.replace(tmp, path)
