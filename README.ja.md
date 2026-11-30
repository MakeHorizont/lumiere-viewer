<p align="center">
  <img src="assets/banner.png" alt="Lumiere Viewer Banner" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-CN.md">中文</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <strong>日本語</strong>
</p>

# Lumiere Viewer

**Lumiere Viewer** は **Windows・Linux・macOS** 向けの高速・軽量・フレームレスなネイティブ画像ビューアです。Picasa Photo Viewer の半透明カプセル UI を **4x4 SSAA ベクター HUD** で再現し、フォルダの先読み、ズームミニマップ、既定のビューア設定を備えています。

<p align="center">
  <img src="assets/screenshot.png" alt="Lumiere Viewer スクリーンショット" width="90%" />
</p>

## 主な特徴

- **4x SSAA ガラス HUD**: スーパー楕円カプセルとベクターアイコンを GPU テクスチャとして滑らかに描画。
- **高速ナビゲーション**: マルチスレッド先読み、LRU キャッシュ、自然順ソート。
- **快適な操作**: カーソル位置ズーム、ダブルクリックで全体表示 <-> 1:1、自由ドラッグ、比較 (`C`)、切り抜き (`X`)。
- **非破壊編集**: 回転 (`[`/`]`)、左右反転 (`H`)、お気に入り (`B`) を `.lumiere.json` に保存。
- **安全なゴミ箱移動**: Windows / Linux / macOS のゴミ箱 (`Del`) にネイティブ対応。
- **6言語対応**: OS 言語の自動検出と設定パネル (`I`) での即時切り替え。

## インストールと既定のビューア設定

[GitHub Releases](https://github.com/MakeHorizont/lumiere-viewer/releases) からダウンロードできます:

- **Windows**: `lumiere-viewer-windows-x86_64-setup.exe` を実行するか、`.zip` 内の `install.bat` を実行してください。アプリ内で `I` -> **既定のビューアに設定** を押します。
- **Linux**: `.deb` をインストールするか、`.tar.gz` を展開して `./install.sh --default` を実行してください。
- **macOS**: `Lumiere Viewer.app` を `/Applications` にコピーし、「情報を見る」から「このアプリケーションで開く -> すべてを変更」を設定してください。
