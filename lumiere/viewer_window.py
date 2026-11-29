"""Main Lumiere Viewer overlay: Picasa center-stage + Star, Compare, Crop, Sidecar, i18n."""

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
    QCursor,
    QDragEnterEvent,
    QDropEvent,
    QKeySequence,
    QPainter,
    QShortcut,
)
from PySide6.QtWidgets import (
    QApplication,
    QFileDialog,
    QGraphicsOpacityEffect,
    QHBoxLayout,
    QLabel,
    QMainWindow,
    QMessageBox,
    QVBoxLayout,
    QWidget,
)

from .canvas import ImageCanvas
from .filmstrip import FilmstripWidget
from .i18n import detect_lang, tr
from .info_panel import InfoPanel
from .media_loader import MediaCache, MediaMetadata
from .picasa_hud import PicasaButton, PicasaCapsule
from .sidecar import FolderStateStore, ImageState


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
    p_str = str(path.resolve())
    if len(p_str) >= 248 and not p_str.startswith("\\\\?\\"):
        p_str = "\\\\?\\" + p_str
    op = SHFILEOPSTRUCTW()
    op.wFunc = FO_DELETE
    op.pFrom = p_str + "\0\0"
    op.fFlags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION
    res = ctypes.windll.shell32.SHFileOperationW(ctypes.byref(op))
    return res == 0 and not bool(op.fAnyOperationsAborted)


class LumiereWindow(QMainWindow):
    """Frameless translucent Picasa-style overlay with Star, Compare, Crop, and Sidecar."""

    def __init__(self, initial_path: Path | None = None):
        super().__init__()
        self._lang = detect_lang()
        self.setWindowTitle(tr("app_title", self._lang))
        self.setWindowFlags(Qt.WindowType.FramelessWindowHint | Qt.WindowType.Window)
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground, True)
        self.setAcceptDrops(True)
        self.setMouseTracking(True)

        self._fit_to_active_screen()

        self._cache = MediaCache()
        self._cache.image_loaded.connect(self._on_async_image_loaded)
        self._cache.image_failed.connect(self._on_async_image_failed)
        self._cache.folder_scanned.connect(self._on_folder_scanned)
        self._cache.metadata_loaded.connect(self._on_metadata_loaded)

        self._store = FolderStateStore()
        self._files: list[Path] = []
        self._index: int = -1
        self._scan_gen: int = 0
        self._pending_target: Path | None = None
        self._show_filmstrip = True
        self._dock_pinned = False
        self._slideshow_active = False
        self._compare_active = False
        self._compare_path: Path | None = None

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
        self._apply_language()

        if initial_path and initial_path.exists():
            self.open_path(initial_path)
        else:
            self._reveal_hud(keep_open=True)

    def paintEvent(self, event) -> None:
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
        host_l = QHBoxLayout(self._media_host)
        host_l.setContentsMargins(0, 0, 0, 0)
        host_l.setSpacing(4)

        # Left pinned canvas for 2-up Compare mode
        self._compare_canvas = ImageCanvas()
        self._compare_canvas.clicked_empty.connect(self.close)
        self._compare_canvas.hide()
        host_l.addWidget(self._compare_canvas, 1)

        self._canvas = ImageCanvas()
        self._canvas.zoom_changed.connect(self._on_zoom_changed)
        self._canvas.clicked_empty.connect(self.close)
        host_l.addWidget(self._canvas, 1)

        root.addWidget(self._media_host, 1)

        self._info_panel = InfoPanel(lang=self._lang)
        self._info_panel.hide()
        root.addWidget(self._info_panel)

        self._btn_close = PicasaButton(
            "close",
            tip=tr("tip_close", self._lang),
            width=30,
            height=30,
            parent=self._media_host,
        )
        self._btn_close.clicked.connect(self.close)

        self._toast = QLabel("", self._media_host)
        self._toast.setStyleSheet(
            "background-color: rgba(15, 15, 20, 225); color: #f8fafc; "
            "border: 1px solid rgba(255,255,255,35); border-radius: 10px; "
            "padding: 6px 14px; font-size: 12px; font-weight: 500;"
        )
        self._toast.hide()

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

        self._ctrl_bar = PicasaCapsule()
        ctrl_l = QHBoxLayout(self._ctrl_bar)
        ctrl_l.setContentsMargins(12, 7, 12, 7)
        ctrl_l.setSpacing(4)

        self._btn_zout = self._vbtn(
            "minus", lambda: self._canvas.zoom_by(1 / 1.25), width=30
        )
        self._btn_zin = self._vbtn("plus", lambda: self._canvas.zoom_by(1.25), width=30)
        self._btn_11 = self._vbtn(
            "text", self._canvas.zoom_actual, label="1:1", width=34
        )
        self._lbl_zoom = QLabel(tr("fit", self._lang))
        self._lbl_zoom.setStyleSheet(
            "color: #cbd5e1; font-size: 11px; min-width: 46px; background: transparent;"
        )
        self._lbl_zoom.setAlignment(Qt.AlignmentFlag.AlignCenter)

        self._btn_prev = self._vbtn("arrow_left", self.prev_media, width=34, height=30)
        self._btn_slide = self._vbtn(
            "play_circle", self.toggle_slideshow, width=38, height=38
        )
        self._btn_next = self._vbtn("arrow_right", self.next_media, width=34, height=30)

        self._btn_rotl = self._vbtn("rot_left", self._rotate_left, width=32)
        self._btn_rotr = self._vbtn("rot_right", self._rotate_right, width=32)
        self._btn_flip = self._vbtn("flip", self._flip_horizontal, width=32)
        self._btn_star = self._vbtn("star", self.toggle_star, width=32)
        self._btn_compare = self._vbtn("compare", self.toggle_compare, width=32)
        self._btn_crop = self._vbtn("crop", self.toggle_crop, width=32)
        self._btn_info = self._vbtn("info", self.toggle_info, width=32)
        self._btn_open = self._vbtn("folder", self._open_dialog, width=32)
        self._btn_del = self._vbtn("trash", self.delete_current, width=32)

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
            self._btn_star,
            self._btn_compare,
            self._btn_crop,
            self._btn_info,
            self._btn_open,
            self._btn_del,
        ):
            ctrl_l.addWidget(w)

        dock_v.addWidget(self._ctrl_bar, 0, Qt.AlignmentFlag.AlignHCenter)

        self._filmstrip = FilmstripWidget(self._cache)
        self._filmstrip.setFixedWidth(680)
        self._filmstrip.item_selected.connect(self.go_to_index)
        dock_v.addWidget(self._filmstrip, 0, Qt.AlignmentFlag.AlignHCenter)

        self._dock_fx = QGraphicsOpacityEffect(self._dock)
        self._dock.setGraphicsEffect(self._dock_fx)
        self._dock_anim = QPropertyAnimation(self._dock_fx, b"opacity", self)
        self._dock_anim.setDuration(180)
        self._dock_anim.setEasingCurve(QEasingCurve.Type.OutCubic)
        self._dock_anim.finished.connect(self._on_dock_anim_finished)
        self._dock_fx.setOpacity(0.0)

        self._media_host.installEventFilter(self)
        self._canvas.installEventFilter(self)
        self._compare_canvas.installEventFilter(self)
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

    def _apply_language(self) -> None:
        L = self._lang
        self._canvas.set_drop_hint(tr("drop_hint", L))
        self._info_panel.set_language(L)
        self._btn_close.setToolTip(tr("tip_close", L))
        self._btn_zout.setToolTip(tr("tip_zoom_out", L))
        self._btn_zin.setToolTip(tr("tip_zoom_in", L))
        self._btn_11.setToolTip(tr("tip_actual", L))
        self._btn_prev.setToolTip(tr("tip_prev", L))
        self._btn_slide.setToolTip(tr("tip_slide", L))
        self._btn_next.setToolTip(tr("tip_next", L))
        self._btn_rotl.setToolTip(tr("tip_rot_left", L))
        self._btn_rotr.setToolTip(tr("tip_rot_right", L))
        self._btn_flip.setToolTip(tr("tip_flip", L))
        self._btn_star.setToolTip(tr("tip_star", L))
        self._btn_compare.setToolTip(tr("tip_compare", L))
        self._btn_crop.setToolTip(tr("tip_crop", L))
        self._btn_info.setToolTip(tr("tip_info", L))
        self._btn_open.setToolTip(tr("tip_open", L))
        self._btn_del.setToolTip(tr("tip_delete", L))

    def _bind_shortcuts(self) -> None:
        bindings = [
            ("Left", self.prev_media),
            ("Right", self.next_media),
            ("PgUp", self.prev_media),
            ("PgDown", self.next_media),
            ("A", self.prev_media),
            ("D", self.next_media),
            ("Space", self.next_media),
            ("Escape", self._on_escape),
            ("Return", self._on_enter),
            ("Enter", self._on_enter),
            ("F", self.toggle_fullscreen),
            ("F11", self.toggle_fullscreen),
            ("I", self.toggle_info),
            ("T", self.toggle_filmstrip),
            ("S", self.toggle_slideshow),
            ("B", self.toggle_star),
            ("C", self.toggle_compare),
            ("X", self.toggle_crop),
            ("Ctrl+L", self.toggle_language),
            ("+", lambda: self._canvas.zoom_by(1.25)),
            ("=", lambda: self._canvas.zoom_by(1.25)),
            ("-", lambda: self._canvas.zoom_by(1 / 1.25)),
            ("0", self._canvas.zoom_fit),
            ("1", self._canvas.zoom_actual),
            ("[", self._rotate_left),
            ("]", self._rotate_right),
            ("H", self._flip_horizontal),
            ("Delete", self.delete_current),
            ("Ctrl+O", self._open_dialog),
            ("Ctrl+S", self.save_current),
            ("Ctrl+C", self.copy_current),
            ("Ctrl+E", self.reveal_in_explorer),
        ]
        for key, fn in bindings:
            sc = QShortcut(QKeySequence(key), self)
            sc.activated.connect(fn)

    def keyPressEvent(self, event) -> None:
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
        if not self._dock_fx.isEnabled() and self._dock.isVisible():
            pass
        elif self._dock_fx.opacity() < 0.99:
            self._dock.show()
            self._dock_fx.setEnabled(True)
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
        self._dock_fx.setEnabled(True)
        self._dock_anim.stop()
        self._dock_anim.setStartValue(self._dock_fx.opacity())
        self._dock_anim.setEndValue(0.0)
        self._dock_anim.start()
        self._btn_close.hide()

    def _on_dock_anim_finished(self) -> None:
        if self._dock_fx.opacity() >= 0.99:
            self._dock_fx.setEnabled(False)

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
            tr("dlg_open", self._lang),
            str(self._files[self._index].parent)
            if self._files and self._index >= 0
            else "",
            "Images (*.jpg *.jpeg *.jfif *.png *.webp *.gif *.avif *.heic *.heif *.jxl *.svg *.bmp *.tiff *.tif *.tga *.ico *.psd *.dng *.cr2 *.nef *.arw);;All Files (*)",
        )
        if path:
            self.open_path(Path(path))

    def _fit_to_active_screen(self) -> None:
        screen = QApplication.screenAt(QCursor.pos()) or QApplication.primaryScreen()
        if screen is not None:
            self.setGeometry(screen.availableGeometry())
        else:
            self.resize(1280, 800)

    def open_from_ipc(self, path_str: str) -> None:
        p = Path(path_str)
        if p.exists():
            self._fit_to_active_screen()
            self.open_path(p)
            self.show()
            self.raise_()
            self.activateWindow()

    def open_path(self, path: Path) -> None:
        path = path.resolve()
        self._pending_target = path if path.is_file() else None
        if path.is_file():
            self._files = [path]
            self._index = 0
            self._filmstrip.set_files(self._files, 0)
            self.go_to_index(0)
        else:
            self._files = []
            self._index = -1
            self._canvas.clear()
            self._lbl_caption.setText(tr("scanning", self._lang))
        self._scan_gen = self._cache.scan_folder_async(path)

    def _on_folder_scanned(self, gen: int, files: list, idx: int) -> None:
        if gen != self._scan_gen:
            return
        self._files = files
        starred = {p.name for p in files if self._store.get(p).starred}
        if idx >= 0 and files:
            self._filmstrip.set_files(files, idx, starred=starred)
            cur_path = self._pending_target
            if cur_path and cur_path in files:
                self._index = files.index(cur_path)
                self._filmstrip.set_current_index(self._index)
                self._lbl_caption.setText(
                    f"{cur_path.name}  ·  {self._index + 1} / {len(files)}"
                )
                neighbors = [
                    files[(self._index + d) % len(files)]
                    for d in (-1, 1, 2)
                    if len(files) > 1
                ]
                self._cache.prefetch(neighbors)
                self._position_floating()
            else:
                self.go_to_index(idx)
        else:
            self._index = -1
            self._filmstrip.set_files([], -1)
            self._canvas.clear()
            self._lbl_caption.setText(tr("no_images", self._lang))
            self._reveal_hud(keep_open=True)

    def go_to_index(self, idx: int) -> None:
        if not self._files:
            return
        idx = idx % len(self._files)
        self._index = idx
        path = self._files[idx]
        state = self._store.get(path)

        self._btn_star.text_label = "active" if state.starred else ""
        self._btn_star.update()
        self._btn_crop.text_label = ""
        self._btn_crop.update()

        self._filmstrip.set_current_index(idx)
        self.setWindowTitle(f"{path.name} - {tr('app_title', self._lang)}")

        pm = self._cache.get_image(path)
        if pm:
            self._canvas.set_image(
                pm, path, rotation=state.rotation, flip_h=state.flip_h
            )
            self._lbl_caption.setText(
                f"{path.name} ({pm.width()} x {pm.height()})  ·  {idx + 1} / {len(self._files)}"
            )
        else:
            self._lbl_caption.setText(f"{path.name}  ·  {idx + 1} / {len(self._files)}")

        neighbors = [
            self._files[(idx + d) % len(self._files)]
            for d in (-1, 1, 2)
            if len(self._files) > 1
        ]
        self._cache.prefetch(neighbors)

        self._position_floating()
        self._reveal_hud(keep_open=False)
        if self._info_panel.isVisible():
            self._cache.request_metadata(path)

    def _on_async_image_loaded(self, key: str, pm) -> None:
        if 0 <= self._index < len(self._files) and str(self._files[self._index]) == key:
            path = self._files[self._index]
            state = self._store.get(path)
            self._canvas.set_image(
                pm, path, rotation=state.rotation, flip_h=state.flip_h
            )
            self._lbl_caption.setText(
                f"{path.name} ({pm.width()} x {pm.height()})  ·  {self._index + 1} / {len(self._files)}"
            )
            self._position_floating()

    def _on_async_image_failed(self, key: str, err: str) -> None:
        if 0 <= self._index < len(self._files) and str(self._files[self._index]) == key:
            self._canvas.set_error(err)
            self._show_toast(err)

    def _on_metadata_loaded(self, key: str, meta: MediaMetadata) -> None:
        if (
            self._info_panel.isVisible()
            and 0 <= self._index < len(self._files)
            and str(self._files[self._index]) == key
        ):
            self._info_panel.set_metadata(meta)

    def prev_media(self) -> None:
        if self._files:
            self.go_to_index(self._index - 1)

    def next_media(self) -> None:
        if self._files:
            self.go_to_index(self._index + 1)

    def _on_zoom_changed(self, zoom: float) -> None:
        self._lbl_zoom.setText(f"{int(round(zoom * 100))}%")

    def _save_transform_state(
        self, rotation: int | None = None, flip_h: bool | None = None
    ) -> None:
        if not (0 <= self._index < len(self._files)):
            return
        path = self._files[self._index]
        st = self._store.get(path)
        if rotation is not None:
            st.rotation = rotation
        if flip_h is not None:
            st.flip_h = flip_h
        self._store.set(path, st)

    def _rotate_left(self) -> None:
        rot = self._canvas.rotate_left()
        self._save_transform_state(rotation=rot)

    def _rotate_right(self) -> None:
        rot = self._canvas.rotate_right()
        self._save_transform_state(rotation=rot)

    def _flip_horizontal(self) -> None:
        flipped = self._canvas.flip_horizontal()
        self._save_transform_state(flip_h=flipped)

    def toggle_star(self) -> None:
        if not (0 <= self._index < len(self._files)):
            return
        path = self._files[self._index]
        st = self._store.get(path)
        st.starred = not st.starred
        self._store.set(path, st)
        self._btn_star.text_label = "active" if st.starred else ""
        self._btn_star.update()
        self._filmstrip.set_starred(path.name, st.starred)
        self._show_toast(
            tr("toast_starred" if st.starred else "toast_unstarred", self._lang)
        )

    def toggle_compare(self) -> None:
        if not self._compare_active:
            if not (0 <= self._index < len(self._files)):
                return
            pm = self._canvas.render_transformed_pixmap()
            if not pm or pm.isNull():
                return
            self._compare_active = True
            self._compare_path = self._files[self._index]
            self._compare_canvas.set_image(pm, path=None)
            self._compare_canvas.show()
            self._btn_compare.text_label = "active"
            self._btn_compare.update()
            self._show_toast(tr("toast_compare_on", self._lang))
        else:
            self._compare_active = False
            self._compare_path = None
            self._compare_canvas.clear()
            self._compare_canvas.hide()
            self._btn_compare.text_label = ""
            self._btn_compare.update()
            self._show_toast(tr("toast_compare_off", self._lang))

    def toggle_crop(self) -> None:
        if not self._canvas.current_pixmap():
            return
        active = not self._canvas.is_crop_mode()
        self._canvas.set_crop_mode(active)
        self._btn_crop.text_label = "active" if active else ""
        self._btn_crop.update()
        if active:
            self._show_toast(tr("toast_crop_hint", self._lang))

    def _on_escape(self) -> None:
        if self._canvas.is_crop_mode():
            self.toggle_crop()
        elif self._compare_active:
            self.toggle_compare()
        else:
            self.close()

    def _on_enter(self) -> None:
        if not self._canvas.is_crop_mode():
            return
        cropped = self._canvas.get_cropped_pixmap()
        if (
            cropped is None
            or cropped.isNull()
            or not (0 <= self._index < len(self._files))
        ):
            self.toggle_crop()
            return
        src = self._files[self._index]
        ext = src.suffix.lower()
        out_ext = ext if ext in (".png", ".jpg", ".jpeg", ".webp", ".bmp") else ".png"
        out_path = src.with_name(f"{src.stem}_crop{out_ext}")
        counter = 1
        while out_path.exists():
            out_path = src.with_name(f"{src.stem}_crop_{counter}{out_ext}")
            counter += 1
        ok = cropped.save(str(out_path))
        self.toggle_crop()
        if ok:
            self._show_toast(tr("toast_saved", self._lang, name=out_path.name))
            self.open_path(out_path)
        else:
            self._show_toast(tr("toast_save_err", self._lang, name=out_path.name))

    def save_current(self) -> None:
        if not (0 <= self._index < len(self._files)):
            return
        pm = self._canvas.render_transformed_pixmap()
        if not pm or pm.isNull():
            return
        src = self._files[self._index]
        out, _ = QFileDialog.getSaveFileName(
            self,
            tr("dlg_save_title", self._lang),
            str(src.with_name(f"{src.stem}_edited.png")),
            "PNG (*.png);;JPEG (*.jpg *.jpeg);;WebP (*.webp)",
        )
        if out:
            ok = pm.save(out)
            self._show_toast(
                tr(
                    "toast_saved" if ok else "toast_save_err",
                    self._lang,
                    name=Path(out).name,
                )
            )

    def toggle_language(self) -> None:
        self._lang = "en" if self._lang == "ru" else "ru"
        self._apply_language()
        if self._info_panel.isVisible() and 0 <= self._index < len(self._files):
            self._cache.request_metadata(self._files[self._index])

    def toggle_info(self) -> None:
        show = not self._info_panel.isVisible()
        self._info_panel.setVisible(show)
        if show and 0 <= self._index < len(self._files):
            self._cache.request_metadata(self._files[self._index])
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

    def toggle_slideshow(self) -> None:
        self._slideshow_active = not self._slideshow_active
        if self._slideshow_active:
            self._slideshow_timer.start()
            self._btn_slide.text_label = "pause"
            self._btn_slide.update()
            self._show_toast(tr("toast_slide_on", self._lang))
        else:
            self._slideshow_timer.stop()
            self._btn_slide.text_label = ""
            self._btn_slide.update()
            self._show_toast(tr("toast_slide_off", self._lang))

    def copy_current(self) -> None:
        pm = self._canvas.render_transformed_pixmap()
        if pm and not pm.isNull():
            QApplication.clipboard().setPixmap(pm)
            self._show_toast(tr("toast_copied", self._lang))

    def reveal_in_explorer(self) -> None:
        if 0 <= self._index < len(self._files):
            p = self._files[self._index]
            if os.name == "nt":
                subprocess.Popen(["explorer", "/select,", str(p)])

    def delete_current(self) -> None:
        if not (0 <= self._index < len(self._files)):
            return
        target = self._files[self._index]
        prompt = tr(
            "dlg_del_win" if os.name == "nt" else "dlg_del_unix",
            self._lang,
            name=target.name,
        )
        ans = QMessageBox.question(
            self,
            tr("dlg_del_title", self._lang),
            prompt,
            QMessageBox.StandardButton.Yes | QMessageBox.StandardButton.No,
        )
        if ans != QMessageBox.StandardButton.Yes:
            return
        self._canvas.clear()
        if _send_to_recycle_bin(target):
            self._cache.invalidate(target)
            st = ImageState()
            self._store.set(target, st)
            self._files.pop(self._index)
            if not self._files:
                self._index = -1
                self._canvas.clear()
                self._filmstrip.set_files([], -1)
                self._lbl_caption.setText(tr("folder_empty", self._lang))
            else:
                new_idx = min(self._index, len(self._files) - 1)
                self._filmstrip.set_files(self._files, new_idx)
                self.go_to_index(new_idx)
            self._show_toast(tr("toast_deleted", self._lang, name=target.name))

    def closeEvent(self, event) -> None:
        self._cache.shutdown()
        super().closeEvent(event)
