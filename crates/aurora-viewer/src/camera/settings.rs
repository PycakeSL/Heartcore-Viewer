// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloaterposer.cpp, newview/fsfloaterposer.h
//     Copyright (c) 2024 Angeldark Raymaker @ Second Life
//     originally LGPL 2.1 only
//   newview/llagent.cpp, newview/llagent.h, llmath/llcamera.cpp,
//   llmath/llcamera.h, newview/llfloatercamera.cpp, newview/llfloatercamera.h,
//   newview/llviewercamera.cpp,
//   newview/llviewercamera.h, newview/llviewermenu.cpp
//     Copyright (C) 2010-2020, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Ansariel Hiller (FS:Ansariel, zoom time and smoothing
//     in camera presets)
//   newview/app_settings/camera/Front.xml,
//   newview/app_settings/camera/Rear.xml,
//   newview/app_settings/camera/Side.xml, newview/app_settings/camera/TPP.xml,
//   newview/app_settings/settings.xml,
//   newview/skins/default/xui/en/floater_phototools.xml,
//   newview/skins/default/xui/en/floater_phototools_camera.xml,
//   newview/skins/default/xui/en/panel_preferences_move.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//     with changes by PanteraPolnocy (FS:PP, camera and mouselook options),
//     Ansariel Hiller (FS:Ansariel, mouselook options), Cinder Roxley (FS:CR,
//     no camera reset on movement), Liny Odell (no camera reset on teleport),
//     JogiTE Clip (patch provided, that option's checkbox), Zi Ree (FS:Zi,
//     view reset turns the avatar; FIRE-360, camera kept on a click on
//     oneself), Selo Jacobus (patch provided, mouselook
//     instructions), nya (Exodus Viewer, mouselook combat),
//     Chalice Yao (NaCl viewer, mouselook zoom) and paperwork (FIRE-6004,
//     Phototools camera smoothing)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Camera preferences, with Firestorm's setting names and defaults
//! (indra/newview/app_settings/settings.xml, app_settings/camera/*.xml and
//! panel_preferences_move.xml).

use glam::Vec3;
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod loading_tests {
    use super::*;

    #[test]
    fn eye_following_defaults_off_and_keeps_a_saved_choice() {
        let mut settings: CameraSettings = serde_json::from_str("{}").unwrap();
        assert!(!settings.mouselook_follow_eyes);
        settings.mouselook_follow_eyes = true;
        let saved = serde_json::to_string(&settings).unwrap();
        assert!(serde_json::from_str::<CameraSettings>(&saved).unwrap().mouselook_follow_eyes);
    }

    #[test]
    fn a_file_with_the_removed_choices_loads_and_keeps_its_offsets() {
        let old = r#"{"preset":"Custom","camera_offset":[-4.0,0.5,1.0],"fov":1.2,"enable_mouselook":false,
            "show_avatar_in_mouselook":false,"show_mouselook_instructions":true,
            "third_person_follow_joint":"Head","third_person_follow_intensity":75}"#;
        let loaded: CameraSettings = serde_json::from_str(old).unwrap();
        assert_eq!(loaded.preset, CameraPreset::Rear);
        assert_eq!((loaded.camera_offset, loaded.fov), ([-4.0, 0.5, 1.0], 1.2));
        assert_eq!(loaded.shown_view(), None, "moved away from the Rear view");
    }
}

/// Firestorm camera presets (app_settings/camera/*.xml).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CameraPreset {
    /// Rear.xml (SL default). Also what an older settings file calls
    /// "Custom": its offsets stay as they were moved.
    #[default]
    #[serde(alias = "Custom")]
    Rear,
    /// Front.xml: the camera faces the avatar.
    Front,
    /// Side.xml.
    Side,
    /// TPP.xml ("Shoulder View").
    Shoulder,
}

impl CameraPreset {
    pub const ALL: [CameraPreset; 4] = [CameraPreset::Rear, CameraPreset::Front, CameraPreset::Side, CameraPreset::Shoulder];

    pub fn label(self) -> &'static str {
        match self {
            CameraPreset::Rear => aurora_i18n::tr!("camera-settings-rear-view"),
            CameraPreset::Front => aurora_i18n::tr!("camera-settings-front-view"),
            CameraPreset::Side => aurora_i18n::tr!("camera-settings-side-view"),
            CameraPreset::Shoulder => aurora_i18n::tr!("camera-settings-shoulder-view"),
        }
    }

    /// CameraOffsetRearView, FocusOffsetRearView and CameraOffsetScale of the
    /// preset's template (app_settings/camera/<Name>.xml).
    pub fn values(self) -> ([f32; 3], [f32; 3], f32) {
        match self {
            CameraPreset::Rear => ([-3.0, 0.0, 0.75], [1.0, 0.0, 1.0], 1.0),
            CameraPreset::Front => ([2.2, 0.0, 0.0], [0.0, 0.0, 0.0], 1.0),
            CameraPreset::Side => ([-1.0, 0.7, 0.5], [1.5, 0.7, 1.0], 1.0),
            CameraPreset::Shoulder => ([-3.0, -0.4, -0.2], [0.9, -0.7, 0.2], 1.1),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraSettings {
    /// The view chosen last; the Ctrl and Shift wheel move the offsets away
    /// from it (`shown_view`).
    pub preset: CameraPreset,
    /// CameraOffsetRearView: camera offset from the avatar (x forward, y left, z up).
    pub camera_offset: [f32; 3],
    /// FocusOffsetRearView: point looked at, relative to the avatar.
    pub focus_offset: [f32; 3],
    /// CameraOffsetScale ("Distance").
    pub offset_scale: f32,
    /// CameraAngle: vertical field of view, radians ("Viewing angle").
    pub fov: f32,
    /// ZoomTime: seconds of a transition between camera modes.
    pub zoom_time: f32,
    /// CameraPositionSmoothing ("Smoothing"), × 0.02 s half-life. Limits:
    /// `SMOOTHING_RANGE`.
    pub smoothing: f32,
    /// DynamicCameraStrength: lag behind the avatar in the air (0 = none, 30 = avatar velocity).
    pub dynamic_strength: f32,
    /// DisableCameraConstraints.
    pub disable_constraints: bool,
    /// FSIgnoreSimulatorCameraConstraints: ignore the simulator's push out of objects.
    pub ignore_sim_constraints: bool,
    /// ClickOnAvatarKeepsCamera.
    pub click_avatar_keeps_camera: bool,
    /// ResetViewTurnsAvatar: Escape turns the avatar to the camera direction.
    pub reset_view_turns_avatar: bool,
    /// HoverHeightAffectsCamera.
    pub hover_affects_camera: bool,
    /// TrackFocusObject: the camera follows the moving object it is focused on.
    pub track_focus_object: bool,
    /// Optional animated eye position; mouse aim never follows head rotation.
    pub mouselook_follow_eyes: bool,
    /// FSScrollWheelExitsMouselook.
    pub wheel_exits_mouselook: bool,
    /// The angle of the right-button zoom in mouselook, remembered from one
    /// hold to the next (`_NACL_MLFovValues` y; mouselook_zoom.rs); none
    /// until the wheel set one, the hold then keeping the normal angle.
    pub mouselook_zoom_fov: Option<f32>,
    /// FSEnableRightclickMenuInMouselook: Alt + right click opens the
    /// context menu in mouselook (otherwise the right button only zooms).
    pub mouselook_alt_right_menu: bool,
    /// FSMouselookCombatFeatures (off): the name and distance of the avatar
    /// ahead under the crosshair; ExodusMouselookIFF (off): arrows toward
    /// the avatars out of view within ExodusMouselookIFFRange (380 m)
    /// (`ui::mouselook_combat`).
    pub mouselook_combat: bool,
    pub mouselook_iff: bool,
    pub mouselook_iff_range: f32,
    /// FSShowInterfaceInMouselook (FIRE-8868, off): the bars stay in
    /// mouselook; otherwise they go (LLAgent::changeCameraToMouselook) and
    /// the chat bar only shows with text in it.
    pub show_interface_in_mouselook: bool,
}

impl Default for CameraSettings {
    fn default() -> Self {
        let (camera_offset, focus_offset, offset_scale) = CameraPreset::Rear.values();
        CameraSettings {
            preset: CameraPreset::Rear,
            camera_offset,
            focus_offset,
            offset_scale,
            fov: DEFAULT_FOV,
            zoom_time: 0.4,
            smoothing: 1.0,
            dynamic_strength: 2.0,
            // both off, as DisableCameraConstraints and
            // FSIgnoreSimulatorCameraConstraints in the Second Life viewer
            // and Firestorm: the camera stays above ground and a little
            // away from objects, and stops in front of walls. A camera
            // aimed at its own focus can still leave the draw-distance
            // sphere around the avatar (deliberate; they do not). They were
            // on from 2026-10-16; version 33 of the settings turns them off
            // once (`Settings::sanitized`).
            disable_constraints: false,
            ignore_sim_constraints: false,
            click_avatar_keeps_camera: false,
            reset_view_turns_avatar: false,
            hover_affects_camera: false,
            track_focus_object: true,
            mouselook_follow_eyes: false,
            wheel_exits_mouselook: true,
            // no zoom until the wheel is turned once while the button is held
            mouselook_zoom_fov: None,
            mouselook_alt_right_menu: false,
            mouselook_combat: false,
            mouselook_iff: false,
            mouselook_iff_range: 380.0,
            show_interface_in_mouselook: false,
        }
    }
}

/// LLZoomer (indra/newview/llviewermenu.cpp) changes the saved default lens,
/// bounded by LLCamera::getMinView/getMaxView and any RLVa limits.
pub fn zoom_lens(fov: f32, factor: Option<f32>, aspect: f32, limits: Option<(f32, f32)>) -> f32 {
    let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 1.0 };
    let low = (5.0f32.to_radians() / aspect.min(1.0)).min(175.0f32.to_radians());
    let high = (175.0f32.to_radians() / aspect.max(1.0)).max(low);
    let (low, high) = limits.map_or((low, high), |(a, b)| {
        let a = a.clamp(low, high);
        (a, b.clamp(a, high))
    });
    factor.map_or(DEFAULT_FOV, |factor| fov * factor).clamp(low, high)
}

/// DEFAULT_FIELD_OF_VIEW (60°).
pub const DEFAULT_FOV: f32 = std::f32::consts::FRAC_PI_3;
/// LLViewerCamera min / max view angles of the "Viewing angle" slider.
pub const FOV_RANGE: std::ops::RangeInclusive<f32> = 0.17..=2.97;
/// CameraPositionSmoothing: the limits of Phototools' "Cam. Smoothing" slider
/// (floater_phototools_camera.xml, floater_phototools.xml), up to a half-life
/// of 6 s, and not the 9 of panel_preferences_move.xml: both sliders drive the
/// same setting, and Aurora has one.
pub const SMOOTHING_RANGE: std::ops::RangeInclusive<f32> = 0.0..=300.0;

impl CameraSettings {
    pub fn camera_offset(&self) -> Vec3 {
        Vec3::from(self.camera_offset)
    }

    pub fn focus_offset(&self) -> Vec3 {
        Vec3::from(self.focus_offset)
    }

    /// Switch to `preset`: its offsets.
    pub fn apply_view(&mut self, preset: CameraPreset) {
        self.preset = preset;
        (self.camera_offset, self.focus_offset, self.offset_scale) = preset.values();
    }

    /// The view the camera shows: the one chosen, unless the wheel moved its
    /// offsets since. The distance is apart: it is a setting of its own in
    /// Preferences.
    pub fn shown_view(&self) -> Option<CameraPreset> {
        let (camera_offset, focus_offset, _) = self.preset.values();
        (self.camera_offset == camera_offset && self.focus_offset == focus_offset).then_some(self.preset)
    }

    /// Settings coming from an edited or older file: finite and in range.
    pub fn sanitized(mut self) -> CameraSettings {
        let d = CameraSettings::default();
        let finite3 = |v: [f32; 3]| v.iter().all(|x| x.is_finite());
        if !finite3(self.camera_offset) || Vec3::from(self.camera_offset).length() < 0.01 {
            self.camera_offset = d.camera_offset;
        }
        if !finite3(self.focus_offset) {
            self.focus_offset = d.focus_offset;
        }
        let fix = |v: f32, lo: f32, hi: f32, def: f32| if v.is_finite() { v.clamp(lo, hi) } else { def };
        self.offset_scale = fix(self.offset_scale, 0.5, 3.0, d.offset_scale);
        self.fov = fix(self.fov, 5.0f32.to_radians(), 175.0f32.to_radians(), d.fov);
        self.mouselook_zoom_fov = super::mouselook_zoom::sanitize(self.mouselook_zoom_fov);
        self.zoom_time = fix(self.zoom_time, 0.0, 4.0, d.zoom_time);
        self.smoothing = fix(self.smoothing, *SMOOTHING_RANGE.start(), *SMOOTHING_RANGE.end(), d.smoothing);
        self.dynamic_strength = fix(self.dynamic_strength, 0.0, 30.0, d.dynamic_strength);
        self.mouselook_iff_range = fix(self.mouselook_iff_range, 0.0, 500.0, d.mouselook_iff_range);
        self
    }
}

#[cfg(test)]
mod smoothing_range_tests {
    use super::*;

    #[test]
    fn a_saved_smoothing_keeps_the_whole_range_and_only_the_range() {
        let saved = |smoothing| {
            CameraSettings {
                smoothing,
                ..Default::default()
            }
            .sanitized()
            .smoothing
        };
        assert_eq!(saved(300.0), 300.0);
        assert_eq!(saved(301.0), 300.0);
        assert_eq!(saved(-1.0), 0.0);
        assert_eq!(saved(f32::NAN), CameraSettings::default().smoothing);
        // the default stays the Legacy Viewer's
        assert_eq!(CameraSettings::default().smoothing, 1.0);
    }
}

#[cfg(test)]
mod lens_zoom_tests {
    use super::*;

    #[test]
    fn lens_steps_reset_and_respect_window_and_script_limits() {
        let wide = 16.0 / 9.0;
        let inside = zoom_lens(DEFAULT_FOV, Some(1.0 / 1.2), wide, None);
        assert!((inside - DEFAULT_FOV / 1.2).abs() < 1e-6);
        assert!((zoom_lens(inside, Some(1.2), wide, None) - DEFAULT_FOV).abs() < 1e-6);
        assert_eq!(zoom_lens(inside, None, wide, None), DEFAULT_FOV);
        assert_eq!(zoom_lens(0.001, Some(1.0), wide, None), 5.0f32.to_radians());
        assert_eq!(zoom_lens(10.0, Some(1.0), wide, None), 175.0f32.to_radians() / wide);
        assert_eq!(zoom_lens(0.001, Some(1.0), 0.5, None), 10.0f32.to_radians());
        assert_eq!(zoom_lens(DEFAULT_FOV, None, wide, Some((0.3, 0.7))), 0.7);
        let saved = CameraSettings {
            fov: 5.0f32.to_radians(),
            ..Default::default()
        };
        assert_eq!(saved.sanitized().fov, 5.0f32.to_radians());
    }
}
