use super::*;
use crate::{ao::State, scene::avatar::AvatarLibrary};
use aurora_assets::anim::{JointMotion, PosKey, RotKey};
use std::cell::Cell;

struct Fixture {
    rig: Arc<Rig>,
    base: SkeletonBase,
    frame: Frame,
    at: Instant,
}

impl Fixture {
    fn new() -> Self {
        let library = AvatarLibrary::load();
        let rig = library.rig.clone();
        let base = SkeletonBase {
            local_pos: rig.local_pos.clone(),
            scale: rig.scale.clone(),
        };
        Self {
            rig,
            base,
            at: Instant::now(),
            frame: Frame {
                to_world: Mat4::IDENTITY,
                contact: None,
                velocity_z: 0.0,
                standing_anchor: false,
            },
        }
    }

    fn controller(&self, clips: &[(Uuid, aurora_assets::Animation)]) -> Controller {
        let mut controller = Controller {
            ground: Some(self.frame),
            ..Default::default()
        };
        let signals: Vec<_> = clips
            .iter()
            .map(|(id, _)| PlayingAnimation {
                id: *id,
                sequence: 1,
                sequence_start: self.at,
                continuous_start: self.at,
            })
            .collect();
        controller.sync(&signals, self.at, |id| {
            clips
                .iter()
                .find(|(bound, _)| bound == id)
                .map(|(_, clip)| Arc::new(BoundAnim::bind(clip.clone(), &self.rig)))
        });
        controller
    }

    fn render(&self, controller: &mut Controller, elapsed: f32, native: &dyn Fn(Vec3) -> Option<Surface>) -> Vec<Mat4> {
        let mut output = vec![Mat4::IDENTITY.to_cols_array_2d(); self.rig.len()];
        controller.evaluate_on_ground(
            &self.rig,
            self.at + Duration::from_secs_f32(elapsed),
            Some(&self.base),
            &mut output,
            native,
        );
        output.iter().map(Mat4::from_cols_array_2d).collect()
    }
}

fn animation() -> aurora_assets::Animation {
    let mut clip = crate::demo::idle_animation();
    for name in ["mAnkleLeft", "mAnkleRight", "mPelvis"] {
        clip.joints.push(JointMotion {
            joint_name: name.into(),
            priority: -1,
            rot_keys: vec![RotKey {
                time: 0.0,
                rotation: Quat::IDENTITY,
            }],
            pos_keys: Vec::new(),
        });
    }
    clip
}

fn stand() -> aurora_assets::Animation {
    let mut clip = animation();
    clip.ease_in = 0.0;
    clip.base_priority = 0;
    clip
}

/// A stand-up whose feet stay flat on the floor while the pelvis rises.
fn recovery_animation(rig: &Rig, base: &SkeletonBase) -> aurora_assets::Animation {
    let mut clip = animation();
    clip.duration = 2.0;
    clip.loop_out = clip.duration;
    clip.looping = false;
    let rest = rig.world_with(&rig.local_rot, Vec3::ZERO, &base.local_pos, &base.scale);
    let pelvis_rest = base.local_pos[rig.pelvis] - rig.local_pos[rig.pelvis];
    let frames = (clip.duration * 60.0) as usize;
    for joint in &mut clip.joints {
        joint.rot_keys.clear();
        joint.pos_keys.clear();
        if joint.joint_name == "mPelvis" {
            // Native recovery tilts this authored channel before blending.
            joint.rot_keys.push(RotKey {
                time: 0.0,
                rotation: Quat::IDENTITY,
            });
        }
    }
    for i in 0..=frames {
        let time = i as f32 / 60.0;
        let fraction = time / clip.duration;
        let pelvis = -0.12 * (1.0 - fraction).powi(2);
        if let Some(joint) = clip.joints.iter_mut().find(|joint| joint.joint_name == "mPelvis") {
            joint.pos_keys.push(PosKey {
                time,
                position: pelvis_rest + Vec3::Z * pelvis,
            });
        }
        for side in ["Left", "Right"] {
            let [Some(hip), Some(knee), Some(ankle)] =
                ["Hip", "Knee", "Ankle"].map(|bone| rig.names.get(&format!("m{bone}{side}")).copied())
            else {
                continue;
            };
            let p = |j: usize| rest[j].w_axis.truncate();
            let upper = p(knee) - p(hip);
            let lower = p(ankle) - p(knee);
            let (a, b) = (upper.x.hypot(upper.z), lower.x.hypot(lower.z));
            let target = p(ankle) - p(hip) - Vec3::Z * pelvis;
            let distance = target.x.hypot(target.z).clamp((a - b).abs() + 1e-5, a + b - 1e-5);
            let bend = ((distance * distance - a * a - b * b) / (2.0 * a * b)).clamp(-1.0, 1.0).acos();
            let hip_angle = (-target.x).atan2(-target.z)
                - ((a * a + distance * distance - b * b) / (2.0 * a * distance))
                    .clamp(-1.0, 1.0)
                    .acos()
                - (-upper.x).atan2(-upper.z);
            let knee_angle = bend - ((-lower.x).atan2(-lower.z) - (-upper.x).atan2(-upper.z));
            for (bone, angle) in [("Hip", hip_angle), ("Knee", knee_angle), ("Ankle", -hip_angle - knee_angle)] {
                if let Some(joint) = clip.joints.iter_mut().find(|joint| joint.joint_name == format!("m{bone}{side}")) {
                    joint.rot_keys.push(RotKey {
                        time,
                        rotation: Quat::from_rotation_y(angle),
                    });
                }
            }
        }
        for (name, sign) in [("mShoulderLeft", 1.0), ("mShoulderRight", -1.0)] {
            if let Some(joint) = clip.joints.iter_mut().find(|joint| joint.joint_name == name) {
                joint.rot_keys.push(RotKey {
                    time,
                    rotation: Quat::from_rotation_x(-1.3 * sign),
                });
            }
        }
    }
    clip
}

fn support(point: Vec3) -> Option<Surface> {
    Some(Surface {
        position: point.with_z(0.18),
        normal: Vec3::Z,
    })
}

fn no_support(_: Vec3) -> Option<Surface> {
    panic!("an excluded or replaced native motion queried support")
}

#[test]
fn native_stands_and_crouch_correct_feet_without_baking_the_held_animation() {
    let f = Fixture::new();
    for id in crate::ao::STAND_VARIANTS
        .into_iter()
        .chain([State::Standing.motion(), State::Crouching.motion()])
    {
        let mut controller = f.controller(&[(id, stand())]);
        for elapsed in [0.1, 0.2, 0.2, 1.0] {
            let posed = f.render(&mut controller, elapsed, &support);
            for side in ["Left", "Right"] {
                let [hip, knee, ankle] = ["Hip", "Knee", "Ankle"].map(|bone| f.rig.names[&format!("m{bone}{side}")]);
                assert!((posed[ankle].w_axis.z - 0.18).abs() < 0.0005, "{side} did not reach support");
                for (a, b) in [(hip, knee), (knee, ankle)] {
                    let rest = f.rig.world(&f.rig.local_rot, Vec3::ZERO);
                    assert!((posed[a].w_axis.distance(posed[b].w_axis) - rest[a].w_axis.distance(rest[b].w_axis)).abs() < 1e-5);
                }
                assert!(
                    controller.rot[knee].abs_diff_eq(Quat::IDENTITY, 1e-5),
                    "native IK entered the held source"
                );
            }
        }
    }
}

#[test]
fn native_ankles_follow_support_normals_and_shaped_segments() {
    let mut f = Fixture::new();
    for name in ["mHipLeft", "mHipRight"] {
        f.base.scale[f.rig.names[name]] = Vec3::new(1.0, 1.1, 0.85);
    }
    let normal = Vec3::new(0.0, -0.2, 1.0).normalize();
    let mut controller = f.controller(&[(State::Standing.motion(), stand())]);
    let output = f.render(&mut controller, 1.0, &|p| {
        Some(Surface {
            position: p.with_z(0.23),
            normal,
        })
    });
    for name in ["mAnkleLeft", "mAnkleRight"] {
        let matrix = output[f.rig.names[name]];
        assert!((matrix.w_axis.z - 0.23).abs() < 0.0005);
        assert!(matrix.z_axis.truncate().normalize().dot(normal) > 0.9999);
    }
}

#[test]
fn custom_ao_replacement_and_native_walk_or_land_do_not_acquire_stand_ik() {
    let f = Fixture::new();
    for id in [
        Uuid::from_u128(123),
        State::Walking.motion(),
        State::Landing.motion(),
        State::SoftLanding.motion(),
    ] {
        let mut controller = f.controller(&[(id, stand())]);
        f.render(&mut controller, 1.0, &no_support);
    }
}

#[test]
fn higher_priority_ao_tracks_win_over_corrected_native_tracks() {
    let f = Fixture::new();
    let mut custom = stand();
    custom.base_priority = 4;
    for track in &mut custom.joints {
        for key in &mut track.rot_keys {
            key.rotation = Quat::from_rotation_y(0.08);
        }
    }
    let id = Uuid::from_u128(123);
    let mut mixed = f.controller(&[(State::Standing.motion(), stand()), (id, custom.clone())]);
    let mut reference = f.controller(&[(id, custom)]);
    let output = f.render(&mut mixed, 1.0, &support);
    let expected = f.render(&mut reference, 1.0, &no_support);
    for name in [
        "mPelvis",
        "mHipLeft",
        "mKneeLeft",
        "mAnkleLeft",
        "mHipRight",
        "mKneeRight",
        "mAnkleRight",
    ] {
        let j = f.rig.names[name];
        assert!(output[j].abs_diff_eq(expected[j], 1e-5), "AO lost {name}");
    }
}

#[test]
fn native_recovery_snapshots_support_and_preserves_leg_animation() {
    let f = Fixture::new();
    let mut clip = recovery_animation(&f.rig, &f.base);
    clip.ease_in = 0.0;
    let mut controller = f.controller(&[(State::StandingUp.motion(), clip)]);
    let queries = Cell::new(0);
    let normal = Vec3::new(-0.25, 0.0, 1.0).normalize();
    let output = f.render(&mut controller, 0.2, &|p| {
        queries.set(queries.get() + 1);
        Some(Surface {
            position: p.with_z(0.0),
            normal,
        })
    });
    assert_eq!(queries.get(), 1);
    assert!(
        (controller.motions[0].weight - 0.5).abs() < 1e-5,
        "grounded recovery must ease in over 0.4 s"
    );
    let pelvis = f.rig.pelvis;
    assert!(output[pelvis].z_axis.truncate().normalize().dot(normal) > 0.9999);
    for name in ["mHipLeft", "mKneeLeft", "mHipRight", "mKneeRight"] {
        let j = f.rig.names[name];
        let parent = f.rig.parent[j].expect("leg parent");
        let local = (output[parent].inverse() * output[j]).to_scale_rotation_translation().1;
        assert!(local.dot(controller.rot[j]).abs() > 0.99999, "recovery replaced {name}");
    }
    let output = f.render(&mut controller, 1.6, &no_support);
    assert!(output[pelvis].z_axis.truncate().normalize().dot(Vec3::Z) > 0.9999);
}

#[test]
fn recovery_ease_uses_descent_speed_and_has_a_finite_grounded_fallback() {
    let f = Fixture::new();
    for (velocity, expected) in [(-4.0, 0.2), (-2.0, 0.4), (0.0, 0.4), (1.0, 0.4)] {
        let mut frame = f.frame;
        frame.velocity_z = velocity;
        let recovery = Recovery::new(frame, support(Vec3::ZERO).expect("support"), 0.8);
        assert!((recovery.ease_in - expected).abs() < 1e-6);
    }
}

#[test]
fn editing_preview_control_avatars_and_airborne_states_exclude_native_placement() {
    let f = Fixture::new();
    for mode in 0..3 {
        let mut controller = f.controller(&[(State::Standing.motion(), stand())]);
        match mode {
            0 => controller.set_preview_clock(Some((None, f.at))),
            1 => controller.control = true,
            _ => {
                let clip = Arc::new(BoundAnim::bind(stand(), &f.rig));
                controller.sync(
                    &[PlayingAnimation {
                        id: State::Flying.motion(),
                        sequence: 2,
                        sequence_start: f.at,
                        continuous_start: f.at,
                    }],
                    f.at,
                    |_| Some(clip.clone()),
                );
            }
        }
        f.render(&mut controller, 1.0, &no_support);
    }
}

#[test]
fn paused_native_pose_keeps_its_correction_without_querying_or_baking_it() {
    let f = Fixture::new();
    let mut controller = f.controller(&[(State::Standing.motion(), stand())]);
    let before = f.render(&mut controller, 0.2, &support);
    controller.set_paused(true, f.at + Duration::from_secs_f32(0.2));
    controller.sync(&[], f.at + Duration::from_secs(1), |_| None);
    let paused = f.render(&mut controller, 2.0, &no_support);
    for name in ["mPelvis", "mHipLeft", "mKneeLeft", "mAnkleLeft"] {
        let j = f.rig.names[name];
        assert!(before[j].abs_diff_eq(paused[j], 1e-5));
    }
}
