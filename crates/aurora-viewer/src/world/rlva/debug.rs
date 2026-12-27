// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/rlvextensions.cpp
//     Copyright (c) 2009-2011, Kitty Barnett
//     originally LGPL 2.1
//   newview/rlvhandler.cpp
//     Copyright (c) 2009-2018, Kitty Barnett
//     originally LGPL 2.1
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Allowlisted debug writes from RlvExtGetSet (rlvextensions.cpp, originally
//! LGPL 2.1). Overrides stay session-local and respect other issuers' locks.
use super::{Command, Rlva};
use uuid::Uuid;

impl Rlva {
    pub fn debug_force(&mut self, actor: Uuid, command: &Command) -> bool {
        if !matches!(
            command.behaviour.as_str(),
            "setdebug_avatarsex" | "setdebug_renderresolutiondivisor"
        ) {
            return false;
        }
        if !self.enabled() || command.param != super::Param::Force || self.has_except("setdebug", actor) {
            return true;
        }
        // RlvExtGetSet::onSetPseudoDebug keeps the text LLStringUtil::
        // convertToBOOL accepted; onSetDebug writes the U32 setting
        // convertToU32 read (rlvextensions.cpp). Anything else fails and
        // changes nothing.
        match command.behaviour.as_str() {
            "setdebug_avatarsex" => {
                if super::numeric::convert_to_bool(&command.option).is_some() {
                    self.pseudo_sex = Some(command.option.clone());
                }
            }
            _ => {
                if let Some(value) = super::numeric::convert_to_u32(&command.option) {
                    self.resolution_divisor = Some(value);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rlva_avatar_sex_pseudo_debug_retains_the_original_boolean_text() {
        let mut r = Rlva::default();
        r.configure(true);
        for text in ["true", "false", "1", "0"] {
            r.debug_force(
                Uuid::from_u128(1),
                &Command::parse(&format!("setdebug_avatarsex:{text}=force")).unwrap(),
            );
            assert_eq!(r.pseudo_sex.as_deref(), Some(text));
        }
        r.debug_force(Uuid::from_u128(1), &Command::parse("setdebug_avatarsex:default=force").unwrap());
        assert_eq!(r.pseudo_sex.as_deref(), Some("0"), "default is not a valid pseudo boolean");
        r.configure(false);
        assert!(r.pseudo_sex.is_none());
    }
}
