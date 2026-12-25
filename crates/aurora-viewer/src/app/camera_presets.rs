// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagentcamera.cpp, newview/llagentcamera.h,
//   newview/llfloatercamera.cpp, newview/llfloatercamera.h,
//   newview/llfloatersavecamerapreset.cpp,
//   newview/llfloatersavecamerapreset.h, newview/llpresetsmanager.cpp,
//   newview/llpresetsmanager.h
//     Copyright (C) 2010-2020, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Kitty Barnett (RLVa:KB, camera preset lock)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Camera presets in the app (`camera::presets`), as the Legacy Viewer's on
//! the avatar (LLFloaterSaveCameraPreset::onBtnSave,
//! LLPresetsManager::loadPreset, indra/newview, originally LGPL 2.1).

use super::App;
use crate::camera::{CameraPreset, CameraShot, presets};
use crate::world::notifications::{Data, Kind};
use uuid::Uuid;

impl App {
    /// Save the camera where it is, in the avatar's frame, as the preset
    /// `name` (a known name is replaced); it becomes the view (onBtnSave).
    pub(super) fn save_camera_preset(&mut self, name: String) {
        if self.world.rlva.camera_preset_locked(Uuid::nil()) {
            self.camera_preset_message(aurora_i18n::tr!("camera-preset-locked").to_owned());
            return;
        }
        let (camera, focus) = self.camera.current_offsets(&self.world.agent);
        let shot = CameraShot {
            name,
            camera_offset: camera.to_array(),
            focus_offset: focus.to_array(),
        };
        log::info!("camera preset saved: {}", shot.name);
        self.settings.camera.apply_shot(&shot);
        presets::store(&mut self.settings.camera_shots, shot);
        self.settings.save();
        self.show_camera_preset();
    }

    /// The camera goes to the preset or the view just chosen, whose offsets
    /// are in the settings: over a seat's own camera too (#6937,
    /// `Camera::show_preset`), unless RLVa locks the presets
    /// (RlvActions::isCameraPresetLocked).
    pub(super) fn show_camera_preset(&mut self) {
        if self.world.rlva.camera_preset_locked(Uuid::nil()) {
            self.camera.reset_to_defaults(&mut self.world.agent, &self.settings.camera);
        } else {
            self.camera.show_preset(&mut self.world.agent, &self.settings.camera);
        }
    }

    /// Rear, Front, Side or Shoulder view, as the user saved it or as its
    /// template (LLFloaterCamera::switchToPreset): the Controls window, the
    /// system island's menu.
    pub(super) fn switch_camera_view(&mut self, view: CameraPreset) {
        self.world.rlva.user_chose_camera_view();
        self.settings.camera.apply_view(view, &self.settings.camera_views);
        self.show_camera_preset();
        self.settings.save();
    }

    /// The camera where it is becomes `view`, kept for the next sessions
    /// (LLFloaterSaveCameraPreset::onBtnSave over "Front View.xml", issue
    /// #2755): the position and the focus point in the avatar's frame, as a
    /// position saved by name.
    pub(super) fn save_camera_view(&mut self, view: CameraPreset) {
        if self.world.rlva.camera_preset_locked(Uuid::nil()) {
            self.camera_preset_message(aurora_i18n::tr!("camera-preset-locked").to_owned());
            return;
        }
        let (camera, focus) = self.camera.current_offsets(&self.world.agent);
        let saved = self
            .settings
            .camera
            .save_view(view, camera.to_array(), focus.to_array(), &mut self.settings.camera_views);
        if !saved {
            self.camera_preset_message(aurora_i18n::tr!("controls-view-not-saved", view = view.label()));
            return;
        }
        log::info!("camera view saved: {view:?} at {camera:.2?}, focus {focus:.2?}");
        self.show_camera_preset();
        self.settings.save();
    }

    /// `view` back to its template (LLPresetsManager::resetCameraPreset):
    /// shown again at once when it is the view in use.
    pub(super) fn restore_camera_view(&mut self, view: CameraPreset) {
        let shown = self.settings.camera.shown_view(&self.settings.camera_views) == Some(view);
        if !self.settings.camera_views.restore(view) {
            return;
        }
        log::info!("camera view restored: {view:?}");
        if shown {
            self.switch_camera_view(view);
        } else {
            self.settings.save();
        }
    }

    pub(super) fn delete_camera_preset(&mut self, i: usize) {
        if i < self.settings.camera_shots.len() {
            let gone = self.settings.camera_shots.remove(i);
            log::info!("camera preset deleted: {}", gone.name);
            self.settings.save();
        }
    }

    /// Show preset `i` (LLFloaterCamera::switchToPreset with its offsets).
    pub(super) fn apply_camera_preset(&mut self, i: usize) {
        if self.world.rlva.camera_preset_locked(Uuid::nil()) {
            self.camera_preset_message(aurora_i18n::tr!("camera-preset-locked").to_owned());
            return;
        }
        let Some(shot) = self.settings.camera_shots.get(i).cloned() else {
            return;
        };
        log::info!("camera preset applied: {}", shot.name);
        self.world.rlva.user_chose_camera_view();
        // (it holds the camera on the avatar: the free camera ends)
        if self.snapshots.ui.free.on {
            self.snapshots.ui.free.on = false;
            self.photo_free_camera();
        }
        self.settings.camera.apply_shot(&shot);
        self.show_camera_preset();
        self.settings.save();
    }

    /// Say why a preset was not saved or applied.
    fn camera_preset_message(&mut self, text: String) {
        self.world
            .notifications
            .push(Kind::Info, aurora_i18n::tr!("camera-presets"), text, Data::None);
    }
}
