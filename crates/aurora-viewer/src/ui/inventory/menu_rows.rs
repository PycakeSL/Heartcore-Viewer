//! The inventory's right-click menu drawn: its bars of icons, its rows and
//! their groups, laid out by `menu_layout`.
use super::menu_layout::{Direction, Entry, ICON_SLOTS, Kind, Preferences, Resolved, TEXT, children, resolve, visible_rows};
use crate::{
    theme::Palette,
    ui::{menu, widgets},
};
use egui::{Id, Pos2, Response, Sense, Ui, Vec2};
use uuid::Uuid;

const WIDTH: f32 = 272.0;

/// The native window `viewport` lost the focus. The menu's own window is
/// asked, not the pass under way: the inventory finishes its menus in the
/// viewer's pass, while a menu of a window outside the viewer is drawn in
/// that window's (#4820: the viewer's window, unfocused while the one
/// outside was used, closed its sub-menus at every frame).
fn lost_window_focus(ctx: &egui::Context, viewport: egui::ViewportId) -> bool {
    // A minimized window can lose and regain focus between rendered frames.
    ctx.input_for(viewport, |i| {
        !i.focused || i.events.iter().any(|event| matches!(event, egui::Event::WindowFocused(false)))
    })
}

#[derive(Default)]
pub(super) struct State {
    /// The inventory entry the open menu is for, and the menu's layer.
    root: Option<(Uuid, Id)>,
    /// The window the menu is drawn in (`lost_window_focus`).
    viewport: egui::ViewportId,
    frame: u64,
    right_frame: Option<u64>,
    last_right: Option<Pos2>,
    submenus: Vec<egui::LayerId>,
    #[cfg(test)]
    rects: std::collections::BTreeMap<String, egui::Rect>,
}

impl State {
    fn reset(&mut self, ctx: &egui::Context) {
        if let Some((_, root)) = self.root.take() {
            egui::containers::menu::MenuState::from_id(ctx, root, |state| state.open_item = None);
        }
        self.last_right = None;
        self.submenus.clear();
    }

    fn dismiss(&mut self, ctx: &egui::Context) {
        let root = self.root.map(|(_, root)| root);
        self.reset(ctx);
        if let Some(root) = root {
            egui::Popup::close_id(ctx, root);
        }
    }

    /// A menu no longer drawn (the inventory closed, the popup replaced), or
    /// whose window lost the focus, is closed.
    pub(super) fn finish_frame(&mut self, ctx: &egui::Context) {
        if self.root.is_some()
            && (lost_window_focus(ctx, self.viewport) || self.frame != ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT))
        {
            self.dismiss(ctx);
        }
    }

    /// Where the last menu drew a row or an icon cell (`slot:<bar>:<n>`).
    #[cfg(test)]
    pub(super) fn rect(&self, key: &str) -> Option<egui::Rect> {
        self.rects.get(key).copied()
    }
}

/// Draws the menu of the entry `item`: the index of the command chosen.
pub(super) fn show(ui: &mut Ui, p: &Palette, item: Uuid, available: &[Entry], prefs: &mut Preferences, state: &mut State) -> Option<usize> {
    let frame = ui.ctx().cumulative_frame_nr_for(egui::ViewportId::ROOT);
    let root = ui.layer_id().id;
    let fresh = state.root != Some((item, root)) || frame > state.frame + 1;
    if fresh {
        // a newly opened menu can reuse the previous popup's id
        state.reset(ui.ctx());
    }
    state.viewport = ui.ctx().viewport_id();
    if lost_window_focus(ui.ctx(), state.viewport) || (!fresh && closed_by_hand(ui, state, frame)) {
        state.dismiss(ui.ctx());
        ui.close();
        return None;
    }
    if fresh {
        state.last_right = ui.input(|i| i.pointer.secondary_clicked().then(|| i.pointer.interact_pos()).flatten());
    }
    state.root = Some((item, root));
    state.frame = frame;
    state.submenus.clear();
    menu::distinct_surface(ui);
    let resolved = resolve(available);
    let mut view = View {
        p,
        resolved: &resolved,
        prefs,
        state,
        chosen: None,
    };
    ui.set_min_width(WIDTH);
    let height = (ui.ctx().content_rect().height() - 32.0).max(100.0);
    ui.set_max_height(height);
    crate::ui::scroll_area::ScrollArea::vertical()
        .max_height(height)
        .show(ui, |ui| view.zone(ui, TEXT));
    // a click in the menu raises it above its open sub-menus
    for layer in &view.state.submenus {
        ui.ctx().move_to_top(*layer);
    }
    view.chosen
}

/// Escape, or a second right click at the place of the last one, closes the
/// whole menu.
fn closed_by_hand(ui: &Ui, state: &mut State, frame: u64) -> bool {
    let (pos, secondary, escape) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.secondary_clicked(),
            i.key_pressed(egui::Key::Escape),
        )
    });
    let moved = state.last_right.zip(pos).is_some_and(|(a, b)| a.distance(b) > 2.0);
    if moved {
        state.last_right = None;
    }
    // once per frame, which may draw the menu in several passes
    if secondary && state.right_frame.replace(frame) != Some(frame) {
        if state.last_right.is_some() {
            return true;
        }
        state.last_right = pos;
    }
    escape
}

/// The width a full-width part takes: the natural one while the menu is
/// measured, or the first estimate would widen it for good.
fn row_width(ui: &Ui) -> f32 {
    if ui.is_sizing_pass() {
        WIDTH
    } else {
        ui.available_width().max(WIDTH)
    }
}

struct View<'a> {
    p: &'a Palette,
    resolved: &'a Resolved,
    prefs: &'a mut Preferences,
    state: &'a mut State,
    chosen: Option<usize>,
}

impl View<'_> {
    /// Every bar keeps its eight cells, the unused ones included.
    fn bar(&mut self, ui: &mut Ui, zone: &str) {
        let resolved = self.resolved;
        let cell = Vec2::new(row_width(ui) / ICON_SLOTS as f32, 27.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for slot in 0..ICON_SLOTS {
                ui.push_id(slot, |ui| {
                    let entry = resolved[zone].iter().find(|entry| entry.slot == Some(slot));
                    let (icon, label) = entry.map_or(("", ""), |entry| (entry.icon.as_str(), entry.label.as_str()));
                    let response = menu::icon_cell(ui, self.p, icon, label, entry.is_some_and(|entry| entry.enabled), cell);
                    #[cfg(test)]
                    self.state.rects.insert(format!("slot:{zone}:{slot}"), response.rect);
                    if let Some(entry) = entry {
                        self.interact(ui, &response, entry, true);
                    }
                });
            }
        });
    }

    fn zone(&mut self, ui: &mut Ui, zone: &str) {
        let resolved = self.resolved;
        for entry in visible_rows(resolved.get(zone).map_or(&[], Vec::as_slice)) {
            ui.push_id(&entry.id, |ui| {
                let down = match entry.kind {
                    Kind::IconBar => return self.bar(ui, &entry.id),
                    Kind::Separator => {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(row_width(ui), 8.0), Sense::hover());
                        ui.painter()
                            .hline(rect.x_range().shrink(4.0), rect.center().y, widgets::divider_stroke(self.p));
                        return;
                    }
                    Kind::Group { direction, .. } => Some(direction == Direction::Vertical),
                    Kind::Action(_) => None,
                };
                // the entry's shortcut, from the inventory's one table
                let keys = super::shortcuts::for_menu_entry(&entry.id)
                    .and_then(|command| super::shortcuts::label(ui.ctx(), command))
                    .unwrap_or_default();
                let response = menu::entry_row(ui, self.p, &entry.icon, &entry.label, entry.enabled, entry.checked, down, &keys);
                self.interact(ui, &response, entry, false);
            });
        }
        ui.add_space(7.0);
    }

    fn interact(&mut self, ui: &mut Ui, response: &Response, entry: &Entry, icon: bool) {
        #[cfg(test)]
        self.state.rects.insert(entry.id.clone(), response.rect);
        if entry.id == "asset-uuid" {
            let _ = response.clone().on_hover_text(aurora_i18n::tr!("inventory-copy-asset-uuid-help"));
        }
        let (direction, open) = match entry.kind {
            Kind::Group { direction, open } => (direction, open),
            Kind::Action(index) => {
                if entry.enabled && response.clicked() {
                    self.chosen = Some(index);
                }
                return;
            }
            Kind::Separator | Kind::IconBar => return,
        };
        let child = children(&entry.id);
        if direction == Direction::Horizontal || icon {
            if entry.enabled {
                menu::entry_submenu(ui, response, icon, |ui| {
                    self.state.submenus.push(ui.layer_id());
                    menu::distinct_surface(ui);
                    ui.set_min_width(WIDTH);
                    crate::ui::scroll_area::ScrollArea::vertical()
                        .max_height((ui.ctx().content_rect().height() - 40.0).min(550.0))
                        .show(ui, |ui| self.zone(ui, &child));
                });
            }
            return;
        }
        let mut open = self.prefs.open.get(&entry.id).copied().unwrap_or(open);
        if response.clicked() {
            open = !open;
            self.prefs.open.insert(entry.id.clone(), open);
        }
        if open {
            ui.indent(&child, |ui| self.zone(ui, &child));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::menu_layout::{BOTTOM, TOP};
    use super::*;
    use egui::{Event, Modifiers, PointerButton};

    fn action(index: usize, id: &str, zone: &str, enabled: bool) -> Entry {
        Entry {
            id: id.into(),
            label: id.into(),
            icon: "copy-filled".into(),
            enabled,
            checked: None,
            kind: Kind::Action(index),
            zone: zone.into(),
            slot: None,
        }
    }

    fn group(id: &str, zone: &str, direction: Direction) -> Entry {
        Entry {
            kind: Kind::Group { direction, open: false },
            ..action(0, id, zone, true)
        }
    }

    struct Harness {
        ctx: egui::Context,
        state: State,
        prefs: Preferences,
        entries: Vec<Entry>,
        open: bool,
        commands: Vec<usize>,
    }

    impl Harness {
        fn new(more: Vec<Entry>) -> Self {
            let ctx = egui::Context::default();
            crate::theme::Theme::default().apply(&ctx, 1.0);
            let mut entries = vec![action(0, "open", TEXT, true), action(1, "disabled", TEXT, false)];
            for (index, id, zone, slot) in [(2, "copy", TOP, 4), (3, "delete", BOTTOM, 7)] {
                entries.push(Entry {
                    slot: Some(slot),
                    ..action(index, id, zone, true)
                });
            }
            entries.extend(more);
            let mut h = Self {
                ctx,
                state: State::default(),
                prefs: Preferences::default(),
                entries,
                open: true,
                commands: Vec::new(),
            };
            h.rest();
            h
        }

        fn frame(&mut self, events: Vec<Event>, focused: bool) {
            self.state.rects.clear();
            let p = crate::theme::Theme::default().palette();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 800.0))),
                focused,
                events,
                ..Default::default()
            };
            let ctx = self.ctx.clone();
            crate::ui::login::test_output(ctx.run_ui(input, |ui| {
                let id = Id::unique("inventory_menu_test");
                menu::popup_at(ui.ctx(), id, Pos2::new(100.0, 70.0), &mut self.open, &p, |ui| {
                    let chosen = show(ui, &p, Uuid::from_u128(1), &self.entries, &mut self.prefs, &mut self.state);
                    self.commands.extend(chosen);
                });
                self.state.finish_frame(ui.ctx());
            }));
        }

        fn rest(&mut self) {
            for _ in 0..4 {
                self.frame(Vec::new(), true);
            }
        }

        fn pointer(pos: Pos2, button: PointerButton, pressed: bool) -> Vec<Event> {
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]
        }

        fn click_at(&mut self, pos: Pos2, button: PointerButton) {
            for pressed in [true, false] {
                self.frame(Self::pointer(pos, button, pressed), true);
            }
        }

        fn click(&mut self, id: &str) {
            let pos = self.state.rects[id].center();
            self.click_at(pos, PointerButton::Primary);
        }

        fn key(&mut self, key: egui::Key) {
            for pressed in [true, false] {
                let event = Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                };
                self.frame(vec![event], true);
            }
        }
    }

    #[test]
    fn rows_and_icons_run_their_command_and_an_unavailable_one_does_not() {
        let mut h = Harness::new(Vec::new());
        h.click("disabled");
        assert!(h.commands.is_empty());
        for (key, index) in [("open", 0), ("slot:top:4", 2), ("slot:bottom:7", 3)] {
            h.commands.clear();
            h.click(key);
            assert_eq!(h.commands, [index], "{key}");
        }
    }

    #[test]
    fn a_group_unfolds_below_its_row_and_its_state_is_saved() {
        let mut h = Harness::new(vec![
            group("tools", TEXT, Direction::Vertical),
            action(4, "rename", &children("tools"), true),
        ]);
        assert!(h.state.rect("rename").is_none());
        h.click("tools");
        h.rest();
        assert_eq!(h.prefs.open.get("tools"), Some(&true));
        h.click("rename");
        assert_eq!(h.commands, [4]);
        h.click("tools");
        assert_eq!(h.prefs.open.get("tools"), Some(&false));
    }

    #[test]
    fn a_right_click_repeated_at_the_same_place_closes_the_menu() {
        let mut h = Harness::new(Vec::new());
        let pos = h.state.rects["open"].center();
        // as when a row opens a new popup: the menu first sees the release
        h.frame(Harness::pointer(pos, PointerButton::Secondary, true), true);
        h.state.root = None;
        h.frame(Harness::pointer(pos, PointerButton::Secondary, false), true);
        assert!(h.open);
        h.click_at(pos, PointerButton::Secondary);
        assert!(!h.open);
    }

    #[test]
    fn right_clicks_apart_keep_the_menu_and_escape_closes_it() {
        let mut h = Harness::new(Vec::new());
        for key in ["open", "disabled", "open"] {
            let pos = h.state.rects[key].center();
            h.click_at(pos, PointerButton::Secondary);
            assert!(h.open, "{key}");
        }
        h.key(egui::Key::Escape);
        assert!(!h.open);
    }

    #[test]
    fn the_menu_closes_when_its_window_loses_the_focus() {
        let mut h = Harness::new(Vec::new());
        h.frame(Vec::new(), false);
        assert!(!h.open);
        assert!(h.state.root.is_none());
    }

    #[test]
    fn the_width_is_steady_and_a_bar_has_eight_equal_cells() {
        let mut h = Harness::new(Vec::new());
        let width = |h: &Harness| h.state.rects["slot:top:7"].right() - h.state.rects["slot:top:0"].left();
        let first = width(&h);
        assert!(first <= WIDTH + 1.0, "unused popup room inflated the menu to {first}");
        for _ in 0..30 {
            h.frame(Vec::new(), true);
        }
        assert!((width(&h) - first).abs() < 1.0);
        for bar in [TOP, BOTTOM] {
            let cells: Vec<_> = (0..ICON_SLOTS).map(|slot| h.state.rects[&format!("slot:{bar}:{slot}")]).collect();
            assert!(cells.windows(2).all(|w| (w[0].right() - w[1].left()).abs() < 0.1));
            assert!(cells.windows(2).all(|w| (w[0].width() - w[1].width()).abs() < 0.1));
        }
    }

    #[test]
    fn an_icon_opens_its_group_with_a_click_only() {
        for (zone, slot) in [(TOP, 0), (BOTTOM, 0)] {
            let new = Entry {
                slot: Some(slot),
                ..group("new", zone, Direction::Horizontal)
            };
            let mut h = Harness::new(vec![new, action(4, "rename", &children("new"), true)]);
            let pos = h.state.rects["new"].center();
            for _ in 0..30 {
                h.frame(vec![Event::PointerMoved(pos)], true);
            }
            assert!(h.state.rect("rename").is_none(), "hover opened {zone}");
            h.click("new");
            h.frame(Vec::new(), true);
            assert!(h.state.rect("rename").is_some(), "click did not open {zone}");
            h.click("new");
            assert!(h.state.rect("rename").is_none(), "second click did not close {zone}");
            h.key(egui::Key::ArrowRight);
            h.frame(Vec::new(), true);
            assert!(h.state.rect("rename").is_some(), "keyboard did not open {zone}");
            h.click("rename");
            assert_eq!(h.commands, [4]);
        }
    }

    /// #4820: a row's sub-menu opened by hovering it closed when the pointer
    /// moved onto it.
    #[test]
    fn a_hovered_rows_group_stays_open_under_the_pointer() {
        let mut h = Harness::new(vec![
            group("new", TEXT, Direction::Horizontal),
            action(4, "rename", &children("new"), true),
        ]);
        let pos = h.state.rects["new"].center();
        for _ in 0..30 {
            h.frame(vec![Event::PointerMoved(pos)], true);
        }
        let child = h.state.rect("rename").expect("hover opens the group").center();
        for step in 1..=12 {
            let at = pos + (child - pos) * (step.min(8) as f32 / 8.0);
            h.frame(vec![Event::PointerMoved(at)], true);
        }
        h.click("rename");
        assert_eq!(h.commands, [4]);
    }
}
