//! Performance window: the frame rate, the frame times and their graph, and
//! the target frame rate (`autotune`).

pub mod autotune;

use crate::theme::Palette;
use crate::ui::widgets::Floater;
use aurora_net::NetStatsSnapshot;
use egui::{Color32, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::collections::VecDeque;
use std::time::Instant;

/// Frames kept for the graph and the min / max (4 s at 60 images/s).
const HISTORY: usize = 240;
/// Time constant of the network rates' smoothing (s): calm numbers at any
/// frame rate.
const SMOOTHING_S: f32 = 0.6;
/// Time constant of the graph scale easing down (s).
const GRAPH_EASE_S: f32 = 1.5;
/// How often the numbers are refreshed (s): slow enough to be read.
const REFRESH_S: f32 = 0.5;
pub(crate) const WINDOW_W: f32 = 236.0;
/// The two sides of the window around its content: margins and border.
pub(crate) const SIDES: f32 = 22.0;
/// Height of the window, the target frame rate folded: only to place the
/// other windows of a first launch around it.
pub(crate) const WINDOW_H: f32 = 210.0;
const GRAPH_H: f32 = 64.0;
/// Lowest top of the graph scale (images/s).
const GRAPH_MIN_TOP: f32 = 72.0;

/// Network rate samples kept for the graph (one per second).
const NET_HISTORY: usize = 60;
/// Lowest top of the network graph scale (kb/s).
const NET_MIN_TOP: f32 = 10.0;

/// Frame times (ms) over the history.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct FrameStats {
    pub avg: f32,
    pub min: f32,
    pub max: f32,
}

fn frame_stats(frames: &VecDeque<f32>) -> FrameStats {
    if frames.is_empty() {
        return FrameStats::default();
    }
    let (mut min, mut max, mut sum) = (f32::MAX, 0.0f32, 0.0);
    for &f in frames {
        min = min.min(f);
        max = max.max(f);
        sum += f;
    }
    FrameStats {
        avg: sum / frames.len() as f32,
        min,
        max,
    }
}

/// A rate in the unit that reads best: kb/s, Mb/s or Gb/s.
pub(crate) fn fmt_rate(kbps: f32) -> String {
    if kbps >= 1e6 {
        format!("{:.2} Gb/s", kbps / 1e6)
    } else if kbps >= 1e3 {
        format!("{:.1} Mb/s", kbps / 1e3)
    } else {
        format!("{kbps:.0} kb/s")
    }
}

fn fps_of(ms: f32) -> f32 {
    1000.0 / ms.max(0.1)
}

/// The frames shown and drawn a second while DLSS or FSR frame generation
/// shows frames (shown, drawn), else None: the top bar counts the shown
/// ones. The two never run together (DLSS's needs DLSS, FSR's TAA or FSR).
pub(crate) fn fg_rates() -> Option<(f32, f32)> {
    use aurora_render::DlssFgShown as S;
    let fg = aurora_render::dlss_fg_status();
    (matches!(fg.shown, S::Presenter | S::TwoPresents(_) | S::Streamline(None)) && fg.shown_fps > 0.0)
        .then_some((fg.shown_fps, fg.drawn_fps))
        .or_else(aurora_render::fsr_fg_rates)
}

/// Frames shown per frame drawn by frame generation over the last second,
/// while it shows frames: DLSS's from its frames shown per real frame
/// presented (frames drawn that its presenter did not take do not lower
/// it), FSR's from its pacing thread's rates.
pub(crate) fn fg_shown_per_drawn() -> Option<f32> {
    use aurora_render::DlssFgShown as S;
    let fg = aurora_render::dlss_fg_status();
    if matches!(fg.shown, S::Presenter | S::TwoPresents(_) | S::Streamline(None)) && fg.per_drawn > 0.0 {
        return Some(fg.per_drawn);
    }
    aurora_render::fsr_fg_rates()
        .filter(|(_, drawn)| *drawn > 0.0)
        .map(|(shown, drawn)| shown / drawn)
}

/// Frame generation's tag, "FG" on the colour of the rate it follows, laid out
/// for a frame rate of `size` points: it follows each rate that counts the
/// frames shown (the top bars, the Performance window).
pub(crate) fn fg_tag_galley(ui: &egui::Ui, size: f32) -> std::sync::Arc<egui::Galley> {
    let font = egui::FontId::new((size * 0.8).max(9.0), crate::ui::fonts::semibold(ui.ctx()));
    // its ink is given when painted (`paint_fg_tag`)
    ui.painter()
        .layout_no_wrap(aurora_i18n::tr!("fg-tag").to_owned(), font, Color32::PLACEHOLDER)
}

/// The tag's size around its text.
pub(crate) fn fg_tag_size(galley: &egui::Galley) -> egui::Vec2 {
    vec2((galley.size().x + 8.0).round(), (galley.size().y + 1.0).round())
}

/// Paints the tag in `rect`, on `fill`: the colour of the frames shown
/// (teal, amber or red, as the counter beside it).
pub(crate) fn paint_fg_tag(ui: &egui::Ui, p: &Palette, galley: std::sync::Arc<egui::Galley>, rect: egui::Rect, fill: Color32) {
    ui.painter().rect_filled(rect, crate::ui::widgets::inner_radius(ui.visuals()), fill);
    let left = rect.center().x - galley.size().x / 2.0;
    crate::ui::widgets::paint_row_text(ui.painter(), galley, left, rect.center().y, p.bar);
}

/// The tag in a layout, with its hover.
pub(crate) fn fg_tag(ui: &mut egui::Ui, p: &Palette, size: f32, fill: Color32) -> egui::Response {
    let galley = fg_tag_galley(ui, size);
    let (rect, resp) = ui.allocate_exact_size(fg_tag_size(&galley), Sense::hover());
    paint_fg_tag(ui, p, galley, rect, fill);
    // (FSR's frame generation when it is the one that runs; on a Mac the
    // same pacing thread shows MetalFX's frames)
    resp.on_hover_text(if aurora_render::fsr_fg_rates().is_some() {
        if cfg!(target_os = "macos") {
            aurora_i18n::tr!("fg-tag-tip-metalfx")
        } else {
            aurora_i18n::tr!("fg-tag-tip-fsr")
        }
    } else {
        aurora_i18n::tr!("fg-tag-tip")
    })
}

/// Top of the graph scale (images/s) for these frames: above the fast
/// ones, ignoring the 2 % fastest (a lone very short frame after a long
/// one would squash the whole graph).
fn graph_top(frames: &VecDeque<f32>) -> f32 {
    let mut fps: Vec<f32> = frames.iter().map(|&ms| fps_of(ms)).collect();
    if fps.is_empty() {
        return GRAPH_MIN_TOP;
    }
    fps.sort_by(f32::total_cmp);
    let fast = fps[(fps.len() - 1) * 98 / 100];
    (fast * 1.15).max(GRAPH_MIN_TOP)
}

/// Step between the graph marks (images/s, kb/s): the smallest round
/// value (1, 2 or 5 times a power of ten) giving at most three marks under
/// `top`, far enough apart for their labels.
fn grid_step(top: f32) -> f32 {
    let min = (top / 4.0).max(1e-3);
    let mut pow = 10f32.powf(min.log10().floor());
    loop {
        for nice in [1.0, 2.0, 5.0] {
            if nice * pow >= min {
                return nice * pow;
            }
        }
        pow *= 10.0;
    }
}

/// Weight of a new sample in an exponential moving average with time
/// constant `tau_s`, after `dt_ms` (independent of the frame rate).
fn ease(dt_ms: f32, tau_s: f32) -> f32 {
    1.0 - (-dt_ms / 1000.0 / tau_s).exp()
}

fn smooth<const N: usize>(avg: &mut [f32; N], now: &[f32; N], k: f32) {
    for (a, n) in avg.iter_mut().zip(now) {
        *a += (n - *a) * k;
    }
}

pub struct PerfData {
    pub frame_ms: VecDeque<f32>,
    pub fps: f32,
    /// Frame times, refreshed with `fps`.
    pub frames: FrameStats,
    last_fps_update: Instant,
    frames_since: u32,
    /// Counters at the last rate sample; None before the first frame (the
    /// first rate must not count everything received since the start).
    pub net_prev: Option<NetStatsSnapshot>,
    pub net_rate: (f32, f32, f32, f32), // pkts in/s, pkts out/s, kbps in, kbps out
    last_net: Instant,
    /// Top of the graph scale (images/s): follows the fast frames, eases down.
    graph_top: f32,
    /// Network rates (kb/s) per second: (in, UDP + HTTP; out).
    net_hist: VecDeque<(f32, f32)>,
    /// The last one, smoothed for the bar.
    net_live: [f32; 2],
    /// Top of the network graph scale (kb/s), eased like `graph_top`.
    net_top: f32,
}

impl Default for PerfData {
    fn default() -> Self {
        PerfData {
            frame_ms: VecDeque::with_capacity(HISTORY),
            fps: 0.0,
            frames: FrameStats::default(),
            last_fps_update: Instant::now(),
            frames_since: 0,
            net_prev: None,
            net_rate: (0.0, 0.0, 0.0, 0.0),
            last_net: Instant::now(),
            graph_top: GRAPH_MIN_TOP,
            net_hist: VecDeque::with_capacity(NET_HISTORY),
            net_live: [0.0; 2],
            net_top: NET_MIN_TOP,
        }
    }
}

impl PerfData {
    pub fn frame(&mut self, dt_ms: f32, net: NetStatsSnapshot) {
        if self.frame_ms.len() >= HISTORY {
            self.frame_ms.pop_front();
        }
        self.frame_ms.push_back(dt_ms);
        let k = ease(dt_ms, SMOOTHING_S);
        let target = graph_top(&self.frame_ms);
        self.graph_top = if target > self.graph_top {
            target
        } else {
            self.graph_top + (target - self.graph_top) * ease(dt_ms, GRAPH_EASE_S)
        };

        self.frames_since += 1;
        let el = self.last_fps_update.elapsed().as_secs_f32();
        if el >= REFRESH_S {
            self.fps = self.frames_since as f32 / el;
            self.frames_since = 0;
            self.last_fps_update = Instant::now();
            self.frames = frame_stats(&self.frame_ms);
        }
        let p = *self.net_prev.get_or_insert_with(|| {
            self.last_net = Instant::now();
            net
        });
        let nel = self.last_net.elapsed().as_secs_f32();
        if nel >= 1.0 {
            self.net_rate = (
                net.packets_in.saturating_sub(p.packets_in) as f32 / nel,
                net.packets_out.saturating_sub(p.packets_out) as f32 / nel,
                net.bytes_in.saturating_sub(p.bytes_in) as f32 * 8.0 / 1000.0 / nel,
                net.bytes_out.saturating_sub(p.bytes_out) as f32 * 8.0 / 1000.0 / nel,
            );
            let asset_kbps = net.http_bytes.saturating_sub(p.http_bytes) as f32 * 8.0 / 1000.0 / nel;
            self.net_prev = Some(net);
            self.last_net = Instant::now();
            if self.net_hist.len() >= NET_HISTORY {
                self.net_hist.pop_front();
            }
            self.net_hist.push_back((self.net_rate.2 + asset_kbps, self.net_rate.3));
        }
        if let Some(&(i, o)) = self.net_hist.back() {
            smooth(&mut self.net_live, &[i, o], k);
        }
        let busiest = self.net_hist.iter().fold(0.0f32, |m, &(i, o)| m.max(i).max(o));
        let target = (busiest * 1.15).max(NET_MIN_TOP);
        self.net_top = if target > self.net_top {
            target
        } else {
            self.net_top + (target - self.net_top) * ease(dt_ms, GRAPH_EASE_S)
        };
    }
}

/// The window's id.
pub(crate) const WINDOW: &str = "perf";

pub struct PerfView<'a> {
    pub data: &'a PerfData,
    pub autotune: &'a autotune::View,
}

/// Where the window stands before the user moves it: under the mini-map of
/// a first launch (`minimap::default_rect`), on its right edge.
pub(crate) fn default_pos(work: egui::Rect, width: f32) -> egui::Pos2 {
    let map = super::minimap::default_rect(work);
    pos2(map.right() - width - SIDES, map.bottom() + super::layout::GAP)
}

/// The window: the frame rate, its graph, and the target frame rate.
/// Returns what the target frame rate asks of the app.
pub fn show(ctx: &egui::Context, p: &Palette, v: &PerfView, open: &mut bool) -> Vec<autotune::Request> {
    let mut requests = Vec::new();
    Floater::new(
        WINDOW,
        aurora_i18n::tr!("common-performance"),
        default_pos(super::layout::work_area(ctx), WINDOW_W),
        vec2(WINDOW_W, 0.0),
    )
    .fixed()
    .help(aurora_i18n::tr!("ui-perf-the-graph-shows-fps-over-the-last-few-seconds"))
    .show(ctx, p, open, |ui| {
        ui.set_width(WINDOW_W);
        headline(ui, p, v.data);
        ui.add_space(6.0);
        graph(ui, p, v.data);
        ui.add_space(4.0);
        requests = autotune::show(ui, p, v.autotune);
    });
    requests
}

fn fps_color(p: &Palette, fps: f32) -> Color32 {
    if fps >= 55.0 {
        p.teal
    } else if fps >= 28.0 {
        p.amber
    } else {
        p.danger
    }
}

/// Frame rate on the left, average / min / max frame time on the right.
/// While frame generation shows frames, the card reads like the top bar:
/// the frames shown and their time apart (60 images/s, 16.7 ms), the
/// frames drawn and their time under them (30 drawn, 33.3 ms), so that
/// turning it on does not read as frames twice as slow.
fn headline(ui: &mut egui::Ui, p: &Palette, d: &PerfData) {
    let fg = fg_rates();
    let fps = fg.map_or(d.fps, |(shown, _)| shown);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            RichText::new(aurora_i18n::number(fps as f64, 0))
                .size(28.0)
                .strong()
                .color(fps_color(p, fps)),
        );
        if fg.is_some() {
            fg_tag(ui, p, 15.0, fps_color(p, fps));
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(if fg.is_some() { 4.0 } else { 12.0 });
            ui.label(RichText::new("images/s").size(11.0).color(p.muted));
            if let Some((_, drawn)) = fg {
                let drawn = aurora_i18n::number(f64::from(drawn), 0);
                ui.label(
                    RichText::new(aurora_i18n::tr!("perf-drawn", drawn = drawn.as_str()))
                        .size(11.0)
                        .color(p.muted),
                );
            }
        });
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(3.0);
            match fg {
                Some((shown, _)) => {
                    ui.label(RichText::new(format!("{:.1} ms", frame_ms_at(shown))).size(15.0).color(p.ink));
                    let ms = aurora_i18n::number_text(&format!("{:.1}", d.frames.avg));
                    ui.label(
                        RichText::new(aurora_i18n::tr!("perf-drawn-ms", ms = ms.as_str()))
                            .size(11.0)
                            .color(p.muted),
                    );
                }
                None => {
                    ui.label(RichText::new(format!("{:.1} ms", d.frames.avg)).size(15.0).color(p.ink));
                    ui.label(
                        RichText::new(aurora_i18n::tr!(
                            "status-min-max",
                            value0 = aurora_i18n::number_text(&format!("{:.1}", d.frames.min)),
                            value1 = aurora_i18n::number_text(&format!("{:.1}", d.frames.max))
                        ))
                        .size(11.0)
                        .color(p.muted),
                    );
                }
            }
        });
    });
}

/// The time between frames at this rate (ms).
fn frame_ms_at(fps: f32) -> f32 {
    1000.0 / fps.max(0.1)
}

/// Images/s of the last seconds, frame by frame (a dip is a hitch): a line
/// over a light area, the 60 and 30 images/s marks, and the frame under
/// the pointer.
fn graph(ui: &mut egui::Ui, p: &Palette, d: &PerfData) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), GRAPH_H), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, ui.visuals().window_corner_radius, p.field);
    let top = d.graph_top.max(1.0);
    let plot = rect.shrink2(vec2(0.0, 4.0));
    let y = |fps: f32| plot.bottom() - (fps / top).min(1.0) * plot.height();

    // marks at round values that follow the scale (50 / 100 / 150 at
    // 160 images/s, 20 / 40 / 60 at 60)
    let mark_font = egui::FontId::proportional(9.0);
    let grid = grid_step(top);
    let mut fps = grid;
    while fps < top * 0.95 {
        let ly = y(fps).round() + 0.5;
        painter.extend(egui::Shape::dashed_line(
            &[pos2(rect.left() + 4.0, ly), pos2(rect.right() - 42.0, ly)],
            Stroke::new(1.0, p.raised),
            3.0,
            3.0,
        ));
        painter.text(
            pos2(rect.right() - 4.0, ly),
            egui::Align2::RIGHT_CENTER,
            aurora_i18n::tr!("status-fps-fps", fps = aurora_i18n::number_text(&format!("{:.0}", fps))),
            mark_font.clone(),
            p.muted_dim,
        );
        fps += grid;
    }

    let n = d.frame_ms.len();
    if n < 2 {
        return;
    }
    let step = rect.width() / (HISTORY - 1) as f32;
    let x0 = rect.right() - (n - 1) as f32 * step;
    let points: Vec<egui::Pos2> = d
        .frame_ms
        .iter()
        .enumerate()
        .map(|(i, &ms)| pos2(x0 + i as f32 * step, y(fps_of(ms))))
        .collect();
    // area under the line: a strip of quads down to the bottom
    let fill = p.violet.gamma_multiply(0.14);
    let mut mesh = egui::Mesh::default();
    for (i, pt) in points.iter().enumerate() {
        mesh.colored_vertex(*pt, fill);
        mesh.colored_vertex(pos2(pt.x, rect.bottom()), fill);
        if i > 0 {
            let k = i as u32 * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    painter.add(mesh);
    painter.add(egui::Shape::line(points.clone(), Stroke::new(1.5, p.violet_light)));

    if let Some(pos) = resp.hover_pos() {
        let i = (((pos.x - x0) / step).round().max(0.0) as usize).min(n - 1);
        let pt = points[i];
        let ms = d.frame_ms[i];
        painter.line_segment([pos2(pt.x, rect.top()), pos2(pt.x, rect.bottom())], Stroke::new(1.0, p.muted_dim));
        painter.circle(pt, 3.5, p.violet_light, Stroke::new(2.0, p.field));
        let text = aurora_i18n::tr!(
            "perf-frame-tooltip",
            fps = aurora_i18n::number(fps_of(ms) as f64, 0),
            ms = aurora_i18n::number(ms as f64, 1)
        );
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(11.0), p.ink);
        let size = galley.size() + vec2(10.0, 4.0);
        // beside the line, on the side with room
        let left = pt.x + 6.0 + size.x > rect.right();
        let x = if left { pt.x - 6.0 - size.x } else { pt.x + 6.0 };
        let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), size);
        painter.rect_filled(r, ui.visuals().window_corner_radius, p.panel);
        painter.galley(r.min + vec2(5.0, 2.0), galley, p.ink);
    }
}

/// The network rates of the last minute in `rect`: incoming, a line over a
/// light area, and outgoing, on the window's scale, `inset` above and
/// below. Shared by the window's graph and the islands' small one (the
/// system island's tooltip and traffic indicator), on the same data; None
/// before two samples. Returns the two lines' points.
pub fn net_curve(painter: &egui::Painter, p: &Palette, rect: Rect, inset: f32, d: &PerfData) -> Option<(Vec<egui::Pos2>, Vec<egui::Pos2>)> {
    let n = d.net_hist.len();
    if n < 2 {
        return None;
    }
    let top = d.net_top.max(1.0);
    let plot = rect.shrink2(vec2(0.0, inset));
    let y = |kbps: f32| plot.bottom() - (kbps / top).min(1.0) * plot.height();
    let step = rect.width() / (NET_HISTORY - 1) as f32;
    let x0 = rect.right() - (n - 1) as f32 * step;
    let x = |i: usize| x0 + i as f32 * step;
    let ins: Vec<egui::Pos2> = d.net_hist.iter().enumerate().map(|(i, s)| pos2(x(i), y(s.0))).collect();
    let outs: Vec<egui::Pos2> = d.net_hist.iter().enumerate().map(|(i, s)| pos2(x(i), y(s.1))).collect();
    let fill = p.teal.gamma_multiply(0.12);
    let mut mesh = egui::Mesh::default();
    for (i, pt) in ins.iter().enumerate() {
        mesh.colored_vertex(*pt, fill);
        mesh.colored_vertex(pos2(pt.x, rect.bottom()), fill);
        if i > 0 {
            let k = i as u32 * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    painter.add(mesh);
    painter.add(egui::Shape::line(outs.clone(), Stroke::new(1.5, p.rose)));
    painter.add(egui::Shape::line(ins.clone(), Stroke::new(1.5, p.teal)));
    Some((ins, outs))
}

/// The incoming rate of the last sample (kb/s, UDP and HTTP), the
/// outgoing one.
pub fn last_rates(d: &PerfData) -> (f32, f32) {
    d.net_hist.back().copied().unwrap_or_default()
}

/// The demo has no circuit: counters that grow like a session's traffic
/// (about 1.2 Mb/s in and 100 kb/s out, in waves), added to the network's,
/// so that the graphs of the window and the bars show a minute of traffic
/// through the same data (`PerfData::frame`).
pub fn demo_traffic(net: &mut NetStatsSnapshot) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let t = START.get_or_init(Instant::now).elapsed().as_secs_f64();
    net.bytes_in += demo_count(150_000.0, t) as u64;
    net.bytes_out += demo_count(12_000.0, t) as u64;
    net.packets_in += demo_count(120.0, t) as u64;
    net.packets_out += demo_count(40.0, t) as u64;
}

/// What the demo's traffic counts `t` seconds in: the integral of a rate of
/// `base` × (1 + 0.35 sin 0.7t + 0.2 sin 2.3t) a second.
fn demo_count(base: f64, t: f64) -> f64 {
    base * (t + 0.5 * (1.0 - (0.7 * t).cos()) + 0.2 / 2.3 * (1.0 - (2.3 * t).cos()))
}

impl PerfData {
    /// The demo's minute of traffic before it started (`demo_traffic`
    /// goes on from there), so that its graphs are full from the start.
    pub fn demo_history(&mut self) {
        self.net_hist.clear();
        for s in -(NET_HISTORY as i32 - 1)..0 {
            let t = f64::from(s);
            let rate = |base: f64| ((demo_count(base, t + 1.0) - demo_count(base, t)) * 8.0 / 1000.0) as f32;
            self.net_hist.push_back((rate(150_000.0), rate(12_000.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window keeps its width, the target frame rate folded or not, in
    /// each of its states.
    #[test]
    fn the_window_keeps_its_width() {
        use crate::settings::autotune::{Config, Status};
        let data = PerfData::default();
        let p = crate::theme::Theme::default().palette();
        for unfolded in [false, true] {
            for status in [Status::Off, Status::Lowering, Status::CannotReach, Status::Finished] {
                let view = autotune::View {
                    config: Config {
                        continuous: true,
                        by_distance: true,
                        ..Default::default()
                    },
                    status,
                    ..Default::default()
                };
                let ctx = egui::Context::default();
                if unfolded {
                    autotune::unfold(&ctx);
                }
                for _ in 0..4 {
                    crate::ui::login::test_output(ctx.run_ui(Default::default(), |ui| {
                        let view = PerfView {
                            data: &data,
                            autotune: &view,
                        };
                        assert_eq!(show(ui.ctx(), &p, &view, &mut true), vec![], "nothing asked by itself");
                    }));
                }
                let rect = ctx.memory(|m| m.area_rect(egui::Id::unique(WINDOW))).expect("the window");
                assert_eq!(rect.width(), WINDOW_W + SIDES, "{status:?}, unfolded {unfolded}");
                assert_eq!(rect.height() > WINDOW_H + 100.0, unfolded, "{status:?}: {rect:?}");
            }
        }
    }

    #[test]
    fn frame_stats_over_history() {
        let frames: VecDeque<f32> = [10.0, 20.0, 30.0].into_iter().collect();
        assert_eq!(
            frame_stats(&frames),
            FrameStats {
                avg: 20.0,
                min: 10.0,
                max: 30.0
            }
        );
        assert_eq!(frame_stats(&VecDeque::new()), FrameStats::default());
    }

    #[test]
    fn smoothing_follows_time_not_frames() {
        // one 16 ms frame or two 8 ms frames move the average the same way
        let mut one = [0.0];
        smooth(&mut one, &[1.0], ease(16.0, SMOOTHING_S));
        let mut two = [0.0];
        smooth(&mut two, &[1.0], ease(8.0, SMOOTHING_S));
        smooth(&mut two, &[1.0], ease(8.0, SMOOTHING_S));
        assert!((one[0] - two[0]).abs() < 1e-6);
        // after one time constant: 63 % of the way
        assert!((ease(SMOOTHING_S * 1000.0, SMOOTHING_S) - 0.632).abs() < 1e-3);
    }

    #[test]
    fn graph_top_ignores_a_lone_fast_frame() {
        // 160 images/s, one 1 ms frame: the scale stays near 160
        let mut frames: VecDeque<f32> = std::iter::repeat_n(6.25, 239).collect();
        frames.push_back(1.0);
        assert!((graph_top(&frames) - 160.0 * 1.15).abs() < 0.5);
        // slow frames: the 60 mark stays in view
        let slow: VecDeque<f32> = std::iter::repeat_n(50.0, 240).collect();
        assert_eq!(graph_top(&slow), GRAPH_MIN_TOP);
    }

    #[test]
    fn graph_marks_follow_the_scale() {
        assert_eq!(grid_step(160.0 * 1.15), 50.0); // 50, 100, 150
        assert_eq!(grid_step(GRAPH_MIN_TOP), 20.0); // 20, 40, 60
        assert_eq!(grid_step(400.0), 100.0);
        assert_eq!(grid_step(1200.0), 500.0); // 500, 1000
        assert_eq!(grid_step(2400.0), 1000.0); // 1 Mb/s, 2 Mb/s
    }

    #[test]
    fn rates_in_the_unit_that_reads_best() {
        assert_eq!(fmt_rate(0.0), "0 kb/s");
        assert_eq!(fmt_rate(850.4), "850 kb/s");
        assert_eq!(fmt_rate(1250.0), "1.2 Mb/s");
        assert_eq!(fmt_rate(2_500_000.0), "2.50 Gb/s");
    }
}
