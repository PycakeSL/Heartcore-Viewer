//! The background of the login and of the loading screens without a last
//! view: the brand gradient over the whole sky, red at the top and black at
//! the horizon, a few twinkling stars and mountain silhouettes. Drawn with
//! egui meshes: a few hundred vertices, no textures.

use crate::theme::Palette;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Pos2, Rect, Shape};

fn v(pos: Pos2, color: Color32) -> Vertex {
    Vertex { pos, uv: WHITE_UV, color }
}

/// Additive light: premultiplied color with zero alpha adds to what is below.
fn glow(c: Color32, k: f32) -> Color32 {
    let k = k.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied((c.r() as f32 * k) as u8, (c.g() as f32 * k) as u8, (c.b() as f32 * k) as u8, 0)
}

/// Deterministic pseudo-random in 0..1.
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Vertical gradient quad.
fn gradient(mesh: &mut Mesh, r: Rect, top: Color32, bottom: Color32) {
    let i = mesh.vertices.len() as u32;
    mesh.vertices.push(v(r.left_top(), top));
    mesh.vertices.push(v(r.right_top(), top));
    mesh.vertices.push(v(r.right_bottom(), bottom));
    mesh.vertices.push(v(r.left_bottom(), bottom));
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Paint the background over `rect`; `t` = time in seconds, `alpha` fades it.
pub fn paint(painter: &egui::Painter, p: &Palette, rect: Rect, t: f32, alpha: f32) {
    painter.extend(shapes(p, rect, t, alpha, false));
}

/// The background as a frosted pane shows it: the same sky at the same
/// moment, out of focus (no stars, the ridgelines feathered). The cards of the login screen
/// draw it under their tint: the blur of the in-world windows only knows the
/// 3D scene, and there is none behind them.
pub fn frosted(p: &Palette, rect: Rect, t: f32) -> Vec<Shape> {
    shapes(p, rect, t, 1.0, true)
}

/// Where the brand gradient starts at the top of the sky: under its full
/// red, so that the logo and the texts read on it.
const SKY_TOP: f32 = 0.42;
/// How far down the sky it has reached black, a fraction of the height.
const HORIZON: f32 = 0.78;

/// Shared login glass: a softened sky under the skin's lighter panel tint.
pub const LOGIN_TINT: f32 = 0.56;

/// The sky shown through a login card, with its own lights and panel tint.
pub fn frosted_pane(p: &Palette, screen: Rect, t: f32, pane: Rect, lights: Vec<Shape>) -> Vec<Shape> {
    let mut out = frosted(p, screen, t);
    out.extend(lights);
    let alpha = (f32::from(p.panel_alpha) * LOGIN_TINT) as u8;
    out.push(Shape::rect_filled(
        pane,
        0.0,
        Color32::from_rgba_unmultiplied(p.panel.r(), p.panel.g(), p.panel.b(), alpha),
    ));
    out
}

/// The sky, its stars (none when `soft`, out of focus) and the ridgelines.
fn shapes(p: &Palette, rect: Rect, t: f32, alpha: f32, soft: bool) -> Vec<Shape> {
    let mut out = Vec::new();
    let a = alpha.clamp(0.0, 1.0);
    let (w, h) = (rect.width(), rect.height());
    let fade = |c: Color32| c.gamma_multiply(a);

    // ---- sky
    let mut sky = Mesh::default();
    let mid = Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + h * HORIZON));
    gradient(&mut sky, mid, fade(p.brand_at(SKY_TOP)), fade(p.brand_dark));
    let ground = Rect::from_min_max(mid.left_bottom(), rect.max);
    gradient(&mut sky, ground, fade(p.brand_dark), fade(p.brand_dark));
    out.push(Shape::mesh(sky));

    // ---- stars (upper sky), twinkling
    let stars = if soft { 0 } else { 170u32 };
    for i in 0..stars {
        let x = rect.left() + hash(i * 3) * w;
        let y = rect.top() + hash(i * 3 + 1).powf(1.6) * h * 0.72;
        let s = 0.5 + hash(i * 3 + 2) * 1.2;
        let tw = 0.55 + 0.45 * (t * (0.6 + hash(i + 977) * 1.8) + hash(i + 31) * std::f32::consts::TAU).sin();
        out.push(Shape::circle_filled(Pos2::new(x, y), s, glow(p.on_brand, 0.45 * tw * a)));
    }

    // ---- mountains: two ridgelines (far lighter, near darker)
    let ridge = |out: &mut Vec<Shape>, seed: f32, base: f32, amp: f32, color: Color32| {
        let mut m = Mesh::default();
        const R: usize = 192;
        // out of focus, the crest fades in over this height; in focus over
        // about a pixel, as an antialiased edge (egui does not smooth the
        // edges of a mesh: the crests showed stair steps)
        let feather = if soft { h * 0.035 } else { 0.6 };
        for s in 0..=R {
            let u = s as f32 / R as f32;
            let x = rect.left() + u * w;
            let n = (u * 3.1 + seed).sin() * 0.5
                + (u * 7.3 + seed * 2.0).sin() * 0.28
                + (u * 17.0 + seed * 3.0).sin() * 0.12
                + ((u * 41.0 + seed).sin() * 0.06);
            let height = 0.5 + 0.5 * n;
            let y = rect.top() + (base - amp * height) * h;
            m.vertices.push(v(Pos2::new(x, y - feather), Color32::TRANSPARENT));
            m.vertices.push(v(Pos2::new(x, y + feather), color));
            m.vertices.push(v(Pos2::new(x, rect.bottom().max(y + feather)), color));
        }
        for s in 0..R as u32 {
            let i = s * 3;
            for r in 0..2 {
                m.add_triangle(i + r, i + 3 + r, i + r + 1);
                m.add_triangle(i + r + 1, i + 3 + r, i + 4 + r);
            }
        }
        out.push(Shape::mesh(m));
    };
    ridge(&mut out, 0.7, 0.86, 0.16, fade(p.brand_at(0.88)));
    ridge(&mut out, 2.9, 0.93, 0.13, fade(p.brand_at(0.96)));
    out
}

/// Soft radial light (additive): `intensity` at the center fading to zero
/// at `radius`, smooth (no visible rings).
pub fn radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32, intensity: f32) {
    painter.add(radial_glow_shape(center, radius, color, intensity));
}

/// `radial_glow` as a shape, for a caller that orders its own shapes.
pub fn radial_glow_shape(center: Pos2, radius: f32, color: Color32, intensity: f32) -> Shape {
    let mut m = Mesh::default();
    const SEG: usize = 48;
    const RINGS: [(f32, f32); 4] = [(0.0, 1.0), (0.35, 0.62), (0.7, 0.22), (1.0, 0.0)];
    for (r, k) in RINGS {
        for s in 0..SEG {
            let a = s as f32 / SEG as f32 * std::f32::consts::TAU;
            let pos = center + egui::vec2(a.cos(), a.sin()) * radius * r;
            m.vertices.push(v(pos, glow(color, intensity * k)));
        }
    }
    for ring in 0..RINGS.len() as u32 - 1 {
        for s in 0..SEG as u32 {
            let (a0, a1) = (ring * SEG as u32 + s, ring * SEG as u32 + (s + 1) % SEG as u32);
            let (b0, b1) = (a0 + SEG as u32, a1 + SEG as u32);
            m.add_triangle(a0, b0, b1);
            m.add_triangle(a0, b1, a1);
        }
    }
    Shape::mesh(m)
}
