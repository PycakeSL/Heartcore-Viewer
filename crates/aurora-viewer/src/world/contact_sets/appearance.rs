// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloateraddtocontactset.cpp,
//   newview/fsfloatercontactsetconfiguration.cpp,
//   newview/fspanelcontactsets.cpp
//     (C) 2013 Cinder Roxley @ Second Life
//     Boost Software License 1.0
//   newview/lggcontactsets.cpp
//     Copyright (C) 2011 Greg Hendrickson (LordGregGreg Back)
//     originally LGPL 2.1 or later
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Optional local presentation of contact sets (#408). Unlike the Legacy
//! Viewer's smallest-set colour rule, each enabled attribute cascades by
//! explicit priority. No server-side friendship rights are changed.

use super::{ContactSets, Llsd};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Visuals {
    pub border: bool,
    pub background: bool,
    pub nameplate_name: bool,
    pub ui_name: bool,
    pub chat_name: bool,
    pub chat_text: bool,
    pub minimap: bool,
}

impl Visuals {
    pub(super) fn read(v: &Llsd) -> Self {
        Self {
            border: v["border"].as_bool(),
            background: v["background"].as_bool(),
            nameplate_name: v["nameplate_name"].as_bool(),
            ui_name: v["ui_name"].as_bool(),
            chat_name: v["chat_name"].as_bool(),
            chat_text: v["chat_text"].as_bool(),
            minimap: v["minimap"].as_bool(),
        }
    }

    pub(super) fn write(&self) -> Llsd {
        let mut v = Llsd::new_map();
        for (k, b) in [
            ("border", self.border),
            ("background", self.background),
            ("nameplate_name", self.nameplate_name),
            ("ui_name", self.ui_name),
            ("chat_name", self.chat_name),
            ("chat_text", self.chat_text),
            ("minimap", self.minimap),
        ] {
            v.insert(k, b);
        }
        v
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Appearance {
    pub border: Option<[f32; 4]>,
    pub background: Option<[f32; 4]>,
    pub nameplate_name: Option<[f32; 4]>,
    pub ui_name: Option<[f32; 4]>,
    pub chat_name: Option<[f32; 4]>,
    pub chat_text: Option<[f32; 4]>,
    pub minimap: Option<[f32; 4]>,
}

static EMPTY: std::sync::LazyLock<std::sync::Arc<Appearance>> = std::sync::LazyLock::new(|| std::sync::Arc::new(Appearance::default()));

impl ContactSets {
    pub fn appearance(&self, id: &Uuid) -> &std::sync::Arc<Appearance> {
        self.appearances.get(id).unwrap_or(&EMPTY)
    }

    pub fn ordered_set_names(&self) -> Vec<String> {
        let mut sets: Vec<_> = self.sets.values().collect();
        sets.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.name.cmp(&b.name)));
        sets.into_iter().map(|s| s.name.clone()).collect()
    }

    pub fn move_priority(&mut self, name: &str, up: bool) {
        let names = self.ordered_set_names();
        let Some(i) = names.iter().position(|n| n == name) else { return };
        let to = if up {
            i.checked_sub(1)
        } else {
            (i + 1 < names.len()).then_some(i + 1)
        };
        if let Some(to) = to {
            self.move_priority_to(name, to);
        }
    }

    /// Put `name` at `index` of the priority order (0 is the highest), the
    /// others keeping theirs: a set dragged in People's list of sets.
    pub fn move_priority_to(&mut self, name: &str, index: usize) {
        let mut names = self.ordered_set_names();
        let Some(from) = names.iter().position(|n| n == name) else { return };
        let moved = names.remove(from);
        let index = index.min(names.len());
        names.insert(index, moved);
        let len = names.len();
        let mut changed = from != index;
        for (i, name) in names.iter().enumerate() {
            if let Some(set) = self.sets.get_mut(name) {
                let priority = (len - i) as i32;
                // the priorities of an older file may tie: written out once
                changed |= set.priority != priority;
                set.priority = priority;
            }
        }
        if changed {
            self.changed();
        }
    }

    /// Where `name` stands in the priority order (0 is the highest), and
    /// how many sets there are.
    pub fn priority_rank(&self, name: &str) -> Option<(usize, usize)> {
        let names = self.ordered_set_names();
        names.iter().position(|n| n == name).map(|i| (i, names.len()))
    }

    pub fn set_visuals(&mut self, name: &str, visuals: Visuals) {
        if let Some(set) = self.sets.get_mut(name)
            && set.visuals != visuals
        {
            set.visuals = visuals;
            self.changed();
        }
    }

    /// Rebuilt only when membership/settings change; drawing does no set
    /// sorting or cross-product search per resident per frame.
    pub(super) fn rebuild_appearances(&mut self) {
        let mut resolved: HashMap<Uuid, Appearance> = HashMap::new();
        for name in self.ordered_set_names() {
            let set = &self.sets[&name];
            let v = &set.visuals;
            for id in &set.friends {
                let a = resolved.entry(*id).or_default();
                for (enabled, target) in [
                    (v.border, &mut a.border),
                    (v.background, &mut a.background),
                    (v.nameplate_name, &mut a.nameplate_name),
                    (v.ui_name, &mut a.ui_name),
                    (v.chat_name, &mut a.chat_name),
                    (v.chat_text, &mut a.chat_text),
                    (v.minimap, &mut a.minimap),
                ] {
                    if enabled && target.is_none() {
                        *target = Some(set.color);
                    }
                }
            }
        }
        self.appearances = resolved.into_iter().map(|(id, a)| (id, std::sync::Arc::new(a))).collect();
    }
}
