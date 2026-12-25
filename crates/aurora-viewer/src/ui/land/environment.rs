// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llenvironment.cpp, newview/llenvironment.h
//     Copyright (C) 2011, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Environment" (LLPanelLandEnvironment / LLPanelEnvironmentInfo:
//! setControlsEnabled, refresh, day length and offset committed on mouse up,
//! "Use region settings" = resetParcel, apparent time, sky
//! altitudes shown read-only for a parcel).

use super::View;
use crate::world::land::{EnvState, EnvSummary, MIN_PARCEL_AREA};

/// setControlsEnabled: why the panel is unavailable, in Firestorm's order.
pub(super) fn unavailable(v: &View, env: &EnvState) -> Option<&'static str> {
    match (&v.parcel, env) {
        (_, EnvState::Failed(e)) => {
            log::debug!("parcel environment unavailable: {e}");
            Some(aurora_i18n::tr!(
                "ui-land-environment-environment-settings-are-unavailable-in-this-region"
            ))
        }
        (None, _) => Some(aurora_i18n::tr!(
            "ui-land-environment-no-parcel-is-selected-environment-settings-are-disabled"
        )),
        _ if !v.same_region => Some(aurora_i18n::tr!(
            "ui-land-environment-environment-settings-are-unavailable-at-region-boundaries"
        )),
        (Some(pa), _) if !pa.region_allow_env_override => Some(aurora_i18n::tr!(
            "ui-land-environment-the-estate-manager-does-not-allow-parcel-environment-changes"
        )),
        (Some(pa), _) if pa.area < MIN_PARCEL_AREA => Some(aurora_i18n::tr!(
            "ui-land-environment-the-parcel-must-be-at-least-128-square-meters"
        )),
        _ => None,
    }
}

/// The day's length and offset in hours as the sliders show them (the
/// offset between -12 and 12), or the one being dragged.
pub(crate) fn day_hours(summary: Option<&EnvSummary>, drag: Option<(f32, f32)>) -> (f32, f32) {
    match (summary, drag) {
        (_, Some(d)) => d,
        (Some(e), None) if e.day_length > 0 => {
            let mut off = e.day_offset as f32 / 3600.0;
            if off > 12.0 {
                off -= 24.0;
            }
            (e.day_length as f32 / 3600.0, off)
        }
        _ => (4.0, -8.0),
    }
}
