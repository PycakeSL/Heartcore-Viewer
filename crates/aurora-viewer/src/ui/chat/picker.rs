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

//! What closes the emoji picker of a conversation's field: a press away from
//! it, and another conversation shown.

use super::ChatUi;

/// A press away from the emoji picker drawn as `picker` (its
/// `Area`) closes it (#4867), as it does the chat bar's (`bars/dock.rs`)
/// and the Legacy Viewer's emoji picker, an `auto_close` floater
/// (LLFloater::goneFromFront, indra/llui/llfloater.cpp, originally LGPL
/// 2.1): a mouse button going down anywhere else, a drag and a right click
/// included. On the pass it first shows, only a press after the click that opened it
/// counts. Not a left press on `buttons` (its own and the other picker's,
/// which open or close it on their click; a right press there opens the
/// button's menu, away from this picker), nor a press on a menu open over
/// it: an emoji's favourite menu, a field's right-click menu
/// (`text_menu.rs`), a submenu (`menu::is_menu_layer`). A toast, in the
/// foreground too, is not a menu. The keyboard a widget of the picker
/// holds leaves with it: a press on the world gives the keyboard up before
/// the pass (`release_world_keyboard`), and the picker's search, finding
/// it free, takes it back as it draws; kept, it would hold the world's
/// next key.
pub(super) fn pressed_away(ctx: &egui::Context, picker: &egui::Response, buttons: &[egui::Rect]) -> bool {
    let away = landed_away(ctx, picker, buttons);
    if away
        && let Some(id) = ctx.memory(|m| m.focused())
        && ctx.read_response(id).is_some_and(|r| r.layer_id == picker.layer_id)
    {
        ctx.memory_mut(|m| m.surrender_focus(id));
    }
    away
}

/// Whether this pass's input closes `picker` ([`pressed_away`]).
fn landed_away(ctx: &egui::Context, picker: &egui::Response, buttons: &[egui::Rect]) -> bool {
    let id = picker.id.with("pressed_away_pass");
    let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
    let seen = ctx.data_mut(|d| {
        let last = d.get_temp::<u64>(id);
        d.insert_temp(id, pass);
        last.is_some_and(|last| last + 1 == pass)
    });
    // each press's own position: a release in the same pass (a quick tap, a
    // slow frame) has already cleared `PointerState::press_origin`, and a
    // slow frame may hold a press in the picker and then one away
    let events: Vec<(egui::Pos2, egui::PointerButton, bool)> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::PointerButton { pos, button, pressed, .. } => Some((*pos, *button, *pressed)),
                _ => None,
            })
            .collect()
    });
    // on the pass it first shows, the click that opened it ends with the
    // first release, and a press after it (a slow frame) is a press away
    let from = if seen {
        0
    } else {
        events.iter().position(|e| !e.2).map_or(events.len(), |i| i + 1)
    };
    let mut presses = events[from..].iter().filter(|e| e.2).map(|&(pos, button, _)| (pos, button));
    presses.any(|(pos, button)| match ctx.layer_id_at(pos) {
        // a menu's area takes its popup's id (egui::Popup::show); a menu
        // opened with a bool or a submenu is known by its popup's body
        Some(layer) if layer == picker.layer_id || egui::Popup::is_id_open(ctx, layer.id) || crate::ui::menu::is_menu_layer(ctx, layer) => {
            false
        }
        _ => !(button == egui::PointerButton::Primary && buttons.iter().any(|b| b.expand(4.0).contains(pos))),
    })
}

/// The picker closes when the conversation shown changes, or the Contacts
/// tab takes its place, however it happened (a tab, a name's menu, a
/// conversation that asked for the front): a picker belongs to the field
/// it opened from. Called when the window's pass starts, and again just
/// before its pane draws, after what changes the conversation during the
/// pass (Ctrl+W, a tab). A picker open before the window's first pass
/// (`AURORA_DEMO_EMOJI_PICKER`) stays open.
pub(super) fn follow_view(st: &mut ChatUi) {
    let view = (st.selected, st.contacts);
    if st.picker_view.is_some_and(|seen| seen != view) {
        st.emoji_open = false;
    }
    st.picker_view = Some(view);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What closes a picker (#4867), on the pass of the press: a press of
    /// either button away from it, on a toast or on a card built from menu
    /// rows, a whole click in one pass, a press away after one in it in the
    /// same pass, a right press on its buttons (their menu), a press after
    /// the click that opened it in the pass it first shows, the focus going
    /// to another window of the viewer. What keeps it: any other press on
    /// the pass it first shows, a press in it, a left press on its buttons,
    /// a press on a menu open over it, kept in memory (the favourite menu) or by a
    /// bool (the field's right-click menu, drawn after the conversations as
    /// in `App::frame`, so known from the pass before).
    #[test]
    fn a_press_away_or_another_window_closes_a_picker() {
        const PICKER: egui::Pos2 = egui::pos2(100.0, 100.0);
        const TOAST: egui::Pos2 = egui::pos2(600.0, 20.0);
        const MENU: egui::Pos2 = egui::pos2(320.0, 120.0);
        const TEXT_MENU: egui::Pos2 = egui::pos2(450.0, 200.0);
        const CARD: egui::Pos2 = egui::pos2(650.0, 300.0);
        let p = crate::theme::Theme::default().palette();
        let button = egui::Rect::from_min_size(egui::pos2(100.0, 320.0), egui::vec2(24.0, 24.0));
        let menu = egui::Id::unique("favourite menu");
        let pass = |ctx: &egui::Context, events: Vec<egui::Event>, text_menu: bool| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut away = false;
            let mut output = ctx.run_ui(raw, |ui| {
                let ctx = ui.ctx();
                egui::Area::new(egui::Id::unique("toast"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(TOAST)
                    .show(ctx, |ui| ui.allocate_space(egui::vec2(100.0, 40.0)));
                let picker = egui::Area::new(egui::Id::unique("picker"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(PICKER)
                    .show(ctx, |ui| ui.allocate_space(egui::vec2(200.0, 200.0)));
                egui::Popup::new(menu, ctx.clone(), MENU, picker.response.layer_id)
                    .open_memory(None)
                    .show(|ui| ui.allocate_space(egui::vec2(80.0, 40.0)));
                // a hover card of menu rows (the top bar's graphics card)
                egui::Area::new(egui::Id::unique("card"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(CARD)
                    .show(ctx, |ui| {
                        crate::ui::menu::item(ui, &p, "", "Low");
                        crate::ui::menu::item(ui, &p, "", "High");
                    });
                away = pressed_away(ctx, &picker.response, &[button]);
                // the field's right-click menu (`text_menu.rs`), after
                let mut open = text_menu;
                if open {
                    crate::ui::menu::popup_at(ctx, egui::Id::unique("text menu"), TEXT_MENU, &mut open, &p, |ui| {
                        crate::ui::menu::item(ui, &p, "", "Copy");
                        crate::ui::menu::item(ui, &p, "", "Paste");
                    });
                }
            });
            // no renderer here: the font atlas upload is dropped on purpose
            output.textures_delta.clear();
            away
        };
        let press = |pos: egui::Pos2, button: egui::PointerButton| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ]
        };
        let primary = |pos| press(pos, egui::PointerButton::Primary);
        let away = egui::pos2(500.0, 400.0);
        // shown once, the picker and what is over it laid out, then `events`
        let after_with = |events: Vec<egui::Event>, open_menu: bool, text_menu: bool| {
            let ctx = egui::Context::default();
            if open_menu {
                egui::Popup::open_id(&ctx, menu);
            }
            assert!(!pass(&ctx, Vec::new(), text_menu), "nothing happened");
            assert!(!pass(&ctx, Vec::new(), text_menu), "nothing happened");
            pass(&ctx, events, text_menu)
        };
        let after = |events, open_menu| after_with(events, open_menu, false);
        let first = egui::Context::default();
        assert!(!pass(&first, primary(away), false), "the press that opened it");
        let release = |pos| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        };
        let mut tap = primary(button.center());
        tap.push(release(button.center()));
        assert!(!pass(&egui::Context::default(), tap, false), "the quick click that opened it");
        let mut then_away = vec![release(button.center())];
        then_away.extend(primary(away));
        assert!(
            pass(&egui::Context::default(), then_away, false),
            "a press away after the click that opened it, in its first pass"
        );
        let mut click_away = vec![release(button.center())];
        click_away.extend(primary(away));
        click_away.push(release(away));
        assert!(
            pass(&egui::Context::default(), click_away, false),
            "a click away after the click that opened it, in its first pass"
        );
        assert!(after(primary(away), false), "a press away");
        let mut click = primary(away);
        click.push(egui::Event::PointerButton {
            pos: away,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        });
        assert!(after(click, false), "a press and its release in one pass");
        assert!(after(press(away, egui::PointerButton::Secondary), false), "a right press away");
        assert!(after(primary(TOAST + egui::vec2(10.0, 10.0)), false), "a press on a toast");
        assert!(
            after(primary(CARD + egui::vec2(10.0, 8.0)), false),
            "a press on a card of menu rows"
        );
        let mut in_then_away = primary(PICKER + egui::vec2(10.0, 10.0));
        in_then_away.extend(primary(away));
        assert!(after(in_then_away, false), "a press in it, then one away, in one pass");
        assert!(!after(primary(PICKER + egui::vec2(10.0, 10.0)), false), "a press in the picker");
        assert!(!after(primary(button.center()), false), "a press on its button");
        assert!(
            after(press(button.center(), egui::PointerButton::Secondary), false),
            "a right press on its button: the button's menu, not this picker's"
        );
        assert!(!after(primary(MENU + egui::vec2(10.0, 10.0)), true), "a press on its menu");
        assert!(after(primary(MENU + egui::vec2(10.0, 10.0)), false), "where the menu was, closed");
        let on_text_menu = primary(TEXT_MENU + egui::vec2(10.0, 8.0));
        assert!(!after_with(on_text_menu.clone(), false, true), "a press on the field's menu");
        assert!(after(on_text_menu, false), "where the field's menu was, closed");
    }
}
