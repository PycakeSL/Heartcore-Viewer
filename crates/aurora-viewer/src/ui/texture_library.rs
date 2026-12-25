//! The previews of textures and materials (the inventory's and the pickers'),
//! their material editor and their exports.

pub(crate) mod catalogue;
mod material_editor;
pub(crate) use material_editor::{map_allowed, map_source};
pub(crate) mod previews;
pub(crate) mod texture_view;
mod windows;
pub(crate) use windows::window_id as preview_window_id;
#[cfg(test)]
mod size_tests;
#[cfg(test)]
mod tests;

use super::{
    inventory::InvDrag,
    widgets::{self, Floater},
};
use crate::{
    scene::Scene,
    theme::Palette,
    world::{World, inventory::actions as rules},
};
use aurora_net::inventory::operations::{Mutation, Operation};
use egui::{RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Saved local map IDs resolve through this viewer's persistent local registry.
pub(crate) fn material_has_local_maps(material: &aurora_assets::PbrMaterial, world: &World) -> bool {
    crate::imports::maps::ids(material)
        .into_iter()
        .flatten()
        .any(|id| world.local_assets.contains_key(&id))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub texture_preview_size: Option<[f32; 2]>,
    pub material_preview_size: Option<[f32; 2]>,
    pub texture_display: texture_view::Display,
}
impl Preferences {
    fn preview_size(&self, material: bool) -> Option<Vec2> {
        let size = if material {
            self.material_preview_size
        } else {
            self.texture_preview_size
        }?;
        size.iter().all(|v| v.is_finite() && *v > 0.0).then(|| Vec2::from(size))
    }
    fn record_preview_size(&mut self, material: bool, size: Vec2) {
        let target = if material {
            &mut self.material_preview_size
        } else {
            &mut self.texture_preview_size
        };
        *target = Some(size.into());
    }
}
pub enum Action {
    Change(Mutation),
    SaveMaterial {
        item: Uuid,
        material: aurora_assets::PbrMaterial,
        name: Option<String>,
    },
    RefreshTexture(Uuid),
    ExportTexture {
        item: Uuid,
        png: bool,
    },
    ExportResult(String),
    Profile(Uuid),
    Discard(Uuid),
    MaterialMapFile {
        item: Uuid,
        slot: usize,
    },
}
#[derive(Default)]
pub struct LibraryUi {
    export_folder: Option<crossbeam_channel::Receiver<Option<std::path::PathBuf>>>,
    export_items: Vec<(Uuid, bool)>,
    export_queue: std::collections::VecDeque<(Uuid, std::path::PathBuf, bool)>,
    export_jobs: Vec<windows::BatchExport>,
    export_error: Option<String>,
    windows: Vec<windows::PreviewWindow>,
    focus_preview: Option<Uuid>,
    previews: previews::Previews,
    agent: Uuid,
    pub pending: Option<Uuid>,
    pub pending_refresh: Vec<Uuid>,
    pub message: String,
    pub wanted_images: HashSet<Uuid>,
    map_uploads: HashMap<Uuid, (Uuid, usize)>,
}
impl LibraryUi {
    pub fn demo(&mut self, agent: Uuid) {
        self.reset();
        self.agent = agent;
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn mutation_result(&mut self, request: Uuid, result: &Result<aurora_net::inventory::operations::Reply, String>) -> bool {
        if self.pending != Some(request) {
            return false;
        }
        self.pending = None;
        self.message = result.as_ref().err().cloned().unwrap_or_default();
        true
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        world: &mut World,
        scene: &mut Scene,
        images: &HashMap<Uuid, egui::TextureHandle>,
        prefs: &mut Preferences,
    ) -> Vec<Action> {
        self.previews.poll();
        if self.agent != world.agent_id {
            self.reset();
            self.agent = world.agent_id;
        }
        let mut actions = Vec::new();
        self.show_previews(ctx, p, world, scene, images, prefs, &mut actions);
        actions
    }
}
