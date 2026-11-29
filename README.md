# Lumiere Viewer

Open-source, ultra-fast frameless image viewer combining **Picasa Photo Viewer**'s center-stage translucent overlay, instant preloading, free image dragging, zoom minimap, and filmstrip with **Telegram Desktop**'s dark glass aesthetics.

## Supported Formats
- **Standard & Web**: JPG/JPEG/JFIF, PNG/APNG, WebP (static & animated), GIF, AVIF, HEIC/HEIF, JXL, SVG/SVGZ
- **Desktop & Pro**: BMP, ICO/CUR, TIFF, TGA, PSD, DDS, PCX, PPM/PGM/PBM, XBM/XPM
- **Camera RAW** (via `ffmpeg` fallback): DNG, CR2, CR3, NEF, ARW, ORF, RW2, RAF

## Hotkeys
- `Left` / `Right`, `A` / `D`, `Ф` / `В`, `PgUp` / `PgDown`, `Space` — Previous / Next image
- `Wheel` — Zoom to cursor; `Double-Click` — Fit <-> 1:1; `Drag` — Move image freely on screen
- `[` / `]` — Rotate Left / Right; `H` — Flip Horizontal
- `S` — Slideshow; `I` — EXIF Info Drawer; `T` — Toggle Filmstrip; `F` / `F11` — Fullscreen
- `Ctrl+C` — Copy Image; `Ctrl+E` — Reveal in Explorer; `Del` — Move to Recycle Bin; `Esc` / Click outside — Close

## Run
```bash
pip install -r requirements.txt
python -m lumiere "C:\path\to\photo_or_folder"
```
Or drag any image onto `run_viewer.bat`.
