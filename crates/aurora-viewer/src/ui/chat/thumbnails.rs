// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloaterim.cpp, newview/fsfloaterim.h, newview/llchiclet.cpp,
//   newview/llchicletbar.cpp, newview/llchicletbar.h
//     Copyright (C) 2010-2011, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by PanteraPolnocy (FS:PP, optional IM chiclets)
//   newview/fsfloaternearbychat.cpp, newview/fsnearbychathub.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, Zi Ree @ Second Life
//     originally LGPL 2.1 only
//   newview/skins/default/xui/en/panel_chiclet_bar.xml
//     no copyright line in its header: the sources' authors
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The thumbnails of the open conversations (#1134): the Legacy Viewer's IM
//! chiclets (LLChicletPanel with its LLIMP2PChiclet, LLIMGroupChiclet and
//! LLAdHocChiclet, llchiclet.cpp; one per session from
//! LLChicletBar::sessionAdded, none with FSDisableIMChiclets). One square
//! per conversation, in the order of the Conversations list: a resident's
//! picture with their status, a group's insignia, the conference glyph. Its
//! unread count wears the one red counter, none while the conversation is
//! shown (LLIMChiclet::setCounter from LLChicletPanel::onMessageCountChanged).
//! A click shows the conversation, or puts it away when it is already shown
//! (FSFloaterIM::toggle); a right click opens the conversation's menu, the
//! list's own, which holds those of menu_imchiclet_p2p / group / adhoc.xml
//! (profile, add friend, show, end the session).
//!
//! The differences, the human's choices: they stand in a column of their own
//! under the notifications' button (the Legacy Viewer keeps them in a row at
//! the top right); a message flashes the thumbnail like an entry of the list
//! (`flash.rs`: eight soft rises with the Conversations button's mark, then a
//! faint mark until it is read), where the Legacy Viewer flashes its IM well
//! only. When more conversations are open than fit, a "+N" square at the end
//! lists the rest, the unread ones kept in sight.

use super::{ChatUi, ConvAction, presence, sidebar};
use crate::theme::Palette;
use crate::ui::Panels;
use crate::ui::bars::islands;
use crate::world::World;
use egui::{Align2, Pos2, Rect, Sense, Vec2};
use std::collections::HashMap;
use uuid::Uuid;

/// Room between two thumbnails: the counter of one overhangs its right
/// edge by 2 points.
const GAP: f32 = 4.0;

/// The thumbnails' state, kept in `ChatUi`.
#[derive(Default)]
pub struct Thumbnails {
    /// Reduce motion, given every frame by the app (`prepare`).
    still: bool,
    /// The conversations and their unread counts, in the list's order.
    items: Vec<(Uuid, usize)>,
    flashes: super::flash::Flashes,
    /// What their right-click menus asked, handed to `chat::show`.
    pub(super) actions: Vec<ConvAction>,
}

impl Thumbnails {
    /// Reduce motion, as `prepare` was given it this frame: the pulsing
    /// entries of the list hold their flash as the thumbnails do.
    pub(super) fn still(&self) -> bool {
        self.still
    }
}

/// The column of `count` conversations at the right edge of `screen`, right
/// under the notifications' button, down to `bottom` at most; none without
/// room for one square.
fn column(screen: Rect, bottom: f32, count: usize) -> Option<Rect> {
    let top = screen.top() + islands::MARGIN + islands::HEIGHT + islands::MARGIN;
    let squares = fit(bottom - top).min(count);
    (squares > 0).then(|| {
        Rect::from_min_size(
            Pos2::new(screen.right() - islands::MARGIN - islands::HEIGHT, top),
            Vec2::new(islands::HEIGHT, length(squares)),
        )
    })
}

/// The square at `index` of the column `rect`.
fn square(rect: Rect, index: usize) -> Rect {
    let top = rect.top() + islands::PAD + index as f32 * (islands::SLOT + GAP);
    Rect::from_min_size(Pos2::new(rect.left() + islands::PAD, top), Vec2::splat(islands::SLOT))
}

/// How many squares a column `room` high holds between its two ends.
fn fit(room: f32) -> usize {
    ((room - islands::PAD * 2.0 + GAP) / (islands::SLOT + GAP)).floor().max(0.0) as usize
}

/// The height of a column of `n` squares.
fn length(n: usize) -> f32 {
    islands::PAD * 2.0 + n as f32 * islands::SLOT + n.saturating_sub(1) as f32 * GAP
}

/// What a column of `fit` squares shows with a "+N" slot: all of them when
/// they fit; else `fit - 1` and the rest on "+N", unread kept in sight
/// first, in list order.
fn arrange(items: &[(Uuid, usize)], fit: usize) -> (Vec<usize>, Vec<usize>) {
    if items.len() <= fit {
        return ((0..items.len()).collect(), Vec::new());
    }
    let room = fit.saturating_sub(1);
    let unread = items.iter().enumerate().filter(|(_, (_, n))| *n > 0).map(|(i, _)| i);
    let read = items.iter().enumerate().filter(|(_, (_, n))| *n == 0).map(|(i, _)| i);
    let mut shown: Vec<usize> = unread.chain(read).take(room).collect();
    shown.sort_unstable();
    let rest = (0..items.len()).filter(|i| !shown.contains(i)).collect();
    (shown, rest)
}

/// The conversations of this frame, before the bars.
pub fn prepare(st: &mut ChatUi, world: &World, still: bool) {
    st.thumbnails.still = still;
    st.thumbnails.items = st.reorder.sessions(world);
}

/// Is `id` on screen: the conversation shown in the Conversations window,
/// or its own window (`popout.rs`) shown?
fn shown(ctx: &egui::Context, st: &ChatUi, conversations_open: bool, id: Uuid) -> bool {
    if st.popped.contains(Some(id)) {
        super::popout::in_sight(ctx, &st.popped).any(|conversation| conversation == Some(id))
    } else {
        conversations_open && !crate::ui::widgets::floater_minimized(ctx, "conversations") && st.selected == Some(id) && !st.contacts
    }
}

/// A click on the thumbnail of `id`: the conversation shown, with its field
/// taking the keyboard, or put away when it already is (FSFloaterIM::toggle).
fn toggle(ctx: &egui::Context, world: &mut World, st: &mut ChatUi, panels: &mut Panels, id: Uuid, on_screen: bool) {
    let apart = st.popped.contains(Some(id));
    match (on_screen, apart) {
        (true, true) => {
            st.popped.set_hidden(Some(id), true);
        }
        (true, false) => crate::ui::widgets::toggle_floater(ctx, "conversations", &mut panels.chat),
        (false, true) => {
            st.popped.raise(Some(id), true);
        }
        (false, false) => {
            world.focus_conversation(id, true);
            crate::ui::notifications::open_conversations(ctx, &mut panels.chat);
        }
    }
}

/// The thumbnails under the notifications' button, down to `bottom` (the
/// lower edge of the windows' work area) at most. The place they took on the
/// screen: the notifications stand beside it.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ctx: &egui::Context,
    p: &Palette,
    world: &mut World,
    st: &mut ChatUi,
    panels: &mut Panels,
    pics: &HashMap<Uuid, egui::TextureHandle>,
    images: &HashMap<Uuid, egui::TextureHandle>,
    bottom: f32,
) -> Option<Rect> {
    let rect = column(crate::ui::bar_scale::screen(ctx), bottom, st.thumbnails.items.len())?;
    let now = ctx.input(|i| i.time);
    st.thumbnails.flashes.begin(now);
    let moving = islands::area(ctx, p, "conversation_thumbnails", rect, |ui| {
        squares(ui, p, world, st, panels, pics, images, rect, now)
    });
    if moving {
        ctx.request_repaint();
    }
    Some(crate::ui::bar_scale::to_screen(ctx, rect))
}

/// The squares of the column `rect`; returns whether a flash moves.
#[allow(clippy::too_many_arguments)]
fn squares(
    ui: &mut egui::Ui,
    p: &Palette,
    world: &mut World,
    st: &mut ChatUi,
    panels: &mut Panels,
    pics: &HashMap<Uuid, egui::TextureHandle>,
    images: &HashMap<Uuid, egui::TextureHandle>,
    rect: Rect,
    now: f64,
) -> bool {
    let ctx = ui.ctx().clone();
    // what is unread in a conversation on screen is being read
    let items: Vec<(Uuid, usize)> = st
        .thumbnails
        .items
        .iter()
        .map(|&(id, n)| (id, if shown(&ctx, st, panels.chat, id) { 0 } else { n }))
        .collect();
    let mut moving = false;
    let (in_sight, rest) = arrange(&items, fit(rect.height()));
    for (at, &i) in in_sight.iter().enumerate() {
        let (id, unread) = items[i];
        let on_screen = shown(&ctx, st, panels.chat, id);
        let (wash, flashing) = st.thumbnails.flashes.mark(id, unread, now, st.thumbnails.still);
        moving |= flashing;
        let resp = thumbnail(ui, p, world, st, pics, images, id, unread, on_screen, wash, square(rect, at));
        super::conv_menu::attach(&resp, p, world, &mut st.thumbnails.actions, Some(id));
        if resp.clicked() {
            toggle(&ctx, world, st, panels, id, on_screen);
        }
    }
    for &i in &rest {
        let (id, unread) = items[i];
        st.thumbnails.flashes.mark(id, unread, now, st.thumbnails.still);
    }
    if !rest.is_empty()
        && let Some(id) = more(ui, p, world, &items, &rest, square(rect, in_sight.len()))
    {
        toggle(&ctx, world, st, panels, id, false);
    }
    moving
}

/// The "+N" square and its menu of conversations left out of the column.
fn more(ui: &mut egui::Ui, p: &Palette, world: &World, items: &[(Uuid, usize)], rest: &[usize], rect: Rect) -> Option<Uuid> {
    let resp = ui.interact(rect, egui::Id::unique("conversation_thumbnails_more"), Sense::click());
    islands::slot_face(ui, p, rect, resp.hovered(), false);
    let unread: usize = rest.iter().map(|&i| items[i].1).sum();
    let (at, align) = if unread > 0 {
        (rect.left_bottom() + Vec2::new(3.0, -2.0), Align2::LEFT_BOTTOM)
    } else {
        (rect.center(), Align2::CENTER_CENTER)
    };
    ui.painter().text(
        at,
        align,
        format!("+{}", rest.len()),
        egui::FontId::new(11.0, crate::ui::fonts::semibold(ui.ctx())),
        if resp.hovered() { p.ink } else { p.muted },
    );
    if unread > 0 {
        islands::count(ui, p, rect, unread, 1.0, false);
    }
    let resp = resp.on_hover_text(aurora_i18n::tr!("ui-chat-thumbnails-more", n = rest.len() as i64));
    let mut picked = None;
    // the column stands at the screen's right edge: the menu opens beside it
    let beside = Some((egui::RectAlign::LEFT_END, 8.0));
    crate::ui::menu::dropdown_placed(&resp, p, egui::PopupCloseBehavior::CloseOnClick, beside, |ui| {
        for &i in rest {
            let (id, n) = items[i];
            let kind = sidebar::kind(world, &id);
            let name = sidebar::entry_name(world, &id, kind);
            let icon = match kind {
                sidebar::Kind::Private => "user-filled",
                sidebar::Kind::Group => "users-group",
                sidebar::Kind::Conference => "users",
            };
            let label = if n > 0 {
                aurora_i18n::tr!("ui-bars-unread", value0 = name, unread = n.to_string()).to_string()
            } else {
                name
            };
            if crate::ui::menu::item(ui, p, icon, &label) {
                picked = Some(id);
            }
        }
    });
    picked
}

/// One thumbnail at `rect`, its picture, flash and counter.
#[allow(clippy::too_many_arguments)]
fn thumbnail(
    ui: &mut egui::Ui,
    p: &Palette,
    world: &World,
    st: &mut ChatUi,
    pics: &HashMap<Uuid, egui::TextureHandle>,
    images: &HashMap<Uuid, egui::TextureHandle>,
    id: Uuid,
    unread: usize,
    on_screen: bool,
    wash: f32,
    rect: Rect,
) -> egui::Response {
    let resp = ui.interact(rect, egui::Id::unique(("conversation_thumbnail", id)), Sense::click());
    islands::slot_face(ui, p, rect, resp.hovered(), on_screen);
    if wash > 0.0 {
        crate::ui::widgets::attention_mark(ui.painter(), p, rect, ui.visuals().window_corner_radius, wash);
    }
    let kind = sidebar::kind(world, &id);
    let name = sidebar::entry_name(world, &id, kind);
    let icon = match kind {
        sidebar::Kind::Private => {
            st.wanted_pics.insert(id);
            sidebar::Icon::Avatar(pics.get(&id), presence::of(world, &id), world.social.is_typing(&id))
        }
        sidebar::Kind::Group => {
            let insignia = sidebar::group_insignia(world, &id);
            if let Some(i) = insignia {
                st.wanted_images.insert(i);
            }
            sidebar::Icon::Group(insignia.and_then(|i| images.get(&i)))
        }
        sidebar::Kind::Conference => sidebar::Icon::Glyph("users", p.muted),
    };
    // a call rings there: the picture pulses, as its entry in the list
    if world.calls.invite_for(&id).is_some() {
        let pulse = ((ui.input(|i| i.time) as f32) * 3.0).sin().abs();
        ui.painter().rect_stroke(
            rect.expand(1.0 + pulse * 2.0),
            ui.visuals().window_corner_radius,
            egui::Stroke::new(2.0, p.success.gamma_multiply(1.0 - pulse * 0.7)),
            egui::StrokeKind::Outside,
        );
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let inset = slot_inset(rect.width()).max(1.0);
    sidebar::paint_picture(ui, p, &icon, &name, rect.shrink(inset), p.bar);
    if unread > 0 {
        islands::count(ui, p, rect, unread, 1.0, false);
    }
    let tip = if unread > 0 {
        aurora_i18n::tr!("ui-bars-unread", value0 = name.clone(), unread = unread.to_string()).to_string()
    } else {
        name
    };
    resp.on_hover_text(tip)
}

/// Room between a thumbnail's face and its picture: the flash's outline
/// shows around it.
fn slot_inset(size: f32) -> f32 {
    (size * 0.1).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2::new(1280.0, 720.0),
    };

    /// The human's place for them: right under the notifications' button,
    /// with the room every island keeps, on its right edge.
    #[test]
    fn the_column_starts_under_the_bell_at_the_right_edge() {
        let rect = column(SCREEN, 660.0, 3).unwrap();
        assert_eq!(rect.top(), islands::MARGIN * 2.0 + islands::HEIGHT);
        assert_eq!(rect.right(), SCREEN.right() - islands::MARGIN);
        assert_eq!(rect.width(), islands::HEIGHT);
        for index in 0..3 {
            let at = square(rect, index);
            assert!(rect.contains_rect(at));
            assert_eq!(at.center().x, rect.center().x);
            if index > 0 {
                assert_eq!(at.top() - square(rect, index - 1).bottom(), GAP);
            }
        }
        assert_eq!(rect.bottom() - square(rect, 2).bottom(), islands::PAD);
        assert_eq!(column(SCREEN, 660.0, 0), None, "no conversation, no island");
    }

    #[test]
    fn a_full_column_stops_above_the_bottom_bar() {
        let rect = column(SCREEN, 660.0, 100).unwrap();
        assert!(rect.bottom() <= 660.0 && 660.0 - rect.bottom() < islands::SLOT + GAP);
        assert_eq!(column(SCREEN, 70.0, 100), None, "no room for one square");
    }

    fn items(unread: &[usize]) -> Vec<(Uuid, usize)> {
        unread
            .iter()
            .enumerate()
            .map(|(i, &n)| (Uuid::from_u128(i as u128 + 1), n))
            .collect()
    }

    #[test]
    fn a_column_holds_whole_squares_between_its_pads() {
        assert_eq!(fit(length(3)), 3);
        assert_eq!(fit(length(3) - 1.0), 2);
        assert_eq!(fit(10.0), 0);
    }

    /// Everything fits: arrange keeps list order; else "+N", with the
    /// unread in sight.
    #[test]
    fn the_unread_conversations_stay_in_sight_when_the_column_is_full() {
        assert_eq!(arrange(&items(&[0, 2, 0]), 3), (vec![0, 1, 2], vec![]));
        assert_eq!(arrange(&items(&[0, 0, 0, 5, 1]), 3), (vec![3, 4], vec![0, 1, 2]));
        assert_eq!(arrange(&items(&[1, 0, 2, 0, 0]), 3), (vec![0, 2], vec![1, 3, 4]));
        assert_eq!(arrange(&items(&[0, 0, 0, 5]), 3), (vec![0, 3], vec![1, 2]));
        assert_eq!(arrange(&items(&[1, 1]), 1), (vec![], vec![0, 1]));
    }
}
