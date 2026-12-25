// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llwindow/llwindow.cpp, llwindow/llwindowwin32.cpp, newview/llappviewer.cpp
//     Copyright (C) 2010-2026, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The startup splash: a small window that shows at once on a launch,
//! before the renderer, which can take many seconds to compile its
//! pipelines when no cache holds them, with nothing on screen until then
//! (users then launched the viewer again and again). The Legacy Viewer shows
//! a splash bitmap from `LLSplashScreen::show` (llappviewer.cpp,
//! llwindowwin32.cpp) during the same steps; this one says what the start
//! is doing and how far it is.
//!
//! It is another process of the same executable (`--splash`, like the crash
//! window), drawn on the CPU (`window.rs`): the viewer's main thread is held
//! by the renderer's start, and the splash must not need the GPU it waits
//! for. A thread of the viewer sends it the start's step
//! (`progress::step_of`: the viewer's phase and
//! `aurora_render::start_progress`) on its standard input; it closes when
//! the viewer's window shows its first frame, or when the viewer is gone.
//!
//! On macOS, where a second process would add a second icon to the Dock,
//! the viewer shows the same card in a window of its own (`mac.rs`).
//!
//! `AURORA_SPLASH=0` turns it off; automated captures (`AURORA_CAPTURE`)
//! have none unless `AURORA_SPLASH=1` or `AURORA_SPLASH_CAPTURE` asks for
//! it.

mod card;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod progress;
mod window;

use progress::{Message, Step, ViewerPhase};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The argument of the splash process.
const ARG: &str = "--splash";

static VIEWER: AtomicU8 = AtomicU8::new(ViewerPhase::Starting as u8);
/// The splash is not wanted any more (the start failed).
static CLOSE: AtomicBool = AtomicBool::new(false);
/// Milliseconds from the viewer's start to the splash on screen (0: not yet).
static SHOWN_MS: AtomicU64 = AtomicU64::new(0);
static STARTED: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

/// The splash process itself: shows the window and returns true.
pub fn helper() -> anyhow::Result<bool> {
    if !std::env::args_os().any(|a| a == ARG) {
        return Ok(false);
    }
    // the language of the viewer: its saved choice or language file, unless
    // --language
    let (language, file) = crate::settings::Settings::language_at_start();
    crate::language_file::start(file.as_deref());
    crate::language_file::select(&language, file.is_some());
    window::run()?;
    Ok(true)
}

/// Whether this launch shows a splash, from its environment.
fn wanted(splash: Option<&str>, capture: bool, splash_capture: bool) -> bool {
    match splash.map(str::trim) {
        Some("0") => false,
        Some("1") => true,
        _ => !capture || splash_capture,
    }
}

fn wanted_here() -> bool {
    wanted(
        std::env::var("AURORA_SPLASH").ok().as_deref(),
        std::env::var_os("AURORA_CAPTURE").is_some(),
        std::env::var_os("AURORA_SPLASH_CAPTURE").is_some(),
    )
}

/// Where the viewer's side of the start is.
fn viewer_phase() -> ViewerPhase {
    ViewerPhase::from_u8(VIEWER.load(Ordering::Relaxed))
}

/// Where the start is.
fn step() -> Step {
    progress::step_of(viewer_phase(), aurora_render::start_progress::snapshot())
}

/// The splash is on screen.
fn on_screen() {
    let since = STARTED.get().map_or(0, |t| t.elapsed().as_millis() as u64);
    SHOWN_MS.store(since.max(1), Ordering::Relaxed);
}

/// The splash process of this executable, its lines on its standard input;
/// `shown`: its line back once on screen is read.
fn spawn(title: Option<&str>, language: Option<&str>, shown: bool) -> std::io::Result<std::process::Child> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command.arg(ARG);
    if let Some(title) = title {
        command.arg("--title").arg(title);
    }
    if let Some(language) = language {
        command.arg("--language").arg(language);
    }
    command
        .stdin(std::process::Stdio::piped())
        .stdout(if shown {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // the development build is a console program: no console window
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    command.spawn()
}

/// Starts the splash, when wanted; never waits for it.
pub fn start() {
    STARTED.get_or_init(Instant::now);
    if !wanted_here() {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::start();
    #[cfg(not(target_os = "macos"))]
    if let Err(e) = std::thread::Builder::new().name("aurora-splash".into()).spawn(feed) {
        eprintln!("startup splash: no thread ({e})");
    }
}

/// The viewer reads its settings and caches (after the log is open).
pub fn settings() {
    VIEWER.fetch_max(ViewerPhase::Settings as u8, Ordering::Relaxed);
}

/// The viewer's window showed its first frame: the splash closes.
pub fn shown() {
    VIEWER.store(ViewerPhase::Shown as u8, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    mac::hide(true);
    let started = STARTED.get().copied();
    match (SHOWN_MS.load(Ordering::Relaxed), started) {
        (0, Some(t)) => log::info!(
            "startup splash: not on screen before the window, which showed {} ms after the start",
            t.elapsed().as_millis()
        ),
        (ms, Some(t)) => log::info!(
            "startup splash: on screen {ms} ms after the start, closed after {} ms",
            t.elapsed().as_millis()
        ),
        _ => {}
    }
}

/// The start failed (no renderer, no window): the splash closes before the
/// message that says so.
pub fn close() {
    CLOSE.store(true, Ordering::Relaxed);
    #[cfg(target_os = "macos")]
    mac::hide(false);
}

/// The splash process, then its steps until the viewer shows.
#[cfg(not(target_os = "macos"))]
fn feed() {
    let cli = crate::cli::get();
    let mut child = match spawn(cli.title.as_deref(), cli.language.as_deref(), true) {
        Ok(c) => c,
        Err(e) => {
            log::warn!("startup splash: not started ({e})");
            return;
        }
    };
    // its one line back: on screen
    if let Some(out) = child.stdout.take() {
        let _ = std::thread::Builder::new().name("aurora-splash-shown".into()).spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if line.trim() == "shown" {
                    on_screen();
                }
            }
        });
    }
    let Some(mut input) = child.stdin.take() else {
        return;
    };
    let mut sent: Option<Step> = None;
    loop {
        if CLOSE.load(Ordering::Relaxed) {
            break;
        }
        let viewer = viewer_phase();
        let step = step();
        let mut lines = String::new();
        if sent != Some(step) {
            lines.push_str(&Message::Step(step).line());
            lines.push('\n');
            sent = Some(step);
        }
        if viewer == ViewerPhase::Shown {
            lines.push_str(&Message::Done.line());
            lines.push('\n');
        }
        if !lines.is_empty() && (input.write_all(lines.as_bytes()).is_err() || input.flush().is_err()) {
            break;
        }
        if viewer == ViewerPhase::Shown {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    // its input closed: the splash ends (it holds on with
    // AURORA_DEMO_SPLASH_HOLD)
    drop(input);
    let _ = child.wait();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_have_no_splash_unless_they_capture_it() {
        assert!(wanted(None, false, false));
        assert!(!wanted(Some("0"), false, false));
        assert!(!wanted(None, true, false));
        assert!(wanted(None, true, true));
        assert!(wanted(Some("1"), true, false));
        assert!(!wanted(Some("0"), true, true));
    }
}
