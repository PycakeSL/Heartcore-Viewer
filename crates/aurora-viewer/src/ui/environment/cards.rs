//! The building blocks of the Sea window, and of Time lock's: cards with their title and switch, the
//! rows they hold (a switch, a slider with its value in words) and the wind's
//! compass.

use super::compass_point;
use crate::theme::Palette;
use crate::ui::widgets;
use egui::{Align, Layout, RichText, Sense, Stroke, Vec2};

/// The least width of a column of cards at a text scale of 1: one more
/// column fits each time the body widens by this much (and a gap).
pub(super) const COLUMN_MIN_W: f32 = 300.0;
/// The side of the wind's compass, at most and at least.
const COMPASS: f32 = 112.0;
const COMPASS_MIN: f32 = 84.0;
/// The size of a row's label and of its value.
const LABEL_SIZE: f32 = 12.5;
pub(super) const VALUE_SIZE: f32 = 12.0;
/// The size of the words under a slider's ends.
pub(super) const ENDS_SIZE: f32 = 11.0;
/// The compass steps of the wind's direction (degrees), as its slider had.
const DIRECTION_STEP: f32 = 5.0;

/// How many columns of cards a body `width` wide holds, each at least
/// `column_min` wide: 1 to 5.
pub(super) fn column_count(width: f32, gap: f32, column_min: f32) -> usize {
    (((width + gap) / (column_min + gap)).floor() as usize).clamp(1, 5)
}

/// The switch on a card's title row, on its right: what it turns on and
/// its tip.
pub(in crate::ui) struct Head<'a> {
    pub(in crate::ui) on: &'a mut bool,
    pub(in crate::ui) tip: &'a str,
}

/// A card: its icon and title, its switch on the right of the title
/// (`head`), then its rows, given whether that switch is on.
pub(in crate::ui) fn card<R>(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: &str,
    title: &str,
    head: Option<Head<'_>>,
    rows: impl FnOnce(&mut egui::Ui, bool) -> R,
) -> R {
    widgets::surface(ui, p, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let mut on = true;
        ui.horizontal(|ui| {
            ui.set_min_height(widgets::SWITCH_SIZE.y);
            widgets::glyph(ui, icon, p.violet_light, 16.0);
            ui.label(RichText::new(title).font(widgets::control_font(ui, 13.0)).strong().color(p.ink));
            if let Some(head) = head {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::switch(ui, p, head.on).on_hover_text(head.tip);
                });
                on = *head.on;
            }
        });
        rows(ui, on)
    })
}

/// A row's label with its tip, cut to `width` so that a long one cannot
/// run under what is on its right.
pub(super) fn label(ui: &mut egui::Ui, p: &Palette, text: &str, tip: &str, width: f32) {
    ui.allocate_ui_with_layout(Vec2::new(width.max(0.0), 18.0), Layout::left_to_right(Align::Center), |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(LABEL_SIZE).color(p.ink)).truncate())
            .on_hover_text(tip);
    });
}

/// A setting with a switch on its right, its icon before its label.
pub(super) fn switch_row(ui: &mut egui::Ui, p: &Palette, icon: &str, text: &str, tip: &str, on: &mut bool) -> egui::Response {
    ui.horizontal(|ui| {
        widgets::glyph(ui, icon, p.muted, 15.0);
        let gap = ui.spacing().item_spacing.x;
        let width = ui.available_width() - widgets::SWITCH_SIZE.x - gap;
        label(ui, p, text, tip, width);
        widgets::switch(ui, p, on).on_hover_text(tip)
    })
    .inner
}

/// A slider under its label, its value in words on the right, and the
/// words of its two ends under it (`ends`).
pub(in crate::ui) fn slider_row(
    ui: &mut egui::Ui,
    p: &Palette,
    (text, tip): (&str, &str),
    value: &str,
    ends: Option<(&str, &str)>,
    slider: egui::Slider<'_>,
) -> egui::Response {
    ui.horizontal(|ui| {
        let galley = ui
            .painter()
            .layout_no_wrap(value.to_owned(), egui::FontId::proportional(VALUE_SIZE), p.violet_pale);
        let gap = ui.spacing().item_spacing.x;
        let width = ui.available_width() - galley.size().x - gap;
        label(ui, p, text, tip, width);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(VALUE_SIZE).color(p.violet_pale));
        });
    });
    ui.add_space(-3.0);
    let resp = ui
        .scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width();
            ui.add(slider.show_value(false).trailing_fill(true)).on_hover_text(tip)
        })
        .inner;
    if let Some((low, high)) = ends {
        ui.add_space(-5.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(low).size(ENDS_SIZE).color(p.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(high).size(ENDS_SIZE).color(p.muted));
            });
        });
    }
    resp
}

/// The side of the wind's compass in a card row `width` wide: about a
/// third of it (0.36), between [`COMPASS_MIN`] and [`COMPASS`].
pub(super) fn compass_side(width: f32) -> f32 {
    (width * 0.36).clamp(COMPASS_MIN, COMPASS)
}

/// Degrees clockwise from north of `pos` seen from `center`, north up.
fn bearing(center: egui::Pos2, pos: egui::Pos2) -> f32 {
    let d = pos - center;
    d.x.atan2(-d.y).to_degrees().rem_euclid(360.0)
}

/// A direction on the wind's slider: its steps, 0 to 355.
fn snap_direction(degrees: f32) -> f32 {
    ((degrees / DIRECTION_STEP).round() * DIRECTION_STEP).rem_euclid(360.0)
}

/// The point at `degrees` clockwise from north, `radius` from `center`.
fn at(center: egui::Pos2, radius: f32, degrees: f32) -> egui::Pos2 {
    let a = degrees.to_radians();
    center + Vec2::new(a.sin(), -a.cos()) * radius
}

/// The wind's compass, north up: a dot on its rim where the wind comes
/// `from` (degrees clockwise from north), an arrow the way it blows. A
/// click or a drag sets where it comes from, in the slider's steps.
pub(super) fn compass(ui: &mut egui::Ui, p: &Palette, from: &mut f32, side: f32, tip: impl Into<egui::WidgetText>) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let enabled = ui.is_enabled();
    if enabled
        && (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
        && pos.distance(rect.center()) > 4.0
    {
        *from = snap_direction(bearing(rect.center(), pos));
    }
    let resp = resp.on_hover_text(tip);
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let fade = |c: egui::Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let painter = ui.painter();
    let c = rect.center();
    let r = side * 0.5 - 1.0;
    painter.circle_filled(c, r, p.bar);
    painter.circle_stroke(c, r * 0.84, Stroke::new(1.0, fade(p.raised)));
    for i in 0..8 {
        let deg = i as f32 * 45.0;
        let (inner, outer) = if i % 2 == 0 { (r * 0.9, r * 0.98) } else { (r * 0.92, r * 0.97) };
        painter.line_segment([at(c, inner, deg), at(c, outer, deg)], Stroke::new(1.5, fade(p.muted_dim)));
    }
    let font = egui::FontId::proportional(10.0);
    for (deg, north) in [(0.0, true), (90.0, false), (180.0, false), (270.0, false)] {
        let color = if north { p.violet_pale } else { p.muted };
        painter.text(
            at(c, r * 0.66, deg),
            egui::Align2::CENTER_CENTER,
            compass_point(deg),
            font.clone(),
            fade(color),
        );
    }
    // where it comes from, on the rim; the arrow points the way it blows
    painter.circle_filled(at(c, r * 0.84, *from), 4.0, fade(p.teal));
    let to = *from + 180.0;
    let tip = at(c, r * 0.42, to);
    let back = r * 0.3;
    let wing_l = at(c, back, to + 145.0);
    let wing_r = at(c, back, to - 145.0);
    let notch = at(c, back * 0.35, to + 180.0);
    let arrow = fade(p.violet_light);
    painter.add(egui::Shape::convex_polygon(vec![tip, wing_r, notch], arrow, Stroke::NONE));
    painter.add(egui::Shape::convex_polygon(vec![tip, notch, wing_l], arrow, Stroke::NONE));
}

/// Enhanced water's quality in the window's foot: its glyph, its label with
/// `tip`, and the choices, greyed unless `enabled`. Whether `selected` changed.
pub(super) fn quality_row(
    ui: &mut egui::Ui,
    p: &Palette,
    enabled: bool,
    tip: &str,
    selected: &mut usize,
    options: &[(&str, bool)],
) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        widgets::glyph(ui, "adjustments-horizontal-filled", p.muted, 15.0);
        ui.label(RichText::new(aurora_i18n::tr!("ui-weather-quality")).size(LABEL_SIZE).color(p.ink))
            .on_hover_text(tip);
        widgets::segmented(ui, p, selected, options)
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compass_reads_clockwise_from_north_with_north_up() {
        let c = egui::pos2(50.0, 50.0);
        assert!((bearing(c, egui::pos2(50.0, 10.0)) - 0.0).abs() < 0.01);
        assert!((bearing(c, egui::pos2(90.0, 50.0)) - 90.0).abs() < 0.01);
        assert!((bearing(c, egui::pos2(50.0, 90.0)) - 180.0).abs() < 0.01);
        assert!((bearing(c, egui::pos2(10.0, 50.0)) - 270.0).abs() < 0.01);
        // and back: the point at a bearing reads as that bearing
        for deg in [0.0, 45.0, 135.0, 270.0, 315.0] {
            assert!((bearing(c, at(c, 30.0, deg)) - deg).abs() < 0.01, "{deg}");
        }
    }

    #[test]
    fn narrowed_the_compass_shrinks() {
        assert_eq!(compass_side(400.0), COMPASS);
        assert_eq!(compass_side(200.0), COMPASS_MIN);
        let mid = compass_side(280.0);
        assert!(mid > COMPASS_MIN && mid < COMPASS, "{mid}");
    }

    #[test]
    fn a_direction_snaps_to_the_sliders_steps_and_stays_below_a_full_turn() {
        assert_eq!(snap_direction(0.0), 0.0);
        assert_eq!(snap_direction(272.4), 270.0);
        assert_eq!(snap_direction(273.0), 275.0);
        // just short of north is north, never 360
        assert_eq!(snap_direction(358.0), 0.0);
    }
}
