// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloaterim.cpp, newview/fsfloaterim.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/fsfloaternearbychat.cpp, newview/fsnearbychathub.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, Zi Ree @ Second Life
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The menu of a conversation's head: the actions of the toolbar of
//! Firestorm's IM panel (FSFloaterIM) that have no button of their own
//! (`head.rs`).

use super::{ChatUi, ConvAction, close_tip};
use crate::theme::Palette;
use crate::ui::context::CtxAction;
use crate::ui::menu;
use crate::world::World;

/// The rows of the conversation's menu, the head's "…".
pub(super) fn more_items(ui: &mut egui::Ui, p: &Palette, world: &World, st: &mut ChatUi, actions: &mut Vec<ConvAction>, group: bool) {
    let selected = st.selected;
    let search = st.searches.entry(selected).or_default();
    let filtering = search.filter.is_some();
    {
        match selected {
            Some(other) if group => {
                if super::head::can_add_people(world, &other)
                    && menu::item(ui, p, super::head::ADD_PEOPLE_ICON, aurora_i18n::tr!("ui-call-add-people"))
                {
                    actions.push(ConvAction::PickPeople(other));
                }
                if world.groups.is_member(&other)
                    && menu::item(ui, p, "message-off", aurora_i18n::tr!("common-stop-receiving-this-group-s-chat"))
                {
                    actions.push(ConvAction::BlockGroupChat(other));
                }
            }
            Some(other) => {
                if menu::item(ui, p, "send-filled", aurora_i18n::tr!("common-offer-teleport")) {
                    actions.push(ConvAction::OfferTeleport(other));
                }
                if menu::item_if(
                    ui,
                    p,
                    super::head::REQUEST_TELEPORT_ICON,
                    aurora_i18n::tr!("common-request-teleport"),
                    world.social.can_request_teleport(&other),
                ) {
                    crate::ui::context::request(ui.ctx(), CtxAction::RequestTeleport(other));
                }
                if menu::item(ui, p, super::head::ADD_PEOPLE_ICON, aurora_i18n::tr!("ui-call-add-people")) {
                    actions.push(ConvAction::PickPeople(other));
                }
                {
                    // the friendship offer of the residents' menus, and the
                    // inventory to drag what to give onto the conversation
                    if !world.social.is_friend(&other) && menu::item(ui, p, "user-plus", aurora_i18n::tr!("common-become-friends")) {
                        crate::ui::context::request(ui.ctx(), CtxAction::AddFriend(other));
                    }
                    if menu::item(ui, p, "gift-filled", aurora_i18n::tr!("ui-chat-give-from-inventory")) {
                        actions.push(ConvAction::OpenInventory);
                    }
                }
                if menu::item_if(
                    ui,
                    p,
                    "coin-filled",
                    aurora_i18n::tr!("ui-chat-pay"),
                    crate::ui::context::can_pay_resident(world),
                ) {
                    crate::ui::context::request(ui.ctx(), crate::ui::context::CtxAction::PayResident(other));
                }
                // FSFloaterIM's sysinfo button (SysinfoButtonInIM), as a menu row
                if menu::item(ui, p, "device-desktop-filled", aurora_i18n::tr!("ui-chat-send-system-info")) {
                    actions.push(ConvAction::SendSysinfo(other));
                }
                let blocked = world.is_avatar_blocked(&other);
                let label = if blocked {
                    aurora_i18n::tr!("common-unblock")
                } else {
                    aurora_i18n::tr!("common-block")
                };
                if menu::item(ui, p, "ban", label) {
                    actions.push(ConvAction::ToggleBlock(other));
                }
            }
            None => {}
        }
        if menu::check(
            ui,
            p,
            "search-filled",
            aurora_i18n::tr!("ui-chat-filter-conversation"),
            filtering,
            true,
        ) {
            search.filter = if filtering { None } else { Some(String::new()) };
        }
        // the whole transcript, when this account keeps them
        if world.chat_log.dir().is_some() && menu::item(ui, p, "history", aurora_i18n::tr!("common-view-conversation-history")) {
            crate::ui::context::request(ui.ctx(), CtxAction::ShowHistory(selected));
        }
        // the nearby chat cannot be closed, as in Firestorm
        if let Some(other) = selected {
            menu::separator(ui, p);
            if menu::item(ui, p, "x", close_tip(world, &other)) {
                actions.push(ConvAction::Close(other));
            }
        }
    }
}
