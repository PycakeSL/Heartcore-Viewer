//! The parcels of the offline demo's land beside the agent's own: the
//! simulator answers the parcel at a point (`hover_parcels.rs`) with one of
//! two, the plaza, the 128 m square in the middle, and a garden for sale
//! around it.

use super::DEMO_LOUP;
use aurora_net::{ParcelInfo, parcel_flags as pf};
use glam::Vec3;
use std::sync::Arc;

/// The garden around the plaza: the region but the plaza's square.
const GARDEN: i32 = 2;

/// The plaza's cells (x and y 64..192 m, the demo's agent parcel).
fn in_plaza(x: usize, y: usize) -> bool {
    (16..48).contains(&x) && (16..48).contains(&y)
}

/// ParcelProperties of the parcel holding the cell at (west, south): the
/// plaza (`plaza`, the agent's parcel of the demo) or the garden around
/// it, on sale by Loup, where flying is forbidden, only the group's
/// scripts run and damage is on.
pub fn parcel_at(west: f32, south: f32, plaza: Option<Arc<ParcelInfo>>) -> Option<Arc<ParcelInfo>> {
    if in_plaza((west / 4.0) as usize, (south / 4.0) as usize) {
        return plaza;
    }
    let mut bitmap = vec![0u8; 64 * 64 / 8];
    for y in 0..64usize {
        for x in 0..64usize {
            if !in_plaza(x, y) {
                let i = y * 64 + x;
                bitmap[i / 8] |= 1 << (i % 8);
            }
        }
    }
    Some(Arc::new(ParcelInfo {
        local_id: GARDEN,
        sequence_id: aurora_net::land::HOVERED_PARCEL_SEQ_ID,
        request_result: aurora_net::land::PARCEL_RESULT_SUCCESS,
        name: aurora_i18n::tr!("demo-parcel-garden").into(),
        desc: aurora_i18n::tr!("demo-parcel-garden-desc").into(),
        owner_id: DEMO_LOUP,
        area: 49152,
        aabb_min: Vec3::ZERO,
        aabb_max: Vec3::new(256.0, 256.0, 0.0),
        bitmap,
        flags: pf::CREATE_OBJECTS | pf::ALLOW_TERRAFORM | pf::ALLOW_DAMAGE | pf::ALLOW_GROUP_SCRIPTS | pf::FOR_SALE,
        sale_price: 12000,
        ..Default::default()
    }))
}
