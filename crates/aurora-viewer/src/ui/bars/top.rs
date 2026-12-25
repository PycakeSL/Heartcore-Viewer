// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/lltoolbarview.cpp, newview/lltoolbarview.h
//     Copyright (C) 2011, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! A fourth toolbar in the top row, sharing the existing button renderer,
//! menus, microphone, overflow scrolling and drag/drop machinery.

use super::{BarAction, ButtonLook, MicButton, Row, islands, natural_width, sizing, toolbar_row};
use crate::theme::Palette;
use crate::ui::{
    Panels,
    icons::Icons,
    toolbar::{Bar, ToolbarSettings, ToolbarUi},
};
use egui::{Id, Rect, Vec2};

pub fn button(command: &str, icon: &str) -> crate::ui::skin::ToolButton {
    crate::ui::skin::ToolButton {
        command: command.into(),
        icon: icon.into(),
        tooltip: String::new(),
    }
}

pub fn native_styled(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    button: &crate::ui::skin::ToolButton,
    rect: Rect,
    id: Id,
    mode: crate::ui::toolbar::ButtonMode,
) -> egui::Response {
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    islands::slot_face(ui, p, rect, response.hovered() || open, false);
    let appearance = crate::ui::toolbar::appearance::get(ui.ctx(), &button.command);
    let look = ButtonLook {
        size: rect.size(),
        icon: islands::ICON,
        mode: appearance
            .mode
            .or(crate::ui::toolbar::blocks::saved_style(ui.ctx(), &button.command).mode)
            .unwrap_or(mode),
        left: false,
        opens: egui::RectAlign::BOTTOM_START,
        editing: false,
    };
    let label = crate::ui::toolbar::label(button);
    let (icon, text) = super::content(ui, rect, look, label);
    if let Some(rect) = icon {
        super::paint_icon(
            ui,
            icons,
            appearance.icon.as_deref().unwrap_or(&button.icon),
            rect,
            islands::ICON,
            p.ink,
        );
    }
    if let Some((left, room)) = text {
        crate::ui::widgets::paint_elided(
            ui,
            label,
            egui::pos2(left, rect.center().y),
            room,
            egui::FontId::proportional(super::sizing::LABEL_FONT),
            p.ink,
        );
    }
    response.on_hover_text(label)
}

fn rect_id() -> Id {
    Id::unique("custom_top_toolbar_rect")
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    toolbar: &mut ToolbarUi,
    settings: &ToolbarSettings,
    panels: &mut Panels,
    mic: &mut MicButton,
    base: &Row,
) -> BarAction {
    let style = settings.top_style.resolve(Bar::Top);
    let row = Row {
        bar: Bar::Top,
        style,
        ..*base
    };
    let display = crate::ui::toolbar::structure::Display::for_bar(ui.ctx(), Bar::Top, &settings.top, row.editing);
    let buttons = display.buttons();
    let mut action = BarAction::None;
    let split = buttons
        .iter()
        .any(|button| crate::ui::toolbar::structure::is_separator(&button.command))
        || sizing::has_alignment(ui.ctx(), buttons);
    // The chat block's island alone hangs under the bar's row for the recent
    // emojis' row and for a paragraph, as it rises over the dock's
    // (`dock::bottom`): the bar and its other islands keep their height (the
    // human's report, 2026-11-27: the whole line grew). A bar in one piece
    // has no island of the chat's to lower, and is as high as its chat
    // block; so is the Legacy Viewer's.
    if split && !row.editing && !row.floating && buttons.iter().any(|button| button.command == "bar_chat") {
        super::chrome::lift_chat(ui.ctx());
    }
    let height = buttons
        .iter()
        .filter(|button| crate::ui::toolbar::structure::is_block(&button.command))
        .map(|button| super::chrome::height(ui.ctx(), &button.command))
        .fold(islands::HEIGHT, f32::max);
    let mut body = |ui: &mut egui::Ui, rect: Rect| {
        crate::ui::toolbar::edit_mode::region(ui, p, Bar::Top, rect, buttons.is_empty());
        let target = ui.interact(rect, Id::unique("top_toolbar_background"), egui::Sense::click());
        toolbar.context(&target, p, Bar::Top, style, None, settings.locked);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(islands::PAD, 0.0))));
        child.set_clip_rect(rect);
        let rects = crate::ui::scroll_area::ScrollArea::horizontal()
            .id_salt("composed_top_toolbar_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = islands::GAP;
                    let mut natural: Vec<_> = buttons
                        .iter()
                        .map(|button| natural_width(ui.ctx(), button, style.mode, islands::SLOT, islands::ICON, 38.0))
                        .collect();
                    // the place's name whole before stretch spaces share the
                    // rest (#5338); a bar without one is left as it was
                    sizing::grow_navigation(ui.ctx(), buttons, &mut natural, rect.width() - islands::PAD * 2.0, islands::GAP);
                    let mut widths = sizing::toolbar(
                        ui.ctx(),
                        buttons,
                        &natural,
                        style.sizing,
                        style.mode != crate::ui::toolbar::ButtonMode::IconsOnly,
                        rect.width() - islands::PAD * 2.0,
                        islands::GAP,
                        islands::SLOT,
                    );
                    let total = widths.iter().sum::<f32>() + islands::GAP * buttons.len().saturating_sub(1) as f32;
                    let aligned = sizing::alignment(
                        ui.ctx(),
                        buttons,
                        &mut widths,
                        rect.width() - islands::PAD * 2.0,
                        islands::GAP,
                        style,
                    );
                    if aligned.is_none()
                        && let Some(index) = buttons.iter().position(|button| button.command == "bar_navigation")
                        && widths[index] > 0.0
                    {
                        widths[index] += (rect.width() - islands::PAD * 2.0 - total).max(0.0);
                    }
                    let total = widths.iter().sum::<f32>() + islands::GAP * buttons.len().saturating_sub(1) as f32;
                    ui.add_space(aligned.unwrap_or_else(|| sizing::place(style.align, 0.0, rect.width() - islands::PAD * 2.0, total)));
                    let look = |button: &crate::ui::skin::ToolButton| {
                        let index = buttons
                            .iter()
                            .position(|candidate| candidate.command == button.command)
                            .unwrap_or(0);
                        ButtonLook {
                            size: Vec2::new(widths.get(index).copied().unwrap_or(islands::SLOT), islands::SLOT),
                            icon: islands::ICON,
                            mode: style.mode,
                            left: false,
                            opens: egui::RectAlign::BOTTOM_START,
                            editing: row.editing,
                        }
                    };
                    toolbar_row(ui, p, icons, buttons, look, toolbar, panels, mic, &row, &mut action)
                })
                .inner
            })
            .inner;
        let drop = ui.interact(rect, Id::unique("top_toolbar_drop"), egui::Sense::hover());
        toolbar.drop_bar(&drop, Bar::Top, display.original(), &display.full_rects(&rects), settings.locked);
    };
    let screen = crate::ui::bar_scale::screen(ui.ctx());
    let rect = Rect::from_min_size(
        screen.min + Vec2::splat(islands::MARGIN),
        Vec2::new(screen.width() - islands::MARGIN * 2.0, height),
    );
    let ctx = ui.ctx().clone();
    ctx.data_mut(|data| data.insert_temp(rect_id(), rect));
    islands::area_surface(&ctx, p, "composed_top_toolbar", rect, !split && !row.editing, |ui| body(ui, rect));

    action
}
