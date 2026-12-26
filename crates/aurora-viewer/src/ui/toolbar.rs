// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloatertoybox.cpp, newview/llfloatertoybox.h,
//   llui/lltoolbar.cpp, llui/lltoolbar.h, newview/lltoolbarview.cpp,
//   newview/lltoolbarview.h
//     Copyright (C) 2011, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The buttons of the bottom toolbar, after LLToolBar::handleRightMouseDown,
//! LLToolBarView::handleDropTool and LLFloaterToybox (indra/llui/lltoolbar.cpp,
//! indra/newview/{lltoolbarview,llfloatertoybox}.cpp, originally LGPL 2.1).
//! They are the only part of the interface a user arranges (docs/SCOPE.md):
//! a button is dragged along the bar, off it to remove it, or onto it from
//! the "Toolbar buttons" window (`editor`), the main menu (`commands`) or
//! the inventory (`items`). Main-menu commands keep their original handlers
//! and live checks through an explicitly identified catalogue. Moves commit
//! on release. Each account keeps its own buttons (interface_account.rs).

mod catalogue;
pub(crate) mod catalogue_view;
pub(crate) mod commands;
mod demo;
mod editor;
pub(crate) mod items;

pub use catalogue::{COMMANDS, find as command};
pub(crate) use catalogue::{import_choice, retired};
pub use demo::{demo_events, demo_settings};

use super::{
    bar_scale, menu,
    skin::{Layout, ToolButton},
};
use crate::theme::Palette;
use egui::{Id, Rect, Response, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

/// How far from the bar a button dragged is still taken by it (px).
const NEAR: f32 = 24.0;

/// The buttons of the bottom toolbar, as saved. What earlier versions saved
/// of the other bars, the blocks, the drawers and the looks is ignored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolbarSettings {
    /// None: the skin's (or the dock's) own.
    pub buttons: Option<Vec<ToolButton>>,
    /// The buttons cannot be moved, added nor removed (LockToolbars,
    /// lltoolbarview.cpp).
    pub locked: bool,
    /// Where the item of each inventory item's button that names no asset
    /// is (`items::place`), by its command.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub item_places: BTreeMap<String, items::place::Place>,
}

impl ToolbarSettings {
    /// A new profile's: the default buttons, locked (the human's request,
    /// 2026-12-25).
    pub fn first() -> Self {
        Self {
            locked: true,
            ..Default::default()
        }
    }

    pub fn buttons<'a>(&'a self, layout: &'a Layout) -> &'a [ToolButton] {
        self.buttons.as_deref().unwrap_or(&layout.toolbar)
    }

    pub fn placed(&self, command: &str, layout: &Layout) -> bool {
        self.buttons(layout).iter().any(|button| button.command == command)
    }

    /// Build - Edit took the build window's icon (2026-11-24): a button
    /// saved with the former one takes the new one.
    pub fn migrate_build_icons(&mut self) -> bool {
        const FORMER: [(&str, &str); 1] = [("build_edit", "pencil-filled")];
        let mut changed = false;
        for button in self.buttons.iter_mut().flatten() {
            if let Some((command, _)) = FORMER
                .iter()
                .find(|(command, icon)| button.command == *command && button.icon == *icon)
                && let Some(current) = catalogue::find(command)
            {
                button.icon = current.icon.into();
                changed = true;
            }
        }
        changed
    }

    /// No empty or retired command (`howto`), and each command once.
    pub fn sanitize(&mut self) {
        let mut seen = HashSet::new();
        if let Some(buttons) = &mut self.buttons {
            buttons.retain(|b| !b.command.is_empty() && !catalogue::retired(&b.command) && seen.insert(b.command.clone()));
        }
        items::reconcile(self);
    }
}

/// A button on its way to the bar, or off it.
#[derive(Clone)]
struct Drag {
    button: ToolButton,
    /// Taken from the bar, not from the window, a menu or the inventory.
    from_bar: bool,
}

enum Edit {
    /// The button at this rank of the bar, moved there when it has it.
    Insert(ToolButton, usize),
    Remove(String),
    Restore,
    Clear,
    Lock,
}

/// Windows whose toolbar button lights while they are open
/// (is_running_function in commands.xml), given by the app each frame.
#[derive(Clone, Copy, Default)]
pub struct Shown {
    /// Avatar.IsMyProfileOpen.
    pub profile: bool,
    /// Floater.IsOpen build.
    pub build: bool,
    /// Camera, Move, Edit, Create and Land lit, in this order
    /// (BuildTool::lit; Aurora's commands).
    pub build_tools: [bool; 5],
    /// Floater.IsOpen reporter.
    pub report_abuse: bool,
    /// Floater.IsOpen marketplace_listings.
    pub marketplace_listings: bool,
    /// Floater.IsOpen fs_teleporthistory: Places on its history tab.
    pub teleport_history: bool,
}

impl Shown {
    /// Whether the button of `command` lights, when it is one of these.
    pub fn lit(&self, command: &str) -> Option<bool> {
        Some(match command {
            "profile" => self.profile,
            "build" => self.build,
            "build_edit" => self.build_tools[2],
            "build_land" => self.build_tools[4],
            "reporter" => self.report_abuse,
            "marketplacelistings" => self.marketplace_listings,
            "teleport_history" => self.teleport_history,
            _ => return None,
        })
    }
}

#[derive(Default)]
pub struct ToolbarUi {
    /// The "Toolbar buttons" window.
    pub open: bool,
    pub ao_quick: super::ao::quick::Quick,
    pub voice_options: bool,
    pub movelock_options: bool,
    pub movelock_active: bool,
    /// Our profile is shown on its Picks tab (Avatar.IsPicksTabOpen).
    pub picks_active: bool,
    /// An object we own is selected (given by the app before any bar is
    /// drawn): the Edit particles button runs (LLEnableEditParticleSource),
    /// otherwise it is dimmed.
    pub edit_particles: bool,
    /// Fly override (FSAlwaysFly) and Quickjump are on (given by the app
    /// before any bar is drawn): their buttons are lit.
    pub fly_override_active: bool,
    pub quickjump_active: bool,
    /// The grid has an Avatar Welcome Pack (given by the app): without one,
    /// its button is dimmed (GridFeatureCheck avatar_picker).
    pub avatar_welcome: bool,
    /// The grid has a Destination Guide (given by the app): without one,
    /// its button is dimmed (GridFeatureCheck destination_guide).
    pub destinations: bool,
    /// Gaming mode is on (app/gaming_mode.rs).
    pub gaming_mode_active: bool,
    /// The windows the app opens itself, for their buttons' highlight.
    pub shown: Shown,
    /// "Show Friends Only" is on (FSRenderFriendsOnly).
    pub friends_only_active: bool,
    pub show_name_tags: bool,
    /// World › HUDs › Show HUDs is on (given by the app): the HUDs button
    /// lights while they are hidden.
    pub show_huds: bool,
    /// The interface is hidden (given by the app): its button, reached
    /// through a screen edge, lights and shows it again.
    pub interface_hidden: bool,
    pub movelock_status: String,
    /// The violet of the Grid status button's flash (0: none), given by
    /// the app on a new entry of the grid's status feed.
    pub grid_status_flash: f32,
    /// Where the favourites live (given by the app), for the Favorites
    /// button's menu, and the choice made there (taken by the app).
    pub favorites_access: crate::settings::FavoritesAccess,
    pub access_choice: Option<crate::settings::FavoritesAccess>,
    /// Whether nearby chat flashes the Conversations button (given by the
    /// app), for that button's menu, and the choice made there (taken by
    /// the app).
    pub flash_nearby: bool,
    pub conversations_menu: Option<crate::ui::chat::ButtonMenu>,
    pub has_open_ims: bool,
    pending: Option<Edit>,
    /// The window is open: the lock is set aside for the frame.
    lock_suspended: bool,
    /// true restores defaults, false clears all (Firestorm's confirmations).
    confirm: Option<bool>,
    /// The window's filter.
    search: String,
    category: Option<catalogue_view::Category>,
    advanced_catalogue: bool,
    menu_row_context: Option<commands::RowContext>,
    /// The inventory drag the bar follows (`items::carry_item`).
    item_carry: items::Carry,
    /// What the inventory answered the places of the items' buttons
    /// (`items::seek_items`).
    item_sought: items::Sought,
}

/// Built-in labels stay live when the language changes, including saved
/// buttons; a skin may rename a command, and keeps its name.
pub fn label(button: &ToolButton) -> &str {
    if button.command.starts_with(commands::PREFIX)
        && let Some(key) = button.tooltip.strip_prefix('@')
        && let Some(text) = aurora_i18n::lookup(key)
    {
        return text;
    }
    match catalogue::find(&button.command) {
        Some(command)
            if button.tooltip.is_empty()
                || aurora_i18n::available_languages().any(|(language, _)| button.tooltip == command.label_in(language)) =>
        {
            command.label()
        }
        _ => &button.tooltip,
    }
}

/// Whether Aurora runs the command (else its button is dimmed, with "Not
/// available in Aurora yet").
pub fn ready(command: &str) -> bool {
    catalogue::ready(command)
}

/// Every command of the window: the skin's, then the catalogue's, sorted by
/// their label (LLFloaterToybox::postBuild).
fn catalogue(layout: &Layout) -> Vec<ToolButton> {
    let mut buttons = layout.toolbar.clone();
    buttons.extend(Layout::default().toolbar);
    buttons.extend(COMMANDS.iter().map(|c| ToolButton {
        command: c.id.into(),
        icon: c.icon.into(),
        tooltip: String::new(),
    }));
    let mut seen = HashSet::new();
    buttons.retain(|b| seen.insert(b.command.clone()));
    buttons.sort_by_cached_key(|b| sort_key(label(b)));
    buttons
}

/// A label as the dictionary orders it: lower case, without accents
/// (LLFloaterToybox sorts with the language's collation).
fn sort_key(text: &str) -> String {
    let mut key = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => key.push('a'),
            'é' | 'è' | 'ê' | 'ë' => key.push('e'),
            'î' | 'ï' | 'í' | 'ì' => key.push('i'),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => key.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => key.push('u'),
            'ç' => key.push('c'),
            'ñ' => key.push('n'),
            'œ' => key.push_str("oe"),
            'æ' => key.push_str("ae"),
            '’' | '\'' => {}
            c => key.push(c),
        }
    }
    key
}

/// The pointer selects a boundary between buttons; use their real rectangles
/// instead of dividing the bar into equal slots.
fn insertion(rects: &[Rect], x: f32) -> usize {
    rects.iter().position(|r| x < r.center().x).unwrap_or(rects.len())
}

impl ToolbarUi {
    /// While the window is open, the lock is set aside (human request,
    /// 2026-11-26): the bar and its edits act as unlocked for the frame,
    /// and `restore_lock` puts it back once its edits are applied, before
    /// anything is saved.
    pub fn suspend_lock(&mut self, settings: &mut ToolbarSettings) {
        self.lock_suspended = self.open && settings.locked;
        if self.lock_suspended {
            settings.locked = false;
        }
    }

    /// The lock `suspend_lock` set aside, back: "Lock toolbar buttons"
    /// clicked meanwhile (which locked the frame's settings) unlocks them.
    pub fn restore_lock(&mut self, settings: &mut ToolbarSettings) {
        if std::mem::take(&mut self.lock_suspended) {
            settings.locked = !settings.locked;
        }
    }

    /// The lock as the user set it, while it is set aside too.
    fn lock_shown(&self, locked: bool) -> bool {
        locked != self.lock_suspended
    }

    /// The last rows of a button's right click and of a menu row's: the lock
    /// as saved, and the window, unless it is open already.
    fn shared_rows(&mut self, ui: &mut egui::Ui, p: &Palette, locked: bool) {
        if ui.min_rect().height() > 0.0 {
            menu::separator(ui, p);
        }
        let locked = self.lock_shown(locked);
        // no filled open lock among the Tabler icons: the outline one
        let icon = if locked { "lock-filled" } else { "lock-open" };
        if menu::check_closes_on(ui, p, icon, aurora_i18n::tr!("toolbar-lock"), locked) {
            self.pending = Some(Edit::Lock);
        }
        if !self.open && menu::item(ui, p, "layout-bottombar-filled", aurora_i18n::tr!("toolbar-title")) {
            super::widgets::open_floater(ui.ctx(), EDITOR_WINDOW, &mut self.open);
        }
    }

    /// Closed menus with no menu-command buttons need no per-frame traversal.
    pub fn needs_commands(&self, ctx: &egui::Context, settings: Option<&ToolbarSettings>) -> bool {
        self.open
            || egui::Popup::is_any_open(ctx)
            || commands::catalogue(ctx).entries.is_empty()
            || settings.is_some_and(|settings| {
                settings
                    .buttons
                    .iter()
                    .flatten()
                    .any(|button| button.command.starts_with(commands::PREFIX))
            })
    }

    /// What a button's right click offers of the button itself.
    fn action_options(&mut self, ui: &mut egui::Ui, p: &Palette, command: &str) {
        match command {
            "speak" => {
                if menu::item(ui, p, "microphone-filled", aurora_i18n::tr!("ui-bars-microphone-options")) {
                    self.voice_options = true;
                }
            }
            "movelock" | "move_lock" => {
                if menu::item(ui, p, "lock-cog", aurora_i18n::tr!("movelock-options")) {
                    self.movelock_options = true;
                }
            }
            // open the window, leave nearby chat out of its flash
            "conversations" => {
                if let Some(choice) = super::chat::button_menu(ui, p, self.flash_nearby, self.has_open_ims) {
                    self.conversations_menu = Some(choice);
                }
            }
            // where the favourites live
            "favorites" => {
                if let Some(access) = super::bars::favorites::access_choice(ui, p, self.favorites_access) {
                    self.access_choice = Some(access);
                }
            }
            _ => {}
        }
    }

    /// A button of the bar: its right click, and the drag that moves it.
    /// Locked, neither moves nor removes it, and no row says so (human
    /// request, 2026-11-29).
    pub fn button(&mut self, response: &Response, button: &ToolButton, p: &Palette, locked: bool) {
        // Buttons such as Favorites also own a left-click dropdown.
        menu::context_menu_of_button(response, p, |ui| {
            self.action_options(ui, p, &button.command);
            if !locked {
                if ui.min_rect().height() > 0.0 {
                    menu::separator(ui, p);
                }
                if menu::item(ui, p, "trash-filled", aurora_i18n::tr!("toolbar-remove")) {
                    self.pending = Some(Edit::Remove(button.command.clone()));
                }
            }
            self.shared_rows(ui, p, locked);
        });
        self.drag_source(response, button, true, locked);
    }

    fn drag_source(&self, response: &Response, button: &ToolButton, from_bar: bool, locked: bool) {
        if !locked && response.drag_started_by(egui::PointerButton::Primary) {
            response.dnd_set_drag_payload(Drag {
                button: button.clone(),
                from_bar,
            });
        }
    }

    /// Whether a toolbar button is being dragged, or an inventory item that
    /// makes one (`items`): the empty bar shows where it can go
    /// (LLToolBarView::draw, isToolDragged).
    pub fn dragging(ctx: &egui::Context) -> bool {
        Self::carried(ctx).is_some()
    }

    /// The button a drag carries to the bar: its own drag, or the inventory
    /// item that makes a button (`items`).
    fn carried(ctx: &egui::Context) -> Option<Arc<Drag>> {
        egui::DragAndDrop::payload::<Drag>(ctx).or_else(|| items::cargo(ctx))
    }

    /// `bar` is the glass of the bar, whose buttons stand at `rects`: while
    /// a button is dragged over it, or close to it, a line shows where it
    /// would go; released there, it goes there. Called in the bar's own
    /// layer, whose points the rectangles are in.
    pub fn drop_zone(&mut self, ui: &egui::Ui, p: &Palette, bar: Rect, rects: &[Rect], locked: bool) {
        let ctx = ui.ctx();
        let Some(drag) = Self::carried(ctx).filter(|_| !locked) else {
            return;
        };
        let zone = ui.interact(bar.expand(NEAR), Id::unique("toolbar_drop"), egui::Sense::hover());
        let Some(pos) = bar_scale::pointer_in(ctx, ui.layer_id()).filter(|_| zone.contains_pointer()) else {
            return;
        };
        items::claim(ctx);
        let rank = insertion(rects, pos.x);
        let x = match (rank.checked_sub(1).and_then(|before| rects.get(before)), rects.get(rank)) {
            (Some(left), Some(right)) => (left.right() + right.left()) / 2.0,
            (Some(left), None) => left.right() + 1.0,
            (None, Some(right)) => right.left() - 1.0,
            (None, None) => bar.center().x,
        };
        ui.painter().vline(x, bar.shrink(3.0).y_range(), Stroke::new(2.0, p.violet_light));
        if ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
            self.pending = Some(Edit::Insert(drag.button.clone(), rank));
            egui::DragAndDrop::clear_payload(ctx);
        }
    }

    /// Whether letting go of `drag` here removes its button: it left the bar
    /// for the world or for the window it came from. Out of the viewer, it
    /// stays.
    fn removal(&self, ctx: &egui::Context, drag: &Drag) -> bool {
        let Some(pos) = ctx
            .pointer_interact_pos()
            .filter(|pos| drag.from_bar && ctx.content_rect().contains(*pos))
        else {
            return false;
        };
        if ctx
            .read_response(Id::unique("toolbar_drop"))
            .is_some_and(|zone| zone.contains_pointer())
        {
            return false;
        }
        let over = ctx.layer_id_at(pos);
        over.is_none_or(|layer| layer == egui::LayerId::background() || layer.id == Id::unique(EDITOR_WINDOW))
    }

    /// After the bar: the window, the right click of a menu row, and the
    /// button on its way.
    pub(crate) fn show(&mut self, ctx: &egui::Context, p: &Palette, layout: &Layout, settings: &ToolbarSettings) {
        self.window(ctx, p, layout, settings);
        self.show_row_context(ctx, p, layout, settings);
        // (an inventory item let go elsewhere is the world's, or nobody's,
        // and the inventory's own drag follows the pointer)
        let Some(drag) = egui::DragAndDrop::payload::<Drag>(ctx) else {
            return;
        };
        let removing = self.pending.is_none() && self.removal(ctx, &drag);
        if removing && ctx.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
            self.pending = Some(Edit::Remove(drag.button.command.clone()));
            egui::DragAndDrop::clear_payload(ctx);
            return;
        }
        editor::ghost(ctx, p, &drag.button, removing);
    }

    /// Save once for a real edit, never on hover, during dragging or on a
    /// no-op.
    pub fn commit(&mut self, layout: &Layout, settings: &mut ToolbarSettings) -> bool {
        let Some(edit) = self.pending.take() else { return false };
        if settings.locked && !matches!(edit, Edit::Lock) {
            return false;
        }
        let changed = match edit {
            Edit::Insert(button, rank) => {
                let before = settings.buttons(layout);
                let mut buttons = before.to_vec();
                let mut rank = rank.min(buttons.len());
                let button = match buttons.iter().position(|b| b.command == button.command) {
                    // moved: the rank counted it where it was
                    Some(at) => {
                        rank -= usize::from(at < rank);
                        buttons.remove(at)
                    }
                    None => button,
                };
                buttons.insert(rank, button);
                let changed = buttons != before;
                if changed {
                    settings.buttons = Some(buttons);
                }
                changed
            }
            Edit::Remove(command) => {
                let mut buttons = settings.buttons(layout).to_vec();
                let count = buttons.len();
                buttons.retain(|button| button.command != command);
                let changed = buttons.len() != count;
                if changed {
                    settings.buttons = Some(buttons);
                }
                changed
            }
            Edit::Restore => settings.buttons.take().is_some(),
            Edit::Clear => {
                let changed = !settings.buttons(layout).is_empty();
                settings.buttons = Some(Vec::new());
                changed
            }
            Edit::Lock => {
                settings.locked = !settings.locked;
                true
            }
        };
        if changed {
            items::reconcile(settings);
        }
        changed
    }
}

pub(crate) use editor::WINDOW as EDITOR_WINDOW;

#[cfg(test)]
mod tests;
