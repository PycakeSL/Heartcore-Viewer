// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/skins/default/xui/en/menu_inventory.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//     with changes by minerjr (FS:MJR, Copy Name menu item)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Where the entries of the inventory's menu go: its two bars of icons, the
//! order of its rows and their groups. Independent of the labels, of the
//! account and of what is allowed at the moment.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The cells of a bar of icons, the unused ones included.
pub(super) const ICON_SLOTS: usize = 8;
/// The menu's rows.
pub(super) const TEXT: &str = "text";
/// The bar of icons above the rows, and the one below them.
pub(super) const TOP: &str = "top";
pub(super) const BOTTOM: &str = "bottom";

/// The rows in their order; an entry not named here comes after them.
const ROWS: &[&str] = &[
    TOP,
    "restore",
    "recover-folder",
    "original",
    "open",
    "save-textures",
    "card-im",
    "card-offer-teleport",
    "card-request-teleport",
    "card-conference",
    "folder-im-all",
    "about-landmark",
    "copy-landmark-slurl",
    "show-landmark-on-map",
    "rez-previous",
    "play-world",
    "play-local",
    "play-sound",
    "play-sound-world",
    "apply-environment",
    "apply-save-parcel",
    "apply-parcel",
    "gesture-active",
    "gesture-deactivate",
    "gesture-play",
    "edit-worn",
    "refresh-attachment-textures",
    "touch-worn",
    "attachments",
    "copy-outfit-list",
    "separator:metadata",
    "properties",
    "bulk-permissions",
    "rename",
    "share",
    "asset-uuid",
    "protect-folder",
    "folder-color",
    "organize",
    "listing",
    "separator:folder-navigation",
    "reload",
    "clean-broken-links",
    // #4735: menu_inventory.xml's order, Show in Main View and Show in new
    // Window, then Open and Open in new window (without its separator)
    "show-main",
    "show-window",
    "open-current",
    "open-window",
    "separator:purge",
    "purge",
    "empty-trash",
    "empty-lost-found",
    BOTTOM,
];

/// The rows of Organize.
const ORGANIZE: &[&str] = &[
    "image",
    "copy-name",
    "move",
    "default-folder",
    "group-selection",
    "ungroup",
    "separator:links",
    "paste-link",
    "find-links",
    "replace-links",
    "separator:marketplace",
    "marketplace-copy",
    "marketplace-move",
    "separator:uploads",
    "upload-folder",
];

/// The zone of the entries of the group `id`.
pub(super) fn children(id: &str) -> String {
    format!("children:{id}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    /// Unfolds below its row.
    Vertical,
    /// Opens at its side.
    Horizontal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Kind {
    Action(usize),
    Group { direction: Direction, open: bool },
    IconBar,
    Separator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub enabled: bool,
    pub checked: Option<bool>,
    pub kind: Kind,
    pub zone: String,
    /// Its cell in a bar of icons.
    pub slot: Option<usize>,
}

impl Entry {
    pub fn is_separator(&self) -> bool {
        self.kind == Kind::Separator
    }

    /// The zone this entry holds: a group's, a bar's.
    fn owned_zone(&self) -> Option<String> {
        match self.kind {
            Kind::Group { .. } => Some(children(&self.id)),
            Kind::IconBar => Some(self.id.clone()),
            Kind::Action(_) | Kind::Separator => None,
        }
    }
}

/// The menu's groups opened or closed by hand, saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub(crate) open: BTreeMap<String, bool>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            open: [("attachments".into(), true), ("organize".into(), true)].into(),
        }
    }
}

pub(super) type Resolved = BTreeMap<String, Vec<Entry>>;

/// The entries by zone, in their order, without the groups and the bars that
/// hold no command at the moment.
pub(super) fn resolve(available: &[Entry]) -> Resolved {
    let bar = |id: &str| Entry {
        id: id.into(),
        label: String::new(),
        icon: String::new(),
        enabled: true,
        checked: None,
        kind: Kind::IconBar,
        zone: TEXT.into(),
        slot: None,
    };
    let entries: Vec<Entry> = available.iter().cloned().chain([bar(TOP), bar(BOTTOM)]).collect();
    let mut resolved: Resolved = entries
        .iter()
        .filter_map(Entry::owned_zone)
        .chain([TEXT.to_owned()])
        .map(|zone| (zone, Vec::new()))
        .collect();
    for entry in entries {
        // a menu without the entry's group shows it among the rows
        let zone = if resolved.contains_key(&entry.zone) {
            entry.zone.clone()
        } else {
            TEXT.into()
        };
        resolved.entry(zone).or_default().push(entry);
    }
    for (zone, order) in [(TEXT.to_owned(), ROWS), (children("organize"), ORGANIZE)] {
        if let Some(entries) = resolved.get_mut(&zone) {
            entries.sort_by_key(|entry| order.iter().position(|id| *id == entry.id).unwrap_or(usize::MAX));
        }
    }
    hide_empty(&mut resolved);
    resolved
}

/// A disabled action still counts; a separator does not.
fn hide_empty(resolved: &mut Resolved) {
    fn holds_action(entry: &Entry, resolved: &Resolved) -> bool {
        match entry.owned_zone() {
            Some(zone) => resolved
                .get(&zone)
                .is_some_and(|entries| entries.iter().any(|entry| holds_action(entry, resolved))),
            None => !entry.is_separator(),
        }
    }
    let empty: BTreeSet<String> = resolved
        .values()
        .flatten()
        .filter(|entry| !entry.is_separator() && !holds_action(entry, resolved))
        .map(|entry| entry.id.clone())
        .collect();
    for entries in resolved.values_mut() {
        entries.retain(|entry| !empty.contains(&entry.id));
    }
}

/// The entries of a zone to draw: one separator between two of them, none at
/// the ends.
pub(super) fn visible_rows(entries: &[Entry]) -> Vec<&Entry> {
    let mut rows = Vec::new();
    let mut divider = None;
    for entry in entries {
        if entry.is_separator() {
            if !rows.is_empty() {
                divider = Some(entry);
            }
        } else {
            rows.extend(divider.take());
            rows.push(entry);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, zone: &str, kind: Kind) -> Entry {
        Entry {
            id: id.into(),
            label: id.into(),
            icon: String::new(),
            enabled: true,
            checked: None,
            kind,
            zone: zone.into(),
            slot: None,
        }
    }

    fn group(id: &str, zone: &str) -> Entry {
        let kind = Kind::Group {
            direction: Direction::Vertical,
            open: true,
        };
        entry(id, zone, kind)
    }

    fn ids(resolved: &Resolved, zone: &str) -> Vec<String> {
        resolved.get(zone).into_iter().flatten().map(|entry| entry.id.clone()).collect()
    }

    #[test]
    fn rows_take_their_order_and_the_others_follow_the_bottom_bar() {
        let resolved = resolve(&[
            entry("explorer-view", TEXT, Kind::Action(0)),
            entry("rename", TEXT, Kind::Action(1)),
            entry("open", TEXT, Kind::Action(2)),
            entry("delete", BOTTOM, Kind::Action(3)),
            entry("copy", TOP, Kind::Action(4)),
            group("organize", TEXT),
            entry("move", &children("organize"), Kind::Action(5)),
            entry("image", &children("organize"), Kind::Action(6)),
        ]);
        assert_eq!(ids(&resolved, TEXT), [TOP, "open", "rename", "organize", BOTTOM, "explorer-view"]);
        assert_eq!(ids(&resolved, &children("organize")), ["image", "move"]);
        assert_eq!(ids(&resolved, TOP), ["copy"]);
        assert_eq!(ids(&resolved, BOTTOM), ["delete"]);
    }

    #[test]
    fn groups_and_bars_without_a_command_are_left_out_and_a_disabled_command_counts() {
        let mut entries = vec![
            group("outer", TEXT),
            group("inner", &children("outer")),
            entry("separator:x", &children("inner"), Kind::Separator),
        ];
        assert!(ids(&resolve(&entries), TEXT).is_empty());
        let mut disabled = entry("wear", &children("inner"), Kind::Action(0));
        disabled.enabled = false;
        entries.push(disabled);
        let resolved = resolve(&entries);
        assert_eq!(ids(&resolved, TEXT), ["outer"]);
        assert_eq!(ids(&resolved, &children("outer")), ["inner"]);
    }

    #[test]
    fn an_entry_whose_group_this_menu_does_not_have_joins_the_rows() {
        let resolved = resolve(&[entry("copy-name", &children("organize"), Kind::Action(0))]);
        assert_eq!(ids(&resolved, TEXT), ["copy-name"]);
    }

    #[test]
    fn separators_collapse_and_never_end_a_list() {
        let separator = |id: &str| entry(id, TEXT, Kind::Separator);
        let action = |id: &str| entry(id, TEXT, Kind::Action(0));
        let entries = [
            separator("a"),
            action("one"),
            separator("b"),
            separator("c"),
            action("two"),
            separator("d"),
        ];
        let rows: Vec<_> = visible_rows(&entries).iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(rows, ["one", "c", "two"]);
    }

    /// The arrangement an older version saved here is ignored.
    #[test]
    fn an_older_versions_arrangement_loads_as_the_default() {
        let saved = r#"{"profiles":{"shared":{"layout":{"removed":["bar:top"]},"open":{"organize":false},"locked":false}}}"#;
        assert_eq!(serde_json::from_str::<Preferences>(saved).expect("loads"), Preferences::default());
    }
}
