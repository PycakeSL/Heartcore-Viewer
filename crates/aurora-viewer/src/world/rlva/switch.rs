// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llstartup.cpp, newview/llstartup.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/rlvcommon.cpp
//     Copyright (c) 2009-2020, Kitty Barnett
//     originally LGPL 2.1
//   newview/rlvhandler.cpp, newview/rlvhandler.h
//     Copyright (c) 2009-2018, Kitty Barnett
//     originally LGPL 2.1
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! When RLVa runs. Heartcore has no switch for it: RLVa starts with the first
//! login, as RlvHandler::setEnabled does at STATE_LOGIN_CLEANUP
//! (LLStartUp::idle_startup, indra/newview/llstartup.cpp), and nothing stops
//! it before the viewer quits. A deliberate difference from Firestorm, whose
//! RestrainedLove setting can turn it off for the next start (docs/RLVA.md).

#[derive(Debug, Clone, Copy, Default)]
pub struct Switch {
    running: bool,
}

impl Switch {
    /// RlvHandler::isEnabled: false only on the login screen, before the
    /// first login.
    pub fn running(&self) -> bool {
        self.running
    }

    /// A login starts (STATE_LOGIN_CLEANUP), or the demo's world.
    pub fn login_starts(&mut self) {
        self.running = true;
    }

    /// Every frame. `idle_login` is the login screen before a login starts:
    /// leaving it starts RLVa, coming back to it does not stop it.
    pub fn follow(&mut self, idle_login: bool) {
        self.running |= !idle_login;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rlva_starts_with_the_first_login_and_never_stops() {
        let mut switch = Switch::default();
        switch.follow(true);
        assert!(!switch.running(), "the login screen: RLVa has not started");
        switch.follow(false);
        assert!(switch.running());
        // back on the login screen after a logout
        switch.follow(true);
        assert!(switch.running());
    }

    #[test]
    fn a_settings_file_that_turned_rlva_off_is_read_without_its_switch() {
        let read: crate::settings::Settings = serde_json::from_str(r#"{"rlva_enabled":false}"#).expect("an older file");
        let saved = serde_json::to_value(&read).expect("settings");
        assert!(saved.get("rlva_enabled").is_none(), "nothing left to turn it off with");
    }
}
