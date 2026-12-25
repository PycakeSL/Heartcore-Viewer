// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/app_settings/shaders/class3/deferred/reflectionProbeF.glsl
//     Copyright (C) 2022, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! A walk through a forest, to measure what the ambient light does when the
//! probe cells change: the probe manager as it runs (scan, slots, captures at
//! one face a frame), the camera moved along a path at a frame rate. No GPU:
//! what is measured is the weights the shaders would use.
//!
//! The ambient light of a point is an average of the probes that cover it, the
//! default (sky) probe among them, weighted as in `sample_probes_pair`
//! (reflectionProbeF.glsl, sphereWeight). The share of the local probes in
//! that average is what keeps a forest dark: a sudden fall of it is a flash to
//! the bright default probe.

use super::*;
use std::sync::Arc;

fn face() -> crate::scene::FaceDraw {
    crate::scene::FaceDraw {
        te_index: 0,
        record: 0,
        cmd: aurora_render::DrawCmd {
            index_count: 6,
            first_index: 0,
            base_vertex: 0,
            record: 0,
            bounds: [0.0; 4],
        },
        base_slot: 0,
        tex_id: uuid::Uuid::nil(),
        aux_tex: [uuid::Uuid::nil(); 3],
        bump_height_source: uuid::Uuid::nil(),
        te_alpha: 1.0,
        pbr_alpha: None,
        waiting_pbr: false,
        legacy_alpha: None,
        legacy_glare: false,
        two_sided: false,
        repeats: 1.0,
        glow: false,
        pass: crate::scene::Pass::Opaque,
        glow_pool: false,
        rez_glow: false,
        system: None,
        layer: None,
        first_person_hidden: false,
    }
}
/// A number in 0..1 from an index and a stream.
fn hash(i: u32, stream: u32) -> f32 {
    let mut x = i.wrapping_mul(2_654_435_761).wrapping_add(stream.wrapping_mul(40_503));
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    x = x.wrapping_mul(3_266_489_917);
    x ^= x >> 16;
    x as f32 / u32::MAX as f32
}

const OBJECTS: u32 = 6000;
const SPAN: f32 = 600.0;
const EYE_HEIGHT: f32 = 30.0;
const RANGE: f32 = 256.0;
const WALK_SPEED: f32 = 3.2;
const WALK_SECONDS: f32 = 60.0;
const TICK: f32 = 0.1;
/// A fall of the local share in one tick that reads as a flash.
const FLASH: f32 = 0.2;

fn forest() -> (Scene, World, Vec<Vec3>) {
    let world = World::new(Arc::new(crate::scene::avatar::AvatarLibrary::load()));
    let mut scene = Scene::new(std::path::PathBuf::new(), world.avatar_lib.clone());
    let points: Vec<Vec3> = (0..OBJECTS)
        .map(|i| Vec3::new((hash(i, 1) - 0.5) * SPAN, (hash(i, 2) - 0.5) * SPAN, 20.0 + hash(i, 3) * 40.0))
        .collect();
    scene.gpu.clear();
    for p in &points {
        scene.gpu.push(ObjGpu {
            faces: vec![face()],
            center: *p,
            radius: 2.0,
            ..Default::default()
        });
    }
    let samples = points.iter().step_by(15).copied().collect();
    (scene, world, samples)
}

/// The share of the local probes in the ambient light at `p`.
fn local_share(list: &[ProbeGpu], p: Vec3) -> f32 {
    let (mut sky, mut local) = (0.0, 0.0);
    for (i, g) in list.iter().enumerate() {
        let c = Vec3::new(g.center_radius[0], g.center_radius[1], g.center_radius[2]);
        let r = g.center_radius[3];
        let d = p.distance(c).max(0.001);
        if i != 0 && d > r {
            continue;
        }
        let r1 = r * 0.5;
        let w = g.params[2] / d * (1.0 - (d - r1).max(0.0) / (r - r1).max(0.001));
        if i == 0 {
            sky += w;
        } else {
            local += w;
        }
    }
    if sky + local > 0.0 { local / (sky + local) } else { 0.0 }
}

#[derive(Clone, Copy)]
enum Path {
    /// In a straight line.
    Straight,
    /// Back and forth, far enough for the anchor to move each way.
    Shuttle,
    /// Back and forth over the point where the anchor would round up, too
    /// little for it to move.
    Waver,
}

impl Path {
    fn eye(self, t: f32) -> Vec3 {
        let x = match self {
            Path::Straight => WALK_SPEED * t,
            Path::Shuttle => {
                // 10 to 22 m, across x = 16
                let phase = (WALK_SPEED * t / 12.0) % 2.0;
                10.0 + 12.0 * if phase < 1.0 { phase } else { 2.0 - phase }
            }
            Path::Waver => {
                // 13 to 19 m, across x = 16
                let phase = (WALK_SPEED * t / 6.0) % 2.0;
                13.0 + 6.0 * if phase < 1.0 { phase } else { 2.0 - phase }
            }
        };
        Vec3::new(x, 3.0, EYE_HEIGHT)
    }

    fn name(self) -> &'static str {
        match self {
            Path::Straight => "straight",
            Path::Shuttle => "shuttle",
            Path::Waver => "waver",
        }
    }
}

struct Walk {
    /// Falls of [`FLASH`] or more in a tick, per point seen and per minute.
    flashes_per_minute: f32,
    /// The mean local share.
    share: f32,
    /// Probes waiting for a first capture: the most.
    waiting_max: usize,
    /// Frames with a probe waiting to be captured again though it was shown
    /// (its bounds moved).
    redrawn: usize,
}

fn walk(scene: &Scene, world: &World, samples: &[Vec3], slots: u32, fps: f32, path: Path) -> Walk {
    let start = Instant::now();
    let step = Duration::from_secs_f32(1.0 / fps);
    let mut m = ProbeManager {
        slots,
        range: RANGE,
        ..Default::default()
    };
    let mut now = start;
    let waiting = |m: &ProbeManager| m.probes.values().filter(|p| p.slot.is_some() && !p.complete).count();
    // standing, until all is captured and has faded in
    let eye = path.eye(0.0);
    let (mut warm_up, mut settled) = (0.0, 0.0);
    while warm_up < 300.0 && settled < 3.0 {
        m.update(scene, world, eye, 0.0, now, now);
        now += step;
        warm_up += 1.0 / fps;
        let ready = m.default_complete && !m.probes.is_empty() && waiting(&m) == 0;
        settled = if ready { settled + 1.0 / fps } else { 0.0 };
    }
    // walking: the share of each point at each tick
    let mut before: Vec<Option<f32>> = vec![None; samples.len()];
    let (mut t, mut next_tick) = (0.0, 0.0);
    let (mut flashes, mut seen, mut total) = (0u64, 0u64, 0.0f64);
    let (mut waiting_max, mut redrawn) = (0, 0usize);
    while t < WALK_SECONDS {
        let eye = path.eye(t);
        let frame = m.update(scene, world, eye, 0.0, now, now);
        now += step;
        t += 1.0 / fps;
        waiting_max = waiting_max.max(waiting(&m));
        redrawn += usize::from(m.probes.values().any(|p| p.complete && p.last_update.is_none()));
        if t < next_tick {
            continue;
        }
        next_tick += TICK;
        for (p, was) in samples.iter().zip(before.iter_mut()) {
            // what is past the draw distance is not drawn
            if p.distance(eye) > RANGE {
                *was = None;
                continue;
            }
            let share = local_share(&frame.probes, *p);
            if let Some(was) = *was {
                flashes += u64::from(was - share >= FLASH);
            }
            seen += 1;
            total += f64::from(share);
            *was = Some(share);
        }
    }
    Walk {
        flashes_per_minute: flashes as f32 / (seen as f32 * TICK / 60.0).max(1.0),
        share: (total / seen.max(1) as f64) as f32,
        waiting_max,
        redrawn,
    }
}

/// Walking must not flash, nor lose the forest's dark to the default probe:
/// the limits are a little above what the code gives. 64 slots are the tight
/// case (more probes than slots), 128 hold them all, and 12 fps is the case
/// where captures fall behind.
#[test]
fn walking_through_a_forest_does_not_flash() {
    let (scene, world, samples) = forest();
    for (slots, fps, path, flashes, share) in [
        (64, 60.0, Path::Shuttle, 0.6, 0.1),
        (64, 60.0, Path::Straight, 0.3, 0.2),
        (128, 60.0, Path::Shuttle, 0.1, 0.7),
        (128, 60.0, Path::Straight, 0.1, 0.7),
        (128, 12.0, Path::Straight, 0.4, 0.5),
    ] {
        let w = walk(&scene, &world, &samples, slots, fps, path);
        let case = format!("{slots} slots, {fps} fps, {}", path.name());
        assert!(w.flashes_per_minute <= flashes, "{case}: {} flashes a minute", w.flashes_per_minute);
        assert!(w.share >= share, "{case}: a local share of {}", w.share);
    }
}

/// A camera wavering over the anchor's rounding point changes nothing: no cell
/// changes size, and no bounds move as objects cross the range.
#[test]
fn wavering_over_the_anchor_captures_nothing_again() {
    let (scene, world, samples) = forest();
    let w = walk(&scene, &world, &samples, 128, 60.0, Path::Waver);
    assert_eq!(w.waiting_max, 0, "cells changed");
    assert_eq!(w.redrawn, 0, "bounds moved");
    assert_eq!(w.flashes_per_minute, 0.0);
}
