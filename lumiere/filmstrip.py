"""Picasa + Telegram GroupThumbs style bottom thumbnail filmstrip."""

from __future__ import annotations

from pathlib import Path

from PySide6.QtCore import QRect, QSize, Qt, Signal
from PySide6.QtGui import QColor, QMouseEvent, QPainter, QPen, QPixmap
from PySide6.QtWidgets import QWidget

from .media_loader import MediaCache, is_video


class FilmstripWidget(QWidget):
    """Fast custom-painted horizontal filmstrip with active highlight and video badges."""

    item_selected = Signal(int)

    THUMB_W = 74
    THUMB_H = 52
    GAP = 6
    PAD_Y = 8

    def __init__(self, cache: MediaCache, parent: QWidget | None = None):
        super().__init__(parent)
        self._cache = cache
        self._files: list[Path] = []
        self._current_index = -1
        self._hover_index = -1
        self._scroll_x = 0.0
        self.setFixedHeight(self.THUMB_H + self.PAD_Y * 2)
        self.setMouseTracking(True)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self._cache.thumb_loaded.connect(lambda _k, _pm: self.update())

    def set_files(self, files: list[Path], current_index: int) -> None:
        self._files = files
        self._current_index = current_index
        self._center_on_current()
        self.update()

    def set_current_index(self, index: int) -> None:
        self._current_index = index
        self._center_on_current()
        self.update()

    def _step(self) -> int:
        return self.THUMB_W + self.GAP

    def _center_on_current(self) -> None:
        if not self._files or self._current_index < 0:
            self._scroll_x = 0.0
            return
        total_w = len(self._files) * self._step() - self.GAP
        if total_w <= self.width() - 24:
            self._scroll_x = -(self.width() - total_w) / 2.0
            return
        item_center = self._current_index * self._step() + self.THUMB_W / 2.0
        target = item_center - self.width() / 2.0
        max_scroll = max(0.0, total_w - self.width() + 24)
        self._scroll_x = max(-12.0, min(max_scroll, target))

    def resizeEvent(self, event) -> None:
        super().resizeEvent(event)
        self._center_on_current()

    def wheelEvent(self, event) -> None:
        delta = event.angleDelta().y() or event.angleDelta().x()
        total_w = len(self._files) * self._step() - self.GAP
        if total_w > self.width() - 24:
            max_scroll = total_w - self.width() + 24
            self._scroll_x = max(-12.0, min(max_scroll, self._scroll_x - delta * 0.6))
            self.update()
        event.accept()

    def _index_at(self, x: float) -> int:
        if not self._files:
            return -1
        rel = x + self._scroll_x
        if rel < 0:
            return -1
        idx = int(rel // self._step())
        if 0 <= idx < len(self._files):
            offset_in_cell = rel - idx * self._step()
            if offset_in_cell <= self.THUMB_W:
                return idx
        return -1

    def mouseMoveEvent(self, event: QMouseEvent) -> None:
        idx = self._index_at(event.position().x())
        if idx != self._hover_index:
            self._hover_index = idx
            self.update()

    def leaveEvent(self, event) -> None:
        self._hover_index = -1
        self.update()

    def mousePressEvent(self, event: QMouseEvent) -> None:
        if event.button() == Qt.MouseButton.LeftButton:
            idx = self._index_at(event.position().x())
            if idx >= 0:
                self.item_selected.emit(idx)
                event.accept()

    def paintEvent(self, event) -> None:
        if not self._files:
            return
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)
        painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)

        # Compact rounded dark glass pill
        painter.setBrush(QColor(16, 16, 20, 215))
        painter.setPen(QPen(QColor(255, 255, 255, 28), 1))
        painter.drawRoundedRect(self.rect().adjusted(0, 0, -1, -1), 10, 10)

        step = self._step()
        first = max(0, int((self._scroll_x - self.THUMB_W) // step))
        last = min(
            len(self._files) - 1,
            int((self._scroll_x + self.width() + self.THUMB_W) // step),
        )

        for i in range(first, last + 1):
            x = round(i * step - self._scroll_x)
            y = self.PAD_Y
            rect = QRect(x, y, self.THUMB_W, self.THUMB_H)
            path = self._files[i]

            is_cur = i == self._current_index
            is_hov = i == self._hover_index

            painter.save()
            painter.setClipRect(rect)
            painter.fillRect(rect, QColor(32, 32, 38))

            pm: QPixmap | None = self._cache.get_thumb(
                path, QSize(self.THUMB_W, self.THUMB_H)
            )
            if pm and not pm.isNull():
                scaled = pm.scaled(
                    self.THUMB_W,
                    self.THUMB_H,
                    Qt.AspectRatioMode.KeepAspectRatioByExpanding,
                    Qt.TransformationMode.SmoothTransformation,
                )
                sx = (scaled.width() - self.THUMB_W) // 2
                sy = (scaled.height() - self.THUMB_H) // 2
                painter.drawPixmap(
                    rect, scaled, QRect(sx, sy, self.THUMB_W, self.THUMB_H)
                )

            if is_video(path):
                badge = QRect(rect.right() - 18, rect.bottom() - 16, 15, 13)
                painter.setBrush(QColor(0, 0, 0, 175))
                painter.setPen(Qt.PenStyle.NoPen)
                painter.drawRoundedRect(badge, 3, 3)
                painter.setPen(QColor(255, 255, 255))
                painter.drawText(badge, Qt.AlignmentFlag.AlignCenter, "▶")

            painter.restore()

            if is_cur:
                painter.setPen(QPen(QColor("#ffffff"), 2.0))
                painter.setBrush(Qt.BrushStyle.NoBrush)
                painter.drawRoundedRect(rect.adjusted(1, 1, -1, -1), 4, 4)
            else:
                # Subtle dim overlay on inactive Picasa filmstrip frames
                painter.fillRect(rect, QColor(0, 0, 0, 85))
                if is_hov:
                    painter.setPen(QPen(QColor(255, 255, 255, 190), 1.5))
                    painter.setBrush(Qt.BrushStyle.NoBrush)
                    painter.drawRoundedRect(rect.adjusted(1, 1, -1, -1), 4, 4)
