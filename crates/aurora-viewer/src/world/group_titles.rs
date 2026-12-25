// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloatergrouptitles.cpp, newview/fsfloatergrouptitles.h
//     Copyright (c) 2012 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The titles of every one of our groups, asked for the Group titles window
//! (FSFloaterGroupTitles::refreshGroupTitles, indra/newview/
//! fsfloatergrouptitles.cpp, originally LGPL 2.1), apart from the group
//! profiles' cache (`group_data.rs`), which keeps 20 groups only.

use aurora_net::NetCommand;
use aurora_net::groups::GroupTitle;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Default)]
pub struct RoleTitles {
    /// The titles of each of our groups.
    pub titles: HashMap<Uuid, Vec<GroupTitle>>,
    /// The request each group's titles answer.
    requests: HashMap<Uuid, Uuid>,
}

impl RoleTitles {
    /// sendGroupTitlesRequest for each group not asked yet.
    pub fn request(&mut self, groups: impl IntoIterator<Item = Uuid>) -> Vec<NetCommand> {
        let mut out = Vec::new();
        for group in groups {
            if group.is_nil() || self.requests.contains_key(&group) {
                continue;
            }
            let request = Uuid::new_v4();
            self.requests.insert(group, request);
            self.titles.remove(&group);
            out.push(NetCommand::GroupTitlesRequest { group, request });
        }
        out
    }

    /// FSFloaterGroupTitles::refreshGroupTitles: every list asked again.
    pub fn refresh(&mut self, groups: impl IntoIterator<Item = Uuid>) -> Vec<NetCommand> {
        self.requests.clear();
        self.titles.clear();
        self.request(groups)
    }

    /// GroupTitlesReply to one of our requests: true when it was ours.
    pub fn on_titles(&mut self, group: Uuid, request: Uuid, titles: &[GroupTitle]) -> bool {
        if self.requests.get(&group) != Some(&request) {
            return false;
        }
        self.titles.entry(group).or_default().extend(titles.iter().cloned());
        true
    }

    /// A title chosen (here or elsewhere): our copy follows at once.
    pub fn title_sent(&mut self, group: Uuid, role: Uuid) {
        if let Some(list) = self.titles.get_mut(&group) {
            for t in list {
                t.selected = t.role == role;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G1: Uuid = Uuid::from_u128(1);
    const R1: Uuid = Uuid::from_u128(11);
    const R2: Uuid = Uuid::from_u128(12);

    #[test]
    fn titles_are_ours_by_request_and_follow_the_one_chosen() {
        let mut t = RoleTitles::default();
        let sent = t.request([G1, G1, Uuid::nil()]);
        let [NetCommand::GroupTitlesRequest { group: G1, request }] = sent[..] else {
            panic!("one request: {sent:?}");
        };
        let title = |title: &str, role, selected| GroupTitle {
            title: title.into(),
            role,
            selected,
        };
        let titles = [title("Builder", R1, true), title("", R2, false)];
        assert!(!t.on_titles(G1, Uuid::new_v4(), &titles), "not ours");
        assert!(t.on_titles(G1, request, &titles));
        t.title_sent(G1, R2);
        let worn: Vec<Uuid> = t.titles[&G1].iter().filter(|t| t.selected).map(|t| t.role).collect();
        assert_eq!(worn, [R2]);
        assert!(t.request([G1]).is_empty(), "asked once");
        assert_eq!(t.refresh([G1]).len(), 1, "asked again");
    }
}
