#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hud;
mod loader;
mod sidecar;

use eframe::egui::{
    self, Color32, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use hud::{draw_superellipse_gradient, picasa_button, IconKind};
use loader::{scan_folder, AsyncLoader};
use sidecar::{FolderStateStore, ImageState};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

struct LumiereNativeApp {
    files: Vec<PathBuf>,
    index: usize,
    loader: AsyncLoader,
    store: FolderStateStore,
    current_tex: Option<TextureHandle>,
    current_size: [usize; 2],
    compare_tex: Option<TextureHandle>,
    compare_size: [usize; 2],
    compare_active: bool,
    thumb_texs: HashMap<PathBuf, TextureHandle>,
    state: ImageState,
    fit_mode: bool,
    zoom: f32,
    pan: Vec2,
    dragging_photo: bool,
    dragging_minimap: bool,
    mini_rect: Rect,
    mini_scale: f32,
    slideshow: bool,
    last_slide: Instant,
    hud_alpha: f32,
    last_hud_activity: Instant,
    show_info: bool,
    error_msg: Option<String>,
    toast: Option<(String, Instant)>,
}

impl LumiereNativeApp {
    fn new(initial: Option<PathBuf>) -> Self {
        let mut app = Self {
            files: Vec::new(),
            index: 0,
            loader: AsyncLoader::new(256 * 1024 * 1024),
            store: FolderStateStore::new(),
            current_tex: None,
            current_size: [0, 0],
            compare_tex: None,
            compare_size: [0, 0],
            compare_active: false,
            thumb_texs: HashMap::new(),
            state: ImageState::default(),
            fit_mode: true,
            zoom: 1.0,
            pan: Vec2::ZERO,
            dragging_photo: false,
            dragging_minimap: false,
            mini_rect: Rect::NOTHING,
            mini_scale: 1.0,
            slideshow: false,
            last_slide: Instant::now(),
            hud_alpha: 1.0,
            last_hud_activity: Instant::now(),
            show_info: false,
            error_msg: None,
            toast: None,
        };
        if let Some(p) = initial {
            app.open_path(&p);
        }
        app
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn open_path(&mut self, path: &Path) {
        let (files, idx) = scan_folder(path);
        self.files = files;
        self.thumb_texs.clear();
        if self.files.is_empty() {
            self.index = 0;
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
        self.fit_mode = true;
        self.pan = Vec2::ZERO;
        self.error_msg = None;
        self.last_hud_activity = Instant::now();

        if let Some(img) = self.loader.get_cached(&path) {
            self.current_size = img.size;
            self.current_tex = None; // uploaded lazily in update()
        } else {
            self.current_size = [0, 0];
            self.current_tex = None;
            self.loader.request(path, false);
        }

        // Prefetch neighbors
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

    fn delete_current(&mut self) {
        if self.files.is_empty() {
            return;
        }
        let target = self.files[self.index].clone();
        if let Err(e) = std::fs::remove_file(&target) {
            self.show_toast(format!("Delete failed: {}", e));
            return;
        }
        self.files.remove(self.index);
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
                            self.current_tex = Some(ctx.load_texture(
                                "current_photo",
                                img,
                                TextureOptions::LINEAR,
                            ));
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

    fn handle_keys(&mut self, ctx: &egui::Context) {
        let mut open_picker = false;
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
                        egui::Key::Escape => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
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
                        egui::Key::C => {
                            if !self.compare_active {
                                if let Some(tex) = self.current_tex.clone() {
                                    self.compare_tex = Some(tex);
                                    self.compare_size = self.current_size;
                                    self.compare_active = true;
                                }
                            } else {
                                self.compare_active = false;
                                self.compare_tex = None;
                            }
                        }
                        egui::Key::S => {
                            self.slideshow = !self.slideshow;
                            self.last_slide = Instant::now();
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
                        egui::Key::I => {
                            self.show_info = !self.show_info;
                        }
                        egui::Key::Delete => self.delete_current(),
                        egui::Key::O if modifiers.ctrl => {
                            open_picker = true;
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
        self.poll_loader(ctx);
        self.handle_keys(ctx);

        if self.slideshow && self.last_slide.elapsed() >= Duration::from_secs(3) {
            self.last_slide = Instant::now();
            if !self.files.is_empty() {
                self.go_to((self.index + 1) % self.files.len());
            }
        }

        let screen_rect = ctx.screen_rect();
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let in_bottom = pointer_pos.map(|p| p.y >= screen_rect.bottom() - 160.0).unwrap_or(false);
        if in_bottom {
            self.last_hud_activity = Instant::now();
        }
        let target_alpha = if in_bottom || self.last_hud_activity.elapsed() < Duration::from_millis(2200) || self.files.is_empty() {
            1.0
        } else {
            0.0
        };
        self.hud_alpha += (target_alpha - self.hud_alpha) * 0.2;
        if (target_alpha - self.hud_alpha).abs() > 0.01 {
            ctx.request_repaint();
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_black_alpha(195)))
            .show(ctx, |ui| {
                let stage = ui.max_rect();
                let right_stage = if self.compare_active {
                    let half = stage.width() * 0.5;
                    let left = Rect::from_min_max(stage.min, Pos2::new(stage.min.x + half - 2.0, stage.max.y));
                    if let Some(ctex) = &self.compare_tex {
                        let cw = self.compare_size[0] as f32;
                        let ch = self.compare_size[1] as f32;
                        if cw > 0.0 && ch > 0.0 {
                            let scale = ((left.width() - 24.0) / cw).min((left.height() - 24.0) / ch).min(1.0);
                            let crect = Rect::from_center_size(left.center(), Vec2::new(cw * scale, ch * scale));
                            ui.painter().image(ctex.id(), crect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        }
                    }
                    Rect::from_min_max(Pos2::new(stage.min.x + half + 2.0, stage.min.y), stage.max)
                } else {
                    stage
                };

                if self.fit_mode {
                    self.zoom = self.compute_fit_zoom(right_stage);
                }

                // Wheel zoom to cursor
                let scroll = ctx.input(|i| i.raw_scroll_delta.y);
                if scroll.abs() > 0.1 && self.current_tex.is_some() {
                    let factor = if scroll > 0.0 { 1.15 } else { 1.0 / 1.15 };
                    let old_z = self.zoom;
                    let new_z = (old_z * factor).clamp(0.05, 20.0);
                    let anchor = pointer_pos.unwrap_or(right_stage.center());
                    let rel = anchor - right_stage.center() - self.pan;
                    self.pan = anchor - right_stage.center() - rel * (new_z / old_z);
                    self.zoom = new_z;
                    self.fit_mode = false;
                }

                let ts = self.transformed_size();
                let img_rect = Rect::from_center_size(right_stage.center() + self.pan, ts * self.zoom);

                if let Some(tex) = &self.current_tex {
                    // Drop shadow
                    ui.painter().rect_filled(img_rect.translate(Vec2::new(4.0, 6.0)), 0.0, Color32::from_black_alpha(110));
                    let uv = if self.state.flip_h {
                        Rect::from_min_max(Pos2::new(1.0, 0.0), Pos2::new(0.0, 1.0))
                    } else {
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
                    };
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    mesh.add_rect_with_uv(img_rect, uv, Color32::WHITE);
                    if self.state.rotation != 0 {
                        let rot = egui::emath::Rot2::from_angle((self.state.rotation as f32).to_radians());
                        let c = img_rect.center();
                        for v in &mut mesh.vertices {
                            v.pos = c + rot * (v.pos - c);
                        }
                    }
                    ui.painter().add(mesh);
                } else if let Some(err) = &self.error_msg {
                    ui.painter().text(right_stage.center(), egui::Align2::CENTER_CENTER, err, egui::FontId::proportional(15.0), Color32::LIGHT_GRAY);
                }

                // Minimap when zoomed beyond viewport
                if ts.x * self.zoom > right_stage.width() + 4.0 || ts.y * self.zoom > right_stage.height() + 4.0 {
                    let mscale = (128.0 / ts.x.max(1.0)).min(128.0 / ts.y.max(1.0));
                    let msize = ts * mscale;
                    let mpos = Pos2::new(right_stage.right() - msize.x - 18.0, (right_stage.bottom() - msize.y - 98.0).max(60.0));
                    self.mini_rect = Rect::from_min_size(mpos, msize);
                    self.mini_scale = mscale;
                    ui.painter().rect(self.mini_rect.expand(2.0), 0.0, Color32::from_black_alpha(180), Stroke::new(1.0_f32, Color32::from_white_alpha(80)), egui::StrokeKind::Outside);
                    if let Some(tex) = &self.current_tex {
                        ui.painter().image(tex.id(), self.mini_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                } else {
                    self.mini_rect = Rect::NOTHING;
                }

                // Free drag / minimap drag / click-empty-to-close
                let stage_resp = ui.interact(right_stage, ui.id().with("stage"), Sense::click_and_drag());
                if stage_resp.drag_started() {
                    if let Some(p) = pointer_pos {
                        if self.mini_rect.is_positive() && self.mini_rect.contains(p) {
                            self.dragging_minimap = true;
                        } else if img_rect.contains(p) {
                            self.dragging_photo = true;
                        }
                    }
                }
                if stage_resp.dragged() {
                    if self.dragging_minimap {
                        if let Some(p) = pointer_pos {
                            let rel = (p - self.mini_rect.center()) / self.mini_scale;
                            self.pan = -rel * self.zoom;
                        }
                    } else if self.dragging_photo {
                        self.pan += stage_resp.drag_delta();
                    }
                }
                if stage_resp.drag_stopped() {
                    self.dragging_photo = false;
                    self.dragging_minimap = false;
                }
                if stage_resp.clicked() {
                    if let Some(p) = pointer_pos {
                        if !img_rect.contains(p) && !self.mini_rect.contains(p) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                }
                if stage_resp.double_clicked() {
                    self.fit_mode = !self.fit_mode;
                    if !self.fit_mode {
                        self.zoom = 1.0;
                    }
                    self.pan = Vec2::ZERO;
                }

                // Floating Close & Bottom Picasa Capsule
                if self.hud_alpha > 0.02 {
                    let close_rect = Rect::from_min_size(Pos2::new(stage.right() - 46.0, 16.0), Vec2::splat(30.0));
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(close_rect), |ui| {
                        if picasa_button(ui, IconKind::Close, Vec2::splat(30.0), "Close (Esc)", self.hud_alpha).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });

                    // Caption + Capsule (exact match to Python/Picasa glass bar)
                    let cap_w = 576.0_f32.min(stage.width() - 32.0);
                    let dock_h = if self.files.len() > 1 { 88.0 } else { 66.0 };
                    let dock_rect = Rect::from_center_size(
                        Pos2::new(stage.center().x, stage.bottom() - dock_h * 0.5 - 14.0),
                        Vec2::new(680.0_f32.min(stage.width() - 32.0), dock_h),
                    );
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(dock_rect), |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(p) = self.files.get(self.index) {
                                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                                let cap = format!("{} ({} x {})  ·  {} / {}", name, self.current_size[0], self.current_size[1], self.index + 1, self.files.len());
                                ui.label(egui::RichText::new(cap).size(12.0).color(Color32::from_rgba_unmultiplied(255, 255, 255, (230.0 * self.hud_alpha) as u8)));
                            }
                            let bar_rect = Rect::from_center_size(Pos2::new(dock_rect.center().x, ui.cursor().top() + 26.0), Vec2::new(cap_w, 50.0));
                            draw_superellipse_gradient(
                                ui.painter(),
                                bar_rect,
                                2.6,
                                Color32::from_rgba_unmultiplied(44, 46, 54, (228.0 * self.hud_alpha) as u8),
                                Color32::from_rgba_unmultiplied(20, 21, 26, (238.0 * self.hud_alpha) as u8),
                                Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(255, 255, 255, (52.0 * self.hud_alpha) as u8)),
                                128,
                            );
                            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(bar_rect.shrink2(Vec2::new(12.0, 5.0))), |ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if picasa_button(ui, IconKind::Minus, Vec2::new(30.0, 30.0), "Zoom Out", self.hud_alpha).clicked() {
                                        self.fit_mode = false;
                                        self.zoom = (self.zoom / 1.25).max(0.05);
                                    }
                                    if picasa_button(ui, IconKind::Plus, Vec2::new(30.0, 30.0), "Zoom In", self.hud_alpha).clicked() {
                                        self.fit_mode = false;
                                        self.zoom = (self.zoom * 1.25).min(20.0);
                                    }
                                    if picasa_button(ui, IconKind::Actual11, Vec2::new(34.0, 30.0), "1:1 (1)", self.hud_alpha).clicked() {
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
                                                .color(Color32::from_rgba_unmultiplied(203, 213, 225, (240.0 * self.hud_alpha) as u8)),
                                        ),
                                    );
                                    if picasa_button(ui, IconKind::Prev, Vec2::new(34.0, 30.0), "Previous", self.hud_alpha).clicked() && !self.files.is_empty() {
                                        let prev = (self.index + self.files.len() - 1) % self.files.len();
                                        self.go_to(prev);
                                    }
                                    let play_kind = if self.slideshow { IconKind::Pause } else { IconKind::Play };
                                    if picasa_button(ui, play_kind, Vec2::new(38.0, 38.0), "Slideshow (S)", self.hud_alpha).clicked() {
                                        self.slideshow = !self.slideshow;
                                        self.last_slide = Instant::now();
                                    }
                                    if picasa_button(ui, IconKind::Next, Vec2::new(34.0, 30.0), "Next", self.hud_alpha).clicked() && !self.files.is_empty() {
                                        self.go_to((self.index + 1) % self.files.len());
                                    }
                                    if picasa_button(ui, IconKind::RotLeft, Vec2::new(32.0, 30.0), "Rotate Left ([)", self.hud_alpha).clicked() {
                                        self.state.rotation = (self.state.rotation - 90).rem_euclid(360);
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if picasa_button(ui, IconKind::RotRight, Vec2::new(32.0, 30.0), "Rotate Right (])", self.hud_alpha).clicked() {
                                        self.state.rotation = (self.state.rotation + 90).rem_euclid(360);
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if picasa_button(ui, IconKind::Flip, Vec2::new(32.0, 30.0), "Flip (H)", self.hud_alpha).clicked() {
                                        self.state.flip_h = !self.state.flip_h;
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if picasa_button(ui, IconKind::Star(self.state.starred), Vec2::new(32.0, 30.0), "Star (B)", self.hud_alpha).clicked() {
                                        self.state.starred = !self.state.starred;
                                        if let Some(p) = self.files.get(self.index) { self.store.set(p, self.state.clone()); }
                                    }
                                    if picasa_button(ui, IconKind::Compare(self.compare_active), Vec2::new(32.0, 30.0), "Compare (C)", self.hud_alpha).clicked() {
                                        if !self.compare_active {
                                            if let Some(t) = self.current_tex.clone() {
                                                self.compare_tex = Some(t);
                                                self.compare_size = self.current_size;
                                                self.compare_active = true;
                                            }
                                        } else {
                                            self.compare_active = false;
                                            self.compare_tex = None;
                                        }
                                    }
                                    if picasa_button(ui, IconKind::Crop(false), Vec2::new(32.0, 30.0), "Crop (Python build)", self.hud_alpha).clicked() {
                                        self.show_toast("Crop available in Python build (run_viewer.bat)");
                                    }
                                    if picasa_button(ui, IconKind::Info(self.show_info), Vec2::new(32.0, 30.0), "Info (I)", self.hud_alpha).clicked() {
                                        self.show_info = !self.show_info;
                                    }
                                    if picasa_button(ui, IconKind::Folder, Vec2::new(32.0, 30.0), "Open (Ctrl+O)", self.hud_alpha).clicked() {
                                        if let Some(p) = rfd::FileDialog::new().pick_file() {
                                            self.open_path(&p);
                                        }
                                    }
                                    if picasa_button(ui, IconKind::Trash, Vec2::new(32.0, 30.0), "Delete (Del)", self.hud_alpha).clicked() {
                                        self.delete_current();
                                    }
                                });
                            });
                        });
                    });
                }

                if self.show_info {
                    if let Some(p) = self.files.get(self.index) {
                        let info_rect = Rect::from_min_max(Pos2::new(stage.right() - 280.0, 64.0), Pos2::new(stage.right() - 16.0, 210.0));
                        draw_superellipse_gradient(
                            ui.painter(),
                            info_rect,
                            3.0,
                            Color32::from_rgba_unmultiplied(24, 25, 32, 232),
                            Color32::from_rgba_unmultiplied(16, 17, 22, 238),
                            Stroke::new(1.0_f32, Color32::from_white_alpha(32)),
                            64,
                        );
                        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(info_rect.shrink(14.0)), |ui| {
                            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                            let sz = std::fs::metadata(p).map(|m| m.len() / 1024).unwrap_or(0);
                            ui.label(egui::RichText::new("Image Info").strong().size(13.5).color(Color32::WHITE));
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new(format!("File: {}", name)).size(12.0).color(Color32::LIGHT_GRAY));
                            ui.label(egui::RichText::new(format!("Dimensions: {} x {}", self.current_size[0], self.current_size[1])).size(12.0).color(Color32::LIGHT_GRAY));
                            ui.label(egui::RichText::new(format!("Size: {} KB", sz)).size(12.0).color(Color32::LIGHT_GRAY));
                        });
                    }
                }

                if let Some((msg, ts_t)) = &self.toast {
                    if ts_t.elapsed() < Duration::from_secs(2) {
                        ui.painter().text(Pos2::new(stage.center().x, 28.0), egui::Align2::CENTER_CENTER, msg, egui::FontId::proportional(13.0), Color32::WHITE);
                    }
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let initial = std::env::args_os().nth(1).map(PathBuf::from);
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Lumiere Viewer",
        opts,
        Box::new(move |_cc| Ok(Box::new(LumiereNativeApp::new(initial)))),
    )
}
