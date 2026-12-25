// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloatersearch.cpp, newview/fsfloatersearch.h
//     Copyright (C) 2012, Cinder Roxley
//     originally LGPL 2.1 only
//   newview/lleventnotifier.cpp, newview/lleventnotifier.h,
//   newview/llgroupactions.cpp, newview/llgroupactions.h,
//   newview/llpanelgroupgeneral.cpp, newview/llpanelgroupgeneral.h,
//   newview/llslurl.cpp, newview/llslurl.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Details of the row selected in the search window, with their actions:
//! what FSFloaterSearch::displayAvatarDetails / displayGroupDetails /
//! displayParcelDetails / displayClassifiedDetails / displayEventDetails
//! show, completed with the fields of the profile panels Firestorm embeds
//! there today (key, online status, account, groups for a resident; founder
//! and enrollment for a group; category, date and fee for an event), and the
//! buttons of onBtnPeople* / onBtnGroup* / onBtnTeleport / onBtnMap /
//! onBtnEventReminder (indra/newview/fsfloatersearch.cpp, originally
//! LGPL 2.1). The place profile is the one of "Places" (`place_details.rs`).

use crate::theme::Palette;
use crate::ui::context::{self, CtxAction};
use crate::ui::place_details::Ctx;
use crate::ui::widgets::{self, ActionKind};
use crate::ui::{colors, menu};
use crate::world::names::NameScope;
use crate::world::search::Key;
use egui::{RichText, Vec2};
use uuid::Uuid;

const BUTTON_H: f32 = 26.0;
const BUTTON_GAP: f32 = 4.0;
/// The column of the labels before their values.
const LABEL_W: f32 = 118.0;

/// A button under the details.
pub(super) struct Btn<'a> {
    icon: &'a str,
    label: &'a str,
    kind: ActionKind,
    enabled: bool,
    /// Why it is greyed out, or what it does.
    tip: Option<&'a str>,
    /// The button opens this menu instead of acting.
    menu: Option<&'a dyn Fn(&mut egui::Ui)>,
}

impl<'a> Btn<'a> {
    pub(super) fn new(icon: &'a str, label: &'a str) -> Btn<'a> {
        Btn {
            icon,
            label,
            kind: ActionKind::Flat,
            enabled: true,
            tip: None,
            menu: None,
        }
    }

    pub(super) fn primary(mut self) -> Self {
        self.kind = ActionKind::Primary;
        self
    }

    pub(super) fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// A Firestorm action Aurora does not do yet: greyed, with the tooltip
    /// of the menus.
    pub(super) fn not_yet(mut self) -> Self {
        self.enabled = false;
        self.tip = Some(menu::not_yet());
        self
    }

    pub(super) fn menu(mut self, body: &'a dyn Fn(&mut egui::Ui)) -> Self {
        self.menu = Some(body);
        self
    }
}

/// Split the buttons in rows that fit `width` (their natural widths, in
/// order).
fn button_rows(ui: &egui::Ui, buttons: &[Btn], width: f32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut used = 0.0;
    for (i, b) in buttons.iter().enumerate() {
        let w = widgets::action_button_fit(ui, b.icon, b.label);
        match rows.last_mut() {
            Some(row) if used + BUTTON_GAP + w <= width => {
                row.push(i);
                used += BUTTON_GAP + w;
            }
            _ => {
                rows.push(vec![i]);
                used = w;
            }
        }
    }
    rows
}

/// The details in a scrolling area over the buttons, which stay in view.
/// Returns the index of the button clicked.
pub(super) fn pane(ui: &mut egui::Ui, p: &Palette, salt: (&str, Key), buttons: &[Btn], body: impl FnOnce(&mut egui::Ui)) -> Option<usize> {
    let rows = button_rows(ui, buttons, ui.available_width());
    let buttons_h = rows.len() as f32 * button_height(ui) + rows.len().saturating_sub(1) as f32 * BUTTON_GAP;
    // the layout also puts its spacing around the gap before the buttons
    let gaps = 8.0 + 2.0 * ui.spacing().item_spacing.y;
    let body_h = (ui.available_height() - buttons_h - gaps).max(60.0);
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .max_height(body_h)
        .show(ui, body);
    action_buttons(ui, p, buttons)
}

fn button_height(ui: &egui::Ui) -> f32 {
    (ui.fonts_mut(|f| f.row_height(&widgets::control_font(ui, 12.5))) + 2.0 * ui.spacing().button_padding.y).max(BUTTON_H)
}

fn action_buttons(ui: &mut egui::Ui, p: &Palette, buttons: &[Btn]) -> Option<usize> {
    let rows = button_rows(ui, buttons, ui.available_width());
    let height = button_height(ui);
    ui.add_space(8.0);
    let mut clicked = None;
    ui.spacing_mut().item_spacing = Vec2::splat(BUTTON_GAP);
    for row in rows {
        ui.horizontal_top(|ui| {
            for i in row {
                let b = &buttons[i];
                let resp = widgets::action_button_if(ui, p, b.icon, b.label, b.kind, Vec2::new(0.0, height), b.enabled);
                if let Some(body) = b.menu {
                    menu::dropdown(&resp, p, egui::PopupCloseBehavior::CloseOnClick, |ui| body(ui));
                } else if resp.clicked() {
                    clicked = Some(i);
                }
                if let Some(tip) = b.tip {
                    resp.on_hover_text(tip);
                }
            }
        });
    }
    clicked
}

pub(super) fn muted(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(p.muted));
}

/// A labelled value: grow the label's column with its text, or put it
/// above the value when both columns would leave too little room.
pub(super) fn field(ui: &mut egui::Ui, p: &Palette, label: &str, value: impl FnOnce(&mut egui::Ui)) {
    let font = widgets::control_font(ui, 12.0);
    let label_size = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), p.muted).size();
    let label_width = LABEL_W.max(label_size.x);
    let label = RichText::new(label).font(font).color(p.muted);
    if label_width + ui.spacing().item_spacing.x + LABEL_W > ui.available_width() {
        ui.add(egui::Label::new(label).wrap());
        value(ui);
    } else {
        ui.horizontal_top(|ui| {
            ui.allocate_ui(Vec2::new(label_width, label_size.y), |ui| {
                ui.set_min_width(label_width);
                ui.add(egui::Label::new(label).wrap());
            });
            ui.vertical(value);
        });
    }
}

pub(super) fn text_field(ui: &mut egui::Ui, p: &Palette, label: &str, value: &str) {
    field(ui, p, label, |ui| {
        ui.add(egui::Label::new(RichText::new(value).size(12.0).color(p.ink)).wrap());
    });
}

/// A resident's name as a link to the profile (LLSLURL "agent" "inspect"),
/// named whatever `@shownames` (FSFloaterSearch has no test of it).
pub(super) fn agent_link(ui: &mut egui::Ui, c: &mut Ctx, id: Uuid) {
    if id.is_nil() {
        ui.label(RichText::new(aurora_i18n::tr!("common-none")).size(12.0).color(c.p.ink));
        return;
    }
    c.want_names.insert(id);
    let name = c.world.social.name_in(NameScope::Roster, &id);
    let link = ui.add(egui::Link::new(
        RichText::new(name).size(12.0).color(colors::text(colors::get().chat_slurl)),
    ));
    if link.clicked() {
        context::request(ui.ctx(), CtxAction::RosterProfile(id));
    }
}

/// A text with emoji and clickable links in a sunken box at least `height`
/// high.
pub(super) fn text_box(ui: &mut egui::Ui, c: &mut Ctx, text: &str, height: f32) {
    let p = c.p;
    let width = ui.available_width();
    egui::Frame::new()
        .fill(p.field.gamma_multiply(0.82))
        .stroke(egui::Stroke::new(1.0, p.raised))
        .corner_radius(ui.visuals().window_corner_radius)
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width((width - 14.0).max(40.0));
            ui.set_min_height(height);
            if text.trim().is_empty() {
                ui.label(RichText::new(aurora_i18n::tr!("common-none")).size(12.5).color(p.muted));
            }
            for line in text.lines() {
                if line.is_empty() {
                    ui.add_space(6.0);
                } else {
                    crate::ui::chat::chat_text(ui, p, c.emoji, c.world, c.want_names, line, 12.5, p.ink, false);
                }
            }
        });
}

/// The rating badge and its name.
pub(super) fn rating(ui: &mut egui::Ui, p: &Palette, name: &str) {
    let size = Vec2::new(ui.available_width(), 16.0);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        widgets::maturity_badge(ui, p, name, 16.0);
        ui.label(RichText::new(name).size(12.0).color(p.ink));
    });
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use crate::ui::widgets::elide_tests::{Frames, painted};

    #[test]
    fn enlarged_french_field_labels_leave_the_value_its_own_space() {
        let p = crate::theme::Theme::default().palette();
        for width in [240.0, 400.0] {
            for scale in [1.0, 2.0] {
                let mut frames = Frames::new();
                crate::theme::Theme::default().apply(&frames.ctx, scale);
                let label = aurora_i18n::text_in("fr", "search-group-founder");
                let texts = frames.run(Vec::new(), |ui| {
                    ui.set_width(width);
                    field(ui, &p, label, |ui| {
                        ui.add(egui::Label::new(RichText::new("Orion Resident").size(12.0)).wrap());
                    });
                });
                let label = painted(&texts, label);
                let value = painted(&texts, "Orion Resident");
                assert!(!label.cut && !value.cut);
                assert!(!label.rect.intersects(value.rect), "overlap at {width}/{scale}");
                assert!(label.rect.right() <= width && value.rect.right() <= width);
            }
        }
    }
}
