# Lumiere Viewer

Open-source, ultra-fast image & video viewer combining **Picasa Photo Viewer**'s instant preloading, zoom minimap, and filmstrip UX with **Telegram Desktop**'s dark overlay, floating HUD, and video playback controls — powered by **Qt6 (PySide6)**, **Pillow**, and **FFmpeg**.

## Features
- **Instant Image Switching**: Background `QThreadPool` prefetcher + LRU cache (`-1`, `+1`, `+2` neighbors).
- **Smooth Zoom & Picasa Minimap**: Wheel zoom-to-cursor, double-click `Fit <-> 1:1`, drag-to-pan, and a corner minimap viewport when zoomed in.
- **Transformations**: Rotate (`[` / `]`), Flip Horizontal (`H`), Animated GIF/WebP playback.
- **Video Playback + FFmpeg**: Hardware-accelerated Qt6 `QMediaPlayer` with speed control (`0.5x`–`2x`), frame-step (`,` / `.`), Picture-in-Picture (`P`), lossless PNG frame export (`Ctrl+S` via `ffmpeg`), and automatic `ffmpeg` remux fallback for exotic containers.
- **Bottom Filmstrip**: Async thumbnail strip for both images and videos (`ffmpeg` frame extraction).
- **EXIF & FFprobe Info Drawer (`I`)**: Camera, lens, exposure, ISO, or video codec, FPS, bitrate, audio stream.
- **Windows Integration**: Move to Recycle Bin (`Del`), Copy to Clipboard (`Ctrl+C`), Reveal in Explorer (`Ctrl+E`), Drag & Drop.

## Run
```bash
pip install -r requirements.txt
python -m lumiere "C:\path\to\photo_or_folder"
```
Or drag any image/video onto `run_viewer.bat`.
