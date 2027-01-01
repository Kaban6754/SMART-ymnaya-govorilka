"""Win32 clipboard & SendInput text injection (keyboard-layout independent) + autostart."""

from __future__ import annotations

import ctypes
import os
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path
from typing import Optional

import win32clipboard
import win32con

user32 = ctypes.windll.user32

# Virtual-key codes
VK_RETURN = 0x0D
VK_SHIFT = 0x10
VK_CONTROL = 0x11
VK_MENU = 0x12  # Alt
VK_LSHIFT = 0xA0
VK_RSHIFT = 0xA1
VK_LCONTROL = 0xA2
VK_RCONTROL = 0xA3
VK_LMENU = 0xA4
VK_RMENU = 0xA5
VK_LWIN = 0x5B
VK_RWIN = 0x5C
VK_V = 0x56

INPUT_KEYBOARD = 1
KEYEVENTF_KEYUP = 0x0002
MAPVK_VK_TO_VSC = 0

ULONG_PTR = ctypes.c_uint64 if ctypes.sizeof(ctypes.c_void_p) == 8 else ctypes.c_uint32


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wintypes.WORD),
        ("wScan", wintypes.WORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG),
        ("dy", wintypes.LONG),
        ("mouseData", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ULONG_PTR),
    ]


class HARDWAREINPUT(ctypes.Structure):
    _fields_ = [
        ("uMsg", wintypes.DWORD),
        ("wParamL", wintypes.WORD),
        ("wParamH", wintypes.WORD),
    ]


class _INPUT_UNION(ctypes.Union):
    _fields_ = [
        ("ki", KEYBDINPUT),
        ("mi", MOUSEINPUT),
        ("hi", HARDWAREINPUT),
    ]


class INPUT(ctypes.Structure):
    _fields_ = [
        ("type", wintypes.DWORD),
        ("union", _INPUT_UNION),
    ]


_MODIFIER_VKS = (
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
)

_restore_lock = threading.Lock()
_restore_generation = 0


def _is_vk_down(vk: int) -> bool:
    return bool(user32.GetAsyncKeyState(vk) & 0x8000)


def _make_key_input(vk: int, key_up: bool = False) -> INPUT:
    scan = user32.MapVirtualKeyW(vk, MAPVK_VK_TO_VSC)
    flags = KEYEVENTF_KEYUP if key_up else 0
    return INPUT(
        type=INPUT_KEYBOARD,
        union=_INPUT_UNION(
            ki=KEYBDINPUT(
                wVk=vk,
                wScan=scan,
                dwFlags=flags,
                time=0,
                dwExtraInfo=0,
            )
        ),
    )


def _send_inputs(items: list[INPUT]) -> None:
    arr = (INPUT * len(items))(*items)
    user32.SendInput(len(items), arr, ctypes.sizeof(INPUT))


def _release_held_modifiers(max_wait_sec: float = 0.25) -> None:
    """Wait briefly for user to finish lifting hotkey modifiers, then force-release any stuck ones."""
    deadline = time.perf_counter() + max_wait_sec
    while time.perf_counter() < deadline:
        if not any(_is_vk_down(vk) for vk in _MODIFIER_VKS):
            return
        time.sleep(0.015)

    ups = [_make_key_input(vk, key_up=True) for vk in _MODIFIER_VKS if _is_vk_down(vk)]
    if ups:
        _send_inputs(ups)
        time.sleep(0.02)


_SHELL_WINDOW_CLASSES = {
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "#32768",
    "Progman",
    "WorkerW",
}


def get_window_class_name(hwnd: int) -> str:
    if not hwnd or not user32.IsWindow(hwnd):
        return ""
    try:
        buf = ctypes.create_unicode_buffer(256)
        length = user32.GetClassNameW(hwnd, buf, 256)
        return buf.value if length > 0 else ""
    except Exception:
        return ""


def is_valid_target_hwnd(hwnd: int, own_hwnds: tuple[int, ...] = ()) -> bool:
    if not hwnd or hwnd in own_hwnds or not user32.IsWindow(hwnd):
        return False
    return get_window_class_name(hwnd) not in _SHELL_WINDOW_CLASSES


def snapshot_clipboard() -> tuple[str, object]:
    """Capture clipboard contents (empty, text, or image DIB) before temporary paste."""
    for _ in range(8):
        try:
            win32clipboard.OpenClipboard()
            try:
                if win32clipboard.CountClipboardFormats() == 0:
                    return ("empty", None)
                if win32clipboard.IsClipboardFormatAvailable(win32con.CF_UNICODETEXT):
                    data = win32clipboard.GetClipboardData(win32con.CF_UNICODETEXT)
                    return ("text", str(data) if data is not None else "")
                if win32clipboard.IsClipboardFormatAvailable(win32con.CF_DIB):
                    raw = win32clipboard.GetClipboardData(win32con.CF_DIB)
                    if isinstance(raw, (bytes, bytearray)) and len(raw) <= 32 * 1024 * 1024:
                        return ("dib", bytes(raw))
                return ("other", None)
            finally:
                win32clipboard.CloseClipboard()
        except Exception:
            time.sleep(0.015)
    return ("other", None)


def restore_clipboard_snapshot(snap: tuple[str, object]) -> None:
    """Restore a previously captured clipboard snapshot."""
    kind, data = snap
    if kind == "empty":
        for _ in range(8):
            try:
                win32clipboard.OpenClipboard()
                try:
                    win32clipboard.EmptyClipboard()
                    return
                finally:
                    win32clipboard.CloseClipboard()
            except Exception:
                time.sleep(0.015)
    elif kind == "text":
        set_clipboard_text(str(data))
    elif kind == "dib" and isinstance(data, bytes):
        for _ in range(8):
            try:
                win32clipboard.OpenClipboard()
                try:
                    win32clipboard.EmptyClipboard()
                    win32clipboard.SetClipboardData(win32con.CF_DIB, data)
                    return
                finally:
                    win32clipboard.CloseClipboard()
            except Exception:
                time.sleep(0.015)


def get_clipboard_text() -> Optional[str]:
    """Read CF_UNICODETEXT from clipboard with short retries if temporarily busy."""
    for _ in range(8):
        try:
            win32clipboard.OpenClipboard()
            try:
                if win32clipboard.IsClipboardFormatAvailable(win32con.CF_UNICODETEXT):
                    data = win32clipboard.GetClipboardData(win32con.CF_UNICODETEXT)
                    return str(data) if data is not None else None
                return None
            finally:
                win32clipboard.CloseClipboard()
        except Exception:
            time.sleep(0.015)
    return None


def set_clipboard_text(text: str) -> bool:
    """Write Unicode text to Windows clipboard reliably."""
    for _ in range(10):
        try:
            win32clipboard.OpenClipboard()
            try:
                win32clipboard.EmptyClipboard()
                win32clipboard.SetClipboardData(win32con.CF_UNICODETEXT, text)
                return True
            finally:
                win32clipboard.CloseClipboard()
        except Exception:
            time.sleep(0.015)
    return False


def get_foreground_hwnd() -> int:
    return int(user32.GetForegroundWindow())


def keyboard_layout_language(layout: int) -> str:
    """Map all English and Russian LANGIDs, including regional variants."""
    primary = int(layout) & 0x03FF
    return {0x09: "en", 0x19: "ru", 0x22: "uk"}.get(primary, "auto")


def resolve_dictation_language(configured: str, hwnd: Optional[int]) -> str:
    """Read the input layout of the target window's owning thread.

    Read only; never switches the keyboard layout or activates a window.
    Other or unavailable layouts fall back to Whisper auto-detection.
    """
    if configured != "keyboard_layout":
        return configured or "auto"
    if not hwnd:
        return "auto"
    try:
        get_thread = user32.GetWindowThreadProcessId
        get_thread.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
        get_thread.restype = wintypes.DWORD
        thread_id = get_thread(hwnd, None)
        if not thread_id:
            return "auto"
        get_layout = user32.GetKeyboardLayout
        get_layout.argtypes = [wintypes.DWORD]
        get_layout.restype = ctypes.c_void_p
        layout = get_layout(thread_id)
        return keyboard_layout_language(layout or 0)
    except (OSError, ValueError, TypeError):
        return "auto"


def restore_foreground_hwnd(hwnd: int) -> None:
    if hwnd and user32.IsWindow(hwnd):
        try:
            user32.SetForegroundWindow(hwnd)
        except Exception:
            pass


def inject_text(
    text: str,
    *,
    auto_enter: bool = False,
    trailing_space: bool = False,
    restore_clipboard: bool = True,
    paste_delay_ms: int = 80,
    target_hwnd: Optional[int] = None,
    own_hwnds: tuple[int, ...] = (),
    force_restore_target: bool = False,
    strict_target: bool = False,
) -> bool:
    """Insert arbitrary Unicode text into the active input field via clipboard + Ctrl+V.

    Works identically under Russian, English, or any other Windows keyboard layout.
    """
    global _restore_generation
    if not text or (strict_target and (not target_hwnd or get_foreground_hwnd() != target_hwnd)):
        return False

    payload = text + (" " if trailing_space and not text.endswith(" ") else "")

    with _restore_lock:
        _restore_generation += 1
        my_gen = _restore_generation

    prev_snap = snapshot_clipboard() if restore_clipboard else ("other", None)

    if not set_clipboard_text(payload):
        return False

    # Restore target window if focus moved to our overlay, taskbar/tray, or force_restore_target is set
    current_fg = get_foreground_hwnd()
    if (
        target_hwnd
        and user32.IsWindow(target_hwnd)
        and current_fg != target_hwnd
        and (force_restore_target or not is_valid_target_hwnd(current_fg, own_hwnds))
    ):
        restore_foreground_hwnd(target_hwnd)
        time.sleep(0.06)

    _release_held_modifiers()

    if paste_delay_ms > 0:
        time.sleep(paste_delay_ms / 1000.0)

    if strict_target and get_foreground_hwnd() != target_hwnd:
        if restore_clipboard and prev_snap[0] != "other":
            restore_clipboard_snapshot(prev_snap)
        return False

    # Send Ctrl+V using VK_CONTROL + VK_V (layout-independent on Windows)
    _send_inputs(
        [
            _make_key_input(VK_CONTROL, key_up=False),
            _make_key_input(VK_V, key_up=False),
            _make_key_input(VK_V, key_up=True),
            _make_key_input(VK_CONTROL, key_up=True),
        ]
    )

    if auto_enter:
        time.sleep(0.06)
        if strict_target and get_foreground_hwnd() != target_hwnd:
            if restore_clipboard and prev_snap[0] != "other":
                restore_clipboard_snapshot(prev_snap)
            return False
        _send_inputs(
            [
                _make_key_input(VK_RETURN, key_up=False),
                _make_key_input(VK_RETURN, key_up=True),
            ]
        )

    if restore_clipboard and prev_snap[0] != "other":
        def _restore() -> None:
            time.sleep(0.32)
            with _restore_lock:
                if _restore_generation != my_gen:
                    return
            restore_clipboard_snapshot(prev_snap)

        threading.Thread(target=_restore, daemon=True).start()

    return True


# --- Windows Startup integration ---

def _startup_shortcut_path() -> Path:
    appdata = os.environ.get("APPDATA", "")
    return Path(appdata) / "Microsoft" / "Windows" / "Start Menu" / "Programs" / "Startup" / "SMART ymnaya govorilka.lnk"


def is_autostart_enabled() -> bool:
    return _startup_shortcut_path().exists()


def set_autostart(enabled: bool, project_dir: Path) -> bool:
    shortcut = _startup_shortcut_path()
    try:
        if not enabled:
            if shortcut.exists():
                shortcut.unlink()
            return True

        import win32com.client  # provided by pywin32

        shell = win32com.client.Dispatch("WScript.Shell")
        lnk = shell.CreateShortCut(str(shortcut))
        if getattr(sys, "frozen", False):
            lnk.Targetpath = str(Path(sys.executable))
            lnk.Arguments = ""
        else:
            pythonw = Path(sys.executable).with_name("pythonw.exe")
            target = str(pythonw if pythonw.exists() else Path(sys.executable))
            main_py = str(project_dir / "src" / "main.py")
            lnk.Targetpath = target
            lnk.Arguments = f'"{main_py}"'
        lnk.WorkingDirectory = str(project_dir)
        lnk.Description = "SMART ymnaya govorilka — голосовой ввод текста"
        lnk.save()
        return True
    except Exception:
        return False


class GUIThreadInfo(ctypes.Structure):
    _fields_ = [("cbSize", wintypes.DWORD), ("flags", wintypes.DWORD),
                *[(name, wintypes.HWND) for name in ("active", "focus", "capture", "menu_owner", "move_size", "caret")],
                ("rcCaret", wintypes.RECT)]


def focus_hwnd(target):
    if not target:
        return 0
    info = GUIThreadInfo()
    info.cbSize = ctypes.sizeof(info)
    thread = user32.GetWindowThreadProcessId(target, None)
    if thread and user32.GetGUIThreadInfo(thread, ctypes.byref(info)):
        return int(info.focus or 0)
    return 0


def native_password_field(hwnd):
    return bool(hwnd and get_window_class_name(hwnd).casefold() == "edit"
                and user32.GetWindowLongW(hwnd, -16) & 0x20)


def app_basename(hwnd):
    pid = wintypes.DWORD()
    user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    kernel = ctypes.windll.kernel32
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD, wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    handle = kernel.OpenProcess(0x1000, False, pid.value)
    if not handle:
        return ""
    try:
        size = wintypes.DWORD(32768)
        path = ctypes.create_unicode_buffer(size.value)
        if kernel.QueryFullProcessImageNameW(handle, 0, path, ctypes.byref(size)):
            return Path(path.value).name
        return ""
    finally:
        kernel.CloseHandle(handle)


def voice_command(text: str, target: int) -> bool:
    """Only explicit built-in commands, never arbitrary shell text."""
    import subprocess
    words = text.strip().rstrip(".,!?;:…").casefold().split()
    if not words or words[0].rstrip(":") not in ("команда", "command"):
        return False
    phrase = " ".join(words[1:])
    commands = {
        "open calculator": "calc.exe", "launch calculator": "calc.exe",
        "открой калькулятор": "calc.exe", "запусти калькулятор": "calc.exe",
        "open notepad": "notepad.exe", "launch notepad": "notepad.exe",
        "открой блокнот": "notepad.exe", "запусти блокнот": "notepad.exe",
        "open settings": "settings", "открой настройки": "settings", "открой параметры": "settings",
        "minimize window": 6, "сверни окно": 6, "maximize window": 3, "разверни окно": 3,
        "restore window": 9, "восстанови окно": 9,
    }
    command = commands.get(phrase)
    if command is None:
        return False
    if not target or target != get_foreground_hwnd():
        raise RuntimeError("Focus changed; command cancelled")
    if isinstance(command, int):
        user32.ShowWindow(target, command)
    elif command == "settings":
        os.startfile("ms-settings:")
    else:
        subprocess.Popen([str(Path(os.environ["SystemRoot"]) / "System32" / command)])
    return True


def inject_unicode(text, target, focus, *, trailing_space=False, auto_enter=False, cancel=None):
    """Unicode SendInput; keeps every clipboard format intact."""
    if not text or not target or not focus:
        return False
    def valid():
        return (not (cancel and cancel.is_set()) and get_foreground_hwnd() == target
                and focus_hwnd(target) == focus)
    if not valid():
        return False
    _release_held_modifiers()
    if not valid():
        return False
    payload = (text + (" " if trailing_space and not text.endswith(" ") else "")).encode("utf-16-le")
    import struct
    items = []
    for (unit,) in struct.iter_unpack("<H", payload):
        for flag in (4, 6):
            entry = INPUT()
            entry.type = INPUT_KEYBOARD
            entry.union.ki = KEYBDINPUT(0, unit, flag, 0, 0)
            items.append(entry)
    if auto_enter:
        items.extend([_make_key_input(VK_RETURN), _make_key_input(VK_RETURN, True)])
    if not valid():
        return False
    arr = (INPUT * len(items))(*items)
    return user32.SendInput(len(arr), arr, ctypes.sizeof(INPUT)) == len(arr)
