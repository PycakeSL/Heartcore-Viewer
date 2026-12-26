//! What the Time lock window is drawn with: the card on top of a page, with
//! its picture and its chips, the bar of the time that passes, a lock's facts
//! and the choices as pills.

use crate::theme::Palette;
use crate::ui::{loading, widgets};
use egui::{Align, Label, Layout, Rect, RichText, Sense, Vec2};

/// The side of the picture on top of a page, and of a lock's in the list.
pub(super) const PICTURE: f32 = 64.0;
pub(super) const SMALL_PICTURE: f32 = 38.0;
/// The thickness of the bar of time.
const BAR: f32 = 6.0;

/// A picture on a tile of its colour.
pub(super) fn picture(ui: &mut egui::Ui, icon: &str, color: egui::Color32, side: f32) {
    let (tile, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    ui.painter()
        .rect_filled(tile, ui.visuals().window_corner_radius, color.gamma_multiply(0.14));
    widgets::paint_glyph(ui.painter(), icon, tile.center(), side * 0.56, color);
}

/// The top of a page or a dialog: a picture, then a word, what it is about in
/// large, a line under it, and what `more` adds.
pub(super) fn heading(
    ui: &mut egui::Ui,
    p: &Palette,
    (icon, color): (&str, egui::Color32),
    (word, title, under): (&str, &str, &str),
    more: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        picture(ui, icon, color, PICTURE);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
            ui.label(RichText::new(word).size(12.0).color(p.muted));
            let font = widgets::control_font(ui, 20.0);
            ui.add(Label::new(RichText::new(title).font(font).strong().color(p.ink)).wrap());
            if !under.is_empty() {
                ui.add(Label::new(RichText::new(under).size(12.0).color(p.muted)).wrap());
            }
            more(ui);
        });
    });
}

/// Chips side by side: an icon and a few words each.
pub(super) fn chips(ui: &mut egui::Ui, p: &Palette, chips: &[(&str, String)]) {
    ui.add_space(3.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for (icon, text) in chips {
            let face = p.ink.gamma_multiply(0.07);
            let icon_at = chip(ui, text, p.ink, face, 27.0);
            widgets::paint_glyph(ui.painter(), icon, icon_at + egui::vec2(15.0, 0.0), 14.0, p.violet_light);
        }
    });
}

/// The state of a lock, in its colour.
pub(super) fn state_chip(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    chip(ui, text, color, color.gamma_multiply(0.14), 8.0);
}

/// A few words on a small face, `left` from its left end; the middle of that
/// end.
fn chip(ui: &mut egui::Ui, text: &str, ink: egui::Color32, face: egui::Color32, left: f32) -> egui::Pos2 {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), egui::FontId::proportional(12.0), ink);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(left + galley.size().x + 8.0, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, face);
    widgets::paint_row_text(ui.painter(), galley, rect.left() + left, rect.center().y, ink);
    rect.left_center()
}

/// The time from a lock's making to its date: the part that has passed, and
/// where a random date can open, both from 0 to 1.
pub(super) fn time_bar(ui: &mut egui::Ui, p: &Palette, passed: f32, random: Option<f32>) {
    let (track, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), BAR), Sense::hover());
    let at = |part: f32| egui::lerp(track.x_range(), part.clamp(0.0, 1.0));
    let painter = ui.painter();
    painter.rect_filled(track, widgets::TRACK_RADIUS, p.raised);
    if let Some(from) = random {
        let range = Rect::from_x_y_ranges(at(from)..=track.right(), track.y_range());
        painter.rect_filled(range, widgets::TRACK_RADIUS, p.violet_light.gamma_multiply(0.45));
    }
    let done = Rect::from_x_y_ranges(track.left()..=at(passed), track.y_range());
    if done.width() >= 1.0 {
        loading::gradient_rect(painter, done, p.brand_dark, p.brand, true);
    }
}

/// A fact about a lock: its icon, then its words on as many lines as needed.
pub(super) fn fact(ui: &mut egui::Ui, p: &Palette, icon: &str, text: impl Into<String>) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::glyph(ui, icon, p.muted, 15.0);
        ui.add(Label::new(RichText::new(text).size(12.0).color(p.ink)).wrap());
    });
}

/// A fact with its name on the left and its value on the right.
pub(super) fn named_fact(ui: &mut egui::Ui, p: &Palette, icon: &str, name: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::glyph(ui, icon, p.violet_light, 15.0);
        ui.label(RichText::new(name).size(12.5).color(p.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add(Label::new(RichText::new(value).size(12.5).color(p.ink)).wrap());
        });
    });
}

/// One choice among a few, as pills on as many lines as needed.
pub(super) fn pills(ui: &mut egui::Ui, p: &Palette, chosen: &mut usize, labels: impl IntoIterator<Item = String>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for (index, label) in labels.into_iter().enumerate() {
            if widgets::filter_pill(ui, p, "", &label, *chosen == index).clicked() {
                *chosen = index;
            }
        }
    });
}
