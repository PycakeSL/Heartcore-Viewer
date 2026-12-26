// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/lltoolfocus.cpp, newview/lltoolfocus.h, newview/lltoolpie.cpp,
//   newview/lltoolpie.h, newview/pipeline.cpp, newview/pipeline.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/skins/default/xui/en/menu_avatar_other.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The name plate under the pointer: expanded while it stays there, and a
//! click on it is a click on its avatar, as in the Legacy Viewer.
use super::*;
use uuid::Uuid;

/// `AURORA_DEMO_PLATE_HOVER=x,y`: the pointer held at x, y (points) for the
/// plates.
fn demo_pointer() -> Option<egui::Pos2> {
    static POINTER: std::sync::OnceLock<Option<egui::Pos2>> = std::sync::OnceLock::new();
    *POINTER.get_or_init(|| {
        let value = std::env::var("AURORA_DEMO_PLATE_HOVER").ok()?;
        let mut parts = value.split(',').map(str::trim);
        let x = parts.next()?.parse().ok()?;
        let y = parts.next()?.parse().ok()?;
        Some(egui::pos2(x, y))
    })
}

/// The plate under `pointer`: the last drawn (the nearest) wins.
pub(super) fn plate_at(tags: &[ui::hud::NameTag], pointer: egui::Pos2) -> Option<Uuid> {
    tags.iter().rev().find(|t| t.rect.contains(pointer)).map(|t| t.id)
}

/// Candidates captured at the press, frontmost first. Compare with the
/// displayed opaque depth, just as labels.wgsl does; invisible touch panels
/// and Blend faces do not hide a displayed plate (#420).
pub(super) fn visible_tag(tags: &[(Uuid, Vec3)], depth: Option<Vec3>, ray: Option<(Vec3, Vec3)>) -> Option<(Uuid, Vec3)> {
    let (origin, direction) = ray?;
    let limit = depth.map_or(f32::INFINITY, |p| (p - origin).dot(direction) + 0.05);
    tags.iter().copied().find(|(_, p)| (*p - origin).dot(direction) <= limit)
}

impl App {
    pub(super) fn name_tag_candidates(&self, ray: Option<(Vec3, Vec3)>) -> Vec<(Uuid, Vec3)> {
        let Some(ray) = ray else { return Vec::new() };
        let ppp = self.egui_ctx.pixels_per_point().max(0.1);
        let pointer = egui::pos2(self.cursor_pos.0 / ppp, self.cursor_pos.1 / ppp);
        self.name_tags
            .iter()
            .rev()
            .filter(|t| t.rect.contains(pointer))
            .filter_map(|t| Some((t.id, t.point(ray)?)))
            .collect()
    }

    /// Where the pointer stands for the plates, in points: nowhere over a
    /// window, while the camera or a drag holds the mouse, or in mouselook.
    fn plate_pointer(&self, ctx: &egui::Context) -> Option<egui::Pos2> {
        if self.demo
            && let Some(pointer) = demo_pointer()
        {
            return Some(pointer);
        }
        let free = matches!(self.screen, Screen::World)
            && self.mouse_mode == MouseMode::None
            && !self.camera.mouselook()
            && !self.cursor_hold.held()
            && self.hud_drag.is_none()
            && !self.interface_under_cursor()
            && !ctx.egui_wants_pointer_input();
        let ppp = ctx.pixels_per_point().max(0.1);
        free.then(|| egui::pos2(self.cursor_pos.0 / ppp, self.cursor_pos.1 / ppp))
    }

    /// Before the plates are drawn: the one under the pointer, from the
    /// rectangles of the last frame, and the settings they follow.
    pub(super) fn update_plate_hover(&mut self, ctx: &egui::Context) {
        self.plate_hover = self.plate_pointer(ctx).and_then(|pointer| plate_at(&self.name_tags, pointer));
        self.plates.hovered = self.plate_hover;
        self.plates.expand_on_hover = self.settings.plates_hover_expand;
        self.plates.friend_tint = self.settings.plates_friend_tint;
        self.plates.still = self.settings.reduce_motion;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(n: u128, rect: egui::Rect) -> ui::hud::NameTag {
        ui::hud::NameTag {
            id: Uuid::from_u128(n),
            rect,
            at: Vec3::X * 10.0,
            normal: Vec3::X,
        }
    }

    #[test]
    fn the_nearest_plate_under_the_pointer_is_the_one() {
        let far = tag(1, egui::Rect::from_min_size(egui::pos2(100.0, 100.0), egui::vec2(200.0, 60.0)));
        let near = tag(2, egui::Rect::from_min_size(egui::pos2(150.0, 120.0), egui::vec2(200.0, 60.0)));
        let tags = [far, near];
        assert_eq!(plate_at(&tags, egui::pos2(160.0, 130.0)), Some(Uuid::from_u128(2)));
        assert_eq!(plate_at(&tags, egui::pos2(110.0, 105.0)), Some(Uuid::from_u128(1)));
        assert_eq!(plate_at(&tags, egui::pos2(10.0, 10.0)), None);
    }

    #[test]
    fn world_click_plate_uses_the_displayed_plane_at_every_side_and_pitch() {
        use glam::Mat4;
        let projection = glam::camera::rh::proj::directx::perspective_infinite_reverse(1.0, 16.0 / 9.0, 0.1);
        for eye in [Vec3::new(0.0, -8.0, 2.0), Vec3::new(0.0, -8.0, 8.0)] {
            let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::Z, Vec3::Z);
            let vp = projection * view;
            let proj = ui::hud::Projector {
                view_proj: vp,
                width: 1920.0,
                height: 1080.0,
                ppp: 1.5,
            };
            for x in [-4.0, 0.0, 4.0] {
                let at = Vec3::new(x, 4.0, 3.0);
                let clip = vp * at.extend(1.0);
                let ndc = clip.truncate() / clip.w;
                let tag = ui::hud::NameTag::new(Uuid::from_u128(2), egui::Rect::EVERYTHING, at, &proj);
                for offset in [glam::Vec2::ZERO, glam::Vec2::new(0.10, 0.05), glam::Vec2::new(-0.10, -0.05)] {
                    let unproject = |z| {
                        let p = vp.inverse() * glam::Vec4::new(ndc.x + offset.x, ndc.y + offset.y, z, 1.0);
                        p.truncate() / p.w
                    };
                    let origin = unproject(1.0);
                    let direction = (unproject(0.001) - origin).normalize();
                    let point = tag.point((origin, direction)).expect("the tag's displayed plane");
                    let hit = vp * point.extend(1.0);
                    assert!((hit.z / hit.w - ndc.z).abs() < 1e-6);
                    let captured = [(tag.id, point)];
                    assert_eq!(
                        visible_tag(&captured, Some(point + direction), Some((origin, direction))),
                        Some((tag.id, point))
                    );
                    assert_eq!(visible_tag(&captured, Some(point - direction), Some((origin, direction))), None);
                }
            }
        }
        // A bad / behind-camera ray must not create a click target.
        let proj = ui::hud::Projector {
            view_proj: Mat4::IDENTITY,
            width: 100.0,
            height: 100.0,
            ppp: 1.0,
        };
        let tag = ui::hud::NameTag::new(Uuid::nil(), egui::Rect::EVERYTHING, Vec3::X, &proj);
        assert_eq!(tag.point((Vec3::ZERO, Vec3::X)), None);
    }

    #[test]
    fn world_click_plate_snapshot_keeps_the_pressed_target_and_respects_walls() {
        let ray = Some((Vec3::ZERO, Vec3::X));
        let near = (Uuid::from_u128(2), Vec3::X * 5.0);
        let far = (Uuid::from_u128(3), Vec3::X * 10.0);
        let pressed = vec![near, far];
        // The current frame's labels can move or change order while the GPU
        // answers: resolution uses the values owned by the pending press.
        let later = [far];
        assert_eq!(visible_tag(&pressed, None, ray), Some(near));
        assert_eq!(visible_tag(&later, None, ray), Some(far));
        assert_eq!(visible_tag(&pressed, Some(Vec3::X * 4.0), ray), None);
        assert_eq!(visible_tag(&pressed, Some(Vec3::X * 7.0), ray), Some(near));
        assert_eq!(visible_tag(&pressed, None, None), None);
    }
}
