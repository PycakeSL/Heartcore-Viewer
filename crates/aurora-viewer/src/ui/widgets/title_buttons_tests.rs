// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llui/llfloater.cpp, llui/llfloater.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! A window's title bar with the choice of its buttons
//! (`title_buttons`): what it draws, and its right-click menu.

use super::*;

const ID: &str = "title_buttons_fixture_7";

fn text_rect(shape: &egui::Shape, label: &str) -> Option<egui::Rect> {
    match shape {
        egui::Shape::Text(t) if t.galley.text() == label => Some(egui::Rect::from_min_size(t.pos, t.galley.size())),
        egui::Shape::Vec(shapes) => shapes.iter().find_map(|s| text_rect(s, label)),
        _ => None,
    }
}

struct Harness {
    ctx: egui::Context,
    p: Palette,
    time: f64,
    exported: bool,
    detached: bool,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        crate::ui::fonts::apply(&ctx, crate::ui::fonts::DEFAULT);
        place_floater(&ctx, ID, egui::pos2(200.0, 120.0), Vec2::new(480.0, 300.0));
        let mut h = Self {
            ctx,
            p: theme.palette(),
            time: 0.0,
            exported: false,
            detached: false,
        };
        for _ in 0..4 {
            h.frame(Vec::new());
        }
        h
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        self.time += 0.1;
        let (mut export, mut detach) = (false, false);
        let output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            },
            |_| {
                Floater::new(ID, "Fixture title", egui::pos2(200.0, 120.0), Vec2::new(480.0, 300.0))
                    .silent()
                    .help("Fixture help")
                    .action("file-export", "Export the fixture", &mut export)
                    .menu_action("external-link", "Detach the fixture", &mut detach)
                    .show(&self.ctx, &self.p, &mut true, |ui| {
                        ui.label("body");
                    });
            },
        );
        self.exported |= export;
        self.detached |= detach;
        crate::ui::login::test_output(output)
    }

    /// The test rects of the buttons drawn at the next frame.
    fn drawn(&mut self) -> Vec<&'static str> {
        let marks: [(&str, egui::Id); 4] = [
            ("collapse", egui::Id::unique(("floater_minimize", ID))),
            ("detach", egui::Id::unique(("floater_action", ID, "external-link"))),
            ("help", egui::Id::unique(("floater_help", ID))),
            ("export", egui::Id::unique(("floater_action", ID, "file-export"))),
        ];
        self.ctx.data_mut(|d| {
            for (_, id) in &marks {
                d.remove::<egui::Rect>(*id);
            }
        });
        self.frame(Vec::new());
        marks
            .iter()
            .filter(|(_, id)| self.ctx.data(|d| d.get_temp::<egui::Rect>(*id)).is_some())
            .map(|(name, _)| *name)
            .collect()
    }

    /// Clicks the last text `label` drawn (a sub-menu's over its menu's).
    fn click(&mut self, label: &str, button: egui::PointerButton) {
        let out = self.frame(Vec::new());
        let pos = out
            .shapes
            .iter()
            .rev()
            .find_map(|s| text_rect(&s.shape, label))
            .unwrap_or_else(|| panic!("missing: {label}"))
            .center();
        let event = |pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button,
                    modifiers: Default::default(),
                },
            ]
        };
        self.frame(event(true));
        self.frame(event(false));
    }

    fn shows_text(&mut self, label: &str) -> bool {
        let out = self.frame(Vec::new());
        out.shapes.iter().any(|s| text_rect(&s.shape, label).is_some())
    }
}

#[test]
fn the_bar_draws_every_button_but_the_actions_of_the_menu_alone() {
    let mut h = Harness::new();
    assert_eq!(h.drawn(), ["collapse", "help", "export"]);
}

#[test]
fn every_action_is_in_the_right_click_menu() {
    let mut h = Harness::new();
    h.click("Fixture title", egui::PointerButton::Secondary);
    for label in [
        aurora_i18n::tr!("common-collapse"),
        "Export the fixture",
        aurora_i18n::tr!("ui-title-buttons-help"),
        aurora_i18n::tr!("common-window-reset"),
        aurora_i18n::tr!("common-close"),
    ] {
        assert!(h.shows_text(label), "the menu offers {label}");
    }
    h.click("Export the fixture", egui::PointerButton::Primary);
    assert!(h.exported, "the window's own action runs from the menu too");
    // an action of the menu alone
    h.click("Fixture title", egui::PointerButton::Secondary);
    h.click("Detach the fixture", egui::PointerButton::Primary);
    assert!(h.detached);
}
