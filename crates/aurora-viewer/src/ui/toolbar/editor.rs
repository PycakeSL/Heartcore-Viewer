// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloatertoybox.cpp, newview/llfloatertoybox.h
//     Copyright (C) 2011, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The "Toolbar buttons" window (LLFloaterToybox, floater_toybox.xml): the
//! commands in a grid of tiles with a filter, categories, the lock, Clear
//! all and Reset to defaults. A command already in the toolbar stays in the
//! grid, hollow, and cannot be added twice (LLFloaterToybox::draw); dragging
//! it moves the existing button. A command Aurora does not have yet is
//! dimmed. A click on a free tile adds it at the end of the toolbar.

use super::{Drag, Edit, ToolbarSettings, ToolbarUi, catalogue_view, commands, label, ready, sort_key};
use crate::theme::Palette;
use crate::ui::{
    menu,
    skin::{Layout, ToolButton},
    widgets,
};
use egui::{Rect, Vec2};

/// The window's id, for its layout.
pub(crate) const WINDOW: &str = "toolbar_editor";
/// Responsive tiles: five across at the default width, 4 px apart.
const MIN_TILE_W: f32 = 144.0;

fn columns(width: f32) -> usize {
    ((width + TILE_GAP) / (MIN_TILE_W + TILE_GAP)).floor().clamp(1.0, 8.0) as usize
}
const TILE_GAP: f32 = 4.0;
const TILE_H: f32 = 27.0;
const TILE_ICON: f32 = 15.0;
const TILE_PAD: f32 = 8.0;
const TILE_FONT: f32 = 11.5;

/// The window's width: 820 px (760 on a screen under 1408 px), never wider
/// than the screen.
fn width(screen: Rect) -> f32 {
    let wanted: f32 = if screen.width() < 1408.0 { 760.0 } else { 820.0 };
    wanted.min(screen.width() - 32.0).max(320.0)
}

fn default_height(screen: Rect) -> f32 {
    // Leave the dock reachable on compact screens, including before the
    // first frame reports the bars' exact work area.
    (screen.height() - 180.0).clamp(360.0, 600.0)
}

/// Where it opens: centred (floater_toybox.xml `positioning="centered"`),
/// near the top of the windows' room.
fn default_pos(ctx: &egui::Context) -> egui::Pos2 {
    let screen = ctx.content_rect();
    let area = crate::ui::layout::work_area(ctx);
    egui::pos2(screen.center().x - width(screen) / 2.0, area.top() + 22.0)
}

#[derive(Clone, Copy, PartialEq)]
enum Tile {
    Free,
    Placed,
    /// Not in Aurora yet.
    Missing,
    /// Being dragged out of the window.
    Dragged,
}

/// One tile of the grid: its icon and label on the face the state gives.
fn tile(ui: &mut egui::Ui, p: &Palette, rect: Rect, button: &ToolButton, display: &str, state: Tile) -> egui::Response {
    let sense = match state {
        Tile::Free => egui::Sense::click_and_drag(),
        Tile::Placed => egui::Sense::drag(),
        Tile::Missing | Tile::Dragged => egui::Sense::hover(),
    };
    let response = ui.interact(rect, egui::Id::unique(("toolbar_tile", &button.command)), sense);
    let radius = ui.visuals().widgets.inactive.corner_radius;
    let fade = if state == Tile::Dragged { 0.35 } else { 1.0 };
    let painter = ui.painter();
    match state {
        Tile::Free | Tile::Dragged => {
            let face = if response.hovered() && state == Tile::Free {
                p.raised.lerp_to_gamma(p.ink, 0.08)
            } else {
                p.raised
            };
            painter.rect_filled(rect, radius, face.gamma_multiply(fade));
        }
        // hollow: a 1 px inner outline
        Tile::Placed => {
            painter.rect_stroke(
                rect.shrink(0.5),
                radius,
                egui::Stroke::new(1.0, p.ink.gamma_multiply(0.06)),
                egui::StrokeKind::Inside,
            );
        }
        Tile::Missing => {}
    }
    let (ink, icon_tint) = match state {
        Tile::Free | Tile::Dragged => (p.ink.gamma_multiply(fade), p.muted.gamma_multiply(fade)),
        Tile::Placed => (p.muted_dim, p.muted_dim),
        Tile::Missing => (p.muted_dim.gamma_multiply(0.55), p.muted_dim.gamma_multiply(0.55)),
    };
    let icon = Rect::from_center_size(
        egui::pos2(rect.left() + TILE_PAD + TILE_ICON / 2.0, rect.center().y),
        Vec2::splat(TILE_ICON),
    );
    paint_icon(painter, &button.icon, icon, icon_tint);
    let text_left = icon.right() + 7.0;
    widgets::paint_elided(
        ui,
        display,
        egui::pos2(text_left, rect.center().y),
        rect.right() - TILE_PAD / 2.0 - text_left,
        egui::FontId::proportional(TILE_FONT),
        ink,
    );
    response
}

/// A button's icon, `ink` over its own shape.
fn paint_icon(painter: &egui::Painter, icon: &str, rect: Rect, ink: egui::Color32) {
    if icon == "AO" {
        let galley = painter.layout_no_wrap("AO".to_owned(), egui::FontId::proportional(10.0), ink);
        widgets::paint_ink_centered(painter, galley, rect.center(), ink);
    } else if let Some(texture) = crate::ui::icons::global(icon) {
        painter.image(texture.id(), rect, Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), ink);
    }
}

impl ToolbarUi {
    pub(super) fn window(&mut self, ctx: &egui::Context, p: &Palette, layout: &Layout, settings: &ToolbarSettings) {
        let screen = ctx.content_rect();
        let mut open = self.open;
        let mut window = widgets::Floater::new(
            WINDOW,
            aurora_i18n::tr!("toolbar-title"),
            default_pos(ctx),
            Vec2::new(width(screen), default_height(screen)),
        )
        .steady_size();
        window.min_size = Vec2::new(560.0, 360.0);
        window.show(ctx, p, &mut open, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            let all = catalogue_view::entries(layout, settings, &commands::catalogue(ctx));
            let count = all.iter().filter(|entry| entry.in_view(self.advanced_catalogue, "")).count();
            let hint = aurora_i18n::tr!("toolbar-search", count = count.to_string());
            ui.horizontal(|ui| {
                widgets::pills::search_box(ui, p, &mut self.search, &hint, ui.available_width());
            });
            self.filters(ui, p, settings);
            let filter = sort_key(self.search.trim());
            crate::ui::scroll_area::ScrollArea::vertical()
                .id_salt(("toolbar_tiles", self.advanced_catalogue, !filter.is_empty()))
                .max_height(ui.available_height().max(0.0))
                .min_scrolled_height(0.0)
                .auto_shrink([false, false])
                .show(ui, |ui| self.grid(ui, p, layout, settings, &all, &filter));
        });
        self.open = open;
        self.confirmation(ctx, p);
    }

    /// Main or Advanced, the category, the lock, Clear all and Reset.
    fn filters(&mut self, ui: &mut egui::Ui, p: &Palette, settings: &ToolbarSettings) {
        let searching = !self.search.trim().is_empty();
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!searching, |ui| {
                let mut selected = usize::from(self.advanced_catalogue);
                if widgets::segmented(
                    ui,
                    p,
                    &mut selected,
                    &[
                        (aurora_i18n::tr!("toolbar-section-main"), true),
                        (aurora_i18n::tr!("toolbar-section-advanced"), true),
                    ],
                ) {
                    self.advanced_catalogue = selected == 1;
                }
            });
            let selected = self
                .category
                .map_or(aurora_i18n::tr!("toolbar-category-all"), |category| category.label());
            menu::button(ui, p, egui::Button::new(selected), |ui| {
                if menu::check(
                    ui,
                    p,
                    "layout-grid-filled",
                    aurora_i18n::tr!("toolbar-category-all"),
                    self.category.is_none(),
                    true,
                ) {
                    self.category = None;
                }
                for category in catalogue_view::Category::ALL {
                    if menu::check(ui, p, category.icon(), category.label(), self.category == Some(category), true) {
                        self.category = Some(category);
                    }
                }
            });
            let mut locked = self.lock_shown(settings.locked);
            if widgets::checkbox(ui, p, &mut locked, aurora_i18n::tr!("toolbar-lock")).changed() {
                self.pending = Some(Edit::Lock);
            }
            if ui.button(aurora_i18n::tr!("toolbar-clear")).clicked() {
                self.confirm = Some(false);
            }
            if ui.button(aurora_i18n::tr!("toolbar-restore")).clicked() {
                self.confirm = Some(true);
            }
        });
        if searching {
            ui.label(
                egui::RichText::new(aurora_i18n::tr!("toolbar-search-all"))
                    .size(12.0)
                    .color(p.muted),
            );
        }
    }

    /// The tiles, by category.
    fn grid(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        layout: &Layout,
        settings: &ToolbarSettings,
        all: &[catalogue_view::Tile],
        filter: &str,
    ) {
        let dragged = egui::DragAndDrop::payload::<Drag>(ui.ctx());
        let full = ui.available_width();
        let columns = columns(full);
        let tile_w = ((full - TILE_GAP * (columns - 1) as f32) / columns as f32).floor();
        for category in catalogue_view::Category::ALL {
            if self.category.is_some_and(|selected| selected != category) {
                continue;
            }
            let shown: Vec<_> = all
                .iter()
                .filter(|entry| entry.category == category && entry.in_view(self.advanced_catalogue, filter))
                .collect();
            if shown.is_empty() {
                continue;
            }
            widgets::section_header(ui, p, category.icon(), category.label());
            let rows = shown.len().div_ceil(columns);
            let height = rows as f32 * TILE_H + rows.saturating_sub(1) as f32 * TILE_GAP;
            let (grid, _) = ui.allocate_exact_size(Vec2::new(full, height), egui::Sense::hover());
            for (i, entry) in shown.iter().enumerate() {
                let button = &entry.button;
                let (row, col) = (i / columns, i % columns);
                let rect = Rect::from_min_size(
                    grid.min + Vec2::new(col as f32 * (tile_w + TILE_GAP), row as f32 * (TILE_H + TILE_GAP)),
                    Vec2::new(tile_w, TILE_H),
                );
                let state = if !ready(&button.command) {
                    Tile::Missing
                } else if settings.placed(&button.command, layout) {
                    Tile::Placed
                } else if dragged.as_ref().is_some_and(|drag| drag.button.command == button.command) {
                    Tile::Dragged
                } else {
                    Tile::Free
                };
                let response = tile(ui, p, rect, button, &entry.label(), state);
                ui.ctx()
                    .data_mut(|data| data.insert_temp(egui::Id::unique(("toolbar_catalogue", &button.command)), rect));
                self.drag_source(&response, button, false, settings.locked);
                if state == Tile::Free && response.clicked() {
                    self.pending = Some(Edit::Insert(button.clone(), usize::MAX));
                }
                match state {
                    Tile::Free => response.on_hover_text(entry.label()),
                    Tile::Placed => response.on_hover_text(aurora_i18n::tr!("toolbar-in-dock")),
                    Tile::Missing => response.on_hover_text(menu::not_yet()),
                    Tile::Dragged => response,
                };
            }
        }
    }

    /// ConfirmRestoreToolbarDefaults / ConfirmClearAllToolbars.
    fn confirmation(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(restore) = self.confirm else { return };
        let (title, text, icon, kind) = if restore {
            (
                aurora_i18n::tr!("toolbar-restore"),
                aurora_i18n::tr!("toolbar-confirm-restore"),
                "refresh",
                widgets::ActionKind::Primary,
            )
        } else {
            (
                aurora_i18n::tr!("toolbar-clear"),
                aurora_i18n::tr!("toolbar-confirm-clear"),
                "trash-filled",
                widgets::ActionKind::Danger,
            )
        };
        let width = (ctx.content_rect().width() - 80.0).clamp(240.0, 400.0);
        let shown = widgets::Modal::new(egui::Id::unique("toolbar_confirm")).show(ctx, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
            ui.horizontal(|ui| {
                widgets::glyph(ui, "layout-bottombar-filled", p.violet_light, 20.0);
                ui.label(egui::RichText::new(title).size(17.0).strong().color(p.ink));
            });
            ui.label(egui::RichText::new(text).size(13.0).color(p.muted));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let size = Vec2::new((width - 8.0) / 2.0, 32.0);
                if widgets::action_button(ui, p, "x", aurora_i18n::tr!("common-cancel"), widgets::ActionKind::Flat, size).clicked() {
                    self.confirm = None;
                }
                if widgets::action_button(ui, p, icon, aurora_i18n::tr!("common-ok"), kind, size).clicked() {
                    self.pending = Some(if restore { Edit::Restore } else { Edit::Clear });
                    self.confirm = None;
                }
            });
        });
        if shown.should_close() {
            self.confirm = None;
        }
    }
}

/// The button dragged, under the pointer: its icon and its name, and that
/// letting go of it here removes it.
pub(super) fn ghost(ctx: &egui::Context, p: &Palette, button: &ToolButton, removing: bool) {
    let Some(pointer) = ctx.pointer_interact_pos() else { return };
    let shown = egui::Area::new(egui::Id::unique("toolbar_drag_preview"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pointer + Vec2::splat(12.0))
        .fade_in(false)
        .show(ctx, |ui| {
            widgets::overlay(ui, p, egui::Margin::symmetric(8, 6), |ui| {
                if removing {
                    ui.horizontal(|ui| {
                        widgets::glyph(ui, "trash-filled", p.danger, TILE_ICON);
                        ui.label(egui::RichText::new(aurora_i18n::tr!("toolbar-remove")).color(p.danger));
                    });
                }
                ui.horizontal(|ui| {
                    let (icon, _) = ui.allocate_exact_size(Vec2::splat(TILE_ICON), egui::Sense::hover());
                    paint_icon(ui.painter(), &button.icon, icon, p.ink);
                    ui.label(egui::RichText::new(label(button)).color(p.ink));
                });
            });
        });
    if removing {
        ctx.layer_painter(shown.response.layer_id).rect_stroke(
            shown.response.rect,
            ctx.global_style().visuals.window_corner_radius,
            egui::Stroke::new(2.0, p.danger),
            egui::StrokeKind::Inside,
        );
    }
}
