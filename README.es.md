<p align="center">
  <img src="assets/banner.png" alt="Lumiere Viewer Banner" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> |
  <a href="README.ru.md">Русский</a> |
  <a href="README.zh-CN.md">中文</a> |
  <strong>Español</strong> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ja.md">日本語</a>
</p>

# Lumiere Viewer

**Lumiere Viewer** es un visor de imagenes nativo, ultrarrapido y sin bordes para **Windows, Linux y macOS**. Combina la experiencia clasica de Picasa Photo Viewer con una interfaz HUD vectorial **4x4 SSAA**, precarga instantanea de carpetas, minimapa de zoom y configuracion como visor predeterminado.

<p align="center">
  <img src="assets/screenshot.png" alt="Captura de Lumiere Viewer" width="90%" />
</p>

## Caracteristicas

- **HUD de cristal 4x SSAA**: capsula supereliptica e iconos vectoriales suavizados en GPU.
- **Navegacion instantanea**: precarga multihilo, cache LRU y ordenacion natural de archivos.
- **Lienzo interactivo**: zoom al cursor, doble clic Ajustar <-> 1:1, arrastre libre, minimapa, comparacion (`C`) y recorte (`X`).
- **Edicion no destructiva**: rotacion (`[`/`]`), volteo (`H`) y favoritos (`B`) en `.lumiere.json`.
- **Papelera segura**: envio nativo a la papelera (`Del`) en Windows, Linux y macOS.
- **6 idiomas**: deteccion automatica y selector rapido en Info y ajustes (`I`).

## Instalacion y visor predeterminado

Descarga la ultima version en [GitHub Releases](https://github.com/MakeHorizont/lumiere-viewer/releases):

- **Windows**: ejecuta `lumiere-viewer-windows-x86_64-setup.exe` o usa `install.bat` del archivo `.zip`. Pulsa `I` -> **Visor predeterminado**.
- **Linux**: instala el paquete `.deb` o ejecuta `./install.sh --default` desde `.tar.gz`.
- **macOS**: copia `Lumiere Viewer.app` a `/Applications` y configuralo en "Obtener informacion -> Abrir con -> Cambiar todo".
