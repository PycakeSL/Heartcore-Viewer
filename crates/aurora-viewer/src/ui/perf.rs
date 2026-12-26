//! The frame rate and the network's rate the top bar shows, and frame
//! generation's tag beside the first.

use crate::theme::Palette;
use aurora_net::NetStatsSnapshot;
use egui::{Color32, vec2};
use std::time::Instant;

/// How often the frame rate is refreshed (s): slow enough to be read.
const REFRESH_S: f32 = 0.5;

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

/// The frames shown and drawn a second while frame generation shows frames
/// (shown, drawn), else None: the top bar counts the shown ones.
pub(crate) fn fg_rates() -> Option<(f32, f32)> {
    aurora_render::fsr_fg_rates()
}

/// Frames shown per frame drawn by frame generation over the last second,
/// while it shows frames, from its pacing thread's rates.
pub(crate) fn fg_shown_per_drawn() -> Option<f32> {
    fg_rates().filter(|(_, drawn)| *drawn > 0.0).map(|(shown, drawn)| shown / drawn)
}

/// Frame generation's tag, "FG" on the colour of the rate it follows, laid out
/// for a frame rate of `size` points: it follows the top bar's rate, which
/// counts the frames shown.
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

pub struct PerfData {
    pub fps: f32,
    /// The mean time of a frame (ms), refreshed with `fps`.
    pub frame_ms: f32,
    last_fps_update: Instant,
    frames_since: u32,
    ms_since: f32,
    /// Counters at the last rate sample; None before the first frame (the
    /// first rate must not count everything received since the start).
    net_prev: Option<NetStatsSnapshot>,
    last_net: Instant,
    /// What came in over the last second (kb/s, UDP and HTTP).
    pub net_in: f32,
}

impl Default for PerfData {
    fn default() -> Self {
        PerfData {
            fps: 0.0,
            frame_ms: 0.0,
            last_fps_update: Instant::now(),
            frames_since: 0,
            ms_since: 0.0,
            net_prev: None,
            last_net: Instant::now(),
            net_in: 0.0,
        }
    }
}

impl PerfData {
    pub fn frame(&mut self, dt_ms: f32, net: NetStatsSnapshot) {
        self.frames_since += 1;
        self.ms_since += dt_ms;
        let el = self.last_fps_update.elapsed().as_secs_f32();
        if el >= REFRESH_S {
            self.fps = self.frames_since as f32 / el;
            self.frame_ms = self.ms_since / self.frames_since as f32;
            self.frames_since = 0;
            self.ms_since = 0.0;
            self.last_fps_update = Instant::now();
        }
        let p = *self.net_prev.get_or_insert_with(|| {
            self.last_net = Instant::now();
            net
        });
        let nel = self.last_net.elapsed().as_secs_f32();
        if nel >= 1.0 {
            let bytes = net.bytes_in.saturating_sub(p.bytes_in) + net.http_bytes.saturating_sub(p.http_bytes);
            self.net_in = bytes as f32 * 8.0 / 1000.0 / nel;
            self.net_prev = Some(net);
            self.last_net = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_in_the_unit_that_reads_best() {
        assert_eq!(fmt_rate(0.0), "0 kb/s");
        assert_eq!(fmt_rate(850.4), "850 kb/s");
        assert_eq!(fmt_rate(1250.0), "1.2 Mb/s");
        assert_eq!(fmt_rate(2_500_000.0), "2.50 Gb/s");
    }
}
