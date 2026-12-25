//! The build window's options, side settings and button bars.

use super::{common, compact, floaters};
use crate::build::{
    BuildSettings, BuildTool, EditMode, Mods, Tool,
    layout::{Item, OPTIONS, Panel, SECTIONS, SETTINGS, TOOLS},
};
use crate::theme::Palette;
use crate::ui::widgets;
use crate::world::World;
use egui::{Rect, RichText, Vec2};

#[derive(Default)]
pub struct State {
    /// The side settings are shown.
    pub open: bool,
    /// The options' height, measured at the current width with its wrapped
    /// labels.
    pub footer_height: Option<f32>,
    /// Where each item was drawn this frame.
    #[cfg(test)]
    pub targets: Vec<(Item, Panel, Rect)>,
}

pub(super) fn title(item: Item) -> &'static str {
    match item {
        Item::MoveMode => aurora_i18n::tr!("build-compact-mode-move"),
        Item::RotateMode => aurora_i18n::tr!("build-compact-mode-rotate"),
        Item::StretchMode => aurora_i18n::tr!("build-compact-mode-stretch"),
        Item::AlignMode => aurora_i18n::tr!("build-compact-mode-align"),
        Item::Face => aurora_i18n::tr!("build-compact-select-face"),
        Item::StretchTextures => aurora_i18n::tr!("build-compact-stretch-textures"),
        Item::Linked => aurora_i18n::tr!("build-compact-linked"),
        Item::ScaleBoth => aurora_i18n::tr!("build-compact-both-sides"),
        Item::RootAxis => aurora_i18n::tr!("build-compact-root-axis"),
        Item::Snap => aurora_i18n::tr!("build-snap"),
        Item::Highlight => aurora_i18n::tr!("build-compact-highlight"),
        Item::Probes => aurora_i18n::tr!("build-compact-probes"),
        Item::OwnedOnly => aurora_i18n::tr!("build-compact-owned-only"),
        Item::MovableOnly => aurora_i18n::tr!("build-compact-movable-only"),
        Item::Surrounding => aurora_i18n::tr!("build-compact-surrounding"),
        Item::ShowDetailedSelection => aurora_i18n::tr!("build-show-detailed-selection"),
        Item::OccludeSelection => aurora_i18n::tr!("build-occlude-selection"),
        Item::LandGroup => aurora_i18n::tr!("rez-under-land-group"),
        Item::FollowEdit => aurora_i18n::tr!("build-ui-tools-follow-edit-object"),
        Item::WheelOnHover => aurora_i18n::tr!("build-wheel-on-hover"),
        Item::General => aurora_i18n::tr!("build-compact-general"),
        Item::Shape => aurora_i18n::tr!("build-compact-shape"),
        Item::Materials => aurora_i18n::tr!("build-compact-materials"),
        Item::Features => aurora_i18n::tr!("build-compact-features"),
        Item::Contents => aurora_i18n::tr!("build-compact-contents"),
        Item::Camera => aurora_i18n::tr!("build-compact-camera"),
        Item::Grab => aurora_i18n::tr!("build-compact-grab"),
        Item::Edit => aurora_i18n::tr!("common-edit"),
        Item::Create => aurora_i18n::tr!("build-compact-create"),
        Item::Land => aurora_i18n::tr!("build-compact-land"),
    }
}

pub(super) fn section(item: Item) -> Option<usize> {
    match item {
        Item::General => Some(6),
        Item::Shape => Some(5),
        Item::Materials => Some(3),
        Item::Features => Some(2),
        Item::Contents => Some(4),
        _ => None,
    }
}
pub(super) fn mode(item: Item) -> Option<Tool> {
    match item {
        Item::Camera => Some(Tool::Focus),
        Item::Grab => Some(Tool::Grab),
        Item::Edit => Some(Tool::Edit),
        Item::Create => Some(Tool::Create),
        Item::Land => Some(Tool::Land),
        _ => None,
    }
}

fn manipulation_mode(item: Item) -> Option<EditMode> {
    match item {
        Item::MoveMode => Some(EditMode::Move),
        Item::RotateMode => Some(EditMode::Rotate),
        Item::StretchMode => Some(EditMode::Stretch),
        Item::AlignMode => Some(EditMode::Align),
        _ => None,
    }
}
pub(super) fn icon(item: Item) -> &'static str {
    match item {
        Item::General => "info-circle-filled",
        Item::Shape => "box",
        Item::Materials => "paint-filled",
        Item::Features => "adjustments-filled",
        Item::Contents => "folder-filled",
        Item::Camera => "zoom-filled",
        Item::Grab => "hand-grab",
        Item::Edit => "pointer-filled",
        Item::Create => "wand",
        Item::Land => "mountain-filled",
        _ => "arrows-move",
    }
}

/// The build settings panel opened or closed: the gear under UUID in the
/// Aurora window's header.
pub(super) fn toggle_settings(tool: &mut BuildTool) {
    tool.ui.layout.open = !tool.ui.layout.open;
}

/// A line of its own height, cut at its edges.
fn line(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, height: f32) -> (egui::Ui, Rect) {
    let rect = ui
        .allocate_exact_size(Vec2::new(ui.available_width(), height), egui::Sense::hover())
        .0;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("layout-row", salt))
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(ui.clip_rect().intersect(rect));
    child.spacing_mut().item_spacing.x = 3.0;
    (child, rect)
}

/// The option `item` on its line, in the option columns or the side settings.
#[allow(clippy::too_many_arguments)]
fn row(
    ui: &mut egui::Ui,
    p: &Palette,
    tool: &mut BuildTool,
    world: &mut World,
    s: &mut BuildSettings,
    mods: Mods,
    item: Item,
    panel: Panel,
) {
    let height = if panel == Panel::Settings {
        24.0
    } else if item == Item::Snap {
        widgets::TEXT_BUTTON_HEIGHT
    } else {
        let padding = ui.spacing().icon_width + ui.spacing().icon_spacing;
        let width = (ui.available_width() - padding).max(1.0);
        let text = RichText::new(title(item)).size(common::BODY);
        let height = egui::WidgetText::from(text)
            .into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Button)
            .size()
            .y;
        height.max(widgets::TEXT_BUTTON_HEIGHT)
    };
    let (mut child, _rect) = line(ui, item, height);
    if panel == Panel::Options {
        child.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        child.spacing_mut().interact_size.y = widgets::TEXT_BUTTON_HEIGHT;
    } else {
        child.spacing_mut().interact_size.y = 22.0;
    }
    control(&mut child, p, tool, world, s, mods, item, panel);
    #[cfg(test)]
    tool.ui.layout.targets.push((item, panel, _rect.intersect(ui.clip_rect())));
}

/// The button `item` of a bar: a section, or a tool.
fn bar_button(ui: &mut egui::Ui, p: &Palette, tool: &mut BuildTool, world: &mut World, s: &mut BuildSettings, mods: Mods, item: Item) {
    let active = section(item).is_some_and(|tab| tool.main_tool() == Some(Tool::Edit) && tool.tab == tab)
        // Camera, Move, Create and Land: their window is shown; Edit: the
        // tool in use
        || mode(item).is_some_and(|mode| {
            if mode == Tool::Edit {
                tool.tool == mode
            } else {
                tool.tool_window_open(mode)
            }
        });
    // the second section, lit at half (second_tab.rs)
    let second = section(item).is_some_and(|tab| super::second_tab::shown(tool) == Some(tab));
    let response = compact::navigation_button(ui, p, icon(item), title(item), active || second, second, BAR_BUTTON);
    if response.clicked() {
        if let Some(tab) = section(item) {
            if tool.tool != Tool::Edit {
                tool.set_tool(Tool::Edit);
            }
            super::second_tab::click(tool, tab, mods.shift);
        } else if let Some(mode) = mode(item) {
            if mode == Tool::Edit {
                tool.activate(mode);
            } else {
                // a window of its own, opened or closed
                let can_build = world.rlva_can_build();
                tool.bar_click(Some(mode), true, can_build, world, s);
            }
        }
    }
    // Inventory held over a section's button opens that section (the build
    // floater's open_tabs_on_drag_and_drop, floater_tools.xml).
    if let Some(tab) = section(item)
        && crate::ui::inventory::drag::navigation::tab_held_over(ui, response.rect, egui::Id::unique("build-drag-open").with(tab))
    {
        if tool.tool != Tool::Edit {
            tool.set_tool(Tool::Edit);
        }
        tool.tab = tab;
    }
}

fn compact_snap(ui: &mut egui::Ui, p: &Palette, s: &mut BuildSettings) {
    use crate::build::SnapMode;
    ui.spacing_mut().item_spacing.x = 2.0;
    let mut enabled = s.snap_mode() != SnapMode::Off;
    if widgets::checkbox(ui, p, &mut enabled, RichText::new(title(Item::Snap)).size(common::BODY)).changed() {
        s.set_snap_enabled(enabled);
    }
    let preferred = s.snap_choice();
    for (index, (mode, label)) in [
        (SnapMode::Grid, aurora_i18n::tr!("build-snap-grid")),
        (SnapMode::Objects, aurora_i18n::tr!("build-snap-objects")),
    ]
    .into_iter()
    .enumerate()
    {
        ui.label(RichText::new(if index == 0 { "-" } else { "/" }).size(common::BODY).color(p.muted));
        let selected = enabled && preferred == mode;
        let text = RichText::new(label).size(common::BODY);
        let text = if selected {
            text.strong().underline().color(p.violet_light)
        } else {
            text.color(p.muted)
        };
        let response = ui
            .add(egui::Label::new(text).truncate().sense(egui::Sense::click()))
            .on_hover_text(label)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, label));
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::unique(("build_snap_choice", index)), response.rect));
        #[cfg(not(test))]
        let _ = index;
        if response.clicked() {
            s.set_snap_mode(mode);
            ui.ctx().request_repaint();
        }
    }
}

fn snap_placement(ui: &mut egui::Ui, p: &Palette, tool: &mut BuildTool, world: &World, s: &mut BuildSettings) {
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let kind = if tool.place.active {
                widgets::ActionKind::Primary
            } else {
                widgets::ActionKind::Flat
            };
            let label = aurora_i18n::tr!("build-place");
            if widgets::action_button_if(
                ui,
                p,
                "box-align-bottom-filled",
                label,
                kind,
                Vec2::new(0.0, 22.0),
                tool.can_place(world),
            )
            .on_hover_text(aurora_i18n::tr!("build-place-tip"))
            .clicked()
            {
                tool.toggle_place(world);
            }
            // its distance off the surface
            ui.add_space((ui.available_width() - 136.0).max(4.0));
            ui.label(RichText::new(aurora_i18n::tr!("build-place-offset")).size(common::BODY))
                .on_hover_text(aurora_i18n::tr!("build-place-offset-tip"));
            ui.add_space((ui.available_width() - 70.0).max(4.0));
            common::spin(ui, &mut s.place_offset, 0.01, -10.0..=10.0, 3, 64.0, false);
        },
    );
    // Keep rotation, or Auto rotate onto a chosen side
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 24.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let options = [
                (aurora_i18n::tr!("build-place-keep"), true),
                (aurora_i18n::tr!("build-place-rotate"), true),
            ];
            let mut selected = usize::from(s.place_rotate);
            ui.scope(|ui| {
                if widgets::segmented(ui, p, &mut selected, &options) {
                    s.place_rotate = selected == 1;
                }
            })
            .response
            .on_hover_text(aurora_i18n::tr!("build-place-rotate-tip"));
            let sides: Vec<(&str, crate::build::place::Side)> =
                crate::build::place::Side::ALL.iter().map(|side| (side.label(), *side)).collect();
            ui.add_space((ui.available_width() - 96.0).max(4.0));
            ui.scope(|ui| {
                if let Some(side) = common::combo(ui, "place-side", Some(s.place_side), &sides, 90.0, s.place_rotate) {
                    s.place_side = side;
                }
            })
            .response
            .on_hover_text(aurora_i18n::tr!("build-place-side-tip"));
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn control(
    ui: &mut egui::Ui,
    p: &Palette,
    tool: &mut BuildTool,
    world: &mut World,
    s: &mut BuildSettings,
    mods: Mods,
    item: Item,
    panel: Panel,
) {
    if let Some(mode) = manipulation_mode(item) {
        let size = Vec2::new(ui.available_width(), ui.available_height().max(widgets::TEXT_BUTTON_HEIGHT));
        compact::manipulation_choice(ui, p, tool, world, s, mods, mode, size);
        return;
    }
    if item == Item::Snap {
        compact_snap(ui, p, s);
        return;
    }
    let mut value = match item {
        Item::Face => tool.edit_mode == EditMode::Face,
        Item::Linked => s.edit_linked,
        Item::StretchTextures => s.scale_stretch_textures,
        Item::ScaleBoth => s.scale_uniform,
        Item::RootAxis => s.actual_root,
        Item::Highlight => s.show_highlight,
        Item::Probes => s.select_probes,
        Item::OwnedOnly => s.select_owned_only,
        Item::MovableOnly => s.select_movable_only,
        Item::Surrounding => s.select_surrounding,
        Item::ShowDetailedSelection => s.show_detailed_selection && tool.wireframe_supported,
        Item::OccludeSelection => s.occlude_selection,
        Item::LandGroup => s.rez_under_land_group,
        Item::FollowEdit => s.follow_edit_object,
        Item::WheelOnHover => s.wheel_on_hover,
        _ => return,
    };
    let compact_footer = panel == Panel::Options;
    let width = ui.available_width();
    let height = if compact_footer {
        ui.available_height().max(widgets::TEXT_BUTTON_HEIGHT)
    } else {
        22.0
    };
    // Aurora: "Edit linked parts", once on, reads "Link n" with its ◄ ►,
    // in place of the footer's link selector (the human's trial,
    // 2026-11-22); the row keeps its height
    let link = (item == Item::Linked && value).then(|| tool.selected_link_number(world));
    ui.allocate_ui_with_layout(Vec2::new(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        let label = match link {
            Some(number) => aurora_i18n::tr!(
                "build-compact-link-value",
                number = number.map_or_else(|| "-".to_string(), |n| n.to_string())
            ),
            None => title(item).to_string(),
        };
        if item == Item::ShowDetailedSelection && !tool.wireframe_supported {
            ui.disable();
        }
        let response = widgets::checkbox(ui, p, &mut value, RichText::new(label).size(common::BODY));
        let response = match item {
            Item::ShowDetailedSelection if !tool.wireframe_supported => {
                response.on_disabled_hover_text(aurora_i18n::tr!("build-selection-wireframe-unavailable"))
            }
            Item::ShowDetailedSelection => response.on_hover_text(aurora_i18n::tr!("build-show-detailed-selection-tip")),
            Item::OccludeSelection => response.on_hover_text(aurora_i18n::tr!("build-occlude-selection-tip")),
            _ => response,
        };
        if let Some(number) = link {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for next in [true, false] {
                    let arrow = widgets::action_button_if(
                        ui,
                        p,
                        if next { "caret-right-filled" } else { "caret-left-filled" },
                        "",
                        widgets::ActionKind::Flat,
                        Vec2::splat(LINK_ARROW),
                        number.is_some(),
                    )
                    .on_hover_text(if next {
                        aurora_i18n::tr!("build-compact-next")
                    } else {
                        aurora_i18n::tr!("build-compact-previous")
                    });
                    #[cfg(test)]
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(egui::Id::unique(("build_link_arrow", next)), arrow.rect));
                    if arrow.clicked() {
                        tool.select_next_link(world, s, next, mods.shift);
                    }
                }
            });
        }
        if response.changed() {
            match item {
                Item::Face => tool.set_edit_mode(world, s, if value { EditMode::Face } else { EditMode::Move }),
                Item::Linked => tool.set_edit_linked(world, s, value),
                Item::StretchTextures => s.scale_stretch_textures = value,
                Item::ScaleBoth => s.scale_uniform = value,
                Item::RootAxis => s.actual_root = value,
                Item::Highlight => s.show_highlight = value,
                Item::Probes => s.select_probes = value,
                Item::OwnedOnly => s.select_owned_only = value,
                Item::MovableOnly => s.select_movable_only = value,
                Item::Surrounding => s.select_surrounding = value,
                Item::ShowDetailedSelection => s.show_detailed_selection = value,
                Item::OccludeSelection => s.occlude_selection = value,
                Item::LandGroup => s.rez_under_land_group = value,
                Item::FollowEdit => s.follow_edit_object = value,
                Item::WheelOnHover => s.wheel_on_hover = value,
                _ => {}
            }
        }
    });
}

/// The ◄ ► of the face selector.
pub(super) const NAV_ARROW: f32 = widgets::TEXT_BUTTON_HEIGHT;
/// The ◄ ► of "Link n" in its option row.
const LINK_ARROW: f32 = 18.0;
/// Global / Local / Reference and the face buttons beside them.
pub(super) const FOOTER_BUTTON: f32 = 26.0;
/// The face buttons at their full size, with their arrows.
pub(super) const FACE_SELECTOR: f32 = 2.0 * NAV_ARROW + 4.0 + crate::build::face_buttons::FACE_BUTTONS as f32 * (FOOTER_BUTTON + 2.0) - 2.0;

/// The footer's face selector: ◄, the face buttons, ►.
pub(super) fn face_navigation(
    ui: &mut egui::Ui,
    p: &Palette,
    tool: &mut BuildTool,
    world: &mut World,
    edit_linked: bool,
    mods: Mods,
    width: f32,
) {
    // the face arrows step faces wherever the face buttons pick them
    let enabled = !tool.selection.is_empty() && tool.face_picking();
    // as tall as Global / Local / Reference beside them (the human's
    // request, 2026-11-22)
    let height = FOOTER_BUTTON;
    let response = ui.allocate_ui_with_layout(Vec2::new(width, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().interact_size.y = widgets::TEXT_BUTTON_HEIGHT;
        for next in [false, true] {
            if next {
                face_buttons(
                    ui,
                    p,
                    tool,
                    world,
                    mods,
                    Vec2::new((width - 2.0 * NAV_ARROW - 4.0).max(1.0), height),
                );
            }
            if widgets::action_button_if(
                ui,
                p,
                if next { "caret-right-filled" } else { "caret-left-filled" },
                "",
                widgets::ActionKind::Flat,
                Vec2::new(NAV_ARROW, height),
                enabled,
            )
            .on_hover_text(if next {
                aurora_i18n::tr!("build-compact-next")
            } else {
                aurora_i18n::tr!("build-compact-previous")
            })
            .clicked()
            {
                tool.select_next_face(world, edit_linked, next, mods.shift);
            }
        }
    });
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::unique(("build_part_navigation", Item::Face)), response.response.rect));
    #[cfg(not(test))]
    let _ = response;
}

/// The face buttons 0 to 8 (`build::face_buttons`), in place of the face
/// number between ◄ ►, in both window styles: greyed in Align, under the
/// other tools and for a face no selected prim has.
pub(super) fn face_buttons(ui: &mut egui::Ui, p: &Palette, tool: &mut BuildTool, world: &mut World, mods: Mods, size: Vec2) {
    use crate::build::face_buttons::FaceButton;
    let active = tool.face_picking() && !tool.selection.is_empty();
    let states = tool.face_buttons(world).map(|state| match state {
        _ if !active => widgets::IndexState::Disabled,
        FaceButton::Absent => widgets::IndexState::Disabled,
        FaceButton::Off => widgets::IndexState::Off,
        FaceButton::Mixed => widgets::IndexState::Mixed,
        FaceButton::On => widgets::IndexState::On,
    });
    let (clicked, rects) = widgets::index_buttons(ui, p, size, &states, |face| {
        aurora_i18n::tr!("build-face-button", number = face.to_string())
    });
    if let Some(face) = clicked {
        tool.pick_face_button(world, face as u8, mods.shift);
    }
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("build_face_buttons"), rects));
    #[cfg(not(test))]
    let _ = rects;
}

/// Invert and All after the face buttons (the human's request,
/// 2026-11-22), in both window styles, active where the buttons are:
/// `BuildTool::invert_faces` and `select_all_faces`.
pub(super) fn face_actions(ui: &mut egui::Ui, p: &Palette, tool: &mut BuildTool, world: &mut World, size: Vec2) {
    let enabled = tool.face_picking() && !tool.selection.is_empty();
    for (invert, icon, tip) in [
        (true, "contrast-filled", aurora_i18n::tr!("build-face-invert")),
        (false, "select-all", aurora_i18n::tr!("build-face-all")),
    ] {
        let response = widgets::action_button_if(ui, p, icon, "", widgets::ActionKind::Flat, size, enabled).on_hover_text(tip);
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::unique(("build_face_action", invert)), response.rect));
        if response.clicked() {
            if invert {
                tool.invert_faces(world);
            } else {
                tool.select_all_faces(world);
            }
        }
    }
}

/// A bar's height with its margins, and its buttons'.
pub(super) const BAR_HEIGHT: f32 = 44.0;
const BAR_BUTTON: f32 = 34.0;

/// The buttons of a bar (`Panel::Sections` or `Panel::Tools`), of equal
/// widths.
pub(super) fn bar(ui: &mut egui::Ui, p: &Palette, tool: &mut BuildTool, world: &mut World, s: &mut BuildSettings, mods: Mods, bar: Panel) {
    let items = if bar == Panel::Tools { TOOLS } else { SECTIONS };
    let gap = ui.spacing().item_spacing.x;
    let count = items.len() as f32;
    let width = ((ui.available_width() - gap * (count - 1.0)) / count).max(1.0);
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), BAR_BUTTON), egui::Sense::hover());
    for (index, item) in items.into_iter().enumerate() {
        let cell = Rect::from_min_size(
            egui::pos2(line.left() + index as f32 * (width + gap), line.top()),
            Vec2::new(width, line.height()),
        );
        let mut column = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("build-bar-button", item))
                .max_rect(cell)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        column.set_clip_rect(ui.clip_rect().intersect(cell));
        bar_button(&mut column, p, tool, world, s, mods, item);
        #[cfg(test)]
        tool.ui.layout.targets.push((item, bar, cell.intersect(ui.clip_rect())));
    }
}

/// The two option columns and the actions under them. Each column owns its
/// vertical stack: a wrapped label in one does not move the other.
pub(super) fn options(ui: &mut egui::Ui, p: &Palette, tool: &mut BuildTool, world: &mut World, s: &mut BuildSettings, mods: Mods) {
    ui.spacing_mut().item_spacing.y = 1.0;
    ui.columns(2, |columns| {
        for (index, column) in columns.iter_mut().enumerate() {
            for items in OPTIONS {
                row(column, p, tool, world, s, mods, items[index], Panel::Options);
            }
        }
    });
    ui.add_space(compact::ACTION_GAP);
    let (mut child, _rect) = line(ui, "actions", widgets::TEXT_BUTTON_HEIGHT);
    child.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
    child.spacing_mut().interact_size.y = widgets::TEXT_BUTTON_HEIGHT;
    compact::action_row(&mut child, p, tool, world, s);
    #[cfg(test)]
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("build_action_row"), _rect));
}

/// The settings panel's width where it has the room.
pub(super) const SETTINGS_WIDTH: f32 = 340.0;
pub(super) fn settings(ctx: &egui::Context, p: &Palette, tool: &mut BuildTool, world: &mut World, s: &mut BuildSettings, mods: Mods) {
    if !(tool.ui.layout.open && tool.open && !widgets::floater_minimized(ctx, super::INSPECTOR_ID)) {
        return;
    }
    let Some(anchor) = ctx.memory(|m| m.area_rect(egui::Id::unique(super::INSPECTOR_ID))) else {
        return;
    };
    // Follow the editor in the same movement room: floating bars leave space
    // outside the smaller first-launch work area too.
    let work = crate::ui::layout::move_area(ctx);
    let right = anchor.center().x <= work.center().x + 1.0;
    let available = if right {
        work.right() - anchor.right()
    } else {
        anchor.left() - work.left()
    } - 8.0;
    let width = available.clamp(160.0, SETTINGS_WIDTH).min(work.width());
    let x =
        if right { anchor.right() + 8.0 } else { anchor.left() - width - 8.0 }.clamp(work.left(), (work.right() - width).max(work.left()));
    let bottom = anchor.bottom().min(work.bottom());
    let area = egui::Area::new(egui::Id::unique("construction-settings"))
        .order(egui::Order::Middle)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(egui::pos2(x, bottom))
        .movable(false);
    area.show(ctx, |ui| {
        ui.set_width(width);
        // Area remembers its measured height: let the scroll area grow back.
        ui.set_max_height((bottom - work.top()).max(104.0));
        widgets::overlay(ui, p, egui::Margin::same(12), |ui| {
            common::typography(ui);
            ui.set_width((width - 24.0).max(1.0));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            crate::ui::scroll_area::ScrollArea::vertical()
                .id_salt("construction-settings-scroll")
                .max_height((bottom - work.top() - 24.0).max(80.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if widgets::organization_header(ui, p, aurora_i18n::tr!("build-layout-settings")).clicked() {
                        tool.ui.layout.open = false;
                    }
                    for item in SETTINGS {
                        row(ui, p, tool, world, s, mods, item, Panel::Settings);
                    }
                    // Surface placement stays available in settings without
                    // changing the compact Snap row in the editable columns.
                    if s.snap_mode() == crate::build::SnapMode::Objects {
                        widgets::divider(ui, p);
                        common::section(ui, p, aurora_i18n::tr!("build-snap-placement-settings"));
                        snap_placement(ui, p, tool, world, s);
                    }
                    widgets::divider(ui, p);
                    common::section(ui, p, aurora_i18n::tr!("build-layout-ruler"));
                    floaters::ruler_controls(ui, p, s);
                    widgets::divider(ui, p);
                    common::section(ui, p, aurora_i18n::tr!("build-layout-distances"));
                    floaters::distance_controls(ui, p, s);
                    widgets::divider(ui, p);
                    common::section(ui, p, aurora_i18n::tr!("build-layout-handles"));
                    floaters::handle_controls(ui, p, s);
                    widgets::divider(ui, p);
                    common::section(ui, p, aurora_i18n::tr!("build-layout-clicks"));
                    floaters::click_controls(ui, p, s);
                });
        });
    });
}
