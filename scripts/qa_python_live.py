"""Windows disposable VM end-to-end test: packaged GUI, real virtual mic, actual typed text."""
import ctypes
import os
import json
import sys
import time
import wave
from pathlib import Path
import subprocess

import numpy as np
import sounddevice as sd
import win32gui
import win32con
import win32api

from voicetype.system.text_input import focus_hwnd, get_foreground_hwnd

assert os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("SMART_VM_QA") == "1"
base = Path(os.environ["SMART_PYTHON_INSTALL"])
exe = base / "SMARTYmnayaGovorilka.exe"
user = ctypes.windll.user32

def wait(predicate, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        win32gui.PumpWaitingMessages()
        if predicate():
            return True
        time.sleep(.025)
    return False

devices = sd.query_devices()
mic = next(i for i, d in enumerate(devices) if d["max_input_channels"] and "cable output" in d["name"].lower())
output = next(i for i, d in enumerate(devices) if d["max_output_channels"] and "cable input" in d["name"].lower())
print("Virtual devices:", mic, output, devices[mic], devices[output], flush=True)
hwnd = win32gui.CreateWindowEx(0, "EDIT", "", win32con.WS_POPUP | win32con.WS_VISIBLE | win32con.WS_BORDER | win32con.ES_MULTILINE,100,100,650,300,0,0,win32api.GetModuleHandle(None),None)

def state(name):
    try:
        log = (base / "voicetype.log").read_text(encoding="utf-8")
        return f"State: {name}" in [line for line in log.splitlines() if "State: " in line][-1]
    except (OSError, IndexError):
        return False

def key(vk, up=False):
    if not up:
        assert get_foreground_hwnd() == hwnd
    extra = 1 if vk == 0xA3 else 0
    win32api.keybd_event(vk, 0, (win32con.KEYEVENTF_KEYUP if up else 0) | extra, 0)

def play(path, gain):
    with wave.open(str(path), "rb") as f:
        assert f.getframerate() == 16000 and f.getsampwidth() == 2 and f.getnchannels() == 1
        data = np.frombuffer(f.readframes(f.getnframes()), dtype="<i2").astype(np.float32)/32768
    rate = int(devices[output]["default_samplerate"])
    n = round(len(data) * rate / 16000)
    samples = np.interp(np.linspace(0, len(data)-1, n), np.arange(len(data)), data).astype(np.float32) * gain
    samples = np.concatenate((np.zeros(rate//2), samples, np.zeros(rate)))
    stereo = np.repeat(samples.reshape(-1,1),2,axis=1).astype(np.float32)
    sd.play(stereo if devices[output]["max_output_channels"] >= 2 else stereo[:, :1], rate, device=output, blocking=True)

try:
    for binding, vk in (("f7", 0x76), ("ctrl_r", 0xA3)):
        config = {"hotkey":binding, "trigger_mode":"hold", "language":"keyboard_layout",
                  "input_device":mic, "input_device_name":devices[mic]["name"], "model_size":"tinyasr",
                  "device":"cpu", "sound_effects":False, "floating_mode":"always",
                  "auto_check_updates":False, "history_enabled":False}
        (base/"config.json").write_text(json.dumps(config),encoding="utf-8")
        (base/"voicetype.log").unlink(missing_ok=True)
        child = subprocess.Popen([str(exe)])
        try:
            assert wait(lambda: state("idle"), 40), "App did not become ready"
            win32gui.ShowWindow(hwnd,win32con.SW_SHOWNORMAL)
            win32gui.SetForegroundWindow(hwnd)
            win32gui.SetFocus(hwnd)
            assert wait(lambda: get_foreground_hwnd()==hwnd and focus_hwnd(hwnd)==hwnd,5)
            for lang, layout, expected, gain in (("RU","00000419","Родион",1),("EN","00000409","country",1),("RU","00000419","Родион",.03)):
                user.LoadKeyboardLayoutW.restype=ctypes.c_void_p
                hkl=user.LoadKeyboardLayoutW(layout,1)
                assert hkl
                user.ActivateKeyboardLayout(ctypes.c_void_p(hkl),0)
                win32gui.SetWindowText(hwnd,"")
                key(vk)
                try:
                    assert wait(lambda: state("recording"),5), "Hotkey did not start recording"
                    play(os.environ[f"SMART_TEST_{lang}_WAV"],gain)
                finally:
                    key(vk,True)
                assert wait(lambda: expected.casefold() in win32gui.GetWindowText(hwnd).casefold(),30), f"Dictation failed ({binding}, {lang}, {gain})"
                print("Verified",binding,lang,gain,flush=True)
                assert wait(lambda: state("idle"),5)
            win32gui.SetWindowText(hwnd,"")
            key(vk)
            try:
                assert wait(lambda: state("recording"),5)
                key(0x1B); key(0x1B,True)
            finally:
                key(vk,True)
            assert wait(lambda: state("idle") or state("error"),5)
            time.sleep(.5)
            assert not win32gui.GetWindowText(hwnd)
            print("Cancellation verified",binding,flush=True)
        finally:
            try:
                # The VM only contains test inputs. App logging contains no raw speech/text.
                log_path = base / "voicetype.log"
                if log_path.is_file():
                    print("APP LOG:", log_path.read_text(encoding="utf-8", errors="replace"), flush=True)
            finally:
                child.terminate()
                child.wait(timeout=10)
finally:
    win32gui.DestroyWindow(hwnd)
