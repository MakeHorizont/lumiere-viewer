"""Runtime verification tests for Lumiere Viewer (real images + real ffmpeg video)."""

from __future__ import annotations

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from PIL import Image
from PySide6.QtCore import QSize
from PySide6.QtWidgets import QApplication

from lumiere.media_loader import (
    extract_metadata,
    generate_thumbnail,
    load_qimage_fast,
    scan_media_folder,
)
from lumiere.viewer_window import LumiereWindow


class TestLumiereViewer(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.app = QApplication.instance() or QApplication([])
        cls.tmpdir = Path(tempfile.mkdtemp(prefix="lumiere_test_"))

        # 1. Create real PNG
        cls.png_path = cls.tmpdir / "photo_1.png"
        Image.new("RGB", (640, 480), color=(40, 120, 220)).save(cls.png_path)

        # 2. Create real WebP
        cls.webp_path = cls.tmpdir / "photo_2.webp"
        Image.new("RGBA", (320, 240), color=(220, 80, 60, 255)).save(cls.webp_path)

        # 3. Create real MP4 via ffmpeg
        cls.mp4_path = cls.tmpdir / "clip_3.mp4"
        ffmpeg = shutil.which("ffmpeg")
        assert ffmpeg is not None, "ffmpeg must be installed on PATH"
        proc = subprocess.run(
            [
                ffmpeg,
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=duration=1.5:size=320x240:rate=24",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                str(cls.mp4_path),
            ],
            capture_output=True,
            timeout=15,
        )
        assert proc.returncode == 0 and cls.mp4_path.exists(), proc.stderr.decode()

    @classmethod
    def tearDownClass(cls) -> None:
        shutil.rmtree(cls.tmpdir, ignore_errors=True)

    def test_scan_and_natural_sort(self) -> None:
        files, idx = scan_media_folder(self.webp_path)
        self.assertEqual(
            [p.name for p in files], ["clip_3.mp4", "photo_1.png", "photo_2.webp"]
        )
        self.assertEqual(idx, 2)

    def test_image_load_and_thumbnail(self) -> None:
        qimg = load_qimage_fast(self.png_path)
        self.assertFalse(qimg.isNull())
        self.assertEqual(qimg.width(), 640)
        self.assertEqual(qimg.height(), 480)

        thumb = generate_thumbnail(self.webp_path, QSize(96, 68))
        self.assertFalse(thumb.isNull())

    def test_video_thumbnail_and_ffprobe_metadata(self) -> None:
        thumb = generate_thumbnail(self.mp4_path, QSize(96, 68))
        self.assertFalse(thumb.isNull())

        meta = extract_metadata(self.mp4_path)
        self.assertEqual(meta.kind, "Video")
        self.assertEqual(meta.dimensions, "320 x 240")
        self.assertIn("Video Codec", meta.details)

    def test_window_navigation_zoom_rotate_and_frame_export(self) -> None:
        win = LumiereWindow(self.png_path)
        win.show()
        self.assertEqual(win._index, 1)
        win._canvas.zoom_by(1.5)
        win._canvas.rotate_right()
        win._canvas.flip_horizontal()
        win.toggle_info()
        self.assertTrue(win._info_panel.isVisible())

        # Navigate to video (clip_3.mp4 is at index 0)
        win.go_to_index(0)
        self.assertEqual(win._index, 0)
        self.assertTrue(win._vid_grp.isVisible())

        # Export frame via ffmpeg
        frame_out = self.tmpdir / "exported_frame.png"
        ok = win._video.capture_frame_png(frame_out)
        self.assertTrue(ok)
        self.assertTrue(frame_out.exists())

        # Switch back to image (index 1) and test free drag at Fit zoom
        from PySide6.QtCore import QPointF, Qt
        from PySide6.QtGui import QMouseEvent

        win.go_to_index(1)
        self.app.processEvents()
        win._canvas.zoom_fit()
        center = QPointF(win._canvas.width() / 2.0, win._canvas.height() / 2.0)
        ev_press = QMouseEvent(
            QMouseEvent.Type.MouseButtonPress,
            center,
            center,
            Qt.MouseButton.LeftButton,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
        )
        ev_move = QMouseEvent(
            QMouseEvent.Type.MouseMove,
            center + QPointF(40, 25),
            center + QPointF(40, 25),
            Qt.MouseButton.LeftButton,
            Qt.MouseButton.LeftButton,
            Qt.KeyboardModifier.NoModifier,
        )
        ev_rel = QMouseEvent(
            QMouseEvent.Type.MouseButtonRelease,
            center + QPointF(40, 25),
            center + QPointF(40, 25),
            Qt.MouseButton.LeftButton,
            Qt.MouseButton.NoButton,
            Qt.KeyboardModifier.NoModifier,
        )
        win._canvas.mousePressEvent(ev_press)
        win._canvas.mouseMoveEvent(ev_move)
        win._canvas.mouseReleaseEvent(ev_rel)
        self.assertGreater(win._canvas._pan.x(), 30.0)
        # Layout-independent navigation with A / D and Ф / В
        from PySide6.QtGui import QKeyEvent

        cur_idx = win._index
        win.keyPressEvent(
            QKeyEvent(
                QKeyEvent.Type.KeyPress,
                Qt.Key.Key_D,
                Qt.KeyboardModifier.NoModifier,
                "в",
            )
        )
        self.assertEqual(win._index, (cur_idx + 1) % 3)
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
        win.close()


if __name__ == "__main__":
    unittest.main()
