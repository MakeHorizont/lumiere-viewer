"""Vector-painted, anti-aliased Picasa Photo Viewer HUD buttons (zero pixelation)."""

from __future__ import annotations

import math

from PySide6.QtCore import QPointF, QRectF, Qt
from PySide6.QtGui import (
    QColor,
    QFont,
    QLinearGradient,
    QPainter,
    QPainterPath,
    QPen,
    QPolygonF,
)
from PySide6.QtWidgets import QPushButton, QWidget


def superellipse_path(
    rect: QRectF, exponent: float = 2.9, steps: int = 128
) -> QPainterPath:
    """Build a smooth squircle or stretched superellipse pill without flat-corner harshness."""
    cx, cy = rect.center().x(), rect.center().y()
    a = max(1.0, rect.width() / 2.0)
    b = max(1.0, rect.height() / 2.0)
    p_exp = 2.0 / exponent

    path = QPainterPath()
    if a > b * 1.35:
        # Stretched superellipse pill: true rounded superellipse caps + flat horizontal span
        cap = b
        flat = a - cap
        half_steps = max(24, steps // 2)
        for i in range(half_steps + 1):
            # Right cap: -pi/2 .. +pi/2
            t = -math.pi / 2.0 + (math.pi * i) / half_steps
            ct, st = math.cos(t), math.sin(t)
            x = (cx + flat) + cap * math.copysign(abs(ct) ** p_exp, ct)
            y = cy + cap * math.copysign(abs(st) ** p_exp, st)
            if i == 0:
                path.moveTo(x, y)
            else:
                path.lineTo(x, y)
        for i in range(half_steps + 1):
            # Left cap: +pi/2 .. +3*pi/2
            t = math.pi / 2.0 + (math.pi * i) / half_steps
            ct, st = math.cos(t), math.sin(t)
            x = (cx - flat) + cap * math.copysign(abs(ct) ** p_exp, ct)
            y = cy + cap * math.copysign(abs(st) ** p_exp, st)
            path.lineTo(x, y)
        path.closeSubpath()
        return path

    for i in range(steps + 1):
        t = (2.0 * math.pi * i) / steps
        ct, st = math.cos(t), math.sin(t)
        x = cx + a * math.copysign(abs(ct) ** p_exp, ct)
        y = cy + b * math.copysign(abs(st) ** p_exp, st)
        if i == 0:
            path.moveTo(x, y)
        else:
            path.lineTo(x, y)
    path.closeSubpath()
    return path


class PicasaCapsule(QWidget):
    """Vector-painted superellipse glass capsule (zero QSS border-radius pixelation)."""

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        r = QRectF(self.rect()).adjusted(0.75, 0.75, -0.75, -0.75)
        shape = superellipse_path(r, exponent=2.6, steps=160)

        grad = QLinearGradient(0, r.top(), 0, r.bottom())
        grad.setColorAt(0.0, QColor(44, 46, 54, 228))
        grad.setColorAt(1.0, QColor(20, 21, 26, 238))
        p.setBrush(grad)
        p.setPen(QPen(QColor(255, 255, 255, 52), 1.1))
        p.drawPath(shape)


class PicasaButton(QPushButton):
    """Crisp anti-aliased vector button matching Picasa Photo Viewer's dark glass style."""

    def __init__(
        self,
        kind: str,
        tip: str = "",
        text_label: str = "",
        width: int = 34,
        height: int = 30,
        parent: QWidget | None = None,
    ):
        super().__init__(parent)
        self.kind = kind
        self.text_label = text_label
        self._hovered = False
        self._pressed = False
        self.setFixedSize(width, height)
        self.setFocusPolicy(Qt.FocusPolicy.NoFocus)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        if tip:
            self.setToolTip(tip)

    def enterEvent(self, event) -> None:
        self._hovered = True
        self.update()
        super().enterEvent(event)

    def leaveEvent(self, event) -> None:
        self._hovered = False
        self.update()
        super().leaveEvent(event)

    def mousePressEvent(self, event) -> None:
        self._pressed = True
        self.update()
        super().mousePressEvent(event)

    def mouseReleaseEvent(self, event) -> None:
        self._pressed = False
        self.update()
        super().mouseReleaseEvent(event)

    def paintEvent(self, event) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        p.setRenderHint(QPainter.RenderHint.TextAntialiasing, True)

        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)

        if self.kind == "play_circle":
            self._paint_play_circle(p, r)
            return
        if self.kind == "close":
            self._paint_close_circle(p, r)
            return
        if self.kind in ("arrow_left", "arrow_right"):
            self._paint_transport_arrow(p, r, self.kind == "arrow_right")
            return

        # Dark glass superellipse button (soft squircle exponent=2.9)
        shape = superellipse_path(r, exponent=2.9, steps=96)
        grad = QLinearGradient(0, r.top(), 0, r.bottom())
        if self._pressed:
            grad.setColorAt(0.0, QColor(28, 30, 36, 240))
            grad.setColorAt(1.0, QColor(45, 48, 56, 240))
        elif self._hovered:
            grad.setColorAt(0.0, QColor(78, 82, 92, 235))
            grad.setColorAt(1.0, QColor(42, 45, 52, 240))
        else:
            grad.setColorAt(0.0, QColor(56, 59, 68, 225))
            grad.setColorAt(1.0, QColor(28, 30, 36, 235))

        p.setBrush(grad)
        p.setPen(QPen(QColor(255, 255, 255, 78 if self._hovered else 44), 1.0))
        p.drawPath(shape)

        # Subtle top glass highlight clipped to superellipse
        p.save()
        p.setClipPath(shape)
        hi = QRectF(r.left() + 1, r.top() + 1, r.width() - 2, r.height() * 0.44)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(QColor(255, 255, 255, 22 if self._hovered else 14))
        p.drawRect(hi)
        p.restore()

        fg = QColor(255, 255, 255, 245 if self._hovered else 215)
        cx, cy = r.center().x(), r.center().y()

        if self.kind == "text":
            font = QFont("Segoe UI", 9, QFont.Weight.DemiBold)
            p.setFont(font)
            p.setPen(fg)
            p.drawText(r, Qt.AlignmentFlag.AlignCenter, self.text_label)
        elif self.kind == "plus":
            p.setPen(QPen(fg, 1.8, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.drawLine(QPointF(cx - 4.5, cy), QPointF(cx + 4.5, cy))
            p.drawLine(QPointF(cx, cy - 4.5), QPointF(cx, cy + 4.5))
        elif self.kind == "minus":
            p.setPen(QPen(fg, 1.8, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
            p.drawLine(QPointF(cx - 4.5, cy), QPointF(cx + 4.5, cy))
        elif self.kind == "rot_left":
            self._paint_rotate(p, cx, cy, fg, cw=False)
        elif self.kind == "rot_right":
            self._paint_rotate(p, cx, cy, fg, cw=True)
        elif self.kind == "flip":
            self._paint_flip(p, cx, cy, fg)
        elif self.kind == "info":
            self._paint_info(p, cx, cy, fg)
        elif self.kind == "trash":
            self._paint_trash(p, cx, cy, fg)
        elif self.kind == "folder":
            self._paint_folder(p, cx, cy, fg)
        elif self.kind == "pip":
            self._paint_pip(p, cx, cy, fg)
        elif self.kind == "star":
            self._paint_star(p, cx, cy, fg)
        elif self.kind == "compare":
            self._paint_compare(p, cx, cy, fg)
        elif self.kind == "crop":
            self._paint_crop(p, cx, cy, fg)

    def _paint_close_circle(self, p: QPainter, r: QRectF) -> None:
        d = min(r.width(), r.height()) - 1.5
        cr = QRectF(r.center().x() - d / 2, r.center().y() - d / 2, d, d)
        bg = QColor(220, 38, 38, 225) if self._hovered else QColor(20, 20, 26, 185)
        border = QColor(255, 255, 255, 105 if self._hovered else 48)
        p.setBrush(bg)
        p.setPen(QPen(border, 1.1))
        p.drawEllipse(cr)

        cx, cy = cr.center().x(), cr.center().y()
        arm = 4.5
        fg = QColor(255, 255, 255, 245 if self._hovered else 220)
        p.setPen(QPen(fg, 1.8, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
        p.drawLine(QPointF(cx - arm, cy - arm), QPointF(cx + arm, cy + arm))
        p.drawLine(QPointF(cx + arm, cy - arm), QPointF(cx - arm, cy + arm))

    def _paint_play_circle(self, p: QPainter, r: QRectF) -> None:
        d = min(r.width(), r.height()) - 2.0
        cr = QRectF(r.center().x() - d / 2, r.center().y() - d / 2, d, d)

        grad = QLinearGradient(0, cr.top(), 0, cr.bottom())
        if self._pressed:
            grad.setColorAt(0.0, QColor(185, 190, 200))
            grad.setColorAt(1.0, QColor(235, 238, 244))
        elif self._hovered:
            grad.setColorAt(0.0, QColor(255, 255, 255))
            grad.setColorAt(0.5, QColor(232, 236, 242))
            grad.setColorAt(1.0, QColor(185, 190, 200))
        else:
            grad.setColorAt(0.0, QColor(246, 248, 252))
            grad.setColorAt(0.52, QColor(206, 211, 220))
            grad.setColorAt(1.0, QColor(152, 158, 168))

        p.setBrush(grad)
        p.setPen(QPen(QColor(255, 255, 255, 235), 1.3))
        p.drawEllipse(cr)

        cx, cy = cr.center().x(), cr.center().y()
        if self.text_label == "pause":
            p.setBrush(QColor(32, 34, 40))
            p.setPen(Qt.PenStyle.NoPen)
            p.drawRoundedRect(QRectF(cx - 5.0, cy - 6.0, 3.6, 12.0), 1.0, 1.0)
            p.drawRoundedRect(QRectF(cx + 1.4, cy - 6.0, 3.6, 12.0), 1.0, 1.0)
        else:
            tri = QPolygonF(
                [
                    QPointF(cx - 4.0, cy - 6.5),
                    QPointF(cx + 7.5, cy),
                    QPointF(cx - 4.0, cy + 6.5),
                ]
            )
            p.setBrush(QColor(32, 34, 40))
            p.setPen(Qt.PenStyle.NoPen)
            p.drawPolygon(tri)

    def _paint_transport_arrow(self, p: QPainter, r: QRectF, right: bool) -> None:
        grad = QLinearGradient(0, r.top(), 0, r.bottom())
        if self._hovered:
            grad.setColorAt(0.0, QColor(150, 155, 166, 240))
            grad.setColorAt(1.0, QColor(88, 92, 102, 240))
        else:
            grad.setColorAt(0.0, QColor(115, 120, 130, 225))
            grad.setColorAt(1.0, QColor(62, 66, 74, 235))

        shape = superellipse_path(r.adjusted(1, 2, -1, -2), exponent=2.8, steps=96)
        p.setBrush(grad)
        p.setPen(QPen(QColor(255, 255, 255, 90 if self._hovered else 55), 1.0))
        p.drawPath(shape)

        cx, cy = r.center().x(), r.center().y()
        d = 1.0 if right else -1.0
        tri = QPolygonF(
            [
                QPointF(cx - 3.5 * d, cy - 5.0),
                QPointF(cx + 4.5 * d, cy),
                QPointF(cx - 3.5 * d, cy + 5.0),
            ]
        )
        p.setBrush(QColor(250, 250, 252))
        p.setPen(Qt.PenStyle.NoPen)
        p.drawPolygon(tri)

    def _paint_rotate(
        self, p: QPainter, cx: float, cy: float, fg: QColor, cw: bool
    ) -> None:
        pen = QPen(fg, 1.8, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap)
        p.setPen(pen)
        p.setBrush(Qt.BrushStyle.NoBrush)
        arc_r = 5.5
        rect = QRectF(cx - arc_r, cy - arc_r, arc_r * 2, arc_r * 2)

        if cw:
            # Arc ends at 35 deg (top-right), sweeping 255 deg CCW
            end_deg = 35.0
            p.drawArc(rect, int(end_deg * 16), 255 * 16)
            rad = math.radians(end_deg)
            tx, ty = math.sin(rad), math.cos(rad)
        else:
            # Mirror: ends at 145 deg (top-left), sweeping -255 deg
            end_deg = 145.0
            p.drawArc(rect, int(end_deg * 16), -255 * 16)
            rad = math.radians(end_deg)
            tx, ty = -math.sin(rad), -math.cos(rad)

        ax = cx + arc_r * math.cos(rad)
        ay = cy - arc_r * math.sin(rad)
        nx, ny = -ty, tx
        tip = QPointF(ax + tx * 3.2, ay + ty * 3.2)
        b1 = QPointF(ax - tx * 1.4 + nx * 3.0, ay - ty * 1.4 + ny * 3.0)
        b2 = QPointF(ax - tx * 1.4 - nx * 3.0, ay - ty * 1.4 - ny * 3.0)

        p.setBrush(fg)
        p.setPen(Qt.PenStyle.NoPen)
        p.drawPolygon(QPolygonF([tip, b1, b2]))

    def _paint_flip(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        p.setPen(QPen(fg, 1.4))
        p.drawLine(QPointF(cx, cy - 6), QPointF(cx, cy + 6))
        p.setBrush(fg)
        p.setPen(Qt.PenStyle.NoPen)
        p.drawPolygon(
            QPolygonF(
                [QPointF(cx - 2, cy - 4), QPointF(cx - 7, cy), QPointF(cx - 2, cy + 4)]
            )
        )
        p.drawPolygon(
            QPolygonF(
                [QPointF(cx + 2, cy - 4), QPointF(cx + 7, cy), QPointF(cx + 2, cy + 4)]
            )
        )

    def _paint_info(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        p.setPen(QPen(fg, 1.5))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawEllipse(QPointF(cx, cy), 6.2, 6.2)
        p.setBrush(fg)
        p.setPen(Qt.PenStyle.NoPen)
        p.drawEllipse(QPointF(cx, cy - 2.8), 1.1, 1.1)
        p.drawRoundedRect(QRectF(cx - 0.9, cy - 0.6, 1.8, 4.5), 0.7, 0.7)

    def _paint_trash(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        p.setPen(
            QPen(
                fg,
                1.4,
                Qt.PenStyle.SolidLine,
                Qt.PenCapStyle.RoundCap,
                Qt.PenJoinStyle.RoundJoin,
            )
        )
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawLine(QPointF(cx - 5.5, cy - 3.5), QPointF(cx + 5.5, cy - 3.5))
        p.drawLine(QPointF(cx - 2.2, cy - 5.5), QPointF(cx + 2.2, cy - 5.5))
        path = QPainterPath()
        path.moveTo(cx - 4.2, cy - 3.5)
        path.lineTo(cx - 3.4, cy + 5.5)
        path.lineTo(cx + 3.4, cy + 5.5)
        path.lineTo(cx + 4.2, cy - 3.5)
        p.drawPath(path)

    def _paint_folder(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        p.setPen(
            QPen(
                fg,
                1.4,
                Qt.PenStyle.SolidLine,
                Qt.PenCapStyle.RoundCap,
                Qt.PenJoinStyle.RoundJoin,
            )
        )
        p.setBrush(Qt.BrushStyle.NoBrush)
        path = QPainterPath()
        path.moveTo(cx - 6, cy - 4)
        path.lineTo(cx - 1.5, cy - 4)
        path.lineTo(cx + 0.5, cy - 2)
        path.lineTo(cx + 6, cy - 2)
        path.lineTo(cx + 6, cy + 5)
        path.lineTo(cx - 6, cy + 5)
        path.closeSubpath()
        p.drawPath(path)

    def _paint_pip(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        p.setPen(QPen(fg, 1.4))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawRoundedRect(QRectF(cx - 6.5, cy - 4.8, 13, 9.6), 1.5, 1.5)
        p.setBrush(fg)
        p.drawRect(QRectF(cx + 0.5, cy + 0.2, 4.5, 3.3))

    def _paint_star(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        pts: list[QPointF] = []
        r_out, r_in = 6.5, 2.8
        for i in range(10):
            ang = math.radians(-90 + i * 36)
            r = r_out if i % 2 == 0 else r_in
            pts.append(QPointF(cx + r * math.cos(ang), cy + r * math.sin(ang)))
        active = self.text_label == "active"
        color = QColor("#facc15") if active else fg
        p.setPen(
            QPen(
                color,
                1.4,
                Qt.PenStyle.SolidLine,
                Qt.PenCapStyle.RoundCap,
                Qt.PenJoinStyle.RoundJoin,
            )
        )
        p.setBrush(color if active else Qt.BrushStyle.NoBrush)
        p.drawPolygon(QPolygonF(pts))

    def _paint_compare(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        active = self.text_label == "active"
        color = QColor("#38bdf8") if active else fg
        p.setPen(QPen(color, 1.4))
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawRoundedRect(QRectF(cx - 6.5, cy - 5.0, 5.2, 10.0), 1.2, 1.2)
        p.drawRoundedRect(QRectF(cx + 1.3, cy - 5.0, 5.2, 10.0), 1.2, 1.2)

    def _paint_crop(self, p: QPainter, cx: float, cy: float, fg: QColor) -> None:
        active = self.text_label == "active"
        color = QColor("#38bdf8") if active else fg
        p.setPen(
            QPen(
                color,
                1.6,
                Qt.PenStyle.SolidLine,
                Qt.PenCapStyle.RoundCap,
                Qt.PenJoinStyle.RoundJoin,
            )
        )
        p.setBrush(Qt.BrushStyle.NoBrush)
        # Top-left & bottom-right interlocking crop brackets
        p.drawPolyline(
            QPolygonF(
                [
                    QPointF(cx - 6, cy - 3.5),
                    QPointF(cx + 3.5, cy - 3.5),
                    QPointF(cx + 3.5, cy + 6),
                ]
            )
        )
        p.drawPolyline(
            QPolygonF(
                [
                    QPointF(cx - 3.5, cy - 6),
                    QPointF(cx - 3.5, cy + 3.5),
                    QPointF(cx + 6, cy + 3.5),
                ]
            )
        )
