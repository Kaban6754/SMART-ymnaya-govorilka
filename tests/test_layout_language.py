"""Keyboard-layout dictation selection regression tests."""
import sys
import unittest
from pathlib import Path
from unittest.mock import patch, MagicMock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from voicetype.config import AppConfig
from voicetype.system.text_input import keyboard_layout_language, resolve_dictation_language

class TestLayoutLanguage(unittest.TestCase):
    def test_primary_language_bits(self):
        for hkl, expected in ((0x04090409, "en"), (0x08090809, "en"), (0x04190419, "ru"), (0x04220422, "uk"), (0x04070407, "auto"), (0, "auto")):
            with self.subTest(hkl=hkl):
                self.assertEqual(keyboard_layout_language(hkl), expected)

    def test_target_window_thread_not_current_thread(self):
        fake = MagicMock()
        fake.GetWindowThreadProcessId.return_value = 456
        fake.GetKeyboardLayout.return_value = 0x04190419
        with patch("voicetype.system.text_input.user32", fake):
            self.assertEqual(resolve_dictation_language("keyboard_layout", 123), "ru")
            fake.GetWindowThreadProcessId.assert_called_once_with(123, None)
            fake.GetKeyboardLayout.assert_called_once_with(456)
            fake.GetKeyboardLayout.return_value = 0x08090809
            self.assertEqual(resolve_dictation_language("keyboard_layout", 123), "en")

    def test_manual_override_and_missing_window(self):
        self.assertEqual(AppConfig().language, "keyboard_layout")
        self.assertEqual(resolve_dictation_language("en", None), "en")
        self.assertEqual(resolve_dictation_language("ru", None), "ru")
        self.assertEqual(resolve_dictation_language("keyboard_layout", None), "auto")

    def test_invalid_thread_and_other_layout(self):
        fake = MagicMock()
        fake.GetWindowThreadProcessId.return_value = 0
        with patch("voicetype.system.text_input.user32", fake):
            self.assertEqual(resolve_dictation_language("keyboard_layout", 123), "auto")
            fake.GetKeyboardLayout.assert_not_called()
            fake.GetWindowThreadProcessId.return_value = 456
            fake.GetKeyboardLayout.return_value = 0x04070407
            self.assertEqual(resolve_dictation_language("keyboard_layout", 123), "auto")

if __name__ == "__main__":
    unittest.main()
