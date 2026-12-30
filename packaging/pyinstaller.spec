# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec for VoiceType (compact CPU-ready bundle; CUDA DLLs downloaded on demand)."""

from pathlib import Path
from PyInstaller.utils.hooks import collect_data_files, collect_dynamic_libs, collect_submodules

ROOT = Path(SPECPATH).resolve().parent
SRC = ROOT / "src"
ICON = str(Path(SPECPATH).resolve() / "icon.ico")

datas = []
binaries = []
hiddenimports = [
    "pynput.keyboard._win32",
    "pynput.mouse._win32",
    "win32clipboard",
    "win32con",
    "win32com.client",
    "pythoncom",
    "pywintypes",
]

for pkg in ("faster_whisper", "ctranslate2", "onnxruntime", "sounddevice", "tokenizers", "hf_xet"):
    datas += collect_data_files(pkg)
    binaries += collect_dynamic_libs(pkg)

hiddenimports += collect_submodules("faster_whisper")
hiddenimports += collect_submodules("ctranslate2")


def _is_nvidia_cuda_dll(entry):
    name = str(entry[0]).lower()
    src = str(entry[1]).lower()
    return (
        "\\nvidia\\" in src
        or "/nvidia/" in src
        or name.startswith("cublas")
        or name.startswith("cudnn")
        or name.startswith("nvrtc")
        or name.startswith("nvblas")
    )


binaries = [b for b in binaries if not _is_nvidia_cuda_dll(b)]

excludes = [
    "nvidia",
    "nvidia.cublas",
    "nvidia.cudnn",
    "nvidia.cuda_nvrtc",
    "tkinter",
    "unittest",
    "pytest",
    "IPython",
    "jupyter",
    "matplotlib",
    "scipy",
    "pandas",
    "PIL",
    "PySide6.QtWebEngineCore",
    "PySide6.QtWebEngineWidgets",
    "PySide6.QtQml",
    "PySide6.QtQuick",
    "PySide6.Qt3DCore",
    "PySide6.QtMultimedia",
    "PySide6.QtSql",
    "PySide6.QtNetwork",
    "PySide6.QtOpenGL",
    "PySide6.QtPrintSupport",
    "PySide6.QtSvg",
    "PySide6.QtTest",
]

a = Analysis(
    [str(SRC / "main.py")],
    pathex=[str(SRC)],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=excludes,
    noarchive=False,
    optimize=0,
)

def _is_unused_binary(entry) -> bool:
    name = Path(str(entry[0])).name.lower()
    return (
        _is_nvidia_cuda_dll(entry)
        or name == "libportaudio.dylib"
        or "portaudio32bit" in name
        or "portaudioarm64" in name
    )


def _is_unused_data(entry) -> bool:
    dest = str(entry[0]).replace("/", "\\").lower()
    name = Path(dest).name.lower()
    if _is_unused_binary(entry):
        return True
    if "\\pyside6\\translations\\" in dest and name.endswith(".qm"):
        return not (name.endswith("_ru.qm") or name.endswith("_en.qm"))
    return False


a.binaries = [b for b in a.binaries if not _is_unused_binary(b)]
a.datas = [d for d in a.datas if not _is_unused_data(d)]

pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="SMARTYmnayaGovorilka",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=ICON,
)

coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name="SMARTYmnayaGovorilka",
)
