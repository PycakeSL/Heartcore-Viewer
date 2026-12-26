// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagent.cpp, newview/llagent.h, newview/llagentcamera.cpp,
//   newview/llagentcamera.h, llui/llf32uictrl.cpp, llui/llf32uictrl.h,
//   newview/llfloatercamera.cpp, newview/llfloatercamera.h,
//   newview/llfloatercamerapresets.cpp, newview/llfloatercamerapresets.h,
//   llui/llfloaterreg.cpp, llui/llfloaterreg.h,
//   newview/llfloatersavecamerapreset.cpp,
//   newview/llfloatersavecamerapreset.h, newview/lljoystickbutton.cpp,
//   newview/llmoveview.cpp, llui/llslider.cpp, llui/llslider.h
//     Copyright (C) 2010-2020, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Chanayane (FS:Chanayane, camera roll from Alchemy) and
//     Ansariel Hiller (FS:Ansariel, view reset button and small camera window)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The Controls window: Firestorm's camera controls (LLFloaterCamera,
//! floater_camera.xml: the orbit and pan joysticks of lljoystickbutton.cpp,
//! the zoom slider and its buttons, the roll) or movement controls
//! (LLFloaterMove, floater_moveview.xml: turn, walk, slide, fly up and down,
//! walk / run / fly, stand up), one window in one compact form
//! (floater_fs_camera_small.xml): the button pressed says which it shows.
//! The buttons and the joysticks are held keys: the app moves the avatar and
//! the camera with them as with the keyboard (`App::update_move_input`).
//! While the photo window's free camera flies, the window drives it
//! (Aurora's own: Firestorm has no keyboard free camera, `camera/free.rs`).

use super::widgets::{self, Floater, keycap};
use crate::camera::free;
use crate::keybinds::{Action, Binding, KeyBindings};
use crate::theme::Palette;
use egui::{FontId, Pos2, Rect, Sense, Vec2};

pub const WINDOW: &str = "controls";

/// The body: the joysticks and the zoom.
const WIDTH: f32 = 2.0 * STICK + ZOOM_W + 3.0 * 12.0;
const STICK: f32 = 88.0;
const KNOB: f32 = 30.0;
/// A joystick pulled less than this (of its reach) does nothing
/// (lljoystickbutton.cpp's "slop" around the press).
const DEAD_ZONE: f32 = 0.25;
const PAD_BUTTON: f32 = 40.0;
/// The joysticks' names under them.
const CAPTION_H: f32 = 16.0;
/// The zoom's column between the joysticks: its + and − and the slider.
const ZOOM_W: f32 = 24.0;
/// The zoom's + and −.
const ZOOM_BUTTON: f32 = 18.0;
/// Room between two items of a row of buttons.
const ROW_GAP: f32 = 4.0;
const BUTTON_H: f32 = 26.0;
/// Room between the body's rows.
const BODY_GAP: f32 = 8.0;
/// The free camera's speed: its label, slider and value, this far apart.
const FIELD_GAP: f32 = 6.0;
/// The speed's value box at least (`.val` min-width), its text's padding;
/// the row is as tall as the box.
const VALUE_MIN_W: f32 = 42.0;
const VALUE_PAD: Vec2 = Vec2::new(6.0, 3.0);

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Camera,
    Movement,
}

#[derive(Default)]
pub struct ControlsUi {
    tab: Tab,
    /// The flags of the last frame, to see which one was just raised.
    was: (bool, bool),
}

/// What the window shows of the world.
pub struct View<'a> {
    /// LLAgentCamera::getCameraZoomFraction (1 all the way in).
    pub zoom: f32,
    /// Camera roll in radians.
    pub roll: f32,
    pub flying: bool,
    pub always_run: bool,
    pub seated: bool,
    /// What is greyed, as LLFloaterMove::sUpdateMovementStatus and
    /// LLPanelStandStopFlying::onStandButtonClick (indra/newview/
    /// llmoveview.cpp) decide it: the Run mode under RLVa's @alwaysrun, the
    /// Fly mode where no takeoff is allowed (LLAgent::canFly; never while
    /// flying, so that it still lands), Stand up under @unsit.
    pub run_locked: bool,
    pub fly_locked: bool,
    pub stand_locked: bool,
    pub mouselook: bool,
    pub keys: &'a KeyBindings,
    /// The photo window's free camera, while it flies: its speed, metres a
    /// second (never saved).
    pub free: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlAction {
    /// The free camera's speed, metres a second.
    FreeSpeed(f32),
    /// "Back": the camera returns to the avatar.
    FreeExit,
    /// The orbit joystick's centre (LLJoystickCameraRotate::resetJoystickCamera).
    ResetOrbit,
    Zoom(f32),
    RollBy(f32),
    LevelRoll,
    Walk,
    Run,
    Fly,
    StandUp,
}

#[derive(Default)]
pub struct Output {
    /// Actions held by the buttons and the joysticks this frame.
    pub held: Vec<Action>,
    /// Movement pad yaw in radians per second (positive turns left).
    pub pad_yaw: f32,
    pub actions: Vec<ControlAction>,
    /// The free camera's joysticks: move (x right, y forward) and look
    /// (x right, y up), each from -1 to 1.
    pub free_move: Vec2,
    pub free_look: Vec2,
}

/// A button's height at the interface's text size.
fn control_height(ui: &egui::Ui) -> f32 {
    (ui.painter()
        .layout_no_wrap("Ag".into(), widgets::control_font(ui, 12.5), egui::Color32::PLACEHOLDER)
        .size()
        .y
        + 8.0)
        .max(BUTTON_H)
}

impl ControlsUi {
    /// The window (`camera` / `movement`: the toolbar's View and Movement,
    /// the World menu's entries; either turns it to its own controls):
    /// the camera's joysticks, zoom and roll (floater_fs_camera_small.xml),
    /// the movement pad (floater_moveview.xml), or the free camera's
    /// joysticks, speed and way back.
    pub fn show(&mut self, ctx: &egui::Context, p: &Palette, camera: &mut bool, movement: &mut bool, view: &View) -> Output {
        let mut out = Output::default();
        sync_tab(self, camera, movement);
        if view.free.is_some() {
            self.tab = Tab::Camera;
        }
        let mut open = *camera || *movement;
        if open {
            let screen = ctx.content_rect();
            let (icon, title) = match (view.free, self.tab) {
                (Some(_), _) => ("video-filled", aurora_i18n::tr!("controls-free-title")),
                (None, Tab::Camera) => ("video-filled", aurora_i18n::tr!("controls-tab-camera")),
                (None, Tab::Movement) => ("walk", aurora_i18n::tr!("controls-tab-movement")),
            };
            Floater::new(
                WINDOW,
                title,
                Pos2::new(screen.left() + 24.0, screen.bottom() - 320.0),
                Vec2::new(WIDTH + 24.0, 180.0),
            )
            .icon(icon)
            .fixed()
            .auto_height()
            .show(ctx, p, &mut open, |ui| {
                ui.set_width(WIDTH);
                match (view.free, self.tab) {
                    (Some(speed), _) => free_camera(ui, p, view, speed, &mut out),
                    (None, Tab::Movement) => movement_pad(ui, p, view, &mut out),
                    (None, Tab::Camera) => {
                        sticks(ui, p, view, &mut out);
                        roll_controls(ui, p, view, &mut out);
                    }
                }
            });
        }
        *camera = open && self.tab == Tab::Camera;
        *movement = open && self.tab == Tab::Movement;
        self.was = (*camera, *movement);
        out
    }
}

/// Where the joysticks and the zoom sit in their row, from its width: the
/// three spread evenly (the same room at both ends and between them), on
/// one horizontal line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SticksRow {
    pub orbit: Rect,
    pub zoom: Rect,
    pub pan: Rect,
}

impl SticksRow {
    pub fn new(row: Rect) -> SticksRow {
        let (stick, zoom_w) = (STICK, ZOOM_W);
        let gap = (row.width() - 2.0 * stick - zoom_w) / 4.0;
        let y = row.center().y;
        let at = |left: f32, w: f32| Rect::from_center_size(egui::pos2(left + w / 2.0, y), Vec2::new(w, stick));
        let orbit = at(row.left() + gap, stick);
        let zoom = at(orbit.right() + gap, zoom_w);
        let pan = at(zoom.right() + gap, stick);
        SticksRow { orbit, zoom, pan }
    }
}

/// The free camera's up and down buttons, one over the other in the middle
/// of the joysticks' block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeColumn {
    pub up: Rect,
    pub down: Rect,
}

impl FreeColumn {
    pub fn new(center: Pos2) -> FreeColumn {
        let half = Vec2::new(0.0, (BUTTON_H + ROW_GAP) / 2.0);
        FreeColumn {
            up: Rect::from_center_size(center - half, Vec2::splat(BUTTON_H)),
            down: Rect::from_center_size(center + half, Vec2::splat(BUTTON_H)),
        }
    }
}

/// The free camera's speed row: its name on the left, the value
/// box against the right, the slider between them, FIELD_GAP apart, all as
/// tall as the row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldRow {
    pub label: Rect,
    pub slider: Rect,
    pub value: Rect,
}

impl FieldRow {
    pub fn new(row: Rect, label_w: f32, value_w: f32) -> FieldRow {
        let label = Rect::from_min_size(row.min, Vec2::new(label_w, row.height()));
        let value = Rect::from_min_size(egui::pos2(row.right() - value_w, row.top()), Vec2::new(value_w, row.height()));
        let slider = Rect::from_min_max(
            egui::pos2(label.right() + FIELD_GAP, row.top()),
            egui::pos2(value.left() - FIELD_GAP, row.bottom()),
        );
        FieldRow { label, slider, value }
    }
}

/// The free camera's speed as the window writes it: "2 m/s", "0.5 m/s";
/// whole metres from 10 m/s.
pub fn speed_text(speed: f32) -> String {
    let n = if speed >= 10.0 || (speed - speed.round()).abs() < 0.05 {
        aurora_i18n::number(f64::from(speed.round()), 0)
    } else {
        aurora_i18n::number(f64::from(speed), 1)
    };
    aurora_i18n::tr!("controls-free-speed-value", speed = n.as_str())
}

/// A speed typed in its box, with or without its unit.
fn parse_speed(text: &str) -> Option<f64> {
    aurora_i18n::parse_number(
        text.trim()
            .trim_end_matches(|c: char| c.is_alphabetic() || c == '/' || c.is_whitespace()),
    )
}

/// The camera (`movement` false) or movement controls asked for by a
/// toolbar button or a shortcut (`toggle`, LLFloaterReg::toggleInstance) or
/// a menu item that only opens (`toggle` false, LLFloaterReg::showInstance).
/// The button of what the window shows closes it; the other one's turns it
/// to its own controls (#1815); minimized, it expands.
pub fn request(ctx: &egui::Context, camera: &mut bool, movement: &mut bool, want_movement: bool, toggle: bool) {
    let other = if want_movement { *camera } else { *movement };
    let open = if want_movement { movement } else { camera };
    let shown = *open || other;
    if shown && widgets::floater_minimized(ctx, WINDOW) {
        *open = true;
        widgets::expand_floater(ctx, WINDOW);
    } else if *open && toggle {
        *open = false;
    } else if shown {
        // (`ControlsUi::show` turns to the one just asked for)
        *open = true;
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, egui::Id::unique(WINDOW)));
    } else {
        widgets::open_floater(ctx, WINDOW, open);
    }
}

/// A flag just raised turns the window to its controls; otherwise it stays.
fn sync_tab(ui: &mut ControlsUi, camera: &mut bool, movement: &mut bool) {
    if *movement && !ui.was.1 {
        ui.tab = Tab::Movement;
    } else if *camera && !ui.was.0 {
        ui.tab = Tab::Camera;
    }
}

/// LLPanelCameraZoom::getOrbitRate / onRollLeftHeldDown / onRollRightHeldDown
/// (indra/newview/llfloatercamera.cpp): a gentle nudge ramps over 250 ms.
/// LLAgentCamera::updateCamera uses 45 degrees per second at full speed.
fn roll_controls(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Output) {
    ui.add_enabled_ui(!view.mouselook, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = ROW_GAP;
            let height = control_height(ui);
            let readout_width = ui.available_width() - 2.0 * (height + ROW_GAP);
            for (icon, label, direction) in [
                ("rotate-2", aurora_i18n::tr!("controls-roll-left"), -1.0),
                ("rotate-clockwise-2", aurora_i18n::tr!("controls-roll-right"), 1.0),
            ] {
                if direction > 0.0 {
                    let degrees = (view.roll.to_degrees() + 180.0).rem_euclid(360.0) - 180.0;
                    let angle = format!("{}°", aurora_i18n::number(f64::from(degrees), 1));
                    let text = aurora_i18n::tr!("controls-roll-angle", angle = angle.as_str());
                    if widgets::action_button(
                        ui,
                        p,
                        "tilt-shift-filled",
                        &text,
                        widgets::ActionKind::Flat,
                        Vec2::new(readout_width, height),
                    )
                    .on_hover_text(aurora_i18n::tr!("controls-roll-level"))
                    .clicked()
                    {
                        out.actions.push(ControlAction::LevelRoll);
                    }
                }
                let response = widgets::action_button(ui, p, icon, "", widgets::ActionKind::Flat, Vec2::splat(height))
                    // A sustained press belongs to this control, including pointer
                    // jitter: a click-only button lets the floater acquire its drag.
                    .interact(Sense::click_and_drag())
                    .on_hover_text(label);
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
                roll_held(ui, &response, direction, out);
            }
        });
    });
}

/// A roll button held: the camera rolls `direction` (-1 left, 1 right),
/// slowly at first, at full speed after 250 ms (`roll_controls`).
fn roll_held(ui: &egui::Ui, response: &egui::Response, direction: f32, out: &mut Output) {
    let id = response.id.with("roll-start");
    let now = ui.input(|i| i.time);
    if ui.is_enabled() && response.is_pointer_button_down_on() {
        let start = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
        let rate = 0.05 + ((now - start) as f32 / 0.25).clamp(0.0, 1.0) * 0.95;
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        out.actions
            .push(ControlAction::RollBy(direction * rate * 45.0_f32.to_radians() * dt));
        ui.ctx().request_repaint();
    } else {
        ui.ctx().data_mut(|d| d.remove::<f64>(id));
    }
}

/// The orbit and pan joysticks, with zoom between them.
fn sticks(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Output) {
    // (drawn in place, then the row is taken: the slider's own ui must not
    // move the parent's cursor)
    let width = ui.available_width();
    let row = Rect::from_min_size(ui.cursor().min, Vec2::new(width, STICK));
    let at = SticksRow::new(row);
    let orbit = joystick(ui, p, at.orbit, "rotate-360", aurora_i18n::tr!("controls-orbit-tip"));
    if orbit.center {
        out.actions.push(ControlAction::ResetOrbit);
    }
    out.held.extend(orbit_actions(orbit.dir));
    let pan = joystick(ui, p, at.pan, "arrows-move", aurora_i18n::tr!("controls-pan-tip"));
    out.held.extend(pan_actions(pan.dir));
    // the zoom: + at the top, the slider, − at the bottom, centred on the line
    let z = at.zoom;
    let plus = Rect::from_center_size(egui::pos2(z.center().x, z.top() + ZOOM_BUTTON / 2.0), Vec2::splat(ZOOM_BUTTON));
    let minus = Rect::from_center_size(egui::pos2(z.center().x, z.bottom() - ZOOM_BUTTON / 2.0), Vec2::splat(ZOOM_BUTTON));
    if hold_icon(ui, p, plus, "zoom-in-filled", &key_tip(view.keys, Action::CamZoomIn), false) {
        out.held.push(Action::CamZoomIn);
    }
    if hold_icon(ui, p, minus, "zoom-out-filled", &key_tip(view.keys, Action::CamZoomOut), false) {
        out.held.push(Action::CamZoomOut);
    }
    let rail = Rect::from_min_max(egui::pos2(z.left(), plus.bottom() + 2.0), egui::pos2(z.right(), minus.top() - 2.0));
    let mut zoom = view.zoom;
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rail)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    child.spacing_mut().slider_width = rail.height();
    let slider = child.add(egui::Slider::new(&mut zoom, 0.0..=1.0).vertical().show_value(false));
    if slider.changed() {
        out.actions.push(ControlAction::Zoom(zoom));
    }
    let captions = stick_captions(
        ui,
        p,
        &at,
        row.bottom(),
        [aurora_i18n::tr!("controls-orbit"), aurora_i18n::tr!("controls-pan")],
    );
    ui.allocate_rect(Rect::from_min_size(row.min, Vec2::new(width, STICK + captions)), Sense::hover());
}

/// Captions stay in their own joystick's column and reserve their actual
/// height, including wrapped lines with large fonts or long translations.
fn stick_captions(ui: &egui::Ui, p: &Palette, at: &SticksRow, top: f32, names: [&str; 2]) -> f32 {
    let mut height = CAPTION_H;
    // Each caption also owns the gaps on both sides of its joystick:
    // these columns end at the zoom rail and at the row's outer edges.
    let gap = (at.zoom.left() - at.orbit.right()).max(0.0);
    for (stick, name) in [at.orbit, at.pan].into_iter().zip(names) {
        let galley = ui
            .painter()
            .layout(name.to_owned(), FontId::proportional(11.0), p.muted, stick.width() + 2.0 * gap);
        height = height.max(galley.size().y + ROW_GAP);
        let pos = egui::pos2(stick.center().x - galley.size().x / 2.0, top + ROW_GAP / 2.0);
        ui.painter().galley(pos, galley, p.muted);
    }
    height
}

/// "Back" and its key (the reset camera's, Escape by default).
fn back_button(ui: &mut egui::Ui, p: &Palette, key: Option<&Binding>, width: f32) -> bool {
    widgets::action_button_keyed(
        ui,
        p,
        "user-filled",
        aurora_i18n::tr!("controls-free-back"),
        widgets::ActionKind::Primary,
        Vec2::new(width, BUTTON_H),
        true,
        key,
    )
    .on_hover_text(aurora_i18n::tr!("controls-free-back-tip"))
    .clicked()
}

/// The move and look joysticks on the camera's line, up and down between
/// them.
fn free_sticks(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Output) {
    let width = ui.available_width();
    let row = Rect::from_min_size(ui.cursor().min, Vec2::new(width, STICK));
    let at = SticksRow::new(row);
    out.free_move = past_dead_zone(joystick(ui, p, at.orbit, "arrows-move", aurora_i18n::tr!("controls-free-move-tip")).dir);
    out.free_look = past_dead_zone(joystick(ui, p, at.pan, "eye-filled", aurora_i18n::tr!("controls-free-look-tip")).dir);
    // the column on the middle of the joysticks with their names
    let block = Rect::from_min_size(row.min, Vec2::new(width, STICK + CAPTION_H));
    let column = FreeColumn::new(egui::pos2(at.zoom.center().x, block.center().y));
    for (rect, icon, action, tip) in [
        (column.up, "chevrons-up", Action::Up, aurora_i18n::tr!("controls-free-up")),
        (column.down, "chevrons-down", Action::Down, aurora_i18n::tr!("controls-free-down")),
    ] {
        let tip = match pad_binding(view.keys, action) {
            Some(b) => format!("{tip} ({})", b.label()),
            None => tip.to_owned(),
        };
        if hold_icon(ui, p, rect, icon, &tip, true) {
            out.held.push(action);
        }
    }
    let names = [aurora_i18n::tr!("controls-free-move-short"), aurora_i18n::tr!("controls-free-look")];
    let captions = stick_captions(ui, p, &at, row.bottom(), names);
    ui.allocate_rect(Rect::from_min_size(block.min, Vec2::new(width, STICK + captions)), Sense::hover());
}

/// The free camera's speed: its name, a slider and the value typed or shown.
fn speed_row(ui: &mut egui::Ui, p: &Palette, free: f32, out: &mut Output) {
    let label = field_label(ui, p, aurora_i18n::tr!("controls-free-speed"));
    // as wide as the widest value, so the slider does not move with it
    let font = ui.style().drag_value_text_style.resolve(ui.style());
    let widest = [9.5, free::SPEED_RANGE.end().to_owned()]
        .map(|v| ui.painter().layout_no_wrap(speed_text(v), font.clone(), p.ink).size())
        .into_iter()
        .fold(Vec2::ZERO, Vec2::max);
    let value = Vec2::new((widest.x + 2.0 * VALUE_PAD.x).max(VALUE_MIN_W), widest.y + 2.0 * VALUE_PAD.y);
    let value_w = value.x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), value.y), Sense::hover());
    let at = FieldRow::new(rect, label.size().x, value_w);
    let label_at = crate::ui::widgets::row_text_origin(ui.painter(), &label, at.label.left(), at.label.center().y);
    ui.painter().galley(label_at, label, p.ink);
    let mut speed = free;
    // the slider and the box exactly in their places, as tall as the row
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.spacing_mut().slider_width = at.slider.width();
    child.spacing_mut().interact_size = value;
    child.spacing_mut().button_padding = VALUE_PAD;
    let slider = child.put(
        at.slider,
        egui::Slider::new(&mut speed, free::SPEED_RANGE).logarithmic(true).show_value(false),
    );
    let value = child.put(
        at.value,
        egui::DragValue::new(&mut speed)
            .range(free::SPEED_RANGE)
            .speed(0.05)
            .custom_formatter(|v, _| speed_text(v as f32))
            .custom_parser(parse_speed),
    );
    if slider.changed() || value.changed() {
        out.actions.push(ControlAction::FreeSpeed(speed));
    }
}

/// A field row's name, laid out to be drawn at its place.
fn field_label(ui: &egui::Ui, p: &Palette, text: &str) -> std::sync::Arc<egui::Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(12.5), p.ink)
}

/// The free camera: the two joysticks, up and down, the speed and the way
/// back.
fn free_camera(ui: &mut egui::Ui, p: &Palette, view: &View, speed: f32, out: &mut Output) {
    ui.spacing_mut().item_spacing.y = BODY_GAP;
    free_sticks(ui, p, view, out);
    speed_row(ui, p, speed, out);
    let key = pad_binding(view.keys, Action::ResetCamera);
    if back_button(ui, p, key.as_ref(), ui.available_width()) {
        out.actions.push(ControlAction::FreeExit);
    }
}

/// Firestorm's eight buttons: turn, forward, turn, up / slide, back,
/// slide, down; each held moves like its key, whose cap it shows.
fn pad(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Output) {
    let rows = [
        [
            ("rotate-2", Action::Left, "controls-turn-left"),
            ("arrow-up", Action::Forward, "controls-forward"),
            ("rotate-clockwise-2", Action::Right, "controls-turn-right"),
            ("chevrons-up", Action::Up, "controls-up"),
        ],
        [
            ("arrow-left", Action::StrafeLeft, "controls-slide-left"),
            ("arrow-down", Action::Back, "controls-back"),
            ("arrow-right", Action::StrafeRight, "controls-slide-right"),
            ("chevrons-down", Action::Down, "controls-down"),
        ],
    ];
    let width = 4.0 * PAD_BUTTON + 3.0 * 4.0 + 12.0;
    let drag_id = ui.scope_id().with("movement-pad-press");
    let mut buttons = Vec::new();
    for row in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add_space(((ui.available_width() - width) / 2.0).max(0.0));
            for (n, (icon, action, tip)) in row.into_iter().enumerate() {
                if n == 3 {
                    ui.add_space(12.0);
                }
                let binding = pad_binding(view.keys, action);
                let tip = match &binding {
                    Some(b) => format!("{} ({})", tr_key(tip), b.label()),
                    None => tr_key(tip).to_owned(),
                };
                let (_, response) = ui.allocate_exact_size(Vec2::splat(PAD_BUTTON), Sense::click_and_drag());
                buttons.push((response, icon, tip, binding, action));
            }
        });
    }
    let responses: Vec<_> = buttons
        .iter()
        .map(|(response, _, _, _, action)| (response.clone(), *action))
        .collect();
    let (held, yaw) = pad_gesture(ui, drag_id, &responses);
    for (response, icon, tip, binding, action) in buttons {
        pad_button(ui, p, icon, &tip, binding.as_ref(), response, held.contains(&action));
    }
    out.held.extend(
        held.into_iter()
            .filter(|action| yaw == 0.0 || !matches!(action, Action::Left | Action::Right)),
    );
    out.pad_yaw += yaw;
}

/// Drop the button the press started on when the pointer is on its opposite.
fn pad_without_opposites(mut held: Vec<Action>, origin: Option<Action>, under: Option<Action>) -> Vec<Action> {
    if let (Some(origin), Some(under)) = (origin, under)
        && pad_opposes(origin, under)
    {
        held.retain(|action| *action != origin);
    }
    held
}

/// Opposite directions on the movement pad. Turning while walking is not
/// one of these: Forward and Turn Left are held together.
fn pad_opposes(a: Action, b: Action) -> bool {
    matches!(
        (a, b),
        (Action::Forward, Action::Back)
            | (Action::Back, Action::Forward)
            | (Action::Left, Action::Right)
            | (Action::Right, Action::Left)
            | (Action::StrafeLeft, Action::StrafeRight)
            | (Action::StrafeRight, Action::StrafeLeft)
            | (Action::Up, Action::Down)
            | (Action::Down, Action::Up)
    )
}

/// Whether a movement mode's button is greyed (`View::run_locked`,
/// `View::fly_locked`); Walk never is.
fn mode_locked(view: &View, action: &ControlAction) -> bool {
    match action {
        ControlAction::Run => view.run_locked,
        ControlAction::Fly => view.fly_locked && !view.flying,
        _ => false,
    }
}

/// Firestorm's movement window: the 4 × 2 buttons, then walk / run / fly.
fn movement_pad(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Output) {
    ui.spacing_mut().item_spacing.y = 6.0;
    pad(ui, p, view, out);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (icon, tip, on, action) in [
            (
                "walk",
                aurora_i18n::tr!("controls-walk"),
                !view.flying && !view.always_run,
                ControlAction::Walk,
            ),
            (
                "run",
                aurora_i18n::tr!("controls-run"),
                !view.flying && view.always_run,
                ControlAction::Run,
            ),
            ("plane-tilt-filled", aurora_i18n::tr!("common-fly"), view.flying, ControlAction::Fly),
        ] {
            if mode_locked(view, &action) {
                let _ = widgets::icon_button(ui, p, icon, tip, false);
            } else if widgets::icon_toggle(ui, p, icon, tip, on) {
                out.actions.push(action);
            }
        }
        if view.seated
            && ui
                .add_enabled_ui(!view.stand_locked, |ui| {
                    widgets::flat_button(ui, p, aurora_i18n::tr!("common-stand-up")).clicked()
                })
                .inner
        {
            out.actions.push(ControlAction::StandUp);
        }
    });
}

fn tr_key(key: &str) -> &'static str {
    match key {
        "controls-turn-left" => aurora_i18n::tr!("controls-turn-left"),
        "controls-forward" => aurora_i18n::tr!("controls-forward"),
        "controls-turn-right" => aurora_i18n::tr!("controls-turn-right"),
        "controls-up" => aurora_i18n::tr!("controls-up"),
        "controls-slide-left" => aurora_i18n::tr!("controls-slide-left"),
        "controls-back" => aurora_i18n::tr!("controls-back"),
        "controls-slide-right" => aurora_i18n::tr!("controls-slide-right"),
        _ => aurora_i18n::tr!("controls-down"),
    }
}

/// The joystick's state this frame: where it is pulled (x right, y up, each
/// -1 to 1), and a click on its centre.
#[derive(Debug, Default, Clone, Copy)]
struct Stick {
    dir: Vec2,
    center: bool,
}

/// lljoystickbutton.cpp's joysticks: pressed and pulled, the knob follows
/// the pointer and the camera moves while it is held; a click on the centre
/// without pulling resets. As wide as `rect` (`STICK` in the Controls
/// window, `SMALL_STICK` in the Classic style's small camera window), its
/// knob, arrows and icon in proportion.
fn joystick(ui: &mut egui::Ui, p: &Palette, rect: Rect, icon: &str, tip: &str) -> Stick {
    let resp = ui.interact(rect, ui.scope_id().with(icon), Sense::click_and_drag());
    let resp = resp.on_hover_text(tip);
    let center = rect.center();
    let size = rect.width();
    let scale = size / STICK;
    let knob_size = KNOB * scale;
    let reach = (size - knob_size) / 2.0;
    let mut out = Stick::default();
    let mut knob = center;
    if resp.is_pointer_button_down_on()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let pulled = pos - center;
        let offset = if pulled.length() > reach {
            pulled.normalized() * reach
        } else {
            pulled
        };
        knob = center + offset;
        out.dir = Vec2::new(offset.x, -offset.y) / reach;
    }
    if resp.clicked()
        && resp
            .interact_pointer_pos()
            .is_some_and(|pos| pos.distance(center) < knob_size / 2.0)
    {
        out.center = true;
    }
    let painter = ui.painter();
    painter.circle_filled(center, size / 2.0, p.field);
    painter.circle_stroke(center, size / 2.0 - 0.5, egui::Stroke::new(1.0, p.raised));
    // the four directions
    for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        let d = Vec2::new(dx, dy);
        let tip = center + d * (size / 2.0 - 6.0 * scale);
        let base = center + d * (size / 2.0 - 11.0 * scale);
        let side = Vec2::new(-d.y, d.x) * 4.0 * scale;
        painter.add(egui::Shape::convex_polygon(
            vec![tip, base + side, base - side],
            p.muted_dim,
            egui::Stroke::NONE,
        ));
    }
    let held = resp.is_pointer_button_down_on();
    painter.circle_filled(knob, knob_size / 2.0, if held { p.violet } else { p.raised });
    if let Some(t) = super::icons::global(icon) {
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let tint = if held { p.on_accent } else { p.violet_light };
        painter.image(t.id(), Rect::from_center_size(knob, Vec2::splat(16.0 * scale)), uv, tint);
    }
    out
}

/// LLJoystickCameraRotate::onHeldDown: right orbits left, up orbits up.
pub fn orbit_actions(dir: Vec2) -> Vec<Action> {
    let mut v = Vec::new();
    if dir.x > DEAD_ZONE {
        v.push(Action::CamOrbitCcw);
    } else if dir.x < -DEAD_ZONE {
        v.push(Action::CamOrbitCw);
    }
    if dir.y > DEAD_ZONE {
        v.push(Action::CamOrbitOver);
    } else if dir.y < -DEAD_ZONE {
        v.push(Action::CamOrbitUnder);
    }
    v
}

/// A free camera's joystick: nothing in the dead zone, then from 0 to 1 at
/// its edge in the direction pulled (the flycam's dead zone, moveFlycam).
pub fn past_dead_zone(dir: Vec2) -> Vec2 {
    let pulled = dir.length();
    if pulled <= DEAD_ZONE {
        return Vec2::ZERO;
    }
    dir / pulled * ((pulled.min(1.0) - DEAD_ZONE) / (1.0 - DEAD_ZONE))
}

/// LLJoystickCameraTrack::onHeldDown.
pub fn pan_actions(dir: Vec2) -> Vec<Action> {
    let mut v = Vec::new();
    if dir.x > DEAD_ZONE {
        v.push(Action::CamPanRight);
    } else if dir.x < -DEAD_ZONE {
        v.push(Action::CamPanLeft);
    }
    if dir.y > DEAD_ZONE {
        v.push(Action::CamPanUp);
    } else if dir.y < -DEAD_ZONE {
        v.push(Action::CamPanDown);
    }
    v
}

/// An icon button that counts while held, at `rect`: bare (the zoom's + and
/// −) or on a button's face (the free camera's up and down).
fn hold_icon(ui: &mut egui::Ui, p: &Palette, rect: Rect, icon: &str, tip: &str, face: bool) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(icon), Sense::click_and_drag());
    let held = resp.is_pointer_button_down_on();
    let resp = resp.on_hover_text(tip);
    let fill = match (held, resp.hovered(), face) {
        (true, _, _) => Some(p.violet),
        (false, true, true) => Some(p.raised.gamma_multiply(1.3)),
        (false, true, false) | (false, false, true) => Some(p.raised),
        (false, false, false) => None,
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, fill);
    }
    let ink = match (held, face) {
        (true, _) => p.on_accent,
        (false, true) => p.ink,
        (false, false) => p.muted,
    };
    // 15 px, smaller on the small camera window's 14 px buttons
    paint_icon(ui, icon, rect.center(), (rect.height() - 3.0).min(15.0), ink);
    held
}

/// A captured movement-pad press. Forward and Back use its starting point
/// as a joystick origin; other buttons retain their held direction.
#[derive(Clone, Copy)]
struct PadPress {
    frame: u64,
    origin: Action,
    position: Pos2,
    /// The horizontal span of the button the press started on: the turn's
    /// dead zone is this column.
    column: (f32, f32),
    time: f64,
}

/// Resolve the entire pad before painting any button, so opposite fills and
/// movement always agree. Keep the existing layer coverage check.
fn pad_gesture(ui: &egui::Ui, drag_id: egui::Id, buttons: &[(egui::Response, Action)]) -> (Vec<Action>, f32) {
    let frame = ui.ctx().cumulative_frame_nr_for(egui::ViewportId::ROOT);
    let (down, pressed, pos, time) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.primary_pressed(),
            i.pointer.interact_pos(),
            i.time,
        )
    });
    let started = buttons
        .iter()
        .find(|(resp, _)| pressed && resp.is_pointer_button_down_on() && resp.contains_pointer());
    let gesture = ui.data_mut(|d| {
        let last = d.get_temp::<PadPress>(drag_id);
        let continuing = down && last.is_some_and(|last| last.frame == frame || (!pressed && last.frame + 1 == frame));
        let gesture = if let Some((resp, action)) = started {
            pos.map(|position| PadPress {
                frame,
                origin: *action,
                position,
                column: (resp.rect.left(), resp.rect.right()),
                time,
            })
        } else if continuing {
            last.map(|last| PadPress { frame, ..last })
        } else {
            None
        };
        if let Some(gesture) = gesture {
            d.insert_temp(drag_id, gesture);
        } else {
            d.remove::<PadPress>(drag_id);
        }
        gesture
    });
    let covered = ui.input(|i| i.pointer.interact_pos()).is_some_and(|pos| {
        ui.ctx().layer_id_at(pos).is_some_and(|layer| {
            // egui registers the root background as an area over the
            // whole screen, so the world behind the pad is the
            // Background layer: only a window above it covers the pad.
            layer != ui.layer_id() && layer.order > egui::Order::Background
        })
    });
    if covered {
        return (Vec::new(), 0.0);
    }
    let Some(gesture) = gesture else { return (Vec::new(), 0.0) };
    let under = buttons.iter().find(|(resp, _)| resp.contains_pointer()).map(|(_, action)| *action);
    if matches!(gesture.origin, Action::Forward | Action::Back) {
        let pointer = pos.unwrap_or(gesture.position);
        let (held, amount) = pad_joystick(gesture.origin, pointer - gesture.position, pointer.x, gesture.column);
        // The button under the pointer still wins for Forward and Back, so
        // dragging from Forward onto Back walks backward even though Back
        // sits above the joystick's lower threshold.
        if let Some(under) = under
            && under != gesture.origin
            && pad_opposes(gesture.origin, under)
        {
            return (vec![under], 0.0);
        }
        let full = crate::agent::MoveInput {
            turn_left: true,
            turn_held: (time - gesture.time).max(0.0) as f32,
            ..Default::default()
        }
        .keyboard_yaw();
        return (held, amount * full);
    }
    let mut held = vec![gesture.origin];
    if let Some(under) = under
        && under != gesture.origin
    {
        held.push(under);
    }
    (pad_without_opposites(held, Some(gesture.origin), under), 0.0)
}

/// LLJoystickAgentTurn::onHeldDown / LLJoystick::updateSlop
/// (indra/newview/lljoystickbutton.cpp): egui's downward y reverses dy.
fn pad_joystick(origin: Action, delta: Vec2, pointer_x: f32, column: (f32, f32)) -> (Vec<Action>, f32) {
    let dy = if origin == Action::Forward {
        1.5 * PAD_BUTTON
    } else {
        -1.5 * PAD_BUTTON
    } - delta.y;
    // No turn while the pointer stays inside the origin button's own
    // column, so a small drift keeps walking or backing straight. Past
    // its left or right edge the turn grows from zero and still reaches
    // full speed, so a pointer on a Turn button always turns, even when
    // the press started near Forward's edge.
    let (left, right) = column;
    let amount = if pointer_x < left {
        ((left - pointer_x) / dy.abs()).clamp(0.0, 1.0)
    } else if pointer_x > right {
        -((pointer_x - right) / dy.abs()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut held = Vec::new();
    if dy > PAD_BUTTON {
        held.push(Action::Forward);
    }
    if dy < -PAD_BUTTON {
        held.push(Action::Back);
    }
    if amount > 0.0 {
        held.push(Action::Left);
    }
    if amount < 0.0 {
        held.push(Action::Right);
    }
    (held, amount)
}

fn pad_button(ui: &mut egui::Ui, p: &Palette, icon: &str, tip: &str, binding: Option<&Binding>, resp: egui::Response, held: bool) {
    let rect = resp.rect;
    let resp = resp.on_hover_text(tip);
    let fill = if held {
        p.violet
    } else if resp.hovered() {
        p.raised.gamma_multiply(1.3)
    } else {
        p.raised
    };
    ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, fill);
    paint_icon(
        ui,
        icon,
        rect.center() - Vec2::new(0.0, 3.0),
        18.0,
        if held { p.on_accent } else { p.ink },
    );
    if let Some(b) = binding {
        // (Shift as an arrow before the key: its name would not fit)
        let plain = Binding { shift: false, ..b.clone() };
        let caps = keycap::caps(ui, &plain, fill);
        let w = keycap::row_width(&caps);
        let pos = egui::pos2(rect.right() - 3.0 - w, rect.bottom() - 3.0 - keycap::HEIGHT / 2.0);
        if w < PAD_BUTTON - 6.0 {
            keycap::paint_row(ui, p, &caps, pos, fill);
            if b.shift {
                paint_icon(ui, "arrow-big-up-filled", pos - Vec2::new(7.0, 0.0), 11.0, p.violet_light);
            }
        }
    }
}

fn paint_icon(ui: &egui::Ui, icon: &str, center: Pos2, size: f32, tint: egui::Color32) {
    if let Some(t) = super::icons::global(icon) {
        let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .image(t.id(), Rect::from_center_size(center, Vec2::splat(size)), uv, tint);
    }
}

/// The binding a movement button shows: the letter of the user's layout
/// first (Z on AZERTY), else the other key. The slides have none by
/// default: Shift with the turn's letter, as the keyboard does.
fn pad_binding(keys: &KeyBindings, action: Action) -> Option<Binding> {
    let pick = |a: Action| {
        let [first, second] = keys.get(a);
        let letter = |b: &Option<Binding>| {
            b.as_ref()
                .is_some_and(|b| matches!(&b.input, crate::keybinds::Input::Key(k) if k.starts_with("Key")))
        };
        if letter(&second) {
            second
        } else if letter(&first) {
            first
        } else {
            first.or(second)
        }
    };
    match (pick(action), action) {
        (Some(b), _) => Some(b),
        (None, Action::StrafeLeft) => pick(Action::Left).map(|b| Binding { shift: true, ..b }),
        (None, Action::StrafeRight) => pick(Action::Right).map(|b| Binding { shift: true, ..b }),
        _ => None,
    }
}

/// "Fly (F)": a hover text with the user's key.
fn key_tip(keys: &KeyBindings, action: Action) -> String {
    match keys.get(action).into_iter().flatten().next() {
        Some(b) => b.label(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_roll_press_never_drags_or_snaps_its_floater() {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        let p = theme.palette();
        let keys = KeyBindings::default();
        let view = View {
            zoom: 0.5,
            roll: 0.0,
            flying: false,
            always_run: false,
            seated: false,
            run_locked: false,
            fly_locked: false,
            stand_locked: false,
            mouselook: false,
            keys: &keys,
            free: None,
        };
        let window = egui::Id::unique("roll_hold_fixture");
        let mut time = 0.0;
        let mut frame = |events| {
            time += 1.0 / 60.0;
            let mut button = Rect::NOTHING;
            let mut out = Output::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    super::super::layout::frame(ui.ctx(), &p, true);
                    Floater::new("roll_hold_fixture", "Camera", Pos2::new(100.0, 100.0), Vec2::new(WIDTH, 160.0))
                        .fixed()
                        .auto_height()
                        .show(ui.ctx(), &p, &mut true, |ui| {
                            button = Rect::from_min_size(ui.cursor().min, Vec2::splat(BUTTON_H));
                            roll_controls(ui, &p, &view, &mut out);
                        });
                },
            );
            // no renderer here: the font atlas would trip TexturesDelta's drop check
            output.textures_delta.clear();
            (ctx.memory(|m| m.area_rect(window).expect("the controls floater")), button, out)
        };
        for _ in 0..8 {
            frame(vec![]);
        }
        let (before, button, _) = frame(vec![]);
        for start in [
            button.center(),
            egui::pos2(before.right() - 12.0 - BUTTON_H / 2.0, button.center().y),
        ] {
            frame(vec![egui::Event::PointerMoved(start)]);
            frame(vec![egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }]);
            let end = start + Vec2::new(5.0, 3.0);
            for n in 0..180 {
                let (rect, _, out) = frame(vec![egui::Event::PointerMoved(if n % 2 == 0 { start } else { end })]);
                assert_eq!(rect, before, "holding roll must not move the controls");
                assert!(!widgets::window_dragging(&ctx), "the roll button must own a sustained press");
                assert!(
                    matches!(out.actions.as_slice(), [ControlAction::RollBy(_)]),
                    "roll must continue throughout the hold"
                );
            }
            frame(vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            assert!(frame(vec![]).2.actions.is_empty());
        }
    }

    #[test]
    fn held_movement_pad_keeps_the_button_the_press_started_on() {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        let p = theme.palette();
        let mut time = 0.0;
        let mut draw = |events, visible: bool, cover: Option<Rect>| {
            time += 1.0 / 60.0;
            let mut rects = [Rect::NOTHING; 2];
            let mut held = [false; 2];
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 200.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    if !visible {
                        return;
                    }
                    let drag_id = ui.scope_id().with("movement-pad-test");
                    let mut buttons = Vec::new();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 40.0;
                        ui.horizontal(|ui| {
                            let (_, resp) = ui.allocate_exact_size(Vec2::splat(PAD_BUTTON), Sense::click_and_drag());
                            buttons.push((resp, Action::Up));
                            rects[0] = ui.min_rect();
                        });
                        ui.horizontal(|ui| {
                            let (_, resp) = ui.allocate_exact_size(Vec2::splat(PAD_BUTTON), Sense::click_and_drag());
                            buttons.push((resp, Action::Left));
                            rects[1] = ui.min_rect();
                        });
                    });
                    let (effective, _) = pad_gesture(ui, drag_id, &buttons);
                    held = [effective.contains(&Action::Up), effective.contains(&Action::Left)];
                    for (resp, action) in buttons {
                        pad_button(ui, &p, "arrow-up", "", None, resp, effective.contains(&action));
                    }
                    if let Some(rect) = cover {
                        egui::Area::new(egui::Id::unique("cover-pad-button"))
                            .order(egui::Order::Foreground)
                            .fixed_pos(rect.min)
                            .show(ui.ctx(), |ui| ui.allocate_exact_size(rect.size(), Sense::click()));
                    }
                },
            );
            output.textures_delta.clear();
            (rects, held)
        };
        let mut frame = |events| draw(events, true, None);
        let (rects, _) = frame(vec![]);
        let start = rects[0].center();
        let end = rects[1].center();
        let moved = |pos| vec![egui::Event::PointerMoved(pos)];
        let primary = |pos, pressed| {
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        frame(moved(start));
        frame(primary(start, true));
        let (_, held) = frame(moved(end));
        assert_eq!(held, [true, true], "dragging from forward onto turn keeps both");
        // Farther apart than egui's interact radius, so the gap is not "on" either button.
        let gap = egui::pos2(rects[0].center().x, (rects[0].bottom() + rects[1].top()) * 0.5);
        assert!(
            gap.y - rects[0].bottom() > 12.0 && rects[1].top() - gap.y > 12.0,
            "the buttons have a gap between them: {:?} {:?}",
            rects[0],
            rects[1]
        );
        let (_, held) = frame(moved(gap));
        assert_eq!(held, [true, false], "the gap keeps the button the press started on");
        let outside = Pos2::new(350.0, 180.0);
        let (_, held) = frame(moved(outside));
        assert_eq!(held, [true, false], "leaving the pad keeps the button the press started on");
        let (_, held) = frame(moved(start));
        assert_eq!(held, [true, false], "back on the first button, only that button is held");
        frame(primary(start, false));
        let (_, held) = frame(vec![]);
        assert_eq!(held, [false, false], "releasing the mouse stops the movement buttons");

        frame(moved(outside));
        frame(primary(outside, true));
        let (_, held) = frame(moved(end));
        assert_eq!(held, [false, false], "a drag that starts outside the pad does not activate it");
        frame(primary(end, false));

        let cover = Some(rects[1]);
        draw(moved(start), true, cover);
        draw(vec![], true, cover);
        assert_eq!(draw(primary(start, true), true, cover).1, [true, false]);
        assert_eq!(draw(moved(end), true, cover).1, [false, false], "a window covers the second button");

        draw(vec![], false, None);
        draw(primary(end, false), false, None);
        draw(moved(outside), false, None);
        draw(primary(outside, true), false, None);
        draw(vec![], true, None);
        assert_eq!(
            draw(moved(end), true, None).1,
            [false, false],
            "a new press started while the pad was closed"
        );
    }

    #[test]
    fn movement_joystick_turns_gradually_and_crosses_thresholds() {
        let forward = |x, y| pad_joystick(Action::Forward, Vec2::new(x, y), x, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0));
        assert_eq!(forward(0.0, 0.0), (vec![Action::Forward], 0.0));
        assert_eq!(forward(-15.0, 0.0), (vec![Action::Forward], 0.0), "inside the dead zone");
        assert_eq!(forward(-30.0, 0.0), (vec![Action::Forward, Action::Left], 1.0 / 6.0));
        assert!((forward(-60.0, 0.0).1 - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(forward(-80.0, 0.0).1, 1.0);
        assert_eq!(forward(-600.0, 0.0).1, 1.0);
        assert!((forward(30.0, 0.0).1 + 1.0 / 6.0).abs() < 1e-6);
        assert!(forward(0.0, 20.0).0.is_empty());
        assert!(!forward(0.0, 44.0).0.contains(&Action::Forward), "Forward is unlit over Back");
        assert_eq!(forward(0.0, 101.0).0, vec![Action::Back]);
        assert_eq!(forward(0.0, 60.0).1, 0.0);
        assert_eq!(
            pad_joystick(Action::Back, Vec2::ZERO, 0.0, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0)).0,
            vec![Action::Back]
        );
        assert!(
            pad_joystick(Action::Back, Vec2::new(0.0, -20.0), 0.0, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0))
                .0
                .is_empty()
        );
        assert_eq!(
            pad_joystick(Action::Back, Vec2::new(0.0, -101.0), 0.0, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0)).0,
            vec![Action::Forward]
        );
    }

    #[test]
    fn a_small_sideways_drift_does_not_turn() {
        for x in [-20.0, -8.0, -1.0, 1.0, 8.0, 20.0] {
            assert_eq!(
                pad_joystick(Action::Forward, Vec2::new(x, 0.0), x, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0)),
                (vec![Action::Forward], 0.0),
                "drift of {x} from Forward"
            );
            assert_eq!(
                pad_joystick(Action::Back, Vec2::new(x, 0.0), x, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0)),
                (vec![Action::Back], 0.0),
                "drift of {x} from Back"
            );
        }
        let (_, yaw) = pad_joystick(Action::Forward, Vec2::new(-21.0, 0.0), -21.0, (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0));
        assert!(yaw > 0.0 && yaw < 0.05, "just past the dead zone the turn starts slowly, was {yaw}");
    }

    #[test]
    fn a_pointer_on_a_turn_button_turns_from_a_press_near_forwards_edge() {
        // Forward spans -20..20. A press near its left edge, at -18.
        let column = (-PAD_BUTTON / 2.0, PAD_BUTTON / 2.0);
        let press = -18.0;
        // Still inside Forward's column: no turn.
        assert_eq!(pad_joystick(Action::Forward, Vec2::new(-1.0, 0.0), -19.0, column).1, 0.0);
        assert_eq!(pad_joystick(Action::Forward, Vec2::new(37.0, 0.0), 19.0, column).1, 0.0);
        // Turn Left sits left of Forward with a 4 point gap, so its centre
        // is at -44. The pointer is only 26 from the press, which the old
        // dead zone around the press would have kept from turning.
        let on_turn_left = -44.0;
        let (held, yaw) = pad_joystick(Action::Forward, Vec2::new(on_turn_left - press, 0.0), on_turn_left, column);
        assert!(held.contains(&Action::Left), "a pointer on Turn Left turns left");
        assert!(
            (yaw - 24.0 / 60.0).abs() < 1e-6,
            "the turn grows from Forward's left edge, was {yaw}"
        );
        // And on Turn Right, centre at 44, from a press near Forward's right edge.
        let (held, yaw) = pad_joystick(Action::Forward, Vec2::new(44.0 - 18.0, 0.0), 44.0, column);
        assert!(held.contains(&Action::Right), "a pointer on Turn Right turns right");
        assert!((yaw + 24.0 / 60.0).abs() < 1e-6, "was {yaw}");
        // Just past the edge the turn starts from zero.
        let (_, yaw) = pad_joystick(Action::Back, Vec2::new(-3.0, 0.0), -21.0, column);
        assert!(yaw > 0.0 && yaw < 0.05, "was {yaw}");
    }

    #[test]
    fn a_held_movement_drag_lasts_over_the_world_outside_its_window() {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        let p = theme.palette();
        let mut time = 0.0;
        let mut frame = |events| {
            time += 1.0 / 60.0;
            let mut rect = Rect::NOTHING;
            let mut held = Vec::new();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    // The world behind the windows, as the central panel draws it.
                    ui.painter().rect_filled(ui.max_rect(), 0.0, p.raised);
                    widgets::Floater::new(
                        "movement-pad-world-test",
                        "Movement",
                        Pos2::new(40.0, 40.0),
                        Vec2::new(160.0, 120.0),
                    )
                    .show(ui.ctx(), &p, &mut true, |ui| {
                        let drag_id = ui.scope_id().with("movement-pad-world-test");
                        let (_, resp) = ui.allocate_exact_size(Vec2::splat(PAD_BUTTON), Sense::click_and_drag());
                        rect = resp.rect;
                        held = pad_gesture(ui, drag_id, &[(resp, Action::Forward)]).0;
                    });
                },
            );
            output.textures_delta.clear();
            (rect, held)
        };
        let moved = |pos| vec![egui::Event::PointerMoved(pos)];
        let primary = |pos, pressed| {
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        frame(vec![]);
        let (rect, _) = frame(vec![]);
        let start = rect.center();
        frame(moved(start));
        frame(primary(start, true));
        let (_, held) = frame(moved(start + Vec2::new(0.0, -5.0)));
        assert_eq!(held, vec![Action::Forward], "held inside the window");
        // Straight above the press, so the joystick neither turns nor
        // leaves Forward, and above the window's top edge.
        let outside = [10.0, 2.0].map(|y| Pos2::new(start.x, y));
        for outside in outside {
            let (_, held) = frame(moved(outside));
            assert!(outside.y < rect.top() - 20.0, "{outside:?} is above the window around {rect:?}");
            assert_eq!(held, vec![Action::Forward], "dragging onto the world at {outside:?} keeps Forward");
        }
        frame(primary(Pos2::new(start.x, 2.0), false));
        let (_, held) = frame(vec![]);
        assert!(held.is_empty(), "releasing over the world stops Forward");
    }

    #[test]
    fn all_opposite_pairs_light_only_the_effective_direction() {
        for (a, b) in [
            (Action::Forward, Action::Back),
            (Action::Left, Action::Right),
            (Action::StrafeLeft, Action::StrafeRight),
            (Action::Up, Action::Down),
        ] {
            for (origin, under) in [(a, b), (b, a)] {
                let effective = pad_without_opposites(vec![origin, under], Some(origin), Some(under));
                assert_eq!(effective, vec![under]);
                assert!(!effective.contains(&origin));
            }
        }
    }

    #[test]
    fn movement_pad_keeps_forward_with_a_turn_and_drops_it_on_the_opposite() {
        assert_eq!(
            pad_without_opposites(vec![Action::Forward, Action::Left], Some(Action::Forward), Some(Action::Left)),
            vec![Action::Forward, Action::Left]
        );
        assert_eq!(
            pad_without_opposites(vec![Action::Forward, Action::Back], Some(Action::Forward), Some(Action::Back)),
            vec![Action::Back]
        );
        assert_eq!(
            pad_without_opposites(vec![Action::Forward], Some(Action::Forward), None),
            vec![Action::Forward]
        );
        assert!(!pad_opposes(Action::Forward, Action::Left));
        assert!(pad_opposes(Action::StrafeLeft, Action::StrafeRight));
        assert!(pad_opposes(Action::Up, Action::Down));
    }

    #[test]
    fn roll_buttons_ramp_stop_on_release_and_level_without_resetting_the_view() {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        let p = theme.palette();
        let keys = KeyBindings::default();
        let mut time = 0.0;
        let mut frame = |events, mouselook| {
            time += 0.05;
            let view = View {
                zoom: 0.5,
                roll: 0.3,
                flying: false,
                always_run: false,
                seated: false,
                run_locked: false,
                fly_locked: false,
                stand_locked: false,
                mouselook,
                keys: &keys,
                free: None,
            };
            let mut out = Output::default();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.set_width(WIDTH);
                    roll_controls(ui, &p, &view, &mut out);
                },
            );
            output.textures_delta.clear();
            out.actions
        };
        frame(vec![], false);
        let event = |pos, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        for (x, sign) in [(15.0, -1.0), (WIDTH - 10.0, 1.0)] {
            let pos = egui::pos2(x, 15.0);
            let first = frame(event(pos, true), false);
            assert!(matches!(first.as_slice(), [ControlAction::RollBy(v)] if v * sign > 0.0));
            let mut last = first;
            for _ in 0..6 {
                last = frame(vec![], false);
            }
            assert!(matches!(last.as_slice(), [ControlAction::RollBy(v)] if v * sign > 0.01));
            assert!(frame(event(pos, false), false).is_empty());
            assert!(frame(vec![], false).is_empty());
        }
        let level = egui::pos2(WIDTH / 2.0, 15.0);
        frame(event(level, true), false);
        assert_eq!(frame(event(level, false), false), vec![ControlAction::LevelRoll]);
        assert!(frame(event(egui::pos2(15.0, 15.0), true), true).is_empty());
    }

    /// #1815: Move on a minimized window opened its camera joysticks.
    #[test]
    fn a_request_expands_a_minimized_window_on_the_tab_asked_for() {
        let ctx = egui::Context::default();
        let (mut camera, mut movement) = (true, false);
        widgets::minimize_floater(&ctx, WINDOW);
        assert!(widgets::floater_minimized(&ctx, WINDOW));
        request(&ctx, &mut camera, &mut movement, true, true);
        assert!(movement, "the movement tab asked for");
        let expand = ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(WINDOW).with(widgets::EXPAND)));
        assert_eq!(expand, Some(true), "the window expands");
        // shown on that tab, the button closes it; again, it opens
        let ctx = egui::Context::default();
        let (mut camera, mut movement) = (false, true);
        request(&ctx, &mut camera, &mut movement, true, true);
        assert!(!movement && !camera);
        request(&ctx, &mut camera, &mut movement, true, true);
        assert!(movement && !camera);
        // a menu item only opens
        request(&ctx, &mut camera, &mut movement, true, false);
        assert!(movement);
    }

    /// The Controls window driven frame by frame, as `App::controls_window`
    /// does.
    struct Harness {
        ctx: egui::Context,
        p: Palette,
        keys: KeyBindings,
        controls: ControlsUi,
        camera: bool,
        movement: bool,
        free: Option<f32>,
        time: f64,
    }

    impl Harness {
        fn new(scale: f32) -> Self {
            let ctx = egui::Context::default();
            let theme = crate::theme::Theme::default();
            theme.apply(&ctx, scale);
            Self {
                ctx,
                p: theme.palette(),
                keys: KeyBindings::default(),
                controls: ControlsUi::default(),
                camera: false,
                movement: false,
                free: None,
                time: 0.0,
            }
        }

        /// Three frames; what the last one drew.
        fn settle(&mut self) -> egui::FullOutput {
            let mut last = None;
            for _ in 0..3 {
                self.time += 0.1;
                let view = View {
                    zoom: 0.5,
                    roll: 0.0,
                    flying: false,
                    always_run: false,
                    seated: false,
                    run_locked: false,
                    fly_locked: false,
                    stand_locked: false,
                    mouselook: false,
                    keys: &self.keys,
                    free: self.free,
                };
                let (controls, camera, movement, p) = (&mut self.controls, &mut self.camera, &mut self.movement, &self.p);
                let mut output = self.ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 1000.0))),
                        time: Some(self.time),
                        ..Default::default()
                    },
                    |ui| {
                        // as App does at the start of the interface's frame
                        crate::ui::close_key::begin(ui.ctx());
                        controls.show(ui.ctx(), p, camera, movement, &view);
                    },
                );
                output.textures_delta.clear();
                last = Some(output);
            }
            last.expect("three frames")
        }

        /// The toolbar's camera (or Move) button.
        fn press(&mut self, want_movement: bool) -> egui::FullOutput {
            request(&self.ctx, &mut self.camera, &mut self.movement, want_movement, true);
            self.settle()
        }
    }

    fn text_rect(output: &egui::FullOutput, label: &str) -> Option<Rect> {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => Some(Rect::from_min_size(text.pos, text.galley.size())),
            _ => None,
        })
    }

    /// One window, in one form: the camera's button and Move's turn it to
    /// their own controls, and each closes what it opened.
    #[test]
    fn each_button_opens_and_closes_its_own_controls() {
        let mut h = Harness::new(1.0);
        let orbit = aurora_i18n::tr!("controls-orbit");
        let output = h.press(false);
        assert!(h.camera && !h.movement && text_rect(&output, orbit).is_some());
        let output = h.press(true);
        assert!(h.movement && !h.camera && text_rect(&output, orbit).is_none());
        h.press(false);
        assert!(h.camera && !h.movement);
        h.press(false);
        assert!(!h.camera && !h.movement, "closed");
        h.press(true);
        h.press(true);
        assert!(!h.camera && !h.movement, "closed from Movement");
        // the free camera takes the window
        h.free = Some(2.0);
        let output = h.press(true);
        assert!(h.camera && !h.movement);
        assert!(text_rect(&output, aurora_i18n::tr!("controls-free-back")).is_some());
    }

    #[test]
    fn the_joysticks_hold_firestorms_keys() {
        assert_eq!(orbit_actions(Vec2::new(0.8, 0.0)), vec![Action::CamOrbitCcw]);
        assert_eq!(orbit_actions(Vec2::new(-0.5, 0.6)), vec![Action::CamOrbitCw, Action::CamOrbitOver]);
        assert!(orbit_actions(Vec2::new(0.1, -0.2)).is_empty());
        assert_eq!(pan_actions(Vec2::new(0.0, -1.0)), vec![Action::CamPanDown]);
        assert_eq!(pan_actions(Vec2::new(1.0, 0.0)), vec![Action::CamPanRight]);
    }

    #[test]
    fn a_raised_flag_opens_the_window_on_its_tab() {
        let mut ui = ControlsUi::default();
        let (mut camera, mut movement) = (false, true);
        sync_tab(&mut ui, &mut camera, &mut movement);
        assert_eq!(ui.tab, Tab::Movement);
        ui.was = (false, true);
        // the toolbar's View while it is open on Movement
        camera = true;
        sync_tab(&mut ui, &mut camera, &mut movement);
        assert_eq!(ui.tab, Tab::Camera);
    }

    /// The joysticks and the zoom on one line, the same room around each,
    /// the whole centred.
    #[test]
    fn the_joysticks_and_the_zoom_are_spread_evenly() {
        let close = |a: f32, b: f32| (a - b).abs() <= 1.0;
        for width in [WIDTH, 276.0, 320.0] {
            let row = Rect::from_min_size(egui::pos2(10.0, 50.0), Vec2::new(width, STICK));
            let s = SticksRow::new(row);
            let y = row.center().y;
            assert!(close(s.orbit.center().y, y) && close(s.zoom.center().y, y) && close(s.pan.center().y, y));
            let left = s.orbit.left() - row.left();
            let gap1 = s.zoom.left() - s.orbit.right();
            let gap2 = s.pan.left() - s.zoom.right();
            let right = row.right() - s.pan.right();
            assert!(close(gap1, gap2), "{gap1} {gap2}");
            assert!(close(left, right), "centred: {left} {right}");
        }
    }

    #[test]
    fn camera_labels_fit_at_normal_and_double_text_size() {
        for scale in [1.0, 2.0] {
            let mut h = Harness::new(scale);
            let output = h.press(false);
            let bounds = [
                aurora_i18n::tr!("controls-tab-camera"),
                aurora_i18n::tr!("controls-orbit"),
                aurora_i18n::tr!("controls-pan"),
            ]
            .map(|label| {
                (
                    label,
                    text_rect(&output, label).unwrap_or_else(|| panic!("missing {label}, scale={scale}")),
                )
            });
            for (index, (label, rect)) in bounds.iter().enumerate() {
                assert!(rect.left() >= 0.0 && rect.right() <= 900.0, "{label}: {rect:?}, scale={scale}");
                for (other, other_rect) in &bounds[index + 1..] {
                    assert!(
                        !rect.shrink(0.5).intersects(other_rect.shrink(0.5)),
                        "{label} {rect:?} overlaps {other} {other_rect:?}, scale={scale}"
                    );
                }
            }
        }
    }

    #[test]
    fn french_stick_captions_use_their_whole_columns_at_double_text_size() {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 2.0);
        let p = theme.palette();
        let row = Rect::from_min_size(egui::pos2(10.0, 10.0), Vec2::new(414.0, STICK));
        let at = SticksRow::new(row);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            stick_captions(ui, &p, &at, row.bottom(), ["Orbite", "Panoramique"]);
        });
        output.textures_delta.clear();
        for (name, left, right) in [
            ("Orbite", row.left(), at.zoom.left()),
            ("Panoramique", at.zoom.right(), row.right()),
        ] {
            let text = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.text() == name => Some(text),
                    _ => None,
                })
                .expect("the joystick caption");
            assert_eq!(text.galley.rows.len(), 1, "{name} should fit on one line");
            let bounds = Rect::from_min_size(text.pos, text.galley.size());
            assert!(
                bounds.left() >= left && bounds.right() <= right,
                "{name}: {bounds:?} leaves its column {left}..{right}"
            );
        }
    }

    #[test]
    fn the_free_camera_buttons_and_speed_have_their_places() {
        let close = |a: f32, b: f32| (a - b).abs() <= 1.0;
        let c = FreeColumn::new(egui::pos2(13.0, 56.0));
        assert!(close((c.up.top() + c.down.bottom()) / 2.0, 56.0) && close(c.up.center().x, 13.0));
        assert!(close(c.down.top() - c.up.bottom(), ROW_GAP));
        let f = FieldRow::new(Rect::from_min_size(Pos2::ZERO, Vec2::new(236.0, 21.0)), 43.0, 44.0);
        assert!(close(f.slider.left(), 49.0) && close(f.slider.right(), 186.0), "{:?}", f.slider);
        assert!(close(f.value.right(), 236.0));
    }

    #[test]
    fn the_free_camera_joysticks_start_past_their_dead_zone() {
        assert_eq!(past_dead_zone(Vec2::new(0.2, 0.0)), Vec2::ZERO);
        let half = past_dead_zone(Vec2::new(0.0, (1.0 + DEAD_ZONE) / 2.0));
        assert!((half.y - 0.5).abs() < 1e-5 && half.x == 0.0);
        let full = past_dead_zone(Vec2::new(-1.0, 0.0));
        assert!((full.x + 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_speed_reads_and_types_in_metres_a_second() {
        // (in the viewer's language: "0.5 m/s", "0,5 m/s" or "0.5ｍ／ｓ")
        let written = |speed: &str| aurora_i18n::tr!("controls-free-speed-value", speed = speed);
        assert_eq!(speed_text(2.0), written("2"));
        assert!(speed_text(0.5).starts_with('0') && speed_text(0.5).contains('5'));
        assert_eq!(speed_text(12.4), written("12"), "whole metres from 10");
        assert_eq!(parse_speed("3 m/s"), Some(3.0));
        assert_eq!(parse_speed(" 12"), Some(12.0));
        assert_eq!(parse_speed("vite"), None);
    }

    #[test]
    fn the_buttons_show_the_letter_of_the_layout() {
        let keys = KeyBindings::default();
        let forward = pad_binding(&keys, Action::Forward).expect("forward is bound");
        assert!(matches!(&forward.input, crate::keybinds::Input::Key(k) if k.starts_with("Key")));
        // the slides borrow the turn's key with Shift
        let slide = pad_binding(&keys, Action::StrafeLeft).expect("a slide key");
        assert!(slide.shift);
    }

    #[test]
    fn the_run_and_fly_modes_are_greyed_when_refused_and_landing_never_is() {
        let keys = KeyBindings::default();
        let view = |flying: bool, run_locked: bool, fly_locked: bool| View {
            zoom: 0.5,
            roll: 0.0,
            flying,
            always_run: false,
            seated: false,
            run_locked,
            fly_locked,
            stand_locked: false,
            mouselook: false,
            keys: &keys,
            free: None,
        };
        let free = view(false, false, false);
        for action in [ControlAction::Walk, ControlAction::Run, ControlAction::Fly] {
            assert!(!mode_locked(&free, &action), "{action:?}");
        }
        // @alwaysrun: Run alone
        let no_run = view(false, true, false);
        assert!(mode_locked(&no_run, &ControlAction::Run));
        assert!(!mode_locked(&no_run, &ControlAction::Walk) && !mode_locked(&no_run, &ControlAction::Fly));
        // no takeoff: Fly alone, and only on the ground
        let no_fly = view(false, false, true);
        assert!(mode_locked(&no_fly, &ControlAction::Fly));
        assert!(!mode_locked(&no_fly, &ControlAction::Walk) && !mode_locked(&no_fly, &ControlAction::Run));
        assert!(
            !mode_locked(&view(true, false, true), &ControlAction::Fly),
            "the Fly mode still lands"
        );
    }
}
