// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fschathistory.cpp, newview/fschathistory.h,
//   newview/fsfloaterim.cpp, newview/fsfloaterim.h,
//   newview/llimview.cpp, llui/llurlentry.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Liny Odell (FS:LO, faded IM text in nearby chat), Holy
//     Gavenkrantz (FS:HG, moderator name and text styles), Ansariel Hiller (the
//     (You) label) and Cinder Roxley (FS:CR, Conversations on offline messages;
//     chat history format options)
//   newview/fsfloaternearbychat.cpp, newview/fsnearbychathub.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, Zi Ree @ Second Life
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The Legacy Viewer's conversation options that Aurora lacked, from its
//! Preferences › Chat (skins/default/xui/en/panel_preferences_chat.xml,
//! defaults from app_settings/settings.xml):
//!
//! - FSHighlightGroupMods: a moderator's lines, in bold (FSModNameStyle and
//!   FSModTextStyle at their defaults;
//!   FSFloaterIM::updateMessages, FSChatHistory::appendMessage,
//!   fschathistory.cpp);
//! - FSChatHistoryShowYou: "(You)" for our name (FSUrlEntryAgentSelf::getLabel,
//!   indra/llui/llurlentry.cpp, strings.xml AgentNameSubst);
//! - FSIMSystemMessageBrackets: the system's lines in brackets
//!   (FSChatHistory::appendMessage).
//!
//! The settings are published once per frame (`publish`), as the chat's
//! clock is (`bars::clock::set_chat_format`): the many places that draw a
//! line read them without a new argument each.

use crate::world::names::{AvatarName, NameOptions};
use crate::world::{ChatKind, ChatLine, Origin};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::RwLock;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// FSHighlightGroupMods (on).
    pub highlight_moderators: bool,
    /// FSChatHistoryShowYou (off).
    pub show_you: bool,
    /// FSIMSystemMessageBrackets (off).
    pub system_brackets: bool,
}

impl Settings {
    pub const DEFAULT: Settings = Settings {
        highlight_moderators: true,
        show_you: false,
        system_brackets: false,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

static CURRENT: RwLock<Settings> = RwLock::new(Settings::DEFAULT);

/// The settings of this frame, for the lines and tabs drawn after it.
pub fn publish(s: Settings) {
    if let Ok(mut current) = CURRENT.write()
        && *current != s
    {
        *current = s;
    }
}

/// The settings published last (the defaults before the first frame).
pub(crate) fn current() -> Settings {
    CURRENT.read().map(|s| *s).unwrap_or(Settings::DEFAULT)
}

/// A resident's name on their tab (FSFloaterIM::onAvatarNameCache): the
/// display name, or the complete name without display names.
pub(crate) fn tab_name(name: &AvatarName, o: &NameOptions) -> String {
    if o.use_display_names {
        name.display_name.clone()
    } else {
        name.complete(o)
    }
}

/// Whether a line is a moderator's, written in bold when the option is on:
/// a resident's live line (ours too, when we moderate) in a
/// conversation whose moderators are `moderators`. History lines keep
/// their look, as FSFloaterIM::updateMessages skips them.
pub(super) fn moderator(s: &Settings, moderators: Option<&HashSet<Uuid>>, line: &ChatLine, agent: Uuid) -> bool {
    if !s.highlight_moderators || line.origin != Origin::Live {
        return false;
    }
    let who = match line.kind {
        ChatKind::Own(_) => agent,
        ChatKind::Im => line.source,
        _ => return false,
    };
    moderators.is_some_and(|m| !who.is_nil() && m.contains(&who))
}

/// "(You)" in place of our name on one of our live lines, an emote included:
/// the Legacy Viewer's default plain text history (PlainTextChatHistory on)
/// writes our name as an `agentself` link, which FSUrlEntryAgentSelf labels
/// "(You)", before the emote's text ("(You) waves"). A history line keeps
/// the name it was written with, as there (plain `mFromName`).
pub(super) fn you(s: &Settings, line: &ChatLine) -> Option<&'static str> {
    (s.show_you && line.kind.is_own() && line.origin == Origin::Live).then(|| aurora_i18n::tr!("ui-chat-you-name"))
}

/// Whether a system line is drawn in brackets: the option, but never the
/// radar's own lines. FSChatHistory::appendMessage leaves CHAT_TYPE_RADAR out
/// (`chat.mChatType != CHAT_TYPE_RADAR`), and appends `[` and `]` as their
/// own runs, outside the text its links are found in.
pub(super) fn system_brackets(s: &Settings, radar: bool) -> bool {
    s.system_brackets && !radar
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn a_tab_wears_the_display_name() {
        let o = NameOptions {
            use_display_names: true,
            show_usernames: true,
            ..Default::default()
        };
        let nova = AvatarName {
            username: "nova.example".into(),
            display_name: "Nova ♪".into(),
            legacy_first: "Nova".into(),
            legacy_last: "Example".into(),
            is_default: false,
            temporary: false,
            expires: 0.0,
            next_update: 0.0,
        };
        assert_eq!(tab_name(&nova, &o), "Nova ♪");
        // display names off: the name the viewer shows everywhere
        let off = NameOptions {
            use_display_names: false,
            ..o
        };
        assert_eq!(tab_name(&nova, &off), nova.complete(&off));
    }

    fn line(kind: ChatKind, source: Uuid, origin: Origin, text: &str) -> ChatLine {
        ChatLine {
            time: SystemTime::UNIX_EPOCH,
            from: "Someone".into(),
            text: text.into(),
            kind,
            source,
            origin,
            beyond_range: false,
            speaker: Default::default(),
            private_history: false,
        }
    }

    #[test]
    fn a_moderators_live_lines_are_told_apart() {
        let (me, boss, member) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let mods: HashSet<Uuid> = [boss].into();
        let mut s = Settings::DEFAULT;
        let theirs = line(ChatKind::Im, boss, Origin::Live, "hello");
        assert!(moderator(&s, Some(&mods), &theirs, me));
        assert!(!moderator(&s, Some(&mods), &line(ChatKind::Im, member, Origin::Live, "hi"), me));
        assert!(
            !moderator(&s, Some(&mods), &line(ChatKind::Im, boss, Origin::Log, "old"), me),
            "history lines keep their look"
        );
        assert!(!moderator(&s, None, &theirs, me), "no moderators: a private IM");
        let mine = line(ChatKind::OWN, Uuid::nil(), Origin::Live, "mine");
        assert!(!moderator(&s, Some(&mods), &mine, me));
        assert!(moderator(&s, Some(&[me].into()), &mine, me), "ours, when we moderate");
        s.highlight_moderators = false;
        assert!(!moderator(&s, Some(&mods), &theirs, me));
    }

    #[test]
    fn you_replaces_our_name_on_our_live_lines_only() {
        let mut s = Settings::DEFAULT;
        let mine = line(ChatKind::OWN, Uuid::nil(), Origin::Live, "hello");
        assert_eq!(you(&s, &mine), None, "off by default");
        s.show_you = true;
        assert!(you(&s, &mine).is_some());
        assert!(
            you(&s, &line(ChatKind::OWN, Uuid::nil(), Origin::Live, "/me waves")).is_some(),
            "an emote: \"(You) waves\""
        );
        assert!(
            you(&s, &line(ChatKind::OWN, Uuid::nil(), Origin::Log, "/me waved")).is_none(),
            "a history emote"
        );
        assert!(you(&s, &line(ChatKind::OWN, Uuid::nil(), Origin::Log, "old")).is_none(), "history");
        assert!(you(&s, &line(ChatKind::Im, Uuid::from_u128(2), Origin::Live, "theirs")).is_none());
    }

    #[test]
    fn system_lines_get_brackets_with_the_option_but_never_the_radars() {
        let mut s = Settings::DEFAULT;
        assert!(!system_brackets(&s, false), "off by default");
        s.system_brackets = true;
        assert!(system_brackets(&s, false));
        // the radar's alerts, and friends online or offline (CHAT_TYPE_RADAR)
        assert!(!system_brackets(&s, true));
    }

    #[test]
    fn defaults_are_the_legacy_viewers() {
        let s = Settings::default();
        assert!(!s.show_you && !s.system_brackets);
        assert!(s.highlight_moderators);
        // an older file without the block reads as the defaults
        let read: Settings = serde_json::from_str("{}").expect("an empty block");
        assert_eq!(read, s);
    }
}
