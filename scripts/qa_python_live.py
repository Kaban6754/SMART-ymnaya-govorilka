"""Windows disposable VM end-to-end test: packaged GUI, real virtual mic, actual typed text."""
import ctypes
import os
import json
import sys
import time
import wave
from pathlib import Path
import subprocess
import threading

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

# Keep a single render stream open across the full session. On Server 2022,
# reopening the MME render endpoint while the app is recording can return
# PaErrorCode -9985 even after the preceding dictation succeeded.
class VirtualPlayback:
    def __init__(self):
        self.rate = int(devices[output]["default_samplerate"])
        self.channels = min(2, int(devices[output]["max_output_channels"]))
        self.lock = threading.Lock()
        self.done = threading.Event()
        self.buffer = None
        self.position = 0
        self.stream = None
        for attempt in range(10):
            try:
                self.stream = sd.OutputStream(device=output, samplerate=self.rate,
                                              channels=self.channels, dtype="float32",
                                              callback=self.callback)
                self.stream.start()
                break
            except sd.PortAudioError as exc:
                if self.stream is not None:
                    self.stream.close()
                    self.stream = None
                if attempt == 9:
                    raise
                print("Waiting for test render endpoint:", repr(exc), flush=True)
                time.sleep(.5)

    def callback(self, outdata, frames, _time, status):
        outdata.fill(0)
        with self.lock:
            if self.buffer is None:
                return
            remaining = min(frames, len(self.buffer)-self.position)
            outdata[:remaining] = self.buffer[self.position:self.position+remaining]
            self.position += remaining
            if self.position == len(self.buffer):
                self.buffer = None
                self.done.set()

    def play(self, path, gain):
        with wave.open(str(path), "rb") as f:
            assert f.getframerate() == 16000 and f.getsampwidth() == 2 and f.getnchannels() == 1
            data = np.frombuffer(f.readframes(f.getnframes()), dtype="<i2").astype(np.float32)/32768
        n = round(len(data) * self.rate / 16000)
        samples = np.interp(np.linspace(0, len(data)-1, n), np.arange(len(data)), data).astype(np.float32) * gain
        samples = np.concatenate((np.zeros(self.rate//2), samples, np.zeros(self.rate)))
        payload = np.repeat(samples.reshape(-1,1), self.channels, axis=1).astype(np.float32)
        with self.lock:
            self.done.clear()
            self.position = 0
            self.buffer = payload
        assert wait(lambda: self.done.is_set(), len(payload)/self.rate+10), "Test render stream stalled"
        assert self.stream.active, "Test render stream stopped"

    def close(self):
        if self.stream is not None:
            self.stream.stop()
            self.stream.close()


player = None

try:
    player = VirtualPlayback()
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
                    player.play(os.environ[f"SMART_TEST_{lang}_WAV"],gain)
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
    if player is not None:
        player.close()
    win32gui.DestroyWindow(hwnd)
