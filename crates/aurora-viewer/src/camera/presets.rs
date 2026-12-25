// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloatersavecamerapreset.cpp,
//   newview/llfloatersavecamerapreset.h, newview/llpresetsmanager.cpp,
//   newview/llpresetsmanager.h
//     Copyright (C) 2010-2020, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Jonathan Yap (STORM-2145, camera presets)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Camera presets (LLFloaterSaveCameraPreset, LLPresetsManager,
//! indra/newview, originally LGPL 2.1): the list of the camera positions
//! saved by name (`CameraShot`). What saving and applying one does is
//! `app::camera_presets`.

use super::CameraShot;

/// Save `shot` in `list`: a preset of the same name is replaced where it is,
/// a new one goes last (LLFloaterSaveCameraPreset's replace).
pub fn store(list: &mut Vec<CameraShot>, shot: CameraShot) {
    match list.iter_mut().find(|s| s.name == shot.name) {
        Some(old) => *old = shot,
        None => list.push(shot),
    }
}

/// Presets read from a file: one without a name is dropped, one with a
/// broken position takes the default view's.
pub fn sanitize(list: &mut Vec<CameraShot>) {
    list.retain(|s| !s.name.trim().is_empty());
    let finite = |v: [f32; 3]| v.iter().all(|x| x.is_finite());
    for shot in list {
        if !finite(shot.camera_offset) || !finite(shot.focus_offset) {
            shot.camera_offset = super::CameraSettings::default().camera_offset;
            shot.focus_offset = super::CameraSettings::default().focus_offset;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(name: &str) -> CameraShot {
        CameraShot {
            name: name.to_owned(),
            camera_offset: [-3.0, 0.0, 0.75],
            focus_offset: [1.0, 0.0, 1.0],
        }
    }

    #[test]
    fn a_known_name_is_replaced_where_it_is() {
        let mut list = vec![shot("A"), shot("B")];
        let mut again = shot("A");
        again.camera_offset = [-9.0, 0.0, 2.0];
        store(&mut list, again.clone());
        store(&mut list, shot("C"));
        assert_eq!(list, vec![again, shot("B"), shot("C")]);
    }

    #[test]
    fn broken_presets_are_repaired_or_dropped() {
        let mut broken = shot("Broken");
        broken.camera_offset[1] = f32::NAN;
        let mut list = vec![shot("  "), broken, shot("Fine")];
        sanitize(&mut list);
        assert_eq!(list.len(), 2);
        assert!(list[0].camera_offset.iter().all(|x| x.is_finite()));
        assert_eq!(list[1], shot("Fine"));
    }

    /// Aurora's presets could also hold a place, an object, the lens, the
    /// looks and the light: what is left of one is its view.
    #[test]
    fn a_larger_preset_keeps_its_view() {
        let old = r#"{"name":"Close up","camera_offset":[-1.0,0.0,0.5],"focus_offset":[0.5,0.0,0.8],"anchor":"Avatar","light":{"environment":null,"time_of_day":2}}"#;
        let s: CameraShot = serde_json::from_str(old).expect("an older preset");
        assert_eq!(s.camera_offset, [-1.0, 0.0, 0.5]);
    }
}
