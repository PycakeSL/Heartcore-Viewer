// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloateraddtocontactset.cpp,
//   newview/fsfloatercontactsetconfiguration.cpp,
//   newview/fspanelcontactsets.cpp
//     (C) 2013 Cinder Roxley @ Second Life
//     Boost Software License 1.0
//   newview/lggcontactsets.cpp
//     Copyright (C) 2011 Greg Hendrickson (LordGregGreg Back)
//     originally LGPL 2.1 or later
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The torn-off Contacts window shows what the docked tab shows (#961):
//! People's friends tab.

use super::{ContactsAction, ContactsSettings, ContactsUi, window};
use crate::ui::people::{FriendsPane, FriendsSettings, PeopleAction, PeopleUi, RadarData, RadarSettings};
use crate::ui::widgets::elide_tests::{Frames, Text};
use crate::world::World;
use std::collections::HashMap;
use uuid::Uuid;

/// The window's world and the state it shares with the docked tab.
struct State {
    world: World,
    contacts: ContactsUi,
    settings: ContactsSettings,
    people: PeopleUi,
    friends: FriendsSettings,
    open: bool,
    actions: Vec<ContactsAction>,
    people_actions: Vec<PeopleAction>,
}

impl State {
    fn new() -> State {
        let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        for i in 0..12u128 {
            let id = Uuid::from_u128(0xF000 + i);
            world.social.friends.push(crate::world::social::Friend {
                id,
                online: true,
                rights_given: 1,
                rights_has: 1,
            });
            world.social.names.insert(id, format!("Friend {i:02}"));
        }
        State {
            world,
            contacts: Default::default(),
            settings: ContactsSettings {
                torn_off: true,
                ..Default::default()
            },
            people: Default::default(),
            friends: Default::default(),
            open: true,
            actions: Vec::new(),
            people_actions: Vec::new(),
        }
    }

    /// One frame of the window, as the app draws it once torn off.
    fn show(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        let pics = HashMap::new();
        let radar = crate::world::radar::Radar::default();
        let mut radar_settings = RadarSettings::default();
        let voice = HashMap::new();
        let data = RadarData {
            radar: &radar,
            settings: &mut radar_settings,
            voice: &voice,
            draw_distance: 64.0,
            now: 0.0,
            pics: &pics,
        };
        let friends = FriendsPane {
            st: &mut self.people,
            data: &data,
            settings: &mut self.friends,
            images: &pics,
        };
        let (contacts, people) = window(
            ctx,
            p,
            &mut self.world,
            &mut self.contacts,
            &mut self.settings,
            friends,
            &mut self.open,
        );
        self.actions.extend(contacts);
        self.people_actions.extend(people);
    }
}

fn settle(frames: &mut Frames, state: &mut State) -> Vec<Text> {
    let p = crate::theme::Theme::default().palette();
    let mut texts = Vec::new();
    for _ in 0..4 {
        texts = frames.run(Vec::new(), |ui| state.show(ui.ctx(), &p));
    }
    texts
}

fn drawn(texts: &[Text], source: &str) -> bool {
    texts.iter().any(|t| t.source == source)
}

/// The torn-off window is People's friends tab, with its filter field, and
/// keeps the docked tab's state (its filter here).
#[test]
fn the_torn_off_window_shows_the_friends_pane() {
    let mut frames = Frames::new();
    let mut state = State::new();
    let texts = settle(&mut frames, &mut state);
    assert!(
        drawn(&texts, aurora_i18n::tr!("people-friends-filter")),
        "the friends pane's filter"
    );
    assert!(drawn(&texts, "Friend 00"), "a friend of the list");
    state.people.filter = "Friend 03".into();
    let texts = settle(&mut frames, &mut state);
    assert!(drawn(&texts, "Friend 03"), "the filtered friend");
    assert!(!drawn(&texts, "Friend 05"), "the field filters");
}

#[test]
fn the_torn_off_window_keeps_its_size() {
    crate::ui::widgets::steady_tests::assert_window_steady(
        "contacts",
        &[egui::vec2(430.0, 390.0), egui::vec2(700.0, 520.0)],
        "Friend 00",
        State::new,
        |state, ctx, p| state.show(ctx, p),
    );
}
