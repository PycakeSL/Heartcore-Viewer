// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagentcamera.cpp, newview/llagentcamera.h,
//   newview/llfloatercamera.cpp, newview/llfloatercamera.h
//     Copyright (C) 2010-2020, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Kitty Barnett (RLVa:KB, camera preset lock)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The four camera views in the app, as the Legacy Viewer's
//! (LLFloaterCamera::switchToPreset, indra/newview, originally LGPL 2.1).

use super::App;
use crate::camera::CameraPreset;
use uuid::Uuid;

impl App {
    /// The camera goes to the view just chosen, whose offsets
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

    /// Rear, Front, Side or Shoulder view (LLFloaterCamera::switchToPreset):
    /// the system island's menu.
    pub(super) fn switch_camera_view(&mut self, view: CameraPreset) {
        self.world.rlva.user_chose_camera_view();
        self.settings.camera.apply_view(view);
        self.show_camera_preset();
        self.settings.save();
    }
}
