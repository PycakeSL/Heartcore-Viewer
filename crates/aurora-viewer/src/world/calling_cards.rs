// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llmessage/llavatarname.cpp, llmessage/llavatarnamecache.cpp,
//   newview/llinventorymodel.cpp, newview/llviewerinventory.cpp,
//   newview/llviewermenu.cpp, newview/llviewermessage.cpp
//     Copyright (C) 2010-2014, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Calling cards other residents offer us, and our answers. Port of
//! process_offer_callingcard and callingcard_offer_callback
//! (indra/newview/llviewermessage.cpp), originally LGPL 2.1. The card itself
//! is created by the server in the Calling Cards folder the acceptance names,
//! and reaches the inventory as any other new item. A card that names its
//! resident by key takes the resident's user name (`name_calling_cards`).

use super::World;
use super::notifications::{Data, Kind};
use aurora_net::NetCommand;
use uuid::Uuid;

impl World {
    /// LLInventoryModel::updateItem (indra/newview/llinventorymodel.cpp): a
    /// calling card naming its resident by key is renamed, in our inventory
    /// only, to the user name LLAvatarNameCache gives
    /// (LLAvatarName::getUserName, "Jane Doe" or "janedoe" for a Resident),
    /// asked for when not known yet (#3473). The inventory shows it as the
    /// Legacy Viewer does, unfiltered by RLVa (`NameScope::Roster`).
    pub fn name_calling_cards(&mut self) -> bool {
        let names = &self.social.avatar_names;
        self.inventory
            .name_calling_cards(|id| names.get_in(super::names::NameScope::Roster, &id).map(|n| n.user_name()))
    }

    /// process_offer_callingcard: from an avatar in sight only (its name
    /// comes from the object); declined at once in do not disturb or when
    /// their text is blocked, else asked.
    pub(super) fn on_calling_card_offer(&mut self, from: Uuid, tx: Uuid, region: aurora_net::RegionHandle) {
        let Some(name) = self
            .objects
            .index_of_uuid(&from)
            .and_then(|i| self.objects.get(i))
            .filter(|o| o.is_avatar())
            .and_then(|o| o.display_name())
        else {
            log::warn!("calling card offer from an unknown source {from}");
            return;
        };
        if self.status.dnd || self.mutes.text_muted(&from, &name) {
            self.groups.out.push(NetCommand::AnswerCallingCard {
                handle: region,
                transaction: tx,
                folder: None,
            });
            self.calling_card_declined(from);
            return;
        }
        let id = self.notifications.push(
            Kind::Friendship,
            aurora_i18n::tr!("world-calling-card-offer", name = name.clone()),
            aurora_i18n::tr!("world-calling-card-offer-body"),
            Data::CallingCard { from, tx, region },
        );
        self.notifications
            .link_name(id, name, super::notifications::NameTarget::Avatar(from));
    }

    /// send_do_not_disturb_message after a declined offer: our do not
    /// disturb response, when we are in do not disturb.
    pub(super) fn calling_card_declined(&mut self, from: Uuid) {
        if self.status.dnd {
            let text = self.dnd_response();
            self.auto_im(from, Uuid::nil(), &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::avatar::AvatarLibrary;
    use crate::world::notifications::Response;
    use std::sync::Arc;

    fn world() -> World {
        let mut w = World::new(Arc::new(AvatarLibrary::load()));
        for e in crate::demo::events() {
            w.apply(e);
        }
        w.take_social_commands();
        w
    }

    #[test]
    fn an_offer_is_asked_then_accepted_into_the_calling_cards_folder() {
        let mut w = world();
        let wolf = crate::demo::DEMO_LOUP;
        // the demo blocks the wolf: his offers are declined without asking
        let tx = Uuid::from_u128(5);
        w.on_calling_card_offer(wolf, tx, 7);
        if w.mutes.text_muted(&wolf, "") {
            let sent = w.take_social_commands();
            assert!(matches!(
                sent.as_slice(),
                [NetCommand::AnswerCallingCard { handle: 7, transaction, folder: None }] if *transaction == tx
            ));
            w.unblock(wolf, "", 0);
            w.take_social_commands();
            w.on_calling_card_offer(wolf, tx, 7);
        }
        let id = w
            .notifications
            .list
            .iter()
            .find(|n| matches!(n.data, Data::CallingCard { from, .. } if from == wolf))
            .map(|n| n.id)
            .expect("offer asked");
        let (out, _) = w.respond_notification(id, Response::Accept);
        let folder = w.calling_card_folder();
        assert!(matches!(
            out.as_slice(),
            [NetCommand::AnswerCallingCard { handle: 7, transaction, folder: Some(f) }] if *transaction == tx && *f == folder
        ));
        // an unknown source is ignored (no avatar in sight)
        w.on_calling_card_offer(Uuid::from_u128(0xdead), tx, 7);
        assert!(!w.notifications.list.iter().any(|n| matches!(n.data, Data::CallingCard { .. })));
        // in do not disturb: declined at once, with our response
        w.status.dnd = true;
        w.on_calling_card_offer(wolf, tx, 7);
        let sent = w.take_social_commands();
        assert!(sent.iter().any(|c| matches!(c, NetCommand::AnswerCallingCard { folder: None, .. })));
        assert!(
            sent.iter()
                .any(|c| matches!(c, NetCommand::SendImDialog { to, dialog: 20, .. } if *to == wolf))
        );
    }
    #[test]
    fn a_keyed_card_takes_the_user_name_once_the_name_arrives() {
        let mut w = World::new(Arc::new(AvatarLibrary::load()));
        let jane = Uuid::from_u128(0x7A4E);
        let card = Uuid::from_u128(0xCA7D);
        w.inventory.add_items(vec![aurora_net::inventory::InvItem {
            id: card,
            asset_type: 2,
            desc: jane.to_string(),
            ..Default::default()
        }]);
        assert!(!w.name_calling_cards());
        assert!(w.social.avatar_names.take_asks().contains(&jane), "the name is asked for");
        // a Resident's user name has no last name (LLAvatarName::getUserName)
        w.social.avatar_names.on_legacy(jane, "janedoe", "Resident");
        assert!(w.name_calling_cards());
        assert_eq!(w.inventory.items[&card].name, "janedoe");
        assert_eq!(w.inventory.items[&card].creator, jane);
    }
}
