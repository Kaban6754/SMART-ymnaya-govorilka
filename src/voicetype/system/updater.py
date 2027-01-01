"""GitHub auto-updater supporting both installed .exe (GitHub Releases) and source (.git pull)."""

from __future__ import annotations

import json
import logging
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Optional, Tuple

log = logging.getLogger("voicetype.updater")


@dataclass
class UpdateInfo:
    kind: str           # "release" (.exe installer) or "git" (git fast-forward pull)
    version: str
    tag: str
    download_url: str
    asset_name: str
    size_bytes: int
    notes: str
    release_url: str


def parse_version(ver: str) -> Tuple[int, ...]:
    nums = re.findall(r"\d+", ver or "")
    return tuple(int(n) for n in nums) if nums else (0,)


def is_newer_version(latest: str, current: str) -> bool:
    a = parse_version(latest)
    b = parse_version(current)
    max_len = max(len(a), len(b))
    a_pad = a + (0,) * (max_len - len(a))
    b_pad = b + (0,) * (max_len - len(b))
    return a_pad > b_pad


def _run_git(project_dir: Path, args: list[str], timeout: int = 15) -> subprocess.CompletedProcess:
    creationflags = getattr(subprocess, "CREATE_NO_WINDOW", 0)
    env = {
        **os.environ,
        "GIT_TERMINAL_PROMPT": "0",
        "GCM_INTERACTIVE": "never",
    }
    return subprocess.run(
        ["git", "-C", str(project_dir), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        creationflags=creationflags,
        env=env,
    )


def can_use_git_updater(project_dir: Path, is_frozen: bool) -> bool:
    if is_frozen or not (project_dir / ".git").is_dir() or not shutil.which("git"):
        return False
    try:
        res = _run_git(project_dir, ["remote", "get-url", "origin"], timeout=4)
        return res.returncode == 0 and bool(res.stdout.strip())
    except Exception:
        return False


def _read_local_disk_version(project_dir: Path) -> Optional[str]:
    """Read APP_VERSION from src/voicetype/__init__.py currently on disk."""
    init_file = project_dir / "src" / "voicetype" / "__init__.py"
    try:
        text = init_file.read_text(encoding="utf-8")
    except OSError:
        return None
    m = re.search(r'APP_VERSION\s*=\s*"([^"]+)"', text)
    return m.group(1).strip() if m else None


def check_git_update(project_dir: Path, repo: str, current_version: str) -> Optional[UpdateInfo]:
    """Check if origin/main has newer commits than local HEAD, or if disk code is newer than running process."""
    fetch = _run_git(project_dir, ["fetch", "origin", "main", "--quiet"], timeout=15)
    if fetch.returncode != 0:
        err = fetch.stderr.strip() or "git fetch failed"
        # Repo not created/pushed yet -> treat quietly on auto-check, report on manual check
        raise RuntimeError(err)

    clean_repo = repo.strip().strip("/")
    url = f"https://github.com/{clean_repo}" if clean_repo else ""

    cnt_res = _run_git(project_dir, ["rev-list", "HEAD..FETCH_HEAD", "--count"], timeout=5)
    if cnt_res.returncode != 0:
        cnt_res = _run_git(project_dir, ["rev-list", "HEAD..origin/main", "--count"], timeout=5)
    if cnt_res.returncode != 0:
        return None
    behind = int((cnt_res.stdout or "0").strip() or "0")
    if behind <= 0:
        # Local repo is already synced with GitHub, but check if disk files are newer than in-memory APP_VERSION
        disk_ver = _read_local_disk_version(project_dir)
        if disk_ver and is_newer_version(disk_ver, current_version):
            return UpdateInfo(
                kind="restart",
                version=disk_ver,
                tag=f"v{disk_ver}",
                download_url="",
                asset_name="restart",
                size_bytes=0,
                notes="",
                release_url=url,
            )
        return None

    log_res = _run_git(project_dir, ["log", "HEAD..FETCH_HEAD", "--oneline", "-n", "6"], timeout=5)
    notes = (log_res.stdout or "").strip()

    # Try reading APP_VERSION from FETCH_HEAD
    remote_ver = f"{current_version} (+{behind} комм.)"
    ver_res = _run_git(project_dir, ["show", "FETCH_HEAD:src/voicetype/__init__.py"], timeout=5)
    if ver_res.returncode == 0:
        m = re.search(r'APP_VERSION\s*=\s*"([^"]+)"', ver_res.stdout)
        if m:
            cand = m.group(1).strip()
            remote_ver = cand if cand != current_version else f"{cand} (+{behind} комм.)"

    return UpdateInfo(
        kind="git",
        version=remote_ver,
        tag="origin/main",
        download_url="",
        asset_name="git pull",
        size_bytes=0,
        notes=notes,
        release_url=url,
    )


def apply_git_update_and_restart(
    project_dir: Path,
    on_progress: Optional[Callable[[int], None]] = None,
    *,
    skip_pull: bool = False,
) -> None:
    """Pull fast-forward updates from origin/main (unless skip_pull) and relaunch VoiceType."""
    if not skip_pull:
        if on_progress:
            on_progress(25)
        pull = _run_git(project_dir, ["pull", "--ff-only", "origin", "main"], timeout=30)
        if pull.returncode != 0:
            raise RuntimeError(pull.stderr.strip() or "Не удалось выполнить git pull (--ff-only)")
    if on_progress:
        on_progress(100)

    pythonw = Path(sys.executable).with_name("pythonw.exe")
    exe = str(pythonw if pythonw.exists() else Path(sys.executable))
    main_py = str(project_dir / "src" / "main.py")

    creationflags = (
        subprocess.DETACHED_PROCESS
        | subprocess.CREATE_NEW_PROCESS_GROUP
        | getattr(subprocess, "CREATE_NO_WINDOW", 0)
    )
    subprocess.Popen(
        [exe, main_py, "--restarting"],
        cwd=str(project_dir),
        creationflags=creationflags,
        close_fds=True,
    )


def _check_release_via_redirect(repo: str, current_version: str) -> Optional[UpdateInfo]:
    """Fallback release check via github.com HTML redirect (immune to api.github.com IP rate limits on VPN/WARP)."""
    latest_page = f"https://github.com/{repo}/releases/latest"
    req = urllib.request.Request(
        latest_page,
        headers={"User-Agent": f"VoiceType/{current_version}"},
    )
    with urllib.request.urlopen(req, timeout=10) as resp:
        final_url = resp.geturl()

    m = re.search(r"/releases/tag/([^/?#]+)", final_url)
    if not m:
        return None

    tag = urllib.request.unquote(m.group(1)).strip()
    if not re.fullmatch(r"(?:v|python-)\d+\.\d+\.\d+(?:\.\d+)?", tag):
        return None
    latest_ver = tag.removeprefix("python-").lstrip("vV")
    if not latest_ver or not is_newer_version(latest_ver, current_version):
        return None

    asset_name = f"SMART-Python-{latest_ver}-setup-win-x64.exe" if tag.startswith("python-") else "SMARTYmnayaGovorilka_Setup.exe"
    download_url = f"https://github.com/{repo}/releases/download/{tag}/{asset_name}"
    size_bytes = 0
    try:
        head_req = urllib.request.Request(
            download_url,
            method="HEAD",
            headers={"User-Agent": f"VoiceType/{current_version}"},
        )
        with urllib.request.urlopen(head_req, timeout=10) as head_resp:
            size_bytes = int(head_resp.headers.get("Content-Length") or 0)
    except urllib.error.HTTPError as exc:
        if exc.code == 404:
            # Release tag exists, but installer asset is not uploaded yet
            return None
    except Exception:
        pass

    return UpdateInfo(
        kind="release",
        version=latest_ver,
        tag=tag,
        download_url=download_url,
        asset_name=asset_name,
        size_bytes=size_bytes,
        notes="",
        release_url=final_url,
    )


def check_for_update(
    repo: str,
    current_version: str,
    *,
    project_dir: Optional[Path] = None,
    is_frozen: bool = True,
) -> Optional[UpdateInfo]:
    """Check for updates via git (when running from a git clone) or GitHub Releases (for .exe)."""
    if project_dir is not None and can_use_git_updater(project_dir, is_frozen):
        return check_git_update(project_dir, repo, current_version)

    repo = repo.strip().strip("/")
    if not repo or "/" not in repo:
        return None

    url = f"https://api.github.com/repos/{repo}/releases/latest"
    req = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "User-Agent": f"VoiceType/{current_version}",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=10) as resp:
            data = json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as exc:
        if exc.code == 404:
            return None
        if exc.code in (403, 429):
            return _check_release_via_redirect(repo, current_version)
        raise

    tag = str(data.get("tag_name") or "").strip()
    if not re.fullmatch(r"(?:v|python-)\d+\.\d+\.\d+(?:\.\d+)?", tag):
        return None
    latest_ver = tag.removeprefix("python-").lstrip("vV")
    if not latest_ver or not is_newer_version(latest_ver, current_version):
        return None

    assets = data.get("assets") or []
    chosen = None
    for asset in assets:
        name = str(asset.get("name") or "")
        if name.lower() == "smartymnayagovorilka_setup.exe":
            chosen = asset
            break
    if chosen is None and tag.startswith("python-"):
        for asset in assets:
            if str(asset.get("name", "")).lower() == f"smart-python-{latest_ver}-setup-win-x64.exe":
                chosen = asset
                break
    if chosen is None:
        return None

    return UpdateInfo(
        kind="release",
        version=latest_ver,
        tag=tag,
        download_url=str(chosen["browser_download_url"]),
        asset_name=str(chosen["name"]),
        size_bytes=int(chosen.get("size") or 0),
        notes=str(data.get("body") or "").strip(),
        release_url=str(data.get("html_url") or f"https://github.com/{repo}/releases/latest"),
    )


def download_and_launch_installer(
    info: UpdateInfo,
    on_progress: Optional[Callable[[int], None]] = None,
    *,
    project_dir: Optional[Path] = None,
) -> Optional[Path]:
    """Apply a git pull update, local restart, or silent Inno Setup .exe update."""
    if info.kind in ("git", "restart"):
        if project_dir is None:
            raise RuntimeError("project_dir is required for git/restart updates")
        apply_git_update_and_restart(
            project_dir,
            on_progress=on_progress,
            skip_pull=(info.kind == "restart"),
        )
        return None

    safe_ver = re.sub(r"[^0-9A-Za-z._-]", "_", info.version)
    dest = Path(tempfile.gettempdir()) / f"SMARTYmnayaGovorilka_Setup_{safe_ver}.exe"

    req = urllib.request.Request(
        info.download_url,
        headers={"User-Agent": f"VoiceType/{info.version}"},
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        total = int(resp.headers.get("Content-Length") or info.size_bytes or 0)
        done = 0
        last_pct = -1
        with open(dest, "wb") as out:
            while True:
                chunk = resp.read(1024 * 256)
                if not chunk:
                    break
                out.write(chunk)
                done += len(chunk)
                if total > 0 and on_progress:
                    pct = int(done * 100 / total)
                    if pct != last_pct:
                        last_pct = pct
                        on_progress(pct)

    creationflags = subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP
    subprocess.Popen(
        [
            str(dest),
            "/SILENT",
            "/CLOSEAPPLICATIONS",
            "/RESTARTAPPLICATIONS",
            "/NORESTART",
        ],
        creationflags=creationflags,
        close_fds=True,
    )
    return dest
