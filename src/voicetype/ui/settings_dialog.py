"""Modern dark-themed Russian Settings dialog with hotkey capture and live mic tester."""

from __future__ import annotations

import copy
from typing import Optional

import numpy as np
import sounddevice as sd
from pynput import keyboard as pynput_kb, mouse as pynput_mouse
from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtWidgets import (
    QCheckBox,
    QComboBox,
    QDialog,
    QFormLayout,
    QFrame,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QMessageBox,
    QProgressBar,
    QPushButton,
    QVBoxLayout, QTabWidget, QWidget, QListWidget, QPlainTextEdit, QSpinBox, QApplication, QScrollArea,
)

from voicetype import APP_NAME, APP_VERSION
from voicetype.core.audio import list_input_devices
from voicetype.config import AppConfig, APP_DIR
from voicetype.core.extras import Profiles
from voicetype.system.hotkeys import format_hotkey, key_to_token
from voicetype.system.text_input import is_autostart_enabled
from voicetype.system.uninstall import format_size, get_cleanup_sizes

DARK_STYLE = """
QDialog {
    background-color: #141416;
    color: #F1F5F9;
    font-family: 'Segoe UI';
    font-size: 9.5pt;
}
QLabel {
    color: #CBD5E1;
}
QLabel#TitleLabel {
    color: #F8FAFC;
    font-size: 14pt;
    font-weight: 700;
}
QLabel#SectionLabel {
    color: #C4C4C9;
    font-size: 9pt;
    font-weight: 700;
    margin-top: 6px;
}
QLabel#SubtleLabel {
    color: #96969D;
    font-size: 8.5pt;
}
QFrame#Card {
    background-color: #202023;
    border: 1px solid #343438;
    border-radius: 10px;
}
QComboBox, QLineEdit {
    background-color: #19191B;
    color: #F1F5F9;
    border: 1px solid #3B3B40;
    border-radius: 6px;
    padding: 6px 10px;
    min-height: 20px;
}
QComboBox:hover, QLineEdit:hover {
    border-color: #77777F;
}
QComboBox QAbstractItemView {
    background-color: #202023;
    color: #F1F5F9;
    selection-background-color: #49494E;
    border: 1px solid #334155;
}
QPushButton {
    background-color: #2A2A2E;
    color: #F1F5F9;
    border: 1px solid #3E3E43;
    border-radius: 7px;
    padding: 6px 12px;
    font-weight: 600;
}
QPushButton:hover {
    background-color: #39393D;
    border-color: #77777F;
}
QPushButton#PrimaryBtn {
    background-color: #56565D;
    border-color: #77777F;
    color: #FFFFFF;
    padding: 8px 20px;
}
QPushButton#PrimaryBtn:hover {
    background-color: #49494E;
}
QPushButton#CaptureActive {
    background-color: #991B1B;
    border-color: #EF4444;
    color: #FFFFFF;
}
QPushButton#DangerBtn {
    background-color: #2A161A;
    border-color: #7F1D1D;
    color: #FCA5A5;
}
QPushButton#DangerBtn:hover {
    background-color: #7F1D1D;
    border-color: #EF4444;
    color: #FFFFFF;
}
QPushButton#PresetBtn {
    padding: 3px 9px;
    font-size: 8pt;
    font-weight: 500;
    border-radius: 5px;
}
QCheckBox {
    spacing: 8px;
    color: #E2E8F0;
}
QCheckBox::indicator {
    width: 17px;
    height: 17px;
    border-radius: 4px;
    border: 1px solid #475569;
    background: #19191B;
}
QCheckBox::indicator:checked {
    background: #56565D;
    border-color: #C4C4C9;
}
QProgressBar {
    background-color: #19191B;
    border: 1px solid #3B3B40;
    border-radius: 5px;
    height: 10px;
    text-align: center;
}
QProgressBar::chunk {
    background-color: #10B981;
    border-radius: 4px;
}
"""

MODELS = [
    ("tinyasr", "Telegram TinyASR — быстрый офлайн RU/EN/UK (CPU)"),
    ("large-v3-turbo", "large-v3-turbo — Лучшая точность RU/EN (~1.5 ГБ, реком.)"),
    ("medium", "medium — Высокая точность (~1.5 ГБ)"),
    ("small", "small — Быстрая компактная (~500 МБ)"),
    ("base", "base — Минимальная (~150 МБ)"),
]

DEVICES = [
    ("auto", "Авто (CUDA / Vulkan / CPU)"),
    ("vulkan", "GPU Vulkan (AMD / Intel / NVIDIA)"),
    ("cuda", "Только GPU (NVIDIA CUDA)"),
    ("cpu", "Только CPU (процессор)"),
]

LANGUAGES = [
    ("keyboard_layout", "По раскладке клавиатуры (RU / EN / UK)"),
    ("auto", "Автоопределение (приоритет Русский / English)"),
    ("ru_en", "Только Русский и English (без других языков)"),
    ("ru", "Русский"),
    ("en", "English"),
    ("uk", "Українська"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("auto_all", "Автоопределение (все 99 языков)"),
]

MODES = [
    ("hold", "Удержание — пока держишь клавишу, идёт запись"),
    ("toggle", "Переключение — нажал раз (старт), второй раз (стоп)"),
    ("double_tap", "Двойное нажатие — старт/стоп"),
]

FLOATING_MODES = [
    ("always", "Всегда показывать на экране"),
    ("recording", "Только во время записи (автоскрытие)"),
    ("hidden", "Скрыта (только горячая клавиша и трей)"),
]

IDLE_UNLOAD_OPTIONS = [
    (0, "Не выгружать (всегда в видеопамяти)"),
    (1, "Через 1 минуту простоя"),
    (3, "Через 3 минуты простоя"),
    (5, "Через 5 минут простоя (рекомендуется)"),
    (10, "Через 10 минут простоя"),
    (15, "Через 15 минут простоя"),
]


class UninstallConfirmDialog(QDialog):
    """Confirmation dialog letting the user choose what to remove."""

    def __init__(self, parent=None) -> None:
        super().__init__(parent)
        self.setWindowTitle(f"Удаление {APP_NAME}")
        self.setModal(True)
        self.setMinimumWidth(420)
        self.setStyleSheet(DARK_STYLE)

        app_bytes, models_bytes = get_cleanup_sizes()

        root = QVBoxLayout(self)
        root.setSpacing(12)
        root.setContentsMargins(18, 16, 18, 16)

        title = QLabel(f"Удалить {APP_NAME} с компьютера?")
        title.setObjectName("TitleLabel")
        root.addWidget(title)

        desc = QLabel(
            "Приложение закроется, уберёт себя из автозапуска и полностью удалит выбранные файлы:"
        )
        desc.setWordWrap(True)
        root.addWidget(desc)

        card = QFrame()
        card.setObjectName("Card")
        v = QVBoxLayout(card)
        v.setContentsMargins(14, 12, 14, 12)
        v.setSpacing(8)

        self.remove_app_cb = QCheckBox(
            f"Удалить папку программы и окружение ({format_size(app_bytes)})"
        )
        self.remove_app_cb.setChecked(True)
        v.addWidget(self.remove_app_cb)

        self.remove_models_cb = QCheckBox(
            f"Удалить скачанные модели Whisper ({format_size(models_bytes)})"
        )
        self.remove_models_cb.setChecked(True)
        v.addWidget(self.remove_models_cb)

        root.addWidget(card)

        note = QLabel("Другие файлы и чужие модели Hugging Face не будут затронуты.")
        note.setObjectName("SubtleLabel")
        root.addWidget(note)

        btns = QHBoxLayout()
        btns.addStretch(1)
        cancel_btn = QPushButton("Отмена")
        cancel_btn.clicked.connect(self.reject)
        del_btn = QPushButton("Удалить полностью")
        del_btn.setObjectName("DangerBtn")
        del_btn.clicked.connect(self.accept)
        btns.addWidget(cancel_btn)
        btns.addWidget(del_btn)
        root.addLayout(btns)


class SettingsDialog(QDialog):
    """Settings modal dialog. Emits `config_saved` when user clicks Save."""

    config_saved = Signal(object)
    uninstall_requested = Signal(bool, bool)  # (remove_models, remove_app_dir)
    check_updates_requested = Signal()
    history_cleared = Signal()
    _captured_hotkey_sig = Signal(str)

    def __init__(self, config: AppConfig, backend_label: str, parent=None, history=None) -> None:
        super().__init__(parent)
        self.setWindowTitle(f"{APP_NAME} — Настройки")
        self.setModal(True)
        self.setMinimumWidth(720)
        self.resize(880, 720)
        self.setStyleSheet(DARK_STYLE + """QTabWidget::pane {border:1px solid #343438;background:#141416;} QScrollArea {background:#141416;border:0;} QWidget#SettingsPage {background:#141416;} QScrollBar:vertical {background:#141416;width:11px;} QScrollBar::handle:vertical {background:#41474a;border-radius:5px;min-height:24px;} QScrollBar::add-line:vertical,QScrollBar::sub-line:vertical {height:0;} QTabBar::tab {background:#202427;color:#cbd5e1;padding:12px 22px;} QTabBar::tab:selected {background:#21453c;color:#b1fce5;} QPlainTextEdit,QListWidget,QSpinBox {background:#19191b;color:#f1f5f9;border:1px solid #3b3b40;padding:6px;}""")

        self._config = copy.deepcopy(config)
        self._hotkey_value = config.hotkey
        self._capturing = False
        self._capture_listener: Optional[pynput_kb.Listener] = None
        self._mouse_capture = None
        self._history = history
        self._capture_pressed: set[str] = set()
        self._capture_best: set[str] = set()

        # Live mic test stream
        self._test_stream: Optional[sd.InputStream] = None
        self._test_level: float = 0.0

        self._captured_hotkey_sig.connect(self._finish_hotkey_capture)

        root = QVBoxLayout(self)
        root.setSpacing(10)
        root.setContentsMargins(18, 16, 18, 16)

        # Header
        header_row = QHBoxLayout()
        title = QLabel(APP_NAME)
        title.setObjectName("TitleLabel")
        ver = QLabel(f"v{APP_VERSION}  •  {backend_label}")
        ver.setObjectName("SubtleLabel")
        header_row.addWidget(title)
        header_row.addStretch(1)
        header_row.addWidget(ver)
        root.addLayout(header_row)
        tabs = QTabWidget()
        root.addWidget(tabs, 1)
        general_page, output_page, history_page, labs_page = (QWidget() for _ in range(4))
        for page, title in zip((general_page, output_page, history_page, labs_page),
                               ("Основные / General", "Вставка / Output", "История / History", "Лаборатория / Labs")):
            page.setObjectName("SettingsPage")
            page.setAutoFillBackground(True)
            if page is general_page or page is output_page:
                scroll = QScrollArea()
                scroll.setWidgetResizable(True)
                scroll.setWidget(page)
                tabs.addTab(scroll, title)
            else:
                tabs.addTab(page, title)
        general = QVBoxLayout(general_page)
        output = QVBoxLayout(output_page)
        hist = QVBoxLayout(history_page)
        labs = QVBoxLayout(labs_page)

        # --- Section 1: Controls ---
        sec1 = QLabel("УПРАВЛЕНИЕ И ГОРЯЧАЯ КЛАВИША")
        sec1.setObjectName("SectionLabel")
        general.addWidget(sec1)

        card1 = QFrame()
        card1.setObjectName("Card")
        form1 = QFormLayout(card1)
        form1.setContentsMargins(14, 12, 14, 12)
        form1.setSpacing(9)

        hk_row = QHBoxLayout()
        self._hotkey_btn = QPushButton(format_hotkey(self._hotkey_value))
        self._hotkey_btn.setMinimumWidth(190)
        self._hotkey_btn.clicked.connect(self._toggle_hotkey_capture)
        hk_row.addWidget(self._hotkey_btn)
        hk_row.addStretch(1)
        form1.addRow("Горячая клавиша:", hk_row)

        presets_row = QHBoxLayout()
        presets_row.setSpacing(6)
        for token, label in [
            ("ctrl_r", "Правый Ctrl"),
            ("alt_r", "Правый Alt"),
            ("f9", "F9"),
            ("mouse_x1", "Mouse 4"), ("mouse_x2", "Mouse 5"),
            ("ctrl+shift+space", "Ctrl+Shift+Пробел"),
        ]:
            b = QPushButton(label)
            b.setObjectName("PresetBtn")
            b.clicked.connect(lambda checked=False, t=token: self._set_hotkey(t))
            presets_row.addWidget(b)
        presets_row.addStretch(1)
        form1.addRow("Быстрый выбор:", presets_row)

        self._mode_combo = QComboBox()
        for val, label in MODES:
            self._mode_combo.addItem(label, val)
        self._select_combo_data(self._mode_combo, config.trigger_mode)
        form1.addRow("Режим клавиши:", self._mode_combo)

        self._floating_mode_combo = QComboBox()
        for val, label in FLOATING_MODES:
            self._floating_mode_combo.addItem(label, val)
        cur_fmode = config.floating_mode or ("always" if config.show_floating_button else "hidden")
        self._select_combo_data(self._floating_mode_combo, cur_fmode)
        form1.addRow("Плавающая кнопка:", self._floating_mode_combo)

        general.addWidget(card1)

        # --- Section 2: Microphone ---
        sec2 = QLabel("МИКРОФОН")
        sec2.setObjectName("SectionLabel")
        general.addWidget(sec2)

        card2 = QFrame()
        card2.setObjectName("Card")
        form2 = QFormLayout(card2)
        form2.setContentsMargins(14, 12, 14, 12)
        form2.setSpacing(9)

        mic_row = QHBoxLayout()
        self._mic_combo = QComboBox()
        self._populate_mics()
        self._refresh_mic_btn = QPushButton("R")
        self._refresh_mic_btn.setFixedWidth(34)
        self._refresh_mic_btn.setToolTip("Обновить список микрофонов")
        self._refresh_mic_btn.clicked.connect(self._populate_mics)
        mic_row.addWidget(self._mic_combo, 1)
        mic_row.addWidget(self._refresh_mic_btn)
        form2.addRow("Устройство ввода:", mic_row)

        test_row = QHBoxLayout()
        self._mic_bar = QProgressBar()
        self._mic_bar.setRange(0, 100)
        self._mic_bar.setValue(0)
        self._mic_bar.setTextVisible(False)
        self._mic_test_btn = QPushButton("Проверить")
        self._mic_test_btn.setFixedWidth(100)
        self._mic_test_btn.clicked.connect(self._toggle_mic_test)
        test_row.addWidget(self._mic_bar, 1)
        test_row.addWidget(self._mic_test_btn)
        form2.addRow("Уровень звука:", test_row)

        general.addWidget(card2)

        # --- Section 3: Whisper Recognition ---
        sec3 = QLabel("РАСПОЗНАВАНИЕ РЕЧИ")
        sec3.setObjectName("SectionLabel")
        general.addWidget(sec3)

        card3 = QFrame()
        card3.setObjectName("Card")
        form3 = QFormLayout(card3)
        form3.setContentsMargins(14, 12, 14, 12)
        form3.setSpacing(9)

        self._model_combo = QComboBox()
        for val, label in MODELS:
            self._model_combo.addItem(label, val)
        self._select_combo_data(self._model_combo, config.model_size)
        form3.addRow("Модель:", self._model_combo)

        self._device_combo = QComboBox()
        for val, label in DEVICES:
            self._device_combo.addItem(label, val)
        self._select_combo_data(self._device_combo, config.device)
        form3.addRow("Устройство расчёта:", self._device_combo)

        self._lang_combo = QComboBox()
        for val, label in LANGUAGES:
            self._lang_combo.addItem(label, val)
        self._select_combo_data(self._lang_combo, config.language)
        form3.addRow("Язык речи:", self._lang_combo)
        self._priority_combo = QComboBox()
        for val, label in (("ru","Русский"),("en","English"),("uk","Українська"),("auto","Авто")):
            self._priority_combo.addItem(label,val)
        self._select_combo_data(self._priority_combo,config.priority_language)
        form3.addRow("При неизвестной раскладке:",self._priority_combo)

        self._prompt_edit = QLineEdit(config.initial_prompt)
        self._prompt_edit.setPlaceholderText("Необязательно: имена, термины, ники (через запятую)")
        form3.addRow("Словарь-подсказка:", self._prompt_edit)

        self._idle_unload_combo = QComboBox()
        for mins, label in IDLE_UNLOAD_OPTIONS:
            self._idle_unload_combo.addItem(label, mins)
        self._select_combo_data(self._idle_unload_combo, config.idle_unload_minutes)
        form3.addRow("Освобождать память:", self._idle_unload_combo)
        def model_changed():
            tiny = self._model_combo.currentData() == "tinyasr"
            self._device_combo.setEnabled(not tiny)
            self._device_combo.setToolTip("TinyASR использует CPU" if tiny else "")
            self._prompt_edit.setEnabled(not tiny)
        self._model_combo.currentIndexChanged.connect(model_changed)
        model_changed()

        general.addWidget(card3)
        general.addStretch(1)

        # --- Section 4: Insertion & System ---
        sec4 = QLabel("ВСТАВКА ТЕКСТА И СИСТЕМА")
        sec4.setObjectName("SectionLabel")
        output.addWidget(sec4)

        card4 = QFrame()
        card4.setObjectName("Card")
        v4 = QVBoxLayout(card4)
        v4.setContentsMargins(14, 10, 14, 10)
        v4.setSpacing(7)

        self._auto_enter_cb = QCheckBox("Автоматически нажимать Enter после вставки текста")
        self._auto_enter_cb.setChecked(config.auto_enter)
        v4.addWidget(self._auto_enter_cb)

        self._trailing_space_cb = QCheckBox("Добавлять пробел в конце вставленного текста")
        self._trailing_space_cb.setChecked(config.trailing_space)
        v4.addWidget(self._trailing_space_cb)

        self._restore_clip_cb = QCheckBox("Сохранять и восстанавливать буфер обмена после вставки")
        self._restore_clip_cb.setChecked(config.restore_clipboard)
        v4.addWidget(self._restore_clip_cb)

        self._sounds_cb = QCheckBox("Звуковые сигналы старта и остановки записи")
        self._sounds_cb.setChecked(config.sound_effects)
        v4.addWidget(self._sounds_cb)

        self._autostart_cb = QCheckBox("Запускать SMART ymnaya govorilka автоматически вместе с Windows")
        self._autostart_cb.setChecked(is_autostart_enabled())
        v4.addWidget(self._autostart_cb)

        self._updates_cb = QCheckBox("Автоматически проверять обновления на GitHub при запуске")
        self._updates_cb.setChecked(config.auto_check_updates)
        v4.addWidget(self._updates_cb)

        output.addWidget(card4)
        self._restore_clip_cb.setChecked(True)
        self._restore_clip_cb.setEnabled(False)
        self._restore_clip_cb.setText("Unicode-вставка: буфер обмена не изменяется")
        output.addStretch(1)

        self._hist_enable = QCheckBox("Сохранять историю локально / Save history locally")
        self._hist_enable.setChecked(config.history_enabled)
        hist.addWidget(self._hist_enable)
        retention_row = QHBoxLayout()
        retention_row.addWidget(QLabel("Хранить (дней) / Retention (days)"))
        self._hist_days = QSpinBox()
        self._hist_days.setRange(1, 90)
        self._hist_days.setValue(config.history_days)
        retention_row.addWidget(self._hist_days)
        retention_row.addStretch(1)
        hist.addLayout(retention_row)
        self._hist_search = QLineEdit()
        self._hist_search.setPlaceholderText("Поиск по тексту и приложению / Search")
        self._hist_list = QListWidget()
        hist.addWidget(self._hist_search)
        hist.addWidget(self._hist_list, 1)
        hist_buttons = QHBoxLayout()
        copy_history = QPushButton("Копировать / Copy")
        clear_history = QPushButton("Очистить / Clear")
        hist_buttons.addWidget(copy_history)
        hist_buttons.addWidget(clear_history)
        hist.addLayout(hist_buttons)
        def refresh_history():
            self._hist_list.clear()
            if self._history is not None and self._hist_enable.isChecked():
                for entry in self._history.search(self._hist_search.text()):
                    self._hist_list.addItem(entry["text"] + ("  ·  " + entry["app"] if entry.get("app") else ""))
                    self._hist_list.item(self._hist_list.count()-1).setData(Qt.ItemDataRole.UserRole, entry["text"])
        self._hist_search.textChanged.connect(refresh_history)
        self._hist_enable.toggled.connect(refresh_history)
        def copy_entry():
            item = self._hist_list.currentItem()
            if item is not None:
                QApplication.clipboard().setText(item.data(Qt.ItemDataRole.UserRole))
        copy_history.clicked.connect(copy_entry)
        def clear_entries():
            if self._history is not None and QMessageBox.question(self, APP_NAME, "Удалить сохранённую историю? / Clear saved history?") == QMessageBox.StandardButton.Yes:
                self._history.clear()
                self.history_cleared.emit()
                refresh_history()
        clear_history.clicked.connect(clear_entries)
        refresh_history()
        hist.addWidget(QLabel("История отключена по умолчанию. Аудио не сохраняется. / Off by default. No audio saved."))

        self._profiles_cb = QCheckBox("Словарь и профили приложений / Dictionary & app profiles")
        self._profiles_cb.setChecked(config.profiles_enabled)
        self._commands_cb = QCheckBox("Голосовые команды / Voice commands")
        self._commands_cb.setChecked(config.voice_commands)
        labs.addWidget(self._profiles_cb)
        labs.addWidget(self._commands_cb)
        labs.addWidget(QLabel("Только префикс Команда / Command: Calculator, Notepad, Settings, minimize/maximize/restore."))
        self._dictionary = QPlainTextEdit()
        path = APP_DIR / "profiles-python.txt"
        try:
            if path.exists() and path.stat().st_size <= 65536:
                self._dictionary.setPlainText(path.read_text(encoding="utf-8-sig"))
        except OSError:
            pass
        self._dictionary.setPlaceholderText("[global]\nджи ти три => GT3\n[notepad.exe]\nэл эм ю => LMU")
        labs.addWidget(QLabel("Формат: фраза => замена; [имя.exe] для отдельных приложений"))
        labs.addWidget(self._dictionary, 1)

        # Buttons
        btn_row = QHBoxLayout()
        uninstall_btn = QPushButton("Удалить приложение...")
        uninstall_btn.setObjectName("DangerBtn")
        uninstall_btn.clicked.connect(self._on_uninstall_clicked)
        update_btn = QPushButton("Обновления")
        update_btn.clicked.connect(self.check_updates_requested.emit)
        btn_row.addWidget(uninstall_btn)
        btn_row.addWidget(update_btn)
        btn_row.addStretch(1)
        cancel_btn = QPushButton("Отмена")
        cancel_btn.clicked.connect(self.reject)
        save_btn = QPushButton("Сохранить")
        save_btn.setObjectName("PrimaryBtn")
        save_btn.clicked.connect(self._on_save)
        btn_row.addWidget(cancel_btn)
        btn_row.addWidget(save_btn)
        root.addLayout(btn_row)

        # Timer for mic level UI bar
        self._meter_timer = QTimer(self)
        self._meter_timer.setInterval(40)
        self._meter_timer.timeout.connect(self._update_mic_bar)

    @staticmethod
    def _select_combo_data(combo: QComboBox, value: str) -> None:
        for i in range(combo.count()):
            if combo.itemData(i) == value:
                combo.setCurrentIndex(i)
                return

    def _populate_mics(self) -> None:
        self._mic_combo.clear()
        self._mic_combo.addItem("Системный микрофон по умолчанию", (None, ""))
        devices = list_input_devices()
        selected_idx = 0
        for dev in devices:
            suffix = " (по умолчанию)" if dev.is_default else ""
            self._mic_combo.addItem(f"{dev.name}{suffix}", (dev.index, dev.name))
            if self._config.input_device_name and dev.name == self._config.input_device_name:
                selected_idx = self._mic_combo.count() - 1
            elif self._config.input_device is not None and dev.index == self._config.input_device and selected_idx == 0:
                selected_idx = self._mic_combo.count() - 1
        self._mic_combo.setCurrentIndex(selected_idx)

    # --- Hotkey capture ---

    def _set_hotkey(self, token: str) -> None:
        self._stop_hotkey_capture()
        self._hotkey_value = token
        self._hotkey_btn.setText(format_hotkey(token))

    @staticmethod
    def _refresh_widget_style(widget) -> None:
        style = widget.style()
        if style is not None:
            style.unpolish(widget)
            style.polish(widget)
        widget.update()

    def _toggle_hotkey_capture(self) -> None:
        if self._capturing:
            self._stop_hotkey_capture()
            self._hotkey_btn.setText(format_hotkey(self._hotkey_value))
            return

        self._capturing = True
        self._capture_pressed.clear()
        self._capture_best.clear()
        self._hotkey_btn.setObjectName("CaptureActive")
        self._refresh_widget_style(self._hotkey_btn)
        self._hotkey_btn.setText("Нажмите клавишу или сочетание...")

        def on_press(key):
            tok = key_to_token(key)
            if not tok:
                return
            if tok == "esc":
                self._captured_hotkey_sig.emit("")
                return
            self._capture_pressed.add(tok)
            if len(self._capture_pressed) >= len(self._capture_best):
                self._capture_best = set(self._capture_pressed)

        def on_release(key):
            tok = key_to_token(key)
            if tok:
                self._capture_pressed.discard(tok)
            if not self._capture_pressed and self._capture_best:
                # Normalize side-specific modifiers to generic if part of a combo
                chosen = set(self._capture_best)
                if len(chosen) > 1:
                    norm = set()
                    for t in chosen:
                        if t in ("ctrl_l", "ctrl_r"):
                            norm.add("ctrl")
                        elif t in ("alt_l", "alt_r"):
                            norm.add("alt")
                        elif t in ("shift_l", "shift_r"):
                            norm.add("shift")
                        else:
                            norm.add(t)
                    chosen = norm
                combo = "+".join(sorted(chosen))
                self._captured_hotkey_sig.emit(combo)

        self._capture_listener = pynput_kb.Listener(on_press=on_press, on_release=on_release)
        self._capture_listener.daemon = True
        self._capture_listener.start()
        def click(x, y, button, pressed):
            token = {"x1":"mouse_x1", "x2":"mouse_x2"}.get(getattr(button, "name", ""))
            if token:
                (on_press if pressed else on_release)(token)
        self._mouse_capture = pynput_mouse.Listener(on_click=click)
        self._mouse_capture.daemon = True
        self._mouse_capture.start()

    def _finish_hotkey_capture(self, combo: str) -> None:
        self._stop_hotkey_capture()
        if combo:
            self._hotkey_value = combo
        self._hotkey_btn.setText(format_hotkey(self._hotkey_value))

    def _stop_hotkey_capture(self) -> None:
        self._capturing = False
        if self._mouse_capture is not None:
            self._mouse_capture.stop()
            self._mouse_capture = None
        self._hotkey_btn.setObjectName("")
        self._refresh_widget_style(self._hotkey_btn)
        if self._capture_listener is not None:
            try:
                self._capture_listener.stop()
            except Exception:
                pass
            self._capture_listener = None

    # --- Mic live test ---

    def _toggle_mic_test(self) -> None:
        if self._test_stream is not None:
            self._stop_mic_test()
            return

        dev_idx, _ = self._mic_combo.currentData() or (None, "")
        self._test_level = 0.0

        def cb(indata, frames, time_info, status):
            rms = float(np.sqrt(np.mean(indata[:, 0] ** 2))) if indata.size else 0.0
            self._test_level = min(1.0, rms * 9.0)

        try:
            self._test_stream = sd.InputStream(
                device=dev_idx,
                channels=1,
                dtype="float32",
                blocksize=512,
                callback=cb,
            )
            self._test_stream.start()
            self._mic_test_btn.setText("Стоп")
            self._meter_timer.start()
        except Exception as exc:
            self._stop_mic_test()
            QMessageBox.warning(
                self,
                f"{APP_NAME} — Микрофон",
                f"Не удалось открыть микрофон:\n{exc}",
            )

    def _update_mic_bar(self) -> None:
        self._mic_bar.setValue(int(self._test_level * 100))

    def _stop_mic_test(self) -> None:
        self._meter_timer.stop()
        if self._test_stream is not None:
            try:
                self._test_stream.stop()
                self._test_stream.close()
            except Exception:
                pass
            self._test_stream = None
        self._mic_bar.setValue(0)
        self._mic_test_btn.setText("Проверить")

    def _on_uninstall_clicked(self) -> None:
        self._stop_hotkey_capture()
        self._stop_mic_test()
        dlg = UninstallConfirmDialog(self)
        if dlg.exec() == QDialog.DialogCode.Accepted:
            rm_models = dlg.remove_models_cb.isChecked()
            rm_app = dlg.remove_app_cb.isChecked()
            if rm_models or rm_app:
                self.accept()
                self.uninstall_requested.emit(rm_models, rm_app)

    def _on_save(self) -> None:
        self._stop_hotkey_capture()
        self._stop_mic_test()

        dev_idx, dev_name = self._mic_combo.currentData() or (None, "")
        self._config.hotkey = self._hotkey_value
        self._config.trigger_mode = self._mode_combo.currentData()
        self._config.floating_mode = self._floating_mode_combo.currentData()
        self._config.show_floating_button = self._config.floating_mode != "hidden"
        self._config.input_device = dev_idx
        self._config.input_device_name = dev_name
        self._config.model_size = self._model_combo.currentData()
        self._config.device = self._device_combo.currentData()
        self._config.language = self._lang_combo.currentData()
        self._config.priority_language = self._priority_combo.currentData()
        self._config.initial_prompt = self._prompt_edit.text().strip()
        self._config.idle_unload_minutes = int(self._idle_unload_combo.currentData() or 0)
        self._config.auto_enter = self._auto_enter_cb.isChecked()
        self._config.trailing_space = self._trailing_space_cb.isChecked()
        self._config.restore_clipboard = self._restore_clip_cb.isChecked()
        self._config.sound_effects = self._sounds_cb.isChecked()
        self._config.autostart = self._autostart_cb.isChecked()
        self._config.auto_check_updates = self._updates_cb.isChecked()
        self._config.history_enabled = self._hist_enable.isChecked()
        self._config.history_days = self._hist_days.value()
        self._config.profiles_enabled = self._profiles_cb.isChecked()
        self._config.voice_commands = self._commands_cb.isChecked()
        source = self._dictionary.toPlainText()
        try:
            Profiles(source)
            path = APP_DIR / "profiles-python.txt"
            if source or path.exists():
                tmp = path.with_suffix(".tmp")
                tmp.write_text(source, encoding="utf-8")
                tmp.replace(path)
        except (ValueError, OSError) as exc:
            QMessageBox.warning(self, APP_NAME, str(exc))
            return
        if self._config.model_size == "tinyasr" and self._config.language not in ("keyboard_layout", "auto", "auto_all", "ru_en", "ru", "en", "uk"):
            QMessageBox.warning(self, APP_NAME, "TinyASR: выберите RU, EN, UK или авто.")
            return

        self.config_saved.emit(self._config)
        self.accept()

    def closeEvent(self, event) -> None:
        self._stop_hotkey_capture()
        self._stop_mic_test()
        super().closeEvent(event)

    def reject(self) -> None:
        self._stop_hotkey_capture()
        self._stop_mic_test()
        super().reject()
