"""Portable tests for Python parity logic and optional real Windows TinyASR fixtures."""
import os
import sys
import tempfile
import threading
import time
import unittest
import wave
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from voicetype.core.extras import History, Profiles
from voicetype.core.tinyasr import prepare_audio, TinyASRWorker


class ParityTests(unittest.TestCase):
    def test_quiet_audio(self):
        audio = np.sin(np.arange(16000) * 0.1).astype(np.float32) * 0.001
        out = prepare_audio(audio)
        self.assertEqual(len(out), len(audio))
        self.assertGreater(np.max(np.abs(out)), .01)
        self.assertLessEqual(np.max(np.abs(out)), .9)
        self.assertFalse(prepare_audio(np.zeros(16000)).size)

    def test_local_profiles(self):
        p = Profiles("[global]\nлм => LM\nLM => not-cascade\n[notepad.exe]\nлм => LMU")
        self.assertEqual(p.apply("лм, полм!", "notepad.exe"), "LMU, полм!")
        self.assertEqual(p.apply("ЛМ.", "other.exe"), "LM.")
        with self.assertRaises(ValueError):
            Profiles("[C:\\bad.exe]\nabc => 1")

    def test_history(self):
        with tempfile.TemporaryDirectory() as td:
            f = Path(td) / "history.json"
            h = History(f)
            h.record("secret", "notepad.exe")
            self.assertFalse(f.exists())
            h.configure(True, 7)
            h.record("Привет", "notepad.exe")
            self.assertEqual(h.search("NOTE")[0]["text"], "Привет")
            h.configure(False, 7)
            self.assertEqual(h.search(), [])
            h.configure(True, 7)
            self.assertEqual(len(h.search()), 1)
            h.clear()
            self.assertFalse(f.exists())

    @unittest.skipUnless(os.environ.get("SMART_TEST_RU_WAV") and sys.platform == "win32", "Windows fixture job")
    def test_real_worker(self):
        worker = TinyASRWorker(Path(os.environ["SMART_TEST_ASSETS"]))
        try:
            worker.warm()
            first = worker.proc.pid
            for lang in ("ru", "en"):
                with wave.open(os.environ[f"SMART_TEST_{lang.upper()}_WAV"], "rb") as wav:
                    self.assertEqual(wav.getframerate(),16000)
                    self.assertEqual(wav.getsampwidth(),2)
                    audio = np.frombuffer(wav.readframes(wav.getnframes()), dtype="<i2").astype(np.float32) / 32768
                for factor in (1, .03):
                    text, actual = worker.recognize(audio * factor, lang)
                    self.assertEqual(actual, lang)
                    self.assertGreater(len(text), 5)
                    self.assertEqual(worker.proc.pid, first)
            cancel = threading.Event()
            cancel.set()
            with self.assertRaisesRegex(RuntimeError, "cancel"):
                worker.recognize(audio, "en", cancel)
            self.assertIsNone(worker.proc)
        finally:
            worker.close()


if __name__ == "__main__":
    unittest.main()
