// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloatergrouptitles.cpp, newview/fsfloatergrouptitles.h
//     Copyright (c) 2012 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
//   newview/fsgrouptitleregionmgr.cpp, newview/fsgrouptitleregionmgr.h
//     Copyright (C) 2026, The Phoenix Firestorm Project, Inc.
//     originally LGPL 2.1 only
//   newview/llstartup.cpp, newview/llstartup.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The Group titles window (`ui/group_titles.rs`): every group's titles asked
//! while it is open, and its actions.
use super::*;
use crate::ui::group_titles::{TitlesAction, View};
use uuid::Uuid;

impl App {
    /// Every frame: the titles the open window lists.
    pub(super) fn group_titles_tick(&mut self) {
        if !self.panels.group_titles {
            return;
        }
        let groups: Vec<Uuid> = self.world.groups.groups.iter().map(|g| g.id).collect();
        for cmd in self.world.role_titles.request(groups) {
            self.send(cmd);
        }
    }

    /// The Group titles window, while open.
    pub(super) fn group_titles_window(&mut self, ctx: &egui::Context, p: &crate::theme::Palette) {
        let mut open = self.panels.group_titles;
        let view = View {
            groups: &self.world.groups.groups,
            active: self.world.groups.active,
            titles: &self.world.role_titles,
        };
        let actions = self.group_titles_ui.show(ctx, p, &view, &mut open);
        self.panels.group_titles = open;
        for action in actions {
            self.on_group_titles_action(action);
        }
    }

    fn on_group_titles_action(&mut self, action: TitlesAction) {
        match action {
            // FSFloaterGroupTitles::activateGroupTitle
            TitlesAction::Activate { group, role } => {
                if !group.is_nil() {
                    self.send(NetCommand::GroupTitleUpdate { group, role });
                }
                if self.world.groups.active != group && self.world.rlva_can_change_group() {
                    self.send(NetCommand::ActivateGroup(group));
                }
            }
            TitlesAction::Info(group) => ui::group_profile::request_open(&self.egui_ctx, group),
            TitlesAction::Refresh => {
                let groups: Vec<Uuid> = self.world.groups.groups.iter().map(|g| g.id).collect();
                for cmd in self.world.role_titles.refresh(groups) {
                    self.send(cmd);
                }
            }
        }
    }
}
