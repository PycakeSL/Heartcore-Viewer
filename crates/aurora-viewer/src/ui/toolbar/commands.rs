//! Capture the main menu's explicitly named commands and dispatch through its
//! original handlers. Moving a command never copies its permission checks or
//! action logic. Collection has no input and execution activates one enabled row.

use std::cell::RefCell;
use std::sync::Arc;

use egui::{Id, Response, Ui};

use super::{Edit, ToolbarSettings, ToolbarUi, catalogue_view};
use crate::theme::Palette;
use crate::ui::{
    menu,
    skin::{Layout, ToolButton},
};

pub const PREFIX: &str = "menu:";

#[derive(Clone, Debug)]
pub struct Entry {
    pub button: ToolButton,
    pub parent: String,
    pub group: bool,
    pub info: bool,
    pub separator: bool,
    pub enabled: bool,
    pub checked: Option<bool>,
    /// The keys of the row's shortcut, as the menu writes them at its right
    /// end (the Legacy Viewer's menus do too); empty without one.
    pub keys: String,
}

#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub entries: Vec<Entry>,
    /// The labels of the rows the scan met under an id another row already
    /// holds: a row drawn without a key of its own (`menu::command`,
    /// `menu::identified`) takes the id of the menu it sits in. The main
    /// menu is drawn from the entries, so such a row never shows there.
    /// Empty when every row is named (the bars' tests check it).
    pub unnamed: Vec<String>,
}

impl Catalogue {
    pub fn find(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.button.command == id)
    }

    /// The rows of the menu `parent` ("" for the main menu itself).
    pub fn children(&self, parent: &str) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |entry| entry.parent == parent)
    }
}

#[derive(Default)]
struct Session {
    path: Vec<String>,
    catalogue: Catalogue,
    target: Option<String>,
    fired: bool,
    disabled: usize,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

pub fn scanning() -> bool {
    SESSION.with_borrow(Option::is_some)
}

/// Explicit keys are independent of translated labels and source line numbers.
pub fn identified<R>(ui: &mut Ui, key: impl AsRef<str>, body: impl FnOnce(&mut Ui) -> R) -> R {
    SESSION.with_borrow_mut(|session| {
        if let Some(session) = session {
            session.path.push(key.as_ref().to_owned());
        }
    });
    let result = body(ui);
    SESSION.with_borrow_mut(|session| {
        if let Some(session) = session {
            session.path.pop();
        }
    });
    result
}

pub fn scope(ui: &mut Ui, target: Option<String>, body: impl FnOnce(&mut Ui)) -> Catalogue {
    SESSION.with_borrow_mut(|session| {
        *session = Some(Session {
            target,
            ..Default::default()
        })
    });
    body(ui);
    SESSION.with_borrow_mut(|session| session.take().map(|session| session.catalogue).unwrap_or_default())
}

/// Synthetic responses never receive pointer/keyboard input from the hidden UI.
pub fn row(ui: &Ui, icon: &str, label: &str, enabled: bool, group: bool, checked: Option<bool>, keys: &str) -> Response {
    let (id, clicked) = SESSION.with_borrow_mut(|session| {
        let Some(session) = session else { return (String::new(), false) };
        let id = format!("{PREFIX}{}", session.path.join("/"));
        let parent = session.path[..session.path.len().saturating_sub(1)].join("/");
        let parent = if parent.is_empty() { parent } else { format!("{PREFIX}{parent}") };
        let enabled = enabled && session.disabled == 0;
        let tooltip = aurora_i18n::key_of(label).map_or_else(|| label.to_owned(), |key| format!("@{key}"));
        let held = session.catalogue.entries.iter().find(|entry| entry.button.command == id);
        if let Some(held) = held {
            // (the same row met again keeps its entry; another row is lost)
            if held.button.tooltip != tooltip && !session.catalogue.unnamed.contains(&tooltip) {
                session.catalogue.unnamed.push(tooltip);
            }
        } else if !session.path.is_empty() {
            session.catalogue.entries.push(Entry {
                button: ToolButton {
                    command: id.clone(),
                    icon: icon.to_owned(),
                    tooltip,
                },
                parent,
                group,
                info: false,
                separator: false,
                enabled,
                checked,
                keys: keys.to_owned(),
            });
        }
        let clicked = enabled && !group && !session.fired && session.target.as_ref() == Some(&id);
        session.fired |= clicked;
        (id, clicked)
    });
    let mut response = ui.interact(egui::Rect::NOTHING, Id::unique(("menu_command_scan", id)), egui::Sense::hover());
    if clicked {
        response.flags.insert(egui::response::Flags::FAKE_PRIMARY_CLICKED);
    }
    response
}

pub fn information(icon: &str, label: &str, separator: bool) {
    SESSION.with_borrow_mut(|session| {
        let Some(session) = session else { return };
        let parent = format!("{PREFIX}{}", session.path.join("/"));
        let parent = if session.path.is_empty() { String::new() } else { parent };
        let count = session
            .catalogue
            .entries
            .iter()
            .filter(|entry| entry.parent == parent && (entry.info || entry.separator))
            .count();
        session.catalogue.entries.push(Entry {
            button: ToolButton {
                command: format!("{parent}/__decoration-{count}"),
                icon: icon.into(),
                tooltip: aurora_i18n::key_of(label).map_or_else(|| label.to_owned(), |key| format!("@{key}")),
            },
            parent,
            group: false,
            info: !separator,
            separator,
            enabled: false,
            checked: None,
            keys: String::new(),
        });
    });
}

pub fn descend(ui: &mut Ui, enabled: bool, body: impl FnOnce(&mut Ui)) {
    SESSION.with_borrow_mut(|session| {
        if !enabled && let Some(session) = session {
            session.disabled += 1;
        }
    });
    body(ui);
    SESSION.with_borrow_mut(|session| {
        if !enabled && let Some(session) = session {
            session.disabled -= 1;
        }
    });
}

fn catalogue_id() -> Id {
    Id::unique("main_menu_command_catalogue")
}
fn request_id() -> Id {
    Id::unique("main_menu_command_request")
}

pub fn publish(ctx: &egui::Context, catalogue: Catalogue) {
    ctx.data_mut(|data| data.insert_temp(catalogue_id(), Arc::new(catalogue)));
}

pub fn catalogue(ctx: &egui::Context) -> Arc<Catalogue> {
    ctx.data(|data| data.get_temp::<Arc<Catalogue>>(catalogue_id())).unwrap_or_default()
}

pub fn request(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|data| data.insert_temp(request_id(), id.to_owned()));
}

pub fn take_request(ctx: &egui::Context) -> Option<String> {
    ctx.data_mut(|data| data.remove_temp::<String>(request_id()))
}

pub fn available(ctx: &egui::Context, command: &str) -> bool {
    catalogue(ctx).find(command).is_some_and(|entry| entry.enabled)
}

pub fn checked(ctx: &egui::Context, command: &str) -> bool {
    catalogue(ctx).find(command).and_then(|entry| entry.checked).unwrap_or(false)
}

/// The rows of the menu `parent`. Unlocked, they are dragged to the toolbar;
/// their right click adds them to it, or removes them.
pub fn show(ui: &mut Ui, p: &Palette, toolbar: &mut ToolbarUi, settings: &ToolbarSettings, parent: &str) {
    let catalogue = catalogue(ui.ctx());
    show_children(ui, p, toolbar, settings, &catalogue, parent);
}

fn show_children(ui: &mut Ui, p: &Palette, toolbar: &mut ToolbarUi, settings: &ToolbarSettings, catalogue: &Catalogue, parent: &str) {
    for entry in catalogue.children(parent) {
        if entry.separator {
            menu::separator(ui, p);
            continue;
        }
        let button = &entry.button;
        let label = super::label(button);
        if entry.info {
            menu::info(ui, p, &button.icon, label);
            continue;
        }
        let response = if entry.group {
            menu::command_submenu(ui, p, &button.icon, label, true, |ui| {
                show_children(ui, p, toolbar, settings, catalogue, &button.command);
            })
            .interact(egui::Sense::click_and_drag())
        } else {
            menu::command_row(
                ui,
                p,
                &button.icon,
                label,
                entry.enabled,
                entry.checked,
                !settings.locked,
                &entry.keys,
            )
        };
        ui.ctx()
            .data_mut(|data| data.insert_temp(Id::unique(("main_menu_entry", &button.command)), response.rect));
        toolbar.menu_row(&response, button, settings.locked);
        if !entry.group && response.clicked() && entry.enabled {
            request(ui.ctx(), &button.command);
            ui.close();
        }
    }
}

/// The button a menu row makes: the toolbar command it stands for
/// (LLToolBarView::hasCommand), directly or through its alias, else the
/// row's own. None for a command that is never a button.
fn button_of(row: &ToolButton) -> Option<ToolButton> {
    if super::retired(&row.command) {
        return None;
    }
    let Some(command) = catalogue_view::alias(&row.command).and_then(super::command) else {
        return Some(row.clone());
    };
    command.ready.then(|| ToolButton {
        command: command.id.into(),
        icon: command.icon.into(),
        tooltip: String::new(),
    })
}

/// The right click of a menu row, while open.
#[derive(Clone)]
pub(super) struct RowContext {
    button: ToolButton,
    pos: egui::Pos2,
    frame: u64,
}

impl ToolbarUi {
    /// A row of the main menu: its right click, and the drag that takes it
    /// to the toolbar.
    fn menu_row(&mut self, response: &Response, row: &ToolButton, locked: bool) {
        let ctx = &response.ctx;
        if response.secondary_clicked() {
            self.menu_row_context = Some(RowContext {
                button: row.clone(),
                // on the screen: the menu it is made in may be at the bars' scale
                pos: crate::ui::bar_scale::layer_rect_on_screen(
                    ctx,
                    response.layer_id,
                    egui::Rect::from_pos(response.interact_pointer_pos().unwrap_or(response.rect.left_bottom())),
                )
                .min,
                frame: ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT),
            });
        } else if response.hovered()
            && self
                .menu_row_context
                .as_ref()
                .is_some_and(|context| context.button.command != row.command)
        {
            // the menu behind follows the pointer to another row or submenu:
            // the context of the row left behind closes instead of staying
            // open, then hidden under that submenu
            self.menu_row_context = None;
            ctx.request_repaint();
        }
        if let Some(button) = button_of(row) {
            self.drag_source(response, &button, false, locked);
        }
    }

    pub(super) fn show_row_context(&mut self, ctx: &egui::Context, p: &Palette, layout: &Layout, settings: &ToolbarSettings) {
        let Some(context) = self.menu_row_context.clone() else {
            return;
        };
        let mut open = true;
        menu::popup_at(ctx, Id::unique("toolbar_menu_row_context"), context.pos, &mut open, p, |ui| {
            // locked, the row is gone rather than greyed (human request, 2026-11-29)
            if let Some(button) = button_of(&context.button).filter(|_| !settings.locked) {
                // a row dragged there before its command had a button of its own
                let placed = [&button.command, &context.button.command]
                    .into_iter()
                    .find(|command| settings.placed(command, layout));
                let (icon, text) = match placed {
                    Some(_) => ("trash-filled", aurora_i18n::tr!("toolbar-remove-from-menu")),
                    None => ("plus", aurora_i18n::tr!("toolbar-add-from-menu")),
                };
                if menu::item(ui, p, icon, text) {
                    self.pending = Some(match placed {
                        Some(command) => Edit::Remove(command.clone()),
                        None => Edit::Insert(button, usize::MAX),
                    });
                }
            }
            self.shared_rows(ui, p, settings.locked);
        });
        // the right click on another row that closed it opened that row's
        if !open && context.frame != ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT) {
            self.menu_row_context = None;
        }
    }
}
