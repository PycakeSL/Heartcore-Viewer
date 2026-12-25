// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llwindow/llwindowwin32.cpp, llwindow/llwindowwin32.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Presentation mode of the swapchain: one rule for the creation of the
//! surface and for every later change of the vertical synchronization, so a
//! session presents the same way whether the setting was read at launch or
//! switched in the preferences.
//!
//! Firestorm only has `RenderVSyncEnable` (`LLWindowWin32::toggleVSync`,
//! indra/llwindow/llwindowwin32.cpp: `wglSwapIntervalEXT(1)` or `(0)`). On
//! Vulkan the unsynchronized side has two modes; the one in use is written to
//! the log and to the bug reports, since what the driver and the compositor
//! do with it depends on the screen under the window (variable refresh rate,
//! screens of different rates). Every configuration of the surface goes
//! through [`configure_main`], which counts the swapchain recreations for the
//! crash reports.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use wgpu::PresentMode;

use crate::surface_image::{NoImage, NoImages};

/// Mode to configure the surface with, among those the surface supports.
///
/// - vsync on: `FifoRelaxed` (a late frame is shown at once instead of
///   waiting one more refresh), else `Fifo`, which every surface has;
/// - vsync off: `Mailbox` (never waits for the screen, no tearing), else
///   `Immediate` (never waits, tears), else `Fifo`; `Immediate` first for
///   direct presentation (`direct`, [`VsyncFirst`]).
///
/// `forced` (AURORA_PRESENT_MODE) wins when the surface supports it.
pub(crate) fn choose_for(supported: &[PresentMode], vsync: bool, direct: bool, forced: Option<PresentMode>) -> PresentMode {
    let has = |m: PresentMode| supported.contains(&m);
    if let Some(mode) = forced.filter(|m| has(*m)) {
        return mode;
    }
    let wanted: &[PresentMode] = if vsync {
        &[PresentMode::FifoRelaxed]
    } else if direct {
        &[PresentMode::Immediate, PresentMode::Mailbox]
    } else {
        &[PresentMode::Mailbox, PresentMode::Immediate]
    };
    wanted.iter().copied().find(|m| has(*m)).unwrap_or(PresentMode::Fifo)
}

/// AURORA_PRESENT_MODE value (diagnostics): `immediate`, `mailbox`, `fifo`
/// or `fifo-relaxed`, whatever the case.
pub(crate) fn parse(value: &str) -> Option<PresentMode> {
    match value.trim().to_ascii_lowercase().replace('_', "-").as_str() {
        "immediate" => Some(PresentMode::Immediate),
        "mailbox" => Some(PresentMode::Mailbox),
        "fifo" => Some(PresentMode::Fifo),
        "fifo-relaxed" | "fiforelaxed" => Some(PresentMode::FifoRelaxed),
        _ => None,
    }
}

/// The mode forced for this process, read once.
pub(crate) fn forced() -> Option<PresentMode> {
    static FORCED: std::sync::OnceLock<Option<PresentMode>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        let value = std::env::var("AURORA_PRESENT_MODE").ok()?;
        let mode = parse(&value);
        if mode.is_none() {
            log::warn!("AURORA_PRESENT_MODE={value}: unknown mode (immediate, mailbox, fifo, fifo-relaxed)");
        }
        mode
    })
}

/// What the settings ask of the viewer's window (Preferences › Graphics ›
/// Smoothness).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Presentation {
    /// Vertical synchronization.
    pub vsync: bool,
    /// Direct presentation ([`VsyncFirst`]): means nothing with vsync, nor on
    /// a card it is not offered on ([`direct_offered`]).
    pub direct: bool,
}

/// NVIDIA's PCI vendor id.
const NVIDIA: u32 = 0x10de;

/// Whether the settings offer direct presentation on a card of `vendor`: on
/// Windows with an NVIDIA one, whose driver has the slow path it leaves
/// ([`VsyncFirst`]).
pub(crate) fn direct_offered(vendor: u32) -> bool {
    direct_offered_with(cfg!(windows), vendor)
}

fn direct_offered_with(windows: bool, vendor: u32) -> bool {
    windows && vendor == NVIDIA
}

/// Whether the window presents directly: the setting where it is `offered`,
/// or `AURORA_DIRECT_PRESENT` for this launch, whatever the setting and the
/// card. Never with vsync, nor in a mode
/// `AURORA_PRESENT_MODE` forces, which is then the one to measure.
pub(crate) fn direct(asked: Presentation, offered: bool) -> bool {
    direct_with(asked, offered, direct_forced(), forced().is_some())
}

fn direct_with(asked: Presentation, offered: bool, launch: Option<bool>, barred: bool) -> bool {
    !asked.vsync && !barred && launch.unwrap_or(asked.direct && offered)
}

/// AURORA_DIRECT_PRESENT value: `1` or `0`.
fn parse_direct(value: &str) -> Option<bool> {
    match value.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// Direct presentation forced on or off for this process, read once.
fn direct_forced() -> Option<bool> {
    static FORCED: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| {
        let value = std::env::var("AURORA_DIRECT_PRESENT").ok()?;
        let on = parse_direct(&value);
        if on.is_none() {
            log::warn!("AURORA_DIRECT_PRESENT={value}: neither 0 nor 1, ignored");
        }
        on
    })
}

/// How many frames are shown with vsync first. One was enough where the slow
/// path was found; frame generation's pacing thread may still hold the three
/// it has room for when the swapchain is made again (frame_gen_present.rs
/// `SLOTS`), so one more makes sure that the window showed one.
const VSYNC_FIRST_FRAMES: u32 = 4;

/// Direct presentation: a window's first frames shown with vsync, before its
/// swapchain is made again in `Immediate`.
///
/// NVIDIA's Windows driver ("Vulkan/OpenGL present method" on Auto) can keep
/// a window on a slow path, where each image is copied through GDI, until one
/// of its swapchains was made with vsync. Measured on an RTX 4070 Ti SUPER
/// (621.47, one 60 Hz screen, PresentMon):
///
/// | Start | FPS | Latency | Path |
/// |---|---|---|---|
/// | `Mailbox` | 160 | 30.8 ms | `Composed: Copy with GPU GDI` |
/// | `Immediate` | 160 | 30.6 ms | `Composed: Copy with GPU GDI` |
/// | one frame with vsync, then `Immediate` | 275 | 13.3 ms | `Hardware: Independent Flip` |
///
/// Those are of an empty region; in a busy one, the same three starts gave
/// 99, 103 and 173 FPS.
///
/// `Mailbox` after vsync leaves that path too, but holds at twice the
/// screen's rate (120 FPS there), so `Immediate` it is, which tore there. Not
/// every NVIDIA card has the slow path, and one without it gains nothing from
/// the tearing: hence a setting, off by default. The Second Life viewer,
/// Firestorm and Alchemy draw with OpenGL and have no such choice.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VsyncFirst {
    mode: PresentMode,
    left: u32,
}

impl VsyncFirst {
    /// The frames to show before `chosen`, on a window that presents in `now`
    /// (None: it has no swapchain yet). None when there are none to show:
    /// direct presentation off (`direct`), no `Immediate` on this surface, or
    /// a window that has vsync now.
    pub(crate) fn before(supported: &[PresentMode], now: Option<PresentMode>, chosen: PresentMode, direct: bool) -> Option<Self> {
        let has_vsync = matches!(now, Some(PresentMode::Fifo | PresentMode::FifoRelaxed));
        (direct && chosen == PresentMode::Immediate && !has_vsync).then(|| Self {
            // the mode the vsync setting takes
            mode: choose_for(supported, true, false, None),
            left: VSYNC_FIRST_FRAMES,
        })
    }

    /// The mode of these frames.
    pub(crate) fn mode(&self) -> PresentMode {
        self.mode
    }

    /// One more frame reached the window.
    pub(crate) fn presented(&mut self) {
        self.left = self.left.saturating_sub(1);
    }

    /// They were all shown: the chosen mode is due.
    pub(crate) fn done(&self) -> bool {
        self.left == 0
    }
}

/// Swapchain recreations since the start (every `configure_main` below).
static RECREATIONS: AtomicU64 = AtomicU64::new(0);

/// The main window's images that did not come ([`main_no_image`]): for the
/// log, and the timeouts among them for the crash reports.
static MAIN_NO_IMAGE: LazyLock<Mutex<(NoImages, Timeouts)>> = LazyLock::new(Default::default);

/// The span the crash reports count the recent timeouts over.
const TIMEOUTS_SPAN: Duration = Duration::from_secs(10);

/// Images that timed out: how many since the start, and when the recent ones
/// did. Each held its thread for a second or more, so a span holds few.
#[derive(Debug, Default)]
struct Timeouts {
    total: u64,
    recent: VecDeque<Instant>,
}

impl Timeouts {
    fn add(&mut self, now: Instant) {
        self.total += 1;
        self.recent.push_back(now);
        self.count(now);
    }

    /// In the last [`TIMEOUTS_SPAN`], and since the start.
    fn count(&mut self, now: Instant) -> (u64, u64) {
        while self
            .recent
            .front()
            .is_some_and(|at| now.saturating_duration_since(*at) > TIMEOUTS_SPAN)
        {
            self.recent.pop_front();
        }
        (self.recent.len() as u64, self.total)
    }
}

/// The main window's surface gave no image: the frame is not shown, and a
/// timeout held its thread for wgpu's 1 s first (#6989, a viewer at 0.4 fps
/// whose log said nothing of its own window). wgpu gives the same timeout for
/// two waits, up to 1 s each: for the GPU to finish the earlier frame that
/// used this image's semaphore, then for the driver to give an image
/// (wgpu-hal vulkan/swapchain/native.rs `acquire`). Counted for the crash report
/// ([`main_timeouts`]) and logged (surface_image.rs
/// `NoImages`): at once, then at most a line every 10 s. Called by the render
/// thread and by frame generation's pacing thread, only when no image came.
/// A window resized or hidden is not logged: every resize gives one.
pub(crate) fn main_no_image(why: NoImage) {
    if why.routine() {
        return;
    }
    let now = Instant::now();
    let line = {
        let mut missed = MAIN_NO_IMAGE.lock().unwrap_or_else(|e| e.into_inner());
        if why == NoImage::Timeout {
            missed.1.add(now);
        }
        missed.0.count(why, now)
    };
    if let Some((level, line)) = line {
        log::log!(level, "the viewer's window: {line}");
    }
}

/// The main window's images that timed out, in the last 10 s and since the
/// start, for the crash reports.
pub fn main_timeouts() -> (u64, u64) {
    MAIN_NO_IMAGE.lock().unwrap_or_else(|e| e.into_inner()).1.count(Instant::now())
}

/// Configures the surface, counted. wgpu first waits for the GPU to finish
/// its work, then destroys and recreates the swapchain (wgpu-core
/// `Device::configure_surface`): a window resized by its edge does it on
/// almost every frame, 33 ms each in demo at 3200 x 1800 (RTX 3060 Laptop). The
/// crash reports say how many there were just before the end (#1701, a
/// device lost while the window was being resized).
///
/// Its size and recreations are what frame generation's pacing thread checks
/// before presenting on that swapchain (frame_gen_present.rs).
pub(crate) fn configure_main(
    surface: &wgpu::Surface<'_>,
    device: &wgpu::Device,
    lost: &crate::device_lost::DeviceLost,
    config: &wgpu::SurfaceConfiguration,
) {
    let _swapchain = SWAPCHAIN.lock().unwrap_or_else(|e| e.into_inner());
    MAIN_RECREATIONS.fetch_add(1, Ordering::Relaxed);
    MAIN_SIZE.store((u64::from(config.width) << 32) | u64::from(config.height), Ordering::Relaxed);
    MAIN_OUTDATED.store(false, Ordering::Relaxed);
    RECREATIONS.fetch_add(1, Ordering::Relaxed);
    settled(device, lost, || surface.configure(device, config));
}

/// `configure` between two reads of the GPU's progress into the loss
/// record. wgpu waits for the whole device inside a configuration, and its
/// news never reaches the record: a refused swapchain drops the work-done
/// callbacks that wait made due, and a device lost while the swapchain is
/// made is written up before `configure` returns (wgpu-core 30
/// `Device::configure_surface`). Work the GPU had finished would read as
/// unfinished, and the loss as a GPU that had finished nothing
/// (`device_lost.rs`, `hang_or_fault`). So the record waits for the device
/// first ([`DeviceLost::wait`](crate::device_lost::DeviceLost::wait)):
/// the same wait wgpu makes for a configuration it goes on with, which then
/// finds nothing left, so it costs no GPU time. A poll after it, without
/// waiting, finishes in the record what another thread submitted in between
/// when wgpu's wait emptied the queue (a refusal for that work,
/// `GpuWaitTimeout`, leaves it unfinished until later news). Neither reads a device already lost, and a device lost
/// before or during the wait (which marks it) is not configured: the
/// device-lost flag stops every draw, and the surface is left to the
/// recovery, as [`try_configure_main`] leaves it.
pub(crate) fn settled(device: &wgpu::Device, lost: &crate::device_lost::DeviceLost, configure: impl FnOnce()) {
    let _ = lost.wait(device);
    if lost.get() {
        return;
    }
    configure();
    lost.poll(device);
}

/// [`configure_main`], and whether wgpu took the configuration. A surface whose
/// first configuration failed must never be drawn: wgpu gives it no error
/// handler, and `get_current_texture` on it then panics instead of returning
/// an error (wgpu `CoreSurface::configure` sets the surface's error sink only
/// on success; #5341, #5343). Only a refusal on a working device is an error
/// here: wgpu-core's `ConfigureSurfaceError` gives a validation error for a
/// swapchain the surface will not take (`InvalidSurface`, its format, view
/// formats, colour space, size, presentation or alpha mode, usage, queue
/// family) and for `GpuWaitTimeout`, work another thread submitted during
/// its wait, which a later try could pass. Every other refusal, out-of-memory included, loses the device
/// (wgpu-core `handle_hal_error`) and gives `Ok`:
/// the device-lost flag then stops every draw, and the recovery leaves the
/// surface to the process (`Surfaces::leak`). That surface must not be
/// dropped here, as a swapchain made before the refusal may still hold it.
///
/// wgpu waits for the device inside `configure`, and when it then refuses
/// the swapchain, it drops the buffer-map and work-done callbacks that wait
/// made due instead of calling them (wgpu-core `configure_surface`): a
/// readback the viewer goes on with would wait for ever. The same wait made
/// first calls them, and leaves `configure`'s own only what another thread
/// submits in between (the whole fix is in wgpu). That wait goes through
/// [`DeviceLost::poll_with`](crate::device_lost::DeviceLost::poll_with), as
/// wgpu panics in `poll` on a lost device: a device lost before or during it
/// gives `Ok` without a configuration, left to the recovery as above.
///
/// Called when the window's renderer is made (renderer.rs `Backend::new`):
/// the first configuration of a new window at the start and after each
/// device-lost recovery, and again when the renderer is made again on the
/// same window (`remake_refused`).
/// Its resizes are not checked here: once a configuration succeeded, wgpu
/// reports a refusal to the device's error handler instead of panicking.
pub(crate) fn try_configure_main(
    surface: &wgpu::Surface<'_>,
    device: &wgpu::Device,
    lost: &crate::device_lost::DeviceLost,
    config: &wgpu::SurfaceConfiguration,
) -> Result<(), String> {
    checked(device, lost, || configure_main(surface, device, lost, config))
}

/// [`try_configure_main`]'s wait and error scope around `configure`.
fn checked(device: &wgpu::Device, lost: &crate::device_lost::DeviceLost, configure: impl FnOnce()) -> Result<(), String> {
    match lost.poll_with(device, wgpu::PollType::wait_indefinitely()) {
        None => return Ok(()),
        Some(Err(e)) => log::warn!("the wait before a swapchain: {e}"),
        Some(Ok(_)) => {}
    }
    let refused = device.push_error_scope(wgpu::ErrorFilter::Validation);
    configure();
    match pollster::block_on(refused.pop()) {
        None => Ok(()),
        Some(e) => Err(format!("its swapchain could not be made: {e}")),
    }
}

/// Held while a surface is configured, and by frame generation's pacing
/// thread while it presents on the main window's swapchain itself
/// (frame_gen_present.rs): the swapchain is never replaced under it.
pub(crate) static SWAPCHAIN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The main window's size as last configured (width << 32 | height).
static MAIN_SIZE: AtomicU64 = AtomicU64::new(0);

/// The main window's swapchain recreations.
static MAIN_RECREATIONS: AtomicU64 = AtomicU64::new(0);

/// The main window's swapchain said it is out of date to a present the
/// render thread does not make (frame generation's pacing thread): the
/// render thread configures it again (`take_main_outdated`).
static MAIN_OUTDATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The main window is wholly covered or on no screen, as its own thread
/// last read it (`set_main_covered`).
static MAIN_COVERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says whether the main window is wholly covered or on no screen: the
/// window's thread reads it (on a Mac AppKit's `occlusionState`, which is
/// to be read on the main thread) for the presents made on another thread.
pub fn set_main_covered(covered: bool) {
    MAIN_COVERED.store(covered, Ordering::Relaxed);
}

/// Whether the main window was last said covered: a Mac gives back no
/// drawable of such a window, and the next one would be waited for (frame
/// generation's pacing thread presents none then, as wgpu-hal's acquire
/// skips the frame, gfx-rs/wgpu#8309).
pub fn main_covered() -> bool {
    MAIN_COVERED.load(Ordering::Relaxed)
}

/// The main window's size as last configured.
pub(crate) fn main_size() -> (u32, u32) {
    let v = MAIN_SIZE.load(Ordering::Relaxed);
    ((v >> 32) as u32, v as u32)
}

/// The main window's swapchain recreations since the start.
pub(crate) fn main_recreations() -> u64 {
    MAIN_RECREATIONS.load(Ordering::Relaxed)
}

/// The main window's swapchain is out of date (a present elsewhere saw it).
pub(crate) fn main_outdated() {
    MAIN_OUTDATED.store(true, Ordering::Relaxed);
}

/// Whether the main window's swapchain was said out of date since its last
/// configuration (and the flag taken).
pub(crate) fn take_main_outdated() -> bool {
    MAIN_OUTDATED.swap(false, Ordering::Relaxed)
}

/// Swapchain recreations since the start.
pub fn recreations() -> u64 {
    RECREATIONS.load(Ordering::Relaxed)
}

/// Stable name of a mode for the log, the profile and the bug reports.
pub fn name(mode: PresentMode) -> &'static str {
    match mode {
        PresentMode::Immediate => "Immediate",
        PresentMode::Mailbox => "Mailbox",
        PresentMode::Fifo => "Fifo",
        PresentMode::FifoRelaxed => "FifoRelaxed",
        PresentMode::AutoVsync => "AutoVsync",
        PresentMode::AutoNoVsync => "AutoNoVsync",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_main_windows_cover_is_what_its_thread_last_said() {
        assert!(!main_covered(), "a window is taken as seen until said otherwise");
        set_main_covered(true);
        assert!(main_covered());
        set_main_covered(false);
        assert!(!main_covered());
    }
    use PresentMode::{Fifo, FifoRelaxed, Immediate, Mailbox};

    const ALL: [PresentMode; 4] = [Fifo, FifoRelaxed, Mailbox, Immediate];

    #[test]
    fn vsync_off_never_waits_for_the_screen_when_the_surface_allows_it() {
        assert_eq!(choose_for(&ALL, false, false, None), Mailbox);
        assert_eq!(choose_for(&[Fifo, Immediate], false, false, None), Immediate);
        assert_eq!(choose_for(&[Fifo, FifoRelaxed, Immediate], false, false, None), Immediate);
        // nothing but synchronized modes: the one every surface has
        assert_eq!(choose_for(&[Fifo, FifoRelaxed], false, false, None), Fifo);
        assert_eq!(choose_for(&[], false, false, None), Fifo);
    }

    #[test]
    fn vsync_on_is_always_synchronized() {
        assert_eq!(choose_for(&ALL, true, false, None), FifoRelaxed);
        assert_eq!(choose_for(&[Fifo, Mailbox, Immediate], true, false, None), Fifo);
        assert_eq!(choose_for(&[], true, false, None), Fifo);
    }

    #[test]
    fn chosen_mode_is_always_one_the_surface_has() {
        for supported in [&ALL[..], &[Fifo, Immediate], &[Fifo, Mailbox], &[Fifo, FifoRelaxed], &[Fifo]] {
            for vsync in [false, true] {
                for forced in [None, Some(Immediate), Some(Mailbox), Some(Fifo), Some(FifoRelaxed)] {
                    let mode = choose_for(supported, vsync, false, forced);
                    assert!(supported.contains(&mode), "{supported:?} vsync={vsync} forced={forced:?}: {mode:?}");
                }
            }
        }
    }

    #[test]
    fn forced_mode_only_when_supported() {
        assert_eq!(choose_for(&ALL, false, false, Some(Immediate)), Immediate);
        assert_eq!(choose_for(&ALL, true, false, Some(Immediate)), Immediate);
        assert_eq!(choose_for(&ALL, false, false, Some(Fifo)), Fifo);
        // not offered by the surface: the usual rule
        assert_eq!(choose_for(&[Fifo, Mailbox], false, false, Some(Immediate)), Mailbox);
        assert_eq!(choose_for(&[Fifo], true, false, Some(Mailbox)), Fifo);
    }

    /// `direct_with` on a setting asked where it is offered.
    const DIRECT: Presentation = Presentation {
        vsync: false,
        direct: true,
    };

    #[test]
    fn direct_presentation_is_offered_on_windows_with_an_nvidia_card() {
        const AMD: u32 = 0x1002;
        const INTEL: u32 = 0x8086;
        assert!(direct_offered_with(true, NVIDIA));
        for vendor in [AMD, INTEL, 0] {
            assert!(!direct_offered_with(true, vendor), "{vendor:#x}");
        }
        assert!(!direct_offered_with(false, NVIDIA), "Linux and macOS");
    }

    #[test]
    fn direct_presentation_follows_the_setting_where_it_is_offered() {
        assert!(direct_with(DIRECT, true, None, false));
        assert!(!direct_with(Presentation::default(), true, None, false), "off by default");
        // settings brought from another PC
        assert!(!direct_with(DIRECT, false, None, false));
        let synced = Presentation { vsync: true, ..DIRECT };
        assert!(!direct_with(synced, true, None, false), "vsync wins");
    }

    #[test]
    fn a_launch_forces_direct_presentation_but_not_over_vsync_nor_a_forced_mode() {
        assert!(direct_with(Presentation::default(), false, Some(true), false));
        assert!(!direct_with(DIRECT, true, Some(false), false));
        let synced = Presentation { vsync: true, ..DIRECT };
        assert!(!direct_with(synced, true, Some(true), false));
        assert!(!direct_with(DIRECT, true, Some(true), true));
        assert_eq!(parse_direct("1"), Some(true));
        assert_eq!(parse_direct(" 0 "), Some(false));
        for bad in ["", "on", "2", "-1"] {
            assert_eq!(parse_direct(bad), None, "{bad}");
        }
    }

    #[test]
    fn direct_presentation_is_immediate_with_vsync_off() {
        assert_eq!(choose_for(&ALL, false, true, None), Immediate);
        // a surface without it: the other mode that never waits
        assert_eq!(choose_for(&[Fifo, Mailbox], false, true, None), Mailbox);
        assert_eq!(choose_for(&[Fifo], false, true, None), Fifo);
        assert_eq!(choose_for(&ALL, false, false, None), Mailbox);
        // vsync turned on in the session: synchronized again (`direct_with`
        // turns direct presentation off with it)
        assert_eq!(choose_for(&ALL, true, false, None), FifoRelaxed);
        // a mode forced for the launch
        assert_eq!(choose_for(&ALL, false, true, Some(Fifo)), Fifo);
    }

    #[test]
    fn vsync_first_shows_its_frames_then_gives_way() {
        let mut first = VsyncFirst::before(&ALL, None, Immediate, true).expect("a new window");
        assert_eq!(first.mode(), FifoRelaxed);
        for shown in 0..VSYNC_FIRST_FRAMES {
            assert!(!first.done(), "after {shown} frames");
            first.presented();
        }
        assert!(first.done());
        // (a frame more, before the swapchain is made again)
        first.presented();
        assert!(first.done());
        // without the relaxed mode, the one every surface has
        let first = VsyncFirst::before(&[Fifo, Immediate], None, Immediate, true);
        assert_eq!(first.map(|f| f.mode()), Some(Fifo));
    }

    #[test]
    fn vsync_first_only_where_the_window_had_none_and_goes_to_immediate() {
        // the setting turned on in a session, from the other vsync-off modes
        for now in [Mailbox, Immediate] {
            assert!(VsyncFirst::before(&ALL, Some(now), Immediate, true).is_some(), "{now:?}");
        }
        // vsync turned off in a session: the window has it now
        for now in [Fifo, FifoRelaxed] {
            assert_eq!(VsyncFirst::before(&ALL, Some(now), Immediate, true), None, "{now:?}");
        }
        assert_eq!(VsyncFirst::before(&ALL, None, Immediate, false), None, "the setting off");
        // (Mailbox after vsync is held at twice the screen's rate)
        for chosen in [Mailbox, Fifo, FifoRelaxed] {
            assert_eq!(VsyncFirst::before(&ALL, None, chosen, true), None, "{chosen:?}");
        }
    }

    /// The only test to call [`main_no_image`]: its counts are the process's.
    #[test]
    fn only_the_main_windows_timeouts_are_counted_and_resizes_say_nothing() {
        let missed = || MAIN_NO_IMAGE.lock().unwrap_or_else(|e| e.into_inner()).0.missed();
        main_no_image(NoImage::Outdated);
        main_no_image(NoImage::Occluded);
        assert_eq!((main_timeouts(), missed()), ((0, 0), 0));
        for _ in 0..3 {
            main_no_image(NoImage::Timeout);
        }
        main_no_image(NoImage::Lost);
        assert_eq!((main_timeouts(), missed()), ((3, 3), 4));
    }

    /// The recent ones are those of the last 10 s, however long it was since
    /// the count was last read: a frozen viewer reads it late.
    #[test]
    fn a_timeout_is_recent_for_ten_seconds() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut timeouts = Timeouts::default();
        assert_eq!(timeouts.count(at(0)), (0, 0));
        timeouts.add(at(1));
        timeouts.add(at(8));
        assert_eq!(timeouts.count(at(9)), (2, 2));
        assert_eq!(timeouts.count(at(12)), (1, 2));
        assert_eq!(timeouts.count(at(40)), (0, 2));
        // one a second for an hour: nothing older is kept
        for s in 100..3700 {
            timeouts.add(at(s));
        }
        assert_eq!(timeouts.count(at(3699)), (11, 3602));
        assert!(timeouts.recent.len() <= 11);
    }

    #[test]
    fn present_mode_names() {
        assert_eq!(parse("immediate"), Some(Immediate));
        assert_eq!(parse(" Mailbox "), Some(Mailbox));
        assert_eq!(parse("FIFO"), Some(Fifo));
        assert_eq!(parse("fifo-relaxed"), Some(FifoRelaxed));
        assert_eq!(parse("fifo_relaxed"), Some(FifoRelaxed));
        assert_eq!(parse("FifoRelaxed"), Some(FifoRelaxed));
        for bad in ["", "vsync", "auto", "1"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        for mode in ALL {
            assert_eq!(parse(name(mode)), Some(mode));
        }
    }
}
