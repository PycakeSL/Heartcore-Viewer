// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/lltoolbarview.cpp, newview/lltoolbarview.h,
//   newview/llviewermenu.cpp
//     Copyright (C) 2011-2014, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

use super::*;
use crate::ui::{Panels, bars, chat::ChatUi, icons::Icons};
use egui::Vec2;

mod item_buttons;

fn button(command: &str) -> ToolButton {
    ToolButton {
        command: command.into(),
        icon: "test-icon".into(),
        tooltip: command.into(),
    }
}

fn layout() -> Layout {
    Layout {
        toolbar: vec![button("inventory"), button("people"), button("preferences")],
        ..Default::default()
    }
}

fn commands(list: &[ToolButton]) -> Vec<&str> {
    list.iter().map(|b| b.command.as_str()).collect()
}

#[test]
fn toolbar_moves_in_both_directions_without_duplicates_or_noop_saves() {
    let layout = layout();
    let mut settings = ToolbarSettings::default();
    let mut state = ToolbarUi::default();
    for (command, rank, changed, wanted) in [
        ("inventory", 1, false, vec!["inventory", "people", "preferences"]),
        ("inventory", 3, true, vec!["people", "preferences", "inventory"]),
        ("inventory", 0, true, vec!["inventory", "people", "preferences"]),
        ("friends", 1, true, vec!["inventory", "friends", "people", "preferences"]),
        ("friends", 2, false, vec!["inventory", "friends", "people", "preferences"]),
    ] {
        state.pending = Some(Edit::Insert(button(command), rank));
        assert_eq!(state.commit(&layout, &mut settings), changed);
        assert_eq!(commands(settings.buttons(&layout)), wanted);
    }
}

#[test]
fn toolbar_persistence_preserves_an_empty_bar_and_the_skins_defaults() {
    let mut layout = layout();
    let mut settings = ToolbarSettings::default();
    let mut state = ToolbarUi {
        pending: Some(Edit::Remove("people".into())),
        ..Default::default()
    };
    assert!(state.commit(&layout, &mut settings));
    let json = serde_json::to_string(&settings).expect("serialize");
    settings = serde_json::from_str(&json).expect("round trip");
    assert_eq!(settings.buttons(&layout)[0].icon, "test-icon");
    state.pending = Some(Edit::Clear);
    assert!(state.commit(&layout, &mut settings));
    settings = serde_json::from_str(&serde_json::to_string(&settings).expect("serialize")).expect("round trip");
    assert!(settings.buttons(&layout).is_empty());
    state.pending = Some(Edit::Restore);
    assert!(state.commit(&layout, &mut settings));
    layout.toolbar.push(button("home"));
    assert_eq!(settings.buttons(&layout).len(), 4, "defaults follow skin hot reload");
    state.pending = Some(Edit::Restore);
    assert!(!state.commit(&layout, &mut settings), "nothing to restore");
    let old: ToolbarSettings = serde_json::from_str("{}").expect("old settings");
    assert!(old.buttons.is_none());
}

#[test]
fn toolbar_lock_blocks_every_edit_and_the_window_keeps_the_skins_icons() {
    let layout = layout();
    let mut settings = ToolbarSettings::first();
    let mut state = ToolbarUi::default();
    for edit in [
        Edit::Clear,
        Edit::Restore,
        Edit::Remove("people".into()),
        Edit::Insert(button("home"), 0),
    ] {
        state.pending = Some(edit);
        assert!(!state.commit(&layout, &mut settings));
        assert!(settings.buttons.is_none());
    }
    let catalogue = catalogue(&layout);
    let inventory: Vec<_> = catalogue.iter().filter(|b| b.command == "inventory").collect();
    assert_eq!(inventory.len(), 1);
    assert_eq!(inventory[0].icon, "test-icon");
    assert!(catalogue.windows(2).all(|w| sort_key(label(&w[0])) <= sort_key(label(&w[1]))));
    state.pending = Some(Edit::Lock);
    assert!(state.commit(&layout, &mut settings));
    assert!(!settings.locked);
}

/// While the window is open the bar acts as unlocked, and the lock saved is
/// the user's own.
#[test]
fn the_lock_is_set_aside_while_the_window_is_open() {
    let layout = layout();
    let mut settings = ToolbarSettings::first();
    let mut state = ToolbarUi {
        open: true,
        ..Default::default()
    };
    state.suspend_lock(&mut settings);
    assert!(!settings.locked && state.lock_shown(settings.locked));
    state.pending = Some(Edit::Remove("people".into()));
    assert!(state.commit(&layout, &mut settings));
    state.restore_lock(&mut settings);
    assert!(settings.locked);
    assert_eq!(commands(settings.buttons(&layout)), ["inventory", "preferences"]);
    // "Lock toolbar buttons" clicked meanwhile unlocks it
    state.suspend_lock(&mut settings);
    state.pending = Some(Edit::Lock);
    assert!(state.commit(&layout, &mut settings));
    state.restore_lock(&mut settings);
    assert!(!settings.locked);
    // closed, the lock is the lock
    settings.locked = true;
    state.open = false;
    state.suspend_lock(&mut settings);
    assert!(settings.locked);
}

#[test]
fn toolbar_insertion_uses_button_centres() {
    let rects: Vec<_> = [-40.0, 10.0, 60.0]
        .into_iter()
        .map(|x| Rect::from_min_size(egui::pos2(x, 0.0), Vec2::new(40.0, 22.0)))
        .collect();
    for (x, rank) in [(-25.0, 0), (-15.0, 1), (29.0, 1), (31.0, 2), (79.0, 2), (120.0, 3)] {
        assert_eq!(insertion(&rects, x), rank, "at {x}");
    }
    assert_eq!(insertion(&[], 10.0), 0);
}

#[test]
fn toolbar_migration_uses_the_first_connected_accounts_layout_not_another_accounts() {
    let first = uuid::Uuid::from_u128(101);
    let second = uuid::Uuid::from_u128(102);
    let of = |command: &str, locked| ToolbarSettings {
        buttons: Some(vec![button(command)]),
        locked,
        ..Default::default()
    };
    let legacy = std::collections::HashMap::from([(first, of("people", false)), (second, of("inventory", true))]);
    let old = serde_json::json!({ "toolbar": legacy });
    let settings: crate::settings::Settings = serde_json::from_value(old).expect("previous settings format");
    // A settings change at login must not lose the account's layout before it
    // enters the world and the migration knows which layout to adopt.
    let before_login = serde_json::to_string(&settings).expect("pre-login save");
    let mut restored: crate::settings::Settings = serde_json::from_str(&before_login).expect("pre-login restart");
    assert!(restored.migrate_toolbar(second));
    let common = restored.toolbar.as_ref().expect("migrated toolbar");
    assert_eq!(commands(common.buttons(&layout())), ["inventory"]);
    assert!(common.locked);
    assert!(!restored.migrate_toolbar(first));
    let saved = serde_json::to_value(&restored).expect("common settings");
    assert!(saved.get("toolbar").is_none(), "old account layouts are retired");
    assert!(saved["toolbar_common"]["locked"].as_bool().expect("lock"));
}

#[test]
fn toolbar_shared_empty_layout_wins_over_legacy_accounts_and_defaults_follow_the_skin() {
    let account = uuid::Uuid::from_u128(101);
    let legacy = std::collections::HashMap::from([(
        account,
        ToolbarSettings {
            buttons: Some(vec![button("inventory")]),
            ..Default::default()
        },
    )]);
    let saved = serde_json::json!({ "toolbar": legacy, "toolbar_common": { "buttons": [], "locked": true } });
    let mut settings: crate::settings::Settings = serde_json::from_value(saved).expect("mixed settings");
    assert!(settings.migrate_toolbar(account), "retire stale legacy entries");
    let common = settings.toolbar.as_ref().expect("common toolbar");
    assert!(common.buttons(&layout()).is_empty(), "empty is a user choice");
    assert!(common.locked);
    assert!(!settings.migrate_toolbar(account));

    let mut missing: crate::settings::Settings = serde_json::from_str("{}").expect("missing settings");
    assert!(missing.migrate_toolbar(account));
    let first = missing.toolbar.as_ref().expect("common defaults");
    assert_eq!(first.buttons(&layout()), layout().toolbar);
    assert!(first.locked, "a new profile's toolbar is locked");
}

/// The bars saved while the whole interface was arranged: the buttons of the
/// bottom toolbar stay in their order, its blocks, separators and drawers go,
/// and so do the other bars.
#[test]
fn toolbar_saved_with_the_former_interface_keeps_the_buttons_of_the_bottom_bar() {
    let saved = serde_json::json!({
        "composed": true,
        "buttons": [
            button("bar_chat"), button("separator:chat-tools"), button("speak"), button("people"),
            button("drawer:tools"), button("divider:a"), button("toolbar_floating"), button("people"), button(""),
            button("menu:common-world"), button("howto"), button("separator:end"),
        ],
        "top": [button("aurora_menu"), button("bar_navigation"), button("bar_clock")],
        "left": [button("radar")],
        "drawers": { "drawer:tools": { "buttons": [button("map")] } },
        "appearance": { "people": { "icon": "star-filled" } },
        "shortcuts": {},
        "locked": true,
    });
    let mut settings: ToolbarSettings = serde_json::from_value(saved).expect("former settings");
    settings.sanitize();
    assert_eq!(commands(settings.buttons(&layout())), ["speak", "people", "menu:common-world"]);
    assert!(settings.locked);
    let written = serde_json::to_value(&settings).expect("saved again");
    let mut keys: Vec<_> = written.as_object().expect("an object").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["buttons", "locked"]);
}

#[test]
fn toolbar_custom_skin_labels_are_kept_and_built_in_labels_follow_the_language() {
    assert_eq!(label(&button("inventory")), "inventory", "skin's explicit custom label");
    let translated = ToolButton {
        tooltip: aurora_i18n::tr_in!("fr", "common-inventory").into(),
        ..button("inventory")
    };
    assert_eq!(label(&translated), aurora_i18n::tr!("common-inventory"));
}

/// Each command once, with an embedded icon and its label in every
/// language; a ready one does something, another does nothing.
#[test]
fn toolbar_catalogue_holds_each_command_once_and_runs_the_ready_ones() {
    let all = catalogue(&Layout::default());
    assert_eq!(all.len(), COMMANDS.len());
    let mut ids: Vec<_> = COMMANDS.iter().map(|c| c.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), COMMANDS.len(), "each command once");
    assert!(ready("movelock") && ready("move_lock"));
    assert_eq!(catalogue::find("move_lock").map(|c| c.id), Some("movelock"));
    assert_eq!(all.iter().filter(|b| b.command == "movelock").count(), 1);
    assert!(!all.iter().any(|b| b.command == "move_lock"));
    let ctx = egui::Context::default();
    for command in COMMANDS {
        assert!(!retired(command.id), "{}", command.id);
        assert!(
            command.icon == "AO" || crate::ui::icons::embedded(command.icon),
            "{}: icon {} is not embedded",
            command.id,
            command.icon
        );
        for (language, _) in aurora_i18n::available_languages() {
            assert_ne!(command.label_in(language), command.key, "{}: no label in {language}", command.id);
        }
        // Speak and Favorites have buttons of their own
        if matches!(command.id, "speak" | "favorites") {
            continue;
        }
        let mut panels = Panels::from_settings(&crate::settings::Settings::default());
        let before = format!("{panels:?}");
        let action = bars::run_command(&ctx, command.id, &mut panels);
        let did = !matches!(action, bars::BarAction::None) || format!("{panels:?}") != before;
        assert_eq!(did, command.ready, "{}", command.id);
    }
    assert!(ready("a_skin_command"));
}

/// The Build modes' buttons carry short labels, "Build - " and the build
/// window's tool, like every other button; the Build menu names them without
/// the prefix and shows their Ctrl+3/4/5 in its keys column.
#[test]
fn toolbar_build_buttons_have_short_labels() {
    for (id, label) in [("build_edit", "Build - Edit"), ("build_land", "Build - Land")] {
        let command = catalogue::find(id).expect("menu command");
        assert_eq!(command.label_in("en"), label);
        let label = command.label();
        assert!(!label.contains("Ctrl") && !label.contains('('), "{id}: {label}");
    }
}

/// One function, one icon: the menu commands' icons are not another
/// command's of the catalogue.
#[test]
fn toolbar_menu_commands_have_icons_of_their_own() {
    for id in ["movelock_options", "build_land"] {
        let icon = catalogue::find(id).expect("menu command").icon;
        let others: Vec<_> = COMMANDS.iter().filter(|c| c.id != id && c.icon == icon).map(|c| c.id).collect();
        assert!(others.is_empty(), "{id}'s {icon} is also {others:?}'s");
    }
}

/// Build - Edit saved with its former icon takes the build window's
/// (pointer); another icon stays.
#[test]
fn saved_build_buttons_take_the_build_window_icons() {
    let saved = |command: &str, icon: &str| ToolButton {
        icon: icon.into(),
        ..button(command)
    };
    let mut settings = ToolbarSettings {
        buttons: Some(vec![saved("build_edit", "pencil-filled"), saved("inventory", "pencil-filled")]),
        ..Default::default()
    };
    assert!(settings.migrate_build_icons());
    let icons: Vec<_> = settings.buttons.iter().flatten().map(|b| b.icon.as_str()).collect();
    assert_eq!(icons, ["pointer-filled", "pencil-filled"]);
    assert!(!settings.migrate_build_icons(), "once");
}

struct Bench {
    ctx: egui::Context,
    state: ToolbarUi,
    settings: ToolbarSettings,
    panels: Panels,
    saves: usize,
    action: bars::BarAction,
    /// Our avatar sits.
    seated: bool,
}

impl Default for Bench {
    fn default() -> Self {
        let settings = crate::settings::Settings {
            show_people: false,
            show_inventory: false,
            ..Default::default()
        };
        Self {
            ctx: Default::default(),
            state: Default::default(),
            settings: Default::default(),
            panels: Panels::from_settings(&settings),
            saves: 0,
            action: bars::BarAction::None,
            seated: false,
        }
    }
}

impl Bench {
    /// With these buttons on the bar.
    fn with(commands: &[&str]) -> Self {
        let mut bench = Self::default();
        bench.settings.buttons = Some(commands.iter().map(|command| button(command)).collect());
        bench
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        // the dock is an egui area: shown from its second frame on
        if self.ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT) == 0 {
            self.frame_once(Vec::new());
        }
        self.frame_once(events)
    }

    fn frame_once(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let p = crate::theme::Theme::default().palette();
        let layout = layout();
        let mut output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(900.0, 650.0))),
                events,
                ..Default::default()
            },
            |ui| {
                let (_, action, _, _) = bars::bottom_bar(
                    ui,
                    &p,
                    &Icons::default(),
                    &layout,
                    &mut self.state,
                    &self.settings,
                    &mut self.panels,
                    &mut ChatUi::default(),
                    &crate::gestures::Manager::default(),
                    0,
                    None,
                    false,
                    self.seated,
                    false,
                    &mut 0.0,
                    &mut bars::MicButton::default(),
                    false,
                    None,
                    &bars::favorites::View::default(),
                );
                self.action = action;
                self.state.show(ui.ctx(), &p, &layout, &self.settings);
                if self.state.commit(&layout, &mut self.settings) {
                    self.saves += 1;
                }
            },
        );
        output.textures_delta.clear();
        output
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.frame(vec![]);
        }
    }

    fn placed(&self) -> Vec<String> {
        self.settings.buttons(&layout()).iter().map(|b| b.command.clone()).collect()
    }

    fn window(&self) -> Rect {
        self.ctx
            .memory(|memory| memory.area_rect(egui::Id::unique(EDITOR_WINDOW)))
            .expect("the window")
    }

    /// The window's tile of `command`, filtered to the top of the grid.
    fn tile(&mut self, command: &str) -> egui::Pos2 {
        self.state.search = command.into();
        self.frames(2);
        self.ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::unique(("toolbar_catalogue", command))))
            .expect("catalogue tile")
            .center()
    }

    fn pos(&self, command: &str) -> egui::Pos2 {
        self.ctx
            .read_response(bars::tool_button_id(command))
            .expect("real button")
            .rect
            .center()
    }

    fn moved(&mut self, pos: egui::Pos2) {
        self.frame(vec![egui::Event::PointerMoved(pos)]);
    }

    fn pointer(&mut self, pos: egui::Pos2, pressed: bool, secondary: bool) {
        self.frame(vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: if secondary {
                    egui::PointerButton::Secondary
                } else {
                    egui::PointerButton::Primary
                },
                pressed,
                modifiers: Default::default(),
            },
        ]);
    }

    /// A click, and what the bottom bar did of it.
    fn click(&mut self, pos: egui::Pos2) -> bars::BarAction {
        self.pointer(pos, true, false);
        self.pointer(pos, false, false);
        std::mem::replace(&mut self.action, bars::BarAction::None)
    }

    fn right_click(&mut self, pos: egui::Pos2) {
        self.pointer(pos, true, true);
        self.pointer(pos, false, true);
    }

    /// `command`'s button dragged to `to` and let go there.
    fn drag(&mut self, command: &str, to: egui::Pos2) {
        self.pointer(self.pos(command), true, false);
        self.moved(to);
        self.moved(to);
        self.pointer(to, false, false);
    }

    /// Where `wanted` is written, the last drawn first (a menu over the
    /// window).
    fn find(&mut self, wanted: &str) -> Option<egui::Pos2> {
        fn find(shape: &egui::Shape, wanted: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(t) if t.galley.text() == wanted => Some(t.pos + Vec2::new(4.0, 7.0)),
                egui::Shape::Vec(v) => v.iter().rev().find_map(|s| find(s, wanted)),
                _ => None,
            }
        }
        self.frame(vec![]);
        let shapes = self.frame(vec![]).shapes;
        shapes.iter().rev().find_map(|s| find(&s.shape, wanted))
    }

    fn text(&mut self, wanted: &str) -> egui::Pos2 {
        self.find(wanted).unwrap_or_else(|| panic!("no {wanted:?} on screen"))
    }
}

#[test]
fn a_button_dragged_along_the_bar_is_saved_once_on_release_and_escape_cancels() {
    let mut bench = Bench::default();
    bench.frames(1);
    let from = bench.pos("inventory");
    let to = bench.pos("preferences") + Vec2::new(10.0, 0.0);
    bench.pointer(from, true, false);
    bench.moved(to);
    bench.moved(to);
    assert_eq!(bench.saves, 0, "nothing is saved while it is carried");
    assert!(ToolbarUi::dragging(&bench.ctx));
    bench.pointer(to, false, false);
    assert_eq!(bench.placed(), ["people", "preferences", "inventory"]);
    assert_eq!(bench.saves, 1);
    assert!(!bench.panels.inventory, "a drag is no click");
    bench.frames(1);
    bench.pointer(bench.pos("inventory"), true, false);
    bench.moved(bench.pos("people"));
    bench.frame(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    bench.pointer(bench.pos("people"), false, false);
    assert_eq!(bench.saves, 1);
}

#[test]
fn a_button_dropped_in_the_world_or_on_the_window_leaves_the_bar() {
    let mut bench = Bench::default();
    bench.frames(2);
    bench.drag("people", egui::pos2(300.0, 200.0));
    assert_eq!(bench.placed(), ["inventory", "preferences"]);
    bench.state.open = true;
    bench.frames(3);
    let window = bench.window();
    bench.drag("preferences", egui::pos2(window.center().x, window.bottom() - 12.0));
    assert_eq!(bench.placed(), ["inventory"]);
    assert_eq!(bench.saves, 2);
    // let go outside the viewer, it stays
    bench.drag("inventory", egui::pos2(-20.0, 100.0));
    assert_eq!(bench.placed(), ["inventory"]);
    assert!(!ToolbarUi::dragging(&bench.ctx));
    assert_eq!(bench.saves, 2);
}

#[test]
fn the_windows_tiles_go_to_an_empty_bar_by_drag_and_by_click() {
    let mut bench = Bench::with(&[]);
    bench.frames(3);
    let background = egui::Id::unique("toolbar_background");
    assert!(bench.ctx.read_response(background).is_none(), "an empty bar does not show");
    bench.state.open = true;
    bench.frames(3);
    let source = bench.tile("friends");
    bench.pointer(source, true, false);
    bench.moved(source + Vec2::new(0.0, 30.0));
    let target = bench.ctx.read_response(background).expect("the empty bar").rect.center();
    bench.moved(target);
    bench.moved(target);
    bench.pointer(target, false, false);
    assert_eq!(bench.placed(), ["friends"]);
    let appearance = bench.tile("appearance");
    bench.click(appearance);
    assert_eq!(bench.placed(), ["friends", "appearance"]);
    assert_eq!(bench.saves, 2);
    // a placed one is not added again
    let friends = bench.tile("friends");
    bench.click(friends);
    assert_eq!(bench.placed(), ["friends", "appearance"]);
}

#[test]
fn a_right_click_removes_its_button_without_opening_its_window() {
    let mut bench = Bench::default();
    bench.frames(2);
    bench.right_click(bench.pos("people"));
    let remove = bench.text(aurora_i18n::tr!("toolbar-remove"));
    bench.click(remove);
    assert_eq!(bench.placed(), ["inventory", "preferences"]);
    assert!(!bench.panels.people);
    assert_eq!(bench.saves, 1);
}

#[test]
fn a_locked_bar_moves_nothing_and_its_right_click_unlocks_it() {
    let mut bench = Bench::default();
    bench.settings.locked = true;
    bench.frames(2);
    bench.drag("inventory", bench.pos("preferences"));
    assert_eq!(bench.saves, 0);
    assert!(!ToolbarUi::dragging(&bench.ctx));
    bench.right_click(bench.pos("people"));
    assert!(bench.find(aurora_i18n::tr!("toolbar-remove")).is_none());
    let lock = bench.text(aurora_i18n::tr!("toolbar-lock"));
    bench.click(lock);
    assert!(!bench.settings.locked);
    assert_eq!(bench.saves, 1);
}

#[test]
fn a_right_click_opens_the_window_of_the_buttons() {
    let mut bench = Bench::default();
    bench.frames(2);
    bench.right_click(bench.pos("people"));
    let row = bench.text(aurora_i18n::tr!("toolbar-title"));
    bench.click(row);
    assert!(bench.state.open);
    assert_eq!(bench.saves, 0);
}

#[test]
fn clear_and_restore_ask_first() {
    let mut bench = Bench::default();
    bench.state.open = true;
    bench.frames(3);
    let click = |bench: &mut Bench, text: &str| {
        let at = bench.text(text);
        bench.click(at);
    };
    click(&mut bench, aurora_i18n::tr!("toolbar-clear"));
    click(&mut bench, aurora_i18n::tr!("common-cancel"));
    assert_eq!((bench.saves, bench.placed().len()), (0, 3));
    click(&mut bench, aurora_i18n::tr!("toolbar-clear"));
    click(&mut bench, aurora_i18n::tr!("common-ok"));
    assert_eq!((bench.saves, bench.placed().len()), (1, 0));
    click(&mut bench, aurora_i18n::tr!("toolbar-restore"));
    click(&mut bench, aurora_i18n::tr!("common-ok"));
    assert_eq!((bench.saves, bench.placed().len()), (2, 3));
}

#[test]
fn the_window_resizes_by_its_corner_and_keeps_its_tiles_inside() {
    let mut bench = Bench::default();
    bench.state.open = true;
    bench.frames(8);
    let original = bench.window();
    let grip = original.right_bottom() - Vec2::splat(1.0);
    bench.moved(grip);
    bench.pointer(grip, true, false);
    let target = grip - Vec2::new(130.0, 100.0);
    bench.moved(target);
    bench.pointer(target, false, false);
    bench.frames(8);
    let resized = bench.window();
    assert!(resized.width() < original.width() - 80.0, "{original:?} -> {resized:?}");
    assert!(resized.height() < original.height() - 60.0, "{original:?} -> {resized:?}");
    let tiles = catalogue_view::entries(&layout(), &bench.settings, &commands::Catalogue::default());
    for tile in tiles.iter().filter(|tile| tile.in_view(false, "")) {
        let rect = bench
            .ctx
            .data(|d| d.get_temp::<Rect>(egui::Id::unique(("toolbar_catalogue", &tile.button.command))))
            .expect("catalogue button");
        assert!(
            rect.left() >= resized.left() && rect.right() <= resized.right(),
            "{rect:?} / {resized:?}"
        );
    }
}

/// The button of `command` has the violet face of a lit button (hovered
/// or not) in `output`.
fn lit(bench: &Bench, output: &egui::FullOutput, command: &str) -> bool {
    fn face(shape: &egui::Shape, rect: Rect, faces: &[egui::Color32]) -> bool {
        match shape {
            egui::Shape::Rect(r) => r.rect == rect && faces.contains(&r.fill),
            egui::Shape::Vec(v) => v.iter().any(|s| face(s, rect, faces)),
            _ => false,
        }
    }
    let p = crate::theme::Theme::default().palette();
    let faces = [p.violet.gamma_multiply(0.40), p.violet.gamma_multiply(0.55)];
    let rect = bench.ctx.read_response(bars::tool_button_id(command)).expect("real button").rect;
    output.shapes.iter().any(|s| face(&s.shape, rect, &faces))
}

/// The bench draws the toolbar and never the top bar, as with the interface
/// hidden or chatting in mouselook: the buttons still follow the selection,
/// Fly override and Quickjump given by the app.
#[test]
fn toolbar_buttons_follow_the_app_state_without_the_top_bar() {
    let mut bench = Bench::with(&["edit_particles", "fly_override", "quickjump"]);
    bench.frames(2);
    let particles = bench.pos("edit_particles");
    assert!(matches!(bench.click(particles), bars::BarAction::None));
    let output = bench.frame(vec![]);
    assert!(!lit(&bench, &output, "fly_override") && !lit(&bench, &output, "quickjump"));
    bench.state.edit_particles = true;
    bench.state.fly_override_active = true;
    bench.frames(1);
    assert!(matches!(bench.click(particles), bars::BarAction::EditParticles));
    let output = bench.frame(vec![]);
    assert!(lit(&bench, &output, "fly_override"), "Fly override lights while on");
    assert!(!lit(&bench, &output, "quickjump"));
    bench.state.fly_override_active = false;
    bench.state.quickjump_active = true;
    let output = bench.frame(vec![]);
    assert!(!lit(&bench, &output, "fly_override"), "a toggled Fly override goes dark");
    assert!(lit(&bench, &output, "quickjump"), "Quickjump lights while on");
}

/// enable_standup_self (indra/newview/llviewermenu.cpp): the Stand up
/// button does nothing while standing, and stands while seated.
#[test]
fn toolbar_stand_up_button_is_greyed_while_standing() {
    let mut bench = Bench::with(&["stand_up"]);
    bench.frames(2);
    let pos = bench.pos("stand_up");
    assert!(matches!(bench.click(pos), bars::BarAction::None));
    bench.seated = true;
    bench.frames(1);
    assert!(matches!(bench.click(pos), bars::BarAction::StandUp));
}

/// The Favorites button opens its grid on a left click, its menu on a right
/// click.
#[test]
fn favorites_left_grid_and_right_menu_stay_separate() {
    let mut bench = Bench::with(&["favorites"]);
    bench.frames(2);
    let pos = bench.pos("favorites");
    bench.click(pos);
    bench.frames(1);
    assert!(bars::favorites::take_shown(&bench.ctx), "left click opens Favorites");
    bench.right_click(pos);
    bars::favorites::take_shown(&bench.ctx);
    bench.frames(1);
    assert!(!bars::favorites::take_shown(&bench.ctx), "right click only opens the menu");
    bench.text(aurora_i18n::tr!("toolbar-lock"));
}
