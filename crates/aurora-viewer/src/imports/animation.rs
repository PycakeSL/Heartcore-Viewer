// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llcharacter/llkeyframemotion.cpp, llcharacter/llkeyframemotion.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Independent animation preview clock. Joint palettes use the existing
//! Legacy Viewer motion blender; vertex skinning is performed by the preview GPU.

use super::*;
use crate::scene::anim::{AnimStreamer, BoundAnim, Controller, Rig};
use std::time::{Duration, Instant};

/// Editable looping fades in the Legacy animation preview spinners.
pub(crate) const MAX_LOOP_FADE_INPUT: f32 = 10.0;

/// The stock standing animation, the preview's usual base pose.
const STAND: Uuid = Uuid::from_u128(0x2408fe9e_df1d_1d7d_f4ff_1384fa7b350f);

/// [`STAND`], for the own-avatar stage's AO base pose without an AO.
pub(crate) fn stand() -> Uuid {
    STAND
}

pub struct Player {
    pub bound: Option<Arc<BoundAnim>>,
    pub request: Option<Uuid>,
    /// Where the animation bound again (its timing changed while paused)
    /// goes on from once it arrives.
    pub resume_at: Option<f32>,
    pub started: bool,
    pub playing: bool,
    pub position: f32,
    pub speed: f32,
    /// The base pose: 0 our AO (`ao`), then stand, walk, sit and fly.
    pub base: usize,
    /// What our AO plays now (the app sets it each frame): the AO base
    /// pose plays these, or the standing pose when the AO plays nothing.
    pub ao: Vec<Uuid>,
    pub pose: Option<aurora_render::preview::Pose>,
    epoch: Instant,
    last: Instant,
    controller: Controller,
}
impl Default for Player {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            bound: None,
            request: None,
            resume_at: None,
            started: false,
            playing: false,
            position: 0.0,
            speed: 1.0,
            base: 0,
            ao: Vec::new(),
            pose: None,
            epoch: now,
            last: now,
            controller: Controller::for_control_avatar(),
        }
    }
}
impl Player {
    pub fn seek(&mut self, position: f32) {
        self.position = position;
        self.epoch = Instant::now()
            .checked_sub(Duration::from_secs_f32(position.max(0.0)))
            .unwrap_or_else(Instant::now);
        self.controller = Controller::for_control_avatar();
        self.pose = None;
    }
    /// The stock animation of the base pose played under the preview
    /// (stand, walk, sit, fly): only the preview plays it, it is not
    /// uploaded. None for the AO base pose, which plays what our AO plays.
    pub fn base_motion(&self) -> Option<Uuid> {
        match self.base {
            0 => None,
            2 => Some(Uuid::from_u128(0x6ed24bd8_91aa_4b12_ccc7_c97c857ab4e0)),
            3 => Some(Uuid::from_u128(0x1a5fe8ac_a804_8a5d_7cbd_56bd83184568)),
            4 => Some(Uuid::from_u128(0xaec4610c_757f_bc4e_c092_c6e9caf18daf)),
            _ => Some(STAND),
        }
    }

    /// The motions under the preview: the base pose's, or our AO's.
    pub fn base_motions(&self) -> Vec<Uuid> {
        match self.base_motion() {
            Some(motion) => vec![motion],
            None if self.ao.is_empty() => vec![STAND],
            None => self.ao.clone(),
        }
    }

    pub fn clock(&self) -> (Instant, Instant) {
        (self.epoch, self.epoch + Duration::from_secs_f32(self.position.max(0.0)))
    }
    pub fn tick(&mut self, id: Uuid, rig: &Rig, streamer: &mut AnimStreamer, skeleton: Option<&crate::scene::anim::SkeletonBase>) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        let Some(bound) = &self.bound else {
            return;
        };
        let duration = bound.anim.duration;
        if self.playing {
            self.position += dt * self.speed;
        }
        if !bound.anim.looping && self.position > duration {
            self.position = duration;
            self.playing = false;
        }
        if self.pose.is_some() && !self.playing {
            return;
        }
        let sample = self.epoch + Duration::from_secs_f32(self.position.max(0.0));
        self.controller.set_preview_clock(Some((None, self.epoch)));
        // (the expression the header names starts with it, in the controller)
        let mut playing: Vec<_> = self
            .base_motions()
            .into_iter()
            .enumerate()
            .map(|(seq, motion)| crate::world::PlayingAnimation::from_signal(motion, seq as i32, self.epoch, None))
            .collect();
        playing.push(crate::world::PlayingAnimation::from_signal(
            id,
            playing.len() as i32,
            self.epoch,
            None,
        ));
        self.controller.sync(&playing, sample, |motion| {
            if *motion == id { Some(bound.clone()) } else { streamer.get(motion) }
        });
        let mut pose = vec![glam::Mat4::IDENTITY.to_cols_array_2d(); rig.len() + 1];
        self.controller.evaluate(rig, sample, skeleton, &mut pose);
        self.pose = Some(pose.into());
    }
}

/// Copy editable metadata without cloning thousands of motion keys per frame.
pub fn metadata<J>(animation: &Animation<J>) -> Animation {
    Animation {
        base_priority: animation.base_priority,
        duration: animation.duration,
        emote_name: animation.emote_name.clone(),
        loop_in: animation.loop_in,
        loop_out: animation.loop_out,
        looping: animation.looping,
        ends_after: None,
        ease_in: animation.ease_in,
        ease_out: animation.ease_out,
        hand_pose: animation.hand_pose,
        joints: Vec::new(),
    }
}
