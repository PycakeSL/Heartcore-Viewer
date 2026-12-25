// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llfilesystem/lldir.cpp, llfilesystem/lldir.h,
//   newview/llinventoryfunctions.cpp, newview/llinventoryfunctions.h,
//   newview/llmeshrepository.cpp, newview/llmeshrepository.h,
//   llinventory/llpermissions.cpp, llinventory/llpermissions.h,
//   newview/llselectmgr.cpp, newview/llselectmgr.h
//     Copyright (C) 2010-2026, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/daeexport.cpp
//     Copyright (C) 2013 Latif Khalifa
//     Authors: Latif Khalifa, Cinder Biscuits
//     originally LGPL 2.1 or later
//   newview/fsexportperms.cpp
//     Copyright (C) 2013 Cinder Biscuits
//     Authors: Cinder Biscuits
//     originally LGPL 2.1 or later
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Which prims and textures of a selection may be written to a Collada or
//! OBJ file. Port of FSExportPermsCheck::canExportNode
//! (indra/newview/fsexportperms.cpp, Cinder Biscuits, LGPL 2.1) and of the
//! texture check of DAESaver::updateTextureInfo
//! (indra/newview/daeexport.cpp, Latif Khalifa and Cinder Biscuits, LGPL
//! 2.1). An item's own rule is the shared
//! `world::inventory::actions::asset_export_allowed`.
//!
//! - A prim we own and created, and no other. A mesh then also needs us as
//!   its uploader (the mesh header's creator), a sculpted prim a sculpt map
//!   we uploaded (the J2C comment's "a=") or an item of ours that lets it be
//!   exported.
//!
//! Stricter than the Legacy Viewer: its canExportNode also
//! exports a megaprim (a prim larger than the region allows) made by one
//! named resident, whoever owns it, and one of ours we no longer own. Linden
//! Lab's policy on third-party viewers (2.b) asks that the user be the
//! creator of every component before an export, so Aurora has no such case.
//! - A texture is written only with an inventory item that lets it be
//!   exported, or our own upload of which we hold an item:
//!   the file takes that item's name. The blank texture is never written.

use crate::world::inventory::Inventory;
use crate::world::inventory::actions::asset_export_allowed;
use aurora_net::inventory::InvItem;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// What the rule reads of a prim (LLSelectNode's mPermissions and the
/// object itself).
#[derive(Debug, Clone, PartialEq)]
pub struct PrimFacts {
    pub creator: Uuid,
    pub owner: Uuid,
    pub owner_mask: u32,
    pub everyone_mask: u32,
    pub group_owned: bool,
    pub shape: Shape,
}

/// The prim's geometry, for the second half of the rule.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Prim,
    /// `uploader`: the sculpt map's J2C comment, once its bytes are read.
    Sculpt {
        map: Uuid,
        uploader: Option<Uuid>,
    },
    /// `creator`: the mesh header's, once the header is read
    /// (LLMeshRepository::getCreatorFromHeader gives null before).
    Mesh {
        creator: Option<Uuid>,
    },
}

/// The facts of the session the rule needs, with the inventory's items of
/// the assets in question gathered in one pass (LLAssetIDMatches over the
/// whole inventory, Trash and Library included): the window reads the rule
/// several times a second, and an inventory holds tens of thousands of
/// items.
#[derive(Clone)]
pub struct Context<'a> {
    pub agent: Uuid,
    /// By asset, by name then id so that the file name taken from the first
    /// one does not change between runs.
    by_asset: HashMap<Uuid, Vec<&'a InvItem>>,
}

impl<'a> Context<'a> {
    /// The context for the textures and sculpt maps `assets`.
    pub fn new(agent: Uuid, inventory: &'a Inventory, assets: &HashSet<Uuid>) -> Self {
        let mut by_asset: HashMap<Uuid, Vec<&InvItem>> = HashMap::new();
        if !assets.is_empty() {
            for item in inventory.items.values().filter(|i| assets.contains(&i.asset_id)) {
                by_asset.entry(item.asset_id).or_default().push(item);
            }
        }
        for items in by_asset.values_mut() {
            items.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        }
        Self { agent, by_asset }
    }

    fn items_of(&self, asset: Uuid) -> &[&'a InvItem] {
        self.by_asset.get(&asset).map_or(&[], Vec::as_slice)
    }

    fn some_item_allows(&self, asset: Uuid) -> bool {
        !asset.is_nil() && self.items_of(asset).iter().any(|i| asset_export_allowed(i, self.agent))
    }

    /// Only look for an upload if it could change the decision. A face
    /// always needs an item for its file name, a sculpt map does not.
    pub fn needs_comment(&self, id: Uuid, sculpt: bool) -> bool {
        !self.agent.is_nil()
            && !id.is_nil()
            && (sculpt || (id != aurora_prim::te::BLANK_TEXTURE && !self.items_of(id).is_empty()))
            && !self.some_item_allows(id)
    }

    /// The mesh header is consulted only after the object itself passes FSExportPermsCheck::canExportNode.
    pub(super) fn needs_mesh_header(&self, p: &PrimFacts) -> bool {
        matches!(p.shape, Shape::Mesh { creator: None }) && object(self, p)
    }
}

fn object(cx: &Context, p: &PrimFacts) -> bool {
    // no megaprim case, unlike canExportNode (the module's note)
    let agent = cx.agent;
    !agent.is_nil() && p.owner == agent && !p.group_owned && p.creator == agent
}

/// Whether the prim may be exported (canExportNode with `dae`: a mesh may
/// go to a Collada file, never to a backup).
pub fn prim(cx: &Context, p: &PrimFacts) -> bool {
    if !object(cx, p) {
        return false;
    }
    let agent = cx.agent;
    match &p.shape {
        Shape::Prim => true,
        Shape::Mesh { creator } => *creator == Some(agent),
        Shape::Sculpt { map, uploader } => *uploader == Some(agent) || cx.some_item_allows(*map),
    }
}

/// The name a texture is written under, when it may be: the first item
/// holding it, its name made safe for a file (getScrubbedFileName, spaces
/// to underscores). `uploader` is the texture's J2C comment, when read.
pub fn texture(cx: &Context, id: Uuid, uploader: Option<Uuid>) -> Option<String> {
    if id.is_nil() || id == aurora_prim::te::BLANK_TEXTURE || cx.agent.is_nil() {
        return None;
    }
    let items = cx.items_of(id);
    let first = items.first()?;
    let allowed = uploader == Some(cx.agent) || cx.some_item_allows(id);
    allowed.then(|| file_stem(&first.name))
}

/// LLDir::getScrubbedFileName, then spaces to underscores: a name every
/// file system takes. An empty result becomes "texture".
pub fn file_stem(name: &str) -> String {
    const ILLEGAL: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
    let stem: String = name
        .trim()
        .chars()
        .map(|c| if ILLEGAL.contains(&c) || c.is_control() { '_' } else { c })
        .map(|c| if c == ' ' { '_' } else { c })
        .collect();
    let stem = stem.trim_matches('.').to_owned();
    if stem.is_empty() { "texture".into() } else { stem }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::inventory::actions::{COPY, FULL, MODIFY, TRANSFER};

    const ME: Uuid = Uuid::from_u128(0xA1);
    const OTHER: Uuid = Uuid::from_u128(0xB2);
    const LIBRARY: Uuid = Uuid::from_u128(0xC3);
    const MAP: Uuid = Uuid::from_u128(0x5C);

    fn facts(creator: Uuid, owner: Uuid, shape: Shape) -> PrimFacts {
        PrimFacts {
            creator,
            owner,
            owner_mask: FULL,
            everyone_mask: 0,
            group_owned: false,
            shape,
        }
    }

    fn cx(inventory: &Inventory) -> Context<'_> {
        let assets = inventory.items.values().map(|i| i.asset_id).collect();
        Context::new(ME, inventory, &assets)
    }

    fn inventory(items: Vec<InvItem>) -> Inventory {
        let mut inv = Inventory {
            owner: ME,
            ..Default::default()
        };
        for item in items {
            inv.items.insert(item.id, item);
        }
        inv
    }

    fn item(
        n: u128,
        name: &str,
        asset: Uuid,
        owner: Uuid,
        creator: Uuid,
        owner_mask: u32,
        everyone_mask: u32,
        group_owned: bool,
    ) -> InvItem {
        InvItem {
            id: Uuid::from_u128(n),
            name: name.into(),
            asset_id: asset,
            owner,
            creator,
            owner_mask,
            everyone_mask,
            group_owned,
            ..Default::default()
        }
    }

    #[test]
    fn only_the_prims_we_own_and_created_are_exported() {
        let inv = inventory(vec![]);
        let c = cx(&inv);
        assert!(prim(&c, &facts(ME, ME, Shape::Prim)), "our own work");
        assert!(!prim(&c, &facts(OTHER, ME, Shape::Prim)), "bought, even full permissions");
        assert!(!prim(&c, &facts(ME, OTHER, Shape::Prim)), "made by us, someone else's now");
        let mut group = facts(ME, ME, Shape::Prim);
        group.group_owned = true;
        assert!(!prim(&c, &group), "deeded to a group");
        for mask in [COPY | TRANSFER, MODIFY | TRANSFER, COPY | MODIFY] {
            let mut p = facts(ME, ME, Shape::Prim);
            p.owner_mask = mask;
            assert!(prim(&c, &p), "our own work, whatever its masks ({mask:x})");
        }
        let nobody = Context {
            agent: Uuid::nil(),
            ..c.clone()
        };
        assert!(!prim(&nobody, &facts(Uuid::nil(), Uuid::nil(), Shape::Prim)), "before the login");
    }

    /// The Legacy Viewer exports a megaprim of the resident who made them,
    /// whoever owns it, and one of ours that someone else owns: Aurora reads
    /// no size and knows no such resident, so the creator of every prim
    /// exported is its user.
    #[test]
    fn no_prim_exports_for_its_size_or_for_who_made_the_megaprims() {
        let megaprim_maker = Uuid::from_u128(0x7ffd02d0_12f4_48b4_9640_695708fd4ae4);
        let inv = inventory(vec![]);
        let c = cx(&inv);
        assert!(!prim(&c, &facts(megaprim_maker, OTHER, Shape::Prim)), "their megaprim, someone's");
        assert!(!prim(&c, &facts(megaprim_maker, ME, Shape::Prim)), "their megaprim, ours now");
        assert!(!prim(&c, &facts(ME, OTHER, Shape::Prim)), "ours, someone else's now");
    }

    #[test]
    fn a_mesh_needs_us_as_its_uploader() {
        let inv = inventory(vec![]);
        let c = cx(&inv);
        assert!(prim(&c, &facts(ME, ME, Shape::Mesh { creator: Some(ME) })));
        assert!(
            !prim(&c, &facts(ME, ME, Shape::Mesh { creator: Some(OTHER) })),
            "someone else's mesh on our prim"
        );
        assert!(!prim(&c, &facts(ME, ME, Shape::Mesh { creator: None })), "header not read yet");
    }

    #[test]
    fn only_a_missing_header_that_could_allow_export_holds_up_the_mesh() {
        let inv = inventory(vec![]);
        let mesh = Shape::Mesh { creator: None };
        let ours = facts(ME, ME, mesh.clone());
        let sl = cx(&inv);
        assert!(sl.needs_mesh_header(&ours));
        assert!(!sl.needs_mesh_header(&facts(ME, OTHER, mesh.clone())));
        assert!(!sl.needs_mesh_header(&facts(OTHER, ME, mesh)));
        assert!(!sl.needs_mesh_header(&facts(
            ME,
            ME,
            Shape::Mesh {
                creator: Some(Uuid::nil())
            }
        )));
    }

    #[test]
    fn only_read_the_uploader_when_it_can_change_the_export_decision() {
        let sculpt = |uploader| facts(ME, ME, Shape::Sculpt { map: MAP, uploader });
        for creator in [None, Some(ME), Some(OTHER)] {
            let items = creator.into_iter().map(|id| item(1, "Map", MAP, ME, id, FULL, 0, false));
            let inv = inventory(items.collect());
            let c = cx(&inv);
            let face_changes = texture(&c, MAP, None) != texture(&c, MAP, Some(ME));
            let sculpt_changes = prim(&c, &sculpt(None)) != prim(&c, &sculpt(Some(ME)));
            assert_eq!(c.needs_comment(MAP, false), face_changes, "face {creator:?}");
            assert_eq!(c.needs_comment(MAP, true), sculpt_changes, "sculpt {creator:?}");
        }
    }

    #[test]
    fn a_sculpted_prim_needs_its_map_uploaded_by_us_or_an_item_that_allows_it() {
        let sculpt = |uploader| facts(ME, ME, Shape::Sculpt { map: MAP, uploader });
        let empty = inventory(vec![]);
        assert!(prim(&cx(&empty), &sculpt(Some(ME))), "the map's comment names us");
        assert!(!prim(&cx(&empty), &sculpt(Some(OTHER))));
        assert!(!prim(&cx(&empty), &sculpt(None)), "no comment, no item");

        // (what, item holding the map, exported)
        let cases = [
            ("its own upload, full permissions", item(1, "a", MAP, ME, ME, FULL, 0, false), true),
            (
                "its own upload, no copy",
                item(1, "a", MAP, ME, ME, MODIFY | TRANSFER, 0, false),
                true,
            ),
            (
                "its own upload, no transfer",
                item(1, "a", MAP, ME, ME, COPY | MODIFY, 0, false),
                true,
            ),
            (
                "its own upload, no modify",
                item(1, "a", MAP, ME, ME, COPY | TRANSFER, 0, false),
                true,
            ),
            ("bought, full permissions", item(1, "a", MAP, ME, OTHER, FULL, 0, false), false),
            ("group owned", item(1, "a", MAP, ME, OTHER, FULL, 0, true), false),
            ("someone else's", item(1, "a", MAP, OTHER, OTHER, FULL, 0, false), false),
            ("a Library item", item(1, "a", MAP, LIBRARY, LIBRARY, FULL, COPY, false), false),
        ];
        for (what, it, allowed) in cases {
            let inv = inventory(vec![it]);
            assert_eq!(prim(&cx(&inv), &sculpt(None)), allowed, "{what}");
        }
    }

    #[test]
    fn a_texture_takes_the_name_of_an_item_that_allows_it() {
        let tex = Uuid::from_u128(0x7E);
        // (what, item, exported)
        let cases = [
            (
                "its own upload, full permissions",
                item(1, "My wood", tex, ME, ME, FULL, 0, false),
                true,
            ),
            (
                "its own upload, no copy",
                item(1, "My wood", tex, ME, ME, MODIFY | TRANSFER, 0, false),
                true,
            ),
            (
                "its own upload, no transfer",
                item(1, "My wood", tex, ME, ME, COPY | MODIFY, 0, false),
                true,
            ),
            (
                "its own upload, no modify",
                item(1, "My wood", tex, ME, ME, COPY | TRANSFER, 0, false),
                true,
            ),
            (
                "bought, full permissions",
                item(1, "My wood", tex, ME, OTHER, FULL, 0, false),
                false,
            ),
            ("group owned", item(1, "My wood", tex, ME, OTHER, FULL, 0, true), false),
            ("someone else's", item(1, "My wood", tex, OTHER, OTHER, FULL, 0, false), false),
            (
                "a Library item",
                item(1, "My wood", tex, LIBRARY, LIBRARY, FULL, COPY, false),
                false,
            ),
        ];
        for (what, it, allowed) in cases {
            let inv = inventory(vec![it]);
            let name = texture(&cx(&inv), tex, None);
            assert_eq!(name.as_deref(), allowed.then_some("My_wood"), "{what}");
        }
    }

    #[test]
    fn our_upload_comment_needs_an_item_for_the_file_name() {
        let tex = Uuid::from_u128(0x7E);
        let bought = inventory(vec![item(1, "Wood", tex, ME, OTHER, FULL, 0, false)]);
        assert_eq!(texture(&cx(&bought), tex, Some(ME)).as_deref(), Some("Wood"), "comment names us");
        let empty = inventory(vec![]);
        assert_eq!(texture(&cx(&empty), tex, Some(ME)), None, "no item: no name, as the Legacy Viewer");
        let blank = inventory(vec![item(1, "Blank", aurora_prim::te::BLANK_TEXTURE, ME, ME, FULL, 0, false)]);
        assert_eq!(
            texture(&cx(&blank), aurora_prim::te::BLANK_TEXTURE, Some(ME)),
            None,
            "never the blank texture"
        );
    }

    #[test]
    fn the_first_item_by_name_gives_the_file_name() {
        let tex = Uuid::from_u128(0x7E);
        let inv = inventory(vec![
            item(2, "zebra", tex, ME, OTHER, FULL, 0, false),
            item(1, "apple", tex, ME, ME, FULL, 0, false),
        ]);
        assert_eq!(texture(&cx(&inv), tex, None).as_deref(), Some("apple"));
    }

    #[test]
    fn file_stems_are_safe_on_every_system() {
        assert_eq!(file_stem("Old wood: dark/light"), "Old_wood__dark_light");
        assert_eq!(file_stem("  ..  "), "texture");
        assert_eq!(file_stem("a\u{7}b"), "a_b");
        assert_eq!(file_stem("..hidden."), "hidden");
    }
}
