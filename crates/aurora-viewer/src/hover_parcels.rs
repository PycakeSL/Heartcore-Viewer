// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llviewerparcelmgr.cpp, newview/llviewerparcelmgr.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The parcel at a point of the world that is not the agent's own, asked per
//! 4 m cell and kept: the land under a resident whose menu opens
//! (`app/land_moderation.rs`), the ground under the land brush
//! (`build/land.rs`).
//!
//! Port of LLViewerParcelMgr::setHoverParcel
//! (indra/newview/llviewerparcelmgr.cpp), originally LGPL 2.1.

use aurora_net::{ParcelInfo, RegionHandle};
use glam::{DVec3, Vec3};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The parcel grid step (PARCEL_GRID_STEP_METERS).
const CELL: f32 = 4.0;

/// The parcels asked about, and the request of the one at a point (LLViewerParcelMgr::setHoverParcel: one ParcelPropertiesRequest
/// for the 4 m cell, with HOVERED_PARCEL_SEQ_ID, only when the pointer
/// leaves the last parcel known).
#[derive(Default)]
pub struct HoverParcels {
    parcels: Vec<(RegionHandle, Arc<ParcelInfo>)>,
    asked: ParcelCellAsk,
}

/// Parcels kept: those under the pointer lately.
const KEPT_PARCELS: usize = 16;
/// A cell asked again after this long without an answer.
pub(crate) const PARCEL_RETRY: Duration = Duration::from_secs(5);

/// The 4 m parcel cell last asked about under the pointer, and when: the
/// request side of LLViewerParcelMgr::setHoverParcel
/// (indra/newview/llviewerparcelmgr.cpp), shared by the residents' menus and
/// the land brush. A cell is asked once, then again after `PARCEL_RETRY`
/// without an answer.
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct ParcelCellAsk(Option<(RegionHandle, u32, u32, Instant)>);

impl ParcelCellAsk {
    /// The ParcelPropertiesRequest (HOVERED_PARCEL_SEQ_ID) for the cell
    /// holding `local` of region `handle`, unless that cell was just asked.
    /// The caller checks first that the parcel is not already known.
    pub(crate) fn request(&mut self, handle: RegionHandle, local: Vec3, now: Instant) -> Option<aurora_net::build::BuildCmd> {
        let (cx, cy) = ((local.x / CELL).max(0.0) as u32, (local.y / CELL).max(0.0) as u32);
        if self
            .0
            .is_some_and(|(h, x, y, at)| h == handle && x == cx && y == cy && now.duration_since(at) < PARCEL_RETRY)
        {
            return None;
        }
        self.0 = Some((handle, cx, cy, now));
        // a rectangle around the point: the parcel sent back holds it
        let (west, south) = (cx as f32 * CELL, cy as f32 * CELL);
        Some(aurora_net::build::BuildCmd::ParcelRequest {
            handle,
            sequence: aurora_net::land::HOVERED_PARCEL_SEQ_ID,
            snap: false,
            west,
            south,
            east: west + CELL,
            north: south + CELL,
        })
    }

    /// An answer came: the next cell is asked at once.
    pub(crate) fn answered(&mut self) {
        self.0 = None;
    }
}

impl HoverParcels {
    /// The known parcel holding `local` of region `handle`.
    pub fn at(&self, handle: RegionHandle, local: Vec3, origin: (u32, u32)) -> Option<&Arc<ParcelInfo>> {
        let pos = DVec3::new(
            f64::from(origin.0) + f64::from(local.x),
            f64::from(origin.1) + f64::from(local.y),
            0.0,
        );
        self.parcels
            .iter()
            .rev()
            .find(|(h, p)| *h == handle && crate::world::landmarks::in_parcel(&p.bitmap, origin, pos))
            .map(|(_, p)| p)
    }

    /// The request for the parcel at `local`, when it is not known and its
    /// cell was not just asked.
    pub fn request(&mut self, handle: RegionHandle, local: Vec3, origin: (u32, u32), now: Instant) -> Option<aurora_net::NetCommand> {
        if self.at(handle, local, origin).is_some() {
            return None;
        }
        self.asked.request(handle, local, now).map(aurora_net::NetCommand::Build)
    }

    /// ParcelProperties of the hovered parcel (LLViewerParcelMgr::
    /// processParcelProperties, HOVERED_PARCEL_SEQ_ID).
    pub fn on_parcel(&mut self, handle: RegionHandle, parcel: Arc<ParcelInfo>) {
        self.parcels.retain(|(h, p)| !(*h == handle && p.local_id == parcel.local_id));
        self.parcels.push((handle, parcel));
        if self.parcels.len() > KEPT_PARCELS {
            self.parcels.remove(0);
        }
        self.asked.answered();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// setHoverParcel: one request per cell until the parcel answers, none
    /// once the point lies on a parcel known.
    #[test]
    fn the_hovered_parcel_is_asked_once_and_kept() {
        let mut parcels = HoverParcels::default();
        let (handle, origin) = (7, (256_000, 256_000));
        let now = Instant::now();
        let at = Vec3::new(10.0, 10.0, 22.0);
        let Some(aurora_net::NetCommand::Build(aurora_net::build::BuildCmd::ParcelRequest {
            sequence,
            snap,
            west,
            south,
            east,
            north,
            ..
        })) = parcels.request(handle, at, origin, now)
        else {
            panic!("a ParcelPropertiesRequest");
        };
        assert_eq!(sequence, aurora_net::land::HOVERED_PARCEL_SEQ_ID);
        assert!(!snap);
        assert_eq!((west, south, east, north), (8.0, 8.0, 12.0, 12.0));
        assert!(parcels.request(handle, at, origin, now).is_none(), "not twice");
        // a parcel of the 16 first cells of the region's first row of cells
        let mut bitmap = vec![0u8; 64 * 64 / 8];
        for x in 0..16 {
            for y in 0..16 {
                let i = y * 64 + x;
                bitmap[i / 8] |= 1 << (i % 8);
            }
        }
        parcels.on_parcel(
            handle,
            Arc::new(ParcelInfo {
                local_id: 3,
                bitmap,
                ..Default::default()
            }),
        );
        assert_eq!(parcels.at(handle, at, origin).map(|p| p.local_id), Some(3));
        assert!(parcels.request(handle, Vec3::new(60.0, 40.0, 0.0), origin, now).is_none());
        assert!(
            parcels.request(handle, Vec3::new(70.0, 40.0, 0.0), origin, now).is_some(),
            "another parcel"
        );
    }
}
