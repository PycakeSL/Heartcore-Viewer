// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloaterimnearbychathandler.cpp,
//   newview/llfloaterimnearbychathandler.h, newview/llfloaterscriptdebug.cpp,
//   newview/llfloaterscriptdebug.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Kadah Coba (FS:KC, llOwnerSay to script debug)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! LLFloaterIMNearbyChatHandler::processChat / LLFloaterScriptDebug::addScriptLine
//! (Firestorm, LGPL 2.1). Muting and bridge filtering happen before this routing.
//!
//! Every script error of our own objects is kept for the Script debug
//! window. With "Show script errors in the nearby chat" (ShowScriptErrors-
//! Location 0, on by default in Aurora, #1263) it also goes on to the
//! nearby chat and the window does not open by itself; otherwise the window
//! opens on it, as with the Legacy Viewer's default.

use super::ChatLine;
use aurora_net::{ChatMessage, ChatSourceType, ChatType};
use std::{collections::VecDeque, time::SystemTime};
use uuid::Uuid;

#[derive(Default)]
pub struct Messages {
    pub lines: VecDeque<ChatLine>,
    /// Bumped by a line that opens the window.
    pub opens: u64,
    pub owner_say: bool,
    /// Script errors also go to the nearby chat (Preferences › Chat).
    pub in_chat: bool,
}

impl Messages {
    /// Returns true when the message belongs exclusively to script debug.
    pub fn route(&mut self, message: &ChatMessage, agent: Uuid) -> bool {
        if message.source_type != ChatSourceType::Object
            || !(message.chat_type == ChatType::Debug || (self.owner_say && message.chat_type == ChatType::OwnerSay))
        {
            return false;
        }
        // EXT-7762: errors from another resident's objects are not ours.
        if message.owner_id != agent || agent.is_nil() {
            return true;
        }
        if self.lines.len() == 500 {
            self.lines.pop_front();
        }
        self.lines.push_back(ChatLine {
            time: SystemTime::now(),
            from: message.from_name.clone(),
            text: message.message.clone(),
            kind: super::ChatKind::Object(message.chat_type),
            source: message.source_id,
            origin: super::Origin::Live,
            blocked: false,
            beyond_range: false,
            speaker: Default::default(),
            private_history: false,
        });
        let error = message.chat_type == ChatType::Debug;
        // an owner-say line sent here shows nowhere else: it opens the window
        let in_chat = error && self.in_chat;
        if !in_chat {
            self.opens = self.opens.wrapping_add(1);
        }
        !in_chat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(owner: Uuid, chat_type: ChatType) -> ChatMessage {
        ChatMessage {
            from_name: "Object".into(),
            source_id: Uuid::from_u128(2),
            owner_id: owner,
            source_type: ChatSourceType::Object,
            chat_type,
            region: None,
            position: glam::Vec3::ZERO,
            message: "hello".into(),
        }
    }

    #[test]
    fn debug_accepts_only_owned_objects_and_owner_say_routing_is_optional_and_bounded() {
        let agent = Uuid::from_u128(1);
        let mut message = message(agent, ChatType::OwnerSay);
        let mut messages = Messages::default();
        assert!(!messages.route(&message, agent));
        messages.owner_say = true;
        assert!(messages.route(&message, agent));
        message.owner_id = Uuid::from_u128(3);
        assert!(messages.route(&message, agent));
        assert_eq!(messages.lines.len(), 1);
        message.owner_id = agent;
        messages.owner_say = false;
        message.chat_type = ChatType::Debug;
        for _ in 0..510 {
            assert!(messages.route(&message, agent));
        }
        assert_eq!(messages.lines.len(), 500);
        message.source_type = ChatSourceType::Agent;
        assert!(!messages.route(&message, agent));
    }

    /// In the nearby chat, our own script errors go on to the chat and stay
    /// in the window, which they no longer open; another resident's errors
    /// still show nowhere, and an owner-say sent to the window still opens it.
    #[test]
    fn errors_in_chat_go_on_to_the_chat_and_keep_the_window_closed() {
        let agent = Uuid::from_u128(1);
        let mut messages = Messages {
            in_chat: true,
            owner_say: true,
            ..Default::default()
        };
        assert!(!messages.route(&message(agent, ChatType::Debug), agent), "on to the nearby chat");
        assert_eq!((messages.lines.len(), messages.opens), (1, 0));
        assert!(
            messages.route(&message(Uuid::from_u128(3), ChatType::Debug), agent),
            "not ours: dropped"
        );
        assert_eq!(messages.lines.len(), 1);
        assert!(messages.route(&message(agent, ChatType::OwnerSay), agent));
        assert_eq!((messages.lines.len(), messages.opens), (2, 1));
        messages.in_chat = false;
        assert!(messages.route(&message(agent, ChatType::Debug), agent));
        assert_eq!((messages.lines.len(), messages.opens), (3, 2));
    }
}
