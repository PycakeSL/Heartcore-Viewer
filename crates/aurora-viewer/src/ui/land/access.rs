// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloaterland.cpp, newview/llfloaterland.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Ansariel Hiller (FS:Ansariel, group access kept) and
//     PanteraPolnocy (FS:PP, ban and access lists to CSV)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Access" (LLPanelLandAccess::refresh / refresh_ui / onCommitPublicAccess /
//! onCommitGroupCheck / onCommitAny, access and ban lists, FS:PP export and
//! import as CSV).

use super::set;
use super::{Dialog, LandUi};
use crate::world::World;
use crate::world::land::add_entry;
use aurora_net::land::{AL_ACCESS, AL_BAN, AccessEntry, PARCEL_MAX_ACCESS_LIST};
use aurora_net::parcel_flags as pf;
use uuid::Uuid;

/// callbackAvatarCBAccess: add one resident (and take them off the ban list).
pub(super) fn add_allowed(world: &mut World, ids: &[Uuid]) {
    let Some(id) = ids.first().copied() else {
        return;
    };
    let Some(sel) = world.land.sel.as_mut() else {
        return;
    };
    let Some(owner) = sel.parcel.as_ref().map(|p| p.owner_id) else {
        return;
    };
    if add_entry(&mut sel.access, &owner, id, 0) {
        let mut which = AL_ACCESS;
        let before = sel.bans.len();
        sel.bans.retain(|e| e.id != id);
        if sel.bans.len() != before {
            which |= AL_BAN;
        }
        sel.revision += 1;
        world.land.send_lists(which);
    }
}

/// callbackAvatarCBBanned2: ban the residents until `time` (0 = always),
/// taking them off the access list.
pub(super) fn add_banned(world: &mut World, ids: &[Uuid], time: i32) {
    let Some(sel) = world.land.sel.as_mut() else {
        return;
    };
    let Some(owner) = sel.parcel.as_ref().map(|p| p.owner_id) else {
        return;
    };
    let mut which = 0;
    for id in ids {
        if add_entry(&mut sel.bans, &owner, *id, time) {
            which |= AL_BAN;
            let before = sel.access.len();
            sel.access.retain(|e| e.id != *id);
            if sel.access.len() != before {
                which |= AL_ACCESS;
            }
        }
    }
    if which != 0 {
        sel.revision += 1;
        world.land.send_lists(which);
    }
}

/// The CSV dialogs of export / import: their result once they close.
/// `preview`: People shows "View as": an export's result shows, an
/// import's list waits for the preview to end.
pub(super) fn poll_files(s: &mut LandUi, world: &mut World, preview: bool) {
    if !preview && let Some((kind, text)) = s.import_waiting.take() {
        apply_import(s, world, kind, &text);
    }
    if let Some(done) = s.file_job.as_ref().and_then(|j| j.try_take()) {
        s.file_job = None;
        match done {
            super::files::Done::Saved(path) => {
                s.dialog = Some(Dialog::Message(aurora_i18n::tr!(
                    "ui-land-access-export-completed-and-saved-to",
                    path = path.to_string()
                )));
            }
            super::files::Done::Opened(kind, text) if preview => s.import_waiting = Some((kind, text)),
            super::files::Done::Opened(kind, text) => apply_import(s, world, kind, &text),
            super::files::Done::Failed(e) => s.dialog = Some(Dialog::Message(e)),
            super::files::Done::Cancelled => {}
        }
    }
}

/// An imported list goes to the parcel it was started for only.
fn apply_import(s: &mut LandUi, world: &mut World, kind: u32, text: &str) {
    let here = world.land.sel.as_ref().and_then(|sel| sel.local_id().map(|id| (sel.handle, id)));
    if here.is_some() && std::mem::take(&mut s.file_for) == here {
        import_list(s, world, kind, text);
    } else {
        log::info!("land: an import for another parcel was dropped");
    }
}

/// The access controls as the panel shows them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct AccessState {
    pub public: bool,
    pub group: bool,
    pub payment: bool,
    pub age: bool,
    pub pass: bool,
    pub pass_group: bool,
    pub price: i32,
    pub hours: f32,
}

impl AccessState {
    /// LLPanelLandAccess::refresh: what the controls show of the parcel;
    /// `pass_group` is the combo's own value (the parcel does not keep it).
    pub(super) fn of(parcel: &aurora_net::ParcelInfo, pass_group: bool) -> AccessState {
        let f = |b: u32| parcel.flags & b != 0;
        let override_ok = parcel.region_allow_access_override;
        let public = !override_ok || !f(pf::USE_ACCESS_LIST);
        let pass = f(pf::USE_PASS_LIST);
        AccessState {
            public,
            group: override_ok && f(pf::USE_ACCESS_GROUP),
            payment: parcel.region_deny_anonymous || f(pf::DENY_ANONYMOUS),
            age: parcel.region_deny_age_unverified || f(pf::DENY_AGEUNVERIFIED),
            pass,
            pass_group: pass_group && !public && pass,
            price: parcel.pass_price,
            hours: parcel.pass_hours,
        }
    }
}

/// onCommitAny: the access flags and pass settings.
pub(super) fn commit(world: &mut World, parcel: &aurora_net::ParcelInfo, a: &AccessState, group_known: bool) {
    let mut use_group = a.group && group_known;
    let (mut payment, mut age, mut access_list, mut pass) = (false, false, false, false);
    if a.public {
        payment = a.payment && !parcel.region_deny_anonymous;
        age = a.age && !parcel.region_deny_age_unverified;
    } else {
        access_list = true;
        pass = a.pass;
        if use_group && pass && a.pass_group {
            use_group = false;
        }
    }
    let (price, hours) = (a.price, a.hours);
    world.land.update(|u| {
        let mut f = u.flags;
        f = set(f, pf::USE_ACCESS_GROUP, use_group);
        f = set(f, pf::USE_ACCESS_LIST, access_list);
        f = set(f, pf::USE_PASS_LIST, pass);
        f = set(f, pf::USE_BAN_LIST, true);
        f = set(f, pf::DENY_ANONYMOUS, payment);
        f = set(f, pf::DENY_AGEUNVERIFIED, age);
        u.flags = f;
        u.pass_price = price;
        u.pass_hours = hours;
    });
}

/// exportListCallback: "Name,UUID" then one line per entry.
pub(super) fn export_csv(list: &[AccessEntry], name: impl Fn(&Uuid) -> String) -> String {
    let mut out = String::from("Name,UUID\n");
    for e in list {
        out.push_str(&format!("{},{}\n", name(&e.id), e.id));
    }
    out
}

/// ll_sd_from_csv + the "UUID" column of each row.
pub(crate) fn import_csv(text: &str) -> Vec<Uuid> {
    let mut lines = text.lines();
    let Some(header) = lines.next() else {
        return Vec::new();
    };
    let cols: Vec<&str> = header.split(',').map(|c| c.trim().trim_matches('"')).collect();
    let Some(at) = cols.iter().position(|c| *c == "UUID") else {
        return Vec::new();
    };
    lines
        .filter_map(|l| l.split(',').nth(at))
        .filter_map(|v| Uuid::parse_str(v.trim().trim_matches('"')).ok())
        .filter(|id| !id.is_nil())
        .collect()
}

/// importListCallback.
fn import_list(s: &mut LandUi, world: &mut World, kind: u32, text: &str) {
    let ids = import_csv(text);
    if ids.is_empty() {
        s.dialog = Some(Dialog::Message(
            aurora_i18n::tr!("ui-land-access-no-valid-uuid-found-in-the-file").into(),
        ));
        return;
    }
    let Some(sel) = world.land.sel.as_mut() else {
        return;
    };
    let Some(owner) = sel.parcel.as_ref().map(|p| p.owner_id) else {
        return;
    };
    let list = if kind == AL_BAN { &mut sel.bans } else { &mut sel.access };
    let available = PARCEL_MAX_ACCESS_LIST.saturating_sub(list.len());
    if ids.len() > available {
        s.dialog = Some(Dialog::Message(aurora_i18n::tr!(
            "ui-land-access-the-imported-list-contains-entries-but-only-slots-are",
            value0 = format!("{}", ids.len()),
            available = format!("{}", available)
        )));
        return;
    }
    for id in &ids {
        add_entry(list, &owner, *id, 0);
    }
    sel.revision += 1;
    world.land.send_lists(kind);
    s.dialog = Some(Dialog::Message(aurora_i18n::tr!(
        "ui-land-access-entries-imported",
        value0 = format!("{}", ids.len())
    )));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_round_trip() {
        let id = Uuid::from_u128(0x1234);
        let list = [AccessEntry { id, time: 0, flags: 0 }];
        let csv = export_csv(&list, |_| "Tess Touch".into());
        assert_eq!(csv, format!("Name,UUID\nTess Touch,{id}\n"));
        assert_eq!(import_csv(&csv), vec![id]);
        assert!(import_csv("nothing\nhere").is_empty());
    }
}
