//! Tracks: a few choices or buttons in one sunken bar, the chosen cell lit
//! and sliding between cells (the poser's compact window: its groups,
//! transforms, sides and button clusters), with Apple-style help tags.
//! `segmented` is the plain-text form of `icon_track`.

use crate::theme::Palette;
use egui::Sense;

/// Room between a track's bar and its cells.
pub const TRACK_INSET: f32 = 2.0;

/// What a cell of a track shows.
pub enum TrackFace<'a> {
    Icon(&'a str),
    Letter(&'a str),
}

/// How a track shows its chosen cell: `Accent` fills it in the accent (the
/// groups, the window's one strong choice), `Quiet` raises it and lights
/// its glyph in the accent (the modes and sides), so that one violet block
/// leads the eye rather than four.
#[derive(Clone, Copy, PartialEq)]
pub enum TrackLit {
    Accent,
    Quiet,
}

/// A choice among cells in one track, painted as the theme's `segmented`;
/// `labels` puts a short word under each icon. The highlight slides to the
/// chosen cell and the hover fades in and out, both with egui's animation
/// time (none under Reduce animations). Returns the cell clicked, if it
/// was not the chosen one.
pub fn icon_track(
    ui: &mut egui::Ui,
    p: &Palette,
    id: &str,
    cell: egui::Vec2,
    chosen: usize,
    lit: TrackLit,
    cells: &[(TrackFace, &str, &str)],
) -> Option<usize> {
    track_cells(ui, p, id, cell, chosen, lit, cells, false)
}

/// `icon_track` with each word beside its icon instead of under it, for a
/// track in a short bar (the import window's look switch).
pub fn icon_track_inline(
    ui: &mut egui::Ui,
    p: &Palette,
    id: &str,
    cell: egui::Vec2,
    chosen: usize,
    lit: TrackLit,
    cells: &[(TrackFace, &str, &str)],
) -> Option<usize> {
    track_cells(ui, p, id, cell, chosen, lit, cells, true)
}

#[allow(clippy::too_many_arguments)]
fn track_cells(
    ui: &mut egui::Ui,
    p: &Palette,
    id: &str,
    cell: egui::Vec2,
    chosen: usize,
    lit: TrackLit,
    cells: &[(TrackFace, &str, &str)],
    inline: bool,
) -> Option<usize> {
    let n = cells.len() as f32;
    let size = egui::vec2(cell.x * n + TRACK_INSET * 2.0, cell.y + TRACK_INSET * 2.0);
    let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(bar, ui.visuals().widgets.inactive.corner_radius, p.bar);
    let id = ui.scope_id().with(("track", id));
    let cell_at = |i: f32| egui::Rect::from_min_size(egui::pos2(bar.left() + TRACK_INSET + cell.x * i, bar.top() + TRACK_INSET), cell);
    // the highlight, sliding from the cell chosen before
    let time = ui.style().animation_time;
    let slide = ui.ctx().animate_value_with_time(id, chosen as f32, time);
    let (face, chosen_ink) = match lit {
        TrackLit::Accent => (p.violet, p.on_accent),
        TrackLit::Quiet => (p.raised, p.violet_light),
    };
    ui.painter().rect_filled(cell_at(slide), super::inner_radius(ui.visuals()), face);
    let mut picked = None;
    for (i, (glyph_face, label, tip)) in cells.iter().enumerate() {
        let rect = cell_at(i as f32);
        let response = ui.interact(rect, id.with(i), Sense::click());
        let on = chosen == i;
        let hover = ui.ctx().animate_bool(id.with(("hover", i)), response.hovered() && !on);
        if hover > 0.0 {
            ui.painter()
                .rect_filled(rect, super::inner_radius(ui.visuals()), p.raised.gamma_multiply(0.5 * hover));
        }
        let ink = if on { chosen_ink } else { p.muted.lerp_to_gamma(p.ink, hover) };
        // beside: the icon and its word centred together on one line
        let word = (!label.is_empty()).then(|| {
            ui.painter().layout_no_wrap(
                (*label).to_owned(),
                egui::FontId::proportional(if inline { 12.0 } else { 10.5 }),
                ink,
            )
        });
        let glyph = match &word {
            None => rect.center(),
            Some(galley) if inline => {
                let width = (16.0 + 6.0 + galley.size().x).min(rect.width() - 4.0);
                egui::pos2(rect.center().x - width * 0.5 + 8.0, rect.center().y)
            }
            Some(_) => egui::pos2(rect.center().x, rect.top() + 14.0),
        };
        match glyph_face {
            TrackFace::Icon(name) => crate::ui::viewfinder::icon(
                ui.painter(),
                name,
                egui::Rect::from_center_size(glyph, egui::Vec2::splat(16.0)),
                ink,
            ),
            TrackFace::Letter(letter) => {
                ui.painter().text(
                    glyph,
                    egui::Align2::CENTER_CENTER,
                    letter,
                    egui::FontId::new(12.5, crate::ui::fonts::semibold(ui.ctx())),
                    ink,
                );
            }
        }
        if let Some(galley) = word {
            let at = if inline {
                egui::pos2(glyph.x + 8.0 + 6.0, rect.center().y - galley.size().y * 0.5)
            } else {
                let left = rect.center().x - galley.size().x.min(rect.width() - 4.0) * 0.5;
                egui::pos2(left, rect.bottom() - 9.0 - galley.size().y * 0.5)
            };
            ui.painter().with_clip_rect(rect.shrink(2.0)).galley(at, galley, ink);
        }
        let name = if label.is_empty() { *tip } else { *label };
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
        if response.on_hover_text(*tip).clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}
