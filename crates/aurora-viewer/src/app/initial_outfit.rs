// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llaisapi.cpp, newview/llaisapi.h, newview/llappearancemgr.cpp,
//   newview/llinventorymodel.cpp, newview/llinventorymodel.h,
//   newview/llstartup.cpp, newview/llstartup.h
//     Copyright (C) 2010-2014, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The outfit of a new account, worn at its first login: the one chosen at
//! registration (LLStartUp::loadInitialOutfit, then wearInventoryCategory of
//! indra/newview/llappearancemgr.cpp, originally LGPL 2.1).
//!
//! `world::outfit` finds the folder (`take_initial_outfit`). One of My
//! Outfits is worn as it is. One of the Library is copied first, its own
//! items only, into the Clothing folder (wearInventoryCategory:
//! AISAPI::CopyLibraryCategory without subfolders, or wearCategoryFinal's
//! createNewCategory and item copies), then the copy is worn in the place of
//! the outfit (LLWearCategoryAfterCopy → wearInventoryCategoryOnAvatar).
//!
//! A copy that fails (one lost item fails the whole copy: the Legacy
//! Viewer's CopyLibraryCategory is one server request, ours is many item
//! copies) or a stage that makes no progress for a minute leaves the outfit
//! as it is, with a line in the log, and the copied folder stays in Clothing,
//! as the Legacy Viewer does on a failed copy (wearInventoryCategoryOnAvatar
//! returns on a null category, llappearancemgr.cpp). A copy that times out is
//! still finished when its reply comes, but never worn. The wear waits for
//! the Current Outfit folder to be loaded, which the first login does not
//! restore (callAfterCOFFetch before wearInventoryCategory).

use super::*;
use crate::world::appearance::{FT_CLOTHING, WearMode};
use crate::world::inventory::{FetchState, Inventory, actions as rules};
use crate::world::outfit::InitialOutfit;
use aurora_net::inventory::operations::{CopyItem, Mutation, Operation, Reply};
use aurora_net::outfits::OutfitLink;
use uuid::Uuid;

/// A stage (finding the folder, the copy, the wait for the outfit window)
/// that makes no progress for this long ends the wear.
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct InitialWear {
    job: Option<Job>,
    /// The copy whose job timed out: `(request, folder)`. Its late reply is
    /// still applied and finished, like ContentsCopies' `timed_out`, so that
    /// the folder is not left empty; it never wears anything.
    late: Option<(Uuid, Uuid)>,
}

struct Job {
    outfit: InitialOutfit,
    since: Instant,
    stage: Stage,
}

#[derive(Debug)]
enum Stage {
    /// Finding the folder, and loading a Library one before its copy.
    Find,
    /// The copy on its way: `root` is the new folder (the asked id, then the
    /// server's once its folder is created).
    Copy { request: Uuid, root: Uuid },
    /// Waiting for the folder's links to resolve, then for the outfit window.
    Wear { folder: Uuid },
}

impl InitialWear {
    pub fn start(&mut self, outfit: InitialOutfit, now: Instant) {
        log::info!("initial outfit: {outfit:?}");
        self.job = Some(Job {
            outfit,
            since: now,
            stage: Stage::Find,
        });
    }

    pub fn owns(&self, request: Uuid) -> bool {
        self.late.is_some_and(|(r, _)| r == request)
            || self
                .job
                .as_ref()
                .is_some_and(|job| matches!(job.stage, Stage::Copy { request: r, .. } if r == request))
    }
}

/// The outfit's folder: the one of My Outfits, or the Library's of that name
/// (findDescendentCategoryIDByName: the first one, case-insensitive, depth
/// first in the folders' order).
fn folder_of(inv: &Inventory, outfit: &InitialOutfit) -> Option<Uuid> {
    match outfit {
        InitialOutfit::Mine(folder) => Some(*folder).filter(|id| inv.folders.contains_key(id)),
        InitialOutfit::Library(name) => crate::world::appearance::descendant_named(inv, inv.lib_root, name),
    }
}

/// The copy of a loaded Library folder into `to`: a folder of the same
/// name, the folder's own items copied into it (its subfolders are not:
/// CopyLibraryCategory's copy_subfolders=false), a link linked again.
/// Returns the new folder's asked id and the change.
fn copy_plan(inv: &Inventory, folder: Uuid, to: Uuid) -> Result<(Uuid, Mutation), String> {
    let f = inv.folders.get(&folder).ok_or(aurora_i18n::tr!("common-folder-not-found"))?;
    if f.state != FetchState::Fetched {
        return Err(aurora_i18n::tr!("world-appearance-this-outfit-s-inventory-is-still-loading").into());
    }
    let root = Uuid::new_v4();
    let mut change = Mutation {
        operations: vec![Operation::Folder {
            id: root,
            parent: to,
            name: f.info.name.clone(),
            type_default: -1,
        }],
        refresh: vec![to, root],
        ..Default::default()
    };
    let mut links = Vec::new();
    for item in f.items.iter().filter_map(|id| inv.items.get(id)) {
        if matches!(item.asset_type, 24 | 25) {
            links.push(OutfitLink {
                target: item.asset_id,
                name: item.name.clone(),
                desc: item.desc.clone(),
                folder: item.asset_type == 25,
                inv_type: item.inv_type,
            });
        } else {
            change.copies.push(CopyItem {
                item: item.id,
                owner: if rules::library(inv, item.id) { inv.lib_owner } else { item.owner },
                parent: root,
                name: String::new(),
            });
        }
    }
    if !links.is_empty() {
        change.operations.push(Operation::Links { parent: root, links });
    }
    Ok((root, change))
}

/// What a step asks the app to do.
enum Step {
    Keep,
    Done,
    Send(NetCommand),
    Appearance(crate::world::appearance::Action),
}

impl App {
    /// One step of the initial outfit's wear, once per frame.
    pub(super) fn initial_wear_tick(&mut self, now: Instant) {
        expire(&mut self.initial_wear, now);
        let Some(mut job) = self.initial_wear.job.take() else {
            return;
        };
        // one outfit change at a time: a wear sent meanwhile would be dropped
        let busy = self.appearance_ui.pending.is_some();
        // fetch the subtree and the link targets until the job can go on,
        // and the Current Outfit folder the change rewrites (not restored at
        // a first login)
        if let Stage::Wear { folder } = job.stage {
            let cof = crate::world::appearance::cof(&self.world.inventory);
            for folder in std::iter::once(folder).chain(cof) {
                for command in self
                    .appearance_ui
                    .prepare_contents(&mut self.world.inventory, self.world.agent_id, folder)
                {
                    self.send(command);
                }
            }
        }
        match wear_step(&mut self.world.inventory, &mut job, busy) {
            Step::Keep => self.initial_wear.job = Some(job),
            Step::Done => {}
            Step::Send(command) => {
                // the copy's budget starts now, not at the Library fetch
                job.since = now;
                self.initial_wear.job = Some(job);
                self.send(command);
            }
            Step::Appearance(action) => self.apply_appearance_action(action),
        }
    }

    /// The copy's answers: the folders first, then (with items to copy) the
    /// items once the server confirmed them all.
    pub(super) fn initial_wear_result(&mut self, request: Uuid, result: Result<Reply, String>) {
        if let Some(command) = copy_reply(&mut self.initial_wear, &mut self.world.inventory, request, result, Instant::now()) {
            self.send(command);
        }
    }
}

/// Ends the job whose stage made no progress for a minute. A copy still on
/// its way is kept in `late`, so that its reply is finished (the folder is not
/// left empty) but never worn.
fn expire(wear: &mut InitialWear, now: Instant) {
    let Some(job) = wear.job.take_if(|job| now.saturating_duration_since(job.since) > TIMEOUT) else {
        return;
    };
    log::warn!(
        "initial outfit: {:?} made no progress for a minute in stage {:?}, outfit unchanged",
        job.outfit,
        job.stage
    );
    if let Stage::Copy { request, root } = job.stage {
        wear.late = Some((request, root));
    }
}

/// Applies a reply of the copy to the inventory and returns the folder the
/// server made for `root`.
fn apply_reply(inv: &mut Inventory, reply: &Reply, root: Uuid) -> Uuid {
    inv.remove(&reply.removed);
    inv.apply(reply.contents.clone());
    inv.created_folders(reply.folders.clone());
    reply.created.get(&root).copied().unwrap_or(root)
}

/// One answer of the copy: returns the command to send, if any. A copy that
/// ends in error wears nothing and keeps the old outfit, as the Legacy Viewer
/// does when CopyLibraryCategory fails (wearInventoryCategoryOnAvatar returns
/// on a null category, indra/newview/llappearancemgr.cpp): the folder it made
/// stays in Clothing. An answer for another request is ignored.
fn copy_reply(
    wear: &mut InitialWear,
    inv: &mut Inventory,
    request: Uuid,
    result: Result<Reply, String>,
    now: Instant,
) -> Option<NetCommand> {
    if let Some((_, root)) = wear.late.take_if(|(r, _)| *r == request) {
        match result {
            Ok(reply) => {
                let folder = apply_reply(inv, &reply, root);
                if reply.copies.is_empty() {
                    return None;
                }
                wear.late = Some((request, folder));
                return Some(NetCommand::FinishInventoryCopies { request, reply });
            }
            Err(reason) => {
                log::warn!("initial outfit: late copy failed: {reason}");
                return None;
            }
        }
    }
    let job = wear.job.as_mut()?;
    let Stage::Copy { request: asked, root } = job.stage else {
        return None;
    };
    if asked != request {
        return None;
    }
    match result {
        Ok(reply) => {
            let folder = apply_reply(inv, &reply, root);
            job.since = now;
            if reply.copies.is_empty() {
                job.stage = Stage::Wear { folder };
                None
            } else {
                job.stage = Stage::Copy { request, root: folder };
                Some(NetCommand::FinishInventoryCopies { request, reply })
            }
        }
        Err(reason) => {
            log::warn!("initial outfit: copy failed ({reason}), outfit unchanged");
            wear.job = None;
            None
        }
    }
}

/// The Current Outfit folder and its links' items are loaded: an outfit
/// change plans from them (`appearance::require_complete`), and the first
/// login does not fetch them (callAfterCOFFetch).
fn cof_loaded(inv: &Inventory) -> bool {
    crate::world::appearance::cof(inv).is_some_and(|cof| crate::world::appearance::complete(inv, cof))
}

/// The next step of `job` (wearInventoryCategory).
fn wear_step(inv: &mut Inventory, job: &mut Job, busy: bool) -> Step {
    match job.stage {
        Stage::Find => {
            let Some(folder) = folder_of(inv, &job.outfit) else {
                log::warn!("initial outfit: couldn't find {:?} in the inventory", job.outfit);
                return Step::Done;
            };
            if !rules::library(inv, folder) {
                job.stage = Stage::Wear { folder };
                return Step::Keep;
            }
            if inv.folders.get(&folder).is_some_and(|f| f.state != FetchState::Fetched) {
                inv.request(folder);
                return Step::Keep;
            }
            let to = rules::system(inv, FT_CLOTHING).unwrap_or(inv.root);
            match copy_plan(inv, folder, to) {
                Ok((root, change)) => {
                    let request = Uuid::new_v4();
                    job.stage = Stage::Copy { request, root };
                    Step::Send(NetCommand::EditInventory { request, change })
                }
                Err(reason) => {
                    log::warn!("initial outfit: copy not made: {reason}");
                    Step::Done
                }
            }
        }
        Stage::Copy { .. } => Step::Keep,
        Stage::Wear { folder } => {
            // recursive: sub-folders and the originals of their links, not
            // only the root folder (the whole category's descendants)
            let Ok(links) = crate::world::appearance::wearable_contents(inv, folder) else {
                return Step::Keep;
            };
            if links.is_empty() {
                log::warn!("initial outfit: the folder holds nothing wearable, outfit unchanged");
                return Step::Done;
            }
            if busy || !cof_loaded(inv) {
                return Step::Keep;
            }
            log::info!("initial outfit: wearing the folder");
            Step::Appearance(crate::world::appearance::Action::WearContents {
                folder,
                mode: WearMode::ReplaceOutfit,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::Folder;
    use aurora_net::inventory::{InvFolder, InvItem};

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn folder(inv: &mut Inventory, n: u128, parent: Uuid, name: &str, library: bool) {
        inv.folders.insert(
            id(n),
            Folder {
                info: InvFolder {
                    id: id(n),
                    parent,
                    name: name.into(),
                    type_default: -1,
                    version: 1,
                    ..Default::default()
                },
                children: Vec::new(),
                items: Vec::new(),
                state: FetchState::Fetched,
                library,
            },
        );
        if let Some(p) = inv.folders.get_mut(&parent) {
            p.children.push(id(n));
        }
    }

    /// Library (10) › Clothing (11) › Female body - A (12) holding a shape
    /// (20) and a link (21); the agent's root (1) with Clothing (2) and the
    /// Current Outfit folder (3).
    fn inventory() -> Inventory {
        let mut inv = Inventory {
            root: id(1),
            lib_root: id(10),
            lib_owner: id(99),
            ..Default::default()
        };
        folder(&mut inv, 1, Uuid::nil(), "My Inventory", false);
        folder(&mut inv, 10, Uuid::nil(), "Library", true);
        folder(&mut inv, 2, id(1), "Clothing", false);
        inv.folders.get_mut(&id(2)).expect("clothing").info.type_default = FT_CLOTHING;
        folder(&mut inv, 3, id(1), "Current Outfit", false);
        inv.folders.get_mut(&id(3)).expect("cof").info.type_default = crate::world::outfit::FT_CURRENT_OUTFIT;
        folder(&mut inv, 11, id(10), "Clothing", true);
        folder(&mut inv, 12, id(11), "Female body - A", true);
        folder(&mut inv, 13, id(12), "Spare", true);
        inv.add_items(vec![
            InvItem {
                id: id(20),
                parent: id(12),
                owner: id(99),
                name: "Shape".into(),
                asset_type: 13,
                inv_type: 18,
                ..Default::default()
            },
            InvItem {
                id: id(21),
                parent: id(12),
                name: "Hair".into(),
                asset_type: 24,
                asset_id: id(30),
                inv_type: 18,
                ..Default::default()
            },
        ]);
        inv.folders.get_mut(&id(12)).expect("body").items = vec![id(20), id(21)];
        inv
    }

    #[test]
    fn the_folder_is_the_agents_by_its_id_or_the_librarys_by_its_name() {
        let inv = inventory();
        let library = |name: &str| folder_of(&inv, &InitialOutfit::Library(name.into()));
        assert_eq!(library("female BODY - a"), Some(id(12)));
        assert_eq!(library("Male body - A"), None);
        // an agent's folder of the same name is not the Library's
        assert_eq!(library("Clothing"), Some(id(11)));
        assert_eq!(folder_of(&inv, &InitialOutfit::Mine(id(2))), Some(id(2)));
        assert_eq!(folder_of(&inv, &InitialOutfit::Mine(id(77))), None);
    }

    #[test]
    fn a_library_folder_is_copied_without_its_subfolders() {
        let inv = inventory();
        let (root, change) = copy_plan(&inv, id(12), id(2)).expect("copy");
        assert!(
            matches!(&change.operations[0], Operation::Folder { id: folder, parent, name, type_default: -1 }
            if *folder == root && *parent == id(2) && name == "Female body - A")
        );
        assert!(matches!(&change.operations[1], Operation::Links { parent, links }
            if *parent == root && links.len() == 1 && links[0].target == id(30)));
        assert_eq!(change.operations.len(), 2, "the subfolder stays in the Library");
        assert!(matches!(change.copies.as_slice(), [CopyItem { item, owner, parent, .. }]
            if *item == id(20) && *owner == id(99) && *parent == root));
        // a folder still loading is not copied
        let mut loading = inventory();
        loading.folders.get_mut(&id(12)).expect("body").state = FetchState::Fetching;
        assert!(copy_plan(&loading, id(12), id(2)).is_err());
    }

    /// A reply that creates the copy's folder (asked 100, made 101).
    fn created_reply(copies: Vec<CopyItem>) -> Reply {
        Reply {
            contents: Vec::new(),
            folders: vec![InvFolder {
                id: id(101),
                parent: id(2),
                name: "Female body - A".into(),
                type_default: -1,
                version: 1,
                ..Default::default()
            }],
            moves_queued: false,
            refresh: Vec::new(),
            copies,
            removed: Vec::new(),
            created: std::collections::HashMap::from([(id(100), id(101))]),
        }
    }

    fn one_copy() -> Vec<CopyItem> {
        vec![CopyItem {
            item: id(20),
            owner: id(99),
            parent: id(101),
            name: String::new(),
        }]
    }

    fn empty_reply() -> Reply {
        Reply {
            folders: Vec::new(),
            created: Default::default(),
            ..created_reply(Vec::new())
        }
    }

    fn job(stage: Stage, since: Instant) -> Job {
        Job {
            outfit: InitialOutfit::Library("Female body - A".into()),
            since,
            stage,
        }
    }

    /// A job copying folder 100, sent at `since`.
    fn copying(request: Uuid, since: Instant) -> InitialWear {
        InitialWear {
            job: Some(job(Stage::Copy { request, root: id(100) }, since)),
            late: None,
        }
    }

    /// A shape (60) worn through a link (61) in the copied folder 101.
    fn arrive(inv: &mut Inventory) {
        inv.folders.get_mut(&id(101)).expect("copy").state = FetchState::Fetched;
        inv.add_items(vec![
            InvItem {
                id: id(60),
                parent: id(2),
                owner: id(1),
                name: "Shape".into(),
                asset_type: 13,
                inv_type: 18,
                ..Default::default()
            },
            InvItem {
                id: id(61),
                parent: id(101),
                name: "Shape link".into(),
                asset_type: 24,
                asset_id: id(60),
                inv_type: 18,
                ..Default::default()
            },
        ]);
        inv.folders.get_mut(&id(101)).expect("copy").items = vec![id(61)];
    }

    fn step(wear: &mut InitialWear, inv: &mut Inventory) -> Step {
        wear_step(inv, wear.job.as_mut().expect("job"), false)
    }

    fn wearing(wear: &mut InitialWear, inv: &mut Inventory) -> bool {
        matches!(
            step(wear, inv),
            Step::Appearance(crate::world::appearance::Action::WearContents { folder, mode: WearMode::ReplaceOutfit })
                if folder == id(101)
        )
    }

    #[test]
    fn a_copy_is_finished_then_worn_once_its_items_are_in() {
        let mut inv = inventory();
        let request = Uuid::new_v4();
        let mut wear = copying(request, Instant::now());
        let sent = copy_reply(&mut wear, &mut inv, request, Ok(created_reply(one_copy())), Instant::now());
        assert!(matches!(sent, Some(NetCommand::FinishInventoryCopies { request: r, .. }) if r == request));
        assert!(matches!(wear.job.as_ref().map(|j| &j.stage), Some(Stage::Copy { root, .. }) if *root == id(101)));
        assert!(wear.owns(request));
        // the items are confirmed: the empty reply ends the copy
        assert!(copy_reply(&mut wear, &mut inv, request, Ok(empty_reply()), Instant::now()).is_none());
        assert!(matches!(wear.job.as_ref().map(|j| &j.stage), Some(Stage::Wear { folder }) if *folder == id(101)));
        assert!(!wear.owns(request));
        arrive(&mut inv);
        assert!(wearing(&mut wear, &mut inv));
    }

    #[test]
    fn a_copy_that_timed_out_is_still_finished_but_never_worn() {
        let mut inv = inventory();
        let request = Uuid::new_v4();
        let since = Instant::now();
        let mut wear = copying(request, since);
        // not yet: the limit is a full minute
        expire(&mut wear, since + TIMEOUT);
        assert!(wear.job.is_some());
        expire(&mut wear, since + TIMEOUT + Duration::from_secs(1));
        assert!(wear.job.is_none());
        assert!(wear.owns(request), "its late reply is still ours");
        let sent = copy_reply(&mut wear, &mut inv, request, Ok(created_reply(one_copy())), Instant::now());
        assert!(matches!(sent, Some(NetCommand::FinishInventoryCopies { .. })));
        assert!(wear.job.is_none(), "nothing is worn");
        assert!(wear.owns(request), "the items' reply is still to come");
        assert!(copy_reply(&mut wear, &mut inv, request, Ok(empty_reply()), Instant::now()).is_none());
        assert!(!wear.owns(request) && wear.job.is_none());
        // an error drops the entry too
        let mut wear = copying(request, since);
        expire(&mut wear, since + TIMEOUT + Duration::from_secs(1));
        assert!(copy_reply(&mut wear, &mut inv, request, Err("no".into()), Instant::now()).is_none());
        assert!(!wear.owns(request));
    }

    #[test]
    fn a_timeout_after_the_folder_was_made_keeps_the_servers_folder() {
        let mut inv = inventory();
        let request = Uuid::new_v4();
        let since = Instant::now();
        let mut wear = copying(request, since);
        copy_reply(&mut wear, &mut inv, request, Ok(created_reply(one_copy())), since);
        expire(&mut wear, since + TIMEOUT + Duration::from_secs(1));
        assert_eq!(wear.late, Some((request, id(101))), "the folder the server made, not the asked id");
        assert!(wear.job.is_none());
    }

    #[test]
    fn a_stage_that_is_not_a_copy_times_out_without_a_late_entry() {
        let since = Instant::now();
        for stage in [Stage::Find, Stage::Wear { folder: id(101) }] {
            let mut wear = InitialWear {
                job: Some(job(stage, since)),
                late: None,
            };
            expire(&mut wear, since + TIMEOUT + Duration::from_secs(1));
            assert!(wear.job.is_none() && wear.late.is_none());
        }
    }

    #[test]
    fn an_answer_for_another_request_is_ignored() {
        let mut inv = inventory();
        let request = Uuid::new_v4();
        let mut wear = copying(request, Instant::now());
        let other = Uuid::new_v4();
        assert!(copy_reply(&mut wear, &mut inv, other, Ok(created_reply(one_copy())), Instant::now()).is_none());
        assert!(copy_reply(&mut wear, &mut inv, other, Err("no".into()), Instant::now()).is_none());
        assert!(matches!(wear.job.as_ref().map(|j| &j.stage), Some(Stage::Copy { request: r, root }) if *r == request && *root == id(100)));
        assert!(!inv.folders.contains_key(&id(101)), "nothing of it was applied");
    }

    #[test]
    fn a_failed_copy_wears_nothing_and_keeps_the_old_outfit() {
        let now = Instant::now();
        // no folder made
        let mut inv = inventory();
        let request = Uuid::new_v4();
        let mut wear = copying(request, now);
        assert!(copy_reply(&mut wear, &mut inv, request, Err("refused".into()), now).is_none());
        assert!(wear.job.is_none() && !wear.owns(request));
        // the folder was made and some items arrived, then the copy failed
        let mut inv = inventory();
        let mut wear = copying(request, now);
        copy_reply(&mut wear, &mut inv, request, Ok(created_reply(one_copy())), now);
        arrive(&mut inv);
        assert!(copy_reply(&mut wear, &mut inv, request, Err("unconfirmed".into()), now).is_none());
        assert!(wear.job.is_none(), "no wear stage");
        assert!(inv.folders.contains_key(&id(101)), "the copied folder stays");
    }

    #[test]
    fn a_wear_waits_for_the_current_outfit_folder() {
        // a first login: the Current Outfit folder is not loaded yet
        let mut inv = inventory();
        inv.folders.get_mut(&id(3)).expect("cof").state = FetchState::Fetching;
        let request = Uuid::new_v4();
        let mut wear = copying(request, Instant::now());
        copy_reply(&mut wear, &mut inv, request, Ok(created_reply(Vec::new())), Instant::now());
        arrive(&mut inv);
        assert!(matches!(step(&mut wear, &mut inv), Step::Keep));
        inv.folders.get_mut(&id(3)).expect("cof").state = FetchState::Fetched;
        assert!(wearing(&mut wear, &mut inv));
    }

    #[test]
    fn the_outfit_is_worn_from_my_outfits_or_copied_from_the_library() {
        let mut inv = inventory();
        let mut wear = InitialWear::default();
        // the Library's is copied first
        wear.start(InitialOutfit::Library("Female body - A".into()), Instant::now());
        assert!(matches!(step(&mut wear, &mut inv), Step::Send(NetCommand::EditInventory { .. })));
        // the agent's own is worn as it is
        wear.start(InitialOutfit::Mine(id(2)), Instant::now());
        assert!(matches!(step(&mut wear, &mut inv), Step::Keep));
        assert!(matches!(wear.job.as_ref().map(|j| &j.stage), Some(Stage::Wear { folder }) if *folder == id(2)));
        // none of them
        wear.start(InitialOutfit::Library("Nowhere".into()), Instant::now());
        assert!(matches!(step(&mut wear, &mut inv), Step::Done));
    }
}
