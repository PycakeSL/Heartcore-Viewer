//! AURORA_DEMO_SET_NOTICES=config|chat: a contact set's own online notices
//! (world/contact_sets/notices.rs). At frame 60 the set Family (the demo
//! friend in it, kept in memory) gets "Show notifications", and the friends'
//! global notices are off for the run. `config` opens its settings window;
//! `chat` shows nearby chat, where the demo friend going offline and online
//! (frames 300 and 360) gets a line and another friend none.

use super::{DEMO_FRIEND, u};
use crate::world::World;
use aurora_net::NetEvent;

pub const SETUP: u64 = 60;
const OFFLINE: u64 = 300;
const ONLINE: u64 = 360;

pub fn mode() -> Option<String> {
    std::env::var("AURORA_DEMO_SET_NOTICES").ok()
}

pub fn active() -> bool {
    mode().is_some()
}

/// The set and its notices.
pub fn setup(world: &mut World) {
    let sets = &mut world.contact_sets;
    sets.keep_in_memory();
    let family = aurora_i18n::tr!("demo-family");
    sets.add_set(family);
    sets.set_color(family, [0.957, 0.447, 0.714, 1.0]);
    sets.add_to_set(&[DEMO_FRIEND], family, |_| true);
    sets.set_notify(family, true);
}

/// The events of `frame`.
pub fn events(frame: u64) -> Vec<NetEvent> {
    match frame {
        OFFLINE | ONLINE => vec![NetEvent::FriendsOnline {
            // u(101): a demo friend in no set
            ids: vec![DEMO_FRIEND, u(101)],
            online: frame == ONLINE,
        }],
        _ => Vec::new(),
    }
}
