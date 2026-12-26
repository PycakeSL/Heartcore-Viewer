//! The top bar: the islands in their one order (docs/SCOPE.md) — the main
//! menu, the place island over the room the others leave, the account with
//! the clock and the readouts, the media and the volume, the bell — and
//! under them the favourites' row.

use super::{
    BarAction, BellState, StatusInfo,
    islands::{self, AccountPart, GAP, HEIGHT, ICON, Item, MARGIN, SLOT},
};
use crate::theme::Palette;
use crate::ui::{
    Panels, audio, bar_scale,
    icons::Icons,
    menu, notification_center,
    notifications::NotifUi,
    toolbar::{ToolbarSettings, ToolbarUi, commands},
};
use egui::{Id, Pos2, Rect, Vec2};

/// What stands in the islands right of the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    Account(AccountPart),
    System(Item),
    Bell,
}

/// The islands right of the place, left to right.
const ISLANDS: [(&str, &[Control]); 3] = [
    (
        "status",
        &[
            Control::Account(AccountPart::Status),
            Control::Account(AccountPart::Balance),
            Control::System(Item::Clock),
            Control::System(Item::Ping),
            Control::System(Item::Fps),
            Control::System(Item::Net),
        ],
    ),
    (
        "media",
        &[
            Control::System(Item::Media),
            Control::System(Item::Music),
            Control::System(Item::Volume),
        ],
    ),
    ("bell", &[Control::Bell]),
];

/// What a window too narrow for the whole bar does without, first to last.
const SPARE: [Control; 5] = [
    Control::System(Item::Net),
    Control::System(Item::Ping),
    Control::System(Item::Fps),
    Control::Account(AccountPart::Balance),
    Control::System(Item::Clock),
];

/// An island at its place, with its controls and their widths.
struct Island {
    name: &'static str,
    rect: Rect,
    controls: Vec<(Control, f32)>,
}

/// The place island's room and the islands right of it in `bar`, from the
/// controls' widths (0: not shown).
fn arrange(bar: Rect, least_place: f32, width: impl Fn(Control) -> f32) -> (Rect, Vec<Island>) {
    let place_left = bar.left() + HEIGHT + MARGIN;
    let mut spared = 0;
    loop {
        let mut right = bar.right();
        let mut shown = Vec::new();
        for (name, controls) in ISLANDS.iter().rev() {
            let controls: Vec<(Control, f32)> = controls
                .iter()
                .filter(|control| !SPARE[..spared].contains(control))
                .map(|control| (*control, width(*control)))
                .filter(|(_, width)| *width > 0.0)
                .collect();
            if controls.is_empty() {
                continue;
            }
            let total = controls.iter().map(|(_, width)| width).sum::<f32>() + GAP * (controls.len() - 1) as f32;
            let rect = Rect::from_min_max(Pos2::new(right - total, bar.top()), Pos2::new(right, bar.bottom()));
            right = rect.left() - MARGIN;
            shown.push(Island { name, rect, controls });
        }
        if right - place_left >= least_place || spared == SPARE.len() {
            let place = Rect::from_min_max(
                Pos2::new(place_left, bar.top()),
                Pos2::new(right.max(place_left + least_place), bar.bottom()),
            );
            return (place, shown);
        }
        spared += 1;
    }
}

fn width(ui: &egui::Ui, st: &StatusInfo, control: Control) -> f32 {
    match control {
        Control::Account(part) => islands::account_part_width(ui, st, part),
        Control::System(item) => islands::system_part_width(ui, st, item),
        Control::Bell => HEIGHT,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    panels: &mut Panels,
    st: &StatusInfo,
    audio: &mut crate::settings::AudioSettings,
    audio_ui: &mut audio::AudioUi,
    media: audio::MediaState,
    notif: &mut NotifUi,
    bell: BellState,
    toolbar: &mut ToolbarUi,
    settings: &ToolbarSettings,
) -> (BarAction, audio::AudioAction) {
    let ctx = ui.ctx().clone();
    let screen = bar_scale::screen(&ctx);
    let bar = Rect::from_min_size(screen.min + Vec2::splat(MARGIN), Vec2::new(screen.width() - MARGIN * 2.0, HEIGHT));
    let (place, shown) = arrange(bar, super::place::minimum_width(ui, st), |control| width(ui, st, control));
    let mut action = BarAction::None;
    let mut audio_action = audio::AudioAction::None;

    let menu_rect = Rect::from_min_size(bar.min, Vec2::splat(HEIGHT));
    islands::area(&ctx, p, "menu", menu_rect, |ui| {
        main_menu(ui, p, icons, menu_rect, toolbar, settings);
    });

    let (rect, detail) = super::place::layout(ui, st, place);
    if let Some(next) = islands::area(&ctx, p, "place", rect, |ui| {
        super::place::island(ui, p, icons, panels, st, rect, detail)
    }) {
        action = next;
    }
    if st.favorites.access == crate::settings::FavoritesAccess::Row {
        let (row, next) = super::favorites::row(&ctx, p, icons, st.favorites, rect);
        islands::set_favorites_row_bottom(&ctx, Some(row.bottom()));
        if let Some(next) = next {
            action = next;
        }
    }

    // the readouts share one detailed tooltip, under the one hovered last
    let tip_id = Id::unique("bars_system_tip_readout");
    let last = ctx.data(|data| data.get_temp::<Item>(tip_id)).unwrap_or(Item::Clock);
    let mut tip = None;
    for island in shown {
        islands::area(&ctx, p, island.name, island.rect, |ui| {
            let mut left = island.rect.left();
            for (control, width) in island.controls {
                let rect = Rect::from_min_size(Pos2::new(left, island.rect.top()), Vec2::new(width, HEIGHT));
                left = rect.right() + GAP;
                match control {
                    Control::Account(part) => islands::account_part(ui, p, st, rect, &mut action, part),
                    Control::System(item) => {
                        let (next, hovered) =
                            islands::system_part(ui, p, icons, panels, st, audio, audio_ui, media, rect, &mut action, item);
                        if !matches!(next, audio::AudioAction::None) {
                            audio_action = next;
                        }
                        if hovered {
                            tip = Some((item, rect, true));
                        } else if item == last && tip.is_none() {
                            tip = Some((item, rect, false));
                        }
                    }
                    Control::Bell => notifications(ui, p, icons, st, notif, bell, rect, &mut action),
                }
            }
        });
    }
    if let Some((item, rect, hovered)) = tip {
        if hovered {
            ctx.data_mut(|data| data.insert_temp(tip_id, item));
        }
        islands::system_tip(&ctx, p, icons, panels, st, media, rect, hovered && !audio_ui.panel_open);
    }
    (action, audio_action)
}

/// The main menu's button.
fn main_menu(ui: &mut egui::Ui, p: &Palette, icons: &Icons, island: Rect, toolbar: &mut ToolbarUi, settings: &ToolbarSettings) {
    let rect = Rect::from_center_size(island.center(), Vec2::splat(SLOT));
    let response = ui.interact(rect, Id::unique("bars_island_menu"), egui::Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    islands::slot_face(ui, p, rect, response.hovered() || open, false);
    super::paint_icon(ui, icons, "heartcore", rect, ICON, p.ink);
    menu::dropdown_placed(
        &response,
        p,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        Some((egui::RectAlign::BOTTOM_START, 10.0)),
        |ui| {
            menu::searchable(ui, p, |ui| commands::show(ui, p, toolbar, settings, ""));
        },
    );
    response.on_hover_text(aurora_i18n::tr!("ui-bars-aurora-menu"));
}

/// The bell: a click opens the notification centre, whose column stands
/// under the bar at its right end.
#[allow(clippy::too_many_arguments)]
fn notifications(
    ui: &mut egui::Ui,
    p: &Palette,
    icons: &Icons,
    st: &StatusInfo,
    notif: &mut NotifUi,
    bell: BellState,
    island: Rect,
    action: &mut BarAction,
) {
    let ctx = ui.ctx().clone();
    let slot = Rect::from_center_size(island.center(), Vec2::splat(SLOT));
    let mut bell_ui = ui.new_child(egui::UiBuilder::new().max_rect(slot));
    let response = notification_center::bell(&mut bell_ui, p, icons, &notif.center, bell.unread, notif.open, bell.dnd, true);
    // (on the screen: the notification centre is at the windows' scale)
    notif.anchor = Some(bar_scale::to_screen_pos(&ctx, Pos2::new(response.rect.left(), island.bottom())));
    notif.bell = Some(bar_scale::to_screen(&ctx, response.rect));
    // the centre's column: its width the centre's, its right end and its
    // band the bar's
    let screen = ctx.content_rect();
    let inset = MARGIN.min(screen.width().max(0.0) * 0.5);
    let width = notification_center::WIDTH.min((screen.width() - inset * 2.0).max(0.0));
    let band = bar_scale::to_screen(&ctx, island);
    let right = band.right().clamp(screen.left() + inset + width, screen.right() - inset);
    notif.column = Some(Rect::from_min_max(
        Pos2::new(right - width, band.top()),
        Pos2::new(right, band.bottom()),
    ));
    if response.clicked() {
        notif.open = !notif.open;
    }
    if super::bell_menu(&response, p, bell.dnd) {
        *action = BarAction::SetStatus(crate::ui::notifications::bell_dnd_toggled(st.status));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The widths the controls have in a wide window.
    fn widths(control: Control) -> f32 {
        match control {
            Control::Account(AccountPart::Status) => 42.0,
            Control::Account(AccountPart::Balance) => 90.0,
            Control::System(Item::Clock) => 110.0,
            Control::System(Item::Ping | Item::Fps) => 70.0,
            Control::System(Item::Net) => 0.0,
            Control::System(_) | Control::Bell => HEIGHT,
        }
    }

    fn bar(width: f32) -> Rect {
        Rect::from_min_size(Pos2::new(MARGIN, MARGIN), Vec2::new(width - MARGIN * 2.0, HEIGHT))
    }

    #[test]
    fn the_islands_stand_a_margin_apart_and_the_place_takes_the_rest() {
        let (place, shown) = arrange(bar(1600.0), 200.0, widths);
        let names: Vec<_> = shown.iter().map(|island| island.name).collect();
        assert_eq!(names, ["bell", "media", "status"], "from the right end");
        assert_eq!(shown[0].rect.right(), 1600.0 - MARGIN);
        assert_eq!(shown[0].rect.size(), Vec2::splat(HEIGHT));
        for pair in shown.windows(2) {
            assert_eq!(pair[0].rect.left() - pair[1].rect.right(), MARGIN);
        }
        assert_eq!(shown[2].rect.left() - place.right(), MARGIN);
        assert_eq!(place.left(), MARGIN + HEIGHT + MARGIN, "after the menu's island");
        // a control not shown leaves no hole
        assert!(!shown[2].controls.iter().any(|(control, _)| *control == Control::System(Item::Net)));
        assert_eq!(shown[2].rect.width(), 42.0 + 90.0 + 110.0 + 70.0 * 2.0 + GAP * 4.0);
    }

    #[test]
    fn a_narrow_window_keeps_the_place_the_status_the_volume_and_the_bell() {
        for width in [1600.0, 900.0, 700.0, 600.0, 480.0] {
            let (place, shown) = arrange(bar(width), 200.0, widths);
            assert!(place.width() >= 200.0, "{width}");
            let kept: Vec<_> = shown
                .iter()
                .flat_map(|island| &island.controls)
                .map(|(control, _)| *control)
                .collect();
            for control in [Control::Bell, Control::System(Item::Volume), Control::Account(AccountPart::Status)] {
                assert!(kept.contains(&control), "{width}: {control:?}");
            }
            assert!(shown.iter().all(|island| island.rect.left() >= place.right()), "{width}");
        }
    }
}
