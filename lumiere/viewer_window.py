"""Main Lumiere Viewer overlay: Picasa frameless center-stage + bottom hover dock."""

from __future__ import annotations

import ctypes
import os
import subprocess
from ctypes import wintypes
from pathlib import Path

from PySide6.QtCore import (
    QEasingCurve,
    QEvent,
    QPropertyAnimation,
    Qt,
    QTimer,
)
from PySide6.QtGui import (
    QColor,
    QDragEnterEvent,
    QDropEvent,
    QKeySequence,
    QPainter,
    QShortcut,
)
from PySide6.QtWidgets import (
    QApplication,
    QFileDialog,
    QFrame,
    QGraphicsOpacityEffect,
    QHBoxLayout,
    QLabel,
    QMainWindow,
    QMessageBox,
    QPushButton,
    QSlider,
    QStackedLayout,
    QVBoxLayout,
    QWidget,
)

from .canvas import ImageCanvas
from .filmstrip import FilmstripWidget
from .info_panel import InfoPanel
from .media_loader import MediaCache, extract_metadata, is_video, scan_media_folder
from .picasa_hud import PicasaButton
from .video_player import VideoPlayerWidget


def _send_to_recycle_bin(path: Path) -> bool:
    """Move file to Windows Recycle Bin using Shell32 SHFileOperationW."""
    if os.name != "nt":
        path.unlink()
        return True

    class SHFILEOPSTRUCTW(ctypes.Structure):
        _fields_ = [
            ("hwnd", wintypes.HWND),
            ("wFunc", wintypes.UINT),
            ("pFrom", wintypes.LPCWSTR),
            ("pTo", wintypes.LPCWSTR),
            ("fFlags", ctypes.c_uint16),
            ("fAnyOperationsAborted", wintypes.BOOL),
            ("hNameMappings", ctypes.c_void_p),
            ("lpszProgressTitle", wintypes.LPCWSTR),
        ]

    FO_DELETE = 0x0003
    FOF_ALLOWUNDO = 0x0040
    FOF_NOCONFIRMATION = 0x0010
    op = SHFILEOPSTRUCTW()
    op.wFunc = FO_DELETE
    op.pFrom = str(path) + "\0\0"
    op.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION
    res = ctypes.windll.shell32.SHFileOperationW(ctypes.byref(op))
    return res == 0


def _fmt_ms(ms: int) -> str:
    sec = max(0, ms // 1000)
    m, s = divmod(sec, 60)
    h, m = divmod(m, 60)
    if h > 0:
        return f"{h}:{m:02d}:{s:02d}"
    return f"{m:02d}:{s:02d}"


class LumiereWindow(QMainWindow):
    """Frameless translucent Picasa-style overlay with auto-hiding bottom dock."""

    SPEEDS = [0.5, 1.0, 1.25, 1.5, 2.0]

    def __init__(self, initial_path: Path | None = None):
        super().__init__()
        self.setWindowTitle("Lumiere Viewer")
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAcceptDrops(True)
        self.setMouseTracking(True)

        screen = QApplication.primaryScreen()
        if screen is not None:
            self.setGeometry(screen.availableGeometry())
        else:
            self.resize(1280, 800)

        self.setStyleSheet("""
            QPushButton.hudBtn {
                background-color: transparent;
                color: #e4e4e7;
                border: 1px solid transparent;
                border-radius: 5px;
                padding: 3px 7px;
                font-family: "Segoe UI", sans-serif;
                font-size: 12px;
                font-weight: 500;
            }
            QPushButton.hudBtn:hover {
                background-color: rgba(255, 255, 255, 32);
                border-color: rgba(255, 255, 255, 45);
                color: #ffffff;
            }
            QPushButton.picasaNav {
                background-color: qlineargradient(x1:0, y1:0, x2:0, y2:1,
                    stop:0 rgba(88, 92, 102, 210), stop:1 rgba(48, 50, 58, 225));
                color: #f4f4f5;
                border: 1px solid rgba(255, 255, 255, 65);
                border-radius: 11px;
                padding: 2px 9px;
                font-size: 12px;
                font-weight: 600;
            }
            QPushButton.picasaNav:hover {
                background-color: rgba(120, 125, 138, 235);
                color: #ffffff;
            }
            QPushButton.picasaPlay {
                background-color: qlineargradient(x1:0, y1:0, x2:0, y2:1,
                    stop:0 rgba(250, 250, 252, 245), stop:0.55 rgba(210, 214, 222, 238),
                    stop:1 rgba(165, 170, 180, 235));
                color: #18181b;
                border: 1px solid rgba(255, 255, 255, 250);
                border-radius: 17px;
                font-size: 14px;
                font-weight: 700;
            }
            QPushButton.picasaPlay:hover {
                background-color: #ffffff;
            }
            QPushButton.closeCorner {
                background-color: rgba(20, 20, 26, 170);
                color: rgba(255, 255, 255, 210);
                border: 1px solid rgba(255, 255, 255, 35);
                border-radius: 15px;
                font-size: 15px;
                font-weight: 600;
            }
            QPushButton.closeCorner:hover {
                background-color: rgba(220, 38, 38, 220);
                color: #ffffff;
            }
            QSlider::groove:horizontal {
                height: 4px;
                background: rgba(255, 255, 255, 50);
                border-radius: 2px;
            }
            QSlider::sub-page:horizontal {
                background: #38bdf8;
                border-radius: 2px;
            }
            QSlider::handle:horizontal {
                background: #ffffff;
                width: 11px;
                height: 11px;
                margin: -4px 0;
                border-radius: 5px;
            }
        """)

        self._cache = MediaCache()
        self._cache.image_loaded.connect(self._on_async_image_loaded)

        self._files: list[Path] = []
        self._index: int = -1
        self._show_filmstrip = True
        self._dock_pinned = False
        self._slideshow_active = False
        self._pip_mode = False
        self._speed_idx = 1
        self._seeking = False

        self._slideshow_timer = QTimer(self)
        self._slideshow_timer.setInterval(3000)
        self._slideshow_timer.timeout.connect(self.next_media)

        self._toast_timer = QTimer(self)
        self._toast_timer.setSingleShot(True)
        self._toast_timer.timeout.connect(lambda: self._toast.hide())

        self._hud_hide_timer = QTimer(self)
        self._hud_hide_timer.setSingleShot(True)
        self._hud_hide_timer.timeout.connect(self._auto_hide_hud)

        self._build_ui()
        self._bind_shortcuts()

        if initial_path and initial_path.exists():
            self.open_path(initial_path)
        else:
            self._reveal_hud(keep_open=True)

    def paintEvent(self, event) -> None:
        # Picasa / Telegram translucent dark overlay backdrop
        painter = QPainter(self)
        painter.fillRect(self.rect(), QColor(0, 0, 0, 195))

    def _build_ui(self) -> None:
        central = QWidget(self)
        central.setMouseTracking(True)
        central.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setCentralWidget(central)

        root = QHBoxLayout(central)
        root.setContentsMargins(0, 0, 0, 0)
        root.setSpacing(0)

        self._media_host = QWidget()
        self._media_host.setMouseTracking(True)
        self._media_host.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self._stack = QStackedLayout(self._media_host)
        self._stack.setContentsMargins(0, 0, 0, 0)

        self._canvas = ImageCanvas()
        self._canvas.zoom_changed.connect(self._on_zoom_changed)
        self._canvas.clicked_empty.connect(self.close)
        self._video = VideoPlayerWidget()
        self._video.position_changed.connect(self._on_video_pos)
        self._video.state_changed.connect(self._on_video_state)
        self._video.media_error.connect(lambda msg: self._show_toast(f"Video: {msg}"))

        self._stack.addWidget(self._canvas)
        self._stack.addWidget(self._video)
        root.addWidget(self._media_host, 1)

        self._info_panel = InfoPanel()
        self._info_panel.hide()
        root.addWidget(self._info_panel)

        # Subtle floating top-right Close button (appears on hover)
        self._btn_close = QPushButton("✕", self._media_host)
        self._btn_close.setProperty("class", "closeCorner")
        self._btn_close.setFixedSize(30, 30)
        self._btn_close.setFocusPolicy(Qt.FocusPolicy.NoFocus)
        self._btn_close.setToolTip("Close (Esc)")
        self._btn_close.clicked.connect(self.close)

        # Floating Toast
        self._toast = QLabel("", self._media_host)
        self._toast.setStyleSheet(
            "background-color: rgba(15, 15, 20, 225); color: #f8fafc; "
            "border: 1px solid rgba(255,255,255,35); border-radius: 10px; "
            "padding: 6px 14px; font-size: 12px; font-weight: 500;"
        )
        self._toast.hide()

        # Picasa-style bottom centered floating dock (caption + pill + filmstrip)
        self._dock = QWidget(self._media_host)
        self._dock.setMouseTracking(True)
        dock_v = QVBoxLayout(self._dock)
        dock_v.setContentsMargins(0, 0, 0, 0)
        dock_v.setSpacing(6)
        dock_v.setAlignment(Qt.AlignmentFlag.AlignHCenter)

        self._lbl_caption = QLabel("")
        self._lbl_caption.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._lbl_caption.setStyleSheet(
            "color: rgba(255, 255, 255, 235); font-family: 'Segoe UI', sans-serif; "
            "font-size: 12px; font-weight: 500; background: transparent;"
        )
        dock_v.addWidget(self._lbl_caption)

        # Compact floating capsule bar
        self._ctrl_bar = QFrame()
        self._ctrl_bar.setObjectName("PicasaCapsule")
        self._ctrl_bar.setStyleSheet("""
            #PicasaCapsule {
                background-color: qlineargradient(x1:0, y1:0, x2:0, y2:1,
                    stop:0 rgba(42, 44, 52, 225), stop:1 rgba(20, 21, 26, 235));
                border: 1px solid rgba(255, 255, 255, 42);
                border-radius: 11px;
            }
        """)
        ctrl_l = QHBoxLayout(self._ctrl_bar)
        ctrl_l.setContentsMargins(10, 6, 10, 6)
        ctrl_l.setSpacing(5)

        # Image controls (crisp anti-aliased vector Picasa buttons)
        self._img_grp = QWidget()
        self._img_grp.setStyleSheet("background: transparent;")
        il = QHBoxLayout(self._img_grp)
        il.setContentsMargins(0, 0, 0, 0)
        il.setSpacing(4)

        self._btn_zout = self._vbtn(
            "minus", lambda: self._canvas.zoom_by(1 / 1.25), "Zoom Out (-)", width=30
        )
        self._btn_zin = self._vbtn(
            "plus", lambda: self._canvas.zoom_by(1.25), "Zoom In (+)", width=30
        )
        self._btn_11 = self._vbtn(
            "text",
            self._canvas.zoom_actual,
            "Actual Size 100% (1)",
            label="1:1",
            width=34,
        )
        self._lbl_zoom = QLabel("Fit")
        self._lbl_zoom.setStyleSheet(
            "color: #cbd5e1; font-size: 11px; min-width: 34px; background: transparent;"
        )
        self._lbl_zoom.setAlignment(Qt.AlignmentFlag.AlignCenter)

        self._btn_prev = self._vbtn(
            "arrow_left", self.prev_media, "Previous (Left)", width=34, height=30
        )
        self._btn_slide = self._vbtn(
            "play_circle", self.toggle_slideshow, "Slideshow (S)", width=38, height=38
        )
        self._btn_next = self._vbtn(
            "arrow_right", self.next_media, "Next (Right)", width=34, height=30
        )

        self._btn_rotl = self._vbtn(
            "rot_left", self._canvas.rotate_left, "Rotate Left ([)", width=32
        )
        self._btn_rotr = self._vbtn(
            "rot_right", self._canvas.rotate_right, "Rotate Right (])", width=32
        )
        self._btn_flip = self._vbtn(
            "flip", self._canvas.flip_horizontal, "Flip Horizontal (H)", width=32
        )
        for w in (
            self._btn_zout,
            self._btn_zin,
            self._btn_11,
            self._lbl_zoom,
            self._btn_prev,
            self._btn_slide,
            self._btn_next,
            self._btn_rotl,
            self._btn_rotr,
            self._btn_flip,
        ):
            il.addWidget(w)

        # Video controls
        self._vid_grp = QWidget()
        self._vid_grp.setStyleSheet("background: transparent;")
        vl = QHBoxLayout(self._vid_grp)
        vl.setContentsMargins(0, 0, 0, 0)
        vl.setSpacing(5)

        self._btn_vprev = self._vbtn(
            "arrow_left", self.prev_media, "Previous (Left)", width=34, height=30
        )
        self._btn_play = self._vbtn(
            "play_circle",
            self._video.toggle_play,
            "Play / Pause (Space)",
            width=38,
            height=38,
        )
        self._btn_vnext = self._vbtn(
            "arrow_right", self.next_media, "Next (Right)", width=34, height=30
        )
        self._lbl_time = QLabel("00:00 / 00:00")
        self._lbl_time.setStyleSheet(
            "color: #e4e4e7; font-size: 11px; min-width: 82px; background: transparent;"
        )
        self._seek_slider = QSlider(Qt.Orientation.Horizontal)
        self._seek_slider.setFixedWidth(180)
        self._seek_slider.setRange(0, 0)
        self._seek_slider.sliderPressed.connect(lambda: setattr(self, "_seeking", True))
        self._seek_slider.sliderReleased.connect(self._on_seek_released)
        self._seek_slider.sliderMoved.connect(
            lambda v: self._lbl_time.setText(
                f"{_fmt_ms(v)} / {_fmt_ms(self._seek_slider.maximum())}"
            )
        )
        self._btn_mute = self._vbtn(
            "text", self._toggle_mute, "Mute (M)", label="Vol", width=34
        )
        self._vol_slider = QSlider(Qt.Orientation.Horizontal)
        self._vol_slider.setRange(0, 100)
        self._vol_slider.setValue(85)
        self._vol_slider.setFixedWidth(56)
        self._vol_slider.valueChanged.connect(self._video.set_volume)
        self._btn_speed = self._vbtn(
            "text", self._cycle_speed, "Playback Speed", label="1x", width=34
        )
        self._btn_snap = self._vbtn(
            "text",
            self._save_video_frame,
            "Save Frame via FFmpeg (Ctrl+S)",
            label="PNG",
            width=38,
        )
        self._btn_pip = self._vbtn(
            "pip", self.toggle_pip, "Picture-in-Picture (P)", width=32
        )
        for w in (
            self._btn_vprev,
            self._btn_play,
            self._btn_vnext,
            self._lbl_time,
            self._seek_slider,
            self._btn_mute,
            self._vol_slider,
            self._btn_speed,
            self._btn_snap,
            self._btn_pip,
        ):
            vl.addWidget(w)

        ctrl_l.addWidget(self._img_grp)
        ctrl_l.addWidget(self._vid_grp)
        self._vid_grp.hide()

        # Compact trailing actions
        self._btn_info = self._vbtn(
            "info", self.toggle_info, "Info / EXIF (I)", width=32
        )
        self._btn_open = self._vbtn(
            "folder", self._open_dialog, "Open File (Ctrl+O)", width=32
        )
        self._btn_del = self._vbtn(
            "trash", self.delete_current, "Delete to Recycle Bin (Del)", width=32
        )
        for w in (self._btn_info, self._btn_open, self._btn_del):
            ctrl_l.addWidget(w)

        dock_v.addWidget(self._ctrl_bar, 0, Qt.AlignmentFlag.AlignHCenter)

        # Compact centered filmstrip (hidden until needed / hovered)
        self._filmstrip = FilmstripWidget(self._cache)
        self._filmstrip.setFixedWidth(660)
        self._filmstrip.item_selected.connect(self.go_to_index)
        dock_v.addWidget(self._filmstrip, 0, Qt.AlignmentFlag.AlignHCenter)

        # Opacity animation for Picasa hover reveal
        self._dock_fx = QGraphicsOpacityEffect(self._dock)
        self._dock.setGraphicsEffect(self._dock_fx)
        self._dock_anim = QPropertyAnimation(self._dock_fx, b"opacity", self)
        self._dock_anim.setDuration(180)
        self._dock_anim.setEasingCurve(QEasingCurve.Type.OutCubic)
        self._dock_fx.setOpacity(0.0)

        self._media_host.installEventFilter(self)
        self._canvas.installEventFilter(self)
        self._video.installEventFilter(self)
        self._dock.installEventFilter(self)

    def _vbtn(
        self,
        kind: str,
        slot,
        tip: str = "",
        label: str = "",
        width: int = 34,
        height: int = 30,
    ) -> PicasaButton:
        b = PicasaButton(kind, tip=tip, text_label=label, width=width, height=height)
        b.clicked.connect(slot)
        return b

    def _bind_shortcuts(self) -> None:
        bindings = [
            ("Left", self.prev_media),
            ("Right", self.next_media),
            ("PgUp", self.prev_media),
            ("PgDown", self.next_media),
            ("A", self.prev_media),
            ("D", self.next_media),
            ("Space", self._on_space),
            ("Escape", self._on_escape),
            ("F", self.toggle_fullscreen),
            ("F11", self.toggle_fullscreen),
            ("I", self.toggle_info),
            ("T", self.toggle_filmstrip),
            ("S", self.toggle_slideshow),
            ("P", self.toggle_pip),
            ("M", self._toggle_mute),
            ("+", lambda: self._canvas.zoom_by(1.25)),
            ("=", lambda: self._canvas.zoom_by(1.25)),
            ("-", lambda: self._canvas.zoom_by(1 / 1.25)),
            ("0", self._canvas.zoom_fit),
            ("1", self._canvas.zoom_actual),
            ("[", self._canvas.rotate_left),
            ("]", self._canvas.rotate_right),
            ("H", self._canvas.flip_horizontal),
            (",", lambda: self._video.step_frame(-1)),
            (".", lambda: self._video.step_frame(1)),
            ("Delete", self.delete_current),
            ("Ctrl+O", self._open_dialog),
            ("Ctrl+C", self.copy_current),
            ("Ctrl+E", self.reveal_in_explorer),
            ("Ctrl+S", self._save_video_frame),
        ]
        for key, fn in bindings:
            sc = QShortcut(QKeySequence(key), self)
            sc.activated.connect(fn)

    def keyPressEvent(self, event) -> None:
        # Layout-independent A/D and Russian Ф/В navigation
        vk = event.nativeVirtualKey()
        txt = event.text().lower()
        if vk == 0x41 or txt in ("a", "ф"):
            self.prev_media()
            event.accept()
            return
        if vk == 0x44 or txt in ("d", "в"):
            self.next_media()
            event.accept()
            return
        super().keyPressEvent(event)

    def eventFilter(self, obj, event) -> bool:
        et = event.type()
        if obj is self._media_host and et == QEvent.Type.Resize:
            self._position_floating()
        elif et == QEvent.Type.MouseMove:
            pos = self._media_host.mapFromGlobal(event.globalPosition().toPoint())
            h = self._media_host.height()
            in_bottom_zone = pos.y() >= h - 165
            in_top_right = pos.y() <= 60 and pos.x() >= self._media_host.width() - 80
            if in_bottom_zone or self._dock.underMouse():
                self._reveal_hud(keep_open=True)
            elif in_top_right:
                self._btn_close.show()
                self._hud_hide_timer.start(1600)
            elif (
                self._hud_hide_timer.isActive() is False
                and self._dock_fx.opacity() > 0.1
            ):
                self._hud_hide_timer.start(900)
        return super().eventFilter(obj, event)

    def _reveal_hud(self, keep_open: bool = False) -> None:
        self._btn_close.show()
        if self._dock_fx.opacity() < 0.99:
            self._dock_anim.stop()
            self._dock_anim.setStartValue(self._dock_fx.opacity())
            self._dock_anim.setEndValue(1.0)
            self._dock_anim.start()
        if keep_open:
            self._hud_hide_timer.stop()
        else:
            self._hud_hide_timer.start(2200)

    def _auto_hide_hud(self) -> None:
        if self._dock_pinned or self._dock.underMouse():
            return
        self._dock_anim.stop()
        self._dock_anim.setStartValue(self._dock_fx.opacity())
        self._dock_anim.setEndValue(0.0)
        self._dock_anim.start()
        self._btn_close.hide()

    def _position_floating(self) -> None:
        w, h = self._media_host.width(), self._media_host.height()
        self._btn_close.move(w - self._btn_close.width() - 16, 16)

        max_strip_w = max(280, min(680, w - 48))
        self._filmstrip.setFixedWidth(max_strip_w)
        self._dock.adjustSize()
        dw = self._dock.width()
        dh = self._dock.height()
        self._dock.move((w - dw) // 2, max(12, h - dh - 14))

        if self._toast.isVisible():
            self._toast.adjustSize()
            self._toast.move((w - self._toast.width()) // 2, 22)

    def _show_toast(self, msg: str) -> None:
        self._toast.setText(msg)
        self._toast.adjustSize()
        self._toast.show()
        self._position_floating()
        self._toast_timer.start(2200)

    def dragEnterEvent(self, event: QDragEnterEvent) -> None:
        if event.mimeData().hasUrls():
            event.acceptProposedAction()

    def dropEvent(self, event: QDropEvent) -> None:
        urls = event.mimeData().urls()
        if urls:
            local = Path(urls[0].toLocalFile())
            if local.exists():
                self.open_path(local)

    def _open_dialog(self) -> None:
        path, _ = QFileDialog.getOpenFileName(
            self,
            "Open Image or Video",
            str(self._files[self._index].parent)
            if self._files and self._index >= 0
            else "",
            "Media Files (*.jpg *.jpeg *.png *.webp *.gif *.bmp *.avif *.heic *.mp4 *.mkv *.webm *.mov *.avi);;All Files (*)",
        )
        if path:
            self.open_path(Path(path))

    def open_path(self, path: Path) -> None:
        files, idx = scan_media_folder(path)
        self._files = files
        self._filmstrip.set_files(files, idx)
        if idx >= 0:
            self.go_to_index(idx)
        else:
            self._canvas.clear()
            self._lbl_caption.setText("No supported media found")
            self._reveal_hud(keep_open=True)

    def go_to_index(self, idx: int) -> None:
        if not self._files:
            return
        idx = idx % len(self._files)
        self._index = idx
        path = self._files[idx]

        self._filmstrip.set_current_index(idx)
        self.setWindowTitle(f"{path.name} - Lumiere Viewer")

        if is_video(path):
            self._img_grp.hide()
            self._vid_grp.show()
            self._stack.setCurrentWidget(self._video)
            self._video.load(path, autoplay=True)
            self._lbl_caption.setText(f"{path.name}  ({idx + 1} / {len(self._files)})")
        else:
            self._video.stop()
            self._vid_grp.hide()
            self._img_grp.show()
            self._stack.setCurrentWidget(self._canvas)
            pm = self._cache.get_image(path)
            if pm:
                self._canvas.set_image(pm, path)
                self._lbl_caption.setText(
                    f"{path.name} ({pm.width()} x {pm.height()})  ·  {idx + 1} / {len(self._files)}"
                )
            else:
                self._lbl_caption.setText(
                    f"{path.name}  ·  {idx + 1} / {len(self._files)}"
                )

            neighbors = [
                self._files[(idx + d) % len(self._files)]
                for d in (-1, 1, 2)
                if len(self._files) > 1
            ]
            self._cache.prefetch(neighbors)

        self._position_floating()
        self._reveal_hud(keep_open=is_video(path))
        if self._info_panel.isVisible():
            self._info_panel.set_metadata(extract_metadata(path))

    def _on_async_image_loaded(self, key: str, pm) -> None:
        if 0 <= self._index < len(self._files) and str(self._files[self._index]) == key:
            path = self._files[self._index]
            self._canvas.set_image(pm, path)
            self._lbl_caption.setText(
                f"{path.name} ({pm.width()} x {pm.height()})  ·  {self._index + 1} / {len(self._files)}"
            )
            self._position_floating()

    def prev_media(self) -> None:
        if self._files:
            self.go_to_index(self._index - 1)

    def next_media(self) -> None:
        if self._files:
            self.go_to_index(self._index + 1)

    def _on_space(self) -> None:
        if 0 <= self._index < len(self._files) and is_video(self._files[self._index]):
            self._video.toggle_play()
        else:
            self.next_media()

    def _on_escape(self) -> None:
        if self._pip_mode:
            self.toggle_pip()
        else:
            self.close()

    def _on_zoom_changed(self, zoom: float) -> None:
        self._lbl_zoom.setText(f"{int(round(zoom * 100))}%")

    def _on_video_pos(self, pos: int, dur: int) -> None:
        if not self._seeking:
            self._seek_slider.setRange(0, max(0, dur))
            self._seek_slider.setValue(pos)
            self._lbl_time.setText(f"{_fmt_ms(pos)} / {_fmt_ms(dur)}")

    def _on_seek_released(self) -> None:
        self._seeking = False
        self._video.seek(self._seek_slider.value())

    def _on_video_state(self, playing: bool) -> None:
        self._btn_play.text_label = "pause" if playing else ""
        self._btn_play.update()

    def _toggle_mute(self) -> None:
        muted = self._video.toggle_mute()
        self._btn_mute.text_label = "Mute" if muted else "Vol"
        self._btn_mute.update()

    def _cycle_speed(self) -> None:
        self._speed_idx = (self._speed_idx + 1) % len(self.SPEEDS)
        rate = self.SPEEDS[self._speed_idx]
        self._video.set_speed(rate)
        self._btn_speed.text_label = f"{rate:g}x"
        self._btn_speed.update()
        self._show_toast(f"Speed: {rate:g}x")

    def _save_video_frame(self) -> None:
        if not (0 <= self._index < len(self._files)):
            return
        cur = self._files[self._index]
        if not is_video(cur):
            return
        out, _ = QFileDialog.getSaveFileName(
            self, "Save Video Frame", str(cur.with_suffix(".png")), "PNG Image (*.png)"
        )
        if out:
            ok = self._video.capture_frame_png(Path(out))
            self._show_toast("Frame saved" if ok else "FFmpeg frame export failed")

    def toggle_info(self) -> None:
        show = not self._info_panel.isVisible()
        self._info_panel.setVisible(show)
        if show and 0 <= self._index < len(self._files):
            self._info_panel.set_metadata(extract_metadata(self._files[self._index]))
        QTimer.singleShot(0, self._position_floating)

    def toggle_filmstrip(self) -> None:
        self._show_filmstrip = not self._show_filmstrip
        self._filmstrip.setVisible(self._show_filmstrip)
        self._reveal_hud(keep_open=True)
        self._position_floating()

    def toggle_fullscreen(self) -> None:
        if self.isFullScreen():
            self.showNormal()
        else:
            self.showFullScreen()

    def toggle_pip(self) -> None:
        self._pip_mode = not self._pip_mode
        if self._pip_mode:
            self._filmstrip.hide()
            self._info_panel.hide()
            self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, True)
            self.resize(440, 270)
            self.show()
        else:
            self._filmstrip.setVisible(self._show_filmstrip)
            self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, False)
            screen = QApplication.primaryScreen()
            if screen is not None:
                self.setGeometry(screen.availableGeometry())
            self.show()

    def toggle_slideshow(self) -> None:
        self._slideshow_active = not self._slideshow_active
        if self._slideshow_active:
            self._slideshow_timer.start()
            self._btn_slide.text_label = "pause"
            self._btn_slide.update()
            self._show_toast("Slideshow started (3s)")
        else:
            self._slideshow_timer.stop()
            self._btn_slide.text_label = ""
            self._btn_slide.update()
            self._show_toast("Slideshow stopped")

    def copy_current(self) -> None:
        pm = self._canvas.current_pixmap()
        if pm and not pm.isNull():
            QApplication.clipboard().setPixmap(pm)
            self._show_toast("Copied image to clipboard")

    def reveal_in_explorer(self) -> None:
        if 0 <= self._index < len(self._files):
            p = self._files[self._index]
            if os.name == "nt":
                subprocess.Popen(["explorer", "/select,", str(p)])

    def delete_current(self) -> None:
        if not (0 <= self._index < len(self._files)):
            return
        target = self._files[self._index]
        ans = QMessageBox.question(
            self,
            "Delete File",
            f"Move '{target.name}' to Recycle Bin?",
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
        )
        if ans != QMessageBox.StandardButton.Yes:
            return
        if is_video(target):
            self._video.stop()
        if _send_to_recycle_bin(target):
            self._cache.invalidate(target)
            self._files.pop(self._index)
            if not self._files:
                self._index = -1
                self._canvas.clear()
                self._filmstrip.set_files([], -1)
                self._lbl_caption.setText("Folder empty")
            else:
                new_idx = min(self._index, len(self._files) - 1)
                self._filmstrip.set_files(self._files, new_idx)
                self.go_to_index(new_idx)
            self._show_toast(f"Deleted {target.name}")

    def closeEvent(self, event) -> None:
        self._video.cleanup()
        super().closeEvent(event)
