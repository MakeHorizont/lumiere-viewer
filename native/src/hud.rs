use eframe::egui::{self, Color32, Painter, Pos2, Rect, Sense, Stroke, Vec2};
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

pub fn draw_superellipse(
    painter: &Painter,
    rect: Rect,
    exponent: f32,
    fill: Color32,
    stroke: Stroke,
    steps: usize,
) {
    let pts = superellipse_points(rect, exponent, steps);
    painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
}

#[derive(Clone, Copy)]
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
    Folder,
    Trash,
    Close,
}

pub fn picasa_button(
    ui: &mut egui::Ui,
    kind: IconKind,
    size: Vec2,
    tip: &str,
    alpha: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    let a = |c: Color32| -> Color32 {
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * alpha) as u8)
    };

    match kind {
        IconKind::Close => {
            let r = rect.width().min(rect.height()) * 0.5 - 1.0;
            let bg = if hovered {
                Color32::from_rgba_unmultiplied(220, 38, 38, 225)
            } else {
                Color32::from_rgba_unmultiplied(20, 20, 26, 185)
            };
            let border = Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 105 } else { 48 });
            p.circle(rect.center(), r, a(bg), Stroke::new(1.1_f32, a(border)));
            let arm = 4.5;
            let c = rect.center();
            let fg = a(Color32::from_rgba_unmultiplied(255, 255, 255, 235));
            p.line_segment([c + Vec2::new(-arm, -arm), c + Vec2::new(arm, arm)], Stroke::new(1.8_f32, fg));
            p.line_segment([c + Vec2::new(arm, -arm), c + Vec2::new(-arm, arm)], Stroke::new(1.8_f32, fg));
        }
        IconKind::Play | IconKind::Pause => {
            let r = rect.width().min(rect.height()) * 0.5 - 1.0;
            let bg = if hovered {
                Color32::from_rgb(248, 250, 252)
            } else {
                Color32::from_rgb(212, 217, 226)
            };
            p.circle(rect.center(), r, a(bg), Stroke::new(1.3_f32, a(Color32::WHITE)));
            let c = rect.center();
            let fg = a(Color32::from_rgb(28, 30, 36));
            if matches!(kind, IconKind::Pause) {
                p.rect_filled(Rect::from_center_size(c + Vec2::new(-3.2, 0.0), Vec2::new(3.2, 11.0)), 1.0, fg);
                p.rect_filled(Rect::from_center_size(c + Vec2::new(3.2, 0.0), Vec2::new(3.2, 11.0)), 1.0, fg);
            } else {
                p.add(egui::Shape::convex_polygon(
                    vec![c + Vec2::new(-4.0, -6.2), c + Vec2::new(7.2, 0.0), c + Vec2::new(-4.0, 6.2)],
                    fg,
                    Stroke::NONE,
                ));
            }
        }
        _ => {
            let bg = if hovered {
                Color32::from_rgba_unmultiplied(68, 72, 82, 235)
            } else {
                Color32::from_rgba_unmultiplied(40, 43, 50, 225)
            };
            let border = Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 78 } else { 44 });
            draw_superellipse(p, rect.shrink(0.5), 2.9, a(bg), Stroke::new(1.0_f32, a(border)), 64);

            let c = rect.center();
            let fg = a(Color32::from_rgba_unmultiplied(245, 246, 250, if hovered { 250 } else { 220 }));
            match kind {
                IconKind::Minus => {
                    p.line_segment([c + Vec2::new(-4.5, 0.0), c + Vec2::new(4.5, 0.0)], Stroke::new(1.8_f32, fg));
                }
                IconKind::Plus => {
                    p.line_segment([c + Vec2::new(-4.5, 0.0), c + Vec2::new(4.5, 0.0)], Stroke::new(1.8_f32, fg));
                    p.line_segment([c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 4.5)], Stroke::new(1.8_f32, fg));
                }
                IconKind::Actual11 => {
                    p.text(c, egui::Align2::CENTER_CENTER, "1:1", egui::FontId::proportional(11.5), fg);
                }
                IconKind::Prev => {
                    p.add(egui::Shape::convex_polygon(
                        vec![c + Vec2::new(4.0, -5.0), c + Vec2::new(-4.5, 0.0), c + Vec2::new(4.0, 5.0)],
                        fg,
                        Stroke::NONE,
                    ));
                }
                IconKind::Next => {
                    p.add(egui::Shape::convex_polygon(
                        vec![c + Vec2::new(-4.0, -5.0), c + Vec2::new(4.5, 0.0), c + Vec2::new(-4.0, 5.0)],
                        fg,
                        Stroke::NONE,
                    ));
                }
                IconKind::RotLeft | IconKind::RotRight => {
                    let cw = matches!(kind, IconKind::RotRight);
                    let r = 5.5;
                    let mut arc = Vec::with_capacity(28);
                    let (start, end) = if cw { (-215.0_f32, 35.0_f32) } else { (395.0_f32, 145.0_f32) };
                    for i in 0..=24 {
                        let deg = start + (end - start) * (i as f32 / 24.0);
                        let rad = deg.to_radians();
                        arc.push(Pos2::new(c.x + r * rad.cos(), c.y - r * rad.sin()));
                    }
                    p.add(egui::Shape::line(arc, Stroke::new(1.7_f32, fg)));
                    let end_rad = end.to_radians();
                    let (tx, ty) = if cw {
                        (end_rad.sin(), end_rad.cos())
                    } else {
                        (-end_rad.sin(), -end_rad.cos())
                    };
                    let ax = c.x + r * end_rad.cos();
                    let ay = c.y - r * end_rad.sin();
                    let (nx, ny) = (-ty, tx);
                    let tip = Pos2::new(ax + tx * 3.0, ay + ty * 3.0);
                    let b1 = Pos2::new(ax - tx * 1.4 + nx * 2.8, ay - ty * 1.4 + ny * 2.8);
                    let b2 = Pos2::new(ax - tx * 1.4 - nx * 2.8, ay - ty * 1.4 - ny * 2.8);
                    p.add(egui::Shape::convex_polygon(vec![tip, b1, b2], fg, Stroke::NONE));
                }
                IconKind::Flip => {
                    p.line_segment([c + Vec2::new(0.0, -5.5), c + Vec2::new(0.0, 5.5)], Stroke::new(1.4_f32, fg));
                    p.add(egui::Shape::convex_polygon(
                        vec![c + Vec2::new(-2.0, -3.5), c + Vec2::new(-6.5, 0.0), c + Vec2::new(-2.0, 3.5)],
                        fg,
                        Stroke::NONE,
                    ));
                    p.add(egui::Shape::convex_polygon(
                        vec![c + Vec2::new(2.0, -3.5), c + Vec2::new(6.5, 0.0), c + Vec2::new(2.0, 3.5)],
                        fg,
                        Stroke::NONE,
                    ));
                }
                IconKind::Star(active) => {
                    let col = if active { a(Color32::from_rgb(250, 204, 21)) } else { fg };
                    let mut pts = Vec::with_capacity(10);
                    for i in 0..10 {
                        let ang = (-90.0 + i as f32 * 36.0).to_radians();
                        let r = if i % 2 == 0 { 6.2 } else { 2.7 };
                        pts.push(Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin()));
                    }
                    p.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.4_f32, col)));
                    if active {
                        p.circle_filled(c, 3.2, col);
                    }
                }
                IconKind::Compare(active) => {
                    let col = if active { a(Color32::from_rgb(56, 189, 248)) } else { fg };
                    p.rect_stroke(Rect::from_center_size(c + Vec2::new(-3.6, 0.0), Vec2::new(5.0, 9.5)), 1.0, Stroke::new(1.4_f32, col), egui::StrokeKind::Middle);
                    p.rect_stroke(Rect::from_center_size(c + Vec2::new(3.6, 0.0), Vec2::new(5.0, 9.5)), 1.0, Stroke::new(1.4_f32, col), egui::StrokeKind::Middle);
                }
                IconKind::Folder => {
                    p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(11.5, 8.0)), 1.2, Stroke::new(1.4_f32, fg), egui::StrokeKind::Middle);
                    p.line_segment([c + Vec2::new(-5.5, -3.0), c + Vec2::new(-1.0, -3.0)], Stroke::new(1.4_f32, fg));
                }
                IconKind::Trash => {
                    p.line_segment([c + Vec2::new(-5.0, -3.5), c + Vec2::new(5.0, -3.5)], Stroke::new(1.4_f32, fg));
                    p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, 1.5), Vec2::new(7.5, 8.0)), 1.0, Stroke::new(1.4_f32, fg), egui::StrokeKind::Middle);
                }
                _ => {}
            }
        }
    }

    if !tip.is_empty() {
        resp.clone().on_hover_text(tip)
    } else {
        resp
    }
}
