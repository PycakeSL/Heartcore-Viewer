// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/ao.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2011, Zi Ree @ Second Life
//     originally LGPL 2.1 only
//   newview/aoengine.cpp, newview/aoengine.h, newview/aoset.cpp
//     Copyright (C) 2011, Zi Ree @ Second Life
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! One startup copy, as links of our own, of the AO another viewer left:
//! Aurora's, else the Legacy Viewer's. An existing `Heartcore AO`, even an
//! empty one, is always authoritative.
use super::inventory::{self, Catalog, Source};
use crate::world::{World, inventory::Inventory};
use aurora_net::inventory::operations::Mutation;
use uuid::Uuid;

#[derive(Default)]
pub struct Bootstrap {
    source: Catalog,
    /// Aurora left no AO: the Legacy Viewer's is looked at.
    no_aurora: bool,
    finished: bool,
}

impl Bootstrap {
    /// Cached folders can be ready before the login seed has supplied these
    /// services. Match Session's EditInventory preconditions before consuming
    /// the single startup attempt; no request has been sent while waiting.
    pub fn writable(world: &World) -> bool {
        world.inventory_writable()
    }

    pub fn loading(&self) -> bool {
        !self.finished && (self.source.loading || !self.source.missing.is_empty() || !self.source.sets.is_empty())
    }

    pub fn missing(&self) -> &[Uuid] {
        &self.source.missing
    }

    pub fn poll(
        &mut self,
        inv: &mut Inventory,
        native: &Catalog,
        selected: Uuid,
        writable: bool,
    ) -> Option<Result<(Mutation, Option<Uuid>), String>> {
        if self.finished || native.loading || native.failed {
            return None;
        }
        if native.root.is_some() {
            self.source = Catalog::default();
            self.finished = true;
            return None;
        }
        loop {
            let source = if self.no_aurora { Source::Legacy } else { Source::Aurora };
            self.source.refresh_source(inv, source);
            if self.source.failed {
                self.finished = true;
                return Some(Err(aurora_i18n::tr!("ao-fetch-failed").into()));
            }
            if self.source.loading || !self.source.missing.is_empty() {
                return None;
            }
            if !self.source.sets.is_empty() {
                break;
            }
            if self.no_aurora {
                self.finished = true;
                return None;
            }
            self.no_aurora = true;
        }
        if !writable {
            return None;
        }
        // The independent bridge factory owns startup creation of #Heartcore.
        // Wait for its inventory acknowledgement instead of racing a second
        // parent creation. No bridge attachment or motor is required here.
        inventory::child(inv, inv.root, crate::world::bridge::FOLDER)?;
        self.finished = true;
        Some(inventory::reconstruct(inv, &self.source, selected))
    }
}

#[cfg(test)]
mod tests;
