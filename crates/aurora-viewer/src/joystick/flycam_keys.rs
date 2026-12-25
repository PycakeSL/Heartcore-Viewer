// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagentcamera.cpp, newview/llagentcamera.h, llmath/llcamera.h,
//   newview/llflycam.cpp, newview/llflycam.h
//     Copyright (C) 2010-2024, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/app_settings/key_bindings.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The movement keys under the flycam: they fly it while the device does, as
//! in the viewer's MODE_FLYCAM. The keyboard part of LLAgentCamera::
//! updateFlycam (indra/newview/llagentcamera.cpp) and LLFlycam::integrate
//! (llflycam.cpp), LL viewer 26.5, originally LGPL 2.1, with their rates:
//! 10 m/s, and a turn scaled by the field of view.

use super::flycam::Flycam;
use crate::agent::MoveInput;
use glam::{Quat, Vec3};

/// MAX_FLYCAM_SPEED (m/s).
const MAX_SPEED: f32 = 10.0;
const YAW_RATE: f32 = 0.90;
/// DEFAULT_FIELD_OF_VIEW (llcamera.h).
const DEFAULT_VIEW: f32 = 60.0 * std::f32::consts::PI / 180.0;
/// MAX_DELTA_TIME: a slow frame does not jump.
const MAX_DT: f32 = 0.2;
/// MIN_UNROLL_SIN: ~0.6° off vertical, no level to find.
const MIN_UNROLL_SIN: f32 = 0.01;

/// Forward and back, the strafe keys, up and down, and the turn keys (the
/// <flycam> block of app_settings/key_bindings.xml: flycam_move_*,
/// flycam_truck_*). `allow_roll`: the device's roll is kept (its "Keep the
/// flycam level" off).
pub fn step(cam: &mut Flycam, keys: &MoveInput, allow_roll: bool, dt: f32) {
    let dt = dt.clamp(0.0, MAX_DT);
    let key = |pos: bool, neg: bool| f32::from(u8::from(pos)) - f32::from(u8::from(neg));
    let pan = key(keys.turn_left, keys.turn_right);
    if pan != 0.0 {
        let up = (cam.rotation * Vec3::X).z.clamp(-1.0, 1.0);
        let sin_pitch = (1.0 - up * up).max(0.0).sqrt();
        let yaw = dt * pan * YAW_RATE * (cam.fov / DEFAULT_VIEW) * sin_pitch.max(0.1);
        // a body-frame turn (LL's `dQ * mRotation`)
        cam.rotation *= Quat::from_rotation_z(yaw);
        if !allow_roll {
            level(cam);
        }
        cam.rotation = cam.rotation.normalize();
    }
    let velocity = Vec3::new(
        key(keys.forward, keys.back),
        key(keys.strafe_left, keys.strafe_right),
        key(keys.up, keys.down),
    ) * MAX_SPEED;
    cam.position += cam.rotation * (velocity * dt);
}

/// The un-roll after a yaw: keep forward, rebuild up in the plane of forward
/// and the world's up (LLFlycam::integrate, !mAllowRoll).
fn level(cam: &mut Flycam) {
    let forward = (cam.rotation * Vec3::X).normalize_or(Vec3::X);
    let up = Vec3::Z - forward * Vec3::Z.dot(forward);
    if up.length_squared() > MIN_UNROLL_SIN * MIN_UNROLL_SIN {
        let up = up.normalize();
        let left = up.cross(forward);
        cam.rotation = Quat::from_mat3(&glam::Mat3::from_cols(forward, left, up)).normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Flycam {
        Flycam::from_direction(Vec3::new(128.0, 128.0, 30.0), Vec3::X, Vec3::Z, DEFAULT_VIEW)
    }

    /// #4613: W alone goes 10 m/s straight ahead, the view unturned.
    #[test]
    fn the_keys_move_ten_metres_a_second() {
        let mut c = cam();
        let start = c.rotation;
        let keys = MoveInput {
            forward: true,
            ..Default::default()
        };
        step(&mut c, &keys, false, 0.1);
        assert!((c.position - Vec3::new(129.0, 128.0, 30.0)).length() < 1e-4, "{:?}", c.position);
        assert!(c.rotation.dot(start).abs() > 1.0 - 1e-6);
        let keys = MoveInput {
            strafe_left: true,
            up: true,
            ..Default::default()
        };
        step(&mut c, &keys, false, 0.1);
        assert!((c.position - Vec3::new(129.0, 129.0, 31.0)).length() < 1e-4, "{:?}", c.position);
        // 0.2 s at most, however long the frame
        let keys = MoveInput {
            down: true,
            ..Default::default()
        };
        step(&mut c, &keys, false, 1.0);
        assert!((c.position.z - 29.0).abs() < 1e-4, "{:?}", c.position);
    }

    #[test]
    fn the_turn_keys_follow_the_view_and_keep_the_roll_asked() {
        let turn = MoveInput {
            turn_left: true,
            ..Default::default()
        };
        let mut c = cam();
        step(&mut c, &turn, false, 0.1);
        let angle = c.forward().y.atan2(c.forward().x);
        assert!((angle - 0.09).abs() < 1e-4, "0.9 rad/s at 60°: {angle}");
        c.set_fov(DEFAULT_VIEW / 2.0);
        step(&mut c, &turn, false, 0.1);
        let turned = c.forward().y.atan2(c.forward().x) - angle;
        assert!((turned - 0.045).abs() < 1e-4, "half the view, half the turn");
        c.rotation *= Quat::from_rotation_x(0.5);
        let mut rolled = c;
        step(&mut rolled, &turn, true, 0.1);
        assert!(rolled.up().z < 0.9, "the roll stays");
        step(&mut c, &turn, false, 0.1);
        assert!(c.up().z > 0.999, "levelled");
    }
}
