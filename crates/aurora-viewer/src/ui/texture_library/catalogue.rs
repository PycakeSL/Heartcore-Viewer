// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llinventoryicon.cpp, newview/llinventoryicon.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! What a texture or material of the inventory shows and applies.

use crate::world::inventory::{Inventory, actions};
use aurora_net::inventory::InvItem;
use uuid::Uuid;

pub const BLANK_MATERIAL: Uuid = Uuid::from_u128(0x968cbad0_4dad_d64e_71b5_72bf13ad051a);

/// Surface resources only: object cargo must reach the inventory rez path.
pub fn resource(inv: &Inventory, id: Uuid) -> Option<&InvItem> {
    let original = actions::original(inv, id)?;
    inv.items.get(&original).filter(|item| matches!(item.asset_type, 0 | 57))
}
pub fn asset(item: &InvItem) -> Uuid {
    if item.asset_type == 57 && item.asset_id.is_nil() {
        BLANK_MATERIAL
    } else {
        item.asset_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_surfaces_are_resources_and_a_blank_material_has_its_asset() {
        let mut inv = Inventory::default();
        let item = |id: u128, kind: i32, asset: Uuid| InvItem {
            id: Uuid::from_u128(id),
            asset_id: asset,
            asset_type: kind,
            ..Default::default()
        };
        let texture = Uuid::from_u128(100);
        inv.add_items(vec![
            item(1, 0, texture),
            item(2, 57, Uuid::nil()),
            item(3, 6, Uuid::from_u128(101)),
            item(4, 24, Uuid::from_u128(1)),
        ]);
        let shown = |id: u128| resource(&inv, Uuid::from_u128(id)).map(asset);
        assert_eq!(shown(1), Some(texture));
        assert_eq!(shown(2), Some(BLANK_MATERIAL));
        assert_eq!(shown(3), None, "an object is rezzed, never applied");
        assert_eq!(shown(4), Some(texture), "a link stands for its original");
    }
}
