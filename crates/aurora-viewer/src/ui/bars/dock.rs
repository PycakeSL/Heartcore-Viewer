// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsnearbychatcontrol.cpp, newview/fsnearbychatcontrol.h
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, Zi Ree @ Second Life
//     originally LGPL 2.1 only
//   newview/llfloaterimnearbychat.cpp, newview/llfloaterimnearbychat.h,
//   llui/lltoolbar.cpp, llui/lltoolbar.h, newview/lltoolbarview.cpp,
//   newview/lltoolbarview.h, newview/llviewerwindow.cpp,
//   newview/llviewerwindow.h
//     Copyright (C) 2010-2011, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Aurora's bottom bar: the local chat in a glass island on the left and the
//! toolbar's buttons in a centred glass dock (variant A of the bars mockup
//! the human validated), instead of Firestorm's full-width bar. The chat
//! island keeps the chat bar's behaviour (`chat::bar_input`, after
//! LLFloaterIMNearbyChat) with its width handle on its right edge; the dock
//! keeps the toolbar's commands, drags, menus and Speak panel
//! (`bars::toolbar_row`, after LLToolBar), in fixed buttons. Both sample the
//! windows' blur like the top islands (`islands::area`): no extra GPU pass.

use super::islands::{GAP, MARGIN, PAD, area, slot_face, slot_ink};
use super::{BarAction, ButtonLook, DOCK_MIC_W, MicButton, Row, paint_icon, toolbar_row};
use crate::theme::Palette;
use crate::ui::Panels;
use crate::ui::icons::Icons;
use egui::{Id, Pos2, Rect, RichText, Sense, Vec2};

/// Room between an island's edge and its buttons, above and below.
const V_PAD: f32 = 4.0;
/// Icons of the dock's buttons (smaller in the reduced buttons).
const BUTTON_ICON: f32 = 18.0;
/// The reduced buttons, when the others do not fit in the screen's width.
const MIN_BUTTON: f32 = 24.0;
/// Room between the chat island and the dock, at the least.
const AFTER_CHAT: f32 = 12.0;
/// Narrowest chat island.
const MIN_CHAT: f32 = 200.0;
/// Room in the chat field before the text and after the emoji.
const FIELD_PAD: f32 = 9.0;
const EMOJI_ICON: f32 = 15.0;

/// The dock's buttons, smaller on a narrow screen.
fn button_size(screen: Rect) -> f32 {
    if narrow(screen) { 32.0 } else { 34.0 }
}

/// A screen under 1408 px wide (the mockup's 1280) takes the narrower
/// chat island and buttons.
fn narrow(screen: Rect) -> bool {
    screen.width() < 1408.0
}

/// The chat island's width when the user has not dragged it (0 saved).
fn default_chat_width(screen: Rect) -> f32 {
    if narrow(screen) { 300.0 } else { 380.0 }
}

/// Where the bottom islands stand on `screen`: the chat island, the dock,
/// the size of the dock's buttons (their height; square with their icon
/// alone, the Speak button `DOCK_MIC_W` wide), each button's width, and the
/// resting height of both islands, the buttons' and their margins. Paragraph
/// entry temporarily raises the chat island while the toolbar stays in place.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    pub chat: Rect,
    pub dock: Rect,
    pub button: f32,
    pub height: f32,
    pub widths: Vec<f32>,
}

impl Geometry {
    /// What the windows keep free above the bottom islands: the islands
    /// and the usual 8 px gap (`islands::work_area`).
    pub fn reserved(&self) -> f32 {
        MARGIN + self.chat.height().max(self.height) + MARGIN
    }
}

/// The width of a row of buttons `widths` wide; an empty dock keeps one
/// slot, where a button can be dropped.
fn row_width(widths: &[f32], button: f32) -> f32 {
    if widths.is_empty() {
        return PAD * 2.0 + button;
    }
    PAD * 2.0 + widths.iter().sum::<f32>() + GAP * (widths.len() - 1) as f32
}

/// The bottom islands' layout: the chat island on the left, `chat_width`
/// wide (its default when 0), and the dock centred on the screen but at
/// least `AFTER_CHAT` after the chat island, `buttons` square but the Speak
/// button at `mic`. When they do not fit, they all take the reduced size
/// (`MIN_BUTTON`), and a chat island that would still push the dock out
/// shrinks. Both islands are as high as the buttons and their margins.
pub fn geometry(screen: Rect, chat_width: f32, buttons: usize, mic: Option<usize>) -> Geometry {
    let bottom = screen.bottom() - MARGIN;
    let left = screen.left() + MARGIN;
    let right = screen.right() - MARGIN;
    let row = |button: f32| -> Vec<f32> { (0..buttons).map(|at| if mic == Some(at) { DOCK_MIC_W } else { button }).collect() };
    let wanted = if chat_width > 0.0 { chat_width } else { default_chat_width(screen) };
    let max_chat = (right - left - AFTER_CHAT - row_width(&row(MIN_BUTTON), MIN_BUTTON)).max(MIN_CHAT);
    let chat_right = left + wanted.clamp(MIN_CHAT, max_chat);
    let start = chat_right + AFTER_CHAT;
    let mut button = button_size(screen);
    let mut widths = row(button);
    if row_width(&widths, button) > right - start {
        button = MIN_BUTTON;
        widths = row(button);
    }
    let width = row_width(&widths, button);
    let height = button + V_PAD * 2.0;
    // centred on the screen, as the mockup's dock
    let x = (left + ((right - left - width) / 2.0).round()).max(start);
    Geometry {
        chat: Rect::from_min_max(Pos2::new(left, bottom - height), Pos2::new(chat_right, bottom)),
        dock: Rect::from_min_max(Pos2::new(x, bottom - height), Pos2::new(x + width, bottom)),
        button,
        height,
        widths,
    }
}

fn chat_place_id() -> Id {
    Id::unique("toolbar_chat_place")
}

/// Where the chat island was drawn in this frame, on the screen, its raised
/// part included, for the nearby chat lines over it
/// (`ui::chat::LinesPlace`): none while the interface is hidden.
pub fn chat_place(ctx: &egui::Context) -> Option<Rect> {
    let frame = ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT);
    ctx.data(|data| data.get_temp::<(Rect, u64)>(chat_place_id()))
        .filter(|(_, drawn)| *drawn == frame)
        .map(|(rect, _)| rect)
}

/// The bottom islands. Returns what the chat field sent, the dock's
/// action, the top of what the islands keep (`Geometry::reserved` above the screen's
/// bottom: the windows' work area and the chat lines stop there) and
/// whether the chat island's width was set (to save).
#[allow(clippy::too_many_arguments)]
pub fn bottom(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    layout: &crate::ui::skin::Layout,
    toolbar: &mut crate::ui::toolbar::ToolbarUi,
    toolbar_settings: &crate::ui::toolbar::ToolbarSettings,
    panels: &mut Panels,
    chat: &mut crate::ui::chat::ChatUi,
    gestures: &crate::gestures::Manager,
    emoji: Option<&mut crate::ui::emoji::Emoji>,
    row: &Row,
    chat_width: &mut f32,
    mic: &mut MicButton,
) -> (Option<crate::ui::chat::OutgoingChat>, BarAction, f32, bool) {
    let ctx = ui.ctx().clone();
    let screen = ui.max_rect();
    let buttons = toolbar_settings.buttons(layout);
    let mic_at = buttons.iter().position(|button| button.command == "speak");
    let mut geo = geometry(screen, *chat_width, buttons.len(), mic_at);
    // the chat island alone rises for a paragraph, the dock keeps its height
    let slot = geo.button - 4.0;
    let editor = crate::ui::chat::input::height(&ctx, crate::ui::chat::bar_input_id(), slot);
    geo.chat.min.y -= editor - slot;
    let place = crate::ui::bar_scale::to_screen(&ctx, geo.chat);
    let frame = ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT);
    ctx.data_mut(|data| data.insert_temp(chat_place_id(), (place, frame)));

    let mut action = BarAction::None;
    let mut committed = false;
    // The island's button goes away when the toolbar holds Conversations
    // (#2993).
    let docked = toolbar_settings.placed("conversations", layout);
    let out = area(&ctx, p, "chat", geo.chat, |ui| {
        chat_island(
            ui,
            p,
            icons,
            panels,
            chat,
            gestures,
            emoji,
            row,
            &geo,
            !docked,
            chat_width,
            &mut committed,
        )
    });
    let top = screen.bottom() - geo.reserved();

    // An empty toolbar only exposes its drop zone during a toolbar drag
    // (LLToolBarView::draw), and while the window of its buttons is open.
    if buttons.is_empty() && !toolbar.open && (row.locked || !crate::ui::toolbar::ToolbarUi::dragging(&ctx)) {
        return (out, action, top, committed);
    }
    area(&ctx, p, "dock", geo.dock, |ui| {
        // the dock's background keeps its clicks from the world
        ui.interact(geo.dock, Id::unique("toolbar_background"), Sense::click());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(geo.dock.shrink2(Vec2::new(PAD, V_PAD)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = GAP;
        let look = ButtonLook {
            size: Vec2::splat(geo.button),
            icon: BUTTON_ICON.min(geo.button - 6.0),
            editing: toolbar.open,
        };
        let rects = toolbar_row(
            &mut child,
            p,
            icons,
            toolbar_settings,
            buttons,
            &geo.widths,
            look,
            toolbar,
            panels,
            mic,
            row,
            &mut action,
        );
        #[cfg(test)]
        if let Some(speak) = mic_at.and_then(|at| rects.get(at)) {
            ctx.data_mut(|d| d.insert_temp(Id::unique("dock_speak_rect"), *speak));
        }
        toolbar.drop_zone(ui, p, geo.dock, &rects, row.locked);
    });
    (out, action, top, committed)
}

/// The chat island: the field with "Nearby chat" as its placeholder and the
/// emoji picker at its end, the button of the local chat and the
/// conversations (`with_button`: else the field takes its room), and the
/// width handle on the island's right edge (double click: the default).
#[allow(clippy::too_many_arguments)]
fn chat_island(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    panels: &mut Panels,
    chat: &mut crate::ui::chat::ChatUi,
    gestures: &crate::gestures::Manager,
    mut emoji: Option<&mut crate::ui::emoji::Emoji>,
    row: &Row,
    geo: &Geometry,
    with_button: bool,
    chat_width: &mut f32,
    committed: &mut bool,
) -> Option<crate::ui::chat::OutgoingChat> {
    let island = geo.chat;
    // the field and the button, centred in the islands' common height
    let slot = geo.button - 4.0;
    let inset = (geo.height - slot) / 2.0;
    let bottom = island.bottom();
    let top = bottom - inset - slot;
    let button = Rect::from_min_size(Pos2::new(island.right() - PAD - slot, top), Vec2::splat(slot));
    let field_right = if with_button { button.left() - GAP } else { island.right() - PAD };
    let field = Rect::from_min_max(
        Pos2::new(island.left() + PAD, island.top() + inset),
        Pos2::new(field_right, bottom - inset),
    );
    let radius = ui.visuals().window_corner_radius;
    ui.painter().rect_filled(field, radius, p.field);

    // the emoji, at the field's end
    let smile = Rect::from_center_size(
        Pos2::new(field.right() - FIELD_PAD - EMOJI_ICON / 2.0, top + slot / 2.0),
        Vec2::splat(EMOJI_ICON),
    );
    let smile_resp = ui.interact(smile.expand(4.0), Id::unique("chat_island_emoji"), Sense::click());
    let on_smile = smile_resp.contains_pointer();
    let hot = smile_resp.hovered() || chat.bar_emoji_open;
    paint_icon(ui, icons, "mood-smile-filled", smile, EMOJI_ICON, slot_ink(p, hot, true));
    let smile_resp = smile_resp.on_hover_text(aurora_i18n::tr!("ui-chat-emoji"));
    if smile_resp.clicked() {
        chat.bar_emoji_open = !chat.bar_emoji_open;
    }
    if super::demo::get().open == Some(super::demo::Open::Emoji) && ui.ctx().cumulative_frame_nr_for(egui::ViewportId::ROOT) == 300 {
        chat.bar_emoji_open = true;
    }

    let text = Rect::from_min_max(
        Pos2::new(field.left() + FIELD_PAD, field.top()),
        Pos2::new(smile.left() - 6.0, field.bottom()),
    );
    // what is typed at the chat's text size (Preferences › Chat), the
    // placeholder at the interface's like the bar around it
    let size = crate::ui::fonts::chat_size(ui.ctx(), 12.5);
    let hint = RichText::new(aurora_i18n::tr!("common-nearby-chat")).size(12.5);
    let centre = crate::ui::widgets::field_text_margin(ui.ctx(), &egui::FontId::proportional(size));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    // egui paints a placeholder in the weak text colour, whatever its own
    child.visuals_mut().weak_text_color = Some(p.muted_dim);
    let out = crate::ui::chat::bar_input(&mut child, p, chat, gestures, emoji.as_deref_mut(), text.width(), |edit| {
        edit.frame(egui::Frame::NONE.inner_margin(centre))
            .font(egui::FontId::proportional(size))
            .text_color(p.ink)
            .hint_text(hint)
            .desired_width(text.width())
            .align(egui::Align2::LEFT_CENTER)
    });
    if chat.bar_emoji_open {
        emoji_picker(ui, p, icons, chat, emoji, on_smile, island);
    }

    if with_button {
        conversations_button(ui, p, icons, panels, chat, row, button);
    }

    // the width handle, along the island's right edge
    let handle = Rect::from_min_max(
        Pos2::new(island.right() - 4.0, island.top() + 6.0),
        Pos2::new(island.right() + 2.0, island.bottom() - 6.0),
    );
    let h = ui.interact(handle, Id::unique("chat_island_width"), Sense::click_and_drag());
    if h.hovered() || h.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if h.dragged() {
        // the geometry bounds it on the next frame, against the dock
        *chat_width = (island.width() + h.drag_delta().x).max(MIN_CHAT);
    }
    if h.drag_stopped() {
        *committed = true;
    }
    if h.double_clicked() {
        *chat_width = 0.0;
        *committed = true;
    }
    out
}

/// The emoji picker of the chat field (the one of the Conversations
/// window), its bottom right corner at `corner`, above the island; a pick
/// goes at the end of the field, Shift keeps the picker open, a click away
/// from it and from its button (`on_button`: the pointer is on it) closes
/// it.
fn emoji_picker(
    ui: &egui::Ui,
    p: &Palette,
    icons: &Icons,
    chat: &mut crate::ui::chat::ChatUi,
    emoji: Option<&mut crate::ui::emoji::Emoji>,
    on_button: bool,
    island: Rect,
) {
    let Some(emoji) = emoji else {
        chat.bar_emoji_open = false;
        return;
    };
    let mut close = false;
    let mut escape = false;
    let mut starred = false;
    crate::ui::bar_scale::mark_local(
        ui.ctx(),
        egui::LayerId::new(egui::Order::Foreground, Id::unique("chat_island_emoji_picker")),
    );
    let shown = egui::Area::new(Id::unique("chat_island_emoji_picker"))
        .constrain_to(crate::ui::bar_scale::screen(ui.ctx()))
        .fade_in(false)
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(island.right_top() - egui::vec2(0.0, 6.0))
        .show(ui.ctx(), |ui| {
            crate::ui::widgets::overlay(ui, p, egui::Margin::same(6), |ui| {
                ui.set_width(300.0);
                let picked = emoji.picker(ui, p, icons, chat.favorite_emojis.list());
                if let Some(c) = picked.favorite {
                    chat.favorite_emojis.toggle(c);
                    starred = true;
                }
                if let Some(c) = picked.chosen {
                    chat.input.push(c);
                    close = !ui.input(|i| i.modifiers.shift);
                }
                escape = picked.escape;
            });
        });
    // the emoji's menu can hang outside the picker: its click stays in it
    let away = shown.response.clicked_elsewhere() && !starred && !on_button;
    if escape {
        // the field gets the keyboard back, its caret where it was
        chat.bar_emoji_open = false;
        ui.ctx().memory_mut(|m| m.request_focus(crate::ui::chat::bar_input_id()));
    } else if close || away {
        chat.bar_emoji_open = false;
        chat.focus_request = true;
    }
}

/// The button of the chat island: the local chat and the conversations
/// (the human's choice: the Conversations button leaves the default dock).
/// It carries the one violet unread counter while the conversations are
/// closed or minimized, as Firestorm flashes its Conversations button
/// (LLIMMgr, flashCommand). A click shows the newest unread conversation,
/// else the local chat; on that conversation already, it closes the window.
/// With the nearby chat in its own window and nothing unread, it shows and
/// hides that window alone (#910).
fn conversations_button(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    panels: &mut Panels,
    chat: &mut crate::ui::chat::ChatUi,
    row: &Row,
    button: Rect,
) {
    let minimized = crate::ui::widgets::floater_minimized(ui.ctx(), "conversations");
    let target = row.latest_unread.filter(|_| row.unread > 0);
    let apart = chat.nearby_apart() && target.is_none();
    let shown = if apart {
        chat.nearby_window_shown(ui.ctx())
    } else {
        panels.chat && !minimized
    };
    let on_target = shown
        && match target {
            Some(id) => chat.selected == Some(id),
            None => chat.selected.is_none() && !chat.contacts,
        };
    let resp = ui.interact(button, Id::unique("chat_island_open"), Sense::click());
    slot_face(ui, p, button, resp.hovered(), shown);
    // its flash while what it opens is put away (`ButtonFlash`), the
    // minimized bar's own mark
    if row.flash > 0.0 && !shown {
        crate::ui::widgets::attention_mark(ui.painter(), p, button, ui.visuals().window_corner_radius, row.flash);
    }
    // its right click: nearby chat left out of the flash
    let flash_nearby = chat.flash_nearby;
    crate::ui::menu::context_menu(&resp, p, |ui| {
        if let Some(choice) = crate::ui::chat::button_menu(ui, p, flash_nearby, chat.has_open_ims) {
            chat.button_menu = Some(choice);
        }
    });
    if chat.button_menu == Some(crate::ui::chat::ButtonMenu::Open) {
        chat.button_menu = None;
        open_conversations(ui.ctx(), panels, chat, target);
    }
    paint_icon(
        ui,
        icons,
        "message-filled",
        button,
        super::islands::ICON,
        slot_ink(p, resp.hovered() || shown, true),
    );
    let badge = row.unread > 0 && !shown;
    if badge {
        // as on the dock's buttons: 3 px in from the right edge, 1 px above
        let slot = Rect::from_min_max(
            Pos2::new(button.left(), button.top() - 1.0),
            Pos2::new(button.right() - 5.0, button.bottom()),
        );
        super::islands::count(ui, p, slot, row.unread, 1.0, false);
    }
    let name = if apart {
        aurora_i18n::tr!("common-nearby-chat")
    } else {
        aurora_i18n::tr!("ui-bars-nearby-chat-and-conversations")
    };
    let tip = if row.unread > 0 {
        aurora_i18n::tr!("ui-bars-unread", value0 = name.to_string(), unread = row.unread.to_string()).to_string()
    } else {
        name.to_string()
    };
    if resp.on_hover_text(tip).clicked() {
        if apart {
            chat.toggle_nearby_window(ui.ctx());
        } else if on_target {
            crate::ui::widgets::toggle_floater(ui.ctx(), "conversations", &mut panels.chat);
        } else {
            open_conversations(ui.ctx(), panels, chat, target);
        }
    }
}

/// The Conversations window on `target` (the newest unread conversation),
/// else on the local chat.
fn open_conversations(ctx: &egui::Context, panels: &mut Panels, chat: &mut crate::ui::chat::ChatUi, target: Option<uuid::Uuid>) {
    match target {
        Some(id) => chat.open(id),
        None => {
            chat.selected = None;
            chat.contacts = false;
        }
    }
    crate::ui::widgets::open_floater(ctx, "conversations", &mut panels.chat);
}

/// The skin's toolbar without the Conversations button, for the dock: the
/// chat island's button opens the conversations and counts their unread
/// lines. Only the default dock leaves it out: a saved dock that holds it
/// keeps it, and the toolbar's catalogue still offers it. Kept from one
/// frame to the next, built again when the skin's toolbar changes.
#[derive(Default)]
pub struct DockLayout {
    source: Vec<crate::ui::skin::ToolButton>,
    layout: Option<crate::ui::skin::Layout>,
}

impl DockLayout {
    pub fn of<'a>(&'a mut self, skin: &'a crate::ui::skin::Layout) -> &'a crate::ui::skin::Layout {
        if self.layout.is_none() || self.source != skin.toolbar {
            self.source.clone_from(&skin.toolbar);
            let mut layout = skin.clone();
            layout.toolbar.retain(|b| b.command != "conversations");
            self.layout = Some(layout);
        }
        self.layout.get_or_insert_with(|| skin.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(w: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(w, w * 9.0 / 16.0))
    }

    /// The mockup's dock: 17 buttons (Speak among them) centred on the
    /// screen, 34 px buttons (32 at 1280), the chat island 380 px (300).
    #[test]
    fn the_dock_is_centred_after_the_chat_island() {
        for (w, chat_w, button) in [(1280.0, 300.0, 32.0), (1536.0, 380.0, 34.0), (1920.0, 380.0, 34.0)] {
            let s = screen(w);
            let g = geometry(s, 0.0, 17, Some(0));
            assert_eq!(g.chat.width(), chat_w);
            assert_eq!(g.button, button);
            assert_eq!(g.chat.left(), MARGIN);
            assert_eq!(g.chat.bottom(), s.bottom() - MARGIN);
            assert_eq!(g.dock.bottom(), s.bottom() - MARGIN);
            assert_eq!(g.dock.height(), button + V_PAD * 2.0);
            assert_eq!(g.chat.height(), g.dock.height());
            assert!((g.dock.center().x - s.center().x).abs() <= 1.0, "{w}: dock {:?}", g.dock);
            assert!(g.dock.left() >= g.chat.right() + AFTER_CHAT);
            assert_eq!(g.dock.width(), PAD * 2.0 + 16.0 * button + DOCK_MIC_W + GAP * 16.0);
        }
    }

    /// A wide chat island pushes the dock right; the dock never leaves the
    /// screen: its buttons narrow, then the chat island gives way.
    #[test]
    fn the_dock_stays_on_screen() {
        let s = screen(1280.0);
        let g = geometry(s, 700.0, 17, Some(0));
        assert_eq!(g.chat.width(), 700.0);
        assert_eq!(g.dock.left(), g.chat.right() + AFTER_CHAT);
        assert!(g.dock.right() <= s.right() - MARGIN);
        assert_eq!(g.button, MIN_BUTTON);
        let g = geometry(s, 2000.0, 30, Some(0));
        assert!(g.dock.right() <= s.right() - MARGIN + 0.5, "{:?}", g);
        assert!(g.chat.width() >= MIN_CHAT);
        // an empty dock keeps a slot to drop a button on
        let g = geometry(s, 0.0, 0, None);
        assert_eq!(g.dock.width(), PAD * 2.0 + g.button);
    }

    /// The chat island and the dock share their top and their bottom (the
    /// human's rule), at the three widths, with the full or the reduced
    /// buttons and a widened chat island; Speak stays within them.
    #[test]
    fn the_chat_island_and_the_dock_share_their_top_and_bottom() {
        for w in [1280.0, 1536.0, 1920.0] {
            for (chat, buttons) in [(0.0, 18), (700.0, 18), (0.0, 30), (900.0, 24)] {
                let g = geometry(screen(w), chat, buttons, Some(0));
                let case = format!("{w} chat {chat} buttons {buttons}: {g:?}");
                assert!((g.chat.top() - g.dock.top()).abs() <= 0.5, "{case}");
                assert!((g.chat.bottom() - g.dock.bottom()).abs() <= 0.5, "{case}");
                assert!([32.0, 34.0, MIN_BUTTON].contains(&g.button), "{case}");
                assert_eq!(g.height, g.button + V_PAD * 2.0, "{case}");
            }
        }
        // the frame's Speak button, within the dock's buttons' row
        let mut bench = Bench::shown();
        bench.frame(vec![]);
        let speak = bench
            .ctx
            .data(|d| d.get_temp::<Rect>(Id::unique("dock_speak_rect")))
            .expect("the dock's Speak button");
        let layout = crate::ui::skin::Layout::default();
        let docked = super::DockLayout::default().of(&layout).toolbar.len();
        let g = geometry(screen(1536.0), 0.0, docked, Some(0));
        assert!(
            speak.top() >= g.dock.top() + V_PAD - 0.5 && speak.bottom() <= g.dock.bottom() - V_PAD + 0.5,
            "{speak:?} {g:?}"
        );
        assert_eq!(speak.height(), g.button);
    }

    #[test]
    fn paragraph_chat_grows_upwards_and_keeps_toolbar_on_its_baseline() {
        let mut bench = Bench::shown();
        // Area sizing precedes the editor's first height measurement, which
        // its parent applies on the next frame. Capture a settled baseline.
        for _ in 0..20 {
            bench.frame(vec![]);
        }
        let field = crate::ui::chat::bar_input_id();
        let before = bench.ctx.read_response(field).unwrap().interact_rect;
        let background = |bench: &Bench| {
            let center = bench.ctx.read_response(field).unwrap().interact_rect.center();
            let fill = crate::theme::Theme::default().palette().field;
            bench
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.fill == fill && r.rect.contains(center) => Some(r.rect),
                    _ => None,
                })
                .expect("the chat field's background")
        };
        let anchored = background(&bench);
        let speak = || Id::unique("dock_speak_rect");
        let toolbar = bench.ctx.data(|d| d.get_temp::<Rect>(speak())).unwrap();
        bench.chat.input = "one 🙂\ntwo\nthree\nfour\nfive\nsix".into();
        // Measure after the scrollbar's appearance animation settles.
        for _ in 0..20 {
            bench.frame(vec![]);
        }
        let expanded = bench.ctx.read_response(field).unwrap().interact_rect;
        assert!(expanded.top() < before.top() - 10.0, "{before:?} -> {expanded:?}");
        // The short editor is vertically centred inside the field. Compare
        // its background's anchor, rather than the text's interaction rect.
        assert!((background(&bench).bottom() - anchored.bottom()).abs() < 0.5);
        assert!(expanded.height() <= 100.0);
        assert_eq!(bench.ctx.data(|d| d.get_temp::<Rect>(speak())).unwrap(), toolbar);
        for _ in 0..30 {
            bench.frame(vec![]);
        }
        assert_eq!(bench.ctx.read_response(field).unwrap().interact_rect, expanded);
        bench.chat.input.clear();
        // Let the scrollbar's disappearance animation settle as well.
        for _ in 0..20 {
            bench.frame(vec![]);
        }
        assert_eq!(bench.ctx.read_response(field).unwrap().interact_rect, before);
    }

    /// One viewer frame of the bottom islands on a 1536 × 864 screen.
    struct Bench {
        ctx: egui::Context,
        panels: Panels,
        chat: crate::ui::chat::ChatUi,
        width: f32,
        toolbar: crate::ui::toolbar::ToolbarUi,
        unread: usize,
        latest: Option<uuid::Uuid>,
        /// The Conversations button's flash given to the frame.
        flash: f32,
        /// What the last frame painted.
        shapes: Vec<egui::epaint::ClippedShape>,
        /// A saved dock (None: the skin's, through DockLayout like the app).
        buttons: Option<Vec<crate::ui::skin::ToolButton>>,
    }

    impl Bench {
        fn new() -> Self {
            let ctx = egui::Context::default();
            crate::theme::Theme::default().apply(&ctx, 1.0);
            Bench {
                ctx,
                panels: Panels::from_settings(&crate::settings::Settings::default()),
                chat: Default::default(),
                width: 0.0,
                toolbar: Default::default(),
                unread: 0,
                latest: None,
                flash: 0.0,
                shapes: Vec::new(),
                buttons: None,
            }
        }

        /// The islands are egui areas: shown from their second frame on.
        fn shown() -> Self {
            let mut bench = Self::new();
            bench.frame(vec![]);
            bench.frame(vec![]);
            bench
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> (Option<crate::ui::chat::OutgoingChat>, f32, bool) {
            let p = crate::theme::Theme::default().palette();
            let skin = crate::ui::skin::Layout::default();
            // Same as app.rs: the default dock leaves Conversations to the
            // island.
            let layout = DockLayout::default().of(&skin).clone();
            let settings = crate::ui::toolbar::ToolbarSettings {
                buttons: self.buttons.clone(),
                ..Default::default()
            };
            let view = super::super::favorites::View::default();
            let row = Row {
                unread: self.unread,
                latest_unread: self.latest,
                flash: self.flash,
                flying: false,
                seated: false,
                mouselook: false,
                ao_active: false,
                locked: false,
                favorites: &view,
            };
            let mut result = (None, 0.0, false);
            let mut output = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen(1536.0)),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (out, _, top, set) = bottom(
                        ui,
                        &p,
                        &Icons::default(),
                        &layout,
                        &mut self.toolbar,
                        &settings,
                        &mut self.panels,
                        &mut self.chat,
                        &crate::gestures::Manager::default(),
                        None,
                        &row,
                        &mut self.width,
                        &mut MicButton::default(),
                    );
                    result = (out, top, set);
                },
            );
            output.textures_delta.clear();
            self.shapes = output.shapes;
            result
        }

        /// Where the text `label` was painted in the last frame.
        fn text_rect(&self, label: &str) -> Option<Rect> {
            fn find(shape: &egui::epaint::Shape, label: &str) -> Option<Rect> {
                match shape {
                    egui::epaint::Shape::Text(t) if t.galley.text() == label => Some(Rect::from_min_size(t.pos, t.galley.size())),
                    egui::epaint::Shape::Vec(v) => v.iter().find_map(|s| find(s, label)),
                    _ => None,
                }
            }
            self.shapes.iter().find_map(|s| find(&s.shape, label))
        }

        /// A click of `button` at `pos`, then a frame for what it opened.
        fn click(&mut self, pos: Pos2, button: egui::PointerButton) {
            let press = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(vec![egui::Event::PointerMoved(pos), press(true)]);
            self.frame(vec![press(false)]);
            self.frame(vec![]);
            self.frame(vec![]);
        }
    }

    /// The chat island's Conversations button wears the minimized bar's
    /// mark while it flashes. Its right click opens the window, or leaves
    /// nearby chat out of the flash (the app keeps the choice).
    #[test]
    fn the_conversations_button_menu_opens_the_window_and_leaves_nearby_chat_out() {
        let mut bench = Bench::shown();
        // the window closed: what the button opens is put away
        bench.panels.chat = false;
        bench.flash = 0.3;
        bench.frame(vec![]);
        let button = bench.ctx.read_response(Id::unique("chat_island_open")).expect("the button").rect;
        let stroke = bench.shapes.iter().any(|s| {
            matches!(&s.shape, egui::epaint::Shape::Rect(r) if r.rect.intersects(button) && (r.stroke.width - (1.5 + 4.0 * 0.3)).abs() < 1e-3)
        });
        assert!(stroke, "the flash's outline, as on the minimized bar");
        bench.flash = 0.0;
        bench.chat.flash_nearby = true;
        bench.click(button.center(), egui::PointerButton::Secondary);
        let off = bench
            .text_rect(aurora_i18n::tr!("ui-bars-conversations-no-nearby-flash"))
            .expect("the nearby chat row");
        bench.click(off.center(), egui::PointerButton::Primary);
        assert_eq!(bench.chat.button_menu.take(), Some(crate::ui::chat::ButtonMenu::NearbyFlash(false)));
        assert!(!bench.panels.chat);
        bench.chat.has_open_ims = true;
        bench.click(button.center(), egui::PointerButton::Secondary);
        let close_all = bench
            .text_rect(aurora_i18n::tr!("ui-chat-close-all-ims"))
            .expect("the close all row");
        bench.click(close_all.center(), egui::PointerButton::Primary);
        assert_eq!(bench.chat.button_menu.take(), Some(crate::ui::chat::ButtonMenu::CloseAll));
        assert!(!bench.panels.chat, "closing IMs does not open their window");
        bench.click(button.center(), egui::PointerButton::Secondary);
        let open = bench
            .text_rect(aurora_i18n::tr!("ui-bars-conversations-open"))
            .expect("the open row");
        bench.click(open.center(), egui::PointerButton::Primary);
        assert!(bench.panels.chat, "the window opened");
        assert_eq!(bench.chat.button_menu, None, "handled by the button");
    }

    fn key(key: egui::Key, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        }
    }

    /// The island's field is the chat bar's: Enter says, the Shout key set
    /// (Ctrl+Enter here) shouts,
    /// `/5` picks the channel, and the islands keep the 56 px of the dock.
    #[test]
    fn the_chat_island_says_and_shouts_like_the_chat_bar() {
        let mut bench = Bench::shown();
        bench.chat.focus_request = true;
        let (_, top, _) = bench.frame(vec![]);
        assert_eq!(top, 864.0 - geometry(screen(1536.0), 0.0, 17, Some(0)).reserved());
        bench.frame(vec![egui::Event::Text("hello".into())]);
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        let out = out.expect("said");
        assert_eq!((out.message.as_str(), out.channel), ("hello", 0));
        assert_eq!(out.chat_type, aurora_net::ChatType::Normal);
        assert!(bench.chat.input.is_empty());
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![egui::Event::Text("/5 loud".into())]);
        crate::ui::chat::shortcuts::publish(&bench.ctx, &crate::ui::chat::shortcuts::ctrl_enter_shout());
        let (out, _, _) = bench.frame(vec![
            egui::Event::ModifiersChanged(egui::Modifiers::CTRL),
            key(egui::Key::Enter, true, egui::Modifiers::CTRL),
        ]);
        let out = out.expect("shouted");
        assert_eq!((out.message.as_str(), out.channel), ("loud", 5));
        assert_eq!(out.chat_type, aurora_net::ChatType::Shout);
    }

    /// The Enter that starts the chat (the viewer's shortcut, in the same
    /// frame as its request) gives the field the keyboard: it is not taken
    /// as Enter on an empty bar, which hands the keyboard back to the world.
    #[test]
    fn the_enter_that_starts_the_chat_keeps_the_keyboard() {
        let mut bench = Bench::shown();
        bench.frame(vec![]);
        bench.chat.focus_request = true;
        bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus);
        bench.frame(vec![egui::Event::Text("hi".into())]);
        assert_eq!(bench.chat.input, "hi");
        // Enter on the empty bar still returns to the world
        bench.chat.input.clear();
        bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        bench.frame(vec![]);
        assert!(!bench.chat.has_focus);
    }

    #[test]
    fn gesture_chat_focuses_the_bar_and_preserves_its_draft() {
        let slash = winit::keyboard::Key::Character("/".into());
        let code = winit::keyboard::KeyCode::NumpadDivide;
        let mods = crate::keybinds::Mods::default();
        for draft in ["", "a draft with é", "/5 pending", " "] {
            let mut bench = Bench::shown();
            bench.chat.input = draft.into();
            crate::ui::chat::cursor_to_end(&bench.ctx, crate::ui::chat::bar_input_id(), draft);
            let im = uuid::Uuid::from_u128(100);
            bench.chat.selected = Some(im);
            *bench.chat.draft_mut(Some(im)) = "an IM draft".into();
            *bench.chat.draft_mut(None) = "the nearby conversation draft".into();
            assert!(bench.chat.gesture_key(&bench.ctx, &slash, code, true, mods));
            assert!(!bench.chat.focus_request);
            bench.frame(vec![
                key(egui::Key::Slash, true, egui::Modifiers::NONE),
                egui::Event::Text("/".into()),
            ]);
            assert_eq!(bench.chat.input, draft);
            assert!(bench.chat.gesture_key(&bench.ctx, &slash, code, false, mods));
            // The native action runs on release; the press's text already
            // passed through egui without the bar owning the keyboard.
            bench.frame(vec![key(egui::Key::Slash, false, egui::Modifiers::NONE)]);
            bench.frame(vec![]);
            assert!(bench.chat.has_focus);
            let expected = if draft.is_empty() { "/" } else { draft };
            assert_eq!(bench.chat.input, expected);
            assert_eq!(bench.chat.selected, Some(im));
            assert_eq!(bench.chat.draft_mut(Some(im)), "an IM draft");
            assert_eq!(bench.chat.draft_mut(None), "the nearby conversation draft");
            // With the caret at the end, a channel command remains ready.
            bench.frame(vec![egui::Event::Text("hello".into())]);
            assert_eq!(bench.chat.input, format!("{expected}hello"));
            let (sent, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
            let sent = sent.expect("the command is ready to send");
            if draft == "/5 pending" {
                assert_eq!((sent.channel, sent.message.as_str()), (5, "pendinghello"));
            } else {
                assert_eq!(sent.channel, 0);
                assert_eq!(sent.message, format!("{expected}hello").trim());
            }
            bench.frame(vec![]);
            bench.chat.input = "réserve".into();
            crate::ui::chat::cursor_to_end(&bench.ctx, crate::ui::chat::bar_input_id(), "r");
            assert!(bench.chat.gesture_key(&bench.ctx, &slash, code, true, mods));
            assert!(bench.chat.gesture_key(&bench.ctx, &slash, code, false, mods));
            bench.frame(vec![]);
            bench.frame(vec![egui::Event::Text("X".into())]);
            assert_eq!(bench.chat.input, "rXéserve", "an existing draft keeps its caret");
        }
    }

    /// With "keep the chat bar active" (`keep_focus`): a message sent leaves
    /// the field with the keyboard, and Enter on the empty field leaves it
    /// there too. Escape gives it back to the world. Off, a message sent
    /// lets the keyboard go, as before.
    #[test]
    fn the_chat_bar_can_keep_the_keyboard_after_sending() {
        let mut bench = Bench::shown();
        bench.chat.keep_focus = true;
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![egui::Event::Text("one".into())]);
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        assert_eq!(out.expect("sent").message, "one");
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus, "the bar kept the keyboard after sending");
        // the next message goes straight in
        bench.frame(vec![egui::Event::Text("two".into())]);
        assert_eq!(bench.chat.input, "two");
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        assert_eq!(out.expect("sent").message, "two");
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus);
        // Enter on the empty bar keeps it (CloseChatOnReturn off).
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        assert!(out.is_none());
        bench.frame(vec![]);
        assert!(bench.chat.has_focus, "Enter on the empty bar kept the keyboard");
        // Escape still leaves
        bench.frame(vec![key(egui::Key::Escape, true, egui::Modifiers::NONE)]);
        bench.frame(vec![]);
        assert!(!bench.chat.has_focus, "Escape let the keyboard go");
        // the viewer's Enter shortcut asks for the bar again
        bench.chat.focus_request = true;
        bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus, "the next Enter took the bar again");

        // off: a message sent lets the keyboard go
        let mut bench = Bench::shown();
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![egui::Event::Text("three".into())]);
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        assert!(out.is_some());
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(!bench.chat.has_focus, "off: the bar let the keyboard go after sending");
    }

    /// Keep-active on: the Enter after a sent line, on the empty bar, leaves
    /// the keyboard there. FSNearbyChatControl::autohide drops focus only
    /// when CloseChatOnReturn is on (indra/newview/fsnearbychatcontrol.cpp).
    #[test]
    fn an_empty_enter_keeps_the_bar_when_it_stays_active() {
        let mut bench = Bench::shown();
        bench.chat.keep_focus = true;
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![egui::Event::Text("one".into())]);
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        assert_eq!(out.expect("sent").message, "one");
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus);
        let (out, _, _) = bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]);
        assert!(out.is_none());
        bench.frame(vec![]);
        assert!(bench.chat.has_focus, "the Enter after the message kept the bar");
    }

    /// Keep-active off: Text, Enter, Enter in one frame sends the line, and
    /// the second Enter takes the bar back (start-chat). Return is handled
    /// per key (LLViewerWindow::handleUnicodeChar).
    #[test]
    fn a_second_enter_in_the_same_frame_takes_the_bar_back() {
        let mut bench = Bench::shown();
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus);
        let (out, _, _) = bench.frame(vec![
            egui::Event::Text("one".into()),
            key(egui::Key::Enter, true, egui::Modifiers::NONE),
            key(egui::Key::Enter, true, egui::Modifiers::NONE),
        ]);
        assert_eq!(out.expect("sent").message, "one");
        bench.frame(vec![]);
        assert!(bench.chat.has_focus, "the second Enter took the bar back");
    }

    /// Letters after Enter in the same frame are the next line, not part of
    /// the one just sent.
    #[test]
    fn letters_after_enter_in_the_same_frame_stay_for_the_next_line() {
        let mut bench = Bench::shown();
        bench.chat.keep_focus = true;
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(bench.chat.has_focus);
        let (out, _, _) = bench.frame(vec![
            egui::Event::Text("one".into()),
            key(egui::Key::Enter, true, egui::Modifiers::NONE),
            egui::Event::Text("two".into()),
        ]);
        assert_eq!(out.expect("sent").message, "one");
        assert_eq!(bench.chat.input, "two");
        bench.frame(vec![]);
        assert!(bench.chat.has_focus);
    }

    #[test]
    fn a_paste_after_send_at_a_selection_is_kept_in_the_next_draft() {
        let mut bench = Bench::shown();
        bench.chat.keep_focus = true;
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![egui::Event::Text("public message".into())]);
        let id = crate::ui::chat::bar_input_id();
        let mut edit = egui::TextEdit::load_state(&bench.ctx, id).unwrap();
        let start = egui::text::CCursor::new(0);
        let end = egui::text::CCursor::new(6);
        edit.cursor.set_char_range(Some(egui::text::CCursorRange::two(start, end)));
        egui::TextEdit::store_state(&bench.ctx, id, edit);
        let enter = || key(egui::Key::Enter, true, egui::Modifiers::NONE);
        let (out, _, _) = bench.frame(vec![enter(), egui::Event::Paste("next message".into())]);
        assert_eq!(out.unwrap().message, "public message");
        assert_eq!(bench.chat.input, "next message");
        let (next, _, _) = bench.frame(vec![enter()]);
        assert_eq!(next.unwrap().message, "next message");
    }

    #[test]
    fn two_completed_lines_in_one_frame_are_sent_in_order() {
        let mut bench = Bench::shown();
        bench.chat.keep_focus = true;
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![]);
        let enter = || key(egui::Key::Enter, true, egui::Modifiers::NONE);
        let (first, _, _) = bench.frame(vec![
            egui::Event::Text("first".into()),
            enter(),
            egui::Event::Text("second".into()),
            enter(),
            egui::Event::Text("draft".into()),
        ]);
        assert_eq!(first.unwrap().message, "first");
        let (second, _, _) = bench.frame(vec![]);
        assert_eq!(second.unwrap().message, "second");
        assert_eq!(bench.chat.input, "draft");
        assert!(bench.frame(vec![]).0.is_none());
    }

    #[test]
    fn clicking_the_world_frees_the_keyboard_and_keeps_the_draft() {
        let mut bench = Bench::new();
        bench.chat.focus_request = true;
        bench.frame(vec![]);
        bench.frame(vec![]);
        bench.frame(vec![egui::Event::Text("nearby draft".into())]);

        let field = crate::ui::chat::bar_input_id();
        let inside = bench.ctx.read_response(field).expect("nearby editor").rect.center();
        let outside = screen(1536.0).center();
        for pos in [inside, outside] {
            bench.frame(vec![egui::Event::PointerMoved(pos)]);
            let over_ui = crate::ui::widgets::pointer_over_ui(&bench.ctx, pos);
            assert_eq!(over_ui, pos == inside, "only the world takes the second press");
            if !over_ui {
                assert!(crate::app::release_world_keyboard(&bench.ctx));
            }
            for pressed in [true, false] {
                let (out, _, _) = bench.frame(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }]);
                assert!(out.is_none());
            }
            bench.frame(vec![]);
            assert_eq!(bench.chat.has_focus, pos == inside);
            assert_eq!(bench.chat.input, "nearby draft");
        }

        bench.chat.focus_request = true;
        assert!(bench.frame(vec![key(egui::Key::Enter, true, egui::Modifiers::NONE)]).0.is_none());
        assert!(bench.chat.has_focus);
        assert_eq!(bench.chat.input, "nearby draft");
        assert!(bench.chat.draft_mut(None).is_empty());
    }

    /// #2993: Conversations on the toolbar keeps the island's "Nearby chat
    /// and Conversations" button away.
    #[test]
    fn conversations_on_the_toolbar_hides_the_island_button() {
        let mut bench = Bench::new();
        bench.buttons = Some(crate::ui::skin::Layout::default().toolbar);
        bench.frame(vec![]);
        bench.frame(vec![]);
        assert!(
            bench.ctx.read_response(Id::unique("chat_island_open")).is_none(),
            "no island button"
        );
        assert!(
            bench.text_rect(aurora_i18n::tr!("common-nearby-chat")).is_some(),
            "the nearby chat field"
        );
    }

    /// The nearby chat lines stand over the island as it is drawn, raised
    /// by a paragraph or not, and nowhere once it is not drawn any more.
    #[test]
    fn the_chat_lines_know_where_the_island_stands() {
        let mut bench = Bench::shown();
        let g = geometry(screen(1536.0), 0.0, 17, Some(0));
        let place = |bench: &Bench| {
            bench
                .ctx
                .data(|data| data.get_temp::<(Rect, u64)>(chat_place_id()))
                .expect("a place")
                .0
        };
        assert_eq!(place(&bench), g.chat);
        bench.chat.input = "one\ntwo\nthree".into();
        for _ in 0..5 {
            bench.frame(vec![]);
        }
        assert!(place(&bench).top() < g.chat.top());
        assert_eq!(place(&bench).bottom(), g.chat.bottom());
        let mut output = bench.ctx.run_ui(Default::default(), |ui| assert_eq!(chat_place(ui.ctx()), None));
        output.textures_delta.clear();
    }

    /// The handle on the island's right edge sets its width, saved on
    /// release; a double click goes back to the default.
    #[test]
    fn the_chat_island_width_follows_its_handle() {
        let mut bench = Bench::shown();
        let buttons = crate::ui::skin::Layout::default().toolbar.len();
        let g = geometry(screen(1536.0), 0.0, buttons, Some(0));
        let from = Pos2::new(g.chat.right() - 1.0, g.chat.center().y);
        let to = from + Vec2::new(60.0, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        bench.frame(vec![egui::Event::PointerMoved(from), button(from, true)]);
        bench.frame(vec![egui::Event::PointerMoved(from + Vec2::new(30.0, 0.0))]);
        bench.frame(vec![egui::Event::PointerMoved(to)]);
        let (_, _, set) = bench.frame(vec![button(to, false)]);
        assert!(set, "saved on release");
        // egui counts the drag from its threshold on: 30 to 60 px wider
        assert!((410.0..=441.0).contains(&bench.width), "{}", bench.width);
        let g = geometry(screen(1536.0), bench.width, buttons, Some(0));
        assert!(g.dock.left() >= g.chat.right() + AFTER_CHAT);
    }
    /// The default dock leaves the Conversations button to the chat
    /// island; a saved dock that holds it keeps it.
    #[test]
    fn the_default_dock_leaves_conversations_to_the_chat_island() {
        let skin = crate::ui::skin::Layout::default();
        assert!(skin.toolbar.iter().any(|b| b.command == "conversations"));
        let mut dock = DockLayout::default();
        let layout = dock.of(&skin);
        assert!(layout.toolbar.iter().all(|b| b.command != "conversations"));
        assert_eq!(layout.toolbar.len(), skin.toolbar.len() - 1);
        let saved = crate::ui::toolbar::ToolbarSettings {
            buttons: Some(skin.toolbar.clone()),
            ..Default::default()
        };
        assert!(saved.buttons(dock.of(&skin)).iter().any(|b| b.command == "conversations"));
    }

    /// The chat island's button: the newest unread conversation while there
    /// are unread lines, else the local chat; a second click on the same
    /// tab closes the window.
    #[test]
    fn the_chat_button_opens_the_newest_unread_conversation_or_the_local_chat() {
        let mut bench = Bench::shown();
        let g = geometry(screen(1536.0), 0.0, 17, Some(0));
        let at = Pos2::new(g.chat.right() - PAD - (g.button - 4.0) / 2.0, g.chat.center().y);
        let click = |bench: &mut Bench| {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            bench.frame(vec![egui::Event::PointerMoved(at), button(true)]);
            bench.frame(vec![button(false)]);
        };
        let im = uuid::Uuid::from_u128(42);
        bench.panels.chat = false;
        bench.unread = 3;
        bench.latest = Some(im);
        click(&mut bench);
        assert!(bench.panels.chat);
        assert_eq!(bench.chat.selected, Some(im));
        click(&mut bench);
        assert!(!bench.panels.chat, "the same conversation again closes the window");
        bench.unread = 0;
        bench.latest = None;
        bench.chat.selected = Some(im);
        click(&mut bench);
        assert!(bench.panels.chat);
        assert_eq!(bench.chat.selected, None, "the local chat");
    }
}
