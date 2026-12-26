// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/skins/default/xui/en/panel_preferences_move.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//     with changes by Liny Odell (camera kept after teleport), nya
//     (Exodus Viewer, mouselook combat options) and JogiTE Clip (patch
//     provided, camera kept after teleport)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Preferences › Camera: the Legacy Viewer's "Move & View › View" and
//! "Mouselook" camera settings (panel_preferences_move.xml), the camera
//! presets. The page's reset also brings the
//! live view back behind the avatar (`OptionsResult::reset_camera`).

use super::super::COMBO_W;
use super::super::cx::{Custom, Cx, field, fields};
use crate::camera::{CameraPreset, DEFAULT_FOV, FOV_RANGE, SMOOTHING_RANGE};

pub fn page(cx: &mut Cx, tab: usize) {
    use aurora_i18n::tr;
    match tab {
        0 => {
            cx.group(tr!("common-viewpoint"), |cx| {
                cx.greyed(cx.st.rlva_camera_preset_locked);
                let names: Vec<&str> = CameraPreset::ALL.iter().map(|v| v.label()).collect();
                cx.keywords(&names.join(" ")).row(
                    tr!("ui-options-camera-preset"),
                    tr!("ui-options-camera-firestorm-views-camera-presets"),
                    &fields!(camera.preset, camera.camera_offset, camera.focus_offset),
                    |ui, s| {
                        let mut chosen = None;
                        egui::ComboBox::from_id_salt(ui.scope_id().with("camera_preset"))
                            .width(COMBO_W)
                            .selected_text(s.camera.preset.label())
                            .show_ui(ui, |ui| {
                                for v in CameraPreset::ALL {
                                    // the one shown too: its offsets again
                                    if ui.selectable_label(s.camera.preset == v, v.label()).clicked() {
                                        chosen = Some(v);
                                    }
                                }
                            });
                        if let Some(preset) = chosen {
                            s.camera.apply_view(preset);
                        }
                        chosen.is_some()
                    },
                );
            });
            cx.group(tr!("common-camera-movement"), |cx| {
                let p = cx.p;
                cx.row(
                    tr!("ui-options-camera-viewing-angle"),
                    tr!("ui-options-camera-vertical-field-of-view-60-by-default-as-with"),
                    &field!(camera.fov),
                    |ui, s| {
                        let c = &mut s.camera;
                        let mut deg = c.fov.to_degrees();
                        // Keyboard zoom can go beyond the preference slider's
                        // narrower range; merely displaying it must not clamp it.
                        ui.spacing_mut().slider_width = super::super::SLIDER_W;
                        let ch = ui
                            .add(
                                egui::Slider::new(&mut deg, FOV_RANGE.start().to_degrees()..=FOV_RANGE.end().to_degrees())
                                    .suffix("°")
                                    .custom_parser(aurora_i18n::parse_number)
                                    .trailing_fill(true)
                                    .clamping(egui::SliderClamping::Edits),
                            )
                            .changed();
                        if ch {
                            c.fov = deg.to_radians();
                        }
                        let default = tr!("ui-options-camera-default-value");
                        if crate::ui::widgets::icon_button(ui, &p, "restore", default, true) {
                            c.fov = DEFAULT_FOV;
                            return true;
                        }
                        ch
                    },
                );
                cx.slider(
                    tr!("common-distance"),
                    tr!("ui-options-camera-camera-distance-behind-avatar-1-by-default"),
                    &field!(camera.offset_scale),
                    0.5..=3.0,
                    "×",
                );
                cx.slider(
                    tr!("ui-options-camera-transition-duration"),
                    tr!("ui-options-camera-transition-time-between-views-mouselook-return-behind-avatar-targeted"),
                    &field!(camera.zoom_time),
                    0.0..=4.0,
                    " s",
                );
                cx.slider(
                    tr!("ui-options-camera-smoothing"),
                    tr!("ui-options-camera-the-camera-follows-your-avatar-with-a-slight-lag"),
                    &field!(camera.smoothing),
                    SMOOTHING_RANGE,
                    "",
                );
                cx.slider(
                    tr!("ui-options-camera-flying-camera-lag"),
                    tr!("ui-options-camera-while-airborne-the-camera-lags-according-to-speed-2"),
                    &field!(camera.dynamic_strength),
                    0.0..=30.0,
                    "",
                );
            });
        }
        1 => {
            cx.group(tr!("common-behavior"), |cx| {
                cx.toggle(
                    tr!("ui-options-camera-esc-turns-avatar"),
                    tr!("ui-options-camera-esc-keeps-the-camera-direction-and-turns-the-avatar"),
                    &field!(camera.reset_view_turns_avatar),
                );
                cx.toggle(
                    tr!("ui-options-camera-click-my-avatar-keep-camera"),
                    tr!("ui-options-camera-clicking-your-avatar-does-not-return-the-camera-behind"),
                    &field!(camera.click_avatar_keeps_camera),
                );
                cx.toggle(
                    tr!("ui-options-camera-follow-the-targeted-object"),
                    tr!("ui-options-camera-the-camera-follows-the-object-it-is-focused-on"),
                    &field!(camera.track_focus_object),
                );
                cx.toggle(
                    tr!("ui-options-camera-follow-hover-height"),
                    tr!("ui-options-camera-avatar-hover-height-also-moves-the-camera"),
                    &field!(camera.hover_affects_camera),
                );
            });
            cx.group(tr!("common-limits"), |cx| {
                cx.toggle(
                    tr!("ui-options-camera-unrestricted-camera"),
                    tr!("ui-options-camera-the-camera-can-go-below-ground-and-closer-to"),
                    &field!(camera.disable_constraints),
                );
                cx.toggle(
                    tr!("ui-options-camera-walk-through-objects"),
                    tr!("ui-options-camera-ignore-the-simulator-pushing-the-camera-in-front-of"),
                    &field!(camera.ignore_sim_constraints),
                );
            });
        }
        _ => mouselook(cx),
    }
    // the rest of the camera's settings (written by its shortcuts, its
    // windows): the page's reset puts them back too, as "Reset camera" did
    cx.track(&Custom {
        path: "camera",
        modified: |s, d| s.camera != d.camera,
        reset: |s, d| s.camera = d.camera.clone(),
    });
}

/// Preferences › Camera › Mouselook: the Legacy Viewer's mouselook rows.
fn mouselook(cx: &mut Cx) {
    use aurora_i18n::tr;
    cx.group(tr!("common-mouselook"), |cx| {
        cx.toggle(
            tr!("ui-options-camera-follow-eyes"),
            tr!("ui-options-camera-follow-eyes-tip"),
            &field!(camera.mouselook_follow_eyes),
        );
        cx.toggle(
            tr!("ui-options-camera-alt-right-click-menu"),
            tr!("ui-options-camera-alt-right-click-menu-tip"),
            &field!(camera.mouselook_alt_right_menu),
        );
        cx.toggle(
            tr!("ui-options-camera-exit-with-mouse-wheel"),
            tr!("ui-options-camera-scroll-toward-yourself-to-leave-mouselook"),
            &field!(camera.wheel_exits_mouselook),
        );
        cx.toggle(
            tr!("ui-options-camera-show-interface"),
            tr!("ui-options-camera-show-interface-tip"),
            &field!(camera.show_interface_in_mouselook),
        );
    });
}
