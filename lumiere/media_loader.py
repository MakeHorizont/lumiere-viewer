"""Image discovery, async scanning, byte-bounded LRU cache, and EXIF extraction."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
from collections import OrderedDict
from dataclasses import dataclass, field
from pathlib import Path

from PySide6.QtCore import QObject, QRunnable, QSize, Qt, QThreadPool, Signal
from PySide6.QtGui import QColorSpace, QImage, QImageReader, QPainter, QPixmap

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

MAX_IMAGE_PIXELS = 120_000_000


def natural_sort_key(path: Path) -> list[object]:
    """Natural sort key matching Windows Explorer / Picasa ordering."""
    parts = re.split(r"(\d+)", path.name.lower())
    return [int(p) if p.isdigit() else p for p in parts]


def scan_media_folder(target: Path) -> tuple[list[Path], int]:
    """Return sorted image files in the folder of `target` using fast os.scandir."""
    target = target.resolve()
    folder = target if target.is_dir() else target.parent
    if not folder.exists():
        return [], -1

    files: list[Path] = []
    try:
        with os.scandir(folder) as it:
            for entry in it:
                if entry.is_file():
                    name_lower = entry.name.lower()
                    dot = name_lower.rfind(".")
                    if dot != -1 and name_lower[dot:] in IMAGE_EXTS:
                        files.append(Path(entry.path))
    except OSError:
        return [], -1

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
    from PySide6.QtSvg import QSvgRenderer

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


def load_qimage_fast(path: Path) -> tuple[QImage, str]:
    """Load an image into QImage; returns (QImage, error_message)."""
    if path.suffix.lower() in (".svg", ".svgz"):
        img = _load_svg_qimage(path)
        if not img.isNull():
            return img, ""
        return QImage(), f"Invalid SVG: {path.name}"

    reader = QImageReader(str(path))
    reader.setAutoTransform(True)
    img = reader.read()
    if not img.isNull():
        cs = img.colorSpace()
        srgb = QColorSpace(QColorSpace.NamedColorSpace.SRgb)
        if cs.isValid() and cs != srgb:
            img.convertToColorSpace(srgb)
        return img, ""
    qt_err = reader.errorString()

    # Lazy-import Pillow to keep cold startup fast
    try:
        from PIL import Image, ImageOps

        Image.MAX_IMAGE_PIXELS = MAX_IMAGE_PIXELS
        with Image.open(path) as pil_img:
            pil_img = ImageOps.exif_transpose(pil_img)
            if icc := pil_img.info.get("icc_profile"):
                try:
                    import io

                    from PIL import ImageCms

                    src_prof = ImageCms.ImageCmsProfile(io.BytesIO(icc))
                    dst_prof = ImageCms.createProfile("sRGB")
                    mode = "RGBA" if pil_img.mode in ("RGBA", "LA", "PA") else "RGB"
                    pil_img = ImageCms.profileToProfile(
                        pil_img, src_prof, dst_prof, outputMode=mode
                    )
                except Exception:
                    pass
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
            return qimg.copy(), ""
    except Exception as exc:
        pil_err = str(exc)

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
                    return qimg, ""
        except Exception as exc:
            return QImage(), f"Decode failed ({path.name}): {exc}"

    return QImage(), f"Cannot decode {path.name}: {qt_err or pil_err}"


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
    full, _ = load_qimage_fast(path)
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
    """Extract EXIF and image format details safely."""
    try:
        size_str = format_bytes(path.stat().st_size)
    except OSError:
        size_str = "-"

    meta = MediaMetadata(
        name=path.name,
        path=str(path),
        size_str=size_str,
        kind="Image",
    )

    if path.suffix.lower() in (".svg", ".svgz"):
        from PySide6.QtSvg import QSvgRenderer

        renderer = QSvgRenderer(str(path))
        if renderer.isValid():
            sz = renderer.defaultSize()
            meta.dimensions = f"{sz.width()} x {sz.height()}"
        meta.details["Format"] = "SVG (Vector)"
        return meta

    try:
        from PIL import ExifTags, Image

        Image.MAX_IMAGE_PIXELS = MAX_IMAGE_PIXELS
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
                    if tag_name not in wanted:
                        continue
                    label = wanted[tag_name]
                    try:
                        if tag_name == "ExposureTime":
                            fval = float(val)
                            if 0 < fval < 1:
                                meta.details[label] = f"1/{round(1 / fval)} s"
                            else:
                                meta.details[label] = f"{fval:g} s"
                        elif tag_name == "FNumber":
                            meta.details[label] = f"f/{float(val):.1f}"
                        elif tag_name == "FocalLength":
                            meta.details[label] = f"{float(val):.0f} mm"
                        else:
                            meta.details[label] = str(val)
                    except (TypeError, ValueError, ZeroDivisionError):
                        meta.details[label] = str(val)
        return meta
    except Exception:
        pass

    qimg, _ = load_qimage_fast(path)
    if not qimg.isNull():
        meta.dimensions = f"{qimg.width()} x {qimg.height()}"
        meta.details["Format"] = path.suffix.upper().lstrip(".")
    return meta


class _WorkerSignals(QObject):
    image_ready = Signal(str, QImage, str)
    thumb_ready = Signal(str, QImage)
    scan_ready = Signal(int, list, int)
    meta_ready = Signal(str, object)


class _ScanTask(QRunnable):
    def __init__(self, gen: int, target: Path, signals: _WorkerSignals):
        super().__init__()
        self.gen = gen
        self.target = target
        self.signals = signals

    def run(self) -> None:
        files, idx = scan_media_folder(self.target)
        try:
            self.signals.scan_ready.emit(self.gen, files, idx)
        except RuntimeError:
            pass


class _ImageTask(QRunnable):
    def __init__(self, path: Path, signals: _WorkerSignals):
        super().__init__()
        self.path = path
        self.signals = signals

    def run(self) -> None:
        img, err = load_qimage_fast(self.path)
        try:
            self.signals.image_ready.emit(str(self.path), img, err)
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


class _MetaTask(QRunnable):
    def __init__(self, path: Path, signals: _WorkerSignals):
        super().__init__()
        self.path = path
        self.signals = signals

    def run(self) -> None:
        meta = extract_metadata(self.path)
        try:
            self.signals.meta_ready.emit(str(self.path), meta)
        except RuntimeError:
            pass


class MediaCache(QObject):
    """Picasa-style byte-bounded LRU cache + async folder scanner and prefetcher."""

    image_loaded = Signal(str, QPixmap)
    image_failed = Signal(str, str)
    thumb_loaded = Signal(str, QPixmap)
    folder_scanned = Signal(int, list, int)
    metadata_loaded = Signal(str, object)

    def __init__(
        self,
        max_image_bytes: int = 256 * 1024 * 1024,
        max_thumb_bytes: int = 64 * 1024 * 1024,
    ):
        super().__init__()
        self._images: OrderedDict[str, tuple[QPixmap, int]] = OrderedDict()
        self._thumbs: OrderedDict[str, tuple[QPixmap, int]] = OrderedDict()
        self._image_bytes = 0
        self._thumb_bytes = 0
        self._max_image_bytes = max_image_bytes
        self._max_thumb_bytes = max_thumb_bytes
        self._pending_images: set[str] = set()
        self._pending_thumbs: set[str] = set()
        self._invalidated: set[str] = set()
        self._scan_gen = 0
        self._pool = QThreadPool(self)
        self._pool.setMaxThreadCount(4)
        self._signals = _WorkerSignals()
        self._signals.image_ready.connect(self._on_image_ready)
        self._signals.thumb_ready.connect(self._on_thumb_ready)
        self._signals.scan_ready.connect(self.folder_scanned)
        self._signals.meta_ready.connect(self.metadata_loaded)

    def scan_folder_async(self, target: Path) -> int:
        self._scan_gen += 1
        self._pool.start(_ScanTask(self._scan_gen, target, self._signals), priority=3)
        return self._scan_gen

    def request_metadata(self, path: Path) -> None:
        self._pool.start(_MetaTask(path, self._signals), priority=1)

    def get_image(self, path: Path) -> QPixmap | None:
        key = str(path)
        self._invalidated.discard(key)
        if key in self._images:
            self._images.move_to_end(key)
            return self._images[key][0]
        if key not in self._pending_images:
            self._pending_images.add(key)
            self._pool.start(_ImageTask(path, self._signals), priority=2)
        return None

    def prefetch(self, paths: list[Path]) -> None:
        for p in paths:
            key = str(p)
            self._invalidated.discard(key)
            if key not in self._images and key not in self._pending_images:
                self._pending_images.add(key)
                self._pool.start(_ImageTask(p, self._signals), priority=0)

    def get_thumb(self, path: Path, size: QSize = QSize(96, 68)) -> QPixmap | None:
        key = str(path)
        self._invalidated.discard(key)
        if key in self._thumbs:
            self._thumbs.move_to_end(key)
            return self._thumbs[key][0]
        if key not in self._pending_thumbs:
            self._pending_thumbs.add(key)
            self._pool.start(_ThumbTask(path, size, self._signals), priority=-1)
        return None

    def invalidate(self, path: Path) -> None:
        key = str(path)
        self._invalidated.add(key)
        if item := self._images.pop(key, None):
            self._image_bytes -= item[1]
        if item := self._thumbs.pop(key, None):
            self._thumb_bytes -= item[1]

    def shutdown(self) -> None:
        self._pool.clear()
        self._pool.waitForDone(2000)

    @staticmethod
    def _pixmap_bytes(pm: QPixmap) -> int:
        return max(1, pm.width() * pm.height() * 4)

    def _on_image_ready(self, key: str, img: QImage, err: str) -> None:
        self._pending_images.discard(key)
        if key in self._invalidated:
            return
        if img.isNull():
            self.image_failed.emit(key, err or f"Failed to load {Path(key).name}")
            return
        pm = QPixmap.fromImage(img)
        b = self._pixmap_bytes(pm)
        self._images[key] = (pm, b)
        self._image_bytes += b
        self._images.move_to_end(key)
        while self._image_bytes > self._max_image_bytes and len(self._images) > 1:
            _, (_, evicted_b) = self._images.popitem(last=False)
            self._image_bytes -= evicted_b
        self.image_loaded.emit(key, pm)

    def _on_thumb_ready(self, key: str, img: QImage) -> None:
        self._pending_thumbs.discard(key)
        if key in self._invalidated or img.isNull():
            return
        pm = QPixmap.fromImage(img)
        b = self._pixmap_bytes(pm)
        self._thumbs[key] = (pm, b)
        self._thumb_bytes += b
        self._thumbs.move_to_end(key)
        while self._thumb_bytes > self._max_thumb_bytes and len(self._thumbs) > 1:
            _, (_, evicted_b) = self._thumbs.popitem(last=False)
            self._thumb_bytes -= evicted_b
        self.thumb_loaded.emit(key, pm)
