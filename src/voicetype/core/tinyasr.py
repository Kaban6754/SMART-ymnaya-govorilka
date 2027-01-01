"""Private persistent TinyASR helper, shared with the tested Rust edition."""
from __future__ import annotations

import queue
import struct
import subprocess
import threading
import time
from pathlib import Path

import numpy as np

LANGUAGES = ("ru", "en", "uk", "ru_en", "auto", "auto_all")
MAX_SAMPLES = 16000 * 300
MAX_RESPONSE = 2 * 1024 * 1024
MODEL_FILES = ("en-ru-uk.tzf", "silero_vad.onnx", "tinylid.bin")


def read_exact(stream, n):
    result = bytearray()
    while len(result) < n:
        part = stream.read(n - len(result))
        if not part:
            raise EOFError("TinyASR disconnected")
        result.extend(part)
    return bytes(result)


def prepare_audio(audio):
    samples = np.asarray(audio, dtype=np.float32).reshape(-1)
    if not np.isfinite(samples).all() or len(samples) > MAX_SAMPLES:
        raise ValueError("Invalid microphone samples")
    if len(samples) < 3200:
        return np.empty(0, dtype=np.float32)
    rms = float(np.sqrt(np.mean(samples * samples)))
    peak = float(np.max(np.abs(samples)))
    if peak < 0.00015 or rms < 0.00005:
        return np.empty(0, dtype=np.float32)
    # Bounded amplification before VAD; no clipping or unlimited noise boost.
    gain = min(32.0, 0.9 / max(peak, 1e-8), max(1.0, 0.025 / rms))
    return np.ascontiguousarray(samples * gain, dtype="<f4")


class TinyASRWorker:
    def __init__(self, base: Path):
        self.base = base
        self.proc = None
        self._lock = threading.Lock()
        self.requests = queue.Queue()
        self.responses = queue.Queue()

    def _wait(self, responses, timeout, cancel):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if cancel is not None and cancel.is_set():
                raise RuntimeError("Recognition cancelled")
            try:
                result = responses.get(timeout=0.05)
            except queue.Empty:
                continue
            if isinstance(result, Exception):
                raise result
            if cancel is not None and cancel.is_set():
                raise RuntimeError("Recognition cancelled")
            return result
        raise TimeoutError("TinyASR timed out")

    def _start(self, cancel):
        if self.proc is not None and self.proc.poll() is None:
            return
        self.close()
        exe = self.base / "tinyasr_runtime" / "smart_tinyasr.exe"
        models = [self.base / "models" / name for name in MODEL_FILES]
        if not exe.is_file() or not all(p.is_file() for p in models):
            raise FileNotFoundError("TinyASR runtime or models missing; install the complete SMART Python package")
        proc = subprocess.Popen([str(exe), "--worker", *map(str, models)],
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                stderr=subprocess.DEVNULL,
                                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        requests, responses = queue.Queue(), queue.Queue()
        self.proc, self.requests, self.responses = proc, requests, responses

        def pipe():
            try:
                if read_exact(proc.stdout, 4) != b"SMA2":
                    raise RuntimeError("Invalid TinyASR handshake")
                responses.put(True)
                while True:
                    job = requests.get()
                    if job is None:
                        return
                    samples, mode = job
                    proc.stdin.write(struct.pack("<IB", len(samples), mode))
                    proc.stdin.write(samples.tobytes())
                    proc.stdin.flush()
                    size = struct.unpack("<I", read_exact(proc.stdout, 4))[0]
                    if not 1 <= size <= MAX_RESPONSE:
                        raise ValueError("Invalid response size")
                    responses.put(read_exact(proc.stdout, size))
            except Exception as exc:
                responses.put(exc)
        threading.Thread(target=pipe, daemon=True, name="smart-tinyasr-pipe").start()
        try:
            self._wait(responses, 30, cancel)
        except Exception:
            self.close()
            raise

    def warm(self, cancel=None):
        with self._lock:
            self._start(cancel)

    def recognize(self, audio, language, cancel=None):
        samples = prepare_audio(audio)
        requested = language if language in LANGUAGES else "auto"
        if not len(samples):
            return "", requested
        with self._lock:
            try:
                self._start(cancel)
                self.requests.put((samples, LANGUAGES.index(requested)))
                response = self._wait(self.responses, 30 + len(samples) / 8000, cancel)
                if response[:1] != b"O":
                    raise RuntimeError("TinyASR recognition failed")
                lang, text = response[1:].decode("utf-8").split("\n", 1)
                lang = lang.strip()
                if lang not in LANGUAGES[:3] or (requested in LANGUAGES[:3] and lang != requested) or (requested == "ru_en" and lang == "uk"):
                    raise ValueError("Invalid recognition language")
                return text.strip(), lang
            except Exception:
                self.close()
                raise

    def close(self):
        proc, self.proc = self.proc, None
        if proc is None:
            return
        self.requests.put(None)
        try:
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=3)
        except (OSError, subprocess.TimeoutExpired):
            pass
        for stream in (proc.stdin, proc.stdout):
            if stream is not None:
                try:
                    stream.close()
                except OSError:
                    pass
