//! The quality choices of the frame rate's right-click menu.

use super::{BarAction, StatusInfo};
use crate::graphics_presets::Preset;
use crate::theme::Palette;
use crate::ui::menu;
use aurora_i18n::tr;

pub(super) fn choices(ui: &mut egui::Ui, p: &Palette, st: &StatusInfo, action: &mut BarAction) {
    menu::section(ui, p, tr!("ui-bars-graphics-presets"));
    let custom = st.graphics_saved.iter().any(|(_, active)| *active);
    for preset in Preset::ALL {
        if menu::check(
            ui,
            p,
            "device-desktop-filled",
            preset.label(),
            !custom && st.graphics_preset == Some(preset),
            true,
        ) {
            *action = BarAction::GraphicsPreset(preset);
        }
    }
    if !st.graphics_saved.is_empty() {
        menu::section(ui, p, tr!("graphics-saved-title"));
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("graphics_saved_list")
            .max_height(132.0)
            .show(ui, |ui| {
                for (name, active) in &st.graphics_saved {
                    if menu::check(ui, p, "device-floppy-filled", name, *active, true) {
                        *action = BarAction::SavedGraphicsPreset(name.clone());
                    }
                }
            });
    }
    menu::separator(ui, p);
    let cap = tr!("graphics-fps-cap", limit = st.fps_limit);
    if menu::check(ui, p, "gauge-filled", &cap, st.fps_cap, true) {
        *action = BarAction::FpsCap(!st.fps_cap);
    }
    if menu::item(ui, p, "adjustments-filled", tr!("ui-bars-open-graphics-preferences")) {
        *action = BarAction::GraphicsPreferences;
    }
}
