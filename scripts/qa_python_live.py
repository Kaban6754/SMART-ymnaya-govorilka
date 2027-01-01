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

# Match the same selectable microphone list as the installed app. Driver Pack 46
# also calls its render endpoints "CABLE In 16 Ch" and "Speakers", rather than
# "CABLE Input". Confirm actual signal routing instead of trusting a label alone.
from voicetype.core.audio import list_input_devices
devices = sd.query_devices()
print("PortAudio devices:", devices, flush=True)
mics = [d.index for d in list_input_devices() if "cable output" in d.name.casefold()]
outputs = [i for i, d in enumerate(devices)
           if d["max_output_channels"] and (
               "cable in" in d["name"].casefold()
               or ("speakers" in d["name"].casefold()
                   and ("vb-audio" in d["name"].casefold() or "virtual cable" in d["name"].casefold())))]
assert mics and outputs, f"Missing virtual audio endpoints: capture={mics}, render={outputs}"

def probe_route(mic_index, output_index):
    input_rate = int(devices[mic_index]["default_samplerate"])
    rate = int(devices[output_index]["default_samplerate"])
    channels = min(2, int(devices[output_index]["max_output_channels"]))
    chunks = []
    signal = (.2 * np.sin(2*np.pi*997*np.arange(rate)/rate)).astype(np.float32)
    signal = np.repeat(signal[:, None], channels, axis=1)
    try:
        with sd.InputStream(device=mic_index, channels=1, samplerate=input_rate,
                            dtype="float32", callback=lambda data, *_: chunks.append(data[:, 0].copy())):
            time.sleep(.25)
            sd.play(signal, rate, device=output_index, blocking=True)
            time.sleep(.3)
        samples = np.concatenate(chunks) if chunks else np.zeros(0)
        if samples.size < input_rate // 4:
            return False
        # The test signal must reach the capture endpoint (not an unrelated speaker).
        n = len(samples)
        frequencies = np.fft.rfftfreq(n, 1/input_rate)
        spectrum = np.abs(np.fft.rfft(samples * np.hanning(n)))
        peak = frequencies[int(np.argmax(spectrum))]
        rms = float(np.sqrt(np.mean(samples**2)))
        print("Route probe:", mic_index, output_index, "Hz", peak, "RMS", rms, flush=True)
        return abs(peak-997) < 10 and rms > .002
    except Exception as exc:
        print("Route probe failed:", mic_index, output_index, repr(exc), flush=True)
        return False

pair = next(((mi, oi) for mi in mics
             for oi in sorted(outputs, key=lambda i: (devices[i]["hostapi"] != devices[mi]["hostapi"],
                                                      "cable in" not in devices[i]["name"].casefold()))
             if probe_route(mi, oi)), None)
assert pair is not None, "No verified virtual audio loopback route"
mic, output = pair
print("Verified virtual devices:", mic, output, devices[mic], devices[output], flush=True)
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
