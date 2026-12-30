from pathlib import Path
import sys
import os
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"src"))
from PySide6.QtWidgets import QApplication
from PySide6.QtGui import QPixmap,QPainter,QColor,QFont,QFontDatabase
from voicetype.ui.floating_button import FloatingMicButton
app=QApplication([])
for name in ("segoeui.ttf","seguisb.ttf"):
    QFontDatabase.addApplicationFont(str(Path(os.environ.get("WINDIR",r"C:\Windows")) / "Fonts" / name))
canvas=QPixmap(680,330)
canvas.fill(QColor("#111114"))
p=QPainter(canvas)
p.setPen(QColor("#F3F3F3"))
font=QFont("Segoe UI",15); font.setWeight(QFont.Weight.DemiBold)
p.setFont(font); p.drawText(28,38,"SMART ymnaya govorilka")
p.setPen(QColor("#AAAAAF")); p.setFont(QFont("Segoe UI",10)); p.drawText(28,61,"Локальная диктовка · состояния интерфейса")
for i,(state,msg) in enumerate([("idle",""),("recording",""),("transcribing","Распознаю"),("done","Вставлено"),("loading","Загрузка"),("error","Нет микрофона")]):
    widget=FloatingMicButton()
    widget.set_language("ru" if i==1 else "en")
    widget.set_state(state,msg)
    if state=="recording":
        widget.set_audio_level(.8)
        for _ in range(12): widget._tick_animation()
    x=28+(i%2)*322; y=83+(i//2)*77
    p.drawPixmap(x,y,widget.grab())
p.end()
assert canvas.save(str(Path(__file__).resolve().parents[1]/"preview.png"))

from PySide6.QtWidgets import QDialog
from voicetype.config import AppConfig
from voicetype.ui.settings_dialog import SettingsDialog
from unittest.mock import patch
with patch("voicetype.ui.settings_dialog.list_input_devices",return_value=[]):
    dialog=SettingsDialog(AppConfig(device="vulkan"),"Whisper · Vulkan GPU")
    dialog.ensurePolished()
    dialog.resize(dialog.sizeHint())
    assert dialog.grab().save(str(Path(__file__).resolve().parents[1]/"settings-preview.png"))
