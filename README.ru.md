<p align="center">
  <img src="assets/banner.png" alt="Lumiere Viewer Banner" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> |
  <strong>Русский</strong> |
  <a href="README.zh-CN.md">中文</a> |
  <a href="README.es.md">Español</a> |
  <a href="README.de.md">Deutsch</a> |
  <a href="README.ja.md">日本語</a>
</p>

# Lumiere Viewer

**Lumiere Viewer** - быстрый, легкий, безрамочный нативный просмотрщик изображений для **Windows, Linux и macOS**. Объединяет полупрозрачную капсулу управления в духе Picasa Photo Viewer, четкий векторный HUD с **4x4 SSAA сглаживанием**, мгновенную предзагрузку папки, миникарту зума и настройку основным просмотрщиком в один клик.

<p align="center">
  <img src="assets/screenshot.png" alt="Скриншот Lumiere Viewer" width="90%" />
</p>

## Возможности

- **Четкий стеклянный HUD (4x SSAA)**: суперэллиптическая капсула и векторные иконки (`HudAtlas`) запекаются в GPU-текстуры без пиксельности.
- **Мгновенная навигация**: многопоточная предзагрузка папки с LRU-кэшем по памяти и естественной сортировкой имен.
- **Удобный холст**: зум к курсору, двойной клик `Вписать <-> 1:1`, свободное перетаскивание, миникарта, режим сравнения (`C`) и обрезки (`X`).
- **Неразрушающее редактирование**: поворот (`[`/`]`), отражение (`H`) и избранное (`B`) сохраняются в `.lumiere.json` рядом с фото.
- **Безопасная корзина**: нативное удаление в Корзину (`Del`) на Windows, Linux и macOS.
- **6 языков интерфейса**: автоопределение языка ОС и быстрое переключение (`EN`, `RU`, `中文`, `ES`, `DE`, `JA`) в окне настроек (`I`).

## Установка и выбор основным просмотрщиком

Скачайте сборку со страницы [GitHub Releases](https://github.com/MakeHorizont/lumiere-viewer/releases):

- **Windows**:
  - Запустите установщик `lumiere-viewer-windows-x86_64-setup.exe`, **или** распакуйте `.zip` и запустите `install.bat`.
  - Нажмите `I` -> **Сделать основным** (или `lumiere-native.exe --set-default`) и выберите **Lumiere Viewer** в параметрах Windows.
- **Linux**:
  - Установите `.deb` (`sudo dpkg -i lumiere-viewer-linux-amd64.deb`) **или** распакуйте `.tar.gz` и выполните `./install.sh --default`.
- **macOS**:
  - Перенесите `Lumiere Viewer.app` в `/Applications`. В Finder: **Свойства** изображения -> **Открывать в программе** -> **Lumiere Viewer** -> **Изменить все**.

## Горячие клавиши

| Клавиша | Действие |
|---|---|
| `Влево` / `Вправо`, `A` / `D`, `Ф` / `В`, `Пробел` | Предыдущее / Следующее фото |
| `Колесо мыши` | Масштаб к курсору |
| `Двойной клик` / `1` | Переключить `Вписать <-> 1:1` |
| `[` / `]` / `H` | Поворот влево / вправо / отразить |
| `B` / `C` / `X` | Избранное / Сравнение / Обрезка |
| `S` / `T` / `I` | Слайд-шоу / Лента миниатюр / Сведения и настройки |
| `Ctrl+O` / `Ctrl+E` | Открыть файл / Показать в проводнике |
| `Del` / `Esc` | Удалить в корзину / Закрыть |

## Сборка из исходников

```bash
git clone https://github.com/MakeHorizont/lumiere-viewer.git
cd lumiere-viewer
cargo build --release --manifest-path native/Cargo.toml
```
