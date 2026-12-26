// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fschathistory.cpp, newview/fschathistory.h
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

//! The sign an object's line shows for its sender in every style and in the
//! cards over the world: the cube, or a script error's warning sign (#1263).

use crate::world::{ChatKind, ChatLine};

/// One of our objects' script errors, shown in the nearby chat (#1263).
pub(crate) fn script_error(line: &ChatLine) -> bool {
    line.kind == ChatKind::Object(aurora_net::ChatType::Debug)
}

/// The sign an object's line shows for its sender, and its tint: the cube
/// in `cube`, its usual tint, or a script error's warning sign in the
/// interface's red.
pub(crate) fn object_glyph(line: &ChatLine, p: &crate::theme::Palette, cube: egui::Color32) -> (&'static str, egui::Color32) {
    if script_error(line) {
        ("alert-triangle-filled", p.danger)
    } else {
        ("box", cube)
    }
}
