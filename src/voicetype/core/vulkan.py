"""Local whisper.cpp Vulkan backend for Windows. No cloud transcription."""
from __future__ import annotations

import ctypes
import hashlib
import json
import logging
import os
from pathlib import Path
import re
import subprocess
import tempfile
import urllib.request
import wave
import zipfile

import numpy as np

from voicetype.config import APP_DIR, MODELS_DIR

log = logging.getLogger(__name__)
RUNTIME_DIR = APP_DIR / "vulkan_runtime"
RUNTIME_URL = "https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/download/v1.8.4/whisper-v1.8.4-windows-vulkan-x64.zip"
RUNTIME_SHA256 = "e0d20a0f92e31b98adc0faf71172efc810b701e6391a9d858ca045bff26f77cd"
MODELS = {
    "base": ("ggml-base-q5_1.bin", "a3733eda680ef76256db5fc5dd9de8629e62c5e7"),
    "small": ("ggml-small-q5_1.bin", "6fe57ddcfdd1c6b07cdcc73aaf620810ce5fc771"),
    "medium": ("ggml-medium-q5_0.bin", "7718d4c1ec62ca96998f058114db98236937490e"),
    "large-v3-turbo": ("ggml-large-v3-turbo-q5_0.bin", "e050f7970618a659205450ad97eb95a18d69c9ee"),
}
_REQUIRED = {"whisper-cli.exe", "whisper.dll", "ggml.dll", "ggml-base.dll", "ggml-cpu.dll", "ggml-vulkan.dll"}


def vulkan_available() -> bool:
    if os.name != "nt":
        return False
    try:
        ctypes.WinDLL("vulkan-1.dll")
        return True
    except OSError:
        return False


def _digest(path: Path, algorithm: str) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, algorithm).hexdigest()


def _download_verified(url: str, dest: Path, expected: str, algorithm: str) -> None:
    if dest.exists() and _digest(dest, algorithm) == expected:
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    part = dest.with_suffix(dest.suffix + ".part")
    try:
        with urllib.request.urlopen(url, timeout=60) as response, part.open("wb") as out:
            while chunk := response.read(1024 * 1024):
                out.write(chunk)
        if _digest(part, algorithm) != expected:
            raise RuntimeError("Checksum mismatch: " + dest.name)
        os.replace(part, dest)
    finally:
        if part.exists():
            part.unlink()


def ensure_runtime() -> Path:
    archive = RUNTIME_DIR / "whisper-vulkan.zip"
    _download_verified(RUNTIME_URL, archive, RUNTIME_SHA256, "sha256")
    marker = RUNTIME_DIR / "version.txt"
    if not marker.exists() or marker.read_text(encoding="utf-8").strip() != RUNTIME_SHA256 or not all((RUNTIME_DIR / name).is_file() for name in _REQUIRED):
        with zipfile.ZipFile(archive) as z:
            files = {Path(name).name.lower(): name for name in z.namelist() if not name.endswith("/")}
            if not _REQUIRED.issubset(files):
                raise RuntimeError("Vulkan archive is missing required binaries")
            # Whitelist only the executable and native libraries; do not extract arbitrary paths.
            for name in _REQUIRED:
                with z.open(files[name]) as source, (RUNTIME_DIR / name).open("wb") as out:
                    while chunk := source.read(1024 * 1024):
                        out.write(chunk)
        marker.write_text(RUNTIME_SHA256, encoding="utf-8")
    return RUNTIME_DIR / "whisper-cli.exe"


def select_gpu(probe: str) -> tuple[int, str]:
    devices = [(int(m.group(1)), m.group(2).strip()) for m in re.finditer(r"ggml_vulkan:\s*(\d+)\s*=\s*([^|\r\n]+)", probe)]
    if not devices:
        raise RuntimeError("No compatible Vulkan GPU was found")
    return next((d for d in devices if "AMD" in d[1] or "Radeon" in d[1]), devices[0])


def _run(args: list[str], timeout: int) -> subprocess.CompletedProcess:
    return subprocess.run(
        args, check=True, capture_output=True, timeout=timeout,
        encoding="utf-8", errors="replace", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )


def parse_result(raw: str) -> tuple[str, str]:
    data = json.loads(raw)
    text = " ".join(str(segment.get("text", "")).strip() for segment in data.get("transcription", []))
    return text.strip(), str(data.get("result", {}).get("language", ""))


class VulkanWhisper:
    def __init__(self, model_size: str, on_status=None):
        self.cli = ensure_runtime()
        result = _run([str(self.cli), "--help"], 20)
        self.device_index, self.device_name = select_gpu(result.stderr + "\n" + result.stdout)
        name, digest = MODELS[model_size]
        self.model = MODELS_DIR / "vulkan" / name
        if not self.model.exists() and on_status:
            on_status(f"Загрузка {model_size} (Vulkan)…")
        _download_verified("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/" + name, self.model, digest, "sha1")
        self.active_gpu = True
        self.model_hash = digest

    def _infer(self, audio: np.ndarray, language: str, prompt: str, gpu: bool) -> tuple[str, str]:
        with tempfile.TemporaryDirectory(prefix="smart-govorilka-") as tmp:
            root = Path(tmp)
            wav = root / "input.wav"
            prefix = root / "result"
            with wave.open(str(wav), "wb") as out:
                out.setnchannels(1)
                out.setsampwidth(2)
                out.setframerate(16000)
                out.writeframes((np.clip(audio, -1.0, 1.0) * 32767).astype("<i2").tobytes())
            args = [str(self.cli), "-m", str(self.model), "-f", str(wav), "-l", language,
                    "-t", "4", "-bs", "3", "-nt", "-oj", "-of", str(prefix)]
            args += ["-dev", str(self.device_index)] if gpu else ["-ng"]
            if prompt:
                args += ["--prompt", prompt]
            result = _run(args, 180)
            if gpu and not re.search(r"using (?:Vulkan|GPU) backend|Vulkan\d+ (?:total size|buffer size)|Vulkan\d+.*buffer", result.stderr, re.IGNORECASE):
                raise RuntimeError("Whisper did not confirm Vulkan GPU execution")
            return parse_result(prefix.with_suffix(".json").read_text(encoding="utf-8"))

    def transcribe_text(self, audio: np.ndarray, mode: str, prompt: str) -> tuple[str, str]:
        language = "auto" if mode in ("auto", "auto_all", "ru_en", "keyboard_layout", "") else mode
        try:
            text, detected = self._infer(audio, language, prompt, self.active_gpu)
        except (subprocess.SubprocessError, OSError, RuntimeError) as exc:
            if not self.active_gpu:
                raise
            log.warning("Vulkan failed; switching to CPU with the same model: %s", type(exc).__name__)
            self.active_gpu = False
            text, detected = self._infer(audio, language, prompt, False)
        if mode == "ru_en" and detected not in ("ru", "en", ""):
            text, detected = self._infer(audio, "ru", prompt, self.active_gpu)
        return text, detected or (language if language != "auto" else "")
