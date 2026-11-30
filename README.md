<p align="center">
  <img src="assets/banner.png" alt="Lumiere Viewer Banner" width="100%" />
</p>

<p align="center">
  <strong>English</strong> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-CN.md">中文</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ja.md">日本語</a>
</p>

<p align="center">
  <a href="https://github.com/MakeHorizont/lumiere-viewer/releases"><img src="https://img.shields.io/github/v/release/MakeHorizont/lumiere-viewer?style=flat-square&color=3b82f6" alt="Release" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-1e293b?style=flat-square" alt="Platforms" />
  <img src="https://img.shields.io/badge/rust-native%20%2B%204x%20SSAA-0f172a?style=flat-square" alt="Rust Native" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-10b981?style=flat-square" alt="MIT License" /></a>
</p>

# Lumiere Viewer

**Lumiere Viewer** is an ultra-fast, lightweight, frameless native photo viewer for **Windows, Linux, and macOS**. It brings back the beloved center-stage translucent Picasa Photo Viewer experience with crisp **4x4 SSAA vector HUD**, instant folder preloading, zoom minimap, non-destructive sidecar edits, and one-click default image viewer setup.

<p align="center">
  <img src="assets/screenshot.png" alt="Lumiere Viewer Live Screenshot" width="90%" />
</p>

## Highlights

- **Crisp 4x SSAA Glass HUD**: Supersampled superellipse capsule and vector icons (`HudAtlas`) baked into GPU textures.
- **Zero-Lag Navigation**: Background multi-threaded preloading with byte-budget LRU cache and natural filename sorting.
- **Interactive Canvas**: Smooth zoom to cursor, double-click Fit <-> 1:1, free drag, zoom minimap, live side-by-side Compare (`C`), and interactive Crop (`X`).
- **Non-Destructive Edits**: Rotate (`[`/`]`), Flip (`H`), and Star (`B`) saved to per-folder `.lumiere.json` sidecar files without touching originals.
- **Safe Trash**: Cross-platform Recycle Bin / Trash integration (`Del`) on Windows, Linux, and macOS.
- **6 UI Languages**: Auto-detects system locale with instant switching (`EN`, `RU`, `中文`, `ES`, `DE`, `JA`) in Info & Settings (`I`).

## Supported Formats

`JPG / JPEG / JFIF` · `PNG / APNG` · `WebP` · `GIF` · `BMP` · `ICO` · `TIFF` · `TGA` · `PNM`

## Installation & Set as Default Viewer

Download the latest build from [GitHub Releases](https://github.com/MakeHorizont/lumiere-viewer/releases):

- **Windows**:
  - Run `lumiere-viewer-windows-x86_64-setup.exe` (installer with Start Menu shortcut & file associations), **or**
  - Extract `lumiere-viewer-windows-x86_64.zip` and run `install.bat`.
  - To make it your default viewer: open Info (`I`) -> **Set as Default Viewer** (or run `lumiere-native.exe --set-default`) and pick **Lumiere Viewer** in Windows Default Apps.
- **Linux**:
  - Install the `.deb` (`sudo dpkg -i lumiere-viewer-linux-amd64.deb`), **or** extract `.tar.gz` and run `./install.sh --default`.
  - CLI: `lumiere-viewer --set-default` registers MIME types via `xdg-mime`.
- **macOS**:
  - Extract `Lumiere Viewer.app` into `/Applications`.
  - Right-click any image -> **Get Info** -> **Open With** -> **Lumiere Viewer** -> **Change All**.

## Hotkeys

| Key | Action |
|---|---|
| `Left` / `Right`, `A` / `D`, `Space` | Previous / Next image |
| `Mouse Wheel` | Zoom to cursor |
| `Double-Click` / `1` | Toggle Fit <-> 1:1 |
| `Drag` | Pan image freely |
| `[` / `]` / `H` | Rotate Left / Right / Flip Horizontal |
| `B` / `C` / `X` | Star / Compare / Crop |
| `S` / `T` / `I` | Slideshow / Toggle Filmstrip / Info & Settings |
| `Ctrl+O` / `Ctrl+E` | Open file / Reveal in file manager |
| `Del` / `Esc` | Move to Trash / Close |

## Build from Source

```bash
git clone https://github.com/MakeHorizont/lumiere-viewer.git
cd lumiere-viewer
cargo build --release --manifest-path native/Cargo.toml
```
