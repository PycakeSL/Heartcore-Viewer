// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llinventory/llparcel.cpp, llinventory/llparcel.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/llfloaterland.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Ansariel Hiller (FS:Ansariel, teleport to landing
//     point) and Whirly Fizzle (FS:WF, terraform checkbox)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Options" (LLPanelLandOptions::refresh / refreshSearch / onCommitAny /
//! onClickSet / onClickClear, FIRE-10043 teleport to the landing point,
//! FIRE-6604 terraform checkbox).

use super::set;
use super::{Dialog, LandUi, View};
use crate::world::World;
use crate::world::land::{MIN_PARCEL_AREA, powers};
use aurora_net::{ParcelInfo, parcel_flags as pf, region_flags as rf};

/// PARCEL_DIRECTORY_FEE (L$ per week).
pub(super) const DIRECTORY_FEE: i32 = 30;

/// Categories of the combo, in its order (LLParcel::ECategory, French skin).
pub(super) fn categories() -> [(i32, &'static str); 13] {
    [
        (0, aurora_i18n::tr!("ui-land-options-all-categories")),
        (1, aurora_i18n::tr!("ui-land-options-linden-owned")),
        (3, aurora_i18n::tr!("ui-land-options-arts-and-culture")),
        (4, aurora_i18n::tr!("ui-land-options-business")),
        (5, aurora_i18n::tr!("ui-land-options-education")),
        (6, aurora_i18n::tr!("ui-land-options-games")),
        (7, aurora_i18n::tr!("common-favorites")),
        (8, aurora_i18n::tr!("ui-land-options-newcomer-friendly")),
        (9, aurora_i18n::tr!("ui-land-options-parks-and-nature")),
        (10, aurora_i18n::tr!("ui-land-options-residential")),
        (11, aurora_i18n::tr!("common-shopping-2")),
        (14, aurora_i18n::tr!("extra-location")),
        (13, aurora_i18n::tr!("ui-land-options-other")),
    ]
}

/// The name of a category, none for "any category" (C_NONE).
pub(super) fn category_name(category: i32) -> Option<&'static str> {
    categories().into_iter().find(|c| c.0 == category && c.0 != 0).map(|c| c.1)
}

/// The options as the panel shows them: group boxes are checked when
/// "everyone" is (refresh), and onCommitAny derives the flags back.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Shown {
    pub edit_objects: bool,
    pub edit_group: bool,
    pub all_entry: bool,
    pub group_entry: bool,
    pub terraform: bool,
    pub safe: bool,
    pub fly: bool,
    pub group_scripts: bool,
    pub other_scripts: bool,
    pub push: bool,
    pub see_avs: bool,
    pub directory: bool,
    pub mature: bool,
}

/// What the maturity box shows for the region's rating: never for General,
/// by choice for Moderate, always for Adult.
pub(super) fn mature_value(parcel: &ParcelInfo, sim_access: u8) -> bool {
    match sim_access {
        21 => parcel.flags & pf::MATURE_PUBLISH != 0,
        42 => true,
        _ => false,
    }
}

/// refreshSearch: small parcels stay out of search unless already listed;
/// whether the search box is enabled and its tooltip.
pub(super) fn search_state(v: &View, parcel: &ParcelInfo, listed: bool) -> (bool, &'static str) {
    let can_search = v.can(powers::LAND_FIND_PLACES) && !v.region_flag(rf::BLOCK_PARCEL_SEARCH);
    let large = parcel.area >= MIN_PARCEL_AREA;
    match (large, can_search) {
        (true, true) => (
            true,
            aurora_i18n::tr!("ui-land-options-let-other-residents-find-this-parcel-in-search-results"),
        ),
        (false, true) if listed => (
            true,
            aurora_i18n::tr!("ui-land-options-let-other-residents-find-this-parcel-in-search-results"),
        ),
        (false, true) => (
            false,
            aurora_i18n::tr!("ui-land-options-this-option-is-disabled-because-the-parcel-is-128"),
        ),
        _ => (
            false,
            aurora_i18n::tr!("ui-land-options-this-option-is-disabled-because-you-cannot-change-this"),
        ),
    }
}

/// A change of the parcel besides its flags (category, routing).
pub(super) type Extra = Option<Box<dyn FnOnce(&mut aurora_net::land::ParcelUpdate)>>;

/// onCommitAny: send what changed, unless scripts would be turned off in a
/// region that allows damage (the panel refuses it with a message).
pub(super) fn commit(s: &mut LandUi, v: &View, world: &mut World, parcel: &ParcelInfo, before: Shown, now: Shown, extra: Extra) {
    let changed = before.flags(parcel.flags) != now.flags(parcel.flags) || before.see_avs != now.see_avs;
    if !changed && extra.is_none() {
        return;
    }
    let region_damage = v.region_flag(rf::ALLOW_DAMAGE);
    let scripts_off = (!now.other_scripts && parcel.flags & pf::ALLOW_OTHER_SCRIPTS != 0)
        || (!(now.group_scripts || now.other_scripts) && parcel.flags & pf::ALLOW_GROUP_SCRIPTS != 0);
    if region_damage && scripts_off {
        s.dialog = Some(Dialog::Message(
            aurora_i18n::tr!("ui-land-options-cannot-disable-scripts-damage-is-enabled-throughout-the-region").into(),
        ));
        return;
    }
    let flags = now.flags(parcel.flags);
    let see = now.see_avs;
    world.land.update(|u| {
        u.flags = flags;
        u.see_avs = see;
        if let Some(f) = extra {
            f(u);
        }
    });
}

impl Shown {
    pub(super) fn of(p: &ParcelInfo, region_push: bool, mature: bool) -> Shown {
        let f = |b| p.flags & b != 0;
        Shown {
            edit_objects: f(pf::CREATE_OBJECTS),
            edit_group: f(pf::CREATE_GROUP_OBJECTS) || f(pf::CREATE_OBJECTS),
            all_entry: f(pf::ALLOW_ALL_OBJECT_ENTRY),
            group_entry: f(pf::ALLOW_GROUP_OBJECT_ENTRY) || f(pf::ALLOW_ALL_OBJECT_ENTRY),
            terraform: f(pf::ALLOW_TERRAFORM),
            safe: !f(pf::ALLOW_DAMAGE),
            fly: f(pf::ALLOW_FLY),
            group_scripts: f(pf::ALLOW_GROUP_SCRIPTS) || f(pf::ALLOW_OTHER_SCRIPTS),
            other_scripts: f(pf::ALLOW_OTHER_SCRIPTS),
            // a region override shows (and sends) the restriction
            push: f(pf::RESTRICT_PUSHOBJECT) || region_push,
            see_avs: p.see_avatars,
            directory: f(pf::SHOW_DIRECTORY),
            mature,
        }
    }

    /// onCommitAny: the parcel flags of what is shown.
    pub(super) fn flags(&self, old: u32) -> u32 {
        let mut f = old;
        f = set(f, pf::CREATE_OBJECTS, self.edit_objects);
        f = set(f, pf::CREATE_GROUP_OBJECTS, self.edit_group || self.edit_objects);
        f = set(f, pf::ALLOW_ALL_OBJECT_ENTRY, self.all_entry);
        f = set(f, pf::ALLOW_GROUP_OBJECT_ENTRY, self.group_entry || self.all_entry);
        f = set(f, pf::ALLOW_TERRAFORM, self.terraform);
        f = set(f, pf::ALLOW_DAMAGE, !self.safe);
        f = set(f, pf::ALLOW_FLY, self.fly);
        // landmarks cannot be restricted
        f = set(f, pf::ALLOW_LANDMARK, true);
        f = set(f, pf::ALLOW_GROUP_SCRIPTS, self.group_scripts || self.other_scripts);
        f = set(f, pf::ALLOW_OTHER_SCRIPTS, self.other_scripts);
        f = set(f, pf::SHOW_DIRECTORY, self.directory);
        f = set(f, pf::ALLOW_PUBLISH, false);
        f = set(f, pf::MATURE_PUBLISH, self.mature);
        set(f, pf::RESTRICT_PUSHOBJECT, self.push)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_implies_group_like_on_commit_any() {
        let p = ParcelInfo {
            flags: pf::CREATE_OBJECTS | pf::ALLOW_OTHER_SCRIPTS,
            ..Default::default()
        };
        let shown = Shown::of(&p, false, false);
        assert!(shown.edit_group && shown.group_scripts);
        let f = shown.flags(p.flags);
        assert!(f & pf::CREATE_GROUP_OBJECTS != 0);
        assert!(f & pf::ALLOW_GROUP_SCRIPTS != 0);
        assert!(f & pf::ALLOW_LANDMARK != 0);
        // turning "everyone" off keeps group (it was shown checked)
        let mut off = shown;
        off.edit_objects = false;
        let f = off.flags(p.flags);
        assert!(f & pf::CREATE_OBJECTS == 0 && f & pf::CREATE_GROUP_OBJECTS != 0);
    }

    #[test]
    fn region_push_override_is_sent() {
        let p = ParcelInfo::default();
        let shown = Shown::of(&p, true, false);
        assert!(shown.flags(0) & pf::RESTRICT_PUSHOBJECT != 0);
        // damage: "safe" is the opposite flag
        assert!(shown.flags(0) & pf::ALLOW_DAMAGE == 0);
    }
}
