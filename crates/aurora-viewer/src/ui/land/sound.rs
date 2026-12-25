// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llpanellandaudio.cpp, newview/llpanellandaudio.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Cinder Roxley (FS:CR, FIRE-593, saved stream URLs)
//     and Testicular Slingshot (FS:Testy, rejected stream URL cleanup)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Sound" (LLPanelLandAudio::refresh / onCommitAny, with Firestorm's saved
//! stream list: FIRE-593 add / remove / copy, FIRE-29157 drop a URL the
//! region refused).

/// The music URL as onCommitAny sends it: trimmed, "http://" added when
/// there is no scheme.
pub(super) fn normalize_url(url: &str) -> String {
    let url = url.trim();
    if !url.is_empty() && !url.contains("://") {
        format!("http://{url}")
    } else {
        url.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_urls_get_a_scheme() {
        assert_eq!(normalize_url("  radio.demo.invalid:8000/ "), "http://radio.demo.invalid:8000/");
        assert_eq!(normalize_url("https://x.fr/s"), "https://x.fr/s");
        assert_eq!(normalize_url(""), "");
    }
}
