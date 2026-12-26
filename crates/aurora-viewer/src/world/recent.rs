// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llrecentpeople.cpp, newview/llrecentpeople.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Recent residents: LLRecentPeople (indra/newview/llrecentpeople.cpp,
//! LGPL 2.1). Aurora intentionally keeps the newest 1,000 across sessions, to
//! keep contacts recoverable after exits/crashes.

use std::time::SystemTime;
use uuid::Uuid;

/// Bound both the visible list and the saved snapshot, newest activity first.
pub const MAX_PEOPLE: usize = 1_000;
/// Region labels are metadata, not an unbounded part of the saved file.
const MAX_REGION_BYTES: usize = 1_024;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Met {
    pub id: Uuid,
    pub when: SystemTime,
    pub region: String,
}

impl Met {
    fn bound_region(&mut self) {
        let mut end = self.region.len().min(MAX_REGION_BYTES);
        while !self.region.is_char_boundary(end) {
            end -= 1;
        }
        self.region.truncate(end);
    }
}

#[derive(Debug, Default)]
pub struct RecentPeople {
    people: Vec<Met>,
    pub(super) revision: u64,
    pub(super) membership_revision: u64,
}

impl RecentPeople {
    /// LLRecentPeople::add: exclude ourselves, nil ids and group sessions.
    pub fn add(&mut self, me: Uuid, id: Uuid, is_group: bool, region: &str, when: SystemTime) {
        if id == me || id.is_nil() || is_group {
            return;
        }
        let mut entry = Met {
            id,
            when,
            region: region.to_owned(),
        };
        entry.bound_region();
        if self.people.first() == Some(&entry) {
            return;
        }
        if !self.people.iter().any(|m| m.id == id) {
            self.membership_revision = self.membership_revision.wrapping_add(1);
        }
        self.people.retain(|m| m.id != id);
        self.people.insert(0, entry);
        self.people.truncate(MAX_PEOPLE);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Merge by identity and original time, then retain only the newest people.
    /// A legacy file cannot grow the persisted list unbounded.
    pub fn merge(&mut self, me: Uuid, entries: impl IntoIterator<Item = Met>) {
        let mut by_id: std::collections::HashMap<Uuid, Met> = self.people.iter().cloned().map(|m| (m.id, m)).collect();
        for mut entry in entries {
            if entry.id.is_nil() || entry.id == me {
                continue;
            }
            if by_id.get(&entry.id).is_none_or(|old| old.when < entry.when) {
                entry.bound_region();
                by_id.insert(entry.id, entry);
            }
        }
        let mut people: Vec<_> = by_id.into_values().collect();
        people.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| a.id.cmp(&b.id)));
        people.truncate(MAX_PEOPLE);
        if people != self.people {
            let ids: std::collections::HashSet<_> = self.people.iter().map(|m| m.id).collect();
            if people.len() != ids.len() || people.iter().any(|m| !ids.contains(&m.id)) {
                self.membership_revision = self.membership_revision.wrapping_add(1);
            }
            self.people = people;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn list(&self) -> &[Met] {
        &self.people
    }
    pub fn len(&self) -> usize {
        self.people.len()
    }
    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn recent_retention_caps_live_and_restored_entries_by_newest_activity() {
        let me = Uuid::from_u128(1);
        let mut recent = RecentPeople::default();
        for i in 2..MAX_PEOPLE + 202 {
            recent.add(
                me,
                Uuid::from_u128(i as u128),
                false,
                "",
                SystemTime::UNIX_EPOCH + Duration::from_secs(i as u64),
            );
        }
        assert_eq!(recent.len(), MAX_PEOPLE);
        assert_eq!(recent.list()[0].id, Uuid::from_u128((MAX_PEOPLE + 201) as u128));
        let original = recent.list().to_vec();
        recent.merge(
            me,
            (2..202).map(|i| Met {
                id: Uuid::from_u128(i),
                when: SystemTime::UNIX_EPOCH,
                region: "".into(),
            }),
        );
        assert_eq!(recent.list(), original);
        recent.add(
            me,
            Uuid::from_u128(2),
            false,
            "",
            SystemTime::UNIX_EPOCH + Duration::from_secs(100_000),
        );
        assert_eq!(recent.list()[0].id, Uuid::from_u128(2));
        assert_eq!(recent.len(), MAX_PEOPLE);
        let mut restored = RecentPeople::default();
        restored.merge(me, original.iter().cloned().chain(recent.list().iter().cloned()));
        assert_eq!(restored.list(), recent.list());
    }

    #[test]
    fn recent_metadata_stays_bounded() {
        let mut recent = RecentPeople::default();
        let me = Uuid::from_u128(1);
        recent.merge(
            me,
            (2..MAX_PEOPLE + 2).map(|i| Met {
                id: Uuid::from_u128(i as u128),
                when: SystemTime::UNIX_EPOCH,
                region: "界".repeat(10_000),
            }),
        );
        assert!(recent.list().iter().all(|m| m.region.len() <= MAX_REGION_BYTES));
        assert!(serde_json::to_vec(recent.list()).unwrap().len() < 2 * 1024 * 1024);
    }

    #[test]
    fn newest_first_without_us_nor_groups() {
        let (me, a, b, g) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3), Uuid::from_u128(4));
        let t = SystemTime::UNIX_EPOCH;
        let mut r = RecentPeople::default();
        r.add(me, a, false, "Ahern", t);
        r.add(me, b, false, "Ahern", t);
        r.add(me, me, false, "Ahern", t);
        r.add(me, g, true, "Ahern", t);
        assert_eq!(r.list().iter().map(|m| m.id).collect::<Vec<_>>(), vec![b, a]);
        // met again: back on top, with where we were then
        r.add(me, a, false, "Morris", t);
        assert_eq!(
            r.list()[0],
            Met {
                id: a,
                when: t,
                region: "Morris".into()
            }
        );
        assert_eq!(r.len(), 2);
    }
}
