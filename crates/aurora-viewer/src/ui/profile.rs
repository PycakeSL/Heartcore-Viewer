// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   [Firestorm] newview/llavataractions.cpp, newview/llavataractions.h,
//   llmessage/llavatarname.cpp, llmessage/llavatarname.h,
//   llmessage/llcachename.cpp, llmessage/llcachename.h, llui/llfloater.cpp,
//   llui/llfloater.h, newview/llfloaterprofile.cpp,
//   newview/llfloaterprofile.h, newview/llfloaterprofiletexture.cpp,
//   newview/llfloaterprofiletexture.h, newview/llfloaterworldmap.cpp,
//   newview/llfloaterworldmap.h, newview/llpanelprofile.cpp,
//   newview/llpanelprofile.h, newview/llpanelprofileclassifieds.cpp,
//   newview/llpanelprofilepicks.cpp, newview/llpanelprofilepicks.h,
//   newview/lltooldraganddrop.cpp, newview/lltooldraganddrop.h,
//   newview/llviewermenu.cpp, llui/lltextbase.cpp, llui/lltexteditor.cpp,
//   llmessage/lltemplatemessagebuilder.cpp
//     Copyright (C) 2009-2022, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Nicky Dasmijn (FS:ND, text paste truncation) and
//     PanteraPolnocy (FS:PP, contact sets in profiles)
//   [Second Life viewer] newview/skins/default/xui/en/floater_profile.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//   [Firestorm] newview/skins/default/xui/en/panel_profile_pick.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//   [Firestorm] newview/rlvactions.cpp, newview/rlvactions.h
//     Copyright (c) 2009-2020, Kitty Barnett
//     originally LGPL 2.1
//   [Firestorm] newview/rlvhandler.cpp
//     Copyright (c) 2009-2018, Kitty Barnett
//     originally LGPL 2.1
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Avatar profile windows, one per avatar, laid out like Firestorm's
//! LLFloaterProfile (`newview/llfloaterprofile.cpp`, `llpanelprofile.cpp`,
//! `llpanelprofilepicks.cpp`, `llpanelprofileclassifieds.cpp`,
//! `floater_profile.xml`, `panel_profile_*.xml`, originally LGPL 2.1):
//! "Second Life" (name, key, status, picture, birth date, account, partner,
//! about, groups, actions), "Feed" (the my.secondlife.com feed in a
//! browser), "Favorites" (picks), "Classifieds", "Real life" and
//! "Notes". Our own profile can be edited (texts, pictures, picks, show in
//! search, full birth date); notes can be written on anyone.
//!
//! The windows' state, data and actions are here; `aurora` draws them.

mod aurora;

pub use aurora::banner_image;

use super::texture_library::texture_view::{self, ImageView};
use super::texture_picker::TexturePicker;
use super::web_view::WebView;
use super::widgets::{self, Floater, flat_button};
use crate::theme::Palette;
use crate::world::World;
use crate::world::names::NameScope;
use aurora_llsd::Llsd;
use aurora_net::profile::location_text;
use aurora_net::{NetCommand, PickInfo};
use egui::{RichText, Vec2};
use glam::DVec3;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Ask to open a profile from anywhere in the interface (names and agent
/// links in text); the app reads it once per frame (LLAgentHandler).
pub fn request_open(ctx: &egui::Context, id: Uuid) {
    request_open_in(ctx, NameScope::World, id);
}

/// `request_open` from a place that shows names in `scope` (a conversation
/// names its people whoever is around: `ProfileUi::open_in`).
pub fn request_open_in(ctx: &egui::Context, scope: NameScope, id: Uuid) {
    // only the two places that name people in a text matter here; any other
    // scope asks as the world does, the stricter one
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("aurora_open_profile"), (scope == NameScope::Roster, id)));
}

#[cfg(test)]
pub fn take_open_request(ctx: &egui::Context) -> Option<Uuid> {
    take_open_request_in(ctx).map(|(_, id)| id)
}

pub fn take_open_request_in(ctx: &egui::Context) -> Option<(NameScope, Uuid)> {
    ctx.data_mut(|d| d.remove_temp::<(bool, Uuid)>(egui::Id::unique("aurora_open_profile")))
        .map(|(roster, id)| (if roster { NameScope::Roster } else { NameScope::World }, id))
}

pub enum ProfileAction {
    Im(Uuid),
    OfferTeleport(Uuid),
    ToggleBlock(Uuid),
    /// Save fields (`World::save_profile`).
    Save {
        target: Uuid,
        data: Llsd,
    },
    /// Requests and changes of picks, classifieds, parcels, friend rights
    /// (`World::profile_command` keeps the local copy in step).
    Net(NetCommand),
    /// Our display name (the button next to our name).
    DisplayName,
    /// The right to modify our objects, granted or revoked once confirmed
    /// (the rights bar of the Aurora window).
    ModifyRights {
        friend: Uuid,
        rights: i32,
        grant: bool,
    },
    /// Chat of one of our groups (double-click in the group list).
    GroupChat(Uuid),
    /// "Invite to group" (LLAvatarActions::inviteToGroup,
    /// indra/newview/llavataractions.cpp): group picker then invitation.
    InviteToGroup(Uuid),
    /// Picks and classifieds: "Show on map" / "Teleport"
    /// (LLFloaterWorldMap::trackLocation, gAgent.teleportViaLocation).
    ShowOnMap(DVec3),
    Teleport(DVec3),
    /// Inventory dropped on the window: the Share confirmation, then the
    /// give (`give_drop`).
    Give {
        to: Uuid,
        items: Vec<Uuid>,
    },
}

/// What the "Feed" browser needs from the app.
pub struct WebContext<'a> {
    pub paths: Option<&'a aurora_media::PluginPaths>,
    pub browser: &'a aurora_media::BrowserSettings,
    pub cookie: Option<&'a aurora_media::Cookie>,
    /// Grid's web profile address ("https://my.secondlife.com/"), None
    /// when the grid has none.
    pub profile_base: Option<&'a str>,
}

const TAB_SL: usize = 0;
const TAB_FEED: usize = 1;
const TAB_PICKS: usize = 2;
const TAB_CLASSIFIEDS: usize = 3;
const TAB_RL: usize = 4;
const TAB_NOTES: usize = 5;

/// A text being edited against the value the server has.
#[derive(Default)]
struct Edit {
    text: String,
    base: String,
}

impl Edit {
    fn dirty(&self) -> bool {
        self.text != self.base
    }

    /// Follow the server value while the user has not changed it.
    fn sync(&mut self, server: &str) {
        if !self.dirty() && self.base != server {
            self.base = server.to_owned();
            self.text = server.to_owned();
        }
    }
}

/// The pick shown on our own profile, as edited (LLPanelProfilePick).
#[derive(Clone, Default, PartialEq)]
struct PickEdit {
    /// Nil for a pick being created.
    id: Uuid,
    parcel: Uuid,
    name: String,
    desc: String,
    snapshot: Uuid,
    pos: DVec3,
    /// Location text while it is not saved (location_notice).
    location: Option<String>,
}

/// One of our classifieds as edited (LLPanelProfileClassified's edit panel).
#[derive(Clone, Default, PartialEq)]
struct ClassifiedEdit {
    /// Nil for a classified being created.
    id: Uuid,
    name: String,
    desc: String,
    snapshot: Uuid,
    category: u32,
    mature: bool,
    auto_renew: bool,
    pos: DVec3,
    parcel: Uuid,
    sim_name: String,
    parcel_name: String,
    /// Location text while it is not saved (location_notice).
    location: Option<String>,
    /// What it cost (an edit sends it back unchanged).
    price: i32,
}

/// A new classified waiting for the price to pay (LLPublishClassifiedFloater).
#[derive(Clone, Default, PartialEq)]
struct Publish {
    price: String,
    /// MinClassifiedPrice / ClassifiedInsufficientFunds, shown in the strip.
    error: Option<String>,
}

struct Window {
    id: Uuid,
    /// Where the profile was asked from, for RLVa's `@shownames`: opened
    /// from a list of people known besides the world (`NameScope::Roster`)
    /// it names its resident as that list does, the Legacy Viewer's profile
    /// having no test of its own (LLPanelProfileSecondLife); opened from the
    /// world it stays closed to a hidden name.
    scope: NameScope,
    open: bool,
    tab: usize,
    about: Edit,
    fl_about: Edit,
    notes: Edit,
    /// "Info" / "Real life" shown with their links (the eye toggle) on our profile.
    about_preview: bool,
    fl_preview: bool,
    /// Closing with unsaved changes (ProfileUnsavedChanges).
    confirm_close: bool,
    /// Bring to front on the next frame.
    raise: bool,
    web: WebView,
    pick_sel: Option<Uuid>,
    /// Our pick being edited and its saved state.
    pick_edit: Option<(PickEdit, PickEdit)>,
    classified_sel: Option<Uuid>,
    classifieds_asked: bool,
    /// Pick / classified / parcel details already asked for.
    asked: HashSet<Uuid>,
    /// "Delete…" waiting for a yes.
    confirm_delete: bool,
    /// Our own profile edited in place (the Aurora window).
    editing: bool,
    /// The selected profile picture shown at full resolution.
    photo: Option<PhotoPreview>,
    /// A texture held over our own picture: the asset and whether its press
    /// was seen (the inventory can clear the payload before the release).
    photo_drop: Option<(Uuid, bool)>,
    /// Our classified being edited and its saved state (the Aurora window).
    classified_edit: Option<(ClassifiedEdit, ClassifiedEdit)>,
    /// The price asked before a new classified is published.
    publish: Option<Publish>,
    /// Classifieds whose details, statistics and profile click were asked
    /// (LLPanelProfileClassified::onOpen).
    classifieds_opened: HashSet<Uuid>,
    /// The notes were just saved ("Saved" until the next change).
    notes_saved: bool,
    /// Demo captures: our first classified in its form (false) or a new
    /// one at its price (true), once the tab shows.
    demo_classified: Option<bool>,
    /// Open a photo once the demo profile reply arrives.
    demo_photo: Option<(PictureSlot, bool)>,
    /// The pick this window last sent, and when: its confirmation is waited
    /// for `PICK_CONFIRM_WAIT` before the notice says it is not confirmed.
    pick_saved_at: Option<(Uuid, std::time::Instant)>,
}

/// The longest pick name and description sent, in bytes of UTF-8: the name
/// fills `PickInfoUpdate`'s `Name`, a Variable 1 field (255 bytes, its NUL
/// included), and the description the Legacy Viewer's `pick_desc` text
/// editor's `max_length="1023"`, a byte limit (`mMaxTextByteLength`,
/// panel_profile_pick.xml, lltextbase.cpp). Counted in characters, a
/// text of styled letters (4 bytes each) could pass what the simulator
/// keeps: the likely cause of #4916, where such a pick was never confirmed.
pub(super) const PICK_NAME_MAX_BYTES: usize = 254;
pub(super) const PICK_DESC_MAX_BYTES: usize = 1023;

/// How long a saved pick's parcel is waited for before the notice says it
/// was not confirmed (the simulator answers a stored pick within a second
/// or two). `PickInfoUpdate` has no reply of its own: this is a timeout, not
/// a refusal the simulator reports.
const PICK_CONFIRM_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Cuts `text` to `max` bytes on a character boundary. True when something
/// was cut. The editors limit at insertion ([`ByteLimited`]); this is the
/// last guard of what is sent (`pick_of`).
pub(super) fn fit_utf8(text: &mut String, max: usize) -> bool {
    if text.len() <= max {
        return false;
    }
    text.truncate(utf8_prefix(text, max).len());
    true
}

/// The longest start of `text` within `max` bytes, ending on a character.
fn utf8_prefix(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// A text field's buffer limited in bytes of UTF-8 at the insertion, as
/// `LLTextEditor::addChar` (indra/llui/lltexteditor.cpp) refuses a keystroke
/// that would pass `mMaxTextByteLength` and a paste is cut to what fits
/// (FIRE-4885, `LLTextEditor::pasteHelper`): the text already there, its
/// end included, is never cut. Typing, pasting, IME and undo all insert
/// through `insert_text`.
pub(super) struct ByteLimited<'a> {
    text: &'a mut String,
    max: usize,
}

impl<'a> ByteLimited<'a> {
    pub(super) fn new(text: &'a mut String, max: usize) -> Self {
        Self { text, max }
    }
}

impl egui::TextBuffer for ByteLimited<'_> {
    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<ByteLimited<'static>>()
    }
    fn is_mutable(&self) -> bool {
        true
    }
    fn as_str(&self) -> &str {
        self.text
    }
    fn insert_text(&mut self, text: &str, at: egui::text::CharIndex) -> usize {
        // (a text already past the limit, from the grid, takes nothing more)
        let room = self.max.saturating_sub(self.text.len());
        self.text.insert_text(utf8_prefix(text, room), at)
    }
    fn delete_char_range(&mut self, range: std::ops::Range<egui::text::CharIndex>) {
        self.text.delete_char_range(range);
    }
}

/// A pick's name and description kept within what the simulator stores.
pub(super) fn fit_pick_text(name: &mut String, desc: &mut String) {
    fit_utf8(name, PICK_NAME_MAX_BYTES);
    fit_utf8(desc, PICK_DESC_MAX_BYTES);
}

enum CloseChoice {
    Save,
    Ignore,
    Cancel,
}

impl Window {
    fn answer_close(&mut self, choice: CloseChoice, actions: &mut Vec<ProfileAction>) {
        match choice {
            CloseChoice::Save if !save_all(self, actions) => return,
            CloseChoice::Save | CloseChoice::Ignore => self.open = false,
            CloseChoice::Cancel => {}
        }
        self.confirm_close = false;
    }

    fn new(id: Uuid) -> Window {
        Window {
            id,
            scope: NameScope::World,
            open: true,
            tab: TAB_SL,
            about: Edit::default(),
            fl_about: Edit::default(),
            notes: Edit::default(),
            about_preview: false,
            fl_preview: false,
            confirm_close: false,
            raise: true,
            web: WebView::default(),
            pick_sel: None,
            pick_edit: None,
            classified_sel: None,
            classifieds_asked: false,
            asked: HashSet::new(),
            confirm_delete: false,
            editing: false,
            photo: None,
            photo_drop: None,
            classified_edit: None,
            publish: None,
            classifieds_opened: HashSet::new(),
            notes_saved: false,
            demo_classified: None,
            demo_photo: None,
            pick_saved_at: None,
        }
    }

    /// A new pick or an explicit relocation asks the simulator for the parcel
    /// it chose for those coordinates. A content-only save keeps that parcel.
    fn save_pick(&mut self, actions: &mut Vec<ProfileAction>) -> bool {
        if self.pick_save_waits() {
            return false;
        }
        let Some((edit, base)) = &mut self.pick_edit else {
            return true;
        };
        if edit == base {
            return true;
        }
        let refresh = edit.id.is_nil() || edit.location.is_some();
        let pick = pick_of(edit);
        let id = pick.id;
        edit.id = id;
        edit.location = None;
        *base = edit.clone();
        self.pick_sel = Some(id);
        self.pick_saved_at = Some((id, std::time::Instant::now()));
        actions.push(ProfileAction::Net(NetCommand::PickUpdate(Box::new(pick))));
        if refresh {
            self.asked.remove(&id);
            self.ask(
                id,
                NetCommand::PickInfoRequest {
                    creator: self.id,
                    pick: id,
                },
                actions,
            );
        }
        true
    }

    /// A content edit of a pick whose parcel is not known yet is held, also
    /// once the confirmation timed out: `PickInfoUpdate` with a nil
    /// `ParcelID` makes the simulator take the agent's current parcel (#2016,
    /// #2380). The notice and Retry say so meanwhile (#4916).
    fn pick_save_waits(&self) -> bool {
        self.pick_edit
            .as_ref()
            .is_some_and(|(e, base)| e != base && !e.id.is_nil() && e.location.is_none() && e.parcel.is_nil())
    }

    fn pick_wait_notice(&self, ui: &mut egui::Ui, p: &Palette, world: &World, actions: &mut Vec<ProfileAction>) {
        if self.id != world.agent_id || (self.tab != TAB_PICKS && !self.pick_save_waits()) {
            return;
        }
        let Some(id) = self.pick_edit.as_ref().map(|(e, _)| e.id).or(self.pick_sel) else {
            return;
        };
        let now = std::time::Instant::now();
        let Some(wait) = world.profiles.pick_retry_in(self.id, id, now) else {
            return;
        };
        let state = pick_wait_state(self.pick_saved_at, id, now);
        ui.horizontal_wrapped(|ui| {
            match state {
                PickWait::Saving(left) => {
                    ui.label(aurora_i18n::tr!("ui-profile-pick-saving"));
                    // (shown again when the wait turns into "not confirmed")
                    ui.ctx().request_repaint_after(left);
                }
                PickWait::Unconfirmed => {
                    ui.label(RichText::new(aurora_i18n::tr!("ui-profile-pick-unconfirmed")).color(p.warn));
                }
                PickWait::Location => {
                    ui.label(aurora_i18n::tr!("ui-profile-pick-location-pending"));
                }
            }
            if wait.is_zero() {
                if flat_button(ui, p, aurora_i18n::tr!("script-retry")).clicked() {
                    actions.push(ProfileAction::Net(NetCommand::PickInfoRequest {
                        creator: self.id,
                        pick: id,
                    }));
                }
            } else {
                ui.ctx().request_repaint_after(wait);
            }
        });
    }

    /// Both styles edit a copy of the server's pick. A reply can resolve the
    /// parcel while a name, description or picture is already being edited.
    fn follow_pick(&mut self, info: &PickInfo) {
        if let Some((edit, base)) = &mut self.pick_edit
            && edit.id == info.id
            && edit != base
        {
            // The simulator can also adjust the saved coordinates. A local
            // Set Location remains the draft until Save or Cancel.
            base.pos = info.pos_global;
            base.parcel = info.parcel;
            if edit.location.is_none() {
                edit.pos = info.pos_global;
                edit.parcel = info.parcel;
            }
            return;
        }
        let server = PickEdit {
            id: info.id,
            parcel: info.parcel,
            name: info.name.clone(),
            desc: info.desc.clone(),
            snapshot: info.snapshot,
            pos: info.pos_global,
            location: None,
        };
        if self.pick_edit.as_ref().is_none_or(|(_, base)| *base != server) {
            self.pick_edit = Some((server.clone(), server));
        }
    }

    fn ask(&mut self, id: Uuid, cmd: NetCommand, actions: &mut Vec<ProfileAction>) {
        if !id.is_nil() && self.asked.insert(id) {
            actions.push(ProfileAction::Net(cmd));
        }
    }
}

/// Which picture the texture picker changes.
#[derive(Clone, Copy)]
enum PictureSlot {
    SecondLife,
    FirstLife,
    /// The snapshot of our pick or classified being edited (in the window
    /// of this id).
    Pick(Uuid),
    Classified(Uuid),
}

struct PhotoPreview {
    slot: PictureSlot,
    asset: Uuid,
    view: ImageView,
}

impl Window {
    fn open_photo(&mut self, slot: PictureSlot, asset: Uuid) {
        if !asset.is_nil() {
            self.photo = Some(PhotoPreview {
                slot,
                asset,
                view: ImageView::default(),
            });
        }
    }
}

#[derive(Default)]
pub struct ProfileUi {
    windows: Vec<Window>,
    /// Profile pictures wanted (by avatar id, like the conversations).
    pub wanted_pics: HashSet<Uuid>,
    /// Other images wanted by asset id (pictures, snapshots).
    pub wanted_images: HashSet<Uuid>,
    picker: TexturePicker,
    picker_slot: Option<PictureSlot>,
    /// Banners of the Aurora window by profile picture (`banner_image`),
    /// made by the viewer when it decodes the picture.
    pub banners: HashMap<Uuid, egui::TextureHandle>,
}

impl ProfileUi {
    /// Decode the selected photo on the scene workers, just like an inventory
    /// texture preview. UI thumbnails alone cannot supply native pixels.
    pub(crate) fn prepare_photos(&mut self, ctx: &egui::Context, scene: &mut crate::scene::Scene, world: &World) {
        for window in &mut self.windows {
            if let Some((slot, actual)) = window.demo_photo
                && let Some(profile) = world.profiles.get(&window.id)
            {
                let asset = if matches!(slot, PictureSlot::FirstLife) {
                    profile.fl_image
                } else {
                    profile.sl_image
                };
                window.open_photo(slot, asset);
                if let Some(photo) = &mut window.photo {
                    photo.view.display.actual_size = actual;
                }
                window.demo_photo = None;
            }
            let Some(photo) = window.photo.as_mut().filter(|_| window.open) else {
                continue;
            };
            let asset = world.profiles.get(&window.id).map_or(Uuid::nil(), |profile| match photo.slot {
                PictureSlot::FirstLife => profile.fl_image,
                PictureSlot::SecondLife => profile.sl_image,
                PictureSlot::Pick(_) | PictureSlot::Classified(_) => photo.asset,
            });
            if asset.is_nil() {
                window.photo = None;
                continue;
            }
            if asset != photo.asset {
                photo.asset = asset;
                let display = photo.view.display;
                photo.view = ImageView::default();
                photo.view.display = display;
            }
            self.wanted_images.insert(asset);
            let pixels = if photo.view.display.actual_size {
                scene.textures.note_usage_fixed(&asset, 16384.0);
                16384.0
            } else {
                ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::unique(("profile_photo_preview", window.id))))
                    .map_or(520.0, |rect| rect.size().max_elem())
                    * ctx.pixels_per_point()
            };
            scene.textures.note_usage_boosted(&asset, pixels);
            photo.view.prepare(ctx, asset, scene);
            if let Some(size) = scene.textures.full_size(&asset) {
                photo.view.dimensions = Some(size);
            }
        }
    }

    /// LLAvatarActions::showProfile: one window per avatar, raised if open;
    /// each opening reloads the data (LLPanelProfile::updateData).
    pub fn open(&mut self, world: &mut World, id: Uuid) {
        self.open_in(world, NameScope::World, id);
    }

    /// `open` from a place that shows names in `scope`: nothing opens from
    /// a name that place hides (the Legacy Viewer disables the entry or
    /// links an `rlvanonym` name, RlvActions::canShowName).
    pub fn open_in(&mut self, world: &mut World, scope: NameScope, id: Uuid) {
        if id.is_nil() || !world.rlva_shows_name(scope, id) {
            return;
        }
        world.profiles.refresh(id);
        world.social.want_name(id);
        match self.windows.iter_mut().find(|w| w.id == id) {
            Some(w) => {
                if scope == NameScope::Roster {
                    w.scope = scope;
                }
                w.open = true;
                w.raise = true;
                w.asked.clear();
                w.classifieds_asked = false;
            }
            None => {
                let mut window = Window::new(id);
                window.scope = scope;
                self.windows.push(window);
            }
        }
    }

    /// The residents whose profile is shown, written over `out`: RLVa asks
    /// it for the giver of an inventory offer (`World::rlva_names_giver`).
    /// LLAvatarActions::profileVisible is LLFloater::isShown: a minimized
    /// window does not count, nor one that is not drawn (a resident whose
    /// name the window may not show).
    pub(crate) fn open_residents(&self, ctx: &egui::Context, world: &World, out: &mut std::collections::HashSet<Uuid>) {
        out.clear();
        out.extend(
            self.windows
                .iter()
                .filter(|w| {
                    let win_id = aurora::window_id(w.id);
                    w.open && world.rlva_shows_name(w.scope, w.id) && !widgets::floater_minimized(ctx, &win_id)
                })
                .map(|w| w.id),
        );
    }

    /// The windows open and the place each one names its resident from.
    #[cfg(test)]
    pub(crate) fn opened(&self) -> Vec<(Uuid, NameScope)> {
        self.windows.iter().filter(|w| w.open).map(|w| (w.id, w.scope)).collect()
    }

    /// The toolbar's Profile (Avatar.ToggleMyProfile, llviewermenu.cpp): our
    /// profile opens; a minimized one expands, and a second press closes it
    /// (unsaved edits still ask).
    pub fn toggle_mine(&mut self, ctx: &egui::Context, world: &mut World) {
        let me = world.agent_id;
        let win_id = aurora::window_id(me);
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == me && w.open) {
            if widgets::floater_minimized(ctx, &win_id) {
                widgets::expand_floater(ctx, &win_id);
            } else {
                close_or_confirm(w, false);
                // unsaved edits: the profile comes forward with its question
                w.raise |= w.confirm_close;
            }
            return;
        }
        self.open(world, me);
    }

    /// Our profile is open (Avatar.IsMyProfileOpen,
    /// LLAvatarActions::myProfileVisible).
    pub fn mine_shown(&self, me: Uuid) -> bool {
        self.windows.iter().any(|w| w.id == me && w.open)
    }

    /// The toolbar's Picks (Avatar.TogglePicks, llviewermenu.cpp): our
    /// profile opens on its Picks tab; a minimized one expands there, and a
    /// second press with Picks shown closes it (unsaved edits still ask).
    pub fn toggle_picks(&mut self, ctx: &egui::Context, world: &mut World) {
        let me = world.agent_id;
        let win_id = aurora::window_id(me);
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == me && w.open) {
            if w.tab == TAB_PICKS && !widgets::floater_minimized(ctx, &win_id) {
                close_or_confirm(w, false);
                // unsaved edits: the profile comes forward with its question
                w.raise |= w.confirm_close;
            } else {
                w.tab = TAB_PICKS;
                w.raise = true;
            }
            return;
        }
        self.open(world, me);
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == me) {
            w.tab = TAB_PICKS;
        }
    }

    /// Our profile is open on its Picks tab (Avatar.IsPicksTabOpen,
    /// LLAvatarActions::myPicksTabVisible).
    pub fn picks_shown(&self, me: Uuid) -> bool {
        self.windows.iter().any(|w| w.id == me && w.open && w.tab == TAB_PICKS)
    }

    /// Demo captures of the Aurora window (AURORA_DEMO_PROFILE): `edit` puts
    /// our profile in edit mode, `compact` gives the window the width of
    /// the compact layout, a number shows that tab.
    pub fn demo(&mut self, ctx: &egui::Context, id: Uuid, option: &str) {
        let Some(w) = self.windows.iter_mut().find(|w| w.id == id) else {
            return;
        };
        // several at once: "edit:3", "compact:2"
        for option in option.split(':') {
            match option {
                "edit" => w.editing = true,
                "form" => w.demo_classified = Some(false),
                "publish" => w.demo_classified = Some(true),
                "photo" => w.demo_photo = Some((PictureSlot::SecondLife, false)),
                "first-photo" => {
                    w.tab = TAB_RL;
                    w.demo_photo = Some((PictureSlot::FirstLife, false));
                }
                "actual" => {
                    if let Some((_, actual)) = &mut w.demo_photo {
                        *actual = true;
                    }
                }
                "compact" => {
                    let size = Vec2::new(380.0, 640.0);
                    let pos = ctx.content_rect().center() - size * 0.5;
                    widgets::place_floater(ctx, &aurora::window_id(id), pos, size);
                }
                // the narrowest window that keeps the full header (just
                // above `COMPACT_W`), where the header's status line has to
                // go under the birth date (#6729)
                "narrow" => {
                    let size = Vec2::new(660.0, 640.0);
                    let pos = ctx.content_rect().center() - size * 0.5;
                    widgets::place_floater(ctx, &aurora::window_id(id), pos, size);
                }
                // the app opens the other demo residents too (#6658)
                "stack" => {}
                tab => w.tab = tab.parse::<usize>().unwrap_or(TAB_SL).min(TAB_NOTES),
            }
        }
    }

    /// Where the first open profile window stands
    /// (`AURORA_DEMO_GIVE=profile`).
    pub fn demo_window_rect(&self, ctx: &egui::Context) -> Option<egui::Rect> {
        let w = self.windows.iter().find(|w| w.open)?;
        [aurora::window_id(w.id), format!("profile-{}", w.id)]
            .iter()
            .find_map(|id| ctx.memory(|m| m.area_rect(egui::Id::unique(id.as_str()))))
    }

    /// The "Feed" page that has the keyboard, if any.
    pub fn web_has_focus(&self) -> bool {
        self.windows
            .iter()
            .find(|w| w.open && w.tab == TAB_FEED && w.web.focused)
            .is_some_and(|w| w.web.running())
    }

    /// The "Feed" page that has the keyboard, if any.
    pub fn focused_web(&mut self) -> Option<&mut WebView> {
        self.windows
            .iter_mut()
            .find(|w| w.open && w.tab == TAB_FEED && w.web.focused)
            .map(|w| &mut w.web)
            .filter(|web| web.running())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        p: &Palette,
        emoji: &mut super::emoji::Emoji,
        pics: &HashMap<Uuid, egui::TextureHandle>,
        images: &HashMap<Uuid, egui::TextureHandle>,
        world: &mut World,
        want_names: &mut HashSet<Uuid>,
        web: &WebContext,
        friend_rights: bool,
    ) -> Vec<ProfileAction> {
        let mut actions = Vec::new();
        let mut pick_picture: Option<(PictureSlot, Uuid)> = None;
        for w in self.windows.iter_mut() {
            if !world.rlva_shows_name(w.scope, w.id) {
                // back where it was once the restriction lifts
                widgets::floater_held(ctx, &aurora::window_id(w.id));
                continue;
            }
            // Done and the close confirmation also work from other tabs. Merge
            // the parcel into an existing draft before the window draws its buttons.
            if w.id == world.agent_id
                && w.pick_save_waits()
                && let Some((edit, _)) = &w.pick_edit
                && let Some(info) = world
                    .profiles
                    .picks
                    .get(&edit.id)
                    .filter(|p| p.creator == w.id && !p.parcel.is_nil())
            {
                w.follow_pick(info);
            }
            let profile = world.profiles.get(&w.id);
            if let Some(pr) = profile {
                w.about.sync(&pr.sl_about);
                w.fl_about.sync(&pr.fl_about);
                if let Some(n) = &pr.notes {
                    w.notes.sync(n);
                }
            }
            if !w.open {
                continue;
            }
            if std::mem::take(&mut w.raise) {
                let win_id = aurora::window_id(w.id);
                widgets::bring_floater_front(ctx, &win_id);
            }
            world.social.avatar_names.want(&w.id);
            let mut env = aurora::Env {
                p,
                emoji,
                pics,
                images,
                banners: &self.banners,
                world,
                want_names,
                web,
                wanted_pics: &mut self.wanted_pics,
                wanted_images: &mut self.wanted_images,
                actions: &mut actions,
                pick_picture: &mut pick_picture,
                friend_rights,
            };
            let open = aurora::window(ctx, &mut env, w);
            photo_window(ctx, p, world, pics, images, w);
            close_or_confirm(w, open);
        }
        self.windows.retain(|w| w.open);
        if let Some((slot, current)) = pick_picture {
            let title = match slot {
                PictureSlot::SecondLife => aurora_i18n::tr!("ui-profile-profile-picture"),
                PictureSlot::FirstLife => aurora_i18n::tr!("ui-profile-rl-picture"),
                PictureSlot::Pick(_) | PictureSlot::Classified(_) => aurora_i18n::tr!("ui-profile-aurora-snapshot"),
            };
            self.picker.open(title, current);
            self.picker_slot = Some(slot);
        }
        if let Some(asset) = self.picker.show_live(ctx, p, world, images) {
            // a snapshot goes into the edit, saved with it
            match self.picker_slot {
                Some(PictureSlot::Pick(id)) => {
                    if let Some((e, _)) = self.windows.iter_mut().find(|w| w.id == id).and_then(|w| w.pick_edit.as_mut()) {
                        e.snapshot = asset;
                    }
                }
                Some(PictureSlot::Classified(id)) => {
                    if let Some((e, _)) = self
                        .windows
                        .iter_mut()
                        .find(|w| w.id == id)
                        .and_then(|w| w.classified_edit.as_mut())
                    {
                        e.snapshot = asset;
                    }
                }
                slot => {
                    let key = match slot {
                        Some(PictureSlot::FirstLife) => "fl_image_id",
                        _ => "sl_image_id",
                    };
                    let mut data = Llsd::new_map();
                    data.insert(key, asset);
                    actions.push(ProfileAction::Save {
                        target: world.agent_id,
                        data,
                    });
                }
            }
        }
        self.wanted_images.extend(self.picker.wanted_images.drain());
        actions
    }
}

/// Shorter than this (a minimized window), the window fades without the hint.
const GIVE_HINT_MIN_H: f32 = 120.0;

/// Inventory dropped on another resident's profile is given to them, after
/// the Share confirmation (LLPanelProfileSecondLife::handleDragAndDrop →
/// LLToolDragAndDrop::handleGiveDragAndDrop). The Legacy Viewer takes it on
/// the Second Life tab only, outside the about text and the group list, and
/// only changes the cursor; here the whole window takes it, on every tab,
/// and fades behind the conversations' hint from the start of the drag
/// (#991). Drawn over the window `win_id` once it is shown, both styles.
fn give_drop(ctx: &egui::Context, p: &Palette, win_id: &str, name: &str, to: Uuid, actions: &mut Vec<ProfileAction>) {
    let window = egui::Id::unique(win_id);
    let Some(rect) = ctx.memory(|m| m.area_rect(window)) else {
        return;
    };
    let layer = egui::LayerId::new(egui::Order::Middle, window);
    let id = window.with("give_drop");
    let fade = super::give_drop::fade(ctx, id, true);
    let target = super::inventory::drag::give_target_on(ctx, layer, rect);
    if fade > 0.0 {
        let painter = ctx.layer_painter(layer).with_clip_rect(rect);
        let radius = ctx.global_style().visuals.window_corner_radius;
        painter.rect_filled(rect, radius, p.panel.gamma_multiply(super::give_drop::DIM * fade));
        if target.is_some() {
            painter.rect_stroke(rect.shrink(1.0), radius, egui::Stroke::new(1.5, p.violet), egui::StrokeKind::Inside);
        }
        if rect.height() >= GIVE_HINT_MIN_H {
            super::give_drop::hint(&painter, p, id, rect, target.is_some(), name, fade);
        }
    }
    if let Some((items, true)) = target
        && !items.is_empty()
    {
        actions.push(ProfileAction::Give { to, items });
    }
}

/// LLFloaterProfileTexture (indra/newview/llfloaterprofiletexture.cpp), with
/// the inventory preview's dimensions, aspect ratios and native pixel display
/// added at the human's request for both profile pictures.
fn photo_window(
    ctx: &egui::Context,
    p: &Palette,
    world: &World,
    pics: &HashMap<Uuid, egui::TextureHandle>,
    images: &HashMap<Uuid, egui::TextureHandle>,
    window: &mut Window,
) {
    let Some(photo) = &mut window.photo else { return };
    let name = aurora::display_name(world, window.scope, &window.id);
    let caption = match photo.slot {
        PictureSlot::FirstLife => aurora_i18n::tr!("ui-profile-rl-picture"),
        PictureSlot::SecondLife => aurora_i18n::tr!("ui-profile-profile-picture"),
        PictureSlot::Pick(_) | PictureSlot::Classified(_) => aurora_i18n::tr!("ui-profile-aurora-snapshot"),
    };
    let id = format!("profile-photo-{}", window.id);
    let size = Vec2::new(460.0, 520.0);
    let pos = ctx.content_rect().center() - size * 0.5;
    let mut open = true;
    let mut floater = Floater::new(&id, format!("{caption} · {name}"), pos, size);
    floater.min_size = Vec2::new(300.0, 260.0);
    floater.show(ctx, p, &mut open, |ui| {
        ui.horizontal_wrapped(|ui| texture_view::display_mode(ui, p, &mut photo.view.display));
        let image = photo.view.image.as_ref().or_else(|| images.get(&photo.asset)).or_else(|| {
            matches!(photo.slot, PictureSlot::SecondLife)
                .then(|| pics.get(&window.id))
                .flatten()
        });
        if let Some(rect) = texture_view::show_image(ui, p, image, photo.view.dimensions, &mut photo.view.display, None) {
            ctx.data_mut(|data| data.insert_temp(egui::Id::unique(("profile_photo_preview", window.id)), rect));
        }
    });
    if !open {
        window.photo = None;
    }
}

/// Some text or pick of the window is edited and not saved.
fn has_unsaved(w: &Window) -> bool {
    let pick_dirty = w.pick_edit.as_ref().is_some_and(|(e, base)| e != base);
    let classified_dirty = w.classified_edit.as_ref().is_some_and(|(e, base)| e != base);
    w.about.dirty() || w.fl_about.dirty() || w.notes.dirty() || pick_dirty || classified_dirty
}

/// The close button was pressed when `open` is false:
/// LLFloaterProfile::onClickCloseBtn asks before losing edits.
fn close_or_confirm(w: &mut Window, open: bool) {
    if !open {
        if has_unsaved(w) {
            w.confirm_close = true;
        } else {
            w.open = false;
        }
    }
    if !w.open {
        w.web.close();
    }
}

fn save_all(w: &mut Window, actions: &mut Vec<ProfileAction>) -> bool {
    if !w.save_pick(actions) {
        return false;
    }
    for (edit, key) in [
        (&mut w.about, "sl_about_text"),
        (&mut w.fl_about, "fl_about_text"),
        (&mut w.notes, "notes"),
    ] {
        if edit.dirty() {
            edit.base = edit.text.clone();
            let mut data = Llsd::new_map();
            data.insert(key, edit.text.clone());
            actions.push(ProfileAction::Save { target: w.id, data });
        }
    }
    if let Some((e, base)) = &mut w.classified_edit
        && e != base
    {
        if e.id.is_nil() {
            // a new classified is paid: its price is asked first
            // (LLPanelProfileClassified::onSaveClick)
            w.publish.get_or_insert_with(Publish::default);
        } else {
            e.location = None;
            *base = e.clone();
            actions.push(ProfileAction::Net(NetCommand::ClassifiedUpdate(Box::new(classified_of(e)))));
        }
    }
    true
}

/// The classified sent for an edit (LLPanelProfileClassified::sendUpdate): a
/// new one gets its id here.
fn classified_of(e: &ClassifiedEdit) -> aurora_net::ClassifiedInfo {
    aurora_net::ClassifiedInfo {
        id: if e.id.is_nil() { Uuid::new_v4() } else { e.id },
        category: e.category,
        name: e.name.clone(),
        desc: e.desc.clone(),
        parcel: e.parcel,
        snapshot: e.snapshot,
        sim_name: e.sim_name.clone(),
        parcel_name: e.parcel_name.clone(),
        pos_global: e.pos,
        flags: aurora_net::profile::classified_flags::request(e.auto_renew, e.mature),
        price: e.price,
        ..Default::default()
    }
}

/// Where a pick's parcel wait stands for the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickWait {
    /// Just saved by this window: the confirmation can still come.
    Saving(std::time::Duration),
    /// Saved by this window and not confirmed within `PICK_CONFIRM_WAIT`
    /// (a timeout: nothing in the protocol reports a refusal).
    Unconfirmed,
    /// A pick this window did not just save, its parcel not known yet.
    Location,
}

fn pick_wait_state(saved_at: Option<(Uuid, std::time::Instant)>, id: Uuid, now: std::time::Instant) -> PickWait {
    match saved_at.filter(|(saved, _)| *saved == id) {
        Some((_, at)) => match PICK_CONFIRM_WAIT.checked_sub(now.saturating_duration_since(at)) {
            Some(left) if !left.is_zero() => PickWait::Saving(left),
            _ => PickWait::Unconfirmed,
        },
        None => PickWait::Location,
    }
}

fn pick_of(e: &PickEdit) -> PickInfo {
    // (the editors keep within it already; any other path is cut here)
    let (mut name, mut desc) = (e.name.clone(), e.desc.clone());
    fit_pick_text(&mut name, &mut desc);
    PickInfo {
        id: if e.id.is_nil() { Uuid::new_v4() } else { e.id },
        parcel: e.parcel,
        name,
        desc,
        snapshot: e.snapshot,
        pos_global: e.pos,
        enabled: true,
        ..Default::default()
    }
}

fn loading(ui: &mut egui::Ui, p: &Palette) {
    ui.label(RichText::new(aurora_i18n::tr!("ui-profile-loading")).size(12.0).color(p.muted));
}

/// Text with emoji and clickable links, line by line.
fn rich(ui: &mut egui::Ui, p: &Palette, emoji: &mut super::emoji::Emoji, world: &World, want_names: &mut HashSet<Uuid>, text: &str) {
    super::chat::select::document(ui, p, "profile-rich-text", text, |ui, line| {
        super::chat::chat_text(ui, p, emoji, world, want_names, line, 12.5, p.ink, false);
    });
}

/// LLAvatarName::getAccountName ("first.last"), else
/// LLCacheName::buildUsername from the legacy name.
pub(crate) fn web_username(world: &World, scope: NameScope, id: &Uuid) -> Option<String> {
    let names = &world.social.avatar_names;
    if let Some(u) = names.get_in(scope, id).map(|n| n.username.clone()).filter(|u| !u.is_empty()) {
        return Some(u.replace(' ', "."));
    }
    world.legacy_name_in(scope, id).map(|n| {
        let mut it = n.split_whitespace();
        let first = it.next().unwrap_or("");
        match it.next() {
            Some(last) if !last.eq_ignore_ascii_case("resident") => format!("{first}.{last}"),
            _ => first.to_owned(),
        }
    })
}

/// LLAgentBenefitsMgr "picks_limit" (login account_level_benefits).
fn picks_limit(world: &World) -> usize {
    world
        .login
        .as_ref()
        .map(|l| l.raw["account_level_benefits"]["picks_limit"].as_i32())
        .filter(|n| *n > 0)
        .unwrap_or(10) as usize
}

/// A new pick at our position (LLPanelProfilePick::setAvatarId, null pick).
fn new_pick(world: &World) -> PickEdit {
    if world.rlva.has("showloc") {
        return PickEdit::default();
    }
    let region = world.region_name();
    let (parcel_name, desc, snapshot) = match &world.parcel {
        Some(pa) => (pa.name.clone(), pa.desc.clone(), pa.snapshot_id),
        None => (String::new(), String::new(), Uuid::nil()),
    };
    let pos = world.agent_global().unwrap_or(DVec3::ZERO);
    let name = if parcel_name.is_empty() {
        region.clone()
    } else {
        parcel_name.clone()
    };
    PickEdit {
        id: Uuid::nil(),
        parcel: Uuid::nil(),
        name,
        desc,
        snapshot,
        pos,
        location: Some(location_text(
            &[aurora_i18n::tr!("ui-profile-updated-after-saving"), &parcel_name, &region],
            pos,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_rich_text_copies_colour_emoji() {
        use crate::ui::widgets::elide_tests::Frames;
        use egui::{Event, Key, Modifiers, PointerButton};

        let world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        let p = crate::theme::Theme::default().palette();
        let mut emoji = super::super::emoji::Emoji::load();
        assert!(emoji.has('😀') && emoji.has('🐺'), "the colour emoji font is loaded");
        for text in ["Before 😀 after 🐺 end", "Before 😀 after\n\nAnother 🐺 line"] {
            let mut frames = Frames::new();
            let mut names = HashSet::new();
            let mut draw = |ui: &mut egui::Ui| rich(ui, &p, &mut emoji, &world, &mut names, text);
            frames.run(Vec::new(), &mut draw);
            let texts = frames.run(Vec::new(), &mut draw);
            let at = texts
                .iter()
                .find(|t| t.source.starts_with("Before"))
                .expect("profile text")
                .rect
                .center();
            for pressed in [true, false] {
                frames.run(
                    vec![
                        Event::PointerMoved(at),
                        Event::PointerButton {
                            pos: at,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                    &mut draw,
                );
            }
            frames.run(
                vec![Event::Key {
                    key: Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::COMMAND,
                }],
                &mut draw,
            );
            let (_, output) = frames.run_with_output(vec![Event::Copy], &mut draw);
            assert!(
                output
                    .commands
                    .iter()
                    .any(|c| matches!(c, egui::OutputCommand::CopyText(s) if s == text)),
                "copy must retain the entire profile including emoji and paragraph breaks: {text:?}, got {:?}",
                output.commands
            );
        }
    }

    /// A profile asked for from a place that names its resident (a group's
    /// founder, a conversation) opens under RLVa's `@shownames`; one asked
    /// for from the world around us does not (issue #3547).
    #[test]
    fn a_profile_asked_from_a_place_that_names_the_resident_opens_under_shownames() {
        let ctx = egui::Context::default();
        let id = Uuid::from_u128(0x35475);
        request_open_in(&ctx, NameScope::Roster, id);
        assert_eq!(take_open_request_in(&ctx), Some((NameScope::Roster, id)));
        request_open(&ctx, id);
        assert_eq!(take_open_request_in(&ctx), Some((NameScope::World, id)));
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        world.rlva.configure(true);
        world.apply(aurora_net::NetEvent::Chat(aurora_net::ChatMessage {
            from_name: "Privacy fixture".into(),
            source_id: Uuid::from_u128(1),
            owner_id: world.agent_id,
            source_type: aurora_net::ChatSourceType::Object,
            chat_type: aurora_net::ChatType::OwnerSay,
            region: None,
            position: glam::Vec3::ZERO,
            message: "@shownames=n".into(),
        }));
        let mut ui = ProfileUi::default();
        ui.open_in(&mut world, NameScope::World, id);
        assert!(ui.windows.is_empty(), "the world's name is hidden");
        ui.open_in(&mut world, NameScope::Roster, id);
        assert_eq!(ui.windows.len(), 1, "a group's founder opens");
    }

    /// Inventory released on another resident's profile gives it to them, in
    /// both styles, wherever on the window; never on our own, nor beside it
    /// (#991).
    #[test]
    fn inventory_dropped_on_a_residents_profile_window_gives_it() {
        use crate::ui::inventory::InvDrag;
        let p = crate::theme::Theme::default().palette();
        let mut emoji = super::super::emoji::Emoji::load();
        let browser = crate::media::browser_settings(std::path::Path::new("."), "fr", &Default::default());
        let web = WebContext {
            paths: None,
            browser: &browser,
            cookie: None,
            profile_base: None,
        };
        let (pics, images) = (HashMap::new(), HashMap::new());
        let item = Uuid::from_u128(8100);
        let other = Uuid::from_u128(0xF00D);
        for (to, gives) in [(other, true), (Uuid::from_u128(0xA6E7), false)] {
            let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
            world.agent_id = Uuid::from_u128(0xA6E7);
            let mut ui = ProfileUi::default();
            ui.open(&mut world, to);
            let ctx = egui::Context::default();
            // a frame's actions, and where the window then stands
            let mut frame = |events: Vec<egui::Event>| {
                let mut want_names = HashSet::new();
                let mut actions = Vec::new();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1600.0, 1000.0))),
                        events,
                        ..Default::default()
                    },
                    |ui_| actions = ui.show(ui_.ctx(), &p, &mut emoji, &pics, &images, &mut world, &mut want_names, &web, true),
                );
                output.textures_delta.clear();
                (actions, ui.demo_window_rect(&ctx))
            };
            let mut rect = None;
            for _ in 0..3 {
                rect = frame(Vec::new()).1;
            }
            let rect = rect.expect("the profile window");
            let beside = egui::pos2(rect.left() / 2.0, rect.center().y);
            for (pos, on_window) in [(beside, false), (rect.center(), true), (rect.left_top() + Vec2::splat(4.0), true)] {
                egui::DragAndDrop::set_payload(&ctx, InvDrag(item));
                let mut events = vec![egui::Event::PointerMoved(pos)];
                assert!(!frame(events.clone()).0.iter().any(|a| matches!(a, ProfileAction::Give { .. })));
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                });
                let given = frame(events)
                    .0
                    .into_iter()
                    .any(|a| matches!(a, ProfileAction::Give { to: t, items } if t == to && items == [item]));
                assert_eq!(given, gives && on_window, "to {to}, at {pos:?}");
                egui::DragAndDrop::clear_payload(&ctx);
            }
        }
    }

    #[test]
    fn the_picks_button_opens_our_profile_on_picks_and_closes_it_there() {
        let ctx = egui::Context::default();
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        let me = Uuid::from_u128(1);
        world.agent_id = me;
        let win_id = aurora::window_id(me);
        let mut ui = ProfileUi::default();
        ui.toggle_picks(&ctx, &mut world);
        assert!(ui.picks_shown(me), "opens on Picks");
        // another tab shown: the button switches to Picks, the window stays
        ui.windows[0].tab = TAB_SL;
        ui.toggle_picks(&ctx, &mut world);
        assert!(ui.picks_shown(me), "switches to Picks");
        // minimized on Picks: it expands rather than closes
        crate::ui::widgets::minimize_floater(&ctx, &win_id);
        ui.toggle_picks(&ctx, &mut world);
        assert!(ui.picks_shown(me), "a minimized profile expands");
        ctx.data_mut(|d| d.insert_persisted(egui::Id::unique((win_id.as_str(), "minimized")), false));
        // shown on Picks: a second press closes it
        ui.toggle_picks(&ctx, &mut world);
        assert!(!ui.picks_shown(me) && !ui.windows[0].open, "closes");
        // unsaved edits: the profile stays, raised with its question
        ui.toggle_picks(&ctx, &mut world);
        ui.windows[0].raise = false;
        ui.windows[0].notes.text = "edited".into();
        ui.toggle_picks(&ctx, &mut world);
        let w = &ui.windows[0];
        assert!(w.open && w.confirm_close && w.raise, "asks, in front");
    }

    #[test]
    fn edit_follows_the_server_until_changed() {
        let mut e = Edit::default();
        e.sync("a");
        assert_eq!((e.text.as_str(), e.dirty()), ("a", false));
        e.text = "ab".into();
        e.sync("c");
        assert_eq!((e.text.as_str(), e.base.as_str()), ("ab", "a"));
        e.text = "a".into();
        e.sync("c");
        assert_eq!(e.text, "c");
    }

    #[test]
    fn editing_pick_contents_preserves_the_saved_parcel_and_position() {
        let mut edit = PickEdit {
            id: Uuid::from_u128(41),
            parcel: Uuid::from_u128(42),
            pos: DVec3::new(300_001.0, 300_002.0, 30.0),
            ..Default::default()
        };
        edit.name = "Changed name".into();
        edit.desc = "Changed description".into();
        edit.snapshot = Uuid::from_u128(43);
        let saved = pick_of(&edit);
        assert_eq!(saved.parcel, Uuid::from_u128(42));
        assert_eq!(saved.pos_global, edit.pos);
        assert_eq!(saved.id, edit.id);
        assert_eq!(saved.snapshot, edit.snapshot);
    }

    /// #4916: the pick's text is limited in bytes, as the Legacy editors
    /// limit it, and cut on a character boundary: styled letters (4 bytes
    /// each) can no longer make a description the simulator refuses.
    #[test]
    fn pick_text_stops_at_the_legacy_byte_limits_on_a_character_boundary() {
        let styled = "\u{1D4D0}"; // MATHEMATICAL BOLD SCRIPT CAPITAL A, 4 bytes
        let mut name = styled.repeat(100);
        let mut desc = styled.repeat(PICK_DESC_MAX_BYTES);
        fit_pick_text(&mut name, &mut desc);
        assert!(
            desc.len() <= PICK_DESC_MAX_BYTES && desc.len() > PICK_DESC_MAX_BYTES - 4,
            "{}",
            desc.len()
        );
        assert!(
            name.len() <= PICK_NAME_MAX_BYTES && name.len() > PICK_NAME_MAX_BYTES - 4,
            "{}",
            name.len()
        );
        assert!(desc.chars().all(|c| c == '\u{1D4D0}') && name.chars().all(|c| c == '\u{1D4D0}'));
        // plain text within the limit is left alone
        let mut plain = "a".repeat(PICK_DESC_MAX_BYTES);
        assert!(!fit_utf8(&mut plain, PICK_DESC_MAX_BYTES));
        assert_eq!(plain.len(), PICK_DESC_MAX_BYTES);
        // whatever the editor let through, the update sent stays within it
        let edit = PickEdit {
            name: styled.repeat(100),
            desc: styled.repeat(PICK_DESC_MAX_BYTES),
            ..Default::default()
        };
        let sent = pick_of(&edit);
        assert!(sent.name.len() <= PICK_NAME_MAX_BYTES && sent.desc.len() <= PICK_DESC_MAX_BYTES);
    }

    /// #4916: a pick this window saved and the simulator never confirmed is
    /// shown as not confirmed, and an edit made since stays held while the
    /// parcel is unknown, after the timeout too: a nil `ParcelID` would make
    /// the simulator take the agent's current parcel (#2016).
    #[test]
    fn a_pick_not_confirmed_in_time_is_shown_so_and_its_edit_waits_for_the_parcel() {
        let id = Uuid::from_u128(4916);
        let t = std::time::Instant::now();
        let saved = Some((id, t));
        assert!(matches!(
            pick_wait_state(saved, id, t + std::time::Duration::from_secs(2)),
            PickWait::Saving(_)
        ));
        assert_eq!(pick_wait_state(saved, id, t + PICK_CONFIRM_WAIT), PickWait::Unconfirmed);
        // a pick this window did not just save keeps the neutral wait
        assert_eq!(pick_wait_state(None, id, t), PickWait::Location);
        assert_eq!(pick_wait_state(Some((Uuid::from_u128(1), t)), id, t), PickWait::Location);

        let mut w = Window::new(Uuid::from_u128(40));
        let info = PickInfo {
            id,
            pos_global: DVec3::new(256_001.0, 256_002.0, 30.0),
            ..Default::default()
        };
        w.follow_pick(&info);
        w.pick_edit.as_mut().unwrap().0.desc = "Edited while waiting".into();
        w.pick_saved_at = Some((id, std::time::Instant::now()));
        assert!(w.pick_save_waits(), "held back while the parcel can still come");
        // not confirmed in time and no reply: still held, and Save sends nothing
        w.pick_saved_at = Some((
            id,
            std::time::Instant::now() - PICK_CONFIRM_WAIT - std::time::Duration::from_secs(1),
        ));
        assert!(w.pick_save_waits(), "still held after the timeout");
        let mut actions = Vec::new();
        assert!(!w.save_pick(&mut actions));
        assert!(actions.is_empty(), "no PickInfoUpdate with a nil parcel: {} actions", actions.len());
        assert!(w.pick_edit.as_ref().unwrap().0.location.is_none(), "not turned into a move");
        // a late reply gives its parcel, which the next save carries
        let parcel = Uuid::from_u128(4917);
        w.follow_pick(&PickInfo { parcel, ..info.clone() });
        assert!(!w.pick_save_waits());
        assert!(w.save_pick(&mut actions));
        assert!(
            matches!(&actions[..], [ProfileAction::Net(NetCommand::PickUpdate(pick))]
                if pick.id == id && pick.parcel == parcel && pick.desc == "Edited while waiting" && pick.pos_global == info.pos_global),
            "one content update with the replied parcel, no relocation request: {} actions",
            actions.len()
        );
    }

    /// #4916: the pick editors limit their text in bytes at the insertion,
    /// as LLTextEditor::addChar refuses a keystroke past
    /// mMaxTextByteLength: typing into a full text keeps its end, and a
    /// paste is cut to whole characters that fit.
    #[test]
    fn a_full_pick_text_refuses_what_does_not_fit_and_keeps_its_end() {
        use egui::TextBuffer as _;
        use egui::text::CharIndex;
        // a full description ending on a word: a letter typed in the middle
        // is refused, nothing is cut at the end
        let mut desc = format!("{}END", "a".repeat(PICK_DESC_MAX_BYTES - 3));
        let full = desc.clone();
        let mut buf = ByteLimited::new(&mut desc, PICK_DESC_MAX_BYTES);
        assert_eq!(buf.insert_text("x", CharIndex(10)), 0);
        assert_eq!(buf.insert_text("é", CharIndex(10)), 0, "an accented letter is 2 bytes");
        assert_eq!(desc, full);
        // one byte left: a 2-byte letter does not fit, a plain one does
        let mut desc = "a".repeat(PICK_DESC_MAX_BYTES - 1);
        let mut buf = ByteLimited::new(&mut desc, PICK_DESC_MAX_BYTES);
        assert_eq!(buf.insert_text("é", CharIndex(5)), 0);
        assert_eq!(buf.insert_text("b", CharIndex(5)), 1);
        assert_eq!(desc.len(), PICK_DESC_MAX_BYTES);
        assert_eq!(&desc[5..6], "b");
        // a paste of Japanese (3 bytes each) into 10 free bytes: 3 whole
        // characters, inserted in the middle, the text after them kept
        let mut desc = format!("{}tail", "a".repeat(PICK_DESC_MAX_BYTES - 14));
        let mut buf = ByteLimited::new(&mut desc, PICK_DESC_MAX_BYTES);
        assert_eq!(buf.insert_text("日本語のテキスト", CharIndex(2)), 3);
        assert_eq!(desc.len(), PICK_DESC_MAX_BYTES - 1);
        assert!(desc.starts_with("aa日本語a") && desc.ends_with("tail"));
        // styled letters (4 bytes each) in the name: whole letters only
        let mut name = String::new();
        let mut buf = ByteLimited::new(&mut name, PICK_NAME_MAX_BYTES);
        let styled = "\u{1D4D0}".repeat(100);
        assert_eq!(buf.insert_text(&styled, CharIndex(0)), PICK_NAME_MAX_BYTES / 4);
        assert!(name.chars().all(|c| c == '\u{1D4D0}') && name.len() <= PICK_NAME_MAX_BYTES);
        // deleting still works on a text already past the limit (from the
        // grid), which takes nothing more
        let mut long = "a".repeat(PICK_DESC_MAX_BYTES + 10);
        let mut buf = ByteLimited::new(&mut long, PICK_DESC_MAX_BYTES);
        assert_eq!(buf.insert_text("b", CharIndex(0)), 0);
        buf.delete_char_range(CharIndex(0)..CharIndex(20));
        assert_eq!(long.len(), PICK_DESC_MAX_BYTES - 10);
    }

    #[test]
    fn relocating_a_pick_refreshes_its_parcel_and_keeps_newer_content_edits() {
        let owner = Uuid::from_u128(40);
        let mut w = Window::new(owner);
        let mut info = PickInfo {
            id: Uuid::from_u128(41),
            parcel: Uuid::from_u128(42),
            pos_global: DVec3::new(256_001.0, 256_002.0, 30.0),
            ..Default::default()
        };
        w.follow_pick(&info);
        w.asked.insert(info.id);
        let (edit, _) = w.pick_edit.as_mut().unwrap();
        edit.pos.x += 256.0;
        edit.parcel = Uuid::nil();
        edit.location = Some("Moved".into());
        let mut actions = Vec::new();
        w.save_pick(&mut actions);
        assert!(matches!(&actions[..], [ProfileAction::Net(NetCommand::PickUpdate(pick)),
            ProfileAction::Net(NetCommand::PickInfoRequest { creator, pick: id })]
            if pick.parcel.is_nil() && pick.pos_global.x == 256_257.0 && *creator == owner && *id == info.id));
        w.ask(
            info.id,
            NetCommand::PickInfoRequest {
                creator: owner,
                pick: info.id,
            },
            &mut actions,
        );
        assert_eq!(actions.len(), 2);

        let (edit, _) = w.pick_edit.as_mut().unwrap();
        edit.desc = "New description".into();
        let expected = edit.pos;
        actions.clear();
        assert!(!save_all(&mut w, &mut actions)); // Done or Save while waiting
        close_or_confirm(&mut w, false);
        w.answer_close(CloseChoice::Save, &mut actions);
        assert!(w.open && w.confirm_close && has_unsaved(&w) && actions.is_empty());
        w.answer_close(CloseChoice::Cancel, &mut actions);
        assert!(w.open && !w.confirm_close && w.pick_save_waits());
        info.pos_global = expected + DVec3::new(0.0, 0.0, 0.001);
        info.parcel = Uuid::from_u128(43);
        w.follow_pick(&info);
        assert!(actions.is_empty() && has_unsaved(&w)); // receiving is never saving
        close_or_confirm(&mut w, false);
        w.answer_close(CloseChoice::Save, &mut actions);
        assert!(!w.open && !w.confirm_close);
        assert!(matches!(&actions[..], [ProfileAction::Net(NetCommand::PickUpdate(pick))]
            if pick.parcel == info.parcel && pick.pos_global == info.pos_global && pick.desc == "New description"));

        let (edit, _) = w.pick_edit.as_mut().unwrap();
        edit.pos.y += 256.0;
        edit.parcel = Uuid::nil();
        edit.location = Some("Moved again".into());
        w.follow_pick(&info);
        let (edit, base) = w.pick_edit.as_ref().unwrap();
        assert!(edit.parcel.is_nil() && edit.location.is_some());
        assert_eq!(base.parcel, info.parcel);
        let mut blocked = Window::new(owner);
        let mut draft = PickEdit {
            id: info.id,
            ..Default::default()
        };
        blocked.pick_edit = Some((draft.clone(), draft.clone()));
        draft.desc = "Discard this".into();
        blocked.pick_edit.as_mut().unwrap().0 = draft;
        close_or_confirm(&mut blocked, false);
        actions.clear();
        blocked.answer_close(CloseChoice::Ignore, &mut actions);
        assert!(!blocked.open && !blocked.confirm_close && actions.is_empty());
    }

    #[test]
    fn new_picks_get_an_id() {
        let e = PickEdit {
            name: "Plage".into(),
            ..Default::default()
        };
        let p = pick_of(&e);
        assert!(!p.id.is_nil());
        assert!(p.enabled);
        assert_eq!(p.name, "Plage");
    }
}
