// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloatergrouptitles.cpp, newview/fsfloatergrouptitles.h
//     Copyright (c) 2012 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
//   newview/llgroupmgr.cpp, newview/llgroupmgr.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Group titles": every title of every group in one list. Port of
//! FSFloaterGroupTitles (indra/newview/fsfloatergrouptitles.cpp,
//! floater_fs_group_titles.xml, originally LGPL 2.1): a filter, the list with
//! the title and the group, "<No group title>" first; the active title in
//! bold and selected on opening; a double click or Activate wears the
//! selected one; Info and Refresh.
//!
//! A blank role title is listed as "<Blank title>". The Legacy Viewer drops
//! it (`LLGroupMgr::processGroupTitlesReply`, `llgroupmgr.cpp`). Listing it
//! is beyond that viewer: the human asked for it. Legacy Viewer origin: no,
//! extends it (#3147). The group profile's "Title shown" combo does not list
//! it.

use super::widgets::{self, ActionKind, Floater};
use crate::theme::Palette;
use crate::world::group_titles::RoleTitles;
use aurora_net::GroupMembership;
use egui::{FontId, Rect, RichText, Sense, Vec2};
use uuid::Uuid;

/// The window's id (Floater.Toggle "fs_group_titles").
pub const WINDOW: &str = "group_titles";

const ROW_H: f32 = 22.0;
const BUTTON_H: f32 = 26.0;

/// What the window shows.
pub struct View<'a> {
    pub groups: &'a [GroupMembership],
    /// AgentDataUpdate's active group (nil: none).
    pub active: Uuid,
    pub titles: &'a RoleTitles,
}

/// What the window asks the app for.
#[derive(Debug, Clone, PartialEq)]
pub enum TitlesAction {
    /// activateGroupTitle: GroupTitleUpdate (not for "no group"), then
    /// ActivateGroup when the group is not the active one.
    Activate {
        group: Uuid,
        role: Uuid,
    },
    Info(Uuid),
    Refresh,
}

/// One row of the titles' list.
#[derive(Debug, Clone)]
struct Row {
    /// Nil: no group.
    group: Uuid,
    role: Uuid,
    group_name: String,
    /// What the list and the filter show. A blank role title is the
    /// placeholder.
    label: String,
    active: bool,
}

#[derive(Default)]
pub struct GroupTitlesUi {
    filter: String,
    selected: Option<(Uuid, Uuid)>,
    /// The active row was selected once since the window opened.
    picked: bool,
}

/// The titles of `view`: "<No group title>" first, then by title and group
/// (title_sort_column, `0` for no group).
fn rows(view: &View) -> Vec<Row> {
    let mut out = vec![Row {
        group: Uuid::nil(),
        role: Uuid::nil(),
        group_name: aurora_i18n::tr!("common-none").to_owned(),
        label: aurora_i18n::tr!("group-titles-no-title").to_owned(),
        active: view.active.is_nil(),
    }];
    let mut rest: Vec<Row> = view
        .groups
        .iter()
        .flat_map(|g| {
            view.titles.titles.get(&g.id).into_iter().flatten().map(move |t| Row {
                group: g.id,
                role: t.role,
                group_name: g.name.clone(),
                label: title_label(&t.title),
                active: t.selected && g.id == view.active,
            })
        })
        .collect();
    rest.sort_by_cached_key(|r| (crate::natural_order::key(&r.label), crate::natural_order::key(&r.group_name)));
    out.extend(rest);
    out
}

/// The text shown for a role title. A blank one is the placeholder. The
/// Legacy Viewer never lists it (`LLGroupMgr::processGroupTitlesReply`).
/// Legacy Viewer origin: no, extends it (#3147).
fn title_label(title: &str) -> String {
    if title.is_empty() {
        aurora_i18n::tr!("group-titles-blank").to_owned()
    } else {
        title.to_owned()
    }
}

/// The filter matches the title or the group.
fn matches(filter: &str, row: &Row) -> bool {
    let f = filter.trim().to_lowercase();
    f.is_empty() || row.label.to_lowercase().contains(&f) || row.group_name.to_lowercase().contains(&f)
}

/// The title and the group.
fn cells(row: Rect) -> [Rect; 2] {
    let (title, group) = row.split_left_right_at_fraction(0.5);
    [title, group]
}

impl GroupTitlesUi {
    /// The window closed: the active row is selected again next time.
    pub fn closed(&mut self) {
        self.picked = false;
    }

    fn header(ui: &mut egui::Ui, p: &Palette) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::hover());
        ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, p.field);
        let [title, group] = cells(rect);
        let font = FontId::proportional(12.0);
        for (cell, text) in [
            (title, aurora_i18n::tr!("group-titles-col-title")),
            (group, aurora_i18n::tr!("common-group")),
        ] {
            widgets::paint_elided(
                ui,
                text,
                egui::pos2(cell.left() + 8.0, cell.center().y),
                cell.width() - 12.0,
                font.clone(),
                p.muted,
            );
        }
    }

    fn title_rows(&mut self, ui: &mut egui::Ui, p: &Palette, shown: &[&Row], actions: &mut Vec<TitlesAction>) {
        let radius = ui.visuals().window_corner_radius;
        for row in shown {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
            let key = (row.group, row.role);
            widgets::reveal_search_selection(ui, &resp, self.selected == Some(key));
            if resp.clicked() || resp.secondary_clicked() {
                self.selected = Some(key);
            }
            if resp.double_clicked() {
                actions.push(TitlesAction::Activate { group: key.0, role: key.1 });
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            if self.selected == Some(key) {
                ui.painter().rect_filled(rect, radius, p.violet.gamma_multiply(0.30));
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, radius, p.raised.gamma_multiply(0.6));
            }
            let [title, group] = cells(rect);
            let font = if row.active {
                FontId::new(12.5, crate::ui::fonts::semibold(ui.ctx()))
            } else {
                FontId::proportional(12.5)
            };
            for (cell, text, color) in [(title, row.label.as_str(), p.ink), (group, row.group_name.as_str(), p.muted)] {
                widgets::paint_elided(
                    ui,
                    text,
                    egui::pos2(cell.left() + 8.0, cell.center().y),
                    cell.width() - 12.0,
                    font.clone(),
                    color,
                );
            }
        }
    }

    fn footer(&self, ui: &mut egui::Ui, p: &Palette, all: &[Row], actions: &mut Vec<TitlesAction>) {
        let selected = self
            .selected
            .filter(|&(group, role)| all.iter().any(|row| (row.group, row.role) == (group, role)));
        let size = Vec2::new(0.0, BUTTON_H);
        ui.horizontal_wrapped(|ui| {
            let real = selected.is_some_and(|(group, _)| !group.is_nil());
            let info = widgets::action_button_if(
                ui,
                p,
                "info-circle-filled",
                aurora_i18n::tr!("group-titles-info"),
                ActionKind::Flat,
                size,
                real,
            )
            .on_hover_text(aurora_i18n::tr!("group-titles-info-tip"));
            if info.clicked()
                && let Some((group, _)) = selected
            {
                actions.push(TitlesAction::Info(group));
            }
            let activate = widgets::action_button_if(
                ui,
                p,
                "circle-check-filled",
                aurora_i18n::tr!("group-titles-activate"),
                ActionKind::Flat,
                size,
                selected.is_some(),
            )
            .on_hover_text(aurora_i18n::tr!("group-titles-activate-tip"));
            if activate.clicked()
                && let Some((group, role)) = selected
            {
                actions.push(TitlesAction::Activate { group, role });
            }
            let refresh = widgets::action_button(ui, p, "refresh", "", ActionKind::Flat, Vec2::new(BUTTON_H, BUTTON_H))
                .on_hover_text(aurora_i18n::tr!("group-titles-refresh-tip"));
            if refresh.clicked() {
                actions.push(TitlesAction::Refresh);
            }
        });
    }

    /// Draw the window while `open`.
    pub fn show(&mut self, ctx: &egui::Context, p: &Palette, view: &View, open: &mut bool) -> Vec<TitlesAction> {
        let mut actions = Vec::new();
        if !*open {
            return actions;
        }
        let all = rows(view);
        if !self.picked
            && let Some(active) = all.iter().find(|r| r.active)
        {
            self.selected = Some((active.group, active.role));
            self.picked = true;
        }
        let mut floater = Floater::new(
            WINDOW,
            aurora_i18n::tr!("toolbar-command-group-titles"),
            egui::pos2(300.0, 160.0),
            Vec2::new(640.0, 540.0),
        );
        floater.min_size = Vec2::new(520.0, 320.0);
        floater.show(ctx, p, open, |ui| {
            let w = ui.available_width();
            ui.allocate_ui_with_layout(Vec2::new(w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                widgets::clearable_search_box(ui, p, &mut self.filter, aurora_i18n::tr!("group-titles-filter"), w);
            });
            ui.add_space(6.0);
            let shown: Vec<&Row> = all.iter().filter(|r| matches(&self.filter, r)).collect();
            let (mut list, footer) = widgets::above_footer(ui);
            Self::header(&mut list, p);
            crate::ui::scroll_area::ScrollArea::vertical()
                .id_salt("group_titles_rows")
                .auto_shrink([false, false])
                .show(&mut list, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    self.title_rows(ui, p, &shown, &mut actions);
                    let missing = view.groups.iter().any(|g| !view.titles.titles.contains_key(&g.id));
                    if missing {
                        ui.add_space(4.0);
                        ui.label(RichText::new(aurora_i18n::tr!("group-titles-loading")).size(12.0).color(p.muted));
                    }
                });
            footer.show(ui, |ui| self.footer(ui, p, &all, &mut actions));
        });
        if !*open {
            self.closed();
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_net::groups::GroupTitle;

    const G1: Uuid = Uuid::from_u128(1);
    const G2: Uuid = Uuid::from_u128(2);
    const R1: Uuid = Uuid::from_u128(11);
    const R2: Uuid = Uuid::from_u128(12);

    fn group(id: Uuid, name: &str) -> GroupMembership {
        GroupMembership {
            id,
            name: name.into(),
            insignia: Uuid::nil(),
            powers: 0,
            accept_notices: true,
            list_in_profile: true,
            contribution: 0,
        }
    }

    fn title(title: &str, role: Uuid, selected: bool) -> GroupTitle {
        GroupTitle {
            title: title.into(),
            role,
            selected,
        }
    }

    fn titles() -> RoleTitles {
        let mut t = RoleTitles::default();
        t.titles
            .insert(G1, vec![title("Builder", R1, true), title("Member", Uuid::nil(), false)]);
        let mut wolves = vec![title("Guide", R2, true)];
        wolves.extend((0..40).map(|i| title(&format!("Rank {i}"), Uuid::from_u128(100 + i), false)));
        t.titles.insert(G2, wolves);
        t
    }

    #[test]
    fn no_group_comes_first_then_titles_sorted() {
        let groups = [group(G1, "Builders"), group(G2, "Wolves")];
        let t = titles();
        let view = View {
            groups: &groups,
            active: G1,
            titles: &t,
        };
        let r = rows(&view);
        let names: Vec<&str> = r.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(names[1..5], ["Builder", "Guide", "Member", "Rank 0"]);
        assert!(r[0].group.is_nil() && !r[0].active);
        assert!(r[1].active);
        let guide = &r[2];
        assert!(!guide.active, "selected in a group not active");
        assert!(matches("wol", guide));
        assert!(!matches("builder", guide));
    }

    /// A role whose title is empty is still a row: the list shows the
    /// placeholder and the filter matches it. Activate uses the role id.
    #[test]
    fn a_blank_role_title_is_listed_and_can_be_activated() {
        let groups = [group(G1, "Builders")];
        let mut t = RoleTitles::default();
        let blank = Uuid::from_u128(6);
        t.titles
            .insert(G1, vec![title("Member", Uuid::nil(), false), title("", blank, true)]);
        let view = View {
            groups: &groups,
            active: G1,
            titles: &t,
        };
        let listed = rows(&view);
        let row = listed.iter().find(|row| row.role == blank).expect("blank role is listed");
        assert_eq!(row.group, G1);
        assert!(row.active, "the selected blank title is the active row");
        assert_eq!(row.label, aurora_i18n::tr!("group-titles-blank"));
        // typed as the catalogue writes it: the tests run in the system language
        assert!(
            matches(aurora_i18n::tr!("group-titles-blank"), row),
            "the filter sees the placeholder"
        );
    }

    /// The window keeps its size with a long list over its footer.
    #[test]
    fn the_window_keeps_its_size() {
        let groups = [group(G1, "Builders"), group(G2, "Wolves")];
        let t = titles();
        widgets::steady_tests::assert_window_steady(
            WINDOW,
            &[Vec2::new(640.0, 460.0), Vec2::new(520.0, 320.0)],
            aurora_i18n::tr!("group-titles-activate"),
            GroupTitlesUi::default,
            |ui_state, ctx, p| {
                let view = View {
                    groups: &groups,
                    active: G1,
                    titles: &t,
                };
                ui_state.show(ctx, p, &view, &mut true);
            },
        );
    }
}
