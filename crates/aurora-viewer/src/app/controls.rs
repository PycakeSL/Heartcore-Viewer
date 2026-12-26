// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloatercamera.cpp, newview/llfloatercamera.h,
//   newview/llmoveview.cpp, newview/llmoveview.h
//     Copyright (C) 2010-2020, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The Controls window in the app (`ui/controls.rs`): what its buttons and
//! joysticks do, as the keys and the menus do (LLFloaterCamera,
//! LLFloaterMove).

use super::App;
use crate::theme::Palette;
use crate::ui::controls::{ControlAction, View};
use aurora_net::{NetCommand, control};

impl App {
    pub(super) fn controls_window(&mut self, ctx: &egui::Context, p: &Palette) {
        self.controls_demo();
        let view = View {
            zoom: self.camera.zoom_fraction(),
            roll: self.camera.roll,
            flying: self.world.agent.flying,
            always_run: self.always_run,
            seated: self.world.agent.seated,
            // the answers `set_always_run`, `toggle_fly` and the send
            // boundary give, so a button never promises what they refuse
            run_locked: self.world.rlva.has("alwaysrun"),
            fly_locked: !self.world.agent.flying && !crate::autopilot::can_takeoff(&self.world),
            stand_locked: !self
                .world
                .rlva_allows_command(&NetCommand::OneShotControl(control::STAND_UP), uuid::Uuid::nil()),
            mouselook: self.camera.mouselook(),
            keys: &self.settings.keybinds,
            free: self.camera.free().map(|_| self.snapshots.ui.free.speed),
        };
        let out = self
            .controls_ui
            .show(ctx, p, &mut self.panels.camera_controls, &mut self.panels.movement_controls, &view);
        self.controls_held = out.held;
        self.controls_pad_yaw = out.pad_yaw;
        self.controls_free = (out.free_move, out.free_look);
        for action in out.actions {
            self.control_action(action);
        }
    }

    /// The toolbar's Move and View, the World menu, the shortcut
    /// (`ui::controls::request`).
    pub(super) fn request_controls(&mut self, movement: bool, toggle: bool) {
        crate::ui::controls::request(
            &self.egui_ctx,
            &mut self.panels.camera_controls,
            &mut self.panels.movement_controls,
            movement,
            toggle,
        );
    }

    fn control_action(&mut self, action: ControlAction) {
        match action {
            ControlAction::FreeSpeed(speed) => self.snapshots.ui.free.speed = speed,
            ControlAction::FreeExit => {
                self.snapshots.ui.free.on = false;
                self.photo_free_camera();
            }
            ControlAction::ResetOrbit => self.reset_camera_view(),
            ControlAction::RollBy(delta) => {
                if self.in_world() && !self.camera.mouselook() && self.camera.free().is_none() {
                    self.camera.roll += delta;
                }
            }
            ControlAction::LevelRoll => self.camera.roll = 0.0,
            ControlAction::Zoom(fraction) => self.camera.set_zoom_fraction(fraction),
            ControlAction::Walk | ControlAction::Run => {
                // @alwaysrun: the Run mode is greyed (LLFloaterMove::
                // sUpdateMovementStatus), and a refused Run must not land
                // a flying avatar on its way to being refused
                if action == ControlAction::Run && self.world.rlva.has("alwaysrun") {
                    return;
                }
                if self.world.agent.flying {
                    self.toggle_fly();
                }
                self.set_always_run(action == ControlAction::Run);
            }
            ControlAction::Fly => self.toggle_fly(),
            ControlAction::StandUp => self.send(NetCommand::OneShotControl(control::STAND_UP)),
        }
    }

    /// AURORA_DEMO_CONTROLS=camera | roll | movement | free: the window
    /// open on the camera, on a camera rolled by 15 degrees, on the movement
    /// pad, or driving the photo window's free camera, which opens it; 40
    /// frames later the free camera has flown 2 m to the left and 1 m up and
    /// turned toward the avatar, which stayed.
    fn controls_demo(&mut self) {
        if !self.demo {
            return;
        }
        let mode = std::env::var("AURORA_DEMO_CONTROLS").unwrap_or_default();
        if self.frame_count == 640
            && mode == "free"
            && let Some(cam) = self.camera.free_mut()
        {
            let left = glam::Vec3::new(-cam.yaw.sin(), cam.yaw.cos(), 0.0);
            cam.position += left * 2.0 + glam::Vec3::Z;
            cam.turn(-0.35, -0.15);
            log::info!("demo free camera: flown to {:.1?}", cam.position);
        }
        if self.frame_count != 600 {
            return;
        }
        match mode.as_str() {
            "free" => {
                self.panels.snapshot = true;
                self.panels.chat = false;
                self.panels.people = false;
                self.snapshots.ui.free.on = true;
            }
            "camera" => self.panels.camera_controls = true,
            "roll" => {
                self.panels.camera_controls = true;
                self.camera.roll = 15.0_f32.to_radians();
            }
            "movement" => self.panels.movement_controls = true,
            _ => {}
        }
    }
}
