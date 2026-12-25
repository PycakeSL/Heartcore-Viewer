// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagent.cpp, newview/llagent.h, newview/llviewermessage.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/skins/default/xui/en/notifications.xml,
//   newview/skins/default/xui/en/teleport_strings.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! What a teleport failure tells the resident.
//!
//! Port of `process_teleport_failed` (indra/newview/llviewermessage.cpp,
//! originally LGPL 2.1): the simulator's code is looked up in
//! `LLAgent::sTeleportErrorMessages` (skins/default/xui/en/teleport_strings.xml,
//! "errors"), `[REGION_NAME]` filled from the AlertInfo, else the
//! simulator's own text is shown; the `CouldNotTeleportReason` popup
//! (notifications.xml) says "Teleport failed." with it.

/// The reason as the Legacy Viewer words it: its own text for a code it
/// knows, else the simulator's text (Info.Reason), even when empty: an
/// unknown AlertInfo code is never shown. `[REGION_NAME]` is filled in
/// whenever the AlertInfo names a region.
pub fn text(code: &str, reason: &str, region: &str) -> String {
    let said = legacy(code, region).unwrap_or_else(|| reason.to_owned());
    // LLStringUtil::format(big_reason, name_args), on whichever text it is
    if region.is_empty() {
        said
    } else {
        said.replace("[REGION_NAME]", region)
    }
}

/// teleport_strings.xml, "errors".
fn legacy(code: &str, region: &str) -> Option<String> {
    use aurora_i18n::tr;
    let text: &str = match code {
        "invalid_tport" => tr!("teleport-error-invalid-tport"),
        "invalid_region_handoff" => tr!("teleport-error-invalid-region-handoff"),
        "blocked_tport" => tr!("teleport-error-blocked-tport"),
        "nolandmark_tport" => tr!("teleport-error-nolandmark-tport"),
        "timeout_tport" => tr!("teleport-error-timeout-tport"),
        "NoHelpIslandTP" => tr!("teleport-error-no-help-island"),
        "noaccess_tport" => tr!("teleport-error-noaccess-tport"),
        "missing_attach_tport" => tr!("teleport-error-missing-attach-tport"),
        "too_many_uploads_tport" => tr!("teleport-error-too-many-uploads-tport"),
        "expired_tport" => tr!("teleport-error-expired-tport"),
        "expired_region_handoff" => tr!("teleport-error-expired-region-handoff"),
        "preexisting_tport" => tr!("teleport-error-preexisting-tport"),
        "no_host" => tr!("teleport-error-no-host"),
        "no_inventory_host" => tr!("teleport-error-no-inventory-host"),
        "MustGetAgeRegion" => tr!("teleport-error-must-get-age-region"),
        "RegionTPSpecialUsageBlocked" => {
            // the Legacy Viewer leaves "'[REGION_NAME]'" in the text when the
            // AlertInfo names no region: the sentence without the name instead
            if region.is_empty() {
                return Some(tr!("teleport-error-special-usage-blocked-unnamed").to_owned());
            }
            return Some(tr!("teleport-error-special-usage-blocked", region = region.to_owned()));
        }
        _ => return None,
    };
    Some(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_code_takes_the_legacy_text() {
        assert_eq!(text("noaccess_tport", "", ""), aurora_i18n::tr!("teleport-error-noaccess-tport"));
        // the AlertInfo's code wins over the simulator's text
        assert_eq!(
            text("no_host", "whatever the region said", ""),
            aurora_i18n::tr!("teleport-error-no-host")
        );
    }

    #[test]
    fn an_unknown_code_shows_what_the_simulator_said() {
        assert_eq!(text("Unauthorized", "Unauthorized", ""), "Unauthorized");
        assert_eq!(text("SomeNewTag", "Readable text", ""), "Readable text");
        // process_teleport_failed: REASON is the known text, else
        // Info.Reason, so an unknown code with an empty reason shows nothing
        assert_eq!(text("SomeNewTag", "", ""), "");
    }

    #[test]
    fn a_skill_gaming_refusal_without_a_region_name_drops_the_name() {
        let said = text("RegionTPSpecialUsageBlocked", "", "");
        assert_eq!(said, aurora_i18n::tr!("teleport-error-special-usage-blocked-unnamed"));
        assert!(!said.contains("''") && !said.contains("[REGION_NAME]"), "{said}");
    }

    #[test]
    fn the_region_name_is_filled_in() {
        let said = text("RegionTPSpecialUsageBlocked", "", "Skill Arena");
        assert!(said.contains("Skill Arena"), "{said}");
        // also in the simulator's own text, for a code the viewer does not know
        assert_eq!(
            text("SomeNewTag", "[REGION_NAME] is closed", "Skill Arena"),
            "Skill Arena is closed"
        );
        assert_eq!(text("SomeNewTag", "[REGION_NAME] is closed", ""), "[REGION_NAME] is closed");
    }
}
