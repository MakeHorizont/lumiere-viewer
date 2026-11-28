"""Main Lumiere Viewer window: Telegram dark overlay + Picasa instant UX & HUD."""

from __future__ import annotations

import ctypes
import os
import subprocess
from ctypes import wintypes
from pathlib import Path

from PySide6.QtCore import QEvent, Qt, QTimer
from PySide6.QtGui import QDragEnterEvent, QDropEvent, QKeySequence, QShortcut
from PySide6.QtWidgets import (
    QApplication,
    QFileDialog,
    QFrame,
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
    """Dark-overlay frameless/sleek media viewer fusing Picasa & Telegram UX."""

    SPEEDS = [0.5, 1.0, 1.25, 1.5, 2.0]

    def __init__(self, initial_path: Path | None = None):
        super().__init__()
        self.setWindowTitle("Lumiere Viewer")
        self.resize(1220, 820)
        self.setMinimumSize(640, 440)
        self.setAcceptDrops(True)

        # Telegram-style deep dark backdrop
        self.setStyleSheet("""
            QMainWindow {
                background-color: #0b0b0e;
            }
            QPushButton.hudBtn {
                background-color: rgba(255, 255, 255, 14);
                color: #f4f4f5;
                border: 1px solid rgba(255, 255, 255, 22);
                border-radius: 8px;
                padding: 5px 10px;
                font-family: "Segoe UI", sans-serif;
                font-size: 12px;
                font-weight: 500;
            }
            QPushButton.hudBtn:hover {
                background-color: rgba(255, 255, 255, 34);
                border-color: rgba(255, 255, 255, 55);
            }
            QPushButton.hudBtn:pressed {
                background-color: rgba(56, 189, 248, 80);
            }
            QPushButton.navEdge {
                background-color: rgba(15, 15, 20, 150);
                color: rgba(255, 255, 255, 220);
                border: 1px solid rgba(255, 255, 255, 26);
                border-radius: 22px;
                font-size: 20px;
                font-weight: 600;
            }
            QPushButton.navEdge:hover {
                background-color: rgba(35, 35, 45, 220);
                color: #ffffff;
                border-color: rgba(56, 189, 248, 160);
            }
            QSlider::groove:horizontal {
                height: 4px;
                background: rgba(255, 255, 255, 45);
                border-radius: 2px;
            }
            QSlider::sub-page:horizontal {
                background: #38bdf8;
                border-radius: 2px;
            }
            QSlider::handle:horizontal {
                background: #ffffff;
                width: 12px;
                height: 12px;
                margin: -4px 0;
                border-radius: 6px;
            }
        """)

        self._cache = MediaCache()
        self._cache.image_loaded.connect(self._on_async_image_loaded)

        self._files: list[Path] = []
        self._index: int = -1
        self._show_filmstrip = True
        self._slideshow_active = False
        self._pip_mode = False
        self._speed_idx = 1  # 1.0x
        self._seeking = False

        self._slideshow_timer = QTimer(self)
        self._slideshow_timer.setInterval(3000)
        self._slideshow_timer.timeout.connect(self.next_media)

        self._toast_timer = QTimer(self)
        self._toast_timer.setSingleShot(True)
        self._toast_timer.timeout.connect(self._hide_toast)

        self._build_ui()
        self._bind_shortcuts()

        if initial_path and initial_path.exists():
            self.open_path(initial_path)

    def _build_ui(self) -> None:
        central = QWidget(self)
        self.setCentralWidget(central)
        root = QVBoxLayout(central)
        root.setContentsMargins(0, 0, 0, 0)
        root.setSpacing(0)

        # Top HUD Bar
        self._top_bar = QFrame()
        self._top_bar.setFixedHeight(44)
        self._top_bar.setStyleSheet(
            "background-color: rgba(14, 14, 18, 225); border-bottom: 1px solid rgba(255,255,255,18);"
        )
        top_l = QHBoxLayout(self._top_bar)
        top_l.setContentsMargins(14, 0, 14, 0)
        top_l.setSpacing(8)

        self._btn_open = self._make_btn("Open", self._open_dialog, "Open file (Ctrl+O)")
        self._lbl_title = QLabel("Lumiere Viewer")
        self._lbl_title.setStyleSheet(
            "color: #f4f4f5; font-size: 13px; font-weight: 600;"
        )
        self._lbl_counter = QLabel("")
        self._lbl_counter.setStyleSheet("color: #9ca3af; font-size: 12px;")

        self._btn_info = self._make_btn(
            "Info", self.toggle_info, "Toggle EXIF / FFprobe Info (I)"
        )
        self._btn_film = self._make_btn(
            "Strip", self.toggle_filmstrip, "Toggle Filmstrip (T)"
        )
        self._btn_ontop = self._make_btn("Pin", self.toggle_on_top, "Always on Top")
        self._btn_fs = self._make_btn(
            "Fullscreen", self.toggle_fullscreen, "Fullscreen (F / F11)"
        )

        top_l.addWidget(self._btn_open)
        top_l.addSpacing(6)
        top_l.addWidget(self._lbl_title, 1)
        top_l.addWidget(self._lbl_counter)
        top_l.addSpacing(8)
        top_l.addWidget(self._btn_film)
        top_l.addWidget(self._btn_info)
        top_l.addWidget(self._btn_ontop)
        top_l.addWidget(self._btn_fs)
        root.addWidget(self._top_bar)

        # Middle stage: Media Stack + Info Drawer + Floating Edge Arrows + Toast
        self._stage = QWidget()
        stage_h = QHBoxLayout(self._stage)
        stage_h.setContentsMargins(0, 0, 0, 0)
        stage_h.setSpacing(0)

        self._media_host = QWidget()
        self._stack = QStackedLayout(self._media_host)
        self._canvas = ImageCanvas()
        self._canvas.zoom_changed.connect(self._on_zoom_changed)
        self._video = VideoPlayerWidget()
        self._video.position_changed.connect(self._on_video_pos)
        self._video.state_changed.connect(self._on_video_state)
        self._video.media_error.connect(lambda msg: self._show_toast(f"Video: {msg}"))

        self._stack.addWidget(self._canvas)
        self._stack.addWidget(self._video)
        stage_h.addWidget(self._media_host, 1)

        self._info_panel = InfoPanel()
        self._info_panel.hide()
        stage_h.addWidget(self._info_panel)

        root.addWidget(self._stage, 1)

        # Floating Edge Nav Buttons (parented to _media_host)
        self._btn_prev = QPushButton("‹", self._media_host)
        self._btn_prev.setProperty("class", "navEdge")
        self._btn_prev.setFixedSize(44, 44)
        self._btn_prev.clicked.connect(self.prev_media)

        self._btn_next = QPushButton("›", self._media_host)
        self._btn_next.setProperty("class", "navEdge")
        self._btn_next.setFixedSize(44, 44)
        self._btn_next.clicked.connect(self.next_media)

        # Floating Toast
        self._toast = QLabel("", self._media_host)
        self._toast.setStyleSheet(
            "background-color: rgba(15, 15, 20, 220); color: #f8fafc; "
            "border: 1px solid rgba(255,255,255,35); border-radius: 10px; "
            "padding: 7px 14px; font-size: 12px; font-weight: 500;"
        )
        self._toast.hide()

        # Bottom Control Bar (Image vs Video controls)
        self._ctrl_bar = QFrame()
        self._ctrl_bar.setFixedHeight(48)
        self._ctrl_bar.setStyleSheet(
            "background-color: rgba(14, 14, 18, 225); border-top: 1px solid rgba(255,255,255,18);"
        )
        ctrl_l = QHBoxLayout(self._ctrl_bar)
        ctrl_l.setContentsMargins(14, 0, 14, 0)
        ctrl_l.setSpacing(6)

        # Image buttons group
        self._img_grp = QWidget()
        il = QHBoxLayout(self._img_grp)
        il.setContentsMargins(0, 0, 0, 0)
        il.setSpacing(6)
        self._btn_zout = self._make_btn(
            "-", lambda: self._canvas.zoom_by(1 / 1.25), "Zoom Out (-)"
        )
        self._lbl_zoom = QLabel("100%")
        self._lbl_zoom.setStyleSheet(
            "color: #cbd5e1; font-size: 12px; min-width: 44px;"
        )
        self._lbl_zoom.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._btn_zin = self._make_btn(
            "+", lambda: self._canvas.zoom_by(1.25), "Zoom In (+)"
        )
        self._btn_fit = self._make_btn(
            "Fit", self._canvas.zoom_fit, "Fit to Window (0)"
        )
        self._btn_11 = self._make_btn(
            "1:1", self._canvas.zoom_actual, "Actual Size 100% (1)"
        )
        self._btn_rotl = self._make_btn(
            "↺", self._canvas.rotate_left, "Rotate Left ([)"
        )
        self._btn_rotr = self._make_btn(
            "↻", self._canvas.rotate_right, "Rotate Right (])"
        )
        self._btn_flip = self._make_btn(
            "⇄", self._canvas.flip_horizontal, "Flip Horizontal (H)"
        )
        self._btn_slide = self._make_btn(
            "Slideshow", self.toggle_slideshow, "Slideshow (S)"
        )
        for w in (
            self._btn_zout,
            self._lbl_zoom,
            self._btn_zin,
            self._btn_fit,
            self._btn_11,
            self._btn_rotl,
            self._btn_rotr,
            self._btn_flip,
            self._btn_slide,
        ):
            il.addWidget(w)

        # Video buttons group
        self._vid_grp = QWidget()
        vl = QHBoxLayout(self._vid_grp)
        vl.setContentsMargins(0, 0, 0, 0)
        vl.setSpacing(8)
        self._btn_play = self._make_btn(
            "▶", self._video.toggle_play, "Play / Pause (Space)"
        )
        self._lbl_time = QLabel("00:00 / 00:00")
        self._lbl_time.setStyleSheet(
            "color: #cbd5e1; font-size: 12px; min-width: 88px;"
        )
        self._seek_slider = QSlider(Qt.Orientation.Horizontal)
        self._seek_slider.setRange(0, 0)
        self._seek_slider.sliderPressed.connect(lambda: setattr(self, "_seeking", True))
        self._seek_slider.sliderReleased.connect(self._on_seek_released)
        self._seek_slider.sliderMoved.connect(
            lambda v: self._lbl_time.setText(
                f"{_fmt_ms(v)} / {_fmt_ms(self._seek_slider.maximum())}"
            )
        )
        self._btn_mute = self._make_btn("🔊", self._toggle_mute, "Mute (M)")
        self._vol_slider = QSlider(Qt.Orientation.Horizontal)
        self._vol_slider.setRange(0, 100)
        self._vol_slider.setValue(85)
        self._vol_slider.setFixedWidth(76)
        self._vol_slider.valueChanged.connect(self._video.set_volume)
        self._btn_speed = self._make_btn("1x", self._cycle_speed, "Playback Speed")
        self._btn_snap = self._make_btn(
            "Frame PNG",
            self._save_video_frame,
            "Save Current Frame via FFmpeg (Ctrl+S)",
        )
        self._btn_pip = self._make_btn("PiP", self.toggle_pip, "Picture-in-Picture (P)")
        for w in (self._btn_play, self._lbl_time):
            vl.addWidget(w)
        vl.addWidget(self._seek_slider, 1)
        for w in (
            self._btn_mute,
            self._vol_slider,
            self._btn_speed,
            self._btn_snap,
            self._btn_pip,
        ):
            vl.addWidget(w)

        ctrl_l.addWidget(self._img_grp, 1)
        ctrl_l.addWidget(self._vid_grp, 1)
        self._vid_grp.hide()

        # Shared action buttons (right side)
        self._btn_copy = self._make_btn(
            "Copy", self.copy_current, "Copy Image to Clipboard (Ctrl+C)"
        )
        self._btn_reveal = self._make_btn(
            "Folder", self.reveal_in_explorer, "Show in Explorer (Ctrl+E)"
        )
        self._btn_del = self._make_btn(
            "Delete", self.delete_current, "Move to Recycle Bin (Del)"
        )
        ctrl_l.addSpacing(10)
        ctrl_l.addWidget(self._btn_copy)
        ctrl_l.addWidget(self._btn_reveal)
        ctrl_l.addWidget(self._btn_del)
        root.addWidget(self._ctrl_bar)

        # Bottom Filmstrip
        self._filmstrip = FilmstripWidget(self._cache)
        self._filmstrip.item_selected.connect(self.go_to_index)
        root.addWidget(self._filmstrip)

        self._media_host.installEventFilter(self)

    def _make_btn(self, text: str, slot, tip: str = "") -> QPushButton:
        b = QPushButton(text)
        b.setProperty("class", "hudBtn")
        b.setFocusPolicy(Qt.FocusPolicy.NoFocus)
        if tip:
            b.setToolTip(tip)
        b.clicked.connect(slot)
        return b

    def _bind_shortcuts(self) -> None:
        bindings = [
            ("Left", self.prev_media),
            ("Right", self.next_media),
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

    def eventFilter(self, obj, event) -> bool:
        if obj is self._media_host and event.type() == QEvent.Type.Resize:
            self._position_floating()
        return super().eventFilter(obj, event)

    def _position_floating(self) -> None:
        w, h = self._media_host.width(), self._media_host.height()
        self._btn_prev.move(16, (h - self._btn_prev.height()) // 2)
        self._btn_next.move(
            w - self._btn_next.width() - 16, (h - self._btn_next.height()) // 2
        )
        if self._toast.isVisible():
            self._toast.adjustSize()
            self._toast.move((w - self._toast.width()) // 2, 18)

    def _show_toast(self, msg: str) -> None:
        self._toast.setText(msg)
        self._toast.adjustSize()
        self._toast.show()
        self._position_floating()
        self._toast_timer.start(2200)

    def _hide_toast(self) -> None:
        self._toast.hide()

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
            self._lbl_title.setText("No supported media found")
            self._lbl_counter.setText("")

    def go_to_index(self, idx: int) -> None:
        if not self._files:
            return
        idx = idx % len(self._files)
        self._index = idx
        path = self._files[idx]

        self._lbl_title.setText(path.name)
        self._lbl_counter.setText(f"{idx + 1} of {len(self._files)}")
        self._filmstrip.set_current_index(idx)
        self.setWindowTitle(f"{path.name} - Lumiere Viewer")

        if is_video(path):
            self._img_grp.hide()
            self._vid_grp.show()
            self._stack.setCurrentWidget(self._video)
            self._video.load(path, autoplay=True)
        else:
            self._video.stop()
            self._vid_grp.hide()
            self._img_grp.show()
            self._stack.setCurrentWidget(self._canvas)
            pm = self._cache.get_image(path)
            if pm:
                self._canvas.set_image(pm, path)
            # Prefetch neighbors (Picasa secret!)
            neighbors = [
                self._files[(idx + d) % len(self._files)]
                for d in (-1, 1, 2)
                if len(self._files) > 1
            ]
            self._cache.prefetch(neighbors)

        if self._info_panel.isVisible():
            self._info_panel.set_metadata(extract_metadata(path))

    def _on_async_image_loaded(self, key: str, pm) -> None:
        if 0 <= self._index < len(self._files) and str(self._files[self._index]) == key:
            self._canvas.set_image(pm, self._files[self._index])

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
        if self.isFullScreen():
            self.showNormal()
        elif self._pip_mode:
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
        self._btn_play.setText("⏸" if playing else "▶")

    def _toggle_mute(self) -> None:
        muted = self._video.toggle_mute()
        self._btn_mute.setText("🔇" if muted else "🔊")

    def _cycle_speed(self) -> None:
        self._speed_idx = (self._speed_idx + 1) % len(self.SPEEDS)
        rate = self.SPEEDS[self._speed_idx]
        self._video.set_speed(rate)
        self._btn_speed.setText(f"{rate:g}x")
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

    def toggle_filmstrip(self) -> None:
        self._show_filmstrip = not self._show_filmstrip
        self._filmstrip.setVisible(self._show_filmstrip)

    def toggle_on_top(self) -> None:
        flags = self.windowFlags()
        on_top = bool(flags & Qt.WindowType.WindowStaysOnTopHint)
        self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, not on_top)
        self.show()
        self._show_toast("Always on top: OFF" if on_top else "Always on top: ON")

    def toggle_fullscreen(self) -> None:
        if self.isFullScreen():
            self.showNormal()
        else:
            self.showFullScreen()

    def toggle_pip(self) -> None:
        self._pip_mode = not self._pip_mode
        if self._pip_mode:
            self._top_bar.hide()
            self._filmstrip.hide()
            self._info_panel.hide()
            self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, True)
            self.resize(440, 270)
            self.show()
        else:
            self._top_bar.show()
            self._filmstrip.setVisible(self._show_filmstrip)
            self.setWindowFlag(Qt.WindowType.WindowStaysOnTopHint, False)
            self.resize(1220, 820)
            self.show()

    def toggle_slideshow(self) -> None:
        self._slideshow_active = not self._slideshow_active
        if self._slideshow_active:
            self._slideshow_timer.start()
            self._show_toast("Slideshow started (3s)")
        else:
            self._slideshow_timer.stop()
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
                self._lbl_title.setText("Folder empty")
                self._lbl_counter.setText("")
            else:
                new_idx = min(self._index, len(self._files) - 1)
                self._filmstrip.set_files(self._files, new_idx)
                self.go_to_index(new_idx)
            self._show_toast(f"Deleted {target.name}")

    def closeEvent(self, event) -> None:
        self._video.cleanup()
        super().closeEvent(event)
