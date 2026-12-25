// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloater360capture.cpp, newview/llfloater360capture.h
//     Copyright (C) 2011, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! What a photo leaves out: every avatar with what it wears, for the 360°
//! snapshot's "Hide all avatars" (LLFloater360Capture's RENDER_TYPE_AVATAR
//! toggle, `World::hide_avatars`). The scene flags them for the GPU lists
//! (`object_flags::HIDDEN`); the particles, name plates and water effects
//! ask [`object`].

use crate::world::World;

/// Whether the object at `index` is left out now.
pub fn object(world: &World, index: usize) -> bool {
    world.hide_avatars && avatar_part(world, index)
}

/// Whether the object at `index` is an avatar, or worn by one: seated or
/// not, but not a HUD (the interface).
fn avatar_part(world: &World, index: usize) -> bool {
    let mut index = index;
    for _ in 0..64 {
        let Some(object) = world.objects.get(index) else {
            return false;
        };
        if object.is_avatar() {
            return true;
        }
        let Some(parent) = (object.parent_id != 0).then(|| world.objects.parent_of(object)).flatten() else {
            return false;
        };
        // (the attachment point is the state of a worn root prim; a tree's
        // state is its species, hence the parent)
        if (31..=38).contains(&object.attachment_point()) && world.objects.get(parent).is_some_and(|a| a.is_avatar()) {
            return false;
        }
        index = parent;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_the_avatars_leaves_the_linksets() {
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        for event in crate::demo::events() {
            world.apply(event);
        }
        let all: Vec<usize> = world.objects.iter().map(|(index, _)| index).collect();
        assert!(!all.iter().any(|i| object(&world, *i)), "nothing left out outside the capture");
        world.hide_avatars = true;
        let (mut out, mut kept) = (0, 0);
        for index in all {
            let avatar = world.objects.get(index).is_some_and(|o| o.is_avatar());
            let left_out = object(&world, index);
            assert!(!avatar || left_out, "every avatar");
            if world.objects.get(index).is_some_and(|o| o.parent_id == 0 && !o.is_avatar()) {
                assert!(!left_out, "no linkset of the world");
                kept += 1;
            }
            out += usize::from(left_out);
        }
        assert!(
            out > 0 && kept > 0,
            "the demo has avatars and linksets: {out} left out, {kept} kept"
        );
    }
}
