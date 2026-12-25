// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llpanelexperiencelisteditor.cpp,
//   newview/llpanelexperiencelisteditor.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Experiences" (LLPanelLandExperiences with two LLPanelExperienceListEditor:
//! allowed and blocked experiences, sent as access lists
//! AL_ALLOW_EXPERIENCE / aurora_net::land::AL_BLOCK_EXPERIENCE).

use super::{Dialog, LandUi};
use crate::world::World;
use aurora_net::land::PARCEL_MAX_EXPERIENCE_LIST;
use uuid::Uuid;

/// LLPanelExperienceListEditor::checkButtonsEnabled: Add needs the right to
/// change the parcel's options (setReadonly from LLPanelLandExperiences::
/// refresh, GP_LAND_OPTIONS). Firestorm leaves Add on with a full list and
/// lets the server refuse the extra entry; the window greys it at
/// PARCEL_MAX_EXPERIENCE_LIST instead, as the counter already shows the limit.
pub(super) fn can_add(editable: bool, count: usize) -> bool {
    editable && count < PARCEL_MAX_EXPERIENCE_LIST
}

/// LLPanelExperienceListEditor::onAdd: a fresh experience picker for this
/// list (the previous one is replaced, like mPicker.markDead), with the
/// rating filter at the agent's preferred maturity.
pub(super) fn open_picker(s: &mut LandUi, world: &mut World, kind: u32) {
    let maturity = world.maturity.preferred.unwrap_or(42);
    world.land.experience_search = None;
    s.dialog = Some(Dialog::ExperiencePicker(super::dialogs::ExperiencePicker::new(kind, maturity)));
}

/// experienceRemoved: EXPERIENCE_KEY_TYPE_NONE, then the list goes out.
pub(super) fn remove_experience(world: &mut World, kind: u32, id: Uuid) {
    if let Some(sel) = world.land.sel.as_mut() {
        sel.allowed_experiences.retain(|x| *x != id);
        sel.blocked_experiences.retain(|x| *x != id);
        sel.revision += 1;
        world.land.send_lists(kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn add_needs_land_options_and_room_in_the_list() {
        assert!(can_add(true, 0));
        assert!(can_add(true, PARCEL_MAX_EXPERIENCE_LIST - 1));
        assert!(!can_add(true, PARCEL_MAX_EXPERIENCE_LIST));
        assert!(!can_add(false, 0));
    }

    #[test]
    fn add_opens_a_fresh_picker_for_the_list() {
        let mut world = World::new(Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        world.maturity.preferred = Some(13);
        let mut s = LandUi::default();
        open_picker(&mut s, &mut world, aurora_net::land::AL_BLOCK_EXPERIENCE);
        let Some(Dialog::ExperiencePicker(picker)) = &s.dialog else {
            panic!("no experience picker");
        };
        assert_eq!(picker.kind, aurora_net::land::AL_BLOCK_EXPERIENCE);
        assert_eq!(picker.maturity, 13);
        assert!(picker.query.is_empty());
        assert!(world.land.experience_search.is_none());
    }
}
