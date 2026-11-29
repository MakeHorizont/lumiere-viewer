"""Runtime verification tests for Lumiere Image Viewer (PNG, WebP, SVG, AVIF)."""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

from PIL import Image
from PySide6.QtCore import QPointF, QSize, Qt
from PySide6.QtGui import QKeyEvent, QMouseEvent
from PySide6.QtWidgets import QApplication

from lumiere.i18n import tr
from lumiere.ipc import SingleInstanceServer
from lumiere.media_loader import (
    MediaCache,
    extract_metadata,
    generate_thumbnail,
    load_qimage_fast,
    scan_media_folder,
)
from lumiere.sidecar import FolderStateStore, ImageState
from lumiere.viewer_window import LumiereWindow


class TestLumiereViewer(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.app = QApplication.instance() or QApplication([])
        cls.tmpdir = Path(tempfile.mkdtemp(prefix="lumiere_test_"))

        # 1. PNG
        cls.png_path = cls.tmpdir / "photo_1.png"
        Image.new("RGB", (640, 480), color=(40, 120, 220)).save(cls.png_path)

        # 2. WebP
        cls.webp_path = cls.tmpdir / "photo_2.webp"
        Image.new("RGBA", (320, 240), color=(220, 80, 60, 255)).save(cls.webp_path)

        # 3. SVG
        cls.svg_path = cls.tmpdir / "icon_3.svg"
        cls.svg_path.write_text(
            '<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128">'
            '<circle cx="64" cy="64" r="50" fill="#38bdf8"/></svg>',
            encoding="utf-8",
        )

        # 4. AVIF (generated via ffmpeg if encoder is available)
        cls.avif_path = cls.tmpdir / "photo_4.avif"
        ffmpeg = shutil.which("ffmpeg")
        if ffmpeg:
            subprocess.run(
                [
                    ffmpeg,
                    "-y",
                    "-v",
                    "error",
                    "-i",
                    str(cls.png_path),
                    "-frames:v",
                    "1",
                    str(cls.avif_path),
                ],
                capture_output=True,
                timeout=10,
            )

    @classmethod
    def tearDownClass(cls) -> None:
        shutil.rmtree(cls.tmpdir, ignore_errors=True)

    def test_scan_and_natural_sort(self) -> None:
        files, idx = scan_media_folder(self.webp_path)
        self.assertEqual(files[0].name, "icon_3.svg")
        self.assertEqual(files[1].name, "photo_1.png")
        self.assertEqual(files[2].name, "photo_2.webp")
        self.assertEqual(idx, 2)

    def test_formats_load_and_thumbnails(self) -> None:
        for p in (self.png_path, self.webp_path, self.svg_path):
            qimg, err = load_qimage_fast(p)
            self.assertFalse(qimg.isNull(), f"Failed to load {p.name}: {err}")
            thumb = generate_thumbnail(p, QSize(96, 68))
            self.assertFalse(thumb.isNull(), f"Failed thumbnail for {p.name}")
            meta = extract_metadata(p)
            self.assertEqual(meta.kind, "Image")

        if self.avif_path.exists() and self.avif_path.stat().st_size > 0:
            qimg, _ = load_qimage_fast(self.avif_path)
            self.assertFalse(qimg.isNull(), "Failed to load AVIF")

    def test_corrupt_file_and_byte_lru(self) -> None:
        sub = self.tmpdir / "corrupt_dir"
        sub.mkdir(exist_ok=True)
        corrupt = sub / "broken.png"
        corrupt.write_bytes(b"not-an-image")
        qimg, err = load_qimage_fast(corrupt)
        self.assertTrue(qimg.isNull())
        self.assertTrue(len(err) > 0)

        cache = MediaCache(max_image_bytes=200_000)
        failed_msgs: list[str] = []
        cache.image_failed.connect(lambda _k, m: failed_msgs.append(m))
        cache.get_image(corrupt)
        for _ in range(100):
            self.app.processEvents()
            if failed_msgs:
                break
            time.sleep(0.015)
        self.assertEqual(len(failed_msgs), 1)
        corrupt.unlink(missing_ok=True)

    def test_single_instance_ipc(self) -> None:
        received: list[str] = []
        srv = SingleInstanceServer()
        srv.open_requested.connect(received.append)
        proc = subprocess.Popen(
            [
                sys.executable,
                "-c",
                (
                    "import sys; from PySide6.QtCore import QCoreApplication; "
                    "from lumiere.ipc import try_send_to_existing; "
                    "app = QCoreApplication(sys.argv); "
                    "sys.exit(0 if try_send_to_existing(sys.argv[1], 1000) else 1)"
                ),
                str(self.png_path),
            ],
        )
        for _ in range(150):
            self.app.processEvents()
            if received and proc.poll() is not None:
                break
            time.sleep(0.015)
        rc = proc.wait(timeout=5)
        self.assertEqual(rc, 0)
        self.assertEqual(received, [str(self.png_path)])
        srv.close()

    def test_window_navigation_drag_and_hotkeys(self) -> None:
        win = LumiereWindow(self.png_path)
        win.show()
        for _ in range(100):
            self.app.processEvents()
            if win._canvas.current_pixmap() is not None and len(win._files) >= 3:
                break
            time.sleep(0.015)
        self.assertIsNotNone(win._canvas.current_pixmap())
        self.assertEqual(win._index, 1)

        win._canvas.zoom_by(1.5)
        win._canvas.rotate_right()
        win._canvas.flip_horizontal()
        win.toggle_info()
        self.assertTrue(win._info_panel.isVisible())

        # Free drag at Fit zoom
        win._canvas.zoom_fit()
        center = QPointF(win._canvas.width() / 2.0, win._canvas.height() / 2.0)
        win._canvas.mousePressEvent(
            QMouseEvent(
                QMouseEvent.Type.MouseButtonPress,
                center,
                center,
                Qt.MouseButton.LeftButton,
                Qt.MouseButton.LeftButton,
                Qt.KeyboardModifier.NoModifier,
            )
        )
        win._canvas.mouseMoveEvent(
            QMouseEvent(
                QMouseEvent.Type.MouseMove,
                center + QPointF(40, 25),
                center + QPointF(40, 25),
                Qt.MouseButton.LeftButton,
                Qt.MouseButton.LeftButton,
                Qt.KeyboardModifier.NoModifier,
            )
        )
        win._canvas.mouseReleaseEvent(
            QMouseEvent(
                QMouseEvent.Type.MouseButtonRelease,
                center + QPointF(40, 25),
                center + QPointF(40, 25),
                Qt.MouseButton.LeftButton,
                Qt.MouseButton.NoButton,
                Qt.KeyboardModifier.NoModifier,
            )
        )
        self.assertGreater(win._canvas._pan.x(), 30.0)

        # Layout-independent A / D / Ф / В navigation
        total = len(win._files)
        cur_idx = win._index
        win.keyPressEvent(
            QKeyEvent(
                QKeyEvent.Type.KeyPress,
                Qt.Key.Key_D,
                Qt.KeyboardModifier.NoModifier,
                "в",
            )
        )
        self.assertEqual(win._index, (cur_idx + 1) % total)
        win.keyPressEvent(
            QKeyEvent(
                QKeyEvent.Type.KeyPress,
                Qt.Key.Key_A,
                Qt.KeyboardModifier.NoModifier,
                "ф",
            )
        )
        self.assertEqual(win._index, cur_idx)

        self.assertTrue(bool(win.windowFlags() & win.windowFlags().FramelessWindowHint))

        # Test Star persistence, Compare mode, Crop, and Minimap pan
        win.toggle_star()
        self.assertTrue(win._store.get(win._files[win._index]).starred)

        win.toggle_compare()
        self.assertTrue(win._compare_active)
        self.assertFalse(win._compare_canvas.isHidden())
        win.toggle_compare()
        self.assertFalse(win._compare_active)

        win.toggle_crop()
        self.assertTrue(win._canvas.is_crop_mode())
        win._canvas._crop_rect = win._canvas._image_screen_rect().adjusted(
            10, 10, -10, -10
        )
        cropped = win._canvas.get_cropped_pixmap()
        self.assertIsNotNone(cropped)
        self.assertGreater(cropped.width(), 0)
        win.toggle_crop()

        win.close()

    def test_sidecar_and_i18n(self) -> None:
        store = FolderStateStore()
        st = ImageState(rotation=90, flip_h=True, starred=True)
        store.set(self.png_path, st)
        loaded = FolderStateStore().get(self.png_path)
        self.assertEqual(loaded, st)
        store.set(self.png_path, ImageState())  # resets and cleans sidecar

        self.assertEqual(tr("type_image", "ru"), "Изображение")
        self.assertEqual(tr("type_image", "en"), "Image")


if __name__ == "__main__":
    unittest.main()
