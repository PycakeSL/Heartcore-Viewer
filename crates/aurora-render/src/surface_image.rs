//! The images a window's surface gives, and the lines the log has when it
//! gives none.

use std::time::{Duration, Instant};

/// How often, at most, a window whose surface gives no image says so again
/// in the log ([`NoImages`]).
const NO_IMAGE_EVERY: Duration = Duration::from_secs(10);

/// The image a window's surface was asked for, or why it gave none.
pub(crate) fn image(got: wgpu::CurrentSurfaceTexture) -> Result<wgpu::SurfaceTexture, NoImage> {
    match got {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => Ok(t),
        wgpu::CurrentSurfaceTexture::Timeout => Err(NoImage::Timeout),
        wgpu::CurrentSurfaceTexture::Occluded => Err(NoImage::Occluded),
        wgpu::CurrentSurfaceTexture::Outdated => Err(NoImage::Outdated),
        wgpu::CurrentSurfaceTexture::Lost => Err(NoImage::Lost),
        wgpu::CurrentSurfaceTexture::Validation => Err(NoImage::Validation),
    }
}

/// Why the window's surface gave no image (wgpu's `CurrentSurfaceTexture`;
/// present.rs `main_no_image`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoImage {
    Timeout,
    Occluded,
    Outdated,
    Lost,
    Validation,
}

impl NoImage {
    const ALL: [NoImage; 5] = [
        NoImage::Timeout,
        NoImage::Occluded,
        NoImage::Outdated,
        NoImage::Lost,
        NoImage::Validation,
    ];

    /// In the log's words: "timed out" and "validation error" are the
    /// crash report's own (crash/privacy.rs `excerpt`).
    fn says(self) -> &'static str {
        match self {
            NoImage::Timeout => "timed out",
            NoImage::Occluded => "occluded",
            NoImage::Outdated => "outdated",
            NoImage::Lost => "lost",
            NoImage::Validation => "validation error",
        }
    }

    /// A window hidden or resized: no fault of the surface.
    pub(crate) fn routine(self) -> bool {
        matches!(self, NoImage::Occluded | NoImage::Outdated)
    }
}

/// The images a window asked its surface for and did not get
/// (#6907, #6894): a line the first time, then at most one each
/// [`NO_IMAGE_EVERY`] while they go on, with the count and the reasons,
/// never a line per frame. An image got changes nothing here.
#[derive(Debug, Default)]
pub(crate) struct NoImages {
    /// Since the window opened.
    total: u64,
    /// Since the last line, by reason ([`NoImage::ALL`]'s order).
    since: [u32; NoImage::ALL.len()],
    /// When the last line was written.
    said_at: Option<Instant>,
}

impl NoImages {
    /// How many so far.
    #[cfg(test)]
    pub(crate) fn missed(&self) -> u64 {
        self.total
    }

    /// Counts one; the line to log when one is due, at warning level unless
    /// every image it counts was missed for a routine reason.
    pub(crate) fn count(&mut self, why: NoImage, now: Instant) -> Option<(log::Level, String)> {
        self.total += 1;
        let slot = &mut self.since[why as usize];
        *slot = slot.saturating_add(1);
        let text = match self.said_at {
            None => format!("its surface gave no image ({})", why.says()),
            Some(at) if now.duration_since(at) >= NO_IMAGE_EVERY => {
                let missed: u64 = self.since.iter().map(|&n| u64::from(n)).sum();
                let reasons: Vec<String> = NoImage::ALL
                    .iter()
                    .zip(self.since)
                    .filter(|&(_, n)| n > 0)
                    .map(|(r, n)| format!("{} {n}", r.says()))
                    .collect();
                format!(
                    "its surface gave no image {missed} more times in {:.0} s ({}), {} since it opened",
                    now.duration_since(at).as_secs_f32(),
                    reasons.join(", "),
                    self.total
                )
            }
            Some(_) => return None,
        };
        let routine = NoImage::ALL.iter().zip(self.since).all(|(r, n)| n == 0 || r.routine());
        self.since = [0; NoImage::ALL.len()];
        self.said_at = Some(now);
        Some((if routine { log::Level::Info } else { log::Level::Warn }, text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_wgpu_gives_for_no_image_is_told_apart() {
        use wgpu::CurrentSurfaceTexture as Got;
        let why = |got| image(got).err();
        assert_eq!(why(Got::Timeout), Some(NoImage::Timeout));
        assert_eq!(why(Got::Occluded), Some(NoImage::Occluded));
        assert_eq!(why(Got::Outdated), Some(NoImage::Outdated));
        assert_eq!(why(Got::Lost), Some(NoImage::Lost));
        assert_eq!(why(Got::Validation), Some(NoImage::Validation));
    }

    /// A window missing its images at 60 frames a second (a fast
    /// reason: the acquire returns at once) writes a line a
    /// [`NO_IMAGE_EVERY`], not one a frame.
    #[test]
    fn a_window_missing_every_frame_says_so_once_then_at_most_every_ten_seconds() {
        let start = Instant::now();
        let frame = Duration::from_micros(16_667);
        let mut missed = NoImages::default();
        let lines: Vec<_> = (0..60 * 95u32)
            .filter_map(|i| missed.count(NoImage::Validation, start + frame * i))
            .collect();
        // the first at once, then one at 10 s, 20 s… 90 s
        assert_eq!(lines.len(), 10, "{lines:?}");
        assert_eq!(
            lines[0],
            (log::Level::Warn, "its surface gave no image (validation error)".to_owned())
        );
        assert!(
            lines[1]
                .1
                .starts_with("its surface gave no image 600 more times in 10 s (validation error 600), 601 since it opened"),
            "{lines:?}"
        );
        assert_eq!(missed.total, 60 * 95);
    }

    /// Images got in between change nothing: the first line is not
    /// written again for each miss that follows one.
    #[test]
    fn images_got_between_the_misses_do_not_bring_the_first_line_back() {
        let start = Instant::now();
        let mut missed = NoImages::default();
        // a miss every other frame for 5 s: the images got are not counted
        let lines = (0..150u32)
            .filter_map(|i| missed.count(NoImage::Occluded, start + Duration::from_millis(33) * i))
            .count();
        assert_eq!(lines, 1);
    }

    /// #6907's case: the acquire times out (wgpu waits 1 s) every other
    /// second, for minutes, and the window never draws again. A line
    /// with the count is never more than [`NO_IMAGE_EVERY`] old.
    #[test]
    fn a_window_that_never_draws_again_keeps_a_recent_line_with_its_count() {
        let start = Instant::now();
        let mut missed = NoImages::default();
        let mut last = None;
        let end = 300u32;
        for i in (0..end).step_by(2) {
            let now = start + Duration::from_secs(u64::from(i));
            if let Some(line) = missed.count(NoImage::Timeout, now) {
                last = Some((now, line));
            }
        }
        let (at, (level, text)) = last.expect("a line");
        assert!(start + Duration::from_secs(u64::from(end)) - at <= NO_IMAGE_EVERY, "{text}");
        assert_eq!(level, log::Level::Warn);
        assert!(text.contains("(timed out 5), 146 since it opened"), "{text}");
    }

    /// A line counts every reason since the previous one; it is a warning
    /// unless all of them are routine (a window hidden or resized).
    #[test]
    fn a_line_names_each_reason_and_warns_unless_all_are_routine() {
        let start = Instant::now();
        let mut missed = NoImages::default();
        assert_eq!(missed.count(NoImage::Outdated, start).map(|(l, _)| l), Some(log::Level::Info));
        assert_eq!(missed.count(NoImage::Occluded, start + Duration::from_secs(1)), None);
        assert_eq!(missed.count(NoImage::Lost, start + Duration::from_secs(2)), None);
        let (level, text) = missed.count(NoImage::Occluded, start + NO_IMAGE_EVERY).expect("due");
        assert_eq!(level, log::Level::Warn);
        assert!(
            text.contains("3 more times in 10 s (occluded 2, lost 1), 4 since it opened"),
            "{text}"
        );
        let (level, _) = missed.count(NoImage::Outdated, start + NO_IMAGE_EVERY * 2).expect("due");
        assert_eq!(level, log::Level::Info);
    }
}
