// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llmutelist.cpp, newview/llmutelist.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The staff the viewer marks: Linden Lab's employees, with twinkling stars
//! and a running shine on their name plate (`ui/nameplate/linden.rs`), on
//! the Second Life grids only (Agni and Aditi), and a tag next to their name
//! in the lists, the chat and their profile (`ui/staff.rs`). It tells them
//! from a resident who calls themself a Linden; nothing is sent to the grid.
//! The Legacy Viewer only colours Linden names (`ui::colors::is_linden`).

use super::World;
use std::sync::atomic::{AtomicBool, Ordering};
use uuid::Uuid;

/// The agent is on a Second Life grid (Agni or Aditi): the only grids
/// whose "Linden" last name is Linden Lab's. Set by the app with the grid
/// it logged in to (`set_second_life`); off until then.
static SECOND_LIFE: AtomicBool = AtomicBool::new(false);

/// The grid of the session is Second Life's (Agni or Aditi), or not.
pub fn set_second_life(on: bool) {
    SECOND_LIFE.store(on, Ordering::Relaxed);
}

/// Whose staff a resident is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A Linden Lab employee: the last name "Linden" (LLMuteList::isLinden),
    /// on the Second Life grids only (OpenSim names are anyone's).
    Linden,
}

/// The mark of `id`, if any: Linden Lab by the legacy name of the cached
/// avatar name (a display name can say anything).
pub fn mark(world: &World, id: &Uuid) -> Option<Mark> {
    let names = &world.social.avatar_names;
    let linden = SECOND_LIFE.load(Ordering::Relaxed)
        && names
            .get(id)
            .is_some_and(|n| super::mutes::is_linden(&n.user_name_for_display(&names.options)));
    (linden || crate::demo::staff::is_linden(id)).then_some(Mark::Linden)
}

/// The mark of a resident whose legacy name is `legacy` (the name plates,
/// which already have it).
pub fn mark_named(id: &Uuid, legacy: &str) -> Option<Mark> {
    mark_on(SECOND_LIFE.load(Ordering::Relaxed), id, legacy)
}

/// `mark_named` on a grid that is Second Life's (`second_life`) or not.
fn mark_on(second_life: bool, id: &Uuid, legacy: &str) -> Option<Mark> {
    ((second_life && super::mutes::is_linden(legacy)) || crate::demo::staff::is_linden(id)).then_some(Mark::Linden)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lindens_are_marked_by_their_last_name_on_second_life_only() {
        let id = Uuid::from_u128(7);
        assert_eq!(mark_on(true, &id, "Philip Linden"), Some(Mark::Linden));
        assert_eq!(mark_on(true, &id, "philip.linden"), Some(Mark::Linden));
        assert_eq!(mark_on(true, &id, "Lindenberg Resident"), None);
        assert_eq!(mark_on(true, &id, "Nova Example"), None);
        // an OpenSim or other grid: anyone may be named "Linden"
        assert_eq!(mark_on(false, &id, "Philip Linden"), None);
        assert_eq!(mark_on(false, &id, "philip.linden"), None);
    }
}
