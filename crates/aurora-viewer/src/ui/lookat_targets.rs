// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llhudeffectlookat.cpp, newview/llhudeffectlookat.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Kadah Coba (lookat names and own hiding), nya
//     (lookat lines) and Armin Weatherwax (Kokua, private lookat)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Where the avatars look, shown in the world (Preferences › Privacy ›
//! "Show look-at targets"), after LLHUDEffectLookAt::render
//! (indra/newview/llhudeffectlookat.cpp, Linden Research and Firestorm,
//! originally LGPL 2.1): a mark at each target in the colour of its type,
//! and the avatar's complete name over it (DebugLookAtShowNames 1). Never
//! our own target (DebugLookAtHideOwn).
//!
//! Aurora's look, chosen by the human: a dot with a soft halo in the theme
//! colour of the type, the name in a small pill like the name plates, all
//! fading in when a target appears.
//!
//! Firestorm draws them in the world with the depth test and without
//! writing depth. Here they are painted on the world layer like the name
//! tags, each piece after the mark of where it stands
//! (`aurora_render::world_label_at`): the scene hides what is behind it.

use super::hud::{Projector, world_painter};
use crate::scene::Scene;
use crate::theme::Palette;
use crate::world::World;
use crate::world::lookat::{self, Settings, Target};
use egui::{Color32, FontId, Stroke, vec2};
use glam::Vec3;
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

/// How far a piece stands toward the camera when the scene is asked what
/// hides it: a target lies on the surface looked at, which must not cut it.
const PULL: f32 = 0.15;
/// Fade-in of a target that appears or changes kind or object (s).
const FADE: f32 = 0.25;

/// The complete name over a target; none for a name not known yet. None at all under RLVa @shownames, ours
/// and the excepted residents' included: LLHUDEffectLookAt::render draws
/// no name then, where a stand-in would still tell targets apart.
pub(crate) fn name(world: &World, id: &Uuid) -> Option<String> {
    if world.rlva.has("shownames") {
        return None;
    }
    let names = &world.social.avatar_names;
    Some(names.get(id)?.complete(&names.options))
}

/// The colour of a type: the palette of the theme, one hue per kind of
/// attention (Firestorm gives each its own colour too).
fn color(p: &Palette, kind: u8) -> Color32 {
    match kind {
        lookat::IDLE | lookat::AUTO_LISTEN | lookat::NONE => p.muted,
        lookat::FREELOOK => p.marks.indigo_light,
        lookat::RESPOND | lookat::CONVERSATION => p.violet_pale,
        lookat::HOVER => p.teal,
        lookat::SELECT => p.rose,
        lookat::FOCUS => p.violet_light,
        lookat::MOUSELOOK => p.amber,
        _ => p.ink,
    }
}

/// `p` moved `PULL` toward `eye`, never more than half way.
fn toward(p: Vec3, eye: Vec3) -> Vec3 {
    let to = eye - p;
    let d = to.length();
    if d < 1e-3 { p } else { p + to / d * PULL.min(d * 0.5) }
}

/// Whose targets are drawn: every other avatar's, never ours.
pub fn sources(world: &World) -> Vec<(Uuid, Target)> {
    let me = world.agent_id;
    world
        .look_at
        .remote
        .iter()
        .filter(|(id, t)| **id != me && t.kind != lookat::NONE)
        .map(|(id, t)| (*id, *t))
        .collect()
}

/// What each avatar's target was, and since when: a new one fades in.
#[derive(Default)]
pub struct Fades(HashMap<Uuid, (u8, Option<Uuid>, Instant)>);

impl Fades {
    /// 0..1, how far the target of `id` has faded in.
    fn alpha(&mut self, id: Uuid, t: &Target, now: Instant) -> f32 {
        let e = self.0.entry(id).or_insert((t.kind, t.object, now));
        if (e.0, e.1) != (t.kind, t.object) {
            *e = (t.kind, t.object, now);
        }
        (now.duration_since(e.2).as_secs_f32() / FADE).min(1.0)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(ctx: &egui::Context, p: &Palette, world: &World, scene: &Scene, proj: &Projector, eye: Vec3, s: &Settings, fades: &mut Fades) {
    if !s.show_targets {
        fades.0.clear();
        return;
    }
    let painter = world_painter(ctx);
    let now = Instant::now();
    let shown = sources(world);
    fades.0.retain(|id, _| shown.iter().any(|(s, _)| s == id));
    for (id, t) in shown {
        let Some(target) = scene.look_target_pos(world, id, &t, now) else {
            continue;
        };
        let (alpha, color) = {
            let alpha = fades.alpha(id, &t, now);
            (alpha, color(p, t.kind).gamma_multiply(alpha))
        };
        let Some((c, _)) = proj.project(target) else {
            continue;
        };
        aurora_render::world_label_at(ctx, Some(toward(target, eye)));
        // a soft halo, then the dot on a dark edge that keeps it readable
        // on a light background
        painter.circle_filled(c, 11.0, color.gamma_multiply(0.08));
        painter.circle_filled(c, 7.0, color.gamma_multiply(0.2));
        painter.circle_filled(c, 4.5, p.navy.gamma_multiply(0.7 * alpha));
        painter.circle_filled(c, 3.5, color);
        // the name in a small pill above the dot, like a name plate
        if let Some(text) = name(world, &id) {
            let galley = painter.layout_no_wrap(text, FontId::proportional(11.0), p.ink.gamma_multiply(alpha));
            let size = galley.size() + vec2(14.0, 4.0);
            let rect = egui::Rect::from_center_size(c - vec2(0.0, 16.0 + size.y * 0.5), size);
            let round = size.y * 0.5;
            painter.rect_filled(rect, round, p.panel.gamma_multiply(0.85 * alpha));
            painter.rect_stroke(rect, round, Stroke::new(1.0, color.gamma_multiply(0.6)), egui::StrokeKind::Inside);
            painter.galley(rect.center() - galley.size() * 0.5, galley, p.ink);
        }
    }
    aurora_render::world_label_at(ctx, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_stands_toward_the_camera_but_never_past_half_way() {
        let eye = Vec3::new(10.0, 0.0, 0.0);
        assert_eq!(toward(Vec3::ZERO, eye), Vec3::new(PULL, 0.0, 0.0));
        assert!((toward(Vec3::new(9.9, 0.0, 0.0), eye).x - 9.95).abs() < 1e-5);
    }

    /// LLHUDEffectLookAt::render: `show_names > 0 && !hasBehaviour(SHOWNAMES)`.
    #[test]
    fn rlva_shownames_draws_no_name_over_a_target_not_even_ours() {
        use crate::scene::avatar::AvatarLibrary;
        let mut world = World::new(std::sync::Arc::new(AvatarLibrary::load()));
        world.agent_id = Uuid::from_u128(1);
        let other = Uuid::from_u128(2);
        let cached = |id, first: &str| aurora_net::AvatarNameData {
            id,
            username: first.to_lowercase(),
            display_name: first.to_owned(),
            legacy_first: first.to_owned(),
            legacy_last: "Resident".into(),
            ..Default::default()
        };
        world
            .social
            .avatar_names
            .on_display_names(&[cached(world.agent_id, "Me"), cached(other, "Jane")], &[], None);
        let known = name(&world, &other);
        assert!(known.as_deref().is_some_and(|n| n.starts_with("Jane")));
        world.rlva_configure(true);
        assert_eq!(name(&world, &other), known, "RLVa alone hides nothing");
        assert!(world.rlva.receive(&aurora_net::ChatMessage {
            from_name: "Look-at fixture".into(),
            source_id: Uuid::from_u128(4),
            owner_id: world.agent_id,
            source_type: aurora_net::ChatSourceType::Object,
            chat_type: aurora_net::ChatType::OwnerSay,
            region: None,
            position: Vec3::ZERO,
            message: format!("@shownames=n,shownames:{other}=add"),
        }));
        world.refresh_rlva_privacy();
        assert_eq!(name(&world, &other), None, "an excepted resident's neither");
        assert_eq!(name(&world, &world.agent_id), None);
    }

    #[test]
    fn the_others_targets_are_drawn_never_ours() {
        use crate::scene::avatar::AvatarLibrary;
        use std::sync::Arc;
        let mut world = World::new(Arc::new(AvatarLibrary::load()));
        world.agent_id = Uuid::from_u128(1);
        let other = Uuid::from_u128(2);
        let focus = Target {
            kind: lookat::FOCUS,
            object: None,
            offset: glam::DVec3::new(1.0, 2.0, 3.0),
        };
        world.look_at.remote.insert(other, focus);
        world.look_at.remote.insert(Uuid::from_u128(3), Target::NONE);
        world.look_at.own.set(lookat::FOCUS, None, focus.offset, Instant::now());
        // a "none" target is never drawn
        let ids: Vec<Uuid> = sources(&world).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, vec![other]);
    }
}
