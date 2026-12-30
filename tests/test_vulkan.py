"""Vulkan selection, result parsing, and CPU fallback without GPU activity."""
import sys
import unittest
from pathlib import Path
from unittest.mock import patch, MagicMock

import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from voicetype.core.vulkan import select_gpu, parse_result, VulkanWhisper
from voicetype.core.speech import WhisperTranscriber

class TestVulkan(unittest.TestCase):
    def test_prefers_amd_discrete_device(self):
        probe = "ggml_vulkan: 0 = Intel Arc | uma: 1\\nggml_vulkan: 1 = AMD Radeon RX 7700 XT (AMD proprietary driver) | uma: 0"
        self.assertEqual(select_gpu(probe), (1, "AMD Radeon RX 7700 XT (AMD proprietary driver)"))
        with self.assertRaises(RuntimeError):
            select_gpu("ggml_vulkan: Found 0 Vulkan devices:")

    def test_parse_result(self):
        result = '{"result":{"language":"ru"},"transcription":[{"text":" Привет"},{"text":" мир"}]}'
        self.assertEqual(parse_result(result), ("Привет мир", "ru"))

    def test_preserve_language_and_fallback(self):
        backend = VulkanWhisper.__new__(VulkanWhisper)
        backend.active_gpu = True
        backend._infer = MagicMock(side_effect=[RuntimeError("GPU unavailable"), ("Текст", "ru")])
        audio = np.zeros(4800,dtype=np.float32)
        self.assertEqual(backend.transcribe_text(audio,"ru",""), ("Текст","ru"))
        self.assertFalse(backend.active_gpu)
        self.assertEqual([x.args[1:] for x in backend._infer.call_args_list],[("ru","",True),("ru","",False)])

    def test_auto_load_prefers_vulkan_when_cuda_unavailable(self):
        class FakeVulkan:
            active_gpu=True
            def __init__(self,*args,**kwargs): pass
            def transcribe_text(self,audio,mode,prompt): return ("тест", mode)
        with patch("voicetype.core.speech.VulkanWhisper",FakeVulkan), patch("voicetype.core.speech.cuda_available",return_value=False), patch("voicetype.core.speech.nvidia_gpu_present",return_value=False), patch("voicetype.core.speech.vulkan_available",return_value=True), patch("voicetype.core.speech.extract_speech_audio",side_effect=lambda x:x):
            transcriber=WhisperTranscriber()
            self.assertIn("Vulkan",transcriber.load(device="auto"))
            self.assertEqual(transcriber.transcribe(np.ones(4800,dtype=np.float32)*.1,"ru").text,"тест")
            self.assertTrue(transcriber.unload())

if __name__=="__main__":
    unittest.main()
