use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::f32::consts::PI;

pub fn superellipse_points(rect: Rect, exponent: f32, steps: usize) -> Vec<Pos2> {
    let c = rect.center();
    let a = (rect.width() * 0.5).max(1.0);
    let b = (rect.height() * 0.5).max(1.0);
    let p_exp = 2.0 / exponent;
    let mut pts = Vec::with_capacity(steps + 4);

    if a > b * 1.35 {
        let cap = b;
        let flat = a - cap;
        let half = (steps / 2).max(24);
        for i in 0..=half {
            let t = -PI * 0.5 + (PI * i as f32) / half as f32;
            let (ct, st) = (t.cos(), t.sin());
            let x = (c.x + flat) + cap * ct.abs().powf(p_exp).copysign(ct);
            let y = c.y + cap * st.abs().powf(p_exp).copysign(st);
            pts.push(Pos2::new(x, y));
        }
        for i in 0..=half {
            let t = PI * 0.5 + (PI * i as f32) / half as f32;
            let (ct, st) = (t.cos(), t.sin());
            let x = (c.x - flat) + cap * ct.abs().powf(p_exp).copysign(ct);
            let y = c.y + cap * st.abs().powf(p_exp).copysign(st);
            pts.push(Pos2::new(x, y));
        }
    } else {
        for i in 0..steps {
            let t = (2.0 * PI * i as f32) / steps as f32;
            let (ct, st) = (t.cos(), t.sin());
            let x = c.x + a * ct.abs().powf(p_exp).copysign(ct);
            let y = c.y + b * st.abs().powf(p_exp).copysign(st);
            pts.push(Pos2::new(x, y));
        }
    }
    pts
}

#[inline]
fn lerp_premul(top: Color32, bottom: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        (top.r() as f32 + (bottom.r() as f32 - top.r() as f32) * t).round() as u8,
        (top.g() as f32 + (bottom.g() as f32 - top.g() as f32) * t).round() as u8,
        (top.b() as f32 + (bottom.b() as f32 - top.b() as f32) * t).round() as u8,
        (top.a() as f32 + (bottom.a() as f32 - top.a() as f32) * t).round() as u8,
    )
}

pub fn draw_superellipse_panel(
    painter: &egui::Painter,
    rect: Rect,
    exponent: f32,
    top_color: Color32,
    bottom_color: Color32,
    stroke: Stroke,
    steps: usize,
) {
    let pts = superellipse_points(rect, exponent, steps);
    if pts.len() < 3 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let c = rect.center();
    mesh.colored_vertex(c, lerp_premul(top_color, bottom_color, 0.5));
    let h = rect.height().max(1.0);
    for &p in &pts {
        let t = (p.y - rect.top()) / h;
        mesh.colored_vertex(p, lerp_premul(top_color, bottom_color, t));
    }
    let n = pts.len() as u32;
    for i in 1..=n {
        let next = if i == n { 1 } else { i + 1 };
        mesh.add_triangle(0, i, next);
    }
    painter.add(mesh);
    if stroke.width > 0.0 && stroke.color.a() > 0 {
        painter.add(egui::Shape::closed_line(pts, stroke));
    }
}

// ============================================================================
// 4x4 Supersampled Software Vector Rasterizer (16 samples/pixel = QPainter AA)
// ============================================================================

const SS: usize = 4;

struct Canvas4x {
    w: usize,
    h: usize,
    /// Straight RGBA f32 [0..1] for accurate 4x4 box downsampling without halo
    buf: Vec<[f32; 4]>,
}

impl Canvas4x {
    fn new(logical_w: usize, logical_h: usize) -> Self {
        let w = logical_w * SS;
        let h = logical_h * SS;
        Self {
            w,
            h,
            buf: vec![[0.0; 4]; w * h],
        }
    }

    #[inline]
    fn blend(&mut self, x: usize, y: usize, src: [f32; 4]) {
        if x >= self.w || y >= self.h || src[3] <= 0.0 {
            return;
        }
        let dst = &mut self.buf[y * self.w + x];
        let sa = src[3];
        let inv = 1.0 - sa;
        // Premultiplied over
        dst[0] = src[0] * sa + dst[0] * inv;
        dst[1] = src[1] * sa + dst[1] * inv;
        dst[2] = src[2] * sa + dst[2] * inv;
        dst[3] = sa + dst[3] * inv;
    }

    fn rgba(r: u8, g: u8, b: u8, a: u8) -> [f32; 4] {
        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ]
    }

    fn lerp_rgba(c0: [f32; 4], c1: [f32; 4], t: f32) -> [f32; 4] {
        let t = t.clamp(0.0, 1.0);
        [
            c0[0] + (c1[0] - c0[0]) * t,
            c0[1] + (c1[1] - c0[1]) * t,
            c0[2] + (c1[2] - c0[2]) * t,
            c0[3] + (c1[3] - c0[3]) * t,
        ]
    }

    /// Analytical superellipse signed distance in 4x space for crisp fill + sheen + border
    fn draw_superellipse_button(
        &mut self,
        rect_l: Rect,
        exponent: f32,
        top: [f32; 4],
        bot: [f32; 4],
        border: [f32; 4],
        border_w: f32,
        with_sheen: bool,
    ) {
        let cx = rect_l.center().x * SS as f32;
        let cy = rect_l.center().y * SS as f32;
        let a = (rect_l.width() * 0.5) * SS as f32;
        let b = (rect_l.height() * 0.5) * SS as f32;
        let bw = border_w * SS as f32;
        let is_pill = a > b * 1.35;
        let cap = b;
        let flat = (a - cap).max(0.0);

        let top_y = rect_l.top() * SS as f32;
        let h_px = (rect_l.height() * SS as f32).max(1.0);
        let sheen_bottom = top_y + h_px * 0.44;

        for y in 0..self.h {
            let py = y as f32 + 0.5;
            let t = ((py - top_y) / h_px).clamp(0.0, 1.0);
            let fill_col = Self::lerp_rgba(top, bot, t);
            for x in 0..self.w {
                let px = x as f32 + 0.5;
                let dx = if is_pill {
                    let rx = (px - cx).abs();
                    if rx <= flat {
                        0.0
                    } else {
                        rx - flat
                    }
                } else {
                    (px - cx).abs()
                };
                let dy = (py - cy).abs();
                let rx_norm = if is_pill { cap } else { a };
                let val = (dx / rx_norm).powf(exponent) + (dy / b).powf(exponent);
                // Approximate Euclidean distance to boundary
                let d_est = (val.powf(1.0 / exponent) - 1.0) * rx_norm.min(b);

                if d_est <= 0.0 {
                    self.blend(x, y, fill_col);
                    if with_sheen && py <= sheen_bottom && d_est < -bw {
                        self.blend(x, y, [1.0, 1.0, 1.0, 0.055]);
                    }
                    if d_est >= -bw {
                        self.blend(x, y, border);
                    }
                }
            }
        }
    }

    fn draw_circle_3stop(
        &mut self,
        cx_l: f32,
        cy_l: f32,
        r_l: f32,
        top: [f32; 4],
        mid: [f32; 4],
        bot: [f32; 4],
        border: [f32; 4],
        border_w: f32,
    ) {
        let cx = cx_l * SS as f32;
        let cy = cy_l * SS as f32;
        let r = r_l * SS as f32;
        let bw = border_w * SS as f32;
        let top_y = cy - r;
        let h_px = (2.0 * r).max(1.0);

        for y in 0..self.h {
            let py = y as f32 + 0.5;
            let t = ((py - top_y) / h_px).clamp(0.0, 1.0);
            let fill = if t < 0.52 {
                Self::lerp_rgba(top, mid, t / 0.52)
            } else {
                Self::lerp_rgba(mid, bot, (t - 0.52) / 0.48)
            };
            for x in 0..self.w {
                let px = x as f32 + 0.5;
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                if dist <= r {
                    self.blend(x, y, fill);
                    if dist >= r - bw {
                        self.blend(x, y, border);
                    }
                }
            }
        }
    }

    fn fill_circle(&mut self, cx_l: f32, cy_l: f32, r_l: f32, col: [f32; 4]) {
        let cx = cx_l * SS as f32;
        let cy = cy_l * SS as f32;
        let r2 = (r_l * SS as f32).powi(2);
        let x0 = ((cx_l - r_l - 1.0) * SS as f32).max(0.0) as usize;
        let x1 = ((cx_l + r_l + 1.0) * SS as f32).min(self.w as f32) as usize;
        let y0 = ((cy_l - r_l - 1.0) * SS as f32).max(0.0) as usize;
        let y1 = ((cy_l + r_l + 1.0) * SS as f32).min(self.h as f32) as usize;
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) - cy;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) - cx;
                if dx * dx + dy * dy <= r2 {
                    self.blend(x, y, col);
                }
            }
        }
    }

    fn stroke_circle(&mut self, cx_l: f32, cy_l: f32, r_l: f32, width_l: f32, col: [f32; 4]) {
        let cx = cx_l * SS as f32;
        let cy = cy_l * SS as f32;
        let r = r_l * SS as f32;
        let hw = width_l * 0.5 * SS as f32;
        for y in 0..self.h {
            let dy = (y as f32 + 0.5) - cy;
            for x in 0..self.w {
                let dx = (x as f32 + 0.5) - cx;
                let d = (dx * dx + dy * dy).sqrt();
                if (d - r).abs() <= hw {
                    self.blend(x, y, col);
                }
            }
        }
    }

    fn draw_round_segment(&mut self, x0_l: f32, y0_l: f32, x1_l: f32, y1_l: f32, width_l: f32, col: [f32; 4]) {
        let (x0, y0) = (x0_l * SS as f32, y0_l * SS as f32);
        let (x1, y1) = (x1_l * SS as f32, y1_l * SS as f32);
        let hw = width_l * 0.5 * SS as f32;
        let hw2 = hw * hw;
        let (vx, vy) = (x1 - x0, y1 - y0);
        let len2 = vx * vx + vy * vy;

        let min_x = (x0.min(x1) - hw - 1.0).max(0.0) as usize;
        let max_x = (x0.max(x1) + hw + 1.0).min(self.w as f32) as usize;
        let min_y = (y0.min(y1) - hw - 1.0).max(0.0) as usize;
        let max_y = (y0.max(y1) + hw + 1.0).min(self.h as f32) as usize;

        for y in min_y..max_y {
            let py = y as f32 + 0.5;
            for x in min_x..max_x {
                let px = x as f32 + 0.5;
                let t = if len2 > 1e-5 {
                    (((px - x0) * vx + (py - y0) * vy) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dx = px - (x0 + vx * t);
                let dy = py - (y0 + vy * t);
                if dx * dx + dy * dy <= hw2 {
                    self.blend(x, y, col);
                }
            }
        }
    }

    fn fill_polygon(&mut self, pts_l: &[(f32, f32)], col: [f32; 4]) {
        if pts_l.len() < 3 {
            return;
        }
        let pts: Vec<(f32, f32)> = pts_l
            .iter()
            .map(|&(x, y)| (x * SS as f32, y * SS as f32))
            .collect();
        let min_x = pts.iter().map(|p| p.0).fold(f32::INFINITY, f32::min).max(0.0) as usize;
        let max_x = (pts.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max) + 1.0).min(self.w as f32) as usize;
        let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min).max(0.0) as usize;
        let max_y = (pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max) + 1.0).min(self.h as f32) as usize;

        for y in min_y..max_y {
            let py = y as f32 + 0.5;
            for x in min_x..max_x {
                let px = x as f32 + 0.5;
                let mut inside = false;
                let mut j = pts.len() - 1;
                for i in 0..pts.len() {
                    let (xi, yi) = pts[i];
                    let (xj, yj) = pts[j];
                    if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi) {
                        inside = !inside;
                    }
                    j = i;
                }
                if inside {
                    self.blend(x, y, col);
                }
            }
        }
    }

    fn fill_round_rect(&mut self, x_l: f32, y_l: f32, w_l: f32, h_l: f32, r_l: f32, col: [f32; 4]) {
        let (x0, y0) = (x_l * SS as f32, y_l * SS as f32);
        let (x1, y1) = ((x_l + w_l) * SS as f32, (y_l + h_l) * SS as f32);
        let r = r_l * SS as f32;
        for y in (y0.max(0.0) as usize)..(y1.min(self.h as f32) as usize) {
            let py = y as f32 + 0.5;
            for x in (x0.max(0.0) as usize)..(x1.min(self.w as f32) as usize) {
                let px = x as f32 + 0.5;
                let dx = (x0 + r - px).max(0.0).max(px - (x1 - r));
                let dy = (y0 + r - py).max(0.0).max(py - (y1 - r));
                if dx * dx + dy * dy <= r * r {
                    self.blend(x, y, col);
                }
            }
        }
    }

    fn stroke_round_rect(&mut self, x_l: f32, y_l: f32, w_l: f32, h_l: f32, r_l: f32, lw: f32, col: [f32; 4]) {
        let (x0, y0) = (x_l * SS as f32, y_l * SS as f32);
        let (x1, y1) = ((x_l + w_l) * SS as f32, (y_l + h_l) * SS as f32);
        let r = r_l * SS as f32;
        let hw = lw * 0.5 * SS as f32;
        for y in ((y0 - hw - 1.0).max(0.0) as usize)..((y1 + hw + 1.0).min(self.h as f32) as usize) {
            let py = y as f32 + 0.5;
            for x in ((x0 - hw - 1.0).max(0.0) as usize)..((x1 + hw + 1.0).min(self.w as f32) as usize) {
                let px = x as f32 + 0.5;
                let cx = px.clamp(x0 + r, x1 - r);
                let cy = py.clamp(y0 + r, y1 - r);
                let dist = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                if (dist - r).abs() <= hw {
                    self.blend(x, y, col);
                }
            }
        }
    }

    fn downsample(&self) -> ColorImage {
        let lw = self.w / SS;
        let lh = self.h / SS;
        let mut pixels = Vec::with_capacity(lw * lh);
        let inv = 1.0 / (SS * SS) as f32;
        for ly in 0..lh {
            for lx in 0..lw {
                let mut acc = [0.0f32; 4];
                for sy in 0..SS {
                    let row = (ly * SS + sy) * self.w;
                    for sx in 0..SS {
                        let p = self.buf[row + lx * SS + sx];
                        acc[0] += p[0];
                        acc[1] += p[1];
                        acc[2] += p[2];
                        acc[3] += p[3];
                    }
                }
                pixels.push(Color32::from_rgba_premultiplied(
                    (acc[0] * inv * 255.0).round().clamp(0.0, 255.0) as u8,
                    (acc[1] * inv * 255.0).round().clamp(0.0, 255.0) as u8,
                    (acc[2] * inv * 255.0).round().clamp(0.0, 255.0) as u8,
                    (acc[3] * inv * 255.0).round().clamp(0.0, 255.0) as u8,
                ));
            }
        }
        ColorImage {
            size: [lw, lh],
            pixels,
        }
    }
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub enum IconKind {
    Minus,
    Plus,
    Actual11,
    Prev,
    Play,
    Pause,
    Next,
    RotLeft,
    RotRight,
    Flip,
    Star(bool),
    Compare(bool),
    Crop(bool),
    Info(bool),
    Folder,
    Trash,
    Close,
}

#[derive(Hash, PartialEq, Eq)]
struct AtlasKey {
    kind: IconKind,
    hovered: bool,
    w: usize,
    h: usize,
}

pub struct HudAtlas {
    capsule: TextureHandle,
    buttons: HashMap<AtlasKey, TextureHandle>,
}

impl HudAtlas {
    pub fn build(ctx: &egui::Context, cap_w: usize, cap_h: usize) -> Self {
        let mut cap = Canvas4x::new(cap_w, cap_h);
        cap.draw_superellipse_button(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(cap_w as f32, cap_h as f32)).shrink(0.75),
            2.6,
            Canvas4x::rgba(44, 46, 54, 228),
            Canvas4x::rgba(20, 21, 26, 238),
            Canvas4x::rgba(255, 255, 255, 48),
            1.1,
            false,
        );
        let capsule = ctx.load_texture("hud_capsule", cap.downsample(), TextureOptions::LINEAR);
        Self {
            capsule,
            buttons: HashMap::new(),
        }
    }

    pub fn capsule_tex(&self) -> &TextureHandle {
        &self.capsule
    }

    fn get_or_render(&mut self, ctx: &egui::Context, kind: IconKind, hovered: bool, w: usize, h: usize) -> &TextureHandle {
        let key = AtlasKey { kind, hovered, w, h };
        if !self.buttons.contains_key(&key) {
            let img = render_button_4x(kind, hovered, w, h);
            let tex = ctx.load_texture(format!("btn_{}_{}_{}x{}", kind.u8_discriminant(), hovered, w, h), img, TextureOptions::LINEAR);
            self.buttons.insert(key, tex);
        }
        self.buttons.get(&AtlasKey { kind, hovered, w, h }).unwrap()
    }
}

impl IconKind {
    fn u8_discriminant(&self) -> u8 {
        match self {
            IconKind::Minus => 1,
            IconKind::Plus => 2,
            IconKind::Actual11 => 3,
            IconKind::Prev => 4,
            IconKind::Play => 5,
            IconKind::Pause => 6,
            IconKind::Next => 7,
            IconKind::RotLeft => 8,
            IconKind::RotRight => 9,
            IconKind::Flip => 10,
            IconKind::Star(b) => 11 + (*b as u8),
            IconKind::Compare(b) => 13 + (*b as u8),
            IconKind::Crop(b) => 15 + (*b as u8),
            IconKind::Info(b) => 17 + (*b as u8),
            IconKind::Folder => 19,
            IconKind::Trash => 20,
            IconKind::Close => 21,
        }
    }
}

fn render_button_4x(kind: IconKind, hovered: bool, w: usize, h: usize) -> ColorImage {
    let mut c4 = Canvas4x::new(w, h);
    let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(w as f32, h as f32));
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;

    match kind {
        IconKind::Close => {
            let rad = (w.min(h) as f32) * 0.5 - 0.75;
            let bg = if hovered {
                Canvas4x::rgba(220, 38, 38, 225)
            } else {
                Canvas4x::rgba(20, 20, 26, 185)
            };
            let brd = Canvas4x::rgba(255, 255, 255, if hovered { 105 } else { 48 });
            c4.draw_circle_3stop(cx, cy, rad, bg, bg, bg, brd, 1.1);
            let fg = Canvas4x::rgba(255, 255, 255, if hovered { 245 } else { 220 });
            c4.draw_round_segment(cx - 4.5, cy - 4.5, cx + 4.5, cy + 4.5, 1.8, fg);
            c4.draw_round_segment(cx + 4.5, cy - 4.5, cx - 4.5, cy + 4.5, 1.8, fg);
        }
        IconKind::Play | IconKind::Pause => {
            let rad = (w.min(h) as f32) * 0.5 - 1.0;
            let (top, mid, bot) = if hovered {
                (
                    Canvas4x::rgba(255, 255, 255, 255),
                    Canvas4x::rgba(232, 236, 242, 255),
                    Canvas4x::rgba(185, 190, 200, 255),
                )
            } else {
                (
                    Canvas4x::rgba(246, 248, 252, 255),
                    Canvas4x::rgba(206, 211, 220, 255),
                    Canvas4x::rgba(152, 158, 168, 255),
                )
            };
            c4.draw_circle_3stop(cx, cy, rad, top, mid, bot, Canvas4x::rgba(255, 255, 255, 235), 1.3);
            let fg = Canvas4x::rgba(32, 34, 40, 255);
            if matches!(kind, IconKind::Pause) {
                c4.fill_round_rect(cx - 5.0, cy - 6.0, 3.6, 12.0, 1.0, fg);
                c4.fill_round_rect(cx + 1.4, cy - 6.0, 3.6, 12.0, 1.0, fg);
            } else {
                c4.fill_polygon(&[(cx - 4.0, cy - 6.5), (cx + 7.5, cy), (cx - 4.0, cy + 6.5)], fg);
            }
        }
        IconKind::Prev | IconKind::Next => {
            let (top, bot) = if hovered {
                (Canvas4x::rgba(150, 155, 166, 240), Canvas4x::rgba(88, 92, 102, 240))
            } else {
                (Canvas4x::rgba(115, 120, 130, 225), Canvas4x::rgba(62, 66, 74, 235))
            };
            let brd = Canvas4x::rgba(255, 255, 255, if hovered { 90 } else { 55 });
            c4.draw_superellipse_button(r.shrink2(Vec2::new(1.0, 2.0)), 2.8, top, bot, brd, 1.0, false);
            let fg = Canvas4x::rgba(250, 250, 252, 255);
            let d = if matches!(kind, IconKind::Next) { 1.0 } else { -1.0 };
            c4.fill_polygon(&[(cx - 3.5 * d, cy - 5.0), (cx + 4.5 * d, cy), (cx - 3.5 * d, cy + 5.0)], fg);
        }
        _ => {
            let (top, bot) = if hovered {
                (Canvas4x::rgba(78, 82, 92, 235), Canvas4x::rgba(42, 45, 52, 240))
            } else {
                (Canvas4x::rgba(56, 59, 68, 225), Canvas4x::rgba(28, 30, 36, 235))
            };
            let brd = Canvas4x::rgba(255, 255, 255, if hovered { 78 } else { 44 });
            c4.draw_superellipse_button(r.shrink(0.5), 2.9, top, bot, brd, 1.0, true);

            let fg = Canvas4x::rgba(255, 255, 255, if hovered { 245 } else { 215 });
            match kind {
                IconKind::Minus => {
                    c4.draw_round_segment(cx - 4.5, cy, cx + 4.5, cy, 1.8, fg);
                }
                IconKind::Plus => {
                    c4.draw_round_segment(cx - 4.5, cy, cx + 4.5, cy, 1.8, fg);
                    c4.draw_round_segment(cx, cy - 4.5, cx, cy + 4.5, 1.8, fg);
                }
                IconKind::Actual11 => {
                    // Crisp vector "1:1" matching Segoe UI 9pt DemiBold
                    // Left '1'
                    c4.draw_round_segment(cx - 6.0, cy - 4.2, cx - 6.0, cy + 4.2, 1.4, fg);
                    c4.draw_round_segment(cx - 7.8, cy - 2.6, cx - 6.0, cy - 4.2, 1.3, fg);
                    // Colon ':'
                    c4.fill_circle(cx - 1.5, cy - 1.9, 0.9, fg);
                    c4.fill_circle(cx - 1.5, cy + 2.1, 0.9, fg);
                    // Right '1'
                    c4.draw_round_segment(cx + 4.5, cy - 4.2, cx + 4.5, cy + 4.2, 1.4, fg);
                    c4.draw_round_segment(cx + 2.7, cy - 2.6, cx + 4.5, cy - 4.2, 1.3, fg);
                }
                IconKind::RotLeft | IconKind::RotRight => {
                    let cw = matches!(kind, IconKind::RotRight);
                    let rad = 5.5;
                    let (start, end) = if cw { (290.0_f32, 35.0_f32) } else { (-110.0_f32, 145.0_f32) };
                    let mut prev: Option<(f32, f32)> = None;
                    for i in 0..=32 {
                        let deg = start + (end - start) * (i as f32 / 32.0);
                        let a_rad = deg.to_radians();
                        let pt = (cx + rad * a_rad.cos(), cy - rad * a_rad.sin());
                        if let Some(p0) = prev {
                            c4.draw_round_segment(p0.0, p0.1, pt.0, pt.1, 1.8, fg);
                        }
                        prev = Some(pt);
                    }
                    let tip_rad = end.to_radians();
                    let (tx, ty) = if cw {
                        (tip_rad.sin(), tip_rad.cos())
                    } else {
                        (-tip_rad.sin(), -tip_rad.cos())
                    };
                    let ax = cx + rad * tip_rad.cos();
                    let ay = cy - rad * tip_rad.sin();
                    let (nx, ny) = (-ty, tx);
                    c4.fill_polygon(
                        &[
                            (ax + tx * 3.2, ay + ty * 3.2),
                            (ax - tx * 1.4 + nx * 3.0, ay - ty * 1.4 + ny * 3.0),
                            (ax - tx * 1.4 - nx * 3.0, ay - ty * 1.4 - ny * 3.0),
                        ],
                        fg,
                    );
                }
                IconKind::Flip => {
                    c4.draw_round_segment(cx, cy - 6.0, cx, cy + 6.0, 1.4, fg);
                    c4.fill_polygon(&[(cx - 2.0, cy - 4.0), (cx - 7.0, cy), (cx - 2.0, cy + 4.0)], fg);
                    c4.fill_polygon(&[(cx + 2.0, cy - 4.0), (cx + 7.0, cy), (cx + 2.0, cy + 4.0)], fg);
                }
                IconKind::Star(active) => {
                    let col = if active { Canvas4x::rgba(250, 204, 21, 255) } else { fg };
                    let mut pts = Vec::with_capacity(10);
                    for i in 0..10 {
                        let ang = (-90.0 + i as f32 * 36.0).to_radians();
                        let r_s = if i % 2 == 0 { 6.5 } else { 2.8 };
                        pts.push((cx + r_s * ang.cos(), cy + r_s * ang.sin()));
                    }
                    if active {
                        c4.fill_polygon(&pts, col);
                    }
                    for i in 0..10 {
                        let p0 = pts[i];
                        let p1 = pts[(i + 1) % 10];
                        c4.draw_round_segment(p0.0, p0.1, p1.0, p1.1, 1.4, col);
                    }
                }
                IconKind::Compare(active) => {
                    let col = if active { Canvas4x::rgba(56, 189, 248, 255) } else { fg };
                    c4.stroke_round_rect(cx - 6.5, cy - 5.0, 5.2, 10.0, 1.2, 1.4, col);
                    c4.stroke_round_rect(cx + 1.3, cy - 5.0, 5.2, 10.0, 1.2, 1.4, col);
                }
                IconKind::Crop(active) => {
                    let col = if active { Canvas4x::rgba(56, 189, 248, 255) } else { fg };
                    c4.draw_round_segment(cx - 6.0, cy - 3.5, cx + 3.5, cy - 3.5, 1.6, col);
                    c4.draw_round_segment(cx + 3.5, cy - 3.5, cx + 3.5, cy + 6.0, 1.6, col);
                    c4.draw_round_segment(cx - 3.5, cy - 6.0, cx - 3.5, cy + 3.5, 1.6, col);
                    c4.draw_round_segment(cx - 3.5, cy + 3.5, cx + 6.0, cy + 3.5, 1.6, col);
                }
                IconKind::Info(active) => {
                    let col = if active { Canvas4x::rgba(56, 189, 248, 255) } else { fg };
                    c4.stroke_circle(cx, cy, 6.2, 1.5, col);
                    c4.fill_circle(cx, cy - 2.8, 1.1, col);
                    c4.fill_round_rect(cx - 0.9, cy - 0.6, 1.8, 4.5, 0.7, col);
                }
                IconKind::Folder => {
                    let pts = [
                        (cx - 6.0, cy - 4.0),
                        (cx - 1.5, cy - 4.0),
                        (cx + 0.5, cy - 2.0),
                        (cx + 6.0, cy - 2.0),
                        (cx + 6.0, cy + 5.0),
                        (cx - 6.0, cy + 5.0),
                    ];
                    for i in 0..pts.len() {
                        let p0 = pts[i];
                        let p1 = pts[(i + 1) % pts.len()];
                        c4.draw_round_segment(p0.0, p0.1, p1.0, p1.1, 1.4, fg);
                    }
                }
                IconKind::Trash => {
                    c4.draw_round_segment(cx - 5.5, cy - 3.5, cx + 5.5, cy - 3.5, 1.4, fg);
                    c4.draw_round_segment(cx - 2.2, cy - 5.5, cx + 2.2, cy - 5.5, 1.4, fg);
                    let pts = [
                        (cx - 4.2, cy - 3.5),
                        (cx - 3.4, cy + 5.5),
                        (cx + 3.4, cy + 5.5),
                        (cx + 4.2, cy - 3.5),
                    ];
                    for i in 0..pts.len() - 1 {
                        c4.draw_round_segment(pts[i].0, pts[i].1, pts[i + 1].0, pts[i + 1].1, 1.4, fg);
                    }
                }
                _ => {}
            }
        }
    }

    c4.downsample()
}

pub fn picasa_button(
    ui: &mut egui::Ui,
    atlas: &mut HudAtlas,
    kind: IconKind,
    size: Vec2,
    tip: &str,
    alpha: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let tex = atlas.get_or_render(ui.ctx(), kind, hovered, size.x as usize, size.y as usize);
    let tint = Color32::WHITE.linear_multiply(alpha);
    ui.painter().image(
        tex.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        tint,
    );
    if !tip.is_empty() {
        resp.clone().on_hover_text(tip)
    } else {
        resp
    }
}
