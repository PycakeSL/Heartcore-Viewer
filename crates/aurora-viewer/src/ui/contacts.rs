// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   [Firestorm] newview/fscommon.cpp, newview/fscommon.h
//     Copyright (c) 2012 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
//   [Firestorm] newview/fscontactsfriendsmenu.cpp, newview/fscontactsfriendsmenu.h
//     Copyright (c) 2014 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
//   [Firestorm] newview/fsfloateraddtocontactset.cpp,
//   newview/fsfloatercontactsetconfiguration.cpp,
//   newview/fsfloatercontactsetconfiguration.h,
//   newview/fspanelcontactsets.cpp, newview/fspanelcontactsets.h
//     (C) 2013 Cinder Roxley @ Second Life
//     Boost Software License 1.0
//     with changes by PanteraPolnocy (contact set icons option)
//   [Firestorm] newview/fsfloatercontacts.cpp, newview/fsfloatercontacts.h
//     Copyright (C) 2013, The Phoenix Firestorm Project, Inc.
//     originally LGPL 2.1 only
//     with changes by Ansariel Hiller (friend list name options)
//   [Firestorm] newview/lggcontactsets.cpp, newview/lggcontactsets.h
//     Copyright (C) 2011 Greg Hendrickson (LordGregGreg Back)
//     originally LGPL 2.1 or later
//     with changes by PanteraPolnocy (friend colours by contact set)
//   [Firestorm] newview/llavataractions.cpp, newview/llavataractions.h, llui/llbutton.cpp,
//   llui/llbutton.h, newview/llfloateravatarpicker.cpp,
//   newview/llfloateravatarpicker.h, newview/llfloatergroupinvite.cpp,
//   newview/llfloatergroupinvite.h, llrender/llfontgl.cpp,
//   llrender/llfontgl.h, newview/llgroupactions.cpp, newview/llgroupactions.h,
//   newview/llgrouplist.cpp, newview/llgrouplist.h, llui/llmultifloater.cpp,
//   llui/llmultifloater.h, llui/llscrolllistctrl.cpp, llui/llscrolllistctrl.h,
//   newview/llpanelgroupgeneral.cpp, newview/llpanelgroupgeneral.h,
//   newview/roles_constants.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by PanteraPolnocy (FS:PP, group pinning and teleport offer
//     rejection)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Contacts window, port of Firestorm's FSFloaterContacts
//! (indra/newview/fsfloatercontacts.cpp, floater_fs_contacts.xml,
//! panel_fs_contacts_{friends,groups,sets}.xml, originally LGPL 2.1) and
//! FSPanelContactSets (fspanelcontactsets.cpp, originally under the Boost
//! Software License, Copyright (C) 2013 Cinder Roxley: its notice is at the
//! top of `ui/people/sets.rs` and in NOTICE.md): the
//! first tab of the Conversations window, or its own window once torn off
//! (ContactsTornOff), both of which show People's friends and groups
//! (`ui/people`). Here are that window, the prompts the friends', groups'
//! and contact sets' menus ask, and the rights of a friend.

use super::avatar_picker::AvatarPicker;
use super::widgets;
use crate::theme::Palette;
use crate::world::World;
use crate::world::contact_sets::{self, ContactSets};
use crate::world::names::NameScope;
use crate::world::social::rights;
use aurora_net::NetCommand;
use egui::{Color32, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub(crate) mod drag;
mod importing;
mod quick_sort;
mod set_editor;
mod set_options;
mod visuals;

pub use set_editor::DemoScroll;
pub(crate) use set_editor::EditorTab;
pub(crate) use visuals::{TileNumber, set_tile, set_tile_number};
#[cfg(test)]
mod window_tests;

/// Most friends one action applies to (MAX_FRIEND_SELECT, MAX_SELECTIONS).
const MAX_SELECT: usize = 20;
/// IM dialogs.
const IM_FRIENDSHIP_OFFERED: u8 = 38;
const IM_TELEPORT_REQUEST: u8 = 26;
/// Invitees of one teleport offer (OFFER_RECIPIENT_LIMIT, handle_lure_callback).
const MAX_LURES: usize = 250;
/// Length of the invitation (teleport_offer_invitation_max_length: 254 less
/// the 76 of the location SLURL send_lures adds).
pub const LURE_MESSAGE_MAX: usize = 178;

/// Firestorm settings of the contacts window.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ContactsSettings {
    /// ContactsTornOff: in its own window instead of the first tab of
    /// Conversations.
    pub torn_off: bool,
    /// Pill shown: 0 friends, 1 groups.
    pub tab: u8,
}

/// Where Contacts shows, as FSFloaterContacts::onOpen decides it
/// (indra/newview/fsfloatercontacts.cpp): its own window while
/// ContactsTornOff, the first tab of the Conversations window otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// The first tab of the Conversations window (LLMultiFloater::addFloater).
    Docked,
    /// Its own window (ContactsTornOff).
    TornOff,
}

pub fn placement(torn_off: bool) -> Placement {
    if torn_off { Placement::TornOff } else { Placement::Docked }
}

pub enum ContactsAction {
    /// The OfferTeleport prompt was confirmed: send the invitation.
    SendTeleportOffer { to: Vec<Uuid>, message: String },
    /// Sent as is (rights, friendship end, group activation...).
    Net(NetCommand),
    /// IM_FRIENDSHIP_OFFERED with the calling card folder.
    OfferFriendship { to: Uuid, message: String },
    /// Detach from / back into the Conversations window.
    ToggleTornOff,
}

/// Confirmations and text prompts (Firestorm notifications).
enum Dialog {
    RemoveFriends(Vec<Uuid>),
    /// Grant (true) / revoke the right to modify our objects: the rights
    /// each friend then gets, one friend or the selection
    /// (GrantModifyRights / GrantModifyRightsMultiple).
    ModifyRights {
        changes: Vec<(Uuid, i32)>,
        grant: bool,
    },
    LeaveGroup(Uuid),
    /// AddFriendWithMessage.
    Friendship {
        to: Uuid,
        message: String,
    },
    /// TeleportRequest prompt.
    TeleportRequest {
        to: Uuid,
        message: String,
    },
    /// RejectTeleportOffersModeWarning: no request while we reject them.
    RejectingTeleports,
    /// OfferTeleport: the invitation, "Join me in <region>" to edit.
    OfferTeleport {
        to: Vec<Uuid>,
        message: String,
    },
    AddSet(String),
    RemoveSet(String),
    RemoveFromSet {
        set: String,
        ids: Vec<Uuid>,
    },
    SetAlias {
        ids: Vec<Uuid>,
        alias: String,
    },
}

#[derive(Default)]
pub struct ContactsUi {
    import_job: Option<importing::Job>,
    /// An import whose file a save thread is writing, with its account.
    import_saving: Option<(Uuid, Box<crate::world::contact_sets::importing::Saving>)>,
    /// Contact set shown (None = the first one, else "All"); People's
    /// contact sets tab shows the same one.
    pub(crate) set_choice: Option<String>,
    dialog: Option<Dialog>,
    /// "Add to contact set" of the friend menu: (set, avatars).
    add_to_set: Option<(String, Vec<Uuid>)>,
    /// The residents a new set asked from a menu gets once created.
    new_set_members: Vec<Uuid>,
    picker: AvatarPicker,
    /// What the picker is open for.
    pick_for: Option<PickFor>,
    /// Contact set being configured (FSFloaterContactSetConfiguration).
    config: Option<String>,
    rename: String,
    /// The custom responses of the set being configured, by
    /// `ResponseMode::ALL`, as typed: saved when the field loses the focus
    /// or the window closes (the Legacy Viewer's commit on focus lost).
    response_edit: Option<(String, [String; 3])>,
    /// A name typed in the editor for a set left before it was applied:
    /// (that set, the name).
    pending_rename: Option<(String, String)>,
    /// AURORA_DEMO_SET_NOTICES=config-responses|config-bottom: the window
    /// scrolled down to the set's responses, or to its end.
    pub demo_scroll: Option<DemoScroll>,
    /// The set editor's tab, badge grid and preview distance.
    pub(crate) editor: set_editor::EditorUi,
    /// The options shared by every set (the gear of People's sets), and
    /// whether they were just asked for (shown whole and in front).
    options_open: bool,
    options_raise: bool,
    /// Quick sort of the friends in no set, while its window is open.
    quick_sort: Option<quick_sort::QuickSort>,
    /// Avatars whose profile picture the set editor wants.
    pub wanted_pics: HashSet<Uuid>,
}

impl ContactsUi {
    /// "Add…" of the friend list: the resident picker.
    pub fn pick_new_friend(&mut self) {
        self.pick_for = Some(PickFor::Friend);
        self.picker.open(PICKER_ID, false);
    }

    /// "Add friend" of any menu (AddFriendWithMessage).
    pub fn ask_friendship(&mut self, to: Uuid) {
        self.dialog = Some(Dialog::Friendship {
            to,
            message: String::new(),
        });
    }

    /// "Remove friend" of any menu (RemoveFromFriends).
    pub fn ask_remove_friend(&mut self, id: Uuid) {
        self.dialog = Some(Dialog::RemoveFriends(vec![id]));
    }

    /// Several friends, one confirmation (removeFriendsDialog).
    pub fn ask_remove_friends(&mut self, ids: Vec<Uuid>) {
        if !ids.is_empty() {
            self.dialog = Some(Dialog::RemoveFriends(ids));
        }
    }

    /// "Request teleport" of any menu (LLAvatarActions::teleportRequest):
    /// refused with a warning while we reject teleport offers and requests
    /// ourselves (FSRejectTeleportOffersMode).
    pub fn ask_teleport_request(&mut self, to: Uuid, rejecting: bool) {
        self.dialog = Some(if rejecting {
            Dialog::RejectingTeleports
        } else {
            Dialog::TeleportRequest {
                to,
                message: String::new(),
            }
        });
    }

    /// "Offer teleport" of any menu (handle_lure): the invitation to edit,
    /// "Join me in <region>", for at most `MAX_LURES` residents.
    pub fn ask_teleport_offer(&mut self, mut to: Vec<Uuid>, region: &str) {
        let mut seen = HashSet::new();
        to.retain(|id| seen.insert(*id));
        to.truncate(MAX_LURES);
        if to.is_empty() {
            return;
        }
        let message = aurora_i18n::tr!("common-join-me-in", region = region.to_string())
            .chars()
            .take(LURE_MESSAGE_MAX)
            .collect();
        self.dialog = Some(Dialog::OfferTeleport { to, message });
    }

    /// "Quit" of any group menu (GroupLeaveConfirmMember).
    pub fn ask_leave_group(&mut self, id: Uuid) {
        self.dialog = Some(Dialog::LeaveGroup(id));
    }

    /// The right to modify our objects changed from a profile: asked first,
    /// as from the list (GrantModifyRights / RevokeModifyRights).
    pub fn ask_modify_rights(&mut self, friend: Uuid, rights: i32, grant: bool) {
        self.ask_modify_rights_of(vec![(friend, rights)], grant);
    }

    /// The same for several friends at once, each with the rights it gets
    /// (`rights_for_selection`): one confirmation for all of them, as
    /// FSFloaterContacts::confirmModifyRights asks
    /// (GrantModifyRightsMultiple / RevokeModifyRightsMultiple).
    pub fn ask_modify_rights_of(&mut self, changes: Vec<(Uuid, i32)>, grant: bool) {
        if !changes.is_empty() {
            self.dialog = Some(Dialog::ModifyRights { changes, grant });
        }
    }

    /// "Add…" of a contact set: the resident picker, several at once.
    pub fn pick_for_set(&mut self, set: &str) {
        self.pick_for = Some(PickFor::Set(set.to_owned()));
        self.picker.open(PICKER_ID, true);
    }

    /// Residents taken out of a set, confirmed first (RemoveContactSetMember).
    pub fn ask_remove_from_set(&mut self, set: &str, ids: Vec<Uuid>) {
        if !ids.is_empty() {
            self.dialog = Some(Dialog::RemoveFromSet { set: set.to_owned(), ids });
        }
    }

    /// A new contact set, its name asked first.
    pub fn ask_new_set(&mut self) {
        self.ask_new_set_for(Vec::new());
    }

    /// "New contact set…" of a resident's menu: the new set's name asked
    /// (AddNewContactSet), then these residents added to it.
    pub fn ask_new_set_for(&mut self, ids: Vec<Uuid>) {
        self.new_set_members = ids;
        self.dialog = Some(Dialog::AddSet(aurora_i18n::tr!("ui-contacts-new-contact-set-2").into()));
    }

    /// The new set's prompt answered with `name` (the demo's captures).
    pub fn demo_answer_new_set(&mut self, world: &mut World, name: &str) {
        if matches!(self.dialog, Some(Dialog::AddSet(_))) {
            self.dialog = None;
            create_set(world, self, name);
        }
    }

    /// Delete a contact set, confirmed first.
    pub fn ask_remove_set(&mut self, set: &str) {
        self.dialog = Some(Dialog::RemoveSet(set.to_owned()));
    }

    /// FSFloaterContactSetConfiguration on `set`: name, color, sorting.
    pub fn configure_set(&mut self, set: &str) {
        if let Some(old) = self.config.clone()
            && old != set
        {
            self.editor = set_editor::EditorUi::default();
            // a name still being typed for the set left: applied on the
            // editor's next frame (it has the world)
            if self.rename.trim() != old {
                self.pending_rename = Some((old, std::mem::take(&mut self.rename)));
            }
        } else if self.config.is_none() {
            self.editor = set_editor::EditorUi::default();
        }
        self.rename = set.to_owned();
        self.config = Some(set.to_owned());
        self.editor.raise = true;
    }

    /// The set editor on `set`, at one of its tabs (the demo's captures).
    pub fn configure_set_at(&mut self, set: &str, tab: EditorTab) {
        self.configure_set(set);
        self.editor.tab = tab;
    }

    /// The set editor's badge grid unfolded (the demo's captures).
    pub fn demo_editor(&mut self, badges: bool) {
        self.editor.badges_open = badges;
        self.editor.reveal_badges = badges;
    }

    /// The nickname of `ids`, asked (SetAlias); the first one's nickname
    /// is offered to edit.
    pub fn ask_nickname(&mut self, world: &World, ids: Vec<Uuid>) {
        if ids.is_empty() {
            return;
        }
        let alias = ids
            .first()
            .and_then(|id| world.contact_sets.pseudonym(id))
            .filter(|a| *a != contact_sets::DN_REMOVED)
            .unwrap_or_default()
            .to_owned();
        self.dialog = Some(Dialog::SetAlias { ids, alias });
    }

    /// The window of the options shared by every set.
    pub fn open_set_options(&mut self) {
        self.options_open = true;
        self.options_raise = true;
    }

    /// Quick sort of the friends in no set, as they are now.
    pub fn open_quick_sort(&mut self, world: &World) {
        self.quick_sort = Some(quick_sort::QuickSort::new(world));
    }
}

/// A change of the contact sets or nicknames chosen in a menu or a sheet
/// (FSPanelContactSets' buttons), applied to the world by the app.
#[derive(Debug, Clone, PartialEq)]
pub enum SetEdit {
    Add {
        set: String,
        ids: Vec<Uuid>,
    },
    Move {
        from: String,
        to: String,
        ids: Vec<Uuid>,
    },
    Nickname {
        ids: Vec<Uuid>,
        alias: String,
    },
    ClearNickname(Vec<Uuid>),
    RemoveDisplayName(Vec<Uuid>),
    /// A set dragged to `index` of the priority order (0 is the highest).
    Reorder {
        set: String,
        index: usize,
    },
}

/// Apply `edit` to the contact sets (non-friends become extra avatars, as
/// LGGContactSets does).
pub fn apply_set_edit(world: &mut World, edit: SetEdit) {
    let social = &world.social;
    let is_friend = |id: &Uuid| social.is_friend(id);
    let sets = &mut world.contact_sets;
    match edit {
        SetEdit::Add { set, ids } => sets.add_to_set(&ids, &set, is_friend),
        SetEdit::Move { from, to, ids } => sets.move_to_set(&ids, &from, &to, is_friend),
        SetEdit::Nickname { ids, alias } => {
            if alias.trim().is_empty() {
                sets.clear_pseudonym(&ids, is_friend);
            } else {
                sets.set_pseudonym(&ids, alias.trim(), is_friend);
            }
        }
        SetEdit::ClearNickname(ids) => sets.clear_pseudonym(&ids, is_friend),
        SetEdit::RemoveDisplayName(ids) => sets.remove_display_name(&ids, is_friend),
        SetEdit::Reorder { set, index } => sets.move_priority_to(&set, index),
    }
}

/// The confirmations and prompts, shown whether the contact list is open
/// or not (they are also asked from the other right-click menus and from
/// People), the editor of a contact set, the options of all sets and
/// Quick sort (`pics`: the residents' profile pictures).
pub fn dialog_windows(
    ctx: &egui::Context,
    p: &Palette,
    world: &mut World,
    st: &mut ContactsUi,
    pics: &HashMap<Uuid, egui::TextureHandle>,
) -> Vec<ContactsAction> {
    importing::poll(world, st);
    let mut actions = Vec::new();
    // the resident picker shared with About Land (LLFloaterAvatarPicker),
    // also opened by the friends tab of the People window
    if let Some(ids) = st.picker.show(ctx, p, world)
        && let Some(what) = st.pick_for.take()
    {
        picked(world, st, what, ids);
    }
    if let Some((set, ids)) = st.add_to_set.take() {
        picked(world, st, PickFor::Set(set), ids);
    }
    dialogs(ctx, p, world, st, &mut actions);
    set_editor::window(ctx, p, world, st, pics);
    set_options::window(ctx, p, world, st);
    quick_sort::window(ctx, p, world, st, pics);
    actions
}

/// Selection after a click (LLScrollListCtrl: Ctrl toggles, Shift extends
/// from the last clicked row), at most MAX_SELECT rows.
pub(crate) fn click_select(sel: &mut Vec<Uuid>, anchor: &mut Option<Uuid>, order: &[Uuid], id: Uuid, mods: egui::Modifiers) {
    if mods.command {
        if let Some(i) = sel.iter().position(|s| *s == id) {
            sel.remove(i);
        } else if sel.len() < MAX_SELECT {
            sel.push(id);
        }
        *anchor = Some(id);
    } else if mods.shift
        && let Some(a) = anchor.and_then(|a| order.iter().position(|x| *x == a))
        && let Some(b) = order.iter().position(|x| *x == id)
    {
        let (lo, hi) = (a.min(b), a.max(b));
        *sel = order[lo..=hi].iter().take(MAX_SELECT).copied().collect();
    } else {
        *sel = vec![id];
        *anchor = Some(id);
    }
}

/// The rights each friend gets when the box of right `bit` is set `on` on
/// the row of `clicked`, for the friends whose rights change. A box of a
/// row that is part of the selection sets every selected friend, as
/// LLScrollListCtrl::handleClick gives the clicked cell's value to the
/// cells of the other selected rows and FSFloaterContacts::
/// applyRightsToFriends sends them all; a box of a row outside it sets
/// that friend alone. Each friend then gets its own GrantUserRights, as a
/// single friend's change already did.
pub(crate) fn rights_for_selection(
    friends: &[crate::world::social::Friend],
    selection: &[Uuid],
    clicked: Uuid,
    bit: i32,
    on: bool,
) -> Vec<(Uuid, i32)> {
    let targets: &[Uuid] = if selection.contains(&clicked) {
        selection
    } else {
        std::slice::from_ref(&clicked)
    };
    targets
        .iter()
        .filter_map(|id| friends.iter().find(|f| f.id == *id))
        .filter_map(|f| {
            let rights = rights_after(f.rights_given, bit, on);
            (rights != f.rights_given).then_some((f.id, rights))
        })
        .collect()
}

/// The rights we give after ticking a box (applyRightsToFriends): the map
/// needs the online status, so they go on / off together.
pub(crate) fn rights_after(current: i32, bit: i32, on: bool) -> i32 {
    match (bit, on) {
        (rights::ONLINE_STATUS, false) => current & !(rights::ONLINE_STATUS | rights::MAP_LOCATION),
        (rights::MAP_LOCATION, true) => current | rights::MAP_LOCATION | rights::ONLINE_STATUS,
        (b, true) => current | b,
        (b, false) => current & !b,
    }
}

/// A contact set's color (0..1 RGBA) on screen.
pub(crate) fn color32(c: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
        (c[3] * 255.0) as u8,
    )
}

/// Group limit of the account (LLAgentBenefitsMgr group_membership_limit).
pub(crate) fn group_limit(world: &World) -> usize {
    world
        .login
        .as_ref()
        .map(|l| {
            let b = l.raw["account_level_benefits"]["group_membership_limit"].as_i32();
            if b > 0 { b } else { l.raw["max-agent-groups"].as_i32() }
        })
        .filter(|n| *n > 0)
        .unwrap_or(0) as usize
}

/// The torn-off Contacts window (floater_fs_contacts.xml, 396 × 390); its
/// title bar button docks it back into Conversations. It shows what the
/// docked tab shows (#961): People's friends tab (`friends`, the same pane
/// state as the docked tab, so the filter, selection and sheet carry over).
pub fn window(
    ctx: &egui::Context,
    p: &Palette,
    world: &mut World,
    st: &mut ContactsUi,
    settings: &mut ContactsSettings,
    friends: super::people::FriendsPane<'_, '_>,
    open: &mut bool,
) -> (Vec<ContactsAction>, Vec<super::people::PeopleAction>) {
    let was_open = *open;
    let mut dock = *open && super::chat::docking::title_drop(ctx, p, "contacts");
    let mut people = Vec::new();
    let screen = ctx.content_rect();
    let mut actions = Vec::new();
    widgets::Floater::new(
        "contacts",
        aurora_i18n::tr!("common-contacts"),
        egui::pos2(screen.left() + 40.0, screen.bottom() - 460.0),
        Vec2::new(430.0, 390.0),
    )
    .menu_action("login-2", aurora_i18n::tr!("ui-contacts-attach-to-conversations"), &mut dock)
    .show(ctx, p, open, |ui| {
        // the docked pane's spacing (`chat::workspace`)
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        people = super::people::friends_pane(ui, p, world, friends, st);
    });
    if dock {
        actions.push(ContactsAction::ToggleTornOff);
    } else if was_open && !*open {
        // Closing a detached pinned tab returns it to its host without
        // opening that host (#1026).
        settings.torn_off = false;
    }
    (actions, people)
}

/// The resident picker of the contacts window: what it was opened for.
enum PickFor {
    /// "Add…" of the friend list (LLFloaterAvatarPicker with
    /// isItemsFreeOfFriends).
    Friend,
    /// "Add…" of a contact set.
    Set(String),
}

/// The picker id: one window, whichever list opened it.
const PICKER_ID: &str = "contacts_avatar_picker";

/// Avatars chosen in the picker.
fn picked(world: &mut World, st: &mut ContactsUi, what: PickFor, ids: Vec<Uuid>) {
    match what {
        PickFor::Friend => {
            // onAvatarPicked → requestFriendshipDialog; the Legacy Viewer's
            // picker refuses friends (isItemsFreeOfFriends), the shared one does not
            match ids.iter().find(|id| **id != world.agent_id && !world.social.is_friend(id)) {
                Some(to) => {
                    st.dialog = Some(Dialog::Friendship {
                        to: *to,
                        message: aurora_i18n::tr!("ui-contacts-would-you-like-to-be-my-friend").into(),
                    })
                }
                None => {
                    if let Some(id) = ids.first() {
                        let name = world.social.name_in(NameScope::Roster, id);
                        world.system_notice(
                            aurora_i18n::tr!("ui-contacts-is-already-your-friend", name = name.to_string()),
                            crate::world::notice_topics::Topic::People,
                        );
                    }
                }
            }
        }
        PickFor::Set(set) => {
            let social = &world.social;
            world.contact_sets.add_to_set(&ids, &set, |id| social.is_friend(id));
        }
    }
}

// ------------------------------------------------------------------ dialogs

/// Swatch of a contact set's color (linear, straight alpha, as egui's
/// color button edited it): the new color when it changed.
pub(super) fn set_color_button(ui: &mut egui::Ui, p: &Palette, id: &str, color: [f32; 4]) -> Option<[f32; 4]> {
    let [r, g, b, a] = color;
    let mut srgba = Color32::from(egui::Rgba::from_rgba_unmultiplied(r, g, b, a)).to_srgba_unmultiplied();
    let changed = widgets::color_button(ui, p, id, &mut srgba, true).changed();
    let [r, g, b, a] = srgba;
    changed.then(|| egui::Rgba::from(Color32::from_rgba_unmultiplied(r, g, b, a)).to_rgba_unmultiplied())
}

/// The pending confirmation or prompt, as a modal window.
fn dialogs(ctx: &egui::Context, p: &Palette, world: &mut World, st: &mut ContactsUi, actions: &mut Vec<ContactsAction>) {
    let Some(d) = st.dialog.as_mut() else {
        return;
    };
    let name = |id: &Uuid| world.social.name_in(NameScope::Roster, id);
    // removing a friend, a set or its members is the destructive answer
    let (icon, kind) = match d {
        Dialog::RemoveFriends(_) | Dialog::RemoveSet(_) | Dialog::RemoveFromSet { .. } => ("trash-filled", widgets::ActionKind::Danger),
        _ => ("check", widgets::ActionKind::Primary),
    };
    let (title, text, ok, has_input) = match d {
        Dialog::RemoveFriends(ids) if ids.len() == 1 => (
            aurora_i18n::tr!("ui-contacts-remove-a-friend"),
            aurora_i18n::tr!(
                "ui-contacts-do-you-want-to-remove-from-your-friends-list",
                value0 = name(&ids[0]).to_string()
            ),
            aurora_i18n::tr!("common-ok"),
            false,
        ),
        Dialog::RemoveFriends(_) => (
            aurora_i18n::tr!("ui-contacts-remove-from-friends"),
            aurora_i18n::tr!("ui-contacts-do-you-want-to-remove-multiple-residents-from-your").into(),
            aurora_i18n::tr!("common-ok"),
            false,
        ),
        // GrantModifyRightsMultiple / RevokeModifyRightsMultiple for
        // several friends (FSFloaterContacts::confirmModifyRights)
        Dialog::ModifyRights { changes, grant: true } if changes.len() > 1 => (
            aurora_i18n::tr!("ui-contacts-modify-rights"),
            aurora_i18n::tr!("ui-contacts-grant-modify-rights-selected").into(),
            aurora_i18n::tr!("common-yes"),
            false,
        ),
        Dialog::ModifyRights { changes, grant: false } if changes.len() > 1 => (
            aurora_i18n::tr!("ui-contacts-modify-rights"),
            aurora_i18n::tr!("ui-contacts-revoke-modify-rights-selected").into(),
            aurora_i18n::tr!("common-yes"),
            false,
        ),
        Dialog::ModifyRights { changes, grant: true } => (
            aurora_i18n::tr!("ui-contacts-modify-rights"),
            aurora_i18n::tr!(
                "ui-contacts-granting-modify-rights-lets-another-resident-change-delete-or",
                value0 = changes.first().map(|(friend, _)| name(friend).to_string()).unwrap_or_default()
            ),
            aurora_i18n::tr!("common-yes"),
            false,
        ),
        Dialog::ModifyRights { changes, .. } => (
            aurora_i18n::tr!("ui-contacts-modify-rights"),
            aurora_i18n::tr!(
                "ui-contacts-do-you-want-to-revoke-s-edit-permissions",
                value0 = changes.first().map(|(friend, _)| name(friend).to_string()).unwrap_or_default()
            ),
            aurora_i18n::tr!("common-yes"),
            false,
        ),
        Dialog::LeaveGroup(g) => {
            let n = world.groups.group(g).map(|g| g.name.clone()).unwrap_or_default();
            (
                aurora_i18n::tr!("ui-contacts-leave-group"),
                aurora_i18n::tr!("ui-contacts-leave-group-2", n = n.to_string()),
                aurora_i18n::tr!("common-quit"),
                false,
            )
        }
        Dialog::Friendship { to, .. } => (
            aurora_i18n::tr!("common-become-friends"),
            aurora_i18n::tr!(
                "ui-contacts-you-can-track-your-friends-on-the-map-and",
                value0 = name(to).to_string()
            ),
            aurora_i18n::tr!("common-ok"),
            true,
        ),
        Dialog::TeleportRequest { to, .. } => (
            aurora_i18n::tr!("common-request-teleport"),
            aurora_i18n::tr!("ui-contacts-ask-to-teleport-you", value0 = name(to).to_string()),
            aurora_i18n::tr!("common-send"),
            true,
        ),
        Dialog::RejectingTeleports => (
            aurora_i18n::tr!("common-request-teleport"),
            aurora_i18n::tr!("ui-contacts-no-teleport-request-while-rejecting").into(),
            aurora_i18n::tr!("common-ok"),
            false,
        ),
        Dialog::OfferTeleport { to, .. } => {
            let text = if to.len() > 1 {
                aurora_i18n::tr!("ui-contacts-offer-teleport-to-residents", count = to.len())
            } else {
                aurora_i18n::tr!("ui-contacts-offer-teleport-to", value0 = name(&to[0]).to_string())
            };
            (
                aurora_i18n::tr!("common-offer-teleport"),
                text,
                aurora_i18n::tr!("common-send"),
                true,
            )
        }
        Dialog::AddSet(_) => (
            aurora_i18n::tr!("ui-contacts-new-contact-set"),
            aurora_i18n::tr!("ui-contacts-create-a-new-contact-set-named").into(),
            aurora_i18n::tr!("ui-contacts-create"),
            true,
        ),
        Dialog::RemoveSet(s) => (
            aurora_i18n::tr!("ui-contacts-delete-a-contact-set"),
            aurora_i18n::tr!("ui-contacts-are-you-sure-you-want-to-delete-you-cannot", s = s.to_string()),
            aurora_i18n::tr!("common-ok"),
            false,
        ),
        Dialog::RemoveFromSet { set, ids } => {
            let target = if ids.len() > 1 { ids.len().to_string() } else { name(&ids[0]) };
            let text = if ids.len() > 1 {
                aurora_i18n::tr!(
                    "ui-contacts-are-you-sure-you-want-to-remove-these-avatars",
                    target = target.to_string(),
                    set = set.to_string()
                )
            } else {
                aurora_i18n::tr!(
                    "ui-contacts-are-you-sure-you-want-to-remove-from",
                    target = target.to_string(),
                    set = set.to_string()
                )
            };
            (
                aurora_i18n::tr!("ui-contacts-remove-from-contact-set"),
                text,
                aurora_i18n::tr!("common-ok"),
                false,
            )
        }
        Dialog::SetAlias { ids, .. } => {
            let text = if ids.len() > 1 {
                aurora_i18n::tr!("ui-contacts-enter-an-alias-for-avatars", value0 = format!("{}", ids.len()))
            } else {
                aurora_i18n::tr!("ui-contacts-enter-an-alias-for", value0 = name(&ids[0]).to_string())
            };
            (
                aurora_i18n::tr!("ui-contacts-nickname"),
                text,
                aurora_i18n::tr!("ui-contacts-create"),
                true,
            )
        }
    };
    let notice = matches!(d, Dialog::RejectingTeleports);
    // where an offer leads: our region, with its rating badge
    let here = matches!(d, Dialog::OfferTeleport { .. })
        .then(|| {
            world
                .main()
                .and_then(|r| r.info.as_ref())
                .map(|i| (world.rlva_region_label(), i.sim_access))
        })
        .flatten();
    let mut done: Option<bool> = None;
    let modal = crate::ui::widgets::Modal::new(egui::Id::unique("contacts_dialog")).show(ctx, |ui| {
        ui.set_width(360.0);
        ui.label(RichText::new(title).size(15.0).strong().color(p.ink));
        ui.add_space(6.0);
        ui.label(RichText::new(&text).size(12.5).color(p.muted));
        if let Some((region, access)) = &here {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                widgets::maturity_badge_of(ui, p, *access, 14.0);
                ui.label(RichText::new(region).size(12.5).color(p.ink));
            });
        }
        if has_input {
            ui.add_space(6.0);
            let limit = if matches!(d, Dialog::OfferTeleport { .. }) {
                LURE_MESSAGE_MAX
            } else {
                usize::MAX
            };
            // (a message may stay empty; a set's or an alias's name may not)
            let (buf, optional) = match d {
                Dialog::Friendship { message, .. } | Dialog::TeleportRequest { message, .. } | Dialog::OfferTeleport { message, .. } => {
                    (message, true)
                }
                Dialog::AddSet(s) => (s, false),
                Dialog::SetAlias { alias, .. } => (alias, false),
                _ => unreachable!("dialog without input"),
            };
            let mut field = egui::TextEdit::singleline(buf).char_limit(limit).desired_width(f32::INFINITY);
            if optional {
                field = field.hint_text(aurora_i18n::tr!("ui-contacts-message-optional-hint"));
            }
            let r = ui.add(field).on_hover_text(aurora_i18n::tr!("ui-contacts-enter-confirms-tip"));
            // Enter in the field answers as the main button does, whether
            // the field still holds the focus or has just given it up
            if (r.has_focus() || r.lost_focus()) && widgets::enter_pressed(ui) {
                done = Some(true);
            }
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let size = Vec2::new(0.0, 26.0);
            if widgets::action_button(ui, p, icon, ok, kind, size).clicked() {
                done = Some(true);
            }
            // a warning has nothing to cancel
            let cancel = aurora_i18n::tr!("common-cancel");
            if !notice && widgets::action_button(ui, p, "x", cancel, widgets::ActionKind::Flat, size).clicked() {
                done = Some(false);
            }
        });
    });
    if modal.should_close() && done.is_none() {
        done = Some(false);
    }
    let Some(confirmed) = done else {
        return;
    };
    let Some(d) = st.dialog.take() else {
        return;
    };
    if !confirmed {
        return;
    }
    let friends: Vec<Uuid> = world.social.friends.iter().map(|f| f.id).collect();
    let is_friend = |id: &Uuid| friends.contains(id);
    match d {
        Dialog::RemoveFriends(ids) => {
            for id in ids {
                actions.push(ContactsAction::Net(NetCommand::TerminateFriendship(id)));
            }
        }
        Dialog::ModifyRights { changes, .. } => {
            actions.extend(
                changes
                    .into_iter()
                    .map(|(friend, rights)| ContactsAction::Net(NetCommand::GrantUserRights { friend, rights })),
            );
        }
        Dialog::LeaveGroup(g) => actions.push(ContactsAction::Net(NetCommand::LeaveGroup(g))),
        Dialog::Friendship { to, message } => actions.push(ContactsAction::OfferFriendship { to, message }),
        Dialog::TeleportRequest { to, message } => actions.push(ContactsAction::Net(NetCommand::SendImDialog {
            to,
            dialog: IM_TELEPORT_REQUEST,
            id: Uuid::nil(),
            message,
            bucket: Vec::new(),
        })),
        Dialog::RejectingTeleports => {}
        Dialog::OfferTeleport { to, message } => actions.push(ContactsAction::SendTeleportOffer { to, message }),
        Dialog::AddSet(name) => create_set(world, st, &name),
        Dialog::RemoveSet(set) => {
            world.contact_sets.remove_set(&set, is_friend);
            st.set_choice = None;
        }
        Dialog::RemoveFromSet { set, ids } => {
            world.contact_sets.remove_from_set(&ids, &set, is_friend);
        }
        Dialog::SetAlias { ids, alias } => world.contact_sets.set_pseudonym(&ids, &alias, is_friend),
    }
}

/// AddNewContactSet answered: the set created and shown, with the
/// residents of the menu that asked for it (none from the lists' "+").
fn create_set(world: &mut World, st: &mut ContactsUi, name: &str) {
    let members = std::mem::take(&mut st.new_set_members);
    if !world.contact_sets.add_set(name) {
        return;
    }
    let name = name.trim().to_owned();
    if !members.is_empty() {
        let social = &world.social;
        world.contact_sets.add_to_set(&members, &name, |id| social.is_friend(id));
    }
    st.set_choice = Some(name);
}

/// IM_FRIENDSHIP_OFFERED as sent by LLAvatarActions::requestFriendship.
pub fn friendship_offer(to: Uuid, message: String, calling_cards: Uuid) -> NetCommand {
    NetCommand::SendImDialog {
        to,
        dialog: IM_FRIENDSHIP_OFFERED,
        id: calling_cards,
        message,
        bucket: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn a_torn_off_contacts_stays_in_its_window() {
        assert_eq!(placement(false), Placement::Docked);
        assert_eq!(placement(true), Placement::TornOff);
    }

    #[test]
    fn selection_rules() {
        let order: Vec<Uuid> = (1..=5).map(id).collect();
        let (mut sel, mut anchor) = (Vec::new(), None);
        let none = egui::Modifiers::NONE;
        click_select(&mut sel, &mut anchor, &order, id(2), none);
        assert_eq!(sel, vec![id(2)]);
        click_select(&mut sel, &mut anchor, &order, id(4), egui::Modifiers::SHIFT);
        assert_eq!(sel, vec![id(2), id(3), id(4)]);
        click_select(&mut sel, &mut anchor, &order, id(3), egui::Modifiers::COMMAND);
        assert_eq!(sel, vec![id(2), id(4)]);
        click_select(&mut sel, &mut anchor, &order, id(5), none);
        assert_eq!(sel, vec![id(5)]);
    }

    #[test]
    fn a_rights_box_of_the_selection_sets_every_selected_friend() {
        use crate::world::social::Friend;
        let friend = |n, rights_given| Friend {
            id: id(n),
            online: true,
            rights_given,
            rights_has: 0,
        };
        let (online, map, modify) = (rights::ONLINE_STATUS, rights::MAP_LOCATION, rights::MODIFY_OBJECTS);
        let friends = vec![friend(1, online), friend(2, online | map | modify), friend(3, 0), friend(4, online)];
        // a box of a selected row: every selected friend whose rights
        // change, the map going with the online status
        assert_eq!(
            rights_for_selection(&friends, &[id(1), id(2), id(3)], id(2), online, false),
            vec![(id(1), 0), (id(2), modify)]
        );
        assert_eq!(
            rights_for_selection(&friends, &[id(1), id(3)], id(3), online, true),
            vec![(id(3), online)]
        );
        assert_eq!(
            rights_for_selection(&friends, &[id(3), id(4)], id(4), map, true),
            vec![(id(3), online | map), (id(4), online | map)]
        );
        // a box of a row outside the selection: that friend alone
        assert_eq!(
            rights_for_selection(&friends, &[id(1), id(2)], id(4), online, false),
            vec![(id(4), 0)]
        );
        // a selected resident who is no longer a friend is left out
        assert_eq!(
            rights_for_selection(&friends, &[id(1), id(9)], id(1), modify, true),
            vec![(id(1), online | modify)]
        );
    }

    #[test]
    fn modify_rights_are_asked_once_for_the_whole_selection() {
        let mut st = ContactsUi::default();
        st.ask_modify_rights_of(Vec::new(), true);
        assert!(st.dialog.is_none(), "nothing to change, nothing to ask");
        st.ask_modify_rights_of(vec![(id(1), 5), (id(2), 4)], true);
        assert!(matches!(&st.dialog, Some(Dialog::ModifyRights { changes, grant: true }) if changes.len() == 2));
        st.ask_modify_rights(id(3), 0, false);
        assert!(matches!(&st.dialog, Some(Dialog::ModifyRights { changes, grant: false }) if *changes == vec![(id(3), 0)]));
    }

    #[test]
    fn teleport_prompts() {
        let mut st = ContactsUi::default();
        // a request while we reject teleports only warns
        st.ask_teleport_request(id(2), true);
        assert!(matches!(st.dialog, Some(Dialog::RejectingTeleports)));
        st.ask_teleport_request(id(2), false);
        assert!(matches!(&st.dialog, Some(Dialog::TeleportRequest { to, message }) if *to == id(2) && message.is_empty()));
        // an offer: the invitation names the region, within its length,
        // for each invitee once and at most MAX_LURES of them
        st.ask_teleport_offer(vec![id(3), id(3), id(4)], "Ahern");
        let Some(Dialog::OfferTeleport { to, message }) = &st.dialog else {
            panic!("no teleport offer prompt");
        };
        assert_eq!(to, &[id(3), id(4)]);
        assert!(message.contains("Ahern"), "{message}");
        st.ask_teleport_offer((0..300).map(id).collect(), &"x".repeat(300));
        let Some(Dialog::OfferTeleport { to, message }) = &st.dialog else {
            panic!("no teleport offer prompt");
        };
        assert_eq!(to.len(), MAX_LURES);
        assert_eq!(message.chars().count(), LURE_MESSAGE_MAX);
    }

    #[test]
    fn a_new_set_asked_from_a_menu_gets_its_resident() {
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        let mut st = ContactsUi::default();
        st.ask_new_set_for(vec![id(7)]);
        assert!(matches!(st.dialog, Some(Dialog::AddSet(_))));
        create_set(&mut world, &mut st, " Circle ");
        assert_eq!(world.contact_sets.friend_sets(&id(7)), vec!["Circle".to_string()]);
        assert_eq!(st.set_choice.as_deref(), Some("Circle"));
        // the lists' "+" creates an empty set, even after a menu's one
        st.ask_new_set_for(vec![id(8)]);
        st.ask_new_set();
        create_set(&mut world, &mut st, "Other");
        assert!(world.contact_sets.is_valid("Other"));
        assert!(world.contact_sets.friend_sets(&id(8)).is_empty());
        // a name already taken creates nothing and adds nobody
        st.ask_new_set_for(vec![id(9)]);
        create_set(&mut world, &mut st, "Circle");
        assert!(world.contact_sets.friend_sets(&id(9)).is_empty());
    }
}
