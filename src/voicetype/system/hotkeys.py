"""Global Windows hotkey listener supporting hold (push-to-talk), toggle, and capture."""

from __future__ import annotations

import ctypes
import sys
import threading
import time
from typing import Callable, Optional, Set

from pynput import keyboard, mouse

# Mapping from pynput Key enum to stable canonical token names
_SPECIAL_KEY_MAP = {
    keyboard.Key.ctrl: "ctrl",
    keyboard.Key.ctrl_l: "ctrl_l",
    keyboard.Key.ctrl_r: "ctrl_r",
    keyboard.Key.alt: "alt",
    keyboard.Key.alt_l: "alt_l",
    keyboard.Key.alt_r: "alt_r",
    keyboard.Key.alt_gr: "alt_r",
    keyboard.Key.shift: "shift",
    keyboard.Key.shift_l: "shift_l",
    keyboard.Key.shift_r: "shift_r",
    keyboard.Key.cmd: "win",
    keyboard.Key.cmd_l: "win",
    keyboard.Key.cmd_r: "win",
    keyboard.Key.space: "space",
    keyboard.Key.tab: "tab",
    keyboard.Key.enter: "enter",
    keyboard.Key.backspace: "backspace",
    keyboard.Key.up: "up",
    keyboard.Key.down: "down",
    keyboard.Key.left: "left",
    keyboard.Key.right: "right",
    keyboard.Key.caps_lock: "caps_lock",
    keyboard.Key.esc: "esc",
    keyboard.Key.insert: "insert",
    keyboard.Key.delete: "delete",
    keyboard.Key.home: "home",
    keyboard.Key.end: "end",
    keyboard.Key.page_up: "page_up",
    keyboard.Key.page_down: "page_down",
    keyboard.Key.pause: "pause",
    keyboard.Key.scroll_lock: "scroll_lock",
    keyboard.Key.print_screen: "print_screen",
    keyboard.Key.f1: "f1",
    keyboard.Key.f2: "f2",
    keyboard.Key.f3: "f3",
    keyboard.Key.f4: "f4",
    keyboard.Key.f5: "f5",
    keyboard.Key.f6: "f6",
    keyboard.Key.f7: "f7",
    keyboard.Key.f8: "f8",
    keyboard.Key.f9: "f9",
    keyboard.Key.f10: "f10",
    keyboard.Key.f11: "f11",
    keyboard.Key.f12: "f12",
}

# Windows VK codes for non-letter punctuation keys (layout-independent!)
_VK_PUNCT_MAP = {
    0xC0: "`",
    0xBD: "-",
    0xBB: "=",
    0xDB: "[",
    0xDD: "]",
    0xDC: "\\",
    0xBA: ";",
    0xDE: "'",
    0xBC: ",",
    0xBE: ".",
    0xBF: "/",
    0x60: "num0",
    0x61: "num1",
    0x62: "num2",
    0x63: "num3",
    0x64: "num4",
    0x65: "num5",
    0x66: "num6",
    0x67: "num7",
    0x68: "num8",
    0x69: "num9",
}

_MODIFIER_TOKENS = {"ctrl", "ctrl_l", "ctrl_r", "alt", "alt_l", "alt_r", "shift", "shift_l", "shift_r", "win"}

_DISPLAY_NAMES = {
    "ctrl": "Ctrl",
    "ctrl_l": "Левый Ctrl",
    "ctrl_r": "Правый Ctrl",
    "alt": "Alt",
    "alt_l": "Левый Alt",
    "alt_r": "Правый Alt",
    "shift": "Shift",
    "shift_l": "Левый Shift",
    "shift_r": "Правый Shift",
    "win": "Win",
    "space": "Пробел",
    "tab": "Tab",
    "enter": "Enter",
    "backspace": "Backspace",
    "up": "Вверх",
    "down": "Вниз",
    "left": "Влево",
    "right": "Вправо",
    "caps_lock": "Caps Lock",
    "esc": "Esc",
    "insert": "Insert",
    "delete": "Delete",
    "pause": "Pause",
    "scroll_lock": "Scroll Lock",
    "print_screen": "Print Screen",
    "`": "~ (Ё)",
}


_TOKEN_TO_VK = {
    "ctrl": 0x11,
    "ctrl_l": 0xA2,
    "ctrl_r": 0xA3,
    "alt": 0x12,
    "alt_l": 0xA4,
    "alt_r": 0xA5,
    "shift": 0x10,
    "shift_l": 0xA0,
    "shift_r": 0xA1,
    "win": 0x5B,
    "space": 0x20,
    "mouse_x1": 0x05,
    "mouse_x2": 0x06,
}


def key_to_token(key) -> Optional[str]:
    """Normalize a pynput key event to a layout-independent canonical string token."""
    if isinstance(key, str):
        return key
    if key in _SPECIAL_KEY_MAP:
        return _SPECIAL_KEY_MAP[key]

    vk = getattr(key, "vk", None)
    if vk is not None:
        if 0x41 <= vk <= 0x5A:  # A..Z
            return chr(vk).lower()
        if 0x30 <= vk <= 0x39:  # 0..9
            return chr(vk)
        if 0x70 <= vk <= 0x7B:  # F1..F12
            return f"f{vk - 0x6F}"
        if vk in _VK_PUNCT_MAP:
            return _VK_PUNCT_MAP[vk]

    ch = getattr(key, "char", None)
    if ch and ch.isprintable():
        return ch.lower()
    if vk is not None:
        return f"vk_{vk}"
    return None


def _generic_modifier(token: str) -> str:
    if token in ("ctrl_l", "ctrl_r"):
        return "ctrl"
    if token in ("alt_l", "alt_r"):
        return "alt"
    if token in ("shift_l", "shift_r"):
        return "shift"
    return token


def parse_hotkey(hotkey_str: str) -> Set[str]:
    parts = [p.strip().lower() for p in hotkey_str.split("+") if p.strip()]
    return set(parts)


def format_hotkey(hotkey_str: str) -> str:
    parts = [p.strip().lower() for p in hotkey_str.split("+") if p.strip()]
    if not parts:
        return "Не задана"
    order = {"ctrl": 0, "ctrl_l": 0, "ctrl_r": 0, "alt": 1, "alt_l": 1, "alt_r": 1, "shift": 2, "shift_l": 2, "shift_r": 2, "win": 3}
    parts.sort(key=lambda t: (order.get(t, 10), t))
    pretty = [_DISPLAY_NAMES.get(p, p.upper()) for p in parts]
    return " + ".join(pretty)


def _matches_target(pressed: Set[str], target: Set[str]) -> bool:
    """Check whether all keys in `target` are currently pressed.

    Supports both side-specific modifiers (e.g. `ctrl_r`) and generic modifiers (`ctrl`).
    """
    if not target:
        return False
    generic_pressed = {_generic_modifier(k) for k in pressed}
    for req in target:
        if req in ("ctrl", "alt", "shift"):
            if req not in generic_pressed:
                return False
        else:
            if req not in pressed:
                return False
    # For single-key hotkeys (like ctrl_r), make sure no OTHER key is held (avoid triggering on Ctrl+C!)
    if len(target) == 1:
        only = next(iter(target))
        allowed = {only}
        if only in ("ctrl_l", "ctrl_r"):
            allowed.add("ctrl")
        elif only in ("alt_l", "alt_r"):
            allowed.add("alt")
        elif only in ("shift_l", "shift_r"):
            allowed.add("shift")
        if not pressed.issubset(allowed):
            return False
    return True


class GlobalHotkeyManager:
    """Listens globally for the configured hotkey and fires hold/toggle callbacks."""

    def __init__(
        self,
        hotkey: str,
        mode: str,
        on_press_start: Callable[[], None],
        on_release_stop: Callable[[], None],
        on_toggle: Callable[[], None],
        on_cancel: Optional[Callable[[], None]] = None,
        verify_win32_state: bool = True,
    ) -> None:
        self._lock = threading.Lock()
        self._target: Set[str] = parse_hotkey(hotkey)
        self._mode: str = mode  # "hold" or "toggle"
        self._on_press_start = on_press_start
        self._on_release_stop = on_release_stop
        self._on_toggle = on_toggle
        self._on_cancel = on_cancel
        self._verify_win32_state = verify_win32_state

        self._pressed: Set[str] = set()
        self._token_vks: dict[str, int] = {}
        self._active: bool = False
        self._paused: bool = False
        self._listener: Optional[keyboard.Listener] = None
        self._mouse_listener = None
        self._last_tap = 0.0

    def update(self, hotkey: str, mode: str) -> None:
        with self._lock:
            self._target = parse_hotkey(hotkey)
            self._mode = mode
            self._pressed.clear()
            self._token_vks.clear()
            self._active = False
            self._last_tap = 0.0

    def set_paused(self, paused: bool) -> None:
        with self._lock:
            self._paused = paused
            self._pressed.clear()
            self._token_vks.clear()
            self._active = False
            self._last_tap = 0.0

    def start(self) -> None:
        if self._listener is not None:
            return
        self._listener = keyboard.Listener(
            on_press=self._handle_press,
            on_release=self._handle_release,
        )
        self._listener.daemon = True
        self._listener.start()
        def mouse_click(x, y, button, pressed):
            tok = {"x1": "mouse_x1", "x2": "mouse_x2"}.get(getattr(button, "name", ""))
            if tok:
                (self._handle_press if pressed else self._handle_release)(tok)
        self._mouse_listener = mouse.Listener(on_click=mouse_click)
        self._mouse_listener.daemon = True
        self._mouse_listener.start()

    def stop(self) -> None:
        if self._mouse_listener is not None:
            self._mouse_listener.stop()
            self._mouse_listener = None
        if self._listener is not None:
            try:
                self._listener.stop()
            except Exception:
                pass
            self._listener = None

    def _prune_stale_keys(self) -> None:
        """Drop keys whose release event was lost by Windows (UAC / Win+L / elevated apps)."""
        if not self._verify_win32_state or sys.platform != "win32":
            return
        user32 = ctypes.windll.user32
        for tok in list(self._pressed):
            vk = self._token_vks.get(tok)
            if vk is not None and not (user32.GetAsyncKeyState(vk) & 0x8000):
                self._pressed.discard(tok)
                self._token_vks.pop(tok, None)
        if self._active and not _matches_target(self._pressed, self._target):
            self._active = False

    def _handle_press(self, key) -> None:
        token = key_to_token(key)
        if not token:
            return

        vk = getattr(key, "vk", None)
        if vk is None:
            vk = _TOKEN_TO_VK.get(token)

        fire_start = False
        fire_toggle = False
        fire_cancel = False

        with self._lock:
            if self._paused:
                return
            if token == "esc" and token not in self._target:
                self._last_tap = 0.0
                if self._on_cancel:
                    self._on_cancel()
                return
            self._prune_stale_keys()
            if token in self._pressed:
                return
            self._pressed.add(token)
            if vk is not None:
                self._token_vks[token] = int(vk)
            if not self._active and _matches_target(self._pressed, self._target):
                self._active = True
                if self._mode == "hold":
                    fire_start = True
                elif self._mode == "double_tap":
                    now = time.monotonic()
                    if self._last_tap and now - self._last_tap <= 0.45:
                        self._last_tap = 0.0
                        fire_toggle = True
                    else:
                        self._last_tap = now
                else:
                    fire_toggle = True
            elif (
                self._active
                and self._mode == "hold"
                and len(self._target) == 1
                and not _matches_target(self._pressed, self._target)
            ):
                self._active = False
                fire_cancel = True

        if fire_start:
            self._on_press_start()
        elif fire_toggle:
            self._on_toggle()
        elif fire_cancel and self._on_cancel:
            self._on_cancel()

    def _handle_release(self, key) -> None:
        token = key_to_token(key)
        if not token:
            return

        fire_stop = False

        with self._lock:
            self._pressed.discard(token)
            self._token_vks.pop(token, None)
            # Also clear generic/side twin just in case Windows sends paired release
            if token == "ctrl":
                for twin in ("ctrl_l", "ctrl_r"):
                    self._pressed.discard(twin)
                    self._token_vks.pop(twin, None)
            elif token == "alt":
                for twin in ("alt_l", "alt_r"):
                    self._pressed.discard(twin)
                    self._token_vks.pop(twin, None)
            elif token == "shift":
                for twin in ("shift_l", "shift_r"):
                    self._pressed.discard(twin)
                    self._token_vks.pop(twin, None)

            if self._active and not _matches_target(self._pressed, self._target):
                self._active = False
                if self._mode == "hold" and not self._paused:
                    fire_stop = True

        if fire_stop:
            self._on_release_stop()
