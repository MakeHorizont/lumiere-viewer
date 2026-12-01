#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hud;
mod i18n;
mod ipc;
mod loader;
mod platform;
mod sidecar;

use eframe::egui::{
    self, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use hud::{draw_superellipse_panel, picasa_button, HudAtlas, IconKind};
use loader::{scan_folder, AsyncLoader};
use sidecar::{FolderStateStore, ImageState};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum CropDrag {
    None,
    New,
    Move,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

fn hit_test_crop_handle(rect: Rect, pos: Pos2) -> CropDrag {
    if !rect.is_positive() {
        return CropDrag::New;
    }
    let r = 10.0;
    let near_l = (pos.x - rect.left()).abs() <= r;
    let near_r = (pos.x - rect.right()).abs() <= r;
    let near_t = (pos.y - rect.top()).abs() <= r;
    let near_b = (pos.y - rect.bottom()).abs() <= r;
    let in_x = pos.x >= rect.left() - r && pos.x <= rect.right() + r;
    let in_y = pos.y >= rect.top() - r && pos.y <= rect.bottom() + r;

    if near_l && near_t { return CropDrag::TopLeft; }
    if near_r && near_t { return CropDrag::TopRight; }
    if near_l && near_b { return CropDrag::BottomLeft; }
    if near_r && near_b { return CropDrag::BottomRight; }
    if near_l && in_y { return CropDrag::Left; }
    if near_r && in_y { return CropDrag::Right; }
    if near_t && in_x { return CropDrag::Top; }
    if near_b && in_x { return CropDrag::Bottom; }
    if rect.contains(pos) { return CropDrag::Move; }
    CropDrag::New
}

fn crop_cursor_for_drag(drag: CropDrag, grabbing: bool) -> egui::CursorIcon {
    match drag {
        CropDrag::TopLeft | CropDrag::BottomRight => egui::CursorIcon::ResizeNwSe,
        CropDrag::TopRight | CropDrag::BottomLeft => egui::CursorIcon::ResizeNeSw,
        CropDrag::Left | CropDrag::Right => egui::CursorIcon::ResizeHorizontal,
        CropDrag::Top | CropDrag::Bottom => egui::CursorIcon::ResizeVertical,
        CropDrag::Move => if grabbing { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab },
        CropDrag::New | CropDrag::None => egui::CursorIcon::Crosshair,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColorFormat {
    Hex,
    Rgb,
    Hsl,
}

impl ColorFormat {
    fn label(self) -> &'static str {
        match self {
            ColorFormat::Hex => "HEX",
            ColorFormat::Rgb => "RGB",
            ColorFormat::Hsl => "HSL",
        }
    }
}

fn format_color(r: u8, g: u8, b: u8, fmt: ColorFormat) -> String {
    match fmt {
        ColorFormat::Hex => format!("#{:02X}{:02X}{:02X}", r, g, b),
        ColorFormat::Rgb => format!("rgb({}, {}, {})", r, g, b),
        ColorFormat::Hsl => {
            let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
            let max = rf.max(gf).max(bf);
            let min = rf.min(gf).min(bf);
            let l = (max + min) * 0.5;
            let d = max - min;
            let (h, s) = if d < 1e-5 {
                (0.0, 0.0)
            } else {
                let s = d / (1.0 - (2.0 * l - 1.0).abs());
                let mut h = if (max - rf).abs() < 1e-5 {
                    (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
                } else if (max - gf).abs() < 1e-5 {
                    (bf - rf) / d + 2.0
                } else {
                    (rf - gf) / d + 4.0
                };
                h /= 6.0;
                (h * 360.0, s * 100.0)
            };
            format!("hsl({:.0}, {:.0}%, {:.0}%)", h, s, l * 100.0)
        }
    }
}

struct LumiereNativeApp {
    all_files: Vec<PathBuf>,
    files: Vec<PathBuf>,
    starred_only: bool,
    index: usize,
    loader: AsyncLoader,
    store: FolderStateStore,
    current_raw: Option<egui::ColorImage>,
    current_tex: Option<TextureHandle>,
    current_size: [usize; 2],
    current_exif: loader::ExifInfo,
    eyedropper_mode: bool,
    eyedropper_fmt: ColorFormat,
    star_menu_open: bool,
    star_menu_hover_ts: Instant,
    star_btn_rect: Rect,
    compare_tex: Option<TextureHandle>,
    compare_size: [usize; 2],
    compare_active: bool,
    compare_pan: Vec2,
    compare_zoom: f32,
    dragging_compare: bool,
    thumb_texs: HashMap<PathBuf, TextureHandle>,
    state: ImageState,
    fit_mode: bool,
    zoom: f32,
    pan: Vec2,
    dragging_photo: bool,
    dragging_minimap: bool,
    mini_rect: Rect,
    mini_scale: f32,
    crop_mode: bool,
    crop_drag: CropDrag,
    crop_start: Pos2,
    crop_orig_rect: Rect,
    crop_rect: Rect,
    slideshow: bool,
    last_slide: Instant,
    hud_alpha: f32,
    last_hud_activity: Instant,
    show_info: bool,
    show_filmstrip: bool,
    atlas: Option<HudAtlas>,
    error_msg: Option<String>,
    toast: Option<(String, Instant)>,
    screenshot_out: Option<PathBuf>,
    frames_rendered: u32,
    screenshot_done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    lang: i18n::Lang,
    ipc_rx: Option<std::sync::mpsc::Receiver<Option<PathBuf>>>,
}

impl LumiereNativeApp {
    fn new(initial: Option<PathBuf>, screenshot_out: Option<PathBuf>) -> Self {
        let mut app = Self {
            all_files: Vec::new(),
            files: Vec::new(),
            starred_only: false,
            index: 0,
            loader: AsyncLoader::new(256 * 1024 * 1024),
            store: FolderStateStore::new(),
            current_raw: None,
            current_tex: None,
            current_size: [0, 0],
            current_exif: loader::ExifInfo::default(),
            eyedropper_mode: false,
            eyedropper_fmt: ColorFormat::Hex,
            star_menu_open: false,
            star_menu_hover_ts: Instant::now(),
            star_btn_rect: Rect::NOTHING,
            compare_tex: None,
            compare_size: [0, 0],
            compare_active: false,
            compare_pan: Vec2::ZERO,
            compare_zoom: 1.0,
            dragging_compare: false,
            thumb_texs: HashMap::new(),
            state: ImageState::default(),
            fit_mode: true,
            zoom: 1.0,
            pan: Vec2::ZERO,
            dragging_photo: false,
            dragging_minimap: false,
            mini_rect: Rect::NOTHING,
            mini_scale: 1.0,
            crop_mode: false,
            crop_drag: CropDrag::None,
            crop_start: Pos2::ZERO,
            crop_orig_rect: Rect::NOTHING,
            crop_rect: Rect::NOTHING,
            slideshow: false,
            last_slide: Instant::now(),
            hud_alpha: 1.0,
            last_hud_activity: Instant::now(),
            show_info: false,
            show_filmstrip: true,
            atlas: None,
            error_msg: None,
            toast: None,
            screenshot_out,
            frames_rendered: 0,
            screenshot_done: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            lang: i18n::load_lang(),
            ipc_rx: None,
        };
        if let Some(p) = initial {
            app.open_path(&p);
        }
        if app.screenshot_out.is_none() && i18n::take_first_run_default_flag() {
            if let Ok(msg) = platform::set_as_default_viewer() {
                app.show_toast(msg);
            }
        }
        app
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn open_path(&mut self, path: &Path) {
        let (files, idx) = scan_folder(path);
        self.all_files = files.clone();
        self.starred_only = false;
        self.files = files;
        self.thumb_texs.clear();
        if self.files.is_empty() {
            self.index = 0;
            self.current_raw = None;
            self.current_tex = None;
            self.error_msg = Some("No supported images found".to_string());
            return;
        }
        self.go_to(idx);
    }

    fn go_to(&mut self, idx: usize) {
        if self.files.is_empty() {
            return;
        }
        self.index = idx % self.files.len();
        let path = self.files[self.index].clone();
        self.state = self.store.get(&path);
        self.current_exif = loader::read_exif(&path);
        self.eyedropper_mode = false;
        self.fit_mode = true;
        self.pan = Vec2::ZERO;
        self.crop_mode = false;
        self.crop_rect = Rect::NOTHING;
        self.error_msg = None;
        self.last_hud_activity = Instant::now();

        if let Some(img) = self.loader.get_cached(&path) {
            self.current_size = img.size;
            self.current_raw = Some(img);
            self.current_tex = None;
        } else {
            self.current_size = [0, 0];
            self.current_raw = None;
            self.current_tex = None;
            self.loader.request(path, false);
        }

        if self.files.len() > 1 {
            for d in [-1isize, 1, 2] {
                let ni = (self.index as isize + d).rem_euclid(self.files.len() as isize) as usize;
                let np = &self.files[ni];
                if self.loader.get_cached(np).is_none() {
                    self.loader.request(np.clone(), false);
                }
            }
        }
    }

    fn rebuild_adjusted_texture(&mut self, ctx: &egui::Context) {
        if let Some(raw) = &self.current_raw {
            self.current_tex = Some(ctx.load_texture("current_photo", raw.clone(), TextureOptions::LINEAR));
        }
    }

    fn rebuild_file_filter(&mut self, keep: Option<PathBuf>) {
        if self.starred_only {
            self.files = self
                .all_files
                .iter()
                .filter(|p| self.store.get(p).starred)
                .cloned()
                .collect();
        } else {
            self.files = self.all_files.clone();
        }
        if self.files.is_empty() {
            self.index = 0;
            self.current_raw = None;
            self.current_tex = None;
            self.current_size = [0, 0];
            return;
        }
        let next_idx = keep
            .and_then(|kp| self.files.iter().position(|p| p == &kp))
            .unwrap_or(0);
        self.go_to(next_idx);
    }

    fn export_starred_to_folder(&mut self) {
        let starred: Vec<PathBuf> = self
            .all_files
            .iter()
            .filter(|p| self.store.get(p).starred)
            .cloned()
            .collect();
        if starred.is_empty() {
            self.show_toast("No starred images");
            return;
        }
        if let Some(dest) = rfd::FileDialog::new().pick_folder() {
            let mut ok_count = 0usize;
            for src in &starred {
                if let Some(name) = src.file_name() {
                    if std::fs::copy(src, dest.join(name)).is_ok() {
                        ok_count += 1;
                    }
                }
            }
            self.show_toast(format!("Exported {} / {} starred", ok_count, starred.len()));
        }
    }

    fn copy_current_to_clipboard(&mut self) {
        let Some(raw) = &self.current_raw else {
            return;
        };
        let bytes = raw.as_raw();
        let Ok(mut cb) = arboard::Clipboard::new() else {
            self.show_toast("Clipboard unavailable");
            return;
        };
        let img_data = arboard::ImageData {
            width: raw.size[0],
            height: raw.size[1],
            bytes: std::borrow::Cow::Borrowed(bytes),
        };
        match cb.set_image(img_data) {
            Ok(_) => self.show_toast("Copied image to clipboard"),
            Err(e) => self.show_toast(format!("Copy error: {}", e)),
        }
    }

    fn transformed_size(&self) -> Vec2 {
        let (w, h) = (self.current_size[0] as f32, self.current_size[1] as f32);
        if self.state.rotation % 180 != 0 {
            Vec2::new(h, w)
        } else {
            Vec2::new(w, h)
        }
    }

    fn compute_fit_zoom(&self, viewport: Rect) -> f32 {
        let ts = self.transformed_size();
        if ts.x <= 0.0 || ts.y <= 0.0 {
            return 1.0;
        }
        let aw = (viewport.width() - 24.0).max(1.0);
        let ah = (viewport.height() - 24.0).max(1.0);
        (aw / ts.x).min(ah / ts.y).min(1.0)
    }

    fn apply_crop(&mut self, img_rect: Rect) {
        let Some(src_path) = self.files.get(self.index).cloned() else {
            self.crop_mode = false;
            return;
        };
        let sel = self.crop_rect.intersect(img_rect);
        if !sel.is_positive() || sel.width() < 4.0 || sel.height() < 4.0 {
            self.crop_mode = false;
            return;
        }
        let Ok(reader) = image::ImageReader::open(&src_path) else {
            self.show_toast("Crop failed to open source");
            self.crop_mode = false;
            return;
        };
        let Ok(reader) = reader.with_guessed_format() else {
            self.crop_mode = false;
            return;
        };
        let Ok(mut dyn_img) = reader.decode() else {
            self.show_toast("Crop failed to decode source");
            self.crop_mode = false;
            return;
        };
        if self.state.flip_h {
            dyn_img = dyn_img.fliph();
        }
        match self.state.rotation.rem_euclid(360) {
            90 => dyn_img = dyn_img.rotate90(),
            180 => dyn_img = dyn_img.rotate180(),
            270 => dyn_img = dyn_img.rotate270(),
            _ => {}
        }
        let x = ((sel.left() - img_rect.left()) / self.zoom).round().max(0.0) as u32;
        let y = ((sel.top() - img_rect.top()) / self.zoom).round().max(0.0) as u32;
        let w = (sel.width() / self.zoom).round().max(1.0) as u32;
        let h = (sel.height() / self.zoom).round().max(1.0) as u32;
        let x = x.min(dyn_img.width().saturating_sub(1));
        let y = y.min(dyn_img.height().saturating_sub(1));
        let w = w.min(dyn_img.width().saturating_sub(x)).max(1);
        let h = h.min(dyn_img.height().saturating_sub(y)).max(1);

        let cropped = dyn_img.crop_imm(x, y, w, h);
        let stem = src_path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
        let ext = src_path.extension().and_then(|s| s.to_str()).unwrap_or("png");
        let out_ext = if ["png", "jpg", "jpeg", "webp", "bmp"].contains(&ext.to_ascii_lowercase().as_str()) {
            ext
        } else {
            "png"
        };
        let mut out_path = src_path.with_file_name(format!("{}_crop.{}", stem, out_ext));
        let mut c = 1;
        while out_path.exists() {
            out_path = src_path.with_file_name(format!("{}_crop_{}.{}", stem, c, out_ext));
            c += 1;
        }
        self.crop_mode = false;
        self.crop_rect = Rect::NOTHING;
        if cropped.save(&out_path).is_ok() {
            self.show_toast(format!(
                "Saved {}",
                out_path.file_name().and_then(|s| s.to_str()).unwrap_or("")
            ));
            self.open_path(&out_path);
        } else {
            self.show_toast("Failed to save cropped image");
        }
    }

    fn delete_current(&mut self) {
        if self.files.is_empty() {
            return;
        }
        let target = self.files[self.index].clone();
        if let Err(e) = platform::move_to_trash(&target) {
            self.show_toast(format!("Delete failed: {}", e));
            return;
        }
        self.files.remove(self.index);
        self.all_files.retain(|p| p != &target);
        self.loader.invalidate(&target);
        self.thumb_texs.remove(&target);
        self.show_toast(format!(
            "Deleted {}",
            target.file_name().and_then(|s| s.to_str()).unwrap_or("")
        ));
        if self.files.is_empty() {
            self.current_tex = None;
            self.current_size = [0, 0];
        } else {
            let next = self.index.min(self.files.len() - 1);
            self.go_to(next);
        }
    }

    fn poll_loader(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.loader.rx.try_recv() {
            self.loader.mark_done(&msg.path, msg.is_thumb);
            match msg.result {
                Ok(img) => {
                    if msg.is_thumb {
                        let tex = ctx.load_texture(
                            format!("thumb:{}", msg.path.display()),
                            img,
                            TextureOptions::LINEAR,
                        );
                        self.thumb_texs.insert(msg.path, tex);
                    } else {
                        let is_cur = self.files.get(self.index) == Some(&msg.path);
                        self.loader.insert_cache(msg.path.clone(), img.clone());
                        if is_cur {
                            self.current_size = img.size;
                            self.current_raw = Some(img);
                            self.rebuild_adjusted_texture(ctx);
                            self.error_msg = None;
                        }
                    }
                }
                Err(err) => {
                    if !msg.is_thumb && self.files.get(self.index) == Some(&msg.path) {
                        self.error_msg = Some(err);
                    }
                }
            }
        }
        if self.current_tex.is_none() && !self.files.is_empty() {
            let cur_path = self.files[self.index].clone();
            if let Some(img) = self.loader.get_cached(&cur_path) {
                self.current_size = img.size;
                self.current_tex = Some(ctx.load_texture("current_photo", img, TextureOptions::LINEAR));
            }
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context, img_rect: Rect) {
        let mut open_picker = false;
        let mut do_crop = false;
        let mut do_copy = false;
        let mut do_print = false;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = ev
                {
                    match key {
                        egui::Key::Escape => {
                            if self.eyedropper_mode {
                                self.eyedropper_mode = false;
                            } else if self.crop_mode {
                                self.crop_mode = false;
                                self.crop_rect = Rect::NOTHING;
                            } else if self.compare_active {
                                self.compare_active = false;
                                self.compare_tex = None;
                            } else {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        egui::Key::Enter if self.crop_mode => {
                            do_crop = true;
                        }
                        egui::Key::ArrowLeft | egui::Key::PageUp | egui::Key::A => {
                            if !self.files.is_empty() {
                                let prev = (self.index + self.files.len() - 1) % self.files.len();
                                self.go_to(prev);
                            }
                        }
                        egui::Key::ArrowRight
                        | egui::Key::PageDown
                        | egui::Key::D
                        | egui::Key::Space => {
                            if !self.files.is_empty() {
                                self.go_to((self.index + 1) % self.files.len());
                            }
                        }
                        egui::Key::OpenBracket => {
                            self.state.rotation = (self.state.rotation - 90).rem_euclid(360);
                            if let Some(p) = self.files.get(self.index) {
                                self.store.set(p, self.state.clone());
                            }
                        }
                        egui::Key::CloseBracket => {
                            self.state.rotation = (self.state.rotation + 90).rem_euclid(360);
                            if let Some(p) = self.files.get(self.index) {
                                self.store.set(p, self.state.clone());
                            }
                        }
                        egui::Key::H => {
                            self.state.flip_h = !self.state.flip_h;
                            if let Some(p) = self.files.get(self.index) {
                                self.store.set(p, self.state.clone());
                            }
                        }
                        egui::Key::B => {
                            self.state.starred = !self.state.starred;
                            if let Some(p) = self.files.get(self.index) {
                                self.store.set(p, self.state.clone());
                            }
                        }
                        egui::Key::C if !modifiers.ctrl => {
                            if !self.compare_active {
                                if let Some(tex) = self.current_tex.clone() {
                                    self.compare_tex = Some(tex);
                                    self.compare_size = self.current_size;
                                    self.compare_active = true;
                                    self.eyedropper_mode = false;
                                    self.crop_mode = false;
                                    self.fit_mode = false;
                                    self.zoom = self.zoom.min(0.65);
                                    self.compare_zoom = self.zoom;
                                    self.compare_pan = Vec2::new(-240.0, 0.0);
                                    self.pan = Vec2::new(240.0, 0.0);
                                }
                            } else {
                                self.compare_active = false;
                                self.compare_tex = None;
                                self.fit_mode = true;
                                self.pan = Vec2::ZERO;
                            }
                        }
                        egui::Key::X => {
                            self.crop_mode = !self.crop_mode;
                            self.crop_rect = Rect::NOTHING;
                            if self.crop_mode {
                                self.eyedropper_mode = false;
                            }
                        }
                        egui::Key::T => {
                            self.show_filmstrip = !self.show_filmstrip;
                        }
                        egui::Key::S => {
                            self.slideshow = !self.slideshow;
                            self.last_slide = Instant::now();
                        }
                        egui::Key::I => {
                            self.show_info = !self.show_info;
                        }
                        egui::Key::Num0 => {
                            self.fit_mode = true;
                            self.pan = Vec2::ZERO;
                        }
                        egui::Key::Num1 => {
                            self.fit_mode = false;
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                        }
                        egui::Key::Delete => self.delete_current(),
                        egui::Key::O if modifiers.ctrl => {
                            open_picker = true;
                        }
                        egui::Key::C if modifiers.ctrl => {
                            do_copy = true;
                        }
                        egui::Key::P if modifiers.ctrl => {
                            do_print = true;
                        }
                        egui::Key::P if !modifiers.ctrl => {
                            self.eyedropper_mode = !self.eyedropper_mode;
                            if self.eyedropper_mode {
                                self.crop_mode = false;
                            }
                        }
                        egui::Key::E if modifiers.ctrl => {
                            if let Some(p) = self.files.get(self.index) {
                                platform::reveal_in_file_manager(p);
                            }
                        }
                        _ => {}
                    }
                } else if let egui::Event::Text(t) = ev {
                    if t.eq_ignore_ascii_case("ф") || t == "Ф" {
                        if !self.files.is_empty() {
                            let prev = (self.index + self.files.len() - 1) % self.files.len();
                            self.go_to(prev);
                        }
                    } else if t.eq_ignore_ascii_case("в") || t == "В" {
                        if !self.files.is_empty() {
                            self.go_to((self.index + 1) % self.files.len());
                        }
                    }
                }
            }

            if !i.raw.dropped_files.is_empty() {
                if let Some(p) = &i.raw.dropped_files[0].path {
                    self.open_path(p);
                }
            }
        });
        if do_crop {
            self.apply_crop(img_rect);
        }
        if do_copy {
            self.copy_current_to_clipboard();
        }
        if do_print {
            if let Some(p) = self.files.get(self.index).cloned() {
                if let Err(e) = platform::print_image(&p) {
                    self.show_toast(format!("Print error: {}", e));
                }
            }
        }
        if open_picker {
            if let Some(p) = rfd::FileDialog::new().pick_file() {
                self.open_path(&p);
            }
        }
    }
}

impl eframe::App for LumiereNativeApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.ipc_rx.is_none() && self.screenshot_out.is_none() {
            self.ipc_rx = ipc::start_listener(ipc::egui_ctx_wake::WakeHandle(ctx.clone()));
        }
        let mut incoming_paths = Vec::new();
        let mut focus_requested = false;
        if let Some(rx) = &self.ipc_rx {
            while let Ok(msg) = rx.try_recv() {
                focus_requested = true;
                if let Some(p) = msg {
                    incoming_paths.push(p);
                }
            }
        }
        for p in incoming_paths {
            self.open_path(&p);
        }
        if focus_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        self.poll_loader(ctx);
        if self.current_raw.is_some() && self.current_tex.is_none() {
            self.rebuild_adjusted_texture(ctx);
        }
        if self.atlas.is_none() {
            self.atlas = Some(HudAtlas::build(ctx, 614, 52));
        }

        if self.slideshow && self.last_slide.elapsed() >= Duration::from_secs(3) {
            self.last_slide = Instant::now();
            if !self.files.is_empty() {
                self.go_to((self.index + 1) % self.files.len());
            }
        }

        let screen_rect = ctx.screen_rect();
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let in_bottom = pointer_pos.map(|p| p.y >= screen_rect.bottom() - 165.0).unwrap_or(false);
        if in_bottom {
            self.last_hud_activity = Instant::now();
        }
        let target_alpha = if in_bottom || self.last_hud_activity.elapsed() < Duration::from_millis(2200) || self.files.is_empty() {
            1.0
        } else {
            0.0
        };
        if (target_alpha - self.hud_alpha).abs() > 0.01 {
            self.hud_alpha += (target_alpha - self.hud_alpha) * 0.25;
            ctx.request_repaint();
        } else {
            self.hud_alpha = target_alpha;
        }

        let mut cur_img_rect = Rect::NOTHING;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_black_alpha(195)))
            .show(ctx, |ui| {
                let stage = ui.max_rect();
                let shift_held = ctx.input(|i| i.modifiers.shift);
                let scroll = ctx.input(|i| i.raw_scroll_delta.y);
                let right_stage = stage;

                let compare_rect = if self.compare_active {
                    let cw = self.compare_size[0] as f32;
                    let ch = self.compare_size[1] as f32;
                    if cw > 0.0 && ch > 0.0 {
                        Rect::from_center_size(stage.center() + self.compare_pan, Vec2::new(cw * self.compare_zoom, ch * self.compare_zoom))
                    } else {
                        Rect::NOTHING
                    }
                } else {
                    Rect::NOTHING
                };

                if self.fit_mode {
                    self.zoom = self.compute_fit_zoom(right_stage);
                }

                let ts = self.transformed_size();
                let img_rect_pre = Rect::from_center_size(right_stage.center() + self.pan, ts * self.zoom);

                if scroll.abs() > 0.1 && !in_bottom {
                    let factor = if scroll > 0.0 { 1.15 } else { 1.0 / 1.15 };
                    let anchor = pointer_pos.unwrap_or(stage.center());
                    let over_main = img_rect_pre.contains(anchor) || !self.compare_active;
                    let over_cmp = self.compare_active && compare_rect.contains(anchor) && (!img_rect_pre.contains(anchor) || shift_held);

                    if (over_main || shift_held) && self.current_tex.is_some() {
                        let old_z = self.zoom;
                        let new_z = (old_z * factor).clamp(0.05, 20.0);
                        let rel = anchor - stage.center() - self.pan;
                        self.pan = anchor - stage.center() - rel * (new_z / old_z);
                        self.zoom = new_z;
                        self.fit_mode = false;
                    }
                    if over_cmp && self.compare_tex.is_some() {
                        let old_z = self.compare_zoom;
                        let new_z = (old_z * factor).clamp(0.05, 20.0);
                        let rel = anchor - stage.center() - self.compare_pan;
                        self.compare_pan = anchor - stage.center() - rel * (new_z / old_z);
                        self.compare_zoom = new_z;
                    }
                }

                let img_rect = Rect::from_center_size(right_stage.center() + self.pan, ts * self.zoom);
                cur_img_rect = img_rect;

                if self.compare_active {
                    if let Some(ctex) = &self.compare_tex {
                        if compare_rect.is_positive() {
                            ui.painter().rect_filled(compare_rect.translate(Vec2::new(4.0, 6.0)), 0.0, Color32::from_black_alpha(110));
                            ui.painter().image(ctex.id(), compare_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        }
                    }
                }

                if let Some(tex) = &self.current_tex {
                    let photo_painter = ui.painter();
                    photo_painter.rect_filled(img_rect.translate(Vec2::new(4.0, 6.0)), 0.0, Color32::from_black_alpha(110));
                    let uv = if self.state.flip_h {
                        Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0))
                    } else {
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
                    };
                    let unrot_rect = Rect::from_center_size(
                        img_rect.center(),
                        Vec2::new(self.current_size[0] as f32, self.current_size[1] as f32) * self.zoom,
                    );
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    mesh.add_rect_with_uv(unrot_rect, uv, Color32::WHITE);
                    if self.state.rotation != 0 {
                        let rot = egui::emath::Rot2::from_angle((self.state.rotation as f32).to_radians());
                        let c = img_rect.center();
                        for v in &mut mesh.vertices {
                            v.pos = c + rot * (v.pos - c);
                        }
                    }
                    photo_painter.add(mesh);
                } else if let Some(err) = &self.error_msg {
                    ui.painter().text(right_stage.center(), egui::Align2::CENTER_CENTER, err, egui::FontId::proportional(15.0), Color32::LIGHT_GRAY);
                } else if self.files.is_empty() {
                    let tr_empty = i18n::strings(self.lang);
                    let card_rect = Rect::from_center_size(right_stage.center(), Vec2::new(380.0, 190.0));
                    draw_superellipse_panel(
                        ui.painter(),
                        card_rect,
                        5.5,
                        Color32::from_rgba_unmultiplied(28, 31, 40, 232),
                        Color32::from_rgba_unmultiplied(18, 20, 26, 240),
                        Stroke::new(1.0_f32, Color32::from_white_alpha(36)),
                        64,
                    );
                    let mut open_now = false;
                    let mut toast_msg: Option<String> = None;
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(card_rect.shrink(20.0)), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new("Lumiere Viewer").strong().size(18.0).color(Color32::WHITE));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(tr_empty.drop_hint).size(12.5).color(Color32::LIGHT_GRAY));
                            ui.add_space(14.0);
                            ui.horizontal(|ui| {
                                if ui.button(tr_empty.empty_btn).clicked() {
                                    open_now = true;
                                }
                                if ui.button(tr_empty.set_default_btn).clicked() {
                                    toast_msg = Some(match platform::set_as_default_viewer() {
                                        Ok(m) | Err(m) => m,
                                    });
                                }
                            });
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for &l in &i18n::Lang::ALL {
                                    let sel = self.lang == l;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(l.label()).size(11.0).color(if sel { Color32::BLACK } else { Color32::WHITE }),
                                    )
                                    .fill(if sel { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgba_unmultiplied(45, 48, 58, 220) })
                                    .corner_radius(6.0);
                                    if ui.add(btn).clicked() {
                                        self.lang = l;
                                        i18n::save_lang(l);
                                    }
                                }
                            });
                        });
                    });
                    if open_now {
                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                            self.open_path(&p);
                        }
                    }
                    if let Some(m) = toast_msg {
                        self.show_toast(m);
                    }
                }

                if self.crop_mode {
                    if !in_bottom {
                        if let Some(p) = pointer_pos {
                            if right_stage.contains(p) {
                                let hover_drag = if self.crop_drag != CropDrag::None {
                                    self.crop_drag
                                } else {
                                    hit_test_crop_handle(self.crop_rect.intersect(img_rect), p)
                                };
                                ctx.set_cursor_icon(crop_cursor_for_drag(hover_drag, self.crop_drag != CropDrag::None));
                            }
                        }
                    }
                    if self.crop_rect.is_positive() {
                        let sel = self.crop_rect.intersect(img_rect);
                        if sel.is_positive() {
                            let mask = Color32::from_black_alpha(145);
                            // 4 darkened regions outside selection
                            ui.painter().rect_filled(Rect::from_min_max(img_rect.min, Pos2::new(img_rect.max.x, sel.min.y)), 0.0, mask);
                            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(img_rect.min.x, sel.max.y), img_rect.max), 0.0, mask);
                            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(img_rect.min.x, sel.min.y), Pos2::new(sel.min.x, sel.max.y)), 0.0, mask);
                            ui.painter().rect_filled(Rect::from_min_max(Pos2::new(sel.max.x, sel.min.y), Pos2::new(img_rect.max.x, sel.max.y)), 0.0, mask);

                            // Rule-of-thirds grid
                            let grid_stroke = Stroke::new(0.8_f32, Color32::from_white_alpha(75));
                            for k in [1.0 / 3.0, 2.0 / 3.0] {
                                let gx = sel.left() + sel.width() * k;
                                let gy = sel.top() + sel.height() * k;
                                ui.painter().line_segment([Pos2::new(gx, sel.top()), Pos2::new(gx, sel.bottom())], grid_stroke);
                                ui.painter().line_segment([Pos2::new(sel.left(), gy), Pos2::new(sel.right(), gy)], grid_stroke);
                            }

                            ui.painter().rect_stroke(sel, 0.0, Stroke::new(1.8_f32, Color32::from_rgb(56, 189, 248)), egui::StrokeKind::Middle);

                            // 8 resize handles
                            let pts = [
                                sel.left_top(), sel.center_top(), sel.right_top(),
                                sel.left_center(), sel.right_center(),
                                sel.left_bottom(), sel.center_bottom(), sel.right_bottom(),
                            ];
                            for hp in pts {
                                ui.painter().rect(
                                    Rect::from_center_size(hp, Vec2::splat(8.0)),
                                    1.5,
                                    Color32::WHITE,
                                    Stroke::new(1.0_f32, Color32::from_rgb(15, 23, 42)),
                                    egui::StrokeKind::Middle,
                                );
                            }

                            let wpx = (sel.width() / self.zoom).round() as i32;
                            let hpx = (sel.height() / self.zoom).round() as i32;
                            ui.painter().text(
                                Pos2::new(sel.left() + 4.0, (sel.top() - 20.0).max(10.0)),
                                egui::Align2::LEFT_TOP,
                                format!("{} x {}  ·  Enter  ·  Esc", wpx, hpx),
                                egui::FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                        }
                    }
                }

                // Minimap when zoomed beyond viewport
                if ts.x * self.zoom > right_stage.width() + 4.0 || ts.y * self.zoom > right_stage.height() + 4.0 {
                    let mscale = (128.0 / ts.x.max(1.0)).min(128.0 / ts.y.max(1.0));
                    let msize = ts * mscale;
                    let mpos = Pos2::new(right_stage.right() - msize.x - 18.0, (right_stage.bottom() - msize.y - 110.0).max(60.0));
                    self.mini_rect = Rect::from_min_size(mpos, msize);
                    self.mini_scale = mscale;
                    ui.painter().rect(self.mini_rect.expand(2.0), 0.0, Color32::from_black_alpha(180), Stroke::new(1.0_f32, Color32::from_white_alpha(80)), egui::StrokeKind::Outside);
                    if let Some(tex) = &self.current_tex {
                        ui.painter().image(tex.id(), self.mini_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                } else {
                    self.mini_rect = Rect::NOTHING;
                }

                // Free drag / crop / minimap / eyedropper / click-empty-to-close
                let interact_stage = if self.show_info {
                    Rect::from_min_max(right_stage.min, Pos2::new((right_stage.right() - 360.0).max(right_stage.left() + 40.0), right_stage.max.y))
                } else {
                    right_stage
                };
                let stage_resp = ui.interact(interact_stage, ui.id().with("stage"), Sense::click_and_drag());
                if !self.crop_mode && !in_bottom {
                    if self.eyedropper_mode && pointer_pos.map(|p| img_rect.contains(p)).unwrap_or(false) {
                        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                    } else if self.dragging_photo || self.dragging_compare {
                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    } else if pointer_pos.map(|p| (img_rect.contains(p) || (self.compare_active && compare_rect.contains(p))) && interact_stage.contains(p)).unwrap_or(false) {
                        ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                }
                if self.eyedropper_mode && !in_bottom {
                    if let (Some(p), Some(raw)) = (pointer_pos, &self.current_raw) {
                        if img_rect.contains(p) && interact_stage.contains(p) {
                            let u = ((p.x - img_rect.left()) / img_rect.width()).clamp(0.0, 0.9999);
                            let v = ((p.y - img_rect.top()) / img_rect.height()).clamp(0.0, 0.9999);
                            let px = (u * raw.size[0] as f32) as usize;
                            let py = (v * raw.size[1] as f32) as usize;
                            let idx = py.saturating_mul(raw.size[0]).saturating_add(px).min(raw.pixels.len().saturating_sub(1));
                            let [r, g, b, _] = raw.pixels[idx].to_array();
                            let formatted = format_color(r, g, b, self.eyedropper_fmt);
                            let badge_w = (formatted.len() as f32 * 7.2 + 34.0).max(96.0);
                            let badge = Rect::from_min_size(p + Vec2::new(14.0, 14.0), Vec2::new(badge_w, 24.0));
                            ui.painter().rect(badge, 6.0, Color32::from_rgba_unmultiplied(20, 22, 28, 235), Stroke::new(1.0_f32, Color32::from_white_alpha(60)), egui::StrokeKind::Middle);
                            ui.painter().rect_filled(Rect::from_min_size(badge.min + Vec2::new(5.0, 5.0), Vec2::splat(14.0)), 3.0, Color32::from_rgb(r, g, b));
                            ui.painter().text(badge.min + Vec2::new(24.0, 12.0), egui::Align2::LEFT_CENTER, &formatted, egui::FontId::monospace(11.0), Color32::WHITE);
                            if stage_resp.clicked() {
                                if let Ok(mut cb) = arboard::Clipboard::new() {
                                    let _ = cb.set_text(formatted.clone());
                                }
                                self.show_toast(format!("Copied {}", formatted));
                            }
                        }
                    }
                }
                if stage_resp.drag_started() {
                    if let Some(p) = pointer_pos {
                        if self.crop_mode {
                            let mode = hit_test_crop_handle(self.crop_rect.intersect(img_rect), p);
                            if mode == CropDrag::New && img_rect.contains(p) {
                                self.crop_drag = CropDrag::New;
                                self.crop_start = p;
                                self.crop_rect = Rect::from_two_pos(p, p);
                            } else if mode != CropDrag::New {
                                self.crop_drag = mode;
                                self.crop_start = p;
                                self.crop_orig_rect = self.crop_rect.intersect(img_rect);
                            }
                        } else if self.mini_rect.is_positive() && self.mini_rect.contains(p) {
                            self.dragging_minimap = true;
                        } else if img_rect.contains(p) {
                            self.dragging_photo = true;
                        } else if self.compare_active && compare_rect.contains(p) {
                            self.dragging_compare = true;
                        }
                    }
                }
                if stage_resp.dragged() {
                    if self.crop_drag != CropDrag::None {
                        if let Some(p) = pointer_pos {
                            let cp = Pos2::new(p.x.clamp(img_rect.left(), img_rect.right()), p.y.clamp(img_rect.top(), img_rect.bottom()));
                            let delta = p - self.crop_start;
                            let mut r = self.crop_orig_rect;
                            let min_sz = 8.0;
                            match self.crop_drag {
                                CropDrag::New => {
                                    self.crop_rect = Rect::from_two_pos(self.crop_start, cp);
                                }
                                CropDrag::Move => {
                                    let dx = delta.x.clamp(img_rect.left() - r.left(), img_rect.right() - r.right());
                                    let dy = delta.y.clamp(img_rect.top() - r.top(), img_rect.bottom() - r.bottom());
                                    self.crop_rect = r.translate(Vec2::new(dx, dy));
                                }
                                CropDrag::Left => {
                                    r.min.x = (r.min.x + delta.x).clamp(img_rect.left(), r.max.x - min_sz);
                                    self.crop_rect = r;
                                }
                                CropDrag::Right => {
                                    r.max.x = (r.max.x + delta.x).clamp(r.min.x + min_sz, img_rect.right());
                                    self.crop_rect = r;
                                }
                                CropDrag::Top => {
                                    r.min.y = (r.min.y + delta.y).clamp(img_rect.top(), r.max.y - min_sz);
                                    self.crop_rect = r;
                                }
                                CropDrag::Bottom => {
                                    r.max.y = (r.max.y + delta.y).clamp(r.min.y + min_sz, img_rect.bottom());
                                    self.crop_rect = r;
                                }
                                CropDrag::TopLeft => {
                                    r.min.x = (r.min.x + delta.x).clamp(img_rect.left(), r.max.x - min_sz);
                                    r.min.y = (r.min.y + delta.y).clamp(img_rect.top(), r.max.y - min_sz);
                                    self.crop_rect = r;
                                }
                                CropDrag::TopRight => {
                                    r.max.x = (r.max.x + delta.x).clamp(r.min.x + min_sz, img_rect.right());
                                    r.min.y = (r.min.y + delta.y).clamp(img_rect.top(), r.max.y - min_sz);
                                    self.crop_rect = r;
                                }
                                CropDrag::BottomLeft => {
                                    r.min.x = (r.min.x + delta.x).clamp(img_rect.left(), r.max.x - min_sz);
                                    r.max.y = (r.max.y + delta.y).clamp(r.min.y + min_sz, img_rect.bottom());
                                    self.crop_rect = r;
                                }
                                CropDrag::BottomRight => {
                                    r.max.x = (r.max.x + delta.x).clamp(r.min.x + min_sz, img_rect.right());
                                    r.max.y = (r.max.y + delta.y).clamp(r.min.y + min_sz, img_rect.bottom());
                                    self.crop_rect = r;
                                }
                                CropDrag::None => {}
                            }
                        }
                    } else if self.dragging_minimap {
                        if let Some(p) = pointer_pos {
                            let rel = (p - self.mini_rect.center()) / self.mini_scale;
                            self.pan = -rel * self.zoom;
                        }
                    } else if self.dragging_photo {
                        let delta = stage_resp.drag_delta();
                        self.pan += delta;
                        if self.compare_active && shift_held {
                            self.compare_pan += delta;
                        }
                    } else if self.dragging_compare {
                        let delta = stage_resp.drag_delta();
                        self.compare_pan += delta;
                        if shift_held {
                            self.pan += delta;
                        }
                    }
                }
                if stage_resp.drag_stopped() {
                    self.crop_drag = CropDrag::None;
                    self.dragging_photo = false;
                    self.dragging_compare = false;
                    self.dragging_minimap = false;
                }
                if stage_resp.clicked() && !self.crop_mode && !self.eyedropper_mode {
                    if let Some(p) = pointer_pos {
                        if !img_rect.contains(p) && !(self.compare_active && compare_rect.contains(p)) && !self.mini_rect.contains(p) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
                if stage_resp.double_clicked() && !self.crop_mode {
                    self.fit_mode = !self.fit_mode;
                    if !self.fit_mode {
                        self.zoom = 1.0;
                    }
                    self.pan = Vec2::ZERO;
                }

                // Floating Close & Bottom Picasa Dock (Caption + 4x SSAA Capsule + Filmstrip)
                let tr = i18n::strings(self.lang);
                if self.hud_alpha > 0.02 {
                    let mut atlas = self.atlas.take().expect("atlas initialized");
                    let close_x = if self.show_info { stage.right() - 360.0 - 46.0 } else { stage.right() - 46.0 };
                    let close_rect = Rect::from_min_size(Pos2::new(close_x, 16.0), Vec2::splat(30.0));
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(close_rect), |ui| {
                        if picasa_button(ui, &mut atlas, IconKind::Close, Vec2::splat(30.0), tr.close, self.hud_alpha).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    let cap_w = 614.0_f32.min(stage.width() - 32.0);
                    let strip_visible = self.show_filmstrip && !self.files.is_empty();
                    let dock_h = if strip_visible { 156.0 } else { 84.0 };
                    let dock_rect = Rect::from_center_size(
                        Pos2::new(stage.center().x, stage.bottom() - dock_h * 0.5 - 12.0),
                        Vec2::new(680.0_f32.min(stage.width() - 32.0), dock_h),
                    );

                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(dock_rect), |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(p) = self.files.get(self.index) {
                                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                                let cap = format!("{} ({} x {})  ·  {} / {}", name, self.current_size[0], self.current_size[1], self.index + 1, self.files.len());
                                ui.label(egui::RichText::new(cap).size(12.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, (235.0 * self.hud_alpha) as u8)));
                            }
                            let bar_rect = Rect::from_center_size(Pos2::new(dock_rect.center().x, ui.cursor().top() + 29.0), Vec2::new(cap_w, 52.0));
                            ui.painter().image(
                                atlas.capsule_tex().id(),
                                bar_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE.linear_multiply(self.hud_alpha),
                            );
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect.shrink2(Vec2::new(12.0, 6.0))), |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if picasa_button(ui, &mut atlas, IconKind::Minus, Vec2::new(30.0, 30.0), tr.zoom_out, self.hud_alpha).clicked() {
                                        self.fit_mode = false;
                                        self.zoom = (self.zoom / 1.25).max(0.05);
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Plus, Vec2::new(30.0, 30.0), tr.zoom_in, self.hud_alpha).clicked() {
                                        self.fit_mode = false;
                                        self.zoom = (self.zoom * 1.25).min(20.0);
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Actual11, Vec2::new(34.0, 30.0), tr.actual_11, self.hud_alpha).clicked() {
                                        self.fit_mode = false;
                                        self.zoom = 1.0;
                                        self.pan = Vec2::ZERO;
                                    }
                                    let z_txt = format!("{}%", (self.zoom * 100.0).round() as i32);
                                    ui.add_sized(
                                        Vec2::new(40.0, 24.0),
                                        egui::Label::new(
                                            egui::RichText::new(z_txt)
                                                .size(11.0)
                                                .color(Color32::from_rgba_unmultiplied(203, 213, 225, 240).linear_multiply(self.hud_alpha)),
                                        ),
                                    );
                                    if picasa_button(ui, &mut atlas, IconKind::Prev, Vec2::new(34.0, 30.0), tr.previous, self.hud_alpha).clicked() && !self.files.is_empty() {
                                        let prev = (self.index + self.files.len() - 1) % self.files.len();
                                        self.go_to(prev);
                                    }
                                    let play_kind = if self.slideshow { IconKind::Pause } else { IconKind::Play };
                                    if picasa_button(ui, &mut atlas, play_kind, Vec2::new(38.0, 38.0), tr.slideshow, self.hud_alpha).clicked() {
                                        self.slideshow = !self.slideshow;
                                        self.last_slide = Instant::now();
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Next, Vec2::new(34.0, 30.0), tr.next, self.hud_alpha).clicked() && !self.files.is_empty() {
                                        self.go_to((self.index + 1) % self.files.len());
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::RotLeft, Vec2::new(32.0, 30.0), tr.rotate_left, self.hud_alpha).clicked() {
                                        self.state.rotation = (self.state.rotation - 90).rem_euclid(360);
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::RotRight, Vec2::new(32.0, 30.0), tr.rotate_right, self.hud_alpha).clicked() {
                                        self.state.rotation = (self.state.rotation + 90).rem_euclid(360);
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Flip, Vec2::new(32.0, 30.0), tr.flip_h, self.hud_alpha).clicked() {
                                        self.state.flip_h = !self.state.flip_h;
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    let star_resp = picasa_button(ui, &mut atlas, IconKind::Star(self.state.starred), Vec2::new(32.0, 30.0), tr.star, self.hud_alpha);
                                    self.star_btn_rect = star_resp.rect;
                                    if star_resp.clicked() {
                                        self.state.starred = !self.state.starred;
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if star_resp.secondary_clicked() {
                                        self.star_menu_open = !self.star_menu_open;
                                        self.star_menu_hover_ts = Instant::now();
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Compare(self.compare_active), Vec2::new(32.0, 30.0), tr.compare, self.hud_alpha).clicked() {
                                        if !self.compare_active {
                                            if let Some(t) = self.current_tex.clone() {
                                                self.compare_tex = Some(t);
                                                self.compare_size = self.current_size;
                                                self.compare_active = true;
                                                self.eyedropper_mode = false;
                                                self.crop_mode = false;
                                                self.fit_mode = false;
                                                self.zoom = self.zoom.min(0.65);
                                                self.compare_zoom = self.zoom;
                                                self.compare_pan = Vec2::new(-240.0, 0.0);
                                                self.pan = Vec2::new(240.0, 0.0);
                                            }
                                        } else {
                                            self.compare_active = false;
                                            self.compare_tex = None;
                                            self.fit_mode = true;
                                            self.pan = Vec2::ZERO;
                                        }
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Crop(self.crop_mode), Vec2::new(32.0, 30.0), tr.crop, self.hud_alpha).clicked() {
                                        self.crop_mode = !self.crop_mode;
                                        self.crop_rect = Rect::NOTHING;
                                        if self.crop_mode {
                                            self.eyedropper_mode = false;
                                        }
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Info(self.show_info), Vec2::new(32.0, 30.0), tr.info, self.hud_alpha).clicked() {
                                        self.show_info = !self.show_info;
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Folder, Vec2::new(32.0, 30.0), tr.open, self.hud_alpha).clicked() {
                                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                                            self.open_path(&p);
                                        }
                                    }
                                    if picasa_button(ui, &mut atlas, IconKind::Trash, Vec2::new(32.0, 30.0), tr.delete, self.hud_alpha).clicked() {
                                        self.delete_current();
                                    }
                                });
                            });

                            if strip_visible {
                                let strip_rect = Rect::from_center_size(
                                    Pos2::new(dock_rect.center().x, bar_rect.bottom() + 40.0),
                                    Vec2::new(dock_rect.width(), 68.0),
                                );
                                draw_superellipse_panel(
                                    ui.painter(),
                                    strip_rect,
                                    3.6,
                                    Color32::from_rgba_unmultiplied(18, 18, 22, 215).linear_multiply(self.hud_alpha),
                                    Color32::from_rgba_unmultiplied(14, 14, 18, 225).linear_multiply(self.hud_alpha),
                                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 34).linear_multiply(self.hud_alpha)),
                                    128,
                                );
                                let max_vis = ((strip_rect.width() - 16.0) / 80.0).floor().max(1.0) as usize;
                                let half = max_vis / 2;
                                let start = self.index.saturating_sub(half);
                                let end = (start + max_vis).min(self.files.len());
                                let start = end.saturating_sub(max_vis);
                                let count = end - start;
                                let total_w = count as f32 * 80.0 - 6.0;
                                let mut x = strip_rect.center().x - total_w * 0.5;
                                let y = strip_rect.center().y - 26.0;
                                let mut clicked_idx = None;
                                for i in start..end {
                                    let path = self.files[i].clone();
                                    let trect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(74.0, 52.0));
                                    ui.painter().rect_filled(trect, 3.0, Color32::from_rgba_unmultiplied(32, 32, 38, (220.0 * self.hud_alpha) as u8));
                                    if let Some(ttex) = self.thumb_texs.get(&path) {
                                        let [tw, th] = ttex.size();
                                        let uv = if tw > 0 && th > 0 {
                                            let src_ar = tw as f32 / th as f32;
                                            let dst_ar = 74.0 / 52.0;
                                            if src_ar < dst_ar {
                                                let v_pad = (1.0 - src_ar / dst_ar) * 0.5;
                                                Rect::from_min_max(Pos2::new(0.0, v_pad), Pos2::new(1.0, 1.0 - v_pad))
                                            } else if src_ar > dst_ar {
                                                let u_pad = (1.0 - dst_ar / src_ar) * 0.5;
                                                Rect::from_min_max(Pos2::new(u_pad, 0.0), Pos2::new(1.0 - u_pad, 1.0))
                                            } else {
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
                                            }
                                        } else {
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
                                        };
                                        ui.painter().image(ttex.id(), trect, uv, Color32::from_white_alpha((255.0 * self.hud_alpha) as u8));
                                    } else {
                                        self.loader.request(path.clone(), true);
                                    }
                                    if i != self.index {
                                        ui.painter().rect_filled(trect, 3.0, Color32::from_rgba_unmultiplied(0, 0, 0, (85.0 * self.hud_alpha) as u8));
                                    } else {
                                        ui.painter().rect_stroke(trect, 3.0, Stroke::new(2.0_f32, Color32::from_white_alpha((255.0 * self.hud_alpha) as u8)), egui::StrokeKind::Inside);
                                    }
                                    if self.store.get(&path).starred {
                                        ui.painter().circle_filled(Pos2::new(trect.right() - 7.0, trect.top() + 7.0), 3.5, Color32::from_rgba_unmultiplied(250, 204, 21, (255.0 * self.hud_alpha) as u8));
                                    }
                                    if ui.interact(trect, ui.id().with(("thumb", i)), Sense::click()).clicked() {
                                        clicked_idx = Some(i);
                                    }
                                    x += 80.0;
                                }
                                if let Some(ci) = clicked_idx {
                                    self.go_to(ci);
                                }
                            }
                        });
                    });
                    self.atlas = Some(atlas);
                }

                if self.star_menu_open && self.star_btn_rect.is_positive() {
                    let menu_rect = Rect::from_center_size(
                        Pos2::new(self.star_btn_rect.center().x, self.star_btn_rect.top() - 48.0),
                        Vec2::new(220.0, 74.0),
                    );
                    let hovered = pointer_pos
                        .map(|p| menu_rect.expand(6.0).contains(p) || self.star_btn_rect.contains(p))
                        .unwrap_or(false);
                    if hovered {
                        self.star_menu_hover_ts = Instant::now();
                    } else if self.star_menu_hover_ts.elapsed() >= Duration::from_secs(2) {
                        self.star_menu_open = false;
                    } else {
                        ctx.request_repaint_after(Duration::from_millis(200));
                    }
                    if self.star_menu_open {
                        ui.painter().rect(
                            menu_rect,
                            10.0,
                            Color32::from_rgba_unmultiplied(24, 26, 34, 245),
                            Stroke::new(1.0_f32, Color32::from_white_alpha(48)),
                            egui::StrokeKind::Middle,
                        );
                        let starred_cnt = self.all_files.iter().filter(|p| self.store.get(p).starred).count();
                        let cur_path_opt = self.files.get(self.index).cloned();
                        let mut toggle_filter = false;
                        let mut export_now = false;
                        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(menu_rect.shrink(10.0)), |ui| {
                            let lbl = format!("{} ({})", tr.starred_only, starred_cnt);
                            if ui.checkbox(&mut self.starred_only, lbl).changed() {
                                toggle_filter = true;
                            }
                            ui.add_space(4.0);
                            if ui.button(tr.export_starred).clicked() {
                                export_now = true;
                                self.star_menu_open = false;
                            }
                        });
                        if toggle_filter {
                            self.rebuild_file_filter(cur_path_opt);
                        }
                        if export_now {
                            self.export_starred_to_folder();
                        }
                    }
                }

                if self.starred_only {
                    let banner_w = (tr.disable_fav_banner.chars().count() as f32 * 7.5 + 42.0).max(260.0);
                    let banner_rect = Rect::from_center_size(Pos2::new(stage.center().x, 26.0), Vec2::new(banner_w, 28.0));
                    let resp = ui.interact(banner_rect, ui.id().with("fav_reminder"), Sense::click());
                    let bg = if resp.hovered() {
                        Color32::from_rgba_unmultiplied(217, 119, 6, 225)
                    } else {
                        Color32::from_rgba_unmultiplied(180, 83, 9, 200)
                    };
                    ui.painter().rect(banner_rect, 14.0, bg, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(251, 191, 36, 180)), egui::StrokeKind::Middle);
                    ui.painter().text(banner_rect.center(), egui::Align2::CENTER_CENTER, tr.disable_fav_banner, egui::FontId::proportional(12.0), Color32::WHITE);
                    if resp.clicked() {
                        let cur = self.files.get(self.index).cloned();
                        self.starred_only = false;
                        self.rebuild_file_filter(cur);
                    }
                }

                if self.show_info {
                    let info_rect = Rect::from_min_max(Pos2::new((stage.right() - 360.0).max(stage.left()), stage.top()), stage.max);
                    ui.painter().rect_filled(info_rect, 12.0, Color32::from_rgba_unmultiplied(18, 18, 22, 232));
                    ui.painter().line_segment(
                        [info_rect.left_top(), info_rect.left_bottom()],
                        Stroke::new(1.0_f32, Color32::from_white_alpha(28)),
                    );
                    let mut toast_msg: Option<String> = None;
                    let mut filter_toggled = false;
                    let mut do_export = false;
                    let mut do_copy_btn = false;
                    let mut do_print_btn = false;
                    let starred_cnt = self.all_files.iter().filter(|p| self.store.get(p).starred).count();
                    let cur_path_opt = self.files.get(self.index).cloned();

                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect.shrink2(Vec2::new(16.0, 14.0))), |ui| {
                        ui.label(egui::RichText::new(tr.image_info).strong().size(14.0).color(Color32::WHITE));
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                            if let Some(p) = &cur_path_opt {
                                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                                let sz_bytes = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                                let sz_str = if sz_bytes >= 1024 * 1024 {
                                    format!("{:.2} MB", sz_bytes as f64 / (1024.0 * 1024.0))
                                } else {
                                    format!("{} KB", sz_bytes / 1024)
                                };
                                egui::Grid::new("exif_info_grid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                                    let mut row = |k: &str, v: &str| {
                                        ui.label(egui::RichText::new(k).size(12.0).color(Color32::from_rgb(156, 163, 175)));
                                        ui.label(egui::RichText::new(v).size(12.0).color(Color32::from_rgb(228, 228, 231)));
                                        ui.end_row();
                                    };
                                    row(tr.file_label, name);
                                    row(tr.dimensions_label, &format!("{} x {}", self.current_size[0], self.current_size[1]));
                                    row(tr.size_label, &sz_str);
                                    if let Some(v) = &self.current_exif.camera { row(tr.camera_label, v); }
                                    if let Some(v) = &self.current_exif.lens { row(tr.lens_label, v); }
                                    if let Some(v) = &self.current_exif.exposure { row(tr.exposure_label, v); }
                                    if let Some(v) = &self.current_exif.aperture { row(tr.aperture_label, v); }
                                    if let Some(v) = &self.current_exif.iso { row(tr.iso_label, v); }
                                    if let Some(v) = &self.current_exif.focal { row(tr.focal_label, v); }
                                    if let Some(v) = &self.current_exif.date { row(tr.date_label, v); }
                                });
                                ui.add_space(12.0);
                                ui.separator();
                                ui.add_space(8.0);
                            }

                            // Favorites filter & 1-click export
                            ui.label(egui::RichText::new(tr.favorites_label).strong().size(12.5).color(Color32::WHITE));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                let lbl = format!("{} ({})", tr.starred_only, starred_cnt);
                                if ui.checkbox(&mut self.starred_only, lbl).changed() {
                                    filter_toggled = true;
                                }
                                if ui.button(tr.export_starred).clicked() {
                                    do_export = true;
                                }
                            });

                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(8.0);

                            // Quick photo tools (Eyedropper, Copy, Print)
                            ui.label(egui::RichText::new(tr.tools_label).strong().size(12.5).color(Color32::WHITE));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                let eye_btn = egui::Button::new(
                                    egui::RichText::new(tr.eyedropper).color(if self.eyedropper_mode { Color32::BLACK } else { Color32::WHITE }),
                                )
                                .fill(if self.eyedropper_mode { Color32::from_rgb(56, 189, 248) } else { Color32::from_rgba_unmultiplied(45, 48, 58, 230) })
                                .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(45)))
                                .corner_radius(6.0);
                                if ui.add(eye_btn).clicked() {
                                    self.eyedropper_mode = !self.eyedropper_mode;
                                    if self.eyedropper_mode { self.crop_mode = false; }
                                }
                                for fmt in [ColorFormat::Hex, ColorFormat::Rgb, ColorFormat::Hsl] {
                                    let sel = self.eyedropper_fmt == fmt;
                                    let fbtn = egui::Button::new(
                                        egui::RichText::new(fmt.label()).size(10.5).color(if sel { Color32::BLACK } else { Color32::LIGHT_GRAY }),
                                    )
                                    .fill(if sel { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgba_unmultiplied(36, 39, 48, 220) })
                                    .corner_radius(5.0);
                                    if ui.add(fbtn).clicked() {
                                        self.eyedropper_fmt = fmt;
                                    }
                                }
                                if ui.button(tr.copy_btn).clicked() {
                                    do_copy_btn = true;
                                }
                                if ui.button(tr.print_btn).clicked() {
                                    do_print_btn = true;
                                }
                            });

                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(8.0);

                            // Language & OS integration
                            ui.label(egui::RichText::new(tr.language_label).size(11.5).color(Color32::GRAY));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                for &l in &i18n::Lang::ALL {
                                    let selected = self.lang == l;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(l.label()).size(11.0).color(if selected { Color32::BLACK } else { Color32::WHITE }),
                                    )
                                    .fill(if selected { Color32::from_rgb(226, 232, 240) } else { Color32::from_rgba_unmultiplied(45, 48, 58, 220) })
                                    .corner_radius(6.0);
                                    if ui.add(btn).clicked() {
                                        self.lang = l;
                                        i18n::save_lang(l);
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                if ui.button(tr.set_default_btn).clicked() {
                                    toast_msg = Some(match platform::set_as_default_viewer() {
                                        Ok(m) | Err(m) => m,
                                    });
                                }
                                if ui.button(tr.install_btn).clicked() {
                                    toast_msg = Some(match platform::install_self() {
                                        Ok(m) | Err(m) => m,
                                    });
                                }
                            });
                        });
                    });

                    if filter_toggled {
                        self.rebuild_file_filter(cur_path_opt);
                    }
                    if do_export {
                        self.export_starred_to_folder();
                    }
                    if do_copy_btn {
                        self.copy_current_to_clipboard();
                    }
                    if do_print_btn {
                        if let Some(p) = self.files.get(self.index).cloned() {
                            if let Err(e) = platform::print_image(&p) {
                                self.show_toast(format!("Print error: {}", e));
                            }
                        }
                    }
                    if let Some(m) = toast_msg {
                        self.show_toast(m);
                    }
                }

                if let Some((msg, ts_t)) = &self.toast {
                    if ts_t.elapsed() < Duration::from_secs(2) {
                        ui.painter().text(Pos2::new(stage.center().x, 28.0), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(13.0), Color32::WHITE);
                    }
                }

                if let Some(out_path) = self.screenshot_out.clone() {
                    use std::sync::atomic::Ordering;
                    if self.screenshot_done.load(Ordering::SeqCst) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.frames_rendered += 1;
                        if (self.current_tex.is_some() || self.frames_rendered > 30) && self.frames_rendered >= 6 {
                            let done = self.screenshot_done.clone();
                            let cb = eframe::egui_glow::CallbackFn::new(move |info, painter| {
                                use eframe::glow::HasContext;
                                let gl = painter.gl();
                                let [pw, ph] = info.screen_size_px;
                                if pw > 0 && ph > 0 {
                                    let mut raw = vec![0u8; (pw * ph * 4) as usize];
                                    unsafe {
                                        gl.read_pixels(0, 0, pw as i32, ph as i32, eframe::glow::RGBA, eframe::glow::UNSIGNED_BYTE, eframe::glow::PixelPackData::Slice(Some(&mut raw)));
                                    }
                                    let row_bytes = (pw * 4) as usize;
                                    let mut flipped = vec![0u8; raw.len()];
                                    for y in 0..(ph as usize) {
                                        let src_off = (ph as usize - 1 - y) * row_bytes;
                                        let dst_off = y * row_bytes;
                                        flipped[dst_off..dst_off + row_bytes].copy_from_slice(&raw[src_off..src_off + row_bytes]);
                                    }
                                    if let Some(buf) = image::RgbaImage::from_raw(pw, ph, flipped) {
                                        let _ = buf.save(&out_path);
                                    }
                                }
                                done.store(true, Ordering::SeqCst);
                            });
                            ui.painter().add(egui::PaintCallback {
                                rect: screen_rect,
                                callback: std::sync::Arc::new(cb),
                            });
                        }
                        ctx.request_repaint();
                    }
                }
            });

        self.handle_keys(ctx, cur_img_rect);
    }
}

fn install_system_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut loaded_any = false;

    #[cfg(windows)]
    let candidates: &[(&str, &str)] = &[
        ("segoeui", r"C:\Windows\Fonts\segoeui.ttf"),
        ("msyh", r"C:\Windows\Fonts\msyh.ttc"),
        ("yugothic", r"C:\Windows\Fonts\YuGothR.ttc"),
        ("msgothic", r"C:\Windows\Fonts\msgothic.ttc"),
        ("nirmala", r"C:\Windows\Fonts\Nirmala.ttc"),
    ];
    #[cfg(target_os = "linux")]
    let candidates: &[(&str, &str)] = &[
        ("noto_cjk", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        ("noto_cjk_alt", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc"),
        ("noto_deva", "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf"),
        ("dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ];
    #[cfg(target_os = "macos")]
    let candidates: &[(&str, &str)] = &[
        ("pingfang", "/System/Library/Fonts/PingFang.ttc"),
        ("hiragino", "/System/Library/Fonts/Hiragino Sans GB.ttc"),
    ];

    let mut order: Vec<String> = Vec::new();
    for &(name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                name.to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            order.push(name.to_owned());
            loaded_any = true;
        }
    }

    if loaded_any {
        let prop = fonts.families.entry(egui::FontFamily::Proportional).or_default();
        for (idx, name) in order.iter().enumerate() {
            prop.insert(idx, name.clone());
        }
        let mono = fonts.families.entry(egui::FontFamily::Monospace).or_default();
        for name in &order {
            mono.push(name.clone());
        }
        ctx.set_fonts(fonts);
    }
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../assets/icon_256.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let mut initial: Option<PathBuf> = None;
    let mut screenshot_out: Option<PathBuf> = None;
    let mut screenshot_info = false;
    let mut forced_lang: Option<i18n::Lang> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--register" {
            match platform::register_only() {
                Ok(m) => println!("{}", m),
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
            return Ok(());
        } else if args[i] == "--install" {
            match platform::install_self() {
                Ok(m) => println!("{}", m),
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
            return Ok(());
        } else if args[i] == "--uninstall" {
            match platform::uninstall_self() {
                Ok(m) => println!("{}", m),
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
            return Ok(());
        } else if args[i] == "--set-default" {
            match platform::set_as_default_viewer() {
                Ok(m) => println!("{}", m),
                Err(e) => {
                    eprintln!("{}", e);
                    std::process::exit(1);
                }
            }
            return Ok(());
        } else if args[i] == "--screenshot-info" {
            screenshot_info = true;
            i += 1;
        } else if args[i] == "--lang" && i + 1 < args.len() {
            let code = args[i + 1].to_string_lossy().to_lowercase();
            forced_lang = match code.as_str() {
                "en" => Some(i18n::Lang::En),
                "ru" => Some(i18n::Lang::Ru),
                "zh" => Some(i18n::Lang::Zh),
                "hi" => Some(i18n::Lang::Hi),
                "es" => Some(i18n::Lang::Es),
                "de" => Some(i18n::Lang::De),
                "fr" => Some(i18n::Lang::Fr),
                "pt" => Some(i18n::Lang::Pt),
                "ja" => Some(i18n::Lang::Ja),
                _ => None,
            };
            i += 2;
        } else if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot_out = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            if initial.is_none() {
                initial = Some(PathBuf::from(&args[i]));
            }
            i += 1;
        }
    }

    if screenshot_out.is_none() && ipc::try_send_to_existing(initial.as_deref()) {
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_transparent(true)
        .with_decorations(false);

    #[cfg(windows)]
    {
        if let Some((x, y, w, h)) = platform::active_work_area() {
            viewport = viewport
                .with_position(Pos2::new(x, y))
                .with_inner_size(Vec2::new(w, h));
        } else {
            viewport = viewport.with_maximized(true);
        }
    }
    #[cfg(not(windows))]
    {
        viewport = viewport.with_maximized(true);
    }

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let opts = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Lumiere Viewer",
        opts,
        Box::new(move |cc| {
            #[cfg(windows)]
            {
                use raw_window_handle::HasWindowHandle;
                if let Ok(handle) = cc.window_handle() {
                    if let raw_window_handle::RawWindowHandle::Win32(h) = handle.as_raw() {
                        platform::set_dark_window_brush(h.hwnd.get());
                    }
                }
            }
            install_system_font(&cc.egui_ctx);
            let mut app = LumiereNativeApp::new(initial, screenshot_out);
            if let Some(p) = app.files.get(app.index).cloned() {
                if app.current_raw.is_none() {
                    if let Ok(img) = loader::decode_image(&p) {
                        app.loader.insert_cache(p, img.clone());
                        app.current_size = img.size;
                        app.current_raw = Some(img);
                        app.rebuild_adjusted_texture(&cc.egui_ctx);
                    }
                }
            }
            if screenshot_info {
                app.show_info = true;
            }
            if let Some(l) = forced_lang {
                app.lang = l;
            }
            Ok(Box::new(app))
        }),
    )
}
