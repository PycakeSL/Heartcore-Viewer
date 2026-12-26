// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llui/llfloater.cpp, llui/llfloater.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Hecklezz (FS:TJ, hidden help buttons)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The right-click menu of a window's title bar: every action of the window,
//! the ones its bar draws as buttons and the ones of the menu alone
//! (`Floater::menu_action`).

/// What a title bar's right-click menu asked of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Collapse,
    /// The window's own button at this place of `Floater::actions`.
    Action(usize),
    Reset,
    Close,
}

/// A window as its title bar's menu lists it.
pub(super) struct MenuWindow<'a> {
    /// The icon and the words of its collapse button as it stands
    /// (collapse or expand).
    pub collapse: (&'static str, &'static str),
    /// (place in `Floater::actions`, icon, tooltip) of each of its own
    /// buttons the menu lists.
    pub actions: Vec<(usize, &'a str, &'a str)>,
    pub help: Option<&'a str>,
    pub closable: bool,
}

/// The title bar's right-click menu: every action of the window, then Close.
/// Returns the action picked.
pub(super) fn menu(ui: &mut egui::Ui, p: &crate::theme::Palette, w: &MenuWindow) -> Option<Pick> {
    use crate::ui::menu;
    let mut pick = None;
    let (icon, label) = w.collapse;
    if menu::item(ui, p, icon, label) {
        pick = Some(Pick::Collapse);
    }
    for &(i, icon, tip) in &w.actions {
        if menu::item(ui, p, icon, tip) {
            pick = Some(Pick::Action(i));
        }
    }
    if let Some(help) = w.help {
        menu::submenu(ui, p, "help-circle-filled", aurora_i18n::tr!("ui-title-buttons-help"), true, |ui| {
            ui.set_max_width(320.0);
            ui.label(egui::RichText::new(help).color(p.ink));
        });
    }
    if menu::item(ui, p, super::RESET_ICON, aurora_i18n::tr!("common-window-reset")) {
        pick = Some(Pick::Reset);
    }
    if w.closable {
        menu::separator(ui, p);
        if menu::item(ui, p, "x", aurora_i18n::tr!("common-close")) {
            pick = Some(Pick::Close);
        }
    }
    pick
}
