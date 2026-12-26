//! The parts the Unlocker's window is drawn with, as the viewer's Time lock
//! window has them: icons, pictures on a tile, cards and bars.

use crate::theme::{self, *};
use egui::{Color32, ColorImage, Rect, Sense, TextureHandle, Vec2, pos2};
use resvg::{tiny_skia, usvg};

/// The radius of a card and of a tile, as the buttons'.
pub const RADIUS: f32 = 3.0;

macro_rules! tabler {
    ($file:literal) => {
        include_bytes!(concat!("../../aurora-viewer/assets/icons/tabler/", $file, ".svg"))
    };
}

/// The viewer's own icons (Tabler).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Lock,
    Open,
    Random,
    Calendar,
    Key,
    Shield,
    Warning,
}

impl Icon {
    fn svg(self) -> &'static [u8] {
        match self {
            Self::Lock => tabler!("filled/lock"),
            Self::Open => tabler!("outline/lock-open"),
            Self::Random => tabler!("outline/arrows-shuffle"),
            Self::Calendar => tabler!("filled/calendar"),
            Self::Key => tabler!("filled/key"),
            Self::Shield => tabler!("filled/shield"),
            Self::Warning => tabler!("filled/alert-triangle"),
        }
    }

    /// Drawn `side` pixels wide, in white: the window tints it.
    fn draw(self, side: u32) -> Option<ColorImage> {
        let tree = usvg::Tree::from_data(self.svg(), &usvg::Options::default()).ok()?;
        let mut pixels = tiny_skia::Pixmap::new(side, side)?;
        let scale = side as f32 / tree.size().width();
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
        let white = pixels.data().as_chunks::<4>().0.iter().flat_map(|pixel| [255, 255, 255, pixel[3]]);
        let white: Vec<u8> = white.collect();
        Some(ColorImage::from_rgba_unmultiplied([side as usize; 2], &white))
    }
}

/// An icon in the middle of `at`, drawn for the pixels it takes there: the
/// painter has no smaller copies to shrink it well.
fn paint_icon(ui: &egui::Ui, icon: Icon, at: egui::Pos2, side: f32, color: Color32) {
    let pixels = (side * ui.ctx().pixels_per_point()).round() as u32;
    let id = egui::Id::unique(("icon", icon, pixels));
    let known = ui.data(|data| data.get_temp::<TextureHandle>(id));
    let Some(texture) = known.or_else(|| {
        let texture = ui
            .ctx()
            .load_texture(format!("{icon:?} {pixels}"), icon.draw(pixels)?, egui::TextureOptions::LINEAR);
        ui.data_mut(|data| data.insert_temp(id, texture.clone()));
        Some(texture)
    }) else {
        return;
    };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter()
        .image(texture.id(), Rect::from_center_size(at, Vec2::splat(side)), uv, color);
}

pub fn icon(ui: &mut egui::Ui, icon: Icon, side: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    paint_icon(ui, icon, rect.center(), side, color);
}

/// A picture on a tile of its colour.
pub fn picture(ui: &mut egui::Ui, icon: Icon, side: f32, color: Color32) {
    let (tile, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    ui.painter().rect_filled(tile, RADIUS, color.gamma_multiply(0.14));
    paint_icon(ui, icon, tile.center(), (side * 0.56).round(), color);
}

pub fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(FIELD)
        .stroke(egui::Stroke::new(1.0, RAISED))
        .corner_radius(RADIUS)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
}

/// A card under its icon and title.
pub fn titled(ui: &mut egui::Ui, sign: Icon, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            icon(ui, sign, 17.0, ACCENT_LIGHT);
            ui.label(theme::strong(title).size(14.0).color(INK));
        });
        body(ui);
    });
}

/// Something that went wrong, or that needs a look.
pub fn notice(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.14))
        .corner_radius(RADIUS)
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                icon(ui, Icon::Warning, 16.0, color);
                ui.add(egui::Label::new(egui::RichText::new(text).color(INK)).wrap());
            });
        });
}

/// A bar filled up to `part` in the brand's gradient; `open`: where a
/// random date can come, from there to the end.
pub fn bar(ui: &mut egui::Ui, height: f32, part: f32, open: Option<f32>) {
    let (track, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let at = |part: f32| egui::lerp(track.x_range(), part.clamp(0.0, 1.0));
    ui.painter().rect_filled(track, 2.0, RAISED);
    if let Some(from) = open {
        let range = Rect::from_x_y_ranges(at(from)..=track.right(), track.y_range());
        ui.painter().rect_filled(range, 2.0, ACCENT_LIGHT.gamma_multiply(0.45));
    }
    let done = Rect::from_x_y_ranges(track.left()..=at(part), track.y_range());
    let mut mesh = egui::Mesh::default();
    for (corner, color) in [
        (done.left_top(), Color32::BLACK),
        (done.right_top(), BRAND),
        (done.right_bottom(), BRAND),
        (done.left_bottom(), Color32::BLACK),
    ] {
        mesh.colored_vertex(corner, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws() {
        use Icon::*;
        for icon in [Lock, Open, Random, Calendar, Key, Shield, Warning] {
            let image = icon.draw(20).unwrap();
            assert!(image.pixels.iter().any(|pixel| pixel.a() > 200), "{icon:?}");
        }
    }
}
