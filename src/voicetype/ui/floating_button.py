"""Always-on-top, non-focus-stealing floating microphone pill with live voice visualizer."""

from __future__ import annotations

import ctypes
import math
import time
from ctypes import wintypes
from typing import Optional

from PySide6.QtCore import QPoint, QRectF, Qt, QTimer, Signal
from PySide6.QtGui import (
    QColor,
    QCursor,
    QFont,
    QLinearGradient,
    QPainter,
    QPainterPath,
    QPen,
)
from PySide6.QtWidgets import QApplication, QWidget

# Win32 constants for non-activating floating overlay
GWL_EXSTYLE = -20
WS_EX_TOPMOST = 0x00000008
WS_EX_TOOLWINDOW = 0x00000080
WS_EX_NOACTIVATE = 0x08000000
WM_MOUSEACTIVATE = 0x0021
MA_NOACTIVATE = 3


class MSG(ctypes.Structure):
    _fields_ = [
        ("hwnd", wintypes.HWND),
        ("message", wintypes.UINT),
        ("wParam", wintypes.WPARAM),
        ("lParam", wintypes.LPARAM),
        ("time", wintypes.DWORD),
        ("pt", wintypes.POINT),
    ]


def _apply_noactivate_style(hwnd: int) -> None:
    try:
        user32 = ctypes.windll.user32
        get_fn = getattr(user32, "GetWindowLongPtrW", user32.GetWindowLongW)
        set_fn = getattr(user32, "SetWindowLongPtrW", user32.SetWindowLongW)
        get_fn.argtypes = [wintypes.HWND, ctypes.c_int]
        get_fn.restype = ctypes.c_ssize_t
        set_fn.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_ssize_t]
        set_fn.restype = ctypes.c_ssize_t

        style = get_fn(hwnd, GWL_EXSTYLE)
        new_style = style | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST
        set_fn(hwnd, GWL_EXSTYLE, new_style)
    except Exception:
        pass


class FloatingMicButton(QWidget):
    """Glassmorphic floating pill that never steals keyboard focus from active text fields."""

    clicked = Signal()
    hide_requested = Signal()
    flash_finished = Signal()
    right_clicked = Signal(QPoint)
    position_changed = Signal(int, int)

    STATE_LOADING = "loading"
    STATE_IDLE = "idle"
    STATE_RECORDING = "recording"
    STATE_TRANSCRIBING = "transcribing"
    STATE_DONE = "done"
    STATE_ERROR = "error"

    def __init__(self, hotkey_label: str = "Правый Ctrl") -> None:
        super().__init__(
            None,
            Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowStaysOnTopHint
            | Qt.WindowType.Tool
            | Qt.WindowType.WindowDoesNotAcceptFocus,
        )
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating, True)
        self.setMouseTracking(True)
        self.setCursor(QCursor(Qt.CursorShape.PointingHandCursor))
        self.setFixedSize(278, 58)

        self._state: str = self.STATE_LOADING
        self._hotkey_label: str = hotkey_label
        self._language: str = "auto"
        self._status_text: str = "Загрузка..."
        self._level: float = 0.0
        self._smooth_level: float = 0.0
        self._bars: list[float] = [0.12] * 11
        self._phase: float = 0.0
        self._hovered: bool = False
        self._close_hovered: bool = False
        self._rec_start_time: float = 0.0

        # Drag vs click tracking
        self._press_global: Optional[QPoint] = None
        self._drag_origin: Optional[QPoint] = None
        self._dragging: bool = False
        self._left_pressed_on_body: bool = False

        # Animation timer (30 FPS — runs ONLY while visible & in an animated state)
        self._anim_timer = QTimer(self)
        self._anim_timer.setInterval(33)
        self._anim_timer.timeout.connect(self._tick_animation)

        # Auto-reset timer for DONE / ERROR flashes
        self._flash_timer = QTimer(self)
        self._flash_timer.setSingleShot(True)
        self._flash_timer.timeout.connect(self._end_flash)

        self._set_default_position()

    def _set_default_position(self) -> None:
        screen = QApplication.primaryScreen()
        if screen:
            geo = screen.availableGeometry()
            x = geo.x() + (geo.width() - self.width()) // 2
            y = geo.y() + geo.height() - self.height() - 28
            self.move(x, y)

    def restore_position(self, x: Optional[int], y: Optional[int]) -> None:
        if x is None or y is None:
            self._set_default_position()
            return
        # Ensure position is visible on at least one monitor
        for screen in QApplication.screens():
            geo = screen.availableGeometry()
            if geo.contains(x + self.width() // 2, y + self.height() // 2):
                self.move(x, y)
                return
        self._set_default_position()

    def _sync_anim_timer(self) -> None:
        needs_anim = self.isVisible() and self._state in (
            self.STATE_RECORDING,
            self.STATE_TRANSCRIBING,
            self.STATE_LOADING,
        )
        if needs_anim and not self._anim_timer.isActive():
            self._anim_timer.start()
        elif not needs_anim and self._anim_timer.isActive():
            self._anim_timer.stop()

    def showEvent(self, event) -> None:
        super().showEvent(event)
        _apply_noactivate_style(int(self.winId()))
        self._sync_anim_timer()

    def hideEvent(self, event) -> None:
        super().hideEvent(event)
        self._sync_anim_timer()

    def nativeEvent(self, eventType, message):
        # Prevent Windows from activating our overlay when clicked or dragged
        if eventType in (b"windows_generic_MSG", "windows_generic_MSG"):
            try:
                msg = MSG.from_address(int(message))
                if msg.message == WM_MOUSEACTIVATE:
                    return True, MA_NOACTIVATE
            except Exception:
                pass
        return super().nativeEvent(eventType, message)

    def set_hotkey_label(self, label: str) -> None:
        self._hotkey_label = label
        if self._state == self.STATE_IDLE:
            self.update()

    def set_language(self, language: str) -> None:
        self._language = language
        self.update()

    def set_audio_level(self, level: float) -> None:
        self._level = max(0.0, min(1.0, float(level)))

    def set_state(self, state: str, message: str = "", flash_ms: int = 0) -> None:
        self._flash_timer.stop()
        self._state = state
        self._status_text = message
        if state == self.STATE_RECORDING:
            self._rec_start_time = time.monotonic()
        elif state != self.STATE_RECORDING:
            self._level = 0.0
        if flash_ms > 0:
            self._flash_timer.start(flash_ms)
        self._sync_anim_timer()
        self.update()

    def _end_flash(self) -> None:
        if self._state in (self.STATE_DONE, self.STATE_ERROR):
            self._state = self.STATE_IDLE
            self._status_text = ""
            self._sync_anim_timer()
            self.update()
            self.flash_finished.emit()

    def _close_button_rect(self) -> QRectF:
        return QRectF(self.width() - 43.0, (self.height() - 30.0) / 2.0, 30.0, 30.0)

    def _show_close_button(self) -> bool:
        return self._hovered and self._state == self.STATE_IDLE and not self._dragging

    def _tick_animation(self) -> None:
        self._phase += 0.18
        if self._state == self.STATE_RECORDING:
            self._smooth_level = self._smooth_level * 0.55 + self._level * 0.45
            weights = [0.46, 0.58, 0.78, 0.92, 0.84, 1.0, 0.85, 0.93, 0.73, 0.56, 0.42]
            for i, w in enumerate(weights):
                wave_mod = 0.72 + 0.28 * math.sin(self._phase * 1.4 + i * 1.1)
                target = max(0.10, min(1.0, (0.10 + self._smooth_level * 1.25) * w * wave_mod))
                self._bars[i] = self._bars[i] * 0.45 + target * 0.55
            self.update()
        elif self._state in (self.STATE_TRANSCRIBING, self.STATE_LOADING):
            self.update()

    # --- Mouse events (click = toggle, drag = reposition, right-click = menu) ---

    def enterEvent(self, event) -> None:
        self._hovered = True
        self.update()
        super().enterEvent(event)

    def leaveEvent(self, event) -> None:
        self._hovered = False
        self._close_hovered = False
        self.update()
        super().leaveEvent(event)

    def mousePressEvent(self, event) -> None:
        if event.button() == Qt.MouseButton.LeftButton:
            if self._show_close_button() and self._close_button_rect().contains(event.position()):
                self._press_global = None
                self._drag_origin = None
                self._dragging = False
                self._left_pressed_on_body = False
                self._hovered = False
                self._close_hovered = False
                self.hide_requested.emit()
                event.accept()
                return
            self._press_global = event.globalPosition().toPoint()
            self._drag_origin = self.pos()
            self._dragging = False
            self._left_pressed_on_body = True
            event.accept()
        elif event.button() == Qt.MouseButton.RightButton:
            self.right_clicked.emit(event.globalPosition().toPoint())
            event.accept()

    def mouseMoveEvent(self, event) -> None:
        if self._press_global is not None and self._drag_origin is not None:
            delta = event.globalPosition().toPoint() - self._press_global
            if not self._dragging and (abs(delta.x()) > 6 or abs(delta.y()) > 6):
                self._dragging = True
                self._close_hovered = False
                self.setCursor(QCursor(Qt.CursorShape.ClosedHandCursor))
            if self._dragging:
                self.move(self._drag_origin + delta)
            event.accept()
            return

        over_close = self._show_close_button() and self._close_button_rect().contains(event.position())
        if over_close != self._close_hovered:
            self._close_hovered = over_close
            self.setToolTip("Скрыть кнопку (вернуть — клик в трее)" if over_close else "")
            self.update()

    def mouseReleaseEvent(self, event) -> None:
        if event.button() == Qt.MouseButton.LeftButton:
            if not self._left_pressed_on_body:
                self._press_global = None
                self._drag_origin = None
                self._dragging = False
                event.accept()
                return
            self._left_pressed_on_body = False
            was_dragging = self._dragging
            self._press_global = None
            self._drag_origin = None
            self._dragging = False
            self.setCursor(QCursor(Qt.CursorShape.PointingHandCursor))
            if was_dragging:
                p = self.pos()
                self.position_changed.emit(p.x(), p.y())
            else:
                self.clicked.emit()
            event.accept()

    # --- Custom vector painting ---

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        rect = QRectF(4, 4, self.width() - 8, self.height() - 8)
        radius = rect.height() / 2
        cy = rect.center().y()

        # A restrained, floating charcoal control; status is conveyed by a small
        # indicator, never a full-screen flash. No OpenAI assets are used.
        shadow = QPainterPath()
        shadow.addRoundedRect(rect.adjusted(-2, -2, 2, 2), radius + 2, radius + 2)
        p.fillPath(shadow, QColor(0, 0, 0, 60))
        pill = QPainterPath()
        pill.addRoundedRect(rect, radius, radius)
        grad = QLinearGradient(rect.topLeft(), rect.bottomLeft())
        grad.setColorAt(0, QColor(39, 39, 41, 247))
        grad.setColorAt(1, QColor(22, 22, 24, 249))
        p.fillPath(pill, grad)
        p.setPen(QPen(QColor(132, 132, 137, 130 if self._hovered else 82), 1))
        p.drawPath(pill)

        cx = rect.left() + 25
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(61, 61, 64))
        p.drawEllipse(QRectF(cx - 16, cy - 16, 32, 32))
        self._draw_status_icon(p, cx, cy)

        left = rect.left() + 49
        right = rect.right() - 50
        title = QRectF(left, rect.top() + 7, right - left, 18)
        lower = QRectF(left, rect.top() + 26, right - left, 17)
        if self._state == self.STATE_RECORDING:
            self._text(p, title, "Слушаю  ·  " + self._language.upper(), "#F5F5F5", 10, True)
            self._draw_waveform(p, lower)
        elif self._state in (self.STATE_LOADING, self.STATE_TRANSCRIBING):
            title_text = self._status_text or ("Запуск модели" if self._state == self.STATE_LOADING else "Распознаю")
            self._text(p, title, title_text.rstrip("."), "#F5F5F5", 10, True)
            label = "Распознаю  ·  " + self._language.upper() if self._state == self.STATE_TRANSCRIBING else "Подготовка модели"
            self._text(p, lower, label, "#A8A8AC", 8)
        elif self._state == self.STATE_DONE:
            self._text(p, title, self._status_text or "Готово", "#F5F5F5", 10, True)
            self._text(p, lower, "Диктовка завершена", "#A8A8AC", 8)
        elif self._state == self.STATE_ERROR:
            self._text(p, title, self._status_text or "Ошибка", "#FFB7A7", 10, True)
            self._text(p, lower, "Попробуйте ещё раз", "#A8A8AC", 8)
        else:
            self._text(p, title, "SMART говорилка", "#F5F5F5", 10, True)
            self._text(p, lower, self._hotkey_label + "  ·  Диктовка", "#A8A8AC", 8)

        control = self._close_button_rect()
        x, y = control.center().x(), control.center().y()
        p.setPen(Qt.PenStyle.NoPen)
        if self._state == self.STATE_RECORDING:
            p.setBrush(QColor("#F4F4F4"))
            p.drawEllipse(control)
            p.setBrush(QColor("#1B1B1D"))
            p.drawRoundedRect(QRectF(x - 5, y - 5, 10, 10), 2, 2)
        elif self._state in (self.STATE_LOADING, self.STATE_TRANSCRIBING):
            p.setPen(QPen(QColor("#D7D7DB"), 2, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.setBrush(Qt.BrushStyle.NoBrush)
            p.drawArc(QRectF(x - 8, y - 8, 16, 16), int(self._phase * 900) % 5760, 240 * 16)
        elif self._show_close_button():
            p.setBrush(QColor("#49494D" if self._close_hovered else "#333336"))
            p.drawEllipse(control)
            p.setPen(QPen(QColor("#D7D7DB"), 1.5, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.drawLine(QPoint(int(x - 4), int(y - 4)), QPoint(int(x + 4), int(y + 4)))
            p.drawLine(QPoint(int(x + 4), int(y - 4)), QPoint(int(x - 4), int(y + 4)))
        elif self._state == self.STATE_IDLE:
            p.setBrush(QColor("#57575C"))
            for offset in (-4, 0, 4):
                p.drawEllipse(QRectF(x - 1.2, y + offset - 1.2, 2.4, 2.4))
        p.end()

    def _draw_status_icon(self, p: QPainter, cx: float, cy: float) -> None:
        p.save()
        color = QColor("#F6F6F6")
        p.setPen(Qt.PenStyle.NoPen)
        if self._state == self.STATE_RECORDING:
            color = QColor("#FF6961")
            p.setBrush(color)
            p.drawEllipse(QRectF(cx - 5, cy - 5, 10, 10))
        elif self._state == self.STATE_DONE:
            p.setPen(QPen(QColor("#96E5B6"), 2.2, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap, Qt.PenJoinStyle.RoundJoin))
            path = QPainterPath()
            path.moveTo(cx - 6, cy)
            path.lineTo(cx - 2, cy + 4)
            path.lineTo(cx + 6, cy - 4)
            p.drawPath(path)
        elif self._state == self.STATE_ERROR:
            p.setBrush(QColor("#FF9A87"))
            p.drawRoundedRect(QRectF(cx - 1, cy - 7, 2, 9), 1, 1)
            p.drawEllipse(QRectF(cx - 1.3, cy + 5, 2.6, 2.6))
        else:
            p.setBrush(color)
            p.drawRoundedRect(QRectF(cx - 3.2, cy - 8, 6.4, 10), 3.2, 3.2)
            p.setPen(QPen(color, 1.6, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.setBrush(Qt.BrushStyle.NoBrush)
            p.drawArc(QRectF(cx - 6, cy - 4, 12, 9.5), 180 * 16, 180 * 16)
            p.drawLine(QPoint(int(cx), int(cy + 6)), QPoint(int(cx), int(cy + 9)))
            p.drawLine(QPoint(int(cx - 3), int(cy + 9)), QPoint(int(cx + 3), int(cy + 9)))
        p.restore()

    def _draw_waveform(self, p: QPainter, area: QRectF) -> None:
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor("#E6E6E8"))
        for i, level in enumerate(self._bars):
            h = max(3.0, min(15.0, level * 16))
            x = area.left() + i * 5
            p.drawRoundedRect(QRectF(x, area.center().y() - h / 2, 2.5, h), 1.25, 1.25)
        elapsed = max(0, int(time.monotonic() - self._rec_start_time))
        mins, secs = divmod(elapsed, 60)
        timer_area = QRectF(area.left() + 63, area.top(), area.width() - 63, area.height())
        self._text(p, timer_area, f"{mins:02d}:{secs:02d}", "#A8A8AC", 8)

    @staticmethod
    def _text(p: QPainter, rect: QRectF, text: str, color: str, size: int, bold: bool = False) -> None:
        font = QFont("Segoe UI", size)
        if bold:
            font.setWeight(QFont.Weight.DemiBold)
        p.setFont(font)
        p.setPen(QColor(color))
        text = p.fontMetrics().elidedText(text, Qt.TextElideMode.ElideRight, int(rect.width()))
        p.drawText(rect, Qt.AlignmentFlag.AlignLeft | Qt.AlignmentFlag.AlignVCenter, text)
