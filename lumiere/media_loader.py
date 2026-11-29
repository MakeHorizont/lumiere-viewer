"""Image discovery, async preloading, thumbnail generation, and EXIF metadata extraction."""

from __future__ import annotations

import re
import shutil
import subprocess
from collections import OrderedDict
from dataclasses import dataclass, field
from pathlib import Path

from PIL import ExifTags, Image, ImageOps
from PySide6.QtCore import QObject, QRunnable, QSize, Qt, QThreadPool, Signal
from PySide6.QtGui import QImage, QImageReader, QPainter, QPixmap
from PySide6.QtSvg import QSvgRenderer

IMAGE_EXTS = {
    ".jpg",
    ".jpeg",
    ".jpe",
    ".jfif",
    ".png",
    ".apng",
    ".webp",
    ".gif",
    ".avif",
    ".heic",
    ".heif",
    ".jxl",
    ".svg",
    ".svgz",
    ".bmp",
    ".dib",
    ".ico",
    ".cur",
    ".tiff",
    ".tif",
    ".tga",
    ".psd",
    ".dds",
    ".pcx",
    ".ppm",
    ".pgm",
    ".pbm",
    ".xbm",
    ".xpm",
    ".dng",
    ".cr2",
    ".cr3",
    ".nef",
    ".arw",
    ".orf",
    ".rw2",
    ".raf",
}


def natural_sort_key(path: Path) -> list[object]:
    """Natural sort key matching Windows Explorer / Picasa ordering."""
    parts = re.split(r"(\d+)", path.name.lower())
    return [int(p) if p.isdigit() else p for p in parts]


def scan_media_folder(target: Path) -> tuple[list[Path], int]:
    """Return sorted image files in the folder of `target` and the index of `target`."""
    target = target.resolve()
    folder = target if target.is_dir() else target.parent
    if not folder.exists():
        return [], -1

    files = [
        p for p in folder.iterdir() if p.is_file() and p.suffix.lower() in IMAGE_EXTS
    ]
    files.sort(key=natural_sort_key)
    if target.is_file() and target in files:
        return files, files.index(target)
    return files, 0 if files else -1


def format_bytes(size: int) -> str:
    for unit in ("B", "KB", "MB", "GB"):
        if size < 1024:
            return f"{size:.1f} {unit}" if unit != "B" else f"{size} B"
        size /= 1024
    return f"{size:.1f} TB"


def _load_svg_qimage(path: Path, target_size: QSize | None = None) -> QImage:
    renderer = QSvgRenderer(str(path))
    if not renderer.isValid():
        return QImage()
    sz = target_size or renderer.defaultSize()
    if sz.width() <= 0 or sz.height() <= 0:
        sz = QSize(1024, 1024)
    elif target_size is None and max(sz.width(), sz.height()) < 512:
        sz = sz.scaled(1024, 1024, Qt.AspectRatioMode.KeepAspectRatio)
    img = QImage(sz, QImage.Format.Format_RGBA8888)
    img.fill(Qt.GlobalColor.transparent)
    p = QPainter(img)
    renderer.render(p)
    p.end()
    return img


def load_qimage_fast(path: Path) -> QImage:
    """Load an image into QImage with EXIF auto-orientation, SVG, Pillow, and ffmpeg fallback."""
    if path.suffix.lower() in (".svg", ".svgz"):
        img = _load_svg_qimage(path)
        if not img.isNull():
            return img

    reader = QImageReader(str(path))
    reader.setAutoTransform(True)
    img = reader.read()
    if not img.isNull():
        return img

    # Pillow fallback (WebP/TGA/TIFF/PSD/DDS/PCX/exotic)
    try:
        with Image.open(path) as pil_img:
            pil_img = ImageOps.exif_transpose(pil_img)
            if pil_img.mode not in ("RGB", "RGBA"):
                pil_img = pil_img.convert("RGBA")
            fmt = (
                QImage.Format.Format_RGBA8888
                if pil_img.mode == "RGBA"
                else QImage.Format.Format_RGB888
            )
            data = pil_img.tobytes("raw", pil_img.mode)
            qimg = QImage(
                data,
                pil_img.width,
                pil_img.height,
                pil_img.width * len(pil_img.mode),
                fmt,
            )
            return qimg.copy()
    except Exception:
        pass

    # FFmpeg fallback for AVIF / HEIC / JXL / RAW / EXR
    ffmpeg = shutil.which("ffmpeg")
    if ffmpeg:
        try:
            proc = subprocess.run(
                [
                    ffmpeg,
                    "-v",
                    "error",
                    "-i",
                    str(path),
                    "-frames:v",
                    "1",
                    "-f",
                    "image2pipe",
                    "-vcodec",
                    "png",
                    "-",
                ],
                capture_output=True,
                timeout=8,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
            if proc.returncode == 0 and proc.stdout:
                qimg = QImage()
                if qimg.loadFromData(proc.stdout, "PNG"):
                    return qimg
        except Exception:
            pass

    return QImage()


def generate_thumbnail(path: Path, size: QSize = QSize(96, 68)) -> QImage:
    """Generate a crisp thumbnail for any supported image format."""
    if path.suffix.lower() in (".svg", ".svgz"):
        return _load_svg_qimage(path, size * 2)

    reader = QImageReader(str(path))
    reader.setAutoTransform(True)
    orig = reader.size()
    if orig.isValid() and orig.width() > 0 and orig.height() > 0:
        reader.setScaledSize(orig.scaled(size * 2, Qt.AspectRatioMode.KeepAspectRatio))
    img = reader.read()
    if not img.isNull():
        return img
    full = load_qimage_fast(path)
    if not full.isNull():
        return full.scaled(size * 2, Qt.AspectRatioMode.KeepAspectRatio)
    return QImage()


@dataclass
class MediaMetadata:
    name: str
    path: str
    size_str: str
    kind: str
    dimensions: str = "-"
    details: dict[str, str] = field(default_factory=dict)


def extract_metadata(path: Path) -> MediaMetadata:
    """Extract EXIF and image format details."""
    stat = path.stat()
    meta = MediaMetadata(
        name=path.name,
        path=str(path),
        size_str=format_bytes(stat.st_size),
        kind="Image",
    )

    if path.suffix.lower() in (".svg", ".svgz"):
        renderer = QSvgRenderer(str(path))
        if renderer.isValid():
            sz = renderer.defaultSize()
            meta.dimensions = f"{sz.width()} x {sz.height()}"
        meta.details["Format"] = "SVG (Vector)"
        return meta

    try:
        with Image.open(path) as img:
            w, h = img.size
            meta.dimensions = f"{w} x {h}"
            meta.details["Format"] = (
                f"{img.format or path.suffix.upper().lstrip('.')} ({img.mode})"
            )
            exif = img.getexif()
            if exif:
                wanted = {
                    "Make": "Camera Make",
                    "Model": "Camera Model",
                    "LensModel": "Lens",
                    "DateTimeOriginal": "Date Taken",
                    "ExposureTime": "Shutter",
                    "FNumber": "Aperture",
                    "ISOSpeedRatings": "ISO",
                    "FocalLength": "Focal Length",
                }
                for tag_id, val in exif.items():
                    tag_name = ExifTags.TAGS.get(tag_id, str(tag_id))
                    if tag_name in wanted:
                        label = wanted[tag_name]
                        if (
                            tag_name == "ExposureTime"
                            and isinstance(val, (int, float))
                            and 0 < val < 1
                        ):
                            meta.details[label] = f"1/{round(1 / val)} s"
                        elif tag_name == "FNumber":
                            meta.details[label] = f"f/{float(val):.1f}"
                        elif tag_name == "FocalLength":
                            meta.details[label] = f"{float(val):.0f} mm"
                        else:
                            meta.details[label] = str(val)
        return meta
    except Exception:
        pass

    qimg = load_qimage_fast(path)
    if not qimg.isNull():
        meta.dimensions = f"{qimg.width()} x {qimg.height()}"
        meta.details["Format"] = path.suffix.upper().lstrip(".")
    return meta


class _WorkerSignals(QObject):
    image_ready = Signal(str, QImage)
    thumb_ready = Signal(str, QImage)


class _ImageTask(QRunnable):
    def __init__(self, path: Path, signals: _WorkerSignals):
        super().__init__()
        self.path = path
        self.signals = signals

    def run(self) -> None:
        img = load_qimage_fast(self.path)
        try:
            self.signals.image_ready.emit(str(self.path), img)
        except RuntimeError:
            pass


class _ThumbTask(QRunnable):
    def __init__(self, path: Path, size: QSize, signals: _WorkerSignals):
        super().__init__()
        self.path = path
        self.size = size
        self.signals = signals

    def run(self) -> None:
        img = generate_thumbnail(self.path, self.size)
        try:
            self.signals.thumb_ready.emit(str(self.path), img)
        except RuntimeError:
            pass


class MediaCache(QObject):
    """Picasa-style instant LRU cache + background prefetcher."""

    image_loaded = Signal(str, QPixmap)
    thumb_loaded = Signal(str, QPixmap)

    def __init__(self, max_images: int = 16, max_thumbs: int = 300):
        super().__init__()
        self._images: OrderedDict[str, QPixmap] = OrderedDict()
        self._thumbs: OrderedDict[str, QPixmap] = OrderedDict()
        self._pending_images: set[str] = set()
        self._pending_thumbs: set[str] = set()
        self._max_images = max_images
        self._max_thumbs = max_thumbs
        self._pool = QThreadPool.globalInstance()
        self._signals = _WorkerSignals()
        self._signals.image_ready.connect(self._on_image_ready)
        self._signals.thumb_ready.connect(self._on_thumb_ready)

    def get_image(self, path: Path) -> QPixmap | None:
        key = str(path)
        if key in self._images:
            self._images.move_to_end(key)
            return self._images[key]
        if key not in self._pending_images:
            self._pending_images.add(key)
            self._pool.start(_ImageTask(path, self._signals), priority=2)
        return None

    def prefetch(self, paths: list[Path]) -> None:
        for p in paths:
            key = str(p)
            if key not in self._images and key not in self._pending_images:
                self._pending_images.add(key)
                self._pool.start(_ImageTask(p, self._signals), priority=0)

    def get_thumb(self, path: Path, size: QSize = QSize(96, 68)) -> QPixmap | None:
        key = str(path)
        if key in self._thumbs:
            self._thumbs.move_to_end(key)
            return self._thumbs[key]
        if key not in self._pending_thumbs:
            self._pending_thumbs.add(key)
            self._pool.start(_ThumbTask(path, size, self._signals), priority=-1)
        return None

    def invalidate(self, path: Path) -> None:
        key = str(path)
        self._images.pop(key, None)
        self._thumbs.pop(key, None)

    def _on_image_ready(self, key: str, img: QImage) -> None:
        self._pending_images.discard(key)
        if img.isNull():
            return
        pm = QPixmap.fromImage(img)
        self._images[key] = pm
        self._images.move_to_end(key)
        while len(self._images) > self._max_images:
            self._images.popitem(last=False)
        self.image_loaded.emit(key, pm)

    def _on_thumb_ready(self, key: str, img: QImage) -> None:
        self._pending_thumbs.discard(key)
        if img.isNull():
            return
        pm = QPixmap.fromImage(img)
        self._thumbs[key] = pm
        self._thumbs.move_to_end(key)
        while len(self._thumbs) > self._max_thumbs:
            self._thumbs.popitem(last=False)
        self.thumb_loaded.emit(key, pm)
