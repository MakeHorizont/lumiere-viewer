"""Telegram-style dark translucent EXIF & FFprobe metadata drawer."""

from __future__ import annotations

from PySide6.QtCore import Qt
from PySide6.QtWidgets import (
    QFormLayout,
    QFrame,
    QLabel,
    QScrollArea,
    QVBoxLayout,
    QWidget,
)

from .media_loader import MediaMetadata


class InfoPanel(QFrame):
    """Slide-over dark glass panel showing image EXIF or video stream specs."""

    def __init__(self, parent: QWidget | None = None):
        super().__init__(parent)
        self.setFixedWidth(300)
        self.setObjectName("InfoPanel")
        self.setStyleSheet("""
            #InfoPanel {
                background-color: rgba(18, 18, 22, 232);
                border-left: 1px solid rgba(255, 255, 255, 28);
                border-radius: 12px;
            }
            QLabel {
                color: #e4e4e7;
                font-family: "Segoe UI", sans-serif;
                font-size: 12px;
                background: transparent;
            }
            QLabel#InfoTitle {
                color: #ffffff;
                font-size: 14px;
                font-weight: 600;
            }
            QLabel#InfoKey {
                color: #9ca3af;
                font-weight: 500;
            }
        """)

        root = QVBoxLayout(self)
        root.setContentsMargins(16, 14, 16, 14)
        root.setSpacing(10)

        self._title = QLabel("Media Info")
        self._title.setObjectName("InfoTitle")
        root.addWidget(self._title)

        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        scroll.setStyleSheet("background: transparent;")

        self._container = QWidget()
        self._container.setStyleSheet("background: transparent;")
        self._form = QFormLayout(self._container)
        self._form.setContentsMargins(0, 0, 0, 0)
        self._form.setSpacing(8)
        self._form.setLabelAlignment(Qt.AlignmentFlag.AlignLeft)
        scroll.setWidget(self._container)
        root.addWidget(scroll)

    def set_metadata(self, meta: MediaMetadata) -> None:
        while self._form.rowCount() > 0:
            self._form.removeRow(0)

        rows = [
            ("File", meta.name),
            ("Type", meta.kind),
            ("Size", meta.size_str),
            ("Dimensions", meta.dimensions),
        ]
        for k, v in meta.details.items():
            rows.append((k, v))

        for k, v in rows:
            klbl = QLabel(k)
            klbl.setObjectName("InfoKey")
            vlbl = QLabel(v)
            vlbl.setWordWrap(True)
            vlbl.setTextInteractionFlags(Qt.TextInteractionFlag.TextSelectableByMouse)
            self._form.addRow(klbl, vlbl)
