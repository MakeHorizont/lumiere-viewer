<p align="center">
  <img src="assets/banner.png" alt="Lumiere Viewer Banner" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.ru.md">Русский</a> |
  <strong>中文</strong> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ja.md">日本語</a>
</p>

# Lumiere Viewer

**Lumiere Viewer** 是一款适用于 **Windows、Linux 和 macOS** 的极速无边框原生看图软件。它融合了经典 Picasa 的悬浮半透明控制胶囊、**4x4 SSAA 抗锯齿矢量 HUD**、即时文件夹预加载、缩放小地图以及一键设为默认看图软件功能。

<p align="center">
  <img src="assets/screenshot.png" alt="Lumiere Viewer 截图" width="90%" />
</p>

## 核心特性

- **4x SSAA 玻璃质感 HUD**：超椭圆胶囊与矢量图标通过 4x4 超采样烘焙为 GPU 纹理，边缘清晰锐利。
- **零延迟浏览**：多线程后台预加载、内存预算 LRU 缓存与自然文件名排序。
- **流畅画布交互**：鼠标位置缩放、双击切换 `适应窗口 <-> 1:1`、自由拖拽、小地图、对比模式 (`C`) 与裁剪 (`X`)。
- **无损编辑记录**：旋转 (`[`/`]`)、水平翻转 (`H`)、星标 (`B`) 写入目录级 `.lumiere.json`，不修改原图。
- **安全回收站**：支持 Windows、Linux、macOS 原生移至回收站 (`Del`)。
- **多语言界面**：自动识别系统语言，可在信息面板 (`I`) 一键切换 `EN / RU / 中文 / ES / DE / JA`。

## 安装与设为默认看图软件

从 [GitHub Releases](https://github.com/MakeHorizont/lumiere-viewer/releases) 下载：

- **Windows**：运行 `lumiere-viewer-windows-x86_64-setup.exe` 安装程序，或解压 `.zip` 后运行 `install.bat`。在软件内按 `I` 点击 **设为默认看图软件** 即可在系统设置中完成绑定。
- **Linux**：安装 `.deb` 包或解压 `.tar.gz` 后执行 `./install.sh --default`。
- **macOS**：将 `Lumiere Viewer.app` 拖入 `/Applications`，在文件“显示简介”中选择默认打开方式并点击“全部更改”。
