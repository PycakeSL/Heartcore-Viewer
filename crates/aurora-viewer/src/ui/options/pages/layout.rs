// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llhudtext.cpp, newview/llhudtext.h, llui/llfloater.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by minerjr (FS:minerjr, floating text background), Hecklezz
//     (FS:TJ, hidden help buttons) and Ansariel Hiller (FS:Ansariel, floating
//     text fading)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Preferences › Layout: the bars and the windows (panel_preferences_UI.xml
//! and Aurora's islands), the objects' floating texts and what opens at startup.

use super::super::cx::{Cx, Nothing, field};

pub fn page(cx: &mut Cx, tab: usize) {
    use aurora_i18n::tr;
    match tab {
        0 => {
            cx.group(tr!("ui-options-bars"), |cx| {
                // the bars' own scale, beside the windows' (the zoom keys
                // move both); applied each frame like the windows'
                cx.wide().row_with(
                    tr!("ui-options-bar-scale"),
                    tr!("ui-options-bar-scale-help"),
                    &field!(bar_scale),
                    |ui, s, st, r| {
                        r.ui_scale_changed |= st.bar_scale.show_bars(ui, &mut s.bar_scale);
                        false
                    },
                );
                // the Legacy Viewer's Stand / Stop flying panel
                cx.toggle(
                    tr!("ui-options-stand-fly-panel"),
                    tr!("ui-options-stand-fly-panel-help"),
                    &field!(show_stand_fly_panel),
                );
                // the place island of the Aurora bars (also in its right-click menu)
                cx.toggle(
                    tr!("ui-options-place-bar-stretch"),
                    tr!("ui-options-place-bar-stretch-help"),
                    &field!(place_bar_stretch),
                );
                cx.toggle(
                    tr!("ui-options-place-bar-rights-text"),
                    tr!("ui-options-place-bar-rights-text-help"),
                    &field!(place_bar_rights_text),
                );
                // also in the favourites' own menus
                use crate::settings::FavoritesAccess;
                cx.choice(
                    tr!("ui-options-favorites-access"),
                    tr!("ui-options-favorites-access-help"),
                    &field!(favorites_access),
                    &[
                        (FavoritesAccess::Menu, tr!("favorites-access-menu"), false),
                        (FavoritesAccess::Row, tr!("favorites-access-row"), false),
                        (FavoritesAccess::Dock, tr!("favorites-access-dock"), false),
                    ],
                );
                // panel_preferences_UI.xml "Show currency balance"; also the
                // balance's right click and the account island's
                cx.toggle(
                    tr!("ui-options-show-balance"),
                    tr!("ui-options-show-balance-help"),
                    &field!(show_balance),
                );
                // the L$ received and spent under it (#2675), each on its
                // own; also the balance's right click and the account island's
                cx.toggle(
                    tr!("ui-options-balance-received"),
                    tr!("ui-options-balance-received-hint"),
                    &field!(balance_shows_received),
                );
                cx.toggle(
                    tr!("ui-options-balance-spent"),
                    tr!("ui-options-balance-spent-hint"),
                    &field!(balance_shows_spent),
                );
                // also a left click on the clock, and the island's right click
                use crate::settings::ClockZone;
                cx.choice(
                    tr!("ui-options-clock-zone"),
                    tr!("ui-options-clock-zone-help"),
                    &field!(system_island.clock_zone),
                    &[
                        (ClockZone::Slt, tr!("ui-options-clock-zone-slt"), false),
                        (ClockZone::Local, tr!("ui-options-clock-zone-local"), false),
                    ],
                );
                cx.toggle(
                    tr!("ui-options-clock-seconds"),
                    tr!("ui-options-clock-seconds-help"),
                    &field!(system_island.clock_seconds),
                );
                use crate::settings::ClockFormat;
                cx.choice(
                    tr!("ui-options-clock-format"),
                    tr!("ui-options-clock-format-help"),
                    &field!(system_island.clock_format),
                    &[
                        (ClockFormat::Auto, tr!("ui-options-clock-format-auto"), false),
                        (ClockFormat::H12, tr!("ui-options-clock-format-12"), false),
                        (ClockFormat::H24, tr!("ui-options-clock-format-24"), false),
                    ],
                );
            });
            cx.group(tr!("common-windows"), |cx| {
                // the interface's zoom has its own path, each frame
                cx.wide().row_with(
                    tr!("ui-options-window-scale"),
                    tr!("ui-options-window-scale-help"),
                    &field!(ui_scale),
                    |ui, s, st, r| {
                        r.ui_scale_changed |= st.interface_scale.show(ui, &mut s.ui_scale);
                        false
                    },
                );
                cx.toggle(
                    tr!("ui-options-snap-windows"),
                    tr!("ui-options-snap-windows-help"),
                    &field!(snap_windows),
                );
                cx.toggle(
                    tr!("ui-options-display-recovery"),
                    tr!("ui-options-display-recovery-help"),
                    &field!(window_display_recovery),
                );
                let p = cx.p;
                // not a setting: the windows' layout (ui_layout.ron), which
                // "Reset everything…" also forgets with every setting
                cx.link_as("layout.reset_windows").row_with(
                    tr!("ui-options-reset-windows"),
                    tr!("ui-options-reset-windows-help"),
                    &Nothing,
                    |ui, _, st, _| {
                        use crate::ui::widgets::{ActionKind, action_button};
                        let button = action_button(
                            ui,
                            &p,
                            "restore",
                            tr!("ui-options-reset-windows-button"),
                            ActionKind::Flat,
                            egui::Vec2::new(0.0, 26.0),
                        );
                        if button.clicked() {
                            st.confirm_reset = Some(super::super::ResetAsk::Windows);
                        }
                        false
                    },
                );
                cx.toggle(
                    tr!("ui-options-loading-backdrop"),
                    tr!("ui-options-loading-and-teleport-screens-show-your-last-view-blurred"),
                    &field!(loading_backdrop),
                );
            });
        }
        1 => floating_text(cx),
        _ => cx.group(tr!("ui-options-at-startup"), |cx| {
            cx.toggle(tr!("ui-options-conversations-at-startup"), "", &field!(show_chat));
            cx.toggle(tr!("ui-options-mini-map-at-startup"), "", &field!(show_minimap));
        }),
    }
}

/// The objects' floating texts (llSetText): the Legacy Viewer's options of
/// panel_preferences_UI.xml (FSHudTextFadeDistance, FSHudTextFadeRange,
/// FSHudTextUseHoverHighlight, FSHudTextShowBackground) and
/// panel_preferences_colors.xml (FSHudTextBackgroundOpacity), with its
/// ranges.
fn floating_text(cx: &mut Cx) {
    use crate::settings::FloatingTextBackground as Bg;
    use aurora_i18n::tr;
    cx.group(tr!("ui-options-floating-text"), |cx| {
        cx.slider(
            tr!("ui-options-floating-text-fade-distance"),
            tr!("ui-options-floating-text-fade-distance-help"),
            &field!(floating_text_fade_distance),
            0.0..=64.0,
            " m",
        );
        cx.slider(
            tr!("ui-options-floating-text-fade-range"),
            tr!("ui-options-floating-text-fade-range-help"),
            &field!(floating_text_fade_range),
            0.25..=32.0,
            " m",
        );
        cx.toggle(
            tr!("ui-options-floating-text-highlight"),
            tr!("ui-options-floating-text-highlight-help"),
            &field!(floating_text_hover_highlight),
        );
        // the hovered object's background needs the highlight (LLHUDText::renderText)
        let why = (!cx.s.floating_text_hover_highlight).then(|| tr!("ui-options-floating-text-background-hovered-why"));
        cx.combo_blocked(
            tr!("ui-options-floating-text-background"),
            tr!("ui-options-floating-text-background-help"),
            &field!(floating_text_background),
            &[
                (Bg::Off, tr!("ui-options-floating-text-background-off"), None),
                (Bg::Hovered, tr!("ui-options-floating-text-background-hovered"), why),
                (Bg::All, tr!("ui-options-floating-text-background-all"), None),
            ],
        );
        let off = cx.s.floating_text_background == Bg::Off;
        cx.subs(off, |cx| {
            cx.slider(
                tr!("ui-options-floating-text-background-opacity"),
                "",
                &field!(floating_text_background_opacity),
                0.0..=1.0,
                "",
            );
        });
    });
}
