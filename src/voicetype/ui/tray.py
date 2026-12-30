"""System tray icon and context menu for VoiceType."""

from __future__ import annotations

from typing import Callable, List

from PySide6.QtCore import QRectF, Qt
from PySide6.QtGui import QAction, QColor, QIcon, QPainter, QPainterPath, QPen, QPixmap
from PySide6.QtWidgets import QMenu, QSystemTrayIcon

from voicetype import APP_NAME


def make_tray_icon(color_hex: str) -> QIcon:
    """Render a crisp 64x64 microphone badge icon in the requested state color."""
    size = 64
    pix = QPixmap(size, size)
    pix.fill(Qt.GlobalColor.transparent)

    p = QPainter(pix)
    p.setRenderHint(QPainter.RenderHint.Antialiasing, True)

    # Background circle
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(color_hex))
    p.drawEllipse(QRectF(4, 4, 56, 56))

    # White mic body
    p.setBrush(QColor(255, 255, 255))
    p.drawRoundedRect(QRectF(25, 14, 14, 22), 7, 7)

    # Mic cradle & stem
    pen = QPen(QColor(255, 255, 255), 4.0, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap)
    p.setPen(pen)
    p.setBrush(Qt.BrushStyle.NoBrush)
    p.drawArc(QRectF(19, 22, 26, 20), 180 * 16, 180 * 16)
    p.drawLine(32, 42, 32, 49)
    p.drawLine(25, 49, 39, 49)
    p.end()

    return QIcon(pix)


class VoiceTray(QSystemTrayIcon):
    """System tray icon with dynamic state color, quick actions, and dictation history."""

    STATE_COLORS = {
        "idle": "#535358",
        "loading": "#F59E0B",
        "recording": "#EF4444",
        "transcribing": "#73737A",
        "done": "#10B981",
        "error": "#F97316",
    }

    def __init__(
        self,
        *,
        on_toggle_recording: Callable[[], None],
        on_open_settings: Callable[[], None],
        on_toggle_floating: Callable[[], None],
        on_set_floating_mode: Callable[[str], None],
        on_toggle_auto_enter: Callable[[], None],
        on_unload_vram: Callable[[], None],
        on_check_updates: Callable[[], None],
        on_replay_history: Callable[[str], None],
        on_quit: Callable[[], None],
        parent=None,
    ) -> None:
        super().__init__(parent)
        self._on_toggle_recording = on_toggle_recording
        self._on_open_settings = on_open_settings
        self._on_toggle_floating = on_toggle_floating
        self._on_set_floating_mode = on_set_floating_mode
        self._on_toggle_auto_enter = on_toggle_auto_enter
        self._on_unload_vram = on_unload_vram
        self._on_check_updates = on_check_updates
        self._on_replay_history = on_replay_history
        self._on_quit = on_quit

        self._icons = {k: make_tray_icon(v) for k, v in self.STATE_COLORS.items()}
        self.setIcon(self._icons["loading"])
        self.setToolTip(f"{APP_NAME} — загрузка модели...")

        self._menu = QMenu()
        self._menu.setStyleSheet(
            """
            QMenu {
                background-color: #202023;
                color: #F1F5F9;
                border: 1px solid #3C3C42;
                border-radius: 8px;
                padding: 6px;
                font-family: 'Segoe UI';
                font-size: 9pt;
            }
            QMenu::item {
                padding: 7px 18px;
                border-radius: 5px;
            }
            QMenu::item:selected {
                background-color: #312E81;
            }
            QMenu::separator {
                height: 1px;
                background: #273043;
                margin: 5px 8px;
            }
            """
        )

        self._status_action = QAction("Загрузка модели...", self._menu)
        self._status_action.setEnabled(False)
        self._menu.addAction(self._status_action)
        self._menu.addSeparator()

        self._rec_action = QAction("Начать запись", self._menu)
        self._rec_action.triggered.connect(self._on_toggle_recording)
        self._menu.addAction(self._rec_action)

        self._floating_action = QAction("Скрыть плавающую кнопку", self._menu)
        self._floating_action.triggered.connect(self._on_toggle_floating)
        self._menu.addAction(self._floating_action)

        self._vis_menu = QMenu("Режим плавающей кнопки", self._menu)
        self._vis_menu.setStyleSheet(self._menu.styleSheet())
        self._vis_actions: dict[str, QAction] = {}
        for mode_key, label in [
            ("always", "Всегда показывать"),
            ("recording", "Только при записи (автоскрытие)"),
            ("hidden", "Скрыта"),
        ]:
            act = QAction(label, self._vis_menu)
            act.setCheckable(True)
            act.triggered.connect(lambda checked=False, m=mode_key: self._on_set_floating_mode(m))
            self._vis_menu.addAction(act)
            self._vis_actions[mode_key] = act
        self._menu.addMenu(self._vis_menu)

        self._auto_enter_action = QAction("Нажимать Enter после вставки", self._menu)
        self._auto_enter_action.setCheckable(True)
        self._auto_enter_action.setChecked(False)
        self._auto_enter_action.triggered.connect(self._on_toggle_auto_enter)
        self._menu.addAction(self._auto_enter_action)

        self._history_menu = QMenu("Последние фразы (вставить снова)", self._menu)
        self._history_menu.setStyleSheet(self._menu.styleSheet())
        self._menu.addMenu(self._history_menu)
        self.update_history([])

        self._menu.addSeparator()

        self._unload_action = QAction("Выгрузить из видеопамяти (VRAM)", self._menu)
        self._unload_action.triggered.connect(self._on_unload_vram)
        self._menu.addAction(self._unload_action)

        self._update_action = QAction("Проверить обновления...", self._menu)
        self._update_action.triggered.connect(self._on_check_updates)
        self._menu.addAction(self._update_action)

        self._settings_action = QAction("Настройки...", self._menu)
        self._settings_action.triggered.connect(self._on_open_settings)
        self._menu.addAction(self._settings_action)

        self._quit_action = QAction("Выход", self._menu)
        self._quit_action.triggered.connect(self._on_quit)
        self._menu.addAction(self._quit_action)

        self.setContextMenu(self._menu)
        self.activated.connect(self._on_activated)

    def context_menu(self) -> QMenu:
        return self._menu

    def _on_activated(self, reason: QSystemTrayIcon.ActivationReason) -> None:
        if reason == QSystemTrayIcon.ActivationReason.Trigger:
            self._on_toggle_floating()
        elif reason == QSystemTrayIcon.ActivationReason.MiddleClick:
            self._on_open_settings()

    def set_state(self, state: str, tooltip: str, status_line: str) -> None:
        self.setIcon(self._icons.get(state, self._icons["idle"]))
        self.setToolTip(tooltip)
        self._status_action.setText(status_line)
        self._rec_action.setText("Остановить запись" if state == "recording" else "Начать запись")

    def set_unload_enabled(self, enabled: bool) -> None:
        self._unload_action.setEnabled(enabled)
        self._unload_action.setText(
            "Выгрузить из видеопамяти (VRAM)" if enabled else "Видеопамять свободна (спящий режим)"
        )

    def sync_checks(self, floating_mode: str, is_visible: bool, auto_enter: bool) -> None:
        self._floating_action.setText(
            "Скрыть плавающую кнопку" if is_visible else "Показать плавающую кнопку"
        )
        for key, act in self._vis_actions.items():
            act.setChecked(key == floating_mode)
        self._auto_enter_action.setChecked(auto_enter)

    def update_history(self, items: List[str]) -> None:
        self._history_menu.clear()
        if not items:
            empty = QAction("Пока пусто", self._history_menu)
            empty.setEnabled(False)
            self._history_menu.addAction(empty)
            return
        for text in items[:10]:
            preview = text if len(text) <= 52 else text[:49] + "..."
            act = QAction(preview, self._history_menu)
            act.triggered.connect(lambda checked=False, t=text: self._on_replay_history(t))
            self._history_menu.addAction(act)
