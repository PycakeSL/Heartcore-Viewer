// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloaterperformance.cpp, newview/fsfloaterperformance.h
//     Copyright (C) 2021, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/skins/default/xui/en/floater_fs_performance.xml,
//   newview/skins/default/xui/en/panel_fs_performance_autotune.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Target frame rate: the Legacy Viewer's Autotune (settings/autotune.rs),
//! as its Performance window has it (floater_fs_performance.xml: Target
//! Frame Rate, Start / Stop, Continuous, Tuning Strategy;
//! panel_fs_performance_autotune.xml: distance-based optimization, farthest
//! full avatar, minimum distance), under the frame rate's graph. The
//! "preferred distance" is the user's own draw distance here: Autotune never
//! goes above it.

use crate::settings::autotune::{
    self, Config, IMPOSTOR_DISTANCE_MAX, IMPOSTOR_DISTANCE_MIN, MIN_DD_MAX, Status, Strategy, TARGET_FPS_MAX, TARGET_FPS_MIN, Tuned,
};
use crate::theme::Palette;
use crate::ui::widgets::{self, ActionKind};
use aurora_i18n::tr;
use egui::{Color32, pos2, vec2};

const SMALL: f32 = 11.0;
const BODY: f32 = 12.0;
/// Room beside a slider for its value and unit.
const VALUE_W: f32 = 66.0;

/// What the window shows of Autotune, filled by the app each frame.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub config: Config,
    pub status: Status,
    /// The median frame time measured (ms).
    pub frame_ms: Option<f32>,
    /// The rate the loop is held to (frame limiter, vsync), 0 for none.
    pub held_to: f32,
    /// The values live, and the user's own.
    pub live: Tuned,
    pub user: Tuned,
    /// Whether "Keep these settings" may be pressed (not under the photo
    /// quality).
    pub can_keep: bool,
}

impl Default for View {
    fn default() -> Self {
        let t = Tuned {
            draw_distance: 0.0,
            max_avatars: 0,
        };
        Self {
            config: Config::default(),
            status: Status::Off,
            frame_ms: None,
            held_to: 0.0,
            live: t,
            user: t,
            can_keep: true,
        }
    }
}

/// What the section asks of the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Start,
    /// Stop, the user's values back.
    Stop,
    /// After a run without "Continuous": the values found become the user's.
    Keep,
    /// A choice changed.
    Config(Config),
}

fn status_text(status: Status) -> &'static str {
    match status {
        Status::Off => tr!("autotune-status-off"),
        Status::Waiting => tr!("autotune-status-waiting"),
        Status::Lowering => tr!("autotune-status-lowering"),
        Status::OnTarget => tr!("autotune-status-on-target"),
        Status::CannotReach => tr!("autotune-status-cannot-reach"),
        Status::Finished => tr!("autotune-status-finished"),
    }
}

fn status_color(p: &Palette, status: Status) -> egui::Color32 {
    match status {
        Status::Off => p.muted_dim,
        Status::Waiting => p.muted,
        Status::Lowering => p.warn,
        Status::OnTarget | Status::Finished => p.success,
        Status::CannotReach => p.danger,
    }
}

/// The section under the frame rate's graph, folded by default. Returns
/// what the user asked for.
pub(super) fn show(ui: &mut egui::Ui, p: &Palette, v: &View) -> Vec<Request> {
    let mut out = Vec::new();
    let unfold = ui.ctx().data_mut(|d| d.remove_temp::<bool>(unfold_id()));
    // (the window stays within the screen: the rows scroll)
    let height = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 56.0).max(140.0);
    let section = widgets::collapsing_forced(ui, p, "perf-autotune", tr!("autotune-title"), false, unfold, |ui| {
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("perf-autotune-rows")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| section(ui, p, v, &mut out));
    });
    state(ui, p, section.header.rect, v.status);
    section.header.on_hover_text(tr!("autotune-sub"));
    out
}

/// The section unfolded (the demo).
pub fn unfold(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(unfold_id(), true));
}

fn unfold_id() -> egui::Id {
    egui::Id::unique(("perf", "autotune-unfold"))
}

/// Where Autotune stands, at the right end of the section's header, cut
/// where its title ends.
fn state(ui: &egui::Ui, p: &Palette, header: egui::Rect, status: Status) {
    let title = ui
        .painter()
        .layout_no_wrap(tr!("autotune-title").to_owned(), egui::TextStyle::Body.resolve(ui.style()), p.ink);
    let room = (header.width() - title.size().x - 48.0).max(1.0);
    let state = widgets::elided_galley(ui, egui::RichText::new(status_text(status)).size(SMALL), room);
    let at = pos2(header.right() - state.size().x - 4.0, header.center().y - state.size().y / 2.0);
    ui.painter()
        .circle_filled(pos2(at.x - 7.0, header.center().y), 3.0, status_color(p, status));
    ui.painter().galley(at, state, p.muted);
}

fn text(ui: &mut egui::Ui, s: impl Into<String>, size: f32, color: Color32) -> egui::Response {
    ui.label(egui::RichText::new(s).size(size).color(color))
}

/// A slider under its name, the window being narrow.
fn slider(ui: &mut egui::Ui, p: &Palette, name: &str, slider: egui::Slider<'_>) -> egui::Response {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        text(ui, name, BODY, if ui.is_enabled() { p.ink } else { p.muted_dim });
        ui.spacing_mut().slider_width = (ui.available_width() - VALUE_W).max(60.0);
        ui.add(slider)
    })
    .inner
}

/// A name, its value at the right end and, under it, what it compares to.
fn row(ui: &mut egui::Ui, p: &Palette, name: &str, value: String, sub: String) {
    ui.horizontal(|ui| {
        text(ui, name, SMALL, p.muted);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            text(ui, value, BODY, p.ink).on_hover_text(sub);
        });
    });
}

fn section(ui: &mut egui::Ui, p: &Palette, v: &View, out: &mut Vec<Request>) {
    let mut config = v.config.clone();
    let running = matches!(
        v.status,
        Status::Waiting | Status::Lowering | Status::OnTarget | Status::CannotReach
    );
    ui.spacing_mut().item_spacing.y = 6.0;
    // the target and Start / Stop (floater_fs_performance.xml)
    slider(
        ui,
        p,
        tr!("autotune-target"),
        egui::Slider::new(&mut config.target_fps, TARGET_FPS_MIN..=TARGET_FPS_MAX)
            .logarithmic(true)
            .integer()
            .suffix(tr!("autotune-fps-suffix")),
    )
    .on_hover_text(tr!("autotune-target-tip"));
    let target = autotune::effective_target(&config, v.held_to);
    if target < config.target_fps as f32 {
        text(
            ui,
            tr!("autotune-capped", fps = aurora_i18n::number(f64::from(target), 0)),
            SMALL,
            p.muted,
        );
    }
    let button = vec2(ui.available_width(), 26.0);
    if running {
        if widgets::action_button(ui, p, "player-stop-filled", tr!("autotune-stop"), ActionKind::Flat, button)
            .on_hover_text(tr!("autotune-stop-tip"))
            .clicked()
        {
            out.push(Request::Stop);
        }
    } else if widgets::action_button(ui, p, "player-play-filled", tr!("autotune-start"), ActionKind::Primary, button)
        .on_hover_text(tr!("autotune-start-tip"))
        .clicked()
    {
        out.push(Request::Start);
    }
    // a run without "Continuous" done: keep or give back
    if v.status == Status::Finished {
        text(ui, tr!("autotune-finished-note"), SMALL, p.ink);
        if widgets::action_button(ui, p, "restore", tr!("autotune-give-back"), ActionKind::Flat, button).clicked() {
            out.push(Request::Stop);
        }
        // (not while the photo quality holds the values: it gives the
        // user's from before back at its end)
        if widgets::action_button_if(ui, p, "check", tr!("autotune-keep"), ActionKind::Flat, button, v.can_keep)
            .on_hover_text(tr!("autotune-keep-tip"))
            .on_disabled_hover_text(tr!("autotune-keep-photo-tip"))
            .clicked()
        {
            out.push(Request::Keep);
        }
    }
    widgets::switch_labeled_wrapped(ui, p, &mut config.continuous, tr!("autotune-continuous"))
        .on_hover_text(tr!("autotune-continuous-tip"));
    if config.continuous {
        widgets::switch_labeled_wrapped(ui, p, &mut config.keep_continuous, tr!("autotune-keep-continuous"));
    }

    // where it stands: the frame rate measured, the values live against the
    // user's
    widgets::divider(ui, p);
    let fps = v.frame_ms.filter(|ms| *ms > 0.0).map(|ms| 1000.0 / ms);
    row(
        ui,
        p,
        tr!("autotune-measured"),
        fps.map_or("–".into(), |f| {
            tr!("autotune-fps-value", fps = aurora_i18n::number(f64::from(f), 0))
        }),
        tr!("autotune-of-target", fps = aurora_i18n::number(f64::from(target), 0)),
    );
    row(
        ui,
        p,
        tr!("autotune-draw-distance"),
        tr!("autotune-metres", value = aurora_i18n::number(f64::from(v.live.draw_distance), 0)),
        tr!(
            "autotune-yours-metres",
            value = aurora_i18n::number(f64::from(v.user.draw_distance), 0)
        ),
    );
    row(
        ui,
        p,
        tr!("autotune-avatars-full"),
        aurora_i18n::integer(i64::from(v.live.max_avatars)),
        tr!("autotune-yours-count", value = aurora_i18n::integer(i64::from(v.user.max_avatars))),
    );

    // what it may change (Tuning Strategy, the autotune panel)
    widgets::divider(ui, p);
    text(ui, tr!("autotune-strategy"), SMALL, p.muted);
    widgets::radio_value(ui, p, &mut config.strategy, Strategy::AvatarsOnly, tr!("autotune-strategy-avatars"));
    widgets::radio_value(
        ui,
        p,
        &mut config.strategy,
        Strategy::AvatarsAndScene,
        tr!("autotune-strategy-both"),
    );
    ui.add_enabled_ui(config.strategy == Strategy::AvatarsAndScene, |ui| {
        slider(
            ui,
            p,
            tr!("autotune-min-distance"),
            egui::Slider::new(&mut config.min_draw_distance, autotune::DD_FLOOR..=MIN_DD_MAX)
                .step_by(1.0)
                .suffix(tr!("autotune-metre-suffix")),
        )
        .on_hover_text(tr!("autotune-min-distance-tip"));
    });
    widgets::switch_labeled_wrapped(ui, p, &mut config.by_distance, tr!("autotune-by-distance"))
        .on_hover_text(tr!("autotune-by-distance-tip"));
    ui.add_enabled_ui(config.by_distance, |ui| {
        slider(
            ui,
            p,
            tr!("autotune-farthest-full"),
            egui::Slider::new(&mut config.impostor_distance, IMPOSTOR_DISTANCE_MIN..=IMPOSTOR_DISTANCE_MAX)
                .step_by(1.0)
                .suffix(tr!("autotune-metre-suffix")),
        );
    });
    text(ui, tr!("autotune-safety-note"), SMALL, p.muted);
    text(ui, tr!("autotune-spared-note"), SMALL, p.muted);
    config.sanitize();
    if config != v.config {
        out.push(Request::Config(config));
    }
}
