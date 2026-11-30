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

pub fn draw_superellipse_gradient(
    painter: &Painter,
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

fn draw_circle_gradient(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    top_color: Color32,
    mid_color: Color32,
    bottom_color: Color32,
    stroke: Stroke,
) {
    let steps = 72usize;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, mid_color);
    let mut ring = Vec::with_capacity(steps);
    for i in 0..steps {
        let ang = (2.0 * PI * i as f32) / steps as f32;
        let p = Pos2::new(center.x + radius * ang.cos(), center.y + radius * ang.sin());
        let t = (p.y - (center.y - radius)) / (2.0 * radius).max(1.0);
        let col = if t < 0.52 {
            lerp_premul(top_color, mid_color, t / 0.52)
        } else {
            lerp_premul(mid_color, bottom_color, (t - 0.52) / 0.48)
        };
        mesh.colored_vertex(p, col);
        ring.push(p);
    }
    for i in 1..=(steps as u32) {
        let next = if i == steps as u32 { 1 } else { i + 1 };
        mesh.add_triangle(0, i, next);
    }
    painter.add(mesh);
    if stroke.width > 0.0 && stroke.color.a() > 0 {
        painter.add(egui::Shape::closed_line(ring, stroke));
    }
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
    Crop(bool),
    Info(bool),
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
    let a = |c: Color32| -> Color32 { c.linear_multiply(alpha) };

    match kind {
        IconKind::Close => {
            let r = rect.width().min(rect.height()) * 0.5 - 0.75;
            let bg = if hovered {
                Color32::from_rgba_unmultiplied(220, 38, 38, 225)
            } else {
                Color32::from_rgba_unmultiplied(20, 20, 26, 185)
            };
            let border =
                Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 105 } else { 48 });
            p.circle(rect.center(), r, a(bg), Stroke::new(1.1_f32, a(border)));
            let arm = 4.5;
            let c = rect.center();
            let fg = a(Color32::from_rgba_unmultiplied(
                255,
                255,
                255,
                if hovered { 245 } else { 220 },
            ));
            p.line_segment(
                [c + Vec2::new(-arm, -arm), c + Vec2::new(arm, arm)],
                Stroke::new(1.8_f32, fg),
            );
            p.line_segment(
                [c + Vec2::new(arm, -arm), c + Vec2::new(-arm, arm)],
                Stroke::new(1.8_f32, fg),
            );
        }
        IconKind::Play | IconKind::Pause => {
            let r = rect.width().min(rect.height()) * 0.5 - 1.0;
            let (top, mid, bot) = if hovered {
                (
                    Color32::from_rgb(255, 255, 255),
                    Color32::from_rgb(232, 236, 242),
                    Color32::from_rgb(185, 190, 200),
                )
            } else {
                (
                    Color32::from_rgb(246, 248, 252),
                    Color32::from_rgb(206, 211, 220),
                    Color32::from_rgb(152, 158, 168),
                )
            };
            draw_circle_gradient(
                p,
                rect.center(),
                r,
                a(top),
                a(mid),
                a(bot),
                Stroke::new(
                    1.3_f32,
                    a(Color32::from_rgba_unmultiplied(255, 255, 255, 235)),
                ),
            );
            let c = rect.center();
            let fg = a(Color32::from_rgb(32, 34, 40));
            if matches!(kind, IconKind::Pause) {
                p.rect_filled(
                    Rect::from_center_size(c + Vec2::new(-3.2, 0.0), Vec2::new(3.6, 12.0)),
                    1.0,
                    fg,
                );
                p.rect_filled(
                    Rect::from_center_size(c + Vec2::new(3.2, 0.0), Vec2::new(3.6, 12.0)),
                    1.0,
                    fg,
                );
            } else {
                p.add(egui::Shape::convex_polygon(
                    vec![
                        c + Vec2::new(-4.0, -6.5),
                        c + Vec2::new(7.5, 0.0),
                        c + Vec2::new(-4.0, 6.5),
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
        }
        IconKind::Prev | IconKind::Next => {
            let (top, bot) = if hovered {
                (
                    Color32::from_rgba_unmultiplied(150, 155, 166, 240),
                    Color32::from_rgba_unmultiplied(88, 92, 102, 240),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(115, 120, 130, 225),
                    Color32::from_rgba_unmultiplied(62, 66, 74, 235),
                )
            };
            let border =
                Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 90 } else { 55 });
            // Exact match to picasa_hud.py: r.adjusted(1, 2, -1, -2) -> shorter height
            draw_superellipse_gradient(
                p,
                rect.shrink2(Vec2::new(1.0, 2.0)),
                2.8,
                a(top),
                a(bot),
                Stroke::new(1.0_f32, a(border)),
                64,
            );

            let c = rect.center();
            let fg = a(Color32::from_rgb(250, 250, 252));
            let d = if matches!(kind, IconKind::Next) {
                1.0
            } else {
                -1.0
            };
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(-3.5 * d, -5.0),
                    c + Vec2::new(4.5 * d, 0.0),
                    c + Vec2::new(-3.5 * d, 5.0),
                ],
                fg,
                Stroke::NONE,
            ));
        }
        _ => {
            let (top, bot) = if hovered {
                (
                    Color32::from_rgba_unmultiplied(78, 82, 92, 235),
                    Color32::from_rgba_unmultiplied(42, 45, 52, 240),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(56, 59, 68, 225),
                    Color32::from_rgba_unmultiplied(28, 30, 36, 235),
                )
            };
            let border =
                Color32::from_rgba_unmultiplied(255, 255, 255, if hovered { 78 } else { 44 });
            draw_superellipse_gradient(
                p,
                rect.shrink(0.5),
                2.9,
                a(top),
                a(bot),
                Stroke::new(1.0_f32, a(border)),
                64,
            );

            let sheen = Rect::from_min_max(
                Pos2::new(rect.left() + 2.5, rect.top() + 1.5),
                Pos2::new(rect.right() - 2.5, rect.top() + rect.height() * 0.43),
            );
            draw_superellipse_gradient(
                p,
                sheen,
                2.8,
                a(Color32::from_rgba_unmultiplied(
                    255,
                    255,
                    255,
                    if hovered { 22 } else { 14 },
                )),
                a(Color32::from_rgba_unmultiplied(255, 255, 255, 0)),
                Stroke::NONE,
                32,
            );

            let c = rect.center();
            let fg = a(Color32::from_rgba_unmultiplied(
                255,
                255,
                255,
                if hovered { 245 } else { 215 },
            ));
            match kind {
                IconKind::Minus => {
                    p.line_segment(
                        [c + Vec2::new(-4.5, 0.0), c + Vec2::new(4.5, 0.0)],
                        Stroke::new(1.8_f32, fg),
                    );
                }
                IconKind::Plus => {
                    p.line_segment(
                        [c + Vec2::new(-4.5, 0.0), c + Vec2::new(4.5, 0.0)],
                        Stroke::new(1.8_f32, fg),
                    );
                    p.line_segment(
                        [c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 4.5)],
                        Stroke::new(1.8_f32, fg),
                    );
                }
                IconKind::Actual11 => {
                    p.text(
                        c,
                        egui::Align2::CENTER_CENTER,
                        "1:1",
                        egui::FontId::proportional(11.5),
                        fg,
                    );
                }
                IconKind::RotLeft | IconKind::RotRight => {
                    let cw = matches!(kind, IconKind::RotRight);
                    let r = 5.5;
                    let mut arc = Vec::with_capacity(36);
                    let (start, end) = if cw {
                        (290.0_f32, 35.0_f32)
                    } else {
                        (-110.0_f32, 145.0_f32)
                    };
                    for i in 0..=32 {
                        let deg = start + (end - start) * (i as f32 / 32.0);
                        let rad = deg.to_radians();
                        arc.push(Pos2::new(c.x + r * rad.cos(), c.y - r * rad.sin()));
                    }
                    p.add(egui::Shape::line(arc, Stroke::new(1.8_f32, fg)));
                    let tip_rad = end.to_radians();
                    let (tx, ty) = if cw {
                        (tip_rad.sin(), tip_rad.cos())
                    } else {
                        (-tip_rad.sin(), -tip_rad.cos())
                    };
                    let ax = c.x + r * tip_rad.cos();
                    let ay = c.y - r * tip_rad.sin();
                    let (nx, ny) = (-ty, tx);
                    let tip = Pos2::new(ax + tx * 3.2, ay + ty * 3.2);
                    let b1 = Pos2::new(ax - tx * 1.4 + nx * 3.0, ay - ty * 1.4 + ny * 3.0);
                    let b2 = Pos2::new(ax - tx * 1.4 - nx * 3.0, ay - ty * 1.4 - ny * 3.0);
                    p.add(egui::Shape::convex_polygon(
                        vec![tip, b1, b2],
                        fg,
                        Stroke::NONE,
                    ));
                }
                IconKind::Flip => {
                    // Exact match to picasa_hud.py _paint_flip
                    p.line_segment(
                        [c + Vec2::new(0.0, -6.0), c + Vec2::new(0.0, 6.0)],
                        Stroke::new(1.4_f32, fg),
                    );
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            c + Vec2::new(-2.0, -4.0),
                            c + Vec2::new(-7.0, 0.0),
                            c + Vec2::new(-2.0, 4.0),
                        ],
                        fg,
                        Stroke::NONE,
                    ));
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            c + Vec2::new(2.0, -4.0),
                            c + Vec2::new(7.0, 0.0),
                            c + Vec2::new(2.0, 4.0),
                        ],
                        fg,
                        Stroke::NONE,
                    ));
                }
                IconKind::Star(active) => {
                    let col = if active {
                        a(Color32::from_rgb(250, 204, 21))
                    } else {
                        fg
                    };
                    let mut pts = Vec::with_capacity(10);
                    for i in 0..10 {
                        let ang = (-90.0 + i as f32 * 36.0).to_radians();
                        let r = if i % 2 == 0 { 6.5 } else { 2.8 };
                        pts.push(Pos2::new(c.x + r * ang.cos(), c.y + r * ang.sin()));
                    }
                    p.add(egui::Shape::closed_line(pts, Stroke::new(1.4_f32, col)));
                    if active {
                        p.circle_filled(c, 3.2, col);
                    }
                }
                IconKind::Compare(active) => {
                    let col = if active {
                        a(Color32::from_rgb(56, 189, 248))
                    } else {
                        fg
                    };
                    p.rect_stroke(
                        Rect::from_center_size(c + Vec2::new(-3.9, 0.0), Vec2::new(5.2, 10.0)),
                        1.2,
                        Stroke::new(1.4_f32, col),
                        egui::StrokeKind::Middle,
                    );
                    p.rect_stroke(
                        Rect::from_center_size(c + Vec2::new(3.9, 0.0), Vec2::new(5.2, 10.0)),
                        1.2,
                        Stroke::new(1.4_f32, col),
                        egui::StrokeKind::Middle,
                    );
                }
                IconKind::Crop(active) => {
                    // Exact match to picasa_hud.py _paint_crop (continuous polylines)
                    let col = if active {
                        a(Color32::from_rgb(56, 189, 248))
                    } else {
                        fg
                    };
                    let s = Stroke::new(1.6_f32, col);
                    p.add(egui::Shape::line(
                        vec![
                            c + Vec2::new(-6.0, -3.5),
                            c + Vec2::new(3.5, -3.5),
                            c + Vec2::new(3.5, 6.0),
                        ],
                        s,
                    ));
                    p.add(egui::Shape::line(
                        vec![
                            c + Vec2::new(-3.5, -6.0),
                            c + Vec2::new(-3.5, 3.5),
                            c + Vec2::new(6.0, 3.5),
                        ],
                        s,
                    ));
                }
                IconKind::Info(active) => {
                    let col = if active {
                        a(Color32::from_rgb(56, 189, 248))
                    } else {
                        fg
                    };
                    p.circle_stroke(c, 6.2, Stroke::new(1.5_f32, col));
                    p.circle_filled(c + Vec2::new(0.0, -2.8), 1.1, col);
                    p.rect_filled(
                        Rect::from_center_size(c + Vec2::new(0.0, 1.65), Vec2::new(1.8, 4.5)),
                        0.7,
                        col,
                    );
                }
                IconKind::Folder => {
                    // Exact match to picasa_hud.py _paint_folder (notched folder tab)
                    p.add(egui::Shape::closed_line(
                        vec![
                            c + Vec2::new(-6.0, -4.0),
                            c + Vec2::new(-1.5, -4.0),
                            c + Vec2::new(0.5, -2.0),
                            c + Vec2::new(6.0, -2.0),
                            c + Vec2::new(6.0, 5.0),
                            c + Vec2::new(-6.0, 5.0),
                        ],
                        Stroke::new(1.4_f32, fg),
                    ));
                }
                IconKind::Trash => {
                    // Exact match to picasa_hud.py _paint_trash (trapezoid bin + lid + handle)
                    let s = Stroke::new(1.4_f32, fg);
                    p.line_segment([c + Vec2::new(-5.5, -3.5), c + Vec2::new(5.5, -3.5)], s);
                    p.line_segment([c + Vec2::new(-2.2, -5.5), c + Vec2::new(2.2, -5.5)], s);
                    p.add(egui::Shape::line(
                        vec![
                            c + Vec2::new(-4.2, -3.5),
                            c + Vec2::new(-3.4, 5.5),
                            c + Vec2::new(3.4, 5.5),
                            c + Vec2::new(4.2, -3.5),
                        ],
                        s,
                    ));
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
