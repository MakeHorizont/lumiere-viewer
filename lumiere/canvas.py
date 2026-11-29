"""Picasa-grade fast image canvas with zoom-to-cursor, pan, rotation, flip, GIF, and minimap."""

from __future__ import annotations

from pathlib import Path

from PySide6.QtCore import QPointF, QRectF, QSize, Qt, Signal
from PySide6.QtGui import (
    QColor,
    QMouseEvent,
    QMovie,
    QPainter,
    QPen,
    QPixmap,
    QWheelEvent,
)
from PySide6.QtWidgets import QWidget


class ImageCanvas(QWidget):
    """Hardware-accelerated image canvas with Picasa zoom minimap & Telegram smooth zoom."""

    zoom_changed = Signal(float)  # effective zoom percentage (e.g. 1.0 = 100%)
    clicked_empty = Signal()
    request_prev = Signal()
    request_next = Signal()

    def __init__(self, parent: QWidget | None = None):
        super().__init__(parent)
        self._pixmap: QPixmap | None = None
        self._movie: QMovie | None = None
        self._error_text: str = ""
        self._rotation = 0  # 0, 90, 180, 270
        self._flip_h = False

        self._fit_mode = True
        self._zoom = 1.0
        self._pan = QPointF(0.0, 0.0)
        self._dragging = False
        self._drag_last = QPointF()
        self.setMouseTracking(True)
        self.setFocusPolicy(Qt.FocusPolicy.NoFocus)

    def clear(self) -> None:
        self._stop_movie()
        self._pixmap = None
        self._error_text = ""
        self.update()

    def set_error(self, msg: str) -> None:
        self._stop_movie()
        self._pixmap = None
        self._error_text = msg
        self.update()

    def _stop_movie(self) -> None:
        if self._movie is not None:
            self._movie.stop()
            self._movie.deleteLater()
            self._movie = None

    def set_image(self, pixmap: QPixmap, path: Path | None = None) -> None:
        self._stop_movie()
        self._error_text = ""
        self._pixmap = pixmap
        self._rotation = 0
        self._flip_h = False
        self._fit_mode = True
        self._pan = QPointF(0.0, 0.0)

        if path and path.suffix.lower() in (".gif", ".webp"):
            movie = QMovie(str(path))
            if movie.isValid() and movie.frameCount() != 1:
                self._movie = movie
                self._movie.frameChanged.connect(self._on_movie_frame)
                self._movie.start()

        self._recompute_fit_zoom()
        self.update()

    def _on_movie_frame(self) -> None:
        if self._movie:
            self._pixmap = self._movie.currentPixmap()
            self.update()

    def current_pixmap(self) -> QPixmap | None:
        return self._pixmap

    def _transformed_size(self) -> QSize:
        if not self._pixmap or self._pixmap.isNull():
            return QSize(0, 0)
        s = self._pixmap.size()
        if self._rotation % 180 != 0:
            return QSize(s.height(), s.width())
        return s

    def _fit_zoom_factor(self) -> float:
        ts = self._transformed_size()
        if (
            ts.width() <= 0
            or ts.height() <= 0
            or self.width() <= 0
            or self.height() <= 0
        ):
            return 1.0
        pad = 24
        avail_w = max(1, self.width() - pad)
        avail_h = max(1, self.height() - pad)
        return min(avail_w / ts.width(), avail_h / ts.height(), 1.0)

    def _recompute_fit_zoom(self) -> None:
        if self._fit_mode:
            self._zoom = self._fit_zoom_factor()
            self._pan = QPointF(0.0, 0.0)
            self.zoom_changed.emit(self._zoom)

    def resizeEvent(self, event) -> None:
        super().resizeEvent(event)
        self._recompute_fit_zoom()

    def zoom_fit(self) -> None:
        self._fit_mode = True
        self._recompute_fit_zoom()
        self.update()

    def zoom_actual(self) -> None:
        self._fit_mode = False
        self._zoom = 1.0
        self._pan = QPointF(0.0, 0.0)
        self.zoom_changed.emit(self._zoom)
        self.update()

    def zoom_by(self, factor: float, anchor: QPointF | None = None) -> None:
        if not self._pixmap or self._pixmap.isNull():
            return
        if anchor is None:
            anchor = QPointF(self.width() / 2.0, self.height() / 2.0)

        old_zoom = self._zoom
        new_zoom = max(0.05, min(20.0, old_zoom * factor))
        if abs(new_zoom - old_zoom) < 1e-5:
            return

        self._fit_mode = False
        center = QPointF(self.width() / 2.0, self.height() / 2.0)
        rel = anchor - center - self._pan
        ratio = new_zoom / old_zoom
        self._pan = anchor - center - rel * ratio
        self._zoom = new_zoom
        self._clamp_pan()
        self.zoom_changed.emit(self._zoom)
        self.update()

    def rotate_left(self) -> None:
        self._rotation = (self._rotation - 90) % 360
        self._recompute_fit_zoom()
        self.update()

    def rotate_right(self) -> None:
        self._rotation = (self._rotation + 90) % 360
        self._recompute_fit_zoom()
        self.update()

    def flip_horizontal(self) -> None:
        self._flip_h = not self._flip_h
        self.update()

    def _clamp_pan(self) -> None:
        ts = self._transformed_size()
        disp_w = ts.width() * self._zoom
        disp_h = ts.height() * self._zoom
        # Allow free dragging across viewport while keeping at least 60px visible
        max_x = max(self.width() / 2.0, (disp_w + self.width()) / 2.0 - 60.0)
        max_y = max(self.height() / 2.0, (disp_h + self.height()) / 2.0 - 60.0)
        self._pan.setX(max(-max_x, min(max_x, self._pan.x())))
        self._pan.setY(max(-max_y, min(max_y, self._pan.y())))

    def wheelEvent(self, event: QWheelEvent) -> None:
        delta = event.angleDelta().y()
        if delta == 0:
            return
        factor = 1.15 if delta > 0 else (1.0 / 1.15)
        self.zoom_by(factor, event.position())
        event.accept()

    def mouseDoubleClickEvent(self, event: QMouseEvent) -> None:
        if event.button() == Qt.MouseButton.LeftButton:
            if self._fit_mode:
                self._fit_mode = False
                self._zoom = 1.0
                self._pan = QPointF(0.0, 0.0)
                self.zoom_changed.emit(self._zoom)
            else:
                self.zoom_fit()
            self.update()
            event.accept()

    def _image_screen_rect(self) -> QRectF:
        ts = self._transformed_size()
        w = ts.width() * self._zoom
        h = ts.height() * self._zoom
        cx = self.width() / 2.0 + self._pan.x()
        cy = self.height() / 2.0 + self._pan.y()
        return QRectF(cx - w / 2.0, cy - h / 2.0, w, h)

    def mousePressEvent(self, event: QMouseEvent) -> None:
        if event.button() == Qt.MouseButton.LeftButton:
            if (
                self._pixmap
                and not self._pixmap.isNull()
                and self._image_screen_rect().contains(event.position())
            ):
                # Picasa behavior: grab & drag photo anywhere on screen at any zoom
                self._dragging = True
                self._drag_last = event.position()
                self.setCursor(Qt.CursorShape.ClosedHandCursor)
                event.accept()
                return
            self.clicked_empty.emit()
            event.accept()
            return
        super().mousePressEvent(event)

    def mouseMoveEvent(self, event: QMouseEvent) -> None:
        if self._dragging:
            delta = event.position() - self._drag_last
            self._drag_last = event.position()
            self._pan += delta
            self._clamp_pan()
            self.update()
            event.accept()
            return
        super().mouseMoveEvent(event)

    def mouseReleaseEvent(self, event: QMouseEvent) -> None:
        if self._dragging and event.button() == Qt.MouseButton.LeftButton:
            self._dragging = False
            self.setCursor(Qt.CursorShape.ArrowCursor)
            event.accept()
            return
        super().mouseReleaseEvent(event)

    def paintEvent(self, event) -> None:
        painter = QPainter(self)
        painter.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform)
        painter.setRenderHint(QPainter.RenderHint.Antialiasing)

        if not self._pixmap or self._pixmap.isNull():
            painter.setPen(
                QColor(220, 120, 120) if self._error_text else QColor(150, 150, 160)
            )
            painter.drawText(
                self.rect(),
                Qt.AlignmentFlag.AlignCenter,
                self._error_text or "Drop image here",
            )
            return

        cx = self.width() / 2.0 + self._pan.x()
        cy = self.height() / 2.0 + self._pan.y()

        painter.save()
        painter.translate(cx, cy)
        painter.scale(self._zoom, self._zoom)
        if self._flip_h:
            painter.scale(-1.0, 1.0)
        if self._rotation:
            painter.rotate(self._rotation)

        pw = self._pixmap.width()
        ph = self._pixmap.height()
        # Subtle Picasa drop-shadow behind the centered photo
        painter.fillRect(
            QRectF(-pw / 2.0 + 4 / self._zoom, -ph / 2.0 + 6 / self._zoom, pw, ph),
            QColor(0, 0, 0, 110),
        )
        painter.drawPixmap(QPointF(-pw / 2.0, -ph / 2.0), self._pixmap)
        painter.restore()

        # Picasa-style Zoom Minimap when zoomed beyond viewport
        ts = self._transformed_size()
        disp_w = ts.width() * self._zoom
        disp_h = ts.height() * self._zoom
        if disp_w > self.width() + 4 or disp_h > self.height() + 4:
            self._draw_minimap(painter, ts, disp_w, disp_h)

    def _draw_minimap(
        self, painter: QPainter, ts: QSize, disp_w: float, disp_h: float
    ) -> None:
        max_mini = 128.0
        scale = min(max_mini / max(1, ts.width()), max_mini / max(1, ts.height()))
        mw = ts.width() * scale
        mh = ts.height() * scale
        margin = 18.0
        mx = self.width() - mw - margin
        my = self.height() - mh - margin - 80.0
        if my < 60:
            my = 60.0

        mini_rect = QRectF(mx, my, mw, mh)
        painter.save()
        painter.setBrush(QColor(0, 0, 0, 180))
        painter.setPen(QPen(QColor(255, 255, 255, 80), 1))
        painter.drawRect(mini_rect.adjusted(-2, -2, 2, 2))

        # Draw tiny preview
        painter.setClipRect(mini_rect)
        painter.translate(mx + mw / 2.0, my + mh / 2.0)
        painter.scale(scale, scale)
        if self._flip_h:
            painter.scale(-1.0, 1.0)
        if self._rotation:
            painter.rotate(self._rotation)
        painter.drawPixmap(
            QPointF(-self._pixmap.width() / 2.0, -self._pixmap.height() / 2.0),
            self._pixmap,
        )
        painter.restore()

        # Viewport rectangle
        vx = (disp_w / 2.0 - self.width() / 2.0 - self._pan.x()) / disp_w
        vy = (disp_h / 2.0 - self.height() / 2.0 - self._pan.y()) / disp_h
        vw = self.width() / disp_w
        vh = self.height() / disp_h
        vrect = QRectF(
            mx + max(0.0, vx) * mw,
            my + max(0.0, vy) * mh,
            min(1.0, vw) * mw,
            min(1.0, vh) * mh,
        ).intersected(mini_rect)
        painter.setPen(QPen(QColor("#38bdf8"), 1.5))
        painter.setBrush(QColor(56, 189, 248, 35))
        painter.drawRect(vrect)
