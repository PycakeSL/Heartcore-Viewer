// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llworld.cpp, newview/llworld.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The ground under an avatar's feet, for its native standing and stand-up
//! motions (anim/grounding.rs): the terrain and the simulator's foot plane.

use super::anim::grounding::{Frame, Surface};
use super::*;

impl Scene {
    pub(super) fn grounding_frame(&self, world: &World, idx: usize, now: Instant) -> Option<Frame> {
        let object = world.objects.get(idx)?;
        let own = object.full_id == world.agent_id;
        let standing_anchor = own && self.ground_feet_native_stand && world.agent.ground_sit && !world.agent.seated;
        if !object.is_avatar()
            || object.parent_id != 0
            || (own && (world.agent.flying || (world.agent.is_sitting() && !standing_anchor) || world.animation_preview_clock.is_some()))
        {
            return None;
        }
        let (position, rotation, _) = Self::object_transform(world, idx, now, 0)?;
        let velocity_z = if object.full_id == world.agent_id {
            world.agent.velocity.z
        } else {
            object.velocity.z
        };
        let contact = object.foot_plane.filter(|p| p.is_finite() && p.z > 0.1).map(|mut plane| {
            // Simulator planes are region-relative; queries use render space.
            plane.w += plane.truncate().dot(world.region_offset(object.key.region).unwrap_or(Vec3::ZERO));
            plane
        });
        let to_world = Mat4::from_rotation_translation(rotation, position) * Mat4::from_translation(-self.avatar_lib.pelvis);
        (to_world.is_finite() && velocity_z.is_finite()).then_some(Frame {
            to_world,
            contact,
            velocity_z,
            standing_anchor,
        })
    }

    /// LLWorld::resolveStepHeightGlobal: terrain and the simulator's shared
    /// foot plane only. No object candidates, triangle traces, or shoe probes.
    pub(super) fn ground_surface(&self, world: &World, frame: Frame, point: Vec3) -> Option<Surface> {
        let terrain = world.ground_height(point).filter(|z| z.is_finite()).map(|z| Surface {
            position: point.with_z(z),
            normal: terrain_normal(world, point),
        });
        let contact = frame.contact.and_then(|plane| {
            let z = (plane.w - plane.x * point.x - plane.y * point.y - 0.05) / plane.z;
            z.is_finite().then_some(Surface {
                position: point.with_z(z.clamp(point.z - 1.0, point.z + 1.0)),
                normal: plane.truncate().normalize_or(Vec3::Z),
            })
        });
        match (terrain, contact) {
            (Some(a), Some(b)) => Some(if a.position.z >= b.position.z { a } else { b }),
            (a, b) => a.or(b),
        }
    }
}

fn terrain_normal(world: &World, p: Vec3) -> Vec3 {
    let height = world.ground_height(p).unwrap_or(p.z);
    let sample = |offset| world.ground_height(p + offset).unwrap_or(height);
    Vec3::new(
        sample(-Vec3::X * 0.1) - sample(Vec3::X * 0.1),
        sample(-Vec3::Y * 0.1) - sample(Vec3::Y * 0.1),
        0.2,
    )
    .normalize_or(Vec3::Z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    #[test]
    fn grounding_reads_the_terrain_and_the_simulator_s_contact_but_no_object() {
        let (mut world, mut scene, front, _) = super::super::picking::tests::scene_with_two_objects();
        let object = world.objects.get_mut(front).expect("platform");
        object.update_flags = 0;
        object.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        scene.gpu[front].center = Vec3::new(3.0, 0.0, 50.0);
        scene.gpu[front].radius = 1.0;
        let mut frame = Frame {
            to_world: Mat4::IDENTITY,
            contact: Some(Vec4::new(0.0, 0.0, 1.0, 50.9)),
            velocity_z: 0.0,
            standing_anchor: false,
        };
        let ankle = Vec3::new(3.0, 0.0, 50.7);
        let ground = scene.ground_surface(&world, frame, ankle).expect("contact");
        assert!((ground.position.z - 50.85).abs() < 0.001);
        assert!(ground.normal.z > 0.99);
        frame.contact = None;
        assert!(
            scene
                .ground_surface(&world, frame, ankle)
                .is_none_or(|ground| (ground.position.z - 50.5).abs() > 0.001),
            "the platform itself is not asked for"
        );
    }

    #[test]
    fn grounding_native_standing_anchor_is_not_a_manual_or_object_seat() {
        let (mut world, mut scene, _, _) = super::super::picking::tests::scene_with_two_objects();
        let idx = world.objects.index_of_uuid(&world.agent_id).expect("own avatar");
        let now = Instant::now();
        world.agent.flying = false;
        world.agent.ground_sit = true;
        assert!(scene.grounding_frame(&world, idx, now).is_none(), "manual ground sit");
        scene.ground_feet_native_stand = true;
        world.agent.velocity = Vec3::new(0.2, 0.0, -2.0);
        assert!(
            scene
                .grounding_frame(&world, idx, now)
                .expect("owned standing anchor")
                .standing_anchor
        );
        world.agent.seated = true;
        assert!(scene.grounding_frame(&world, idx, now).is_none(), "an actual seat always wins");
        world.agent.seated = false;
        world.objects.get_mut(idx).expect("own").parent_id = 970;
        assert!(scene.grounding_frame(&world, idx, now).is_none());
        world.objects.get_mut(idx).expect("own").parent_id = 0;
        world.agent.flying = true;
        assert!(scene.grounding_frame(&world, idx, now).is_none());
        world.agent.flying = false;
        world.agent.ground_sit = false;
        world.agent.velocity = Vec3::ZERO;
        assert!(
            !scene.grounding_frame(&world, idx, now).expect("standing normally").standing_anchor,
            "stale anchor flag must not escape ground sit"
        );
        world.animation_preview_clock = Some((Uuid::nil(), now, now));
        assert!(
            scene.grounding_frame(&world, idx, now).is_none(),
            "an animation preview is left alone"
        );
    }
}
