// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloaterplacedetails.cpp, newview/fsfloaterplacedetails.h
//     Copyright (c) 2012 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
//   newview/llfloatersidepanelcontainer.cpp,
//   newview/llfloatersidepanelcontainer.h, newview/llpanellandmarks.cpp,
//   newview/llpanelplaces.cpp, newview/llpanelplaces.h,
//   newview/llpanelteleporthistory.cpp, newview/llplacesinventorypanel.cpp,
//   newview/llplacesinventorypanel.h, newview/llslurl.cpp, newview/llslurl.h,
//   newview/llteleporthistorystorage.cpp, newview/llteleporthistorystorage.h
//     Copyright (C) 2010-2011, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Ansariel Hiller (FS:Ansariel, clearing teleport history,
//     Teleport/Map/Profile buttons and empty folders hidden by filter), Beq
//     Janus (FS:Beq, teleport history time zone) and Kitty Barnett (RLVa:KB,
//     @showloc hidden region)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Places" window, as Firestorm shows it by default (LLFloaterSidePanelContainer
//! "places" with LLPanelPlaces).
//! Port of LLPanelPlaces, LLLandmarksPanel / LLFavoritesPanel and
//! LLTeleportHistoryPanel (indra/newview/llpanelplaces.cpp,
//! llpanellandmarks.cpp, llpanelteleporthistory.cpp, floater_places.xml,
//! panel_places.xml, panel_landmarks.xml, panel_favorites.xml,
//! panel_teleport_history.xml and their menus, originally LGPL 2.1):
//! a filter, the ⚙ / sort / + / trash buttons, three tabs (Favorites: the
//! Favorites folder, Landmarks: the Landmarks folder tree, Teleport
//! history: the saved teleport history in day sections), and at the bottom
//! Teleport / Map / Profile (FIRE-31033). The profile of a place link,
//! a history entry or a landmark replaces the tabs, with a back arrow
//! (`place_details.rs` draws it). Double-click teleports, after the
//! TeleportFromLandmark / TeleportToHistoryEntry confirmations.
//!
//! Aurora's own look of the window (the default) is `places/aurora.rs`, on
//! the data of `places/model.rs`.

pub mod aurora;
pub(crate) mod drag;
pub mod model;

use super::place_details::{self, Ctx};
use super::widgets::{self, Floater};
use crate::settings::HistoryZone;
use crate::theme::Palette;
use crate::world::World;
use crate::world::inventory::{FetchState, Inventory};
use crate::world::place_details::Source;
use crate::world::tphistory::{self, HistoryItem};
use egui::{RichText, Sense, Vec2};
use glam::DVec3;
use std::collections::HashSet;
use uuid::Uuid;

pub const TAB_FAVORITES: usize = 0;
pub const TAB_LANDMARKS: usize = 1;
pub const TAB_HISTORY: usize = 2;

pub(crate) const FOLDER_LANDMARKS: i32 = 3;
/// AURORA_DEMO_PLACES and the like: a tab by its name or index (the former
/// French names are still accepted).
pub fn tab_from_name(name: &str) -> Option<usize> {
    match name.trim().to_lowercase().as_str() {
        "favorites" | "favoris" | "0" => Some(TAB_FAVORITES),
        "landmarks" | "reperes" | "repères" | "1" => Some(TAB_LANDMARKS),
        // history-big: same tab, a large demo history (#2955)
        "history" | "historique" | "history-big" | "2" => Some(TAB_HISTORY),
        _ => None,
    }
}

/// A confirmation in progress (notifications.xml).
enum Confirm {
    /// TeleportFromLandmark.
    Landmark { asset: Uuid, name: String },
    /// TeleportToHistoryEntry.
    History { global: DVec3, title: String },
    /// ConfirmClearTeleportHistory.
    Clear,
}

pub enum PlacesAction {
    /// A place link or a history entry from its profile (no confirmation),
    /// or a confirmed history entry (LLTeleportHistoryStorage::goToItem).
    Teleport(DVec3),
    /// A confirmed landmark (teleport_via_landmark).
    TeleportLandmark(Uuid),
    ShowOnMap(DVec3),
    /// Show a profile (LLPanelPlaces::onOpen with its key).
    OpenProfile(Source),
    /// The back arrow.
    CloseProfile,
    RemoveHistory(usize),
    /// Confirmed "Clear teleport history".
    ClearHistory,
    /// "Do not show again" ticked in an accepted teleport confirmation.
    StopConfirmingTeleports,
    /// "Add landmark" (LLLandmarksPanel::onAddAction "add_landmark"): the
    /// Create Landmark window, saving in the selected folder if any.
    CreateLandmark(Option<Uuid>),
    /// An inventory change (a star, a folder, notes, a name,
    /// a deletion), sent as the inventory window sends its own.
    Edit(aurora_net::inventory::operations::Mutation),
    /// A favourite was starred: its row is marked as just added.
    ExpectFavorite,
    /// A favourite dropped before the one at that rank of the bar.
    MoveFavorite(Uuid, usize),
    /// "Edit" of a landmark's profile: the Edit Landmark window.
    EditLandmark(Uuid),
    /// "Place profile": the whole profile, in place of the lists.
    ShowProfile(Source),
    /// The order of Aurora's lists.
    Sort(model::PlacesSort),
    /// The history's time zone (FSTPHistoryTZ).
    HistoryZone(HistoryZone),
    ImportLegacyHistory,
    ChooseLegacyHistoryFolder,
}

/// The Favorites or Landmarks folder of our inventory.
pub(crate) fn system_folder(inv: &Inventory, kind: i32) -> Option<Uuid> {
    inv.folders
        .values()
        .find(|f| !f.library && f.info.type_default == kind)
        .map(|f| f.info.id)
}

/// The history in its sections (LLTeleportHistoryPanel::refresh): newest
/// first, filtered by title; empty sections are left out. `offset`: the
/// zone's, `history_offset`.
pub fn history_sections(items: &[HistoryItem], filter: &str, now: f64, offset: f64) -> Vec<(usize, Vec<usize>)> {
    let mut out: Vec<(usize, Vec<usize>)> = Vec::new();
    let section_for = tphistory::history_section_lookup(now, offset);
    for (i, it) in items.iter().enumerate().rev() {
        if !tphistory::history_matches(&it.title, filter) {
            continue;
        }
        let s = section_for(it.date);
        match out.last_mut() {
            Some((last, v)) if *last == s => v.push(i),
            _ => out.push((s, vec![i])),
        }
    }
    out
}

/// The region of a SLURL for a global position: the map's, else the region
/// part of a history title ("Parcel, Region"). Under @showloc a connected
/// region is "(Hidden region)" in it (`slurl::make`), as
/// LLTeleportHistoryPanel::onCopySLURL copies LLSLURL::getSLURLString
/// (llpanelteleporthistory.cpp, llslurl.cpp) with no RLVa test of its own.
fn slurl_at(world: &World, global: DVec3, title: &str) -> Option<String> {
    let region = world
        .map
        .sim_at_global(global.x, global.y)
        .map(|(_, s)| s.name.clone())
        .or_else(|| title.rsplit(", ").next().map(str::to_owned))
        .filter(|r| !r.is_empty())?;
    let (x, y) = world.map.local_xy(global.x, global.y);
    let pos = glam::Vec3::new(x as f32, y as f32, global.z as f32);
    Some(crate::slurl::make(&region, pos))
}

fn now_secs() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Seconds to add to UTC for the history's zone at `now`, as
/// LLStringOps::getPacificTimeOffset and getLocalTimeOffset give it (the
/// offset of the moment, for every entry).
pub(crate) fn history_offset(zone: HistoryZone, now: f64) -> f64 {
    use crate::settings::ClockZone;
    let clock = match zone {
        HistoryZone::Utc => return 0.0,
        HistoryZone::Slt => ClockZone::Slt,
        HistoryZone::Local => ClockZone::Local,
    };
    super::bars::clock::offset(clock, now as i64) as f64
}

/// menu_teleport_history_gear.xml's "Select Timezone..." (FS:Beq): UTC,
/// SLT or local time for the days and hours of the history.
fn history_zone_menu(ui: &mut egui::Ui, p: &Palette, zone: HistoryZone, actions: &mut Vec<PlacesAction>) {
    super::menu::submenu(ui, p, "clock-filled", aurora_i18n::tr!("ui-places-history-time-zone"), true, |ui| {
        for (choice, label) in [
            (HistoryZone::Utc, aurora_i18n::tr!("ui-places-history-zone-utc")),
            (HistoryZone::Slt, aurora_i18n::tr!("ui-options-clock-zone-slt")),
            (HistoryZone::Local, aurora_i18n::tr!("ui-options-clock-zone-local")),
        ] {
            if super::menu::check(ui, p, "clock-filled", label, zone == choice, true) && zone != choice {
                actions.push(PlacesAction::HistoryZone(choice));
            }
        }
    });
}

fn legacy_history_menu(ui: &mut egui::Ui, p: &Palette, world: &World, demo_import_menu: bool, actions: &mut Vec<PlacesAction>) {
    if !demo_import_menu && world.login.is_none() {
        return;
    }
    super::menu::separator(ui, p);
    if super::menu::item(ui, p, "file-import", aurora_i18n::tr!("ui-places-legacy-history-import")) {
        actions.push(PlacesAction::ImportLegacyHistory);
    }
    if super::menu::item(ui, p, "folder-open-filled", aurora_i18n::tr!("ui-places-legacy-history-folder")) {
        actions.push(PlacesAction::ChooseLegacyHistoryFolder);
    }
}

#[derive(Default)]
pub struct PlacesUi {
    pub tab: usize,
    filter: String,
    confirm: Option<Confirm>,
    /// The box "Do not show again" of the teleport confirmation on screen.
    dont_ask: bool,
    /// Landmark assets to load / resolve (the app calls Landmarks::resolve).
    pub want_landmarks: HashSet<Uuid>,
    /// Inventory folders to fetch.
    pub want_folders: HashSet<Uuid>,
    /// Map cells (region grid x, y) whose region names Aurora's rows wait for.
    pub want_cells: Vec<(i64, i64)>,
    /// Parcel snapshots of Aurora's rows on screen without a thumbnail
    /// (spot, global point, region id or nil), for `World::place_snapshots`.
    pub want_snapshots: Vec<(crate::world::place_snapshots::Spot, glam::DVec3, Uuid)>,
    /// Aurora's look.
    pub aurora: aurora::AuroraState,
    /// Inventory changes asked from a menu, sent with the window's actions.
    pending_edits: Vec<aurora_net::inventory::operations::Mutation>,
    raise: bool,
    /// The history's time zone, `Settings::tp_history_zone`, set by the app
    /// before each frame.
    pub history_zone: HistoryZone,
    /// AURORA_DEMO_PLACES=…:utc / :local: that zone for the run, until one
    /// is chosen in the menu (not saved).
    pub demo_zone: Option<HistoryZone>,
    /// In the offline demo, show the import menu without looking for real histories.
    pub demo_import_menu: bool,
}

impl PlacesUi {
    pub fn history_reordered(&mut self) {
        self.aurora.history_reordered();
    }

    /// The session ended: a question left open ends with it.
    pub fn forget_question(&mut self) {
        self.confirm = None;
        self.dont_ask = false;
    }

    /// "open_landmark_tab" / "open_teleport_history_tab": the lists on a tab.
    pub fn open_tab(&mut self, tab: usize) {
        self.tab = tab.min(TAB_HISTORY);
        self.aurora.open_tab(self.tab);
        self.raise = true;
    }

    /// The window, when open, shows the teleport history.
    pub fn history_shown(&self) -> bool {
        self.aurora.source == aurora::Source::History
    }

    /// Bring the window to the front (a profile was opened).
    pub fn raise(&mut self) {
        self.raise = true;
    }

    /// A place profile opened from outside the lists (a notecard's landmark,
    /// the inventory, the map): the window comes to the front and Aurora's
    /// shows that profile (LLFloaterSidePanelContainer::showPanel "places",
    /// indra/newview/fsfloaterplacedetails.cpp).
    pub fn show_profile(&mut self) {
        self.raise();
        self.aurora.opened = true;
    }

    /// TeleportFromLandmark asked by AURORA_DEMO_TP_CONFIRM=landmark.
    pub fn confirm_landmark(&mut self, asset: Uuid, name: String) {
        self.confirm = Some(Confirm::Landmark { asset, name });
    }

    /// `confirm_teleports`: `Settings::confirm_teleports`, off once the box
    /// "Do not show again" of a teleport confirmation was ticked.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        c: &mut Ctx,
        open: &mut bool,
        confirm_teleports: bool,
        env: &aurora::Env,
    ) -> Vec<PlacesAction> {
        let mut actions = Vec::new();
        self.show_confirm(ctx, c.p, confirm_teleports, &mut actions);
        if !*open {
            self.aurora.pending_click = None;
            return actions;
        }
        if std::mem::take(&mut self.raise) {
            widgets::expand_floater(ctx, "places");
        }
        let screen = ctx.content_rect();
        // floater_places.xml: 333 x 588 (200 x 200 at least)
        let size = Vec2::new(400.0, 588.0);
        let pos = screen.center() - size * 0.5 + Vec2::new(120.0, 0.0);
        let mut floater = Floater::new("places", aurora_i18n::tr!("common-places"), pos, size);
        // the mockup's panes reach the window's edges
        floater.flush_body = true;
        floater.min_size = Vec2::new(320.0, 360.0);
        floater.show(ctx, c.p, open, |ui| {
            let body = egui::Rect::from_min_max(ui.cursor().min, ui.max_rect().max);
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(body)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            child.set_clip_rect(body.intersect(ui.clip_rect()));
            self.aurora_body(&mut child, c, env, &mut actions);
            ui.allocate_rect(body, Sense::hover());
        });
        actions
    }

    /// The folder and all below it are read.
    fn want_fetch(&mut self, inv: &Inventory, folder: Uuid, depth: usize) {
        let Some(f) = inv.folders.get(&folder) else {
            return;
        };
        if matches!(f.state, FetchState::Unknown | FetchState::Failed) {
            self.want_folders.insert(folder);
        }
        if depth < 32 {
            for c in &f.children {
                self.want_fetch(inv, *c, depth + 1);
            }
        }
    }

    fn show_confirm(&mut self, ctx: &egui::Context, p: &Palette, confirm_teleports: bool, actions: &mut Vec<PlacesAction>) {
        let Some(confirm) = &self.confirm else {
            return;
        };
        // the question of a teleport (with its "Do not show again" box)
        let teleport = match confirm {
            Confirm::Landmark { name, .. } => Some(aurora_i18n::tr!(
                "ui-places-do-you-really-want-to-teleport-to",
                name = name.to_string()
            )),
            Confirm::History { title, .. } => Some(aurora_i18n::tr!("ui-places-teleport-to", title = title.to_string())),
            Confirm::Clear => None,
        };
        let answer = match teleport {
            // turned off: the teleport starts without a question
            Some(_) if !confirm_teleports => Some(true),
            Some(text) => super::context::teleport_confirm(ctx, p, "places_confirm", &text, &mut self.dont_ask),
            None => {
                let mut answer = None;
                let modal = crate::ui::widgets::Modal::new(egui::Id::unique("places_confirm")).show(ctx, |ui| {
                    ui.set_width(340.0);
                    ui.label(
                        RichText::new(aurora_i18n::tr!("common-teleport-history"))
                            .size(15.0)
                            .strong()
                            .color(p.ink),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(aurora_i18n::tr!("ui-places-do-you-really-want-to-clear-your-teleport-history"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if widgets::default_button(widgets::flat_button(ui, p, aurora_i18n::tr!("common-ok"))).clicked() {
                            answer = Some(true);
                        }
                        if widgets::flat_button(ui, p, aurora_i18n::tr!("common-cancel")).clicked() {
                            answer = Some(false);
                        }
                    });
                });
                if modal.should_close() && answer.is_none() {
                    answer = Some(false);
                }
                answer
            }
        };
        if let Some(yes) = answer {
            let dont_ask = std::mem::take(&mut self.dont_ask);
            if yes && let Some(c) = self.confirm.take() {
                if dont_ask && !matches!(c, Confirm::Clear) {
                    actions.push(PlacesAction::StopConfirmingTeleports);
                }
                actions.push(match c {
                    Confirm::Landmark { asset, .. } => PlacesAction::TeleportLandmark(asset),
                    Confirm::History { global, .. } => PlacesAction::Teleport(global),
                    Confirm::Clear => PlacesAction::ClearHistory,
                });
            }
            self.confirm = None;
        }
    }

    // -------------------------------------------------------------- profile

    /// `aurora`: drawn in Aurora's look (a profile opened from outside its
    /// lists), which gives the bottom bar Aurora's buttons.
    fn profile_view(
        &mut self,
        ui: &mut egui::Ui,
        c: &mut Ctx,
        place: &crate::world::place_details::Place,
        actions: &mut Vec<PlacesAction>,
    ) {
        let p = c.p;
        let world = c.world;
        // header_container: back arrow and title
        ui.horizontal(|ui| {
            if widgets::icon_button(ui, p, "caret-left-filled", aurora_i18n::tr!("common-back"), true) {
                actions.push(PlacesAction::CloseProfile);
            }
            ui.label(RichText::new(place_details::header_title(place)).size(16.0).strong().color(p.ink));
        });
        ui.add_space(4.0);
        // the profile takes what the buttons leave above them: a fixed share
        // for the buttons cut them off when the theme's spacing differed
        // from it
        let (mut body, foot) = widgets::above_footer(ui);
        let edited = crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt(("places-profile", place.serial))
            .auto_shrink([false, false])
            .show(&mut body, |ui| place_details::profile_body(ui, c, place))
            .inner
            .map(PlacesAction::EditLandmark);
        actions.extend(edited);
        // updateVerbs with a profile shown: Teleport, Map and the
        // overflow menu (Profile hidden)
        foot.show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = place_details::BUTTON_GAP;
                if place_details::teleport_button(
                    ui,
                    p,
                    aurora_i18n::tr!("common-teleport"),
                    aurora_i18n::tr!("ui-places-teleport-to-a-location-of-your-choice"),
                    place.global.is_some() && place_details::teleport_allowed(place, world),
                ) && let Some(a) = place_details::teleport_action(place, world)
                {
                    match a {
                        place_details::PlaceAction::TeleportLandmark { asset, name } => {
                            self.confirm = Some(Confirm::Landmark { asset, name });
                        }
                        place_details::PlaceAction::Teleport(g) => actions.push(PlacesAction::Teleport(g)),
                    }
                }
                if place_details::map_button(
                    ui,
                    p,
                    aurora_i18n::tr!("common-map"),
                    aurora_i18n::tr!("ui-places-show-the-corresponding-location-on-the-map"),
                    // LLPanelPlaces::updateVerbs: not under @showworldmap
                    place.global.is_some() && super::context::can_show_on_map(world),
                ) && let Some(g) = place.global
                {
                    actions.push(PlacesAction::ShowOnMap(g));
                }
                widgets::icon_menu(ui, p, "caret-up-filled", aurora_i18n::tr!("ui-places-show-more-options"), |ui| {
                    place_details::overflow_menu(ui, p, world, place);
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: f64 = 86_400.0;

    /// Runs the confirmation of `ui`, clicking in turn the texts of `clicks`,
    /// and gives the actions it asked for.
    fn answer_confirm(ui: &mut PlacesUi, confirm_teleports: bool, clicks: &[&str]) -> Vec<PlacesAction> {
        // The last text drawn: in English the title and the button of the
        // question are both "Teleport", and the button comes after.
        fn text_pos(shape: &egui::epaint::Shape, text: &str) -> Option<egui::Pos2> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.text() == text => Some(t.pos + egui::vec2(4.0, 4.0)),
                egui::epaint::Shape::Vec(v) => v.iter().rev().find_map(|s| text_pos(s, text)),
                _ => None,
            }
        }
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        let mut actions = Vec::new();
        let mut frame = |events: Vec<egui::Event>| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 900.0))),
                    events,
                    ..Default::default()
                },
                |root| ui.show_confirm(root.ctx(), &theme.palette(), confirm_teleports, &mut actions),
            );
            output.textures_delta.clear();
            output
        };
        for _ in 0..3 {
            frame(Vec::new());
        }
        for text in clicks {
            let output = frame(Vec::new());
            let pos = output
                .shapes
                .iter()
                .rev()
                .find_map(|s| text_pos(&s.shape, text))
                .unwrap_or_else(|| panic!("« {text} » in the confirmation"));
            for pressed in [true, false] {
                frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
        }
        actions
    }

    #[test]
    fn teleport_confirmation_has_a_do_not_show_again_box() {
        let asset = Uuid::from_u128(7);
        let teleport = aurora_i18n::tr!("common-teleport-3");
        let dont_ask = aurora_i18n::tr!("ui-context-do-not-show-again");
        let pending = || {
            let mut ui = PlacesUi::default();
            ui.confirm_landmark(asset, "Plage".into());
            ui
        };

        // asked, box left alone: the teleport only
        let mut ui = pending();
        let actions = answer_confirm(&mut ui, true, &[teleport]);
        assert!(matches!(&actions[..], [PlacesAction::TeleportLandmark(a)] if *a == asset));
        assert!(ui.confirm.is_none());

        // box ticked, then "Teleport": the setting goes off first
        let mut ui = pending();
        let actions = answer_confirm(&mut ui, true, &[dont_ask, teleport]);
        assert!(matches!(
            &actions[..],
            [PlacesAction::StopConfirmingTeleports, PlacesAction::TeleportLandmark(a)] if *a == asset
        ));
        assert!(!ui.dont_ask, "the box starts empty for the next question");

        // box ticked, then "Cancel": nothing happens, the question stays on
        let mut ui = pending();
        let actions = answer_confirm(&mut ui, true, &[dont_ask, aurora_i18n::tr!("common-cancel")]);
        assert!(actions.is_empty());
        assert!(ui.confirm.is_none() && !ui.dont_ask);

        // A checkbox ticked without answering belongs to the session that ended.
        let mut ui = pending();
        assert!(answer_confirm(&mut ui, true, &[dont_ask]).is_empty());
        assert!(ui.dont_ask);
        ui.forget_question();
        assert!(ui.confirm.is_none());
        ui.confirm_landmark(asset, "Landmark".into());
        assert!(matches!(&answer_confirm(&mut ui, true, &[teleport])[..], [PlacesAction::TeleportLandmark(a)] if *a == asset));

        // turned off: no question, a history entry too
        let mut ui = pending();
        let actions = answer_confirm(&mut ui, false, &[]);
        assert!(matches!(&actions[..], [PlacesAction::TeleportLandmark(a)] if *a == asset));
        let mut ui = PlacesUi {
            confirm: Some(Confirm::History {
                global: DVec3::new(1.0, 2.0, 3.0),
                title: "Lagune".into(),
            }),
            ..Default::default()
        };
        let actions = answer_confirm(&mut ui, false, &[]);
        assert!(matches!(&actions[..], [PlacesAction::Teleport(g)] if *g == DVec3::new(1.0, 2.0, 3.0)));

        // clearing the history is always asked, and has no such box
        let mut ui = PlacesUi {
            confirm: Some(Confirm::Clear),
            ..Default::default()
        };
        assert!(answer_confirm(&mut ui, false, &[]).is_empty());
        assert!(ui.confirm.is_some());
        let actions = answer_confirm(&mut ui, false, &[aurora_i18n::tr!("common-ok")]);
        assert!(matches!(&actions[..], [PlacesAction::ClearHistory]));
    }

    #[test]
    fn history_grouped_newest_first() {
        let now = 20_000.0 * DAY + 12.0 * 3600.0;
        let item = |title: &str, date: f64| HistoryItem {
            title: title.into(),
            global: DVec3::ZERO,
            date,
            slurl: String::new(),
        };
        let items = vec![
            item("Ancien", now - 400.0 * DAY),
            item("Avant-hier", now - 2.0 * DAY),
            item(aurora_i18n::tr!("world-tphistory-yesterday"), now - DAY),
            item("Matin", now - 2.0 * 3600.0),
            item(aurora_i18n::tr!("common-midday"), now - 60.0),
        ];
        let s = history_sections(&items, "", now, 0.0);
        assert_eq!(s, vec![(0, vec![4, 3]), (1, vec![2]), (2, vec![1]), (8, vec![0])]);
        let s = history_sections(&items, "MAT", now, 0.0);
        assert_eq!(s, vec![(0, vec![3])]);
    }

    #[test]
    fn tab_names() {
        assert_eq!(tab_from_name("favorites"), Some(TAB_FAVORITES));
        assert_eq!(tab_from_name("landmarks"), Some(TAB_LANDMARKS));
        assert_eq!(tab_from_name("History"), Some(TAB_HISTORY));
        // the former French names
        assert_eq!(tab_from_name("favoris"), Some(TAB_FAVORITES));
        assert_eq!(tab_from_name("reperes"), Some(TAB_LANDMARKS));
        assert_eq!(tab_from_name("historique"), Some(TAB_HISTORY));
        assert_eq!(tab_from_name("autre"), None);
    }

    /// LLTeleportHistoryPanel::onCopySLURL: under RLVa @showloc the place
    /// the agent is in copies as "(Hidden region)", it is no longer refused;
    /// a region the agent is not connected to keeps its address.
    #[test]
    fn showloc_copies_the_history_place_here_as_the_hidden_slurl() {
        let world = crate::world::rlva_location_tests::showloc_world();
        let here = world.region_name();
        crate::slurl::set_hidden_regions(world.rlva_slurl_hidden_regions());
        let global = world.agent_global().expect("arrived");
        let slurl = slurl_at(&world, global, &format!("Parcel, {here}"));
        let far = slurl_at(&world, DVec3::new(9_000_000.0, 9_000_000.0, 20.0), "Parcel, Far Away");
        crate::slurl::set_hidden_regions(None);
        assert_eq!(
            slurl.as_deref(),
            Some(format!("http://maps.secondlife.com/secondlife/{}", aurora_i18n::tr!("rlva-hidden-region")).as_str())
        );
        assert!(far.is_some_and(|s| s.contains("/Far%20Away/")));
    }
}
