"""Opt-in local text history and deterministic executable-scoped dictionaries."""
from __future__ import annotations
import json
import re
import time
from pathlib import Path


class History:
    def __init__(self, path, enabled=False, days=7):
        self.path = Path(path)
        self.configure(enabled, days)

    def configure(self, enabled, days):
        self.enabled = bool(enabled)
        self.days = min(90, max(1, int(days)))
        self.entries = []
        if self.enabled and self.path.exists():
            if self.path.stat().st_size > 16 * 1024 * 1024:
                raise ValueError("History file is oversized")
            data = json.loads(self.path.read_text(encoding="utf-8"))
            if not isinstance(data, list):
                raise ValueError("History is invalid")
            self.entries = [e for e in data if isinstance(e, dict)
                            and isinstance(e.get("text"), str)
                            and isinstance(e.get("time"), (float, int))
                            and isinstance(e.get("app", ""), str)][:300]
            self.prune()
            self.save()

    def prune(self):
        cutoff = time.time() - self.days * 86400
        self.entries = [e for e in self.entries if e["time"] >= cutoff][:300]

    def save(self):
        if not self.enabled:
            return
        self.path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.path.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.entries, ensure_ascii=False), encoding="utf-8")
        tmp.replace(self.path)

    def record(self, text, app=""):
        if not self.enabled or not text or len(text.encode("utf-8")) > 16384:
            return
        self.entries.insert(0, {"text": text, "app": app[:256], "time": time.time()})
        self.prune()
        self.save()

    def search(self, query=""):
        if not self.enabled:
            return []
        self.prune()
        query = query.casefold()
        return [e for e in self.entries if query in (e["text"] + " " + e.get("app", "")).casefold()]

    def clear(self):
        self.entries = []
        self.path.unlink(missing_ok=True)
        self.path.with_suffix(".tmp").unlink(missing_ok=True)


class Profiles:
    def __init__(self, source):
        if len(source.encode("utf-8")) > 65536:
            raise ValueError("Dictionary exceeds 64 KiB")
        self.rules = {"global": {}}
        section = "global"
        count = 0
        for n, raw in enumerate(source.splitlines(), 1):
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("[") and line.endswith("]"):
                section = line[1:-1].strip().casefold()
                if section != "global" and not re.fullmatch(r"[^\\/:\[\]]+\.exe", section):
                    raise ValueError(f"Invalid application on line {n}")
                self.rules.setdefault(section, {})
                continue
            term, sep, replacement = line.partition("=>")
            term, replacement = term.strip(), replacement.strip()
            count += 1
            if not sep or not term or len(term.encode()) > 256 or len(replacement.encode()) > 1024 or count > 256 or any(ord(c) < 32 for c in term + replacement):
                raise ValueError(f"Invalid dictionary rule on line {n}")
            if term.casefold() in self.rules[section]:
                raise ValueError(f"Duplicate dictionary rule on line {n}")
            self.rules[section][term.casefold()] = (term, replacement)

    def apply(self, text, app=""):
        rules = dict(self.rules["global"])
        rules.update(self.rules.get(app.casefold(), {}))
        if not rules:
            return text
        ordered = sorted(rules.values(), key=lambda pair: -len(pair[0]))
        patterns = [f"(?<!\\w){re.escape(term)}(?!\\w)" for term, _ in ordered]
        pattern = re.compile("|".join(f"(?P<r{i}>{pat})" for i, pat in enumerate(patterns)), re.I)
        result = pattern.sub(lambda m: ordered[int(m.lastgroup[1:])][1], text)
        return result if len(result.encode("utf-8")) <= 1024 * 1024 else text
