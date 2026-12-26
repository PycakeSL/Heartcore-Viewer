// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagent.cpp, newview/llagentui.cpp, newview/llagentui.h,
//   llcharacter/llanimationstates.cpp, llcharacter/llcharacter.cpp,
//   llcharacter/llcharacter.h, newview/llfloater360capture.cpp,
//   newview/llfloater360capture.h, newview/llfloaterperms.cpp,
//   newview/llfloaterperms.h, newview/llfloatersnapshot.cpp,
//   newview/llfloatersnapshot.h, newview/llinventorypanel.cpp,
//   newview/llinventorypanel.h, newview/llpanelsnapshotinventory.cpp,
//   newview/llpanelsnapshotpostcard.cpp, newview/llpanelsnapshotprofile.cpp,
//   newview/llpostcard.cpp, newview/llpostcard.h,
//   newview/llsnapshotlivepreview.cpp, newview/llsnapshotlivepreview.h,
//   newview/llstatusbar.cpp, newview/llstatusbar.h, newview/llviewermedia.cpp,
//   newview/llviewermedia.h, newview/llviewermenufile.cpp,
//   newview/llviewerwindow.cpp, newview/llviewerwindow.h,
//   newview/llwebprofile.cpp, newview/llwebprofile.h
//     Copyright (C) 2010-2026, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Kitty Barnett (RLVa:KB, @showloc in photo names) and
//     PanteraPolnocy (FS:PP, snapshot sound)
//   newview/app_settings/commands.xml,
//   newview/skins/default/xui/en/menu_viewer.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Photos in the app (LLFloaterSnapshot, LLSnapshotLivePreview,
//! LLViewerWindow::rawSnapshot / saveImageLocal, indra/newview, originally
//! LGPL 2.1): a photo is a job of one or more frames drawn offscreen at its
//! size (`Renderer::snapshot_request`), stitched when it is drawn in tiles,
//! then a preview, a held freeze frame, a file written on a worker, or a
//! texture encoded on a worker and uploaded to the Photo Album
//! (LLPanelSnapshotInventory::onSend, LLSnapshotLivePreview::saveTexture),
//! or a PNG posted to the profile feed (LLPanelSnapshotProfile::onSend,
//! LLWebProfile::uploadImage).

use super::App;
use crate::crash::photo as crash_photo;
use crate::snapshot::{self, ContextPass, PausedPart, TilePass, gallery, inventory, profile, save};
use crate::ui::snapshot::{Action, Destination, EmailView, InventoryView, ProfileView};
use crate::ui_sound::UiSound;
use aurora_net::NetCommand;
use aurora_net::inventory::upload::{self as upload, Kind, Prices, Receipt};
use aurora_render::{Renderer, SnapshotSpec};
use glam::Mat4;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The avatar raising its camera (ANIM_AGENT_SNAPSHOT, llanimationstates.cpp).
const ANIM_AGENT_SNAPSHOT: Uuid = Uuid::from_u128(0xeae8905b_271a_99e2_4c0e_31106afd100c);
/// Long side of the preview image, never above the window's.
const PREVIEW_SIDE: u32 = 1024;
/// The preview follows the camera once it has been still this long.
const SETTLE: Duration = Duration::from_millis(250);
/// How long a part of a photo waits for a render thread still busy with
/// the frame before (a pipeline still made, a slow part)
/// before the photo is given up: far past any frame, short of forever.
const PHOTO_WAIT: Duration = Duration::from_secs(30);
/// Bytes a photo may take when the driver does not report its memory.
const DEFAULT_TARGET_BYTES: u64 = 1_600_000_000;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Purpose {
    Preview,
    /// To a file; Some: the one chosen in "Save as".
    Save(Option<PathBuf>),
    /// Freeze frame: kept, shown, saved by "Take the photo".
    Hold,
    /// To the inventory, at the confirmed price.
    Inventory(i32),
    /// To the profile feed.
    Profile,
    /// By e-mail.
    Postcard,
    /// An outfit's picture, for the image request (#2716).
    Outfit(Uuid),
}

impl Purpose {
    /// As the crash report names it.
    fn noted(&self) -> crash_photo::Kind {
        use crash_photo::Kind;
        match self {
            Purpose::Preview => Kind::Preview,
            Purpose::Save(_) => Kind::Disk,
            Purpose::Hold => Kind::Freeze,
            Purpose::Inventory(_) => Kind::Inventory,
            Purpose::Profile => Kind::Profile,
            Purpose::Postcard => Kind::Postcard,
            Purpose::Outfit(_) => Kind::Outfit,
        }
    }

    /// A preview, drawn again and again: not logged, not "busy".
    fn quiet(&self) -> bool {
        matches!(self, Purpose::Preview)
    }

    /// An outfit's picture: square, never the interface or the HUDs.
    fn outfit(&self) -> bool {
        matches!(self, Purpose::Outfit(_))
    }
}

/// The side of an outfit's picture as it is drawn, reduced to 256 afterwards.
pub(super) const OUTFIT_PHOTO_SIDE: u32 = 512;

/// A photo on its way to the inventory or the profile feed.
enum Upload {
    /// Scaled and encoded on a worker.
    Encoding {
        rx: crossbeam_channel::Receiver<Result<Vec<u8>, String>>,
        cost: i32,
    },
    /// Sent (`NetCommand::UploadAsset`), its answer awaited.
    Sent(Uuid),
    /// Encoded, then posted to the web profile on the network's runtime.
    Profile {
        rx: crossbeam_channel::Receiver<ProfileStep>,
        /// The PNG's size, once encoded.
        bytes: Option<usize>,
    },
    /// Encoded, then sent through SendPostcard on the network's runtime.
    Postcard {
        rx: crossbeam_channel::Receiver<PostcardStep>,
        encoded: bool,
    },
}

/// How a postcard goes.
enum PostcardStep {
    Encoded,
    Done(Result<(), aurora_net::postcard::Error>),
}

/// How a profile post goes.
enum ProfileStep {
    Encoded(usize),
    Done(Result<(), profile::Error>),
}

struct Job {
    purpose: Purpose,
    size: (u32, u32),
    tiles: Vec<TilePass>,
    next: usize,
    /// The current tile's frame is asked.
    asked: bool,
    /// Frames the current tile waited for the render thread (said once),
    /// since when.
    waited: u32,
    waiting: Option<Instant>,
    pixels: Vec<u8>,
    interface: bool,
    huds: bool,
    started: Instant,
    /// Drawn in several parts: the instant of the first, which the others
    /// show (`snapshot::Hold`).
    hold: Option<snapshot::Hold>,
    /// The whole photo drawn small before its tiles, for their occlusion.
    context: ContextPass,
    /// Its parts wait while the 3D drawing is paused behind.
    paused: snapshot::PausedWait,
    /// What the crash report says of it (crash/photo.rs), its step's own
    /// figures filled in as each one is asked.
    noted: crash_photo::Photo,
    /// The crash report knows of it (a step asked, or its wait).
    known: bool,
    /// The next step noted is its first, or its first again.
    first: bool,
}

impl Job {
    /// Notes the step about to be asked for a crash report, before its
    /// frame: `per_pixel` bytes of video memory a pixel, `cost` a pixel's
    /// GPU time.
    fn note_step(&mut self, step: crash_photo::Step, pass: (u32, u32), per_pixel: u64, cost: &snapshot::GpuCost) {
        let noted = &mut self.noted;
        noted.parts = self.tiles.len() as u32;
        noted.step = step;
        noted.set_pass(pass, per_pixel, cost);
        // (a photo planned again goes on: it began with its first step)
        let first = std::mem::replace(&mut self.first, false) && noted.again == 0;
        self.known = true;
        crash_photo::step(noted.clone(), first);
    }

    /// What its frames' GPU times come back with: a preview's are not
    /// followed, and one read with a photo's would hide it.
    fn timed(&self) -> u32 {
        if self.purpose.quiet() { 0 } else { self.noted.id }
    }

    /// Notes that it waits for the paused 3D drawing, before its first step
    /// too: the report would not know of it.
    fn note_wait(&mut self, per_pixel: u64, cost: &snapshot::GpuCost) {
        if !self.known {
            let (step, pass) = match self.context {
                ContextPass::Pending(size) => (crash_photo::Step::Depth, size),
                _ => (
                    crash_photo::Step::Part(self.next as u32 + 1),
                    self.tiles.get(self.next).map_or(self.size, |t| (t.draw.width, t.draw.height)),
                ),
            };
            self.note_step(step, pass, per_pixel, cost);
            // (its time counts from the step really asked)
            self.first = true;
        }
        crash_photo::ended(self.purpose.quiet(), crash_photo::End::Waiting);
    }

    /// Drawn again from its first part, in `tiles`: a new instant, so the
    /// whole photo's depth is drawn again before them.
    fn restart(&mut self, tiles: Vec<TilePass>, occlusion: bool) {
        self.context = ContextPass::plan(self.size, tiles.len(), occlusion);
        self.tiles = tiles;
        self.next = 0;
        self.pixels = Vec::new();
        self.hold = None;
    }
}

/// A held photo (freeze frame) and what shows it.
struct Held {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    texture: Option<egui::TextureHandle>,
}

/// The photo frame drawn this frame: how the app lays it out.
pub(super) struct PhotoFrame {
    /// Width over height of the whole photo.
    pub aspect: f32,
    /// Off-centre projection of the tile drawn (identity in one pass).
    pub tile: Mat4,
    /// The photo's height: the levels of detail are chosen for it.
    pub height: u32,
    /// How many times taller it is than the window's view of it
    /// (`snapshot::view_scale`).
    pub scale: f32,
    pub context: aurora_render::PhotoContext,
}

type Thumb = (PathBuf, Option<(u32, u32, Vec<u8>)>);

/// Why a photo was given up, told with "Could not draw the photo".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DrawFailure {
    /// The video memory refused what the frame needed.
    Memory,
    /// The graphics device was lost, or the render thread is gone.
    Lost,
    /// The picture did not come in time.
    Late,
    /// No picture came back, for no reason known.
    NoPicture,
}

impl DrawFailure {
    /// As the crash report tells it.
    fn noted(self) -> crash_photo::End {
        match self {
            DrawFailure::Memory => crash_photo::End::Memory,
            DrawFailure::Lost => crash_photo::End::Lost,
            DrawFailure::Late => crash_photo::End::Late,
            DrawFailure::NoPicture => crash_photo::End::NoPicture,
        }
    }

    fn message(self) -> String {
        let failed = aurora_i18n::tr!("photo-draw-failed");
        match self {
            Self::Memory => aurora_i18n::tr!("photo-draw-why-memory", failed = failed),
            Self::Lost => aurora_i18n::tr!("photo-draw-why-lost", failed = failed),
            Self::Late => aurora_i18n::tr!("photo-draw-why-late", failed = failed),
            Self::NoPicture => aurora_i18n::tr!("photo-draw-why-nothing", failed = failed),
        }
    }
}

/// Why photos were given up, each kept for what it was asked for: a
/// photo started meanwhile does not clear the reason of an outfit's picture that failed before it was read. Previews
/// keep none (drawn again and again, never told).
#[derive(Default)]
struct Failures(Vec<(Purpose, DrawFailure)>);

impl Failures {
    /// The last few: a reason is read within frames of its failure.
    const KEPT: usize = 4;

    fn set(&mut self, purpose: Purpose, why: DrawFailure) {
        if purpose.quiet() {
            return;
        }
        self.forget(&purpose);
        self.0.insert(0, (purpose, why));
        self.0.truncate(Self::KEPT);
    }

    fn forget(&mut self, purpose: &Purpose) {
        self.0.retain(|(p, _)| p != purpose);
    }

    fn of(&self, purpose: &Purpose) -> Option<DrawFailure> {
        self.0.iter().find(|(p, _)| p == purpose).map(|&(_, why)| why)
    }
}

/// The text of a refusal and the title of the open dialog it names.
type Refusal = (String, &'static str);

/// The refusals that end, and those kept: a refusal ends once the dialog it
/// names is not the `open` one any more, even with another opened since.
fn refusals_ending(refusals: Vec<Refusal>, open: Option<&str>) -> (Vec<Refusal>, Vec<Refusal>) {
    refusals.into_iter().partition(|(_, title)| open != Some(*title))
}

/// The message line shows a notice (`Snapshots::notice`), not a result: it
/// offers no Show in inventory, View or Open of an earlier photo. A result
/// said since replaces the text, and its action comes back.
fn message_is_notice(message: Option<&(String, bool)>, notice: Option<&String>) -> bool {
    message.zip(notice).is_some_and(|((text, _), notice)| text == notice)
}

/// `Snapshots::message` and `Snapshots::notice`, set aside.
type Covered = (Option<(String, bool)>, Option<String>);

pub(super) struct Snapshots {
    pub ui: crate::ui::snapshot::SnapshotUi,
    job: Option<Job>,
    /// The photos started so far: the number of the one under way
    /// (`FrameParams::photo_job`).
    jobs: u64,
    /// The photo frame of the frame being drawn (its interface hidden).
    pub capturing: Option<SnapshotSpec>,
    preview: Option<egui::TextureHandle>,
    /// What the preview was drawn for (window size, interface, HUDs).
    preview_for: Option<((u32, u32), bool, bool)>,
    pub(super) preview_wanted: bool,
    /// The photo window was open last frame (its opening asks a preview).
    was_open: bool,
    camera: Option<[f32; 7]>,
    camera_moved: Option<Instant>,
    saving: Option<save::Saving>,
    pub(super) message: Option<(String, bool)>,
    /// Counts the messages said: each one is new, the same text said again
    /// included (a long error scrolls from its top each time).
    pub(super) message_seq: u64,
    /// Why photos were given up (each cleared as the next of its kind
    /// starts), and whether the last frame said the video memory refused its
    /// targets.
    draw_failures: Failures,
    memory_full: bool,
    pub(super) last_saved: Option<PathBuf>,
    gallery: Vec<(PathBuf, Option<egui::TextureHandle>)>,
    /// The folder the gallery was read from.
    gallery_folder: Option<PathBuf>,
    thumbs: (crossbeam_channel::Sender<Thumb>, crossbeam_channel::Receiver<Thumb>),
    held: Option<Held>,
    held_view: Option<crossbeam_channel::Receiver<(u32, u32, Vec<u8>)>>,
    dialog: Option<crossbeam_channel::Receiver<(bool, Option<PathBuf>)>>,
    /// The title of that dialog (Save as or the folder), to find it again
    /// (`photo_dialog_busy`).
    dialog_title: &'static str,
    /// The photos' folder as the Disk rows show it, kept with the setting
    /// it was written from (`photo_folder_text`): not formatted every frame.
    folder_text: Option<(Option<PathBuf>, String)>,
    /// The refusals said (`photo_dialog_refused`), each with the title of
    /// the dialog it names: it ends once that dialog is closed. It goes only
    /// while the window still says it (`unrefuse`), so that a result or an
    /// error said since stays, and what it covered comes back.
    refusals: Vec<Refusal>,
    /// The message line and its notice from before the refusal it says now:
    /// they come back when the refusal ends, a result with its action
    /// (`say_refusal`, `unrefuse`). None once anything else is said.
    covered: Option<Covered>,
    /// The window was closed when the photo was asked (Ctrl+`).
    quiet: bool,
    /// A photo to disk asked while the renderer draws the frame (the
    /// toolbar's Snapshot to disk): taken by the next `photo_update`.
    to_disk: bool,
    /// The price to confirm before the upload.
    pub(super) confirm: Option<i32>,
    /// The price the balance cannot pay.
    pub(super) short: Option<i32>,
    upload: Option<Upload>,
    /// The message tells of this item, saved to the inventory.
    pub(super) message_item: Option<Uuid>,
    /// The message tells of a post to the profile feed ("View").
    pub(super) message_profile: bool,
    /// The text of the last notice said in the message line (a refused
    /// dialog): while the message is that
    /// text, it offers no earlier result's action (`message_is_notice`).
    notice: Option<String>,
    /// "Take" waits since then for the pipelines the photo's settings compile
    /// on a worker (`Renderer::photo_ready`).
    pipeline_wait: Option<Instant>,
    /// What a pixel costs the GPU: the pixels of a photo pass.
    gpu_cost: snapshot::GpuCost,
    /// What a pixel's render targets take in video memory, as the renderer
    /// last measured them (`RenderStats::target_bytes_per_pixel`).
    target_bytes: Option<f32>,
    /// The world frozen by the photo mode (`SnapshotUi::freeze_world`):
    /// the instant and the shaders' clock it shows.
    world_freeze: Option<snapshot::Hold>,
    /// The free camera flies, started by the window.
    free_flying: bool,
    /// The Controls window was opened by the free camera: it closes with it.
    free_opened_controls: bool,
    /// A graphics level was chosen from a bar: applied like a change made in
    /// Preferences (renderer, draw distance sent to the region…).
    pub(super) settings_changed: bool,
    /// The web profile's session cookie, for the OpenID cookie it was
    /// asked with (getOpenIDCookieCoro gives it once per login).
    web_auth: std::sync::Arc<parking_lot::Mutex<Option<(String, String)>>>,
    /// The demo's web profile.
    demo_profile: Option<profile::demo::Server>,
    demo: Option<DemoPhoto>,
    /// The shadow quality and the ambient occlusion last given to the
    /// renderer (`photo_render_settings`).
    pub(super) quality_drawn: Option<(u8, u8)>,
}

impl Snapshots {
    /// A photo is being drawn (the crash report's effects list).
    pub(super) fn drawing(&self) -> bool {
        self.job.is_some()
    }

    /// After a GPU recovery (gpu_recovery.rs): a photo under way is given up,
    /// its frames asked of the lost renderer never come back.
    pub(super) fn gpu_lost(&mut self) {
        if self.job.is_some() {
            log::warn!("photo: given up, the GPU was lost while it was drawn");
            self.give_up(DrawFailure::Lost);
        }
    }

    /// The photo under way is given up, and why is said.
    fn give_up(&mut self, why: DrawFailure) {
        if let Some(job) = self.job.take() {
            crash_photo::ended(job.purpose.quiet(), why.noted());
            self.draw_failures.set(job.purpose, why);
        }
        self.say(why.message(), true);
    }

    /// What to say of a photo asked for `purpose` that ended without its
    /// pixels.
    pub(super) fn failure_message(&self, purpose: &Purpose) -> String {
        self.draw_failures.of(purpose).unwrap_or(DrawFailure::NoPicture).message()
    }
}

struct DemoPhoto {
    frame: u64,
    /// AURORA_DEMO_SNAPSHOT_EVERY=<frames>: the photo saved again every
    /// so many frames.
    every: Option<u64>,
    /// None: only the window.
    save: Option<((u32, u32), snapshot::FileFormat, Option<PathBuf>)>,
    full_frame: bool,
    aspect: Option<snapshot::Aspect>,
    inventory: Option<DemoInventory>,
    /// AURORA_DEMO_SNAPSHOT=profile | profile-fail: posted to the demo's
    /// web profile (which refuses it with -fail).
    profile: bool,
    /// AURORA_DEMO_SNAPSHOT=postcard | postcard-fail: sent by e-mail, the
    /// demo answering itself (too big with -fail).
    postcard: bool,
    /// AURORA_DEMO_SNAPSHOT=dof | full-dof: the window's depth of field on,
    /// f/1.4, focused by hand on the own avatar (3.3 m).
    dof: bool,
    /// AURORA_DEMO_SNAPSHOT=prefs-dof: the Preferences' depth of field on,
    /// the window's at All sharp.
    prefs_dof: bool,
    /// The world frozen (`-frozen`).
    frozen: bool,
    /// AURORA_DEMO_SNAPSHOT=light: sunset, a brighter exposure, the clouds
    /// still and the worn lights off.
    light: bool,
    /// AURORA_DEMO_SNAPSHOT=windlight[-keep]: the library's "Coastal
    /// Sunset" sky and "Murky Water" with the sun turned low in the east,
    /// in the photo window; `-keep` keeps that light (frame 900) and closes
    /// the window (960).
    windlight: Option<bool>,
}

/// AURORA_DEMO_SNAPSHOT=inventory…: the photo sent to the inventory.
struct DemoInventory {
    size: inventory::TextureSize,
    /// The price is confirmed 60 frames after it is asked.
    confirm: bool,
    /// A balance below the price.
    poor: bool,
}

impl Snapshots {
    /// The photo window's line (an outcome), said anew.
    pub(super) fn say(&mut self, text: String, error: bool) {
        self.message = Some((text, error));
        self.message_seq = self.message_seq.wrapping_add(1);
        self.covered = None;
    }

    /// The line empty again (a new photo), nothing left to come back in it.
    pub(super) fn empty_line(&mut self) {
        self.message = None;
        self.covered = None;
    }

    /// A refusal said in that line for a time. What it covers is set aside,
    /// not lost: an upload already done keeps its result and its action. A
    /// refusal over another keeps what the first one covered.
    fn say_refusal(&mut self, text: String) {
        let covered = self.covered.take().unwrap_or_else(|| (self.message.clone(), self.notice.clone()));
        self.notice = Some(text.clone());
        self.say(text, false);
        self.covered = Some(covered);
    }

    /// The line says a refusal: `covered` is set only while it does.
    fn refusal_said(&self) -> bool {
        self.covered.is_some()
    }

    /// The refusal is over: the line says the one that still holds (`next`),
    /// if any, or again what they covered; nothing changes when it says
    /// something else since (a result, an error).
    fn unrefuse(&mut self, refusal: &str, next: Option<&str>) {
        if self.message.as_ref().is_some_and(|(text, _)| text == refusal) {
            match next {
                Some(next) => self.say_refusal(next.to_owned()),
                None => (self.message, self.notice) = self.covered.take().unwrap_or_default(),
            }
        }
    }

    /// The previous outcome is not a real new photo's: drop its line, as its
    /// stored draw failure is dropped when the photo starts. Quiet previews
    /// must not erase an outcome that is already being shown (#6530).
    pub(super) fn clear_message_for_photo(&mut self, purpose: &Purpose) {
        if !purpose.quiet() {
            self.empty_line();
        }
    }
}

impl Default for Snapshots {
    fn default() -> Self {
        Snapshots {
            ui: Default::default(),
            job: None,
            draw_failures: Failures::default(),
            memory_full: false,
            capturing: None,
            jobs: 0,
            preview: None,
            preview_for: None,
            preview_wanted: false,
            was_open: false,
            camera: None,
            camera_moved: None,
            saving: None,
            message: None,
            message_seq: 0,
            last_saved: None,
            gallery: Vec::new(),
            gallery_folder: None,
            thumbs: crossbeam_channel::unbounded(),
            held: None,
            held_view: None,
            dialog: None,
            dialog_title: "",
            folder_text: None,
            refusals: Vec::new(),
            covered: None,
            quiet: false,
            to_disk: false,
            confirm: None,
            short: None,
            upload: None,
            message_item: None,
            message_profile: false,
            notice: None,
            pipeline_wait: None,
            gpu_cost: Default::default(),
            target_bytes: None,
            world_freeze: None,
            free_flying: false,
            free_opened_controls: false,
            settings_changed: false,
            web_auth: Default::default(),
            demo_profile: None,
            demo: None,
            quality_drawn: None,
        }
    }
}

impl App {
    /// At the start of a frame: the instant the world shows while a photo
    /// is drawn in several parts, the first part's from its frame to the
    /// last part's (`snapshot::Hold`); None otherwise.
    /// The world frozen by the photo mode shows its instant throughout,
    /// the photo's parts included.
    pub(super) fn photo_hold(&mut self, now: Instant) -> Option<snapshot::Hold> {
        let clock = self.start.elapsed().as_secs_f32();
        let frozen = self.photo_freeze_world(now, clock);
        let Some(job) = self.snapshots.job.as_mut() else {
            return frozen;
        };
        let now = frozen.unwrap_or(snapshot::Hold {
            at: now,
            clock,
            later: false,
        });
        let (part, parts) = job.context.part(job.next, job.tiles.len());
        snapshot::Hold::for_part(parts, part, &mut job.hold, now).or(frozen)
    }

    /// The world frozen for the photo (issue #1154), from the switch to the
    /// photo mode's end: what moves holds still (avatars, animations,
    /// objects, particles, flexible prims, animated textures, water,
    /// clouds), the camera flies on. LLFloater360Capture::freezeWorld
    /// (indra/newview/llfloater360capture.cpp, originally LGPL 2.1) pauses
    /// every character, sets FreezeTime and stops the particles and the
    /// clouds the same way.
    fn photo_freeze_world(&mut self, now: Instant, clock: f32) -> Option<snapshot::Hold> {
        // (a start and its arrival handled in one frame still count)
        let teleport = self.world.take_teleport_began() || self.world.teleporting;
        if !freeze_world_kept(self.panels.snapshot, self.in_world(), teleport) {
            if self.snapshots.ui.freeze_world && teleport {
                log::info!("world freeze ended by a teleport");
            }
            self.snapshots.ui.freeze_world = false;
        }
        let wanted = self.snapshots.ui.freeze_world;
        if wanted != self.snapshots.world_freeze.is_some() {
            self.snapshots.world_freeze = wanted.then_some(snapshot::Hold {
                at: now,
                clock,
                later: false,
            });
            self.world.freeze_motion(wanted.then_some(now));
            // every avatar and animated object holds its pose
            // (LLCharacter::requestPause)
            self.scene.pause_all_skeletons = wanted;
        }
        self.snapshots.world_freeze
    }

    /// Whether this frame's 3D drawing is paused behind
    /// (texture_budget::Background::paused, busy_pause.rs): not for a frame
    /// that carries a part of a photo. No part is asked while the drawing is
    /// paused for memory (`snapshot::PausedWait`), but the pause can begin
    /// after the part of the frame was asked, or while one asked is still on
    /// its way; the busy card's pause only ends after the frame of a photo's
    /// first part. Drawn paused, it was only sky (the empty lists, at a
    /// sixteenth of its size).
    pub(super) fn scene_paused(&self) -> bool {
        self.drawing_paused() && self.snapshots.capturing.is_none()
    }

    /// Whether the photo mode holds the world still.
    pub(super) fn photo_world_frozen(&self) -> bool {
        self.snapshots.world_freeze.is_some()
    }

    /// Before a frame is laid out: the photo frame it carries, if any.
    pub(super) fn photo_frame(&mut self, renderer: &mut Renderer) -> Option<PhotoFrame> {
        let textures = &self.scene.textures;
        // (the textures all at their last level wait as the pause does:
        // gaming mode ends for a photo, its textures load again, #4155)
        let paused = textures.drawing_paused() || textures.wants_dropped();
        let (pending, passes) = (textures.pending_in_view(), textures.wants_passes());
        let occlusion = self.photo_ambient_occlusion() > 0;
        let (per_pixel, _) = self.photo_pixel_cost(renderer);
        // (again for each step: Ray Reconstruction can be refused on the way)
        let asks = self.snapshots.job.as_ref().is_some_and(|job| !job.asked);
        let costly = asks.then(|| self.photo_costly(renderer));
        let s = &mut self.snapshots;
        s.capturing = None;
        let job = s.job.as_mut()?;
        if let Some(costly) = costly {
            job.noted.effects = costly;
        }
        // (a part already asked is drawn all the same: the frame that
        // carries it draws the scene, `App::scene_paused`)
        if !job.asked {
            let waited = job.paused.waiting();
            match job.paused.next(Instant::now(), paused, pending, passes) {
                PausedPart::Draw if waited => {
                    log::info!(
                        "photo: the 3D drawing and the textures are back, drawn from its first part ({pending} textures in view left)"
                    );
                }
                PausedPart::Draw => {}
                PausedPart::Wait => {
                    job.note_wait(per_pixel, &s.gpu_cost);
                    return None;
                }
                PausedPart::StartOver => {
                    log::info!(
                        "photo: the 3D drawing is paused behind or the textures dropped (gaming mode), the photo waits for them ({} of {} part(s) drawn, drawn again)",
                        job.next,
                        job.tiles.len()
                    );
                    job.next = 0;
                    job.pixels = Vec::new();
                    job.hold = None;
                    job.context = ContextPass::plan(job.size, job.tiles.len(), occlusion);
                    job.note_wait(per_pixel, &s.gpu_cost);
                    job.first = true;
                    return None;
                }
            }
        }
        if job.asked {
            if renderer.failed() || renderer.device_lost() {
                // the frame asked never came back (the render thread is gone)
                log::warn!("photo: the frame of part {} was not drawn", job.next + 1);
                s.give_up(DrawFailure::Lost);
                return None;
            }
            // the GPU still had the frame before (a part that took
            // long): no frame was built and the
            // part is still asked, so this frame carries it again
            let since = *job.waiting.get_or_insert_with(Instant::now);
            if since.elapsed() > PHOTO_WAIT {
                // a GPU that never finishes, though not lost: the photo
                // is given up, not drawn later for nobody
                log::warn!(
                    "photo: part {} waited {:?} for the render thread: given up",
                    job.next + 1,
                    PHOTO_WAIT
                );
                renderer.drop_snapshot();
                s.give_up(DrawFailure::Late);
                return None;
            }
            if job.waited == 0 {
                log::info!("photo: part {} waits for the render thread", job.next + 1);
            }
            job.waited += 1;
        }
        let scale = snapshot::view_scale(job.size, renderer.size(), self.settings.render_scale_percent);
        if let ContextPass::Pending((width, height)) = job.context {
            // the whole photo, for the tiles' occlusion: nothing of it is kept
            let spec = SnapshotSpec {
                width,
                height,
                interface: false,
                huds: false,
                photo: (width, height),
                id: job.timed(),
            };
            if !job.asked {
                job.note_step(crash_photo::Step::Depth, (width, height), per_pixel, &s.gpu_cost);
            }
            renderer.snapshot_request = Some(spec);
            job.asked = true;
            s.capturing = Some(spec);
            return Some(PhotoFrame {
                aspect: job.size.0 as f32 / job.size.1.max(1) as f32,
                tile: Mat4::IDENTITY,
                // (the tiles' levels of detail: the same depth)
                height: job.size.1,
                scale,
                context: aurora_render::PhotoContext::Record,
            });
        }
        let tile = job.tiles[job.next].draw;
        let single = job.tiles.len() == 1;
        let spec = SnapshotSpec {
            width: tile.width,
            height: tile.height,
            // tiles are laid out for the whole photo: no interface or HUD,
            // which the window places on its own screen
            interface: job.interface && single,
            huds: job.huds && single,
            photo: job.size,
            id: job.timed(),
        };
        if !job.asked {
            let part = crash_photo::Step::Part(job.next as u32 + 1);
            job.note_step(part, (tile.width, tile.height), per_pixel, &s.gpu_cost);
        }
        renderer.snapshot_request = Some(spec);
        job.asked = true;
        s.capturing = Some(spec);
        Some(PhotoFrame {
            aspect: job.size.0 as f32 / job.size.1.max(1) as f32,
            tile: if single {
                Mat4::IDENTITY
            } else {
                snapshot::tile_matrix(job.size, tile)
            },
            height: job.size.1,
            scale,
            context: if job.context == ContextPass::Drawn {
                aurora_render::PhotoContext::Use
            } else {
                aurora_render::PhotoContext::None
            },
        })
    }

    /// The GPU time of a frame just reported, as a photo would spend it
    /// (its traced passes run more rounds), which plans the photo's passes
    /// (`snapshot::GpuCost`), and the video memory its targets take.
    pub(super) fn photo_gpu_time(&mut self, stats: &aurora_render::RenderStats) {
        self.snapshots.gpu_cost.note(stats.gpu_photo_ms, stats.gpu_pixels);
        crash_photo::measured(stats.gpu_snapshot);
        self.snapshots.memory_full = stats.video_memory_full;
        if stats.target_bytes_per_pixel.is_some() {
            self.snapshots.target_bytes = stats.target_bytes_per_pixel;
        }
    }

    /// After a frame was drawn: the part of the photo it carried.
    pub(super) fn photo_drawn(&mut self, renderer: &mut Renderer) {
        let Some(answer) = renderer.snapshot.take() else {
            return;
        };
        // (for a photo drawn again, read before the job is borrowed)
        let occlusion = self.photo_ambient_occlusion() > 0;
        let Some(size) = self.snapshots.job.as_ref().map(|job| job.size) else {
            return;
        };
        let Some(job) = self.snapshots.job.as_mut() else {
            return;
        };
        job.asked = false;
        if job.waited > 0 {
            log::info!("photo: part {} drawn after {} frame(s) of waiting", job.next + 1, job.waited);
            job.waited = 0;
        }
        job.waiting = None;
        if let ContextPass::Pending(size) = job.context {
            // (its pixels are not the photo's; a frame that did not come
            // back leaves the tiles without it, as before)
            job.context = if answer.is_some_and(|(w, h, _)| (w, h) == size) {
                ContextPass::Drawn
            } else {
                log::warn!("photo: the whole photo's depth was not drawn, the tiles go without it");
                ContextPass::None
            };
            return;
        }
        let pass = job.tiles[job.next];
        let pass_pixels = u64::from(pass.draw.width) * u64::from(pass.draw.height);
        let answer = answer.filter(|(w, h, _)| (*w, *h) == (pass.draw.width, pass.draw.height));
        // a pass the driver ended (the GPU reset under it, past its time
        // limit) reads back black, its alpha opaque, and one the renderer
        // could not draw (the video memory refused what it needs) sends no
        // frame: drawn again from the start in smaller parts, for the rest of
        // the photo. A black part no larger than the window's frame, which is
        // drawn every frame, is not split: its black is real (a dark scene)
        // and kept. A part with no frame is split below the
        // window's size too (a card over its budget cannot hold the live
        // frame either), and gives the photo up once the parts are down to
        // `snapshot::MIN_REFUSED_PIXELS`
        let overlaid = job.tiles.len() == 1 && (job.interface || job.huds);
        if snapshot::draw_again(answer.as_ref().map(|(_, _, pixels)| pixels.as_slice()), overlaid)
            && !renderer.device_lost()
            && if answer.is_none() {
                self.snapshots.gpu_cost.refused(pass_pixels)
            } else {
                self.snapshots.gpu_cost.failed(pass_pixels, renderer.size())
            }
        {
            let part = (job.next + 1, job.tiles.len());
            let missing = answer.is_none();
            let tiles = self.photo_tiles(renderer, size);
            log::warn!(
                "photo: part {} of {} ({} x {}) {}: drawn again in {} part(s)",
                part.0,
                part.1,
                pass.draw.width,
                pass.draw.height,
                if missing {
                    "was not drawn"
                } else {
                    "came back black (a GPU reset, or a black part)"
                },
                tiles.len()
            );
            if let Some(job) = self.snapshots.job.as_mut() {
                job.noted.again += 1;
                job.restart(tiles, occlusion);
            }
            return;
        }
        let Some((_, _, pixels)) = answer else {
            log::warn!("photo: part {} of {} not drawn", job.next + 1, job.tiles.len());
            let why = if renderer.device_lost() {
                DrawFailure::Lost
            } else if self.snapshots.memory_full {
                DrawFailure::Memory
            } else {
                DrawFailure::NoPicture
            };
            self.snapshots.give_up(why);
            return;
        };
        // the device lost under the pass: nothing it read back is the photo
        if renderer.device_lost() {
            log::warn!(
                "photo: the GPU was lost while part {} of {} was drawn",
                job.next + 1,
                job.tiles.len()
            );
            self.snapshots.give_up(DrawFailure::Lost);
            return;
        }
        if job.tiles.len() == 1 {
            job.pixels = pixels;
        } else {
            if job.pixels.is_empty() {
                job.pixels = vec![0; job.size.0 as usize * job.size.1 as usize * 4];
            }
            snapshot::stitch(&mut job.pixels, job.size.0, pass, &pixels);
        }
        job.next += 1;
        if job.next < job.tiles.len() {
            return;
        }
        let Some(job) = self.snapshots.job.take() else {
            return;
        };
        crash_photo::ended(job.purpose.quiet(), crash_photo::End::Drawn);
        let render_ms = job.started.elapsed().as_millis();
        if !job.purpose.quiet() {
            log::info!(
                "photo: {} x {} drawn in {} part(s), {render_ms} ms",
                job.size.0,
                job.size.1,
                job.tiles.len()
            );
        }
        match job.purpose {
            Purpose::Preview => {
                let image = egui::ColorImage::from_rgba_unmultiplied([job.size.0 as usize, job.size.1 as usize], &job.pixels);
                self.snapshots.preview = Some(self.egui_ctx.load_texture("photo_preview", image, egui::TextureOptions::LINEAR));
            }
            Purpose::Hold => {
                let side = renderer.size().0.max(renderer.size().1);
                self.photo_hold_pixels(job.size, job.pixels, side);
                self.photo_shutter();
            }
            Purpose::Save(path) => self.photo_save(job.size, job.pixels, path),
            Purpose::Inventory(cost) => self.photo_encode(job.size, job.pixels, cost),
            Purpose::Profile => self.photo_post(job.size, job.pixels),
            Purpose::Postcard => self.photo_postcard(job.size, job.pixels),
            Purpose::Outfit(request) => {
                self.inventory_images.photo = None;
                self.prepare_inventory_photo(request, job.size.0, job.size.1, job.pixels);
            }
        }
    }

    /// The size of the photo for the chosen destination: the disk's
    /// settings, or the inventory's size before it becomes a texture.
    pub(super) fn photo_size(&self, window: (u32, u32)) -> (u32, u32) {
        self.photo_size_for(self.snapshots.ui.destination, window)
    }

    /// Hold a photo (the freeze frame): "Take" and the destinations send
    /// it; shown at the screen's `side`, reduced on a worker.
    fn photo_hold_pixels(&mut self, size: (u32, u32), rgba: Vec<u8>, side: u32) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let (w, h) = size;
        let view = rgba.clone();
        std::thread::spawn(move || {
            let _ = tx.send(save::downscale(w, h, &view, side));
        });
        self.snapshots.held_view = Some(rx);
        self.snapshots.held = Some(Held {
            width: w,
            height: h,
            rgba,
            texture: None,
        });
    }

    /// The size of a photo for `destination` (`photo_size`).
    pub(super) fn photo_size_for(&self, destination: Destination, window: (u32, u32)) -> (u32, u32) {
        let s = &self.settings.snapshot;
        match destination {
            Destination::Disk => s.size(window),
            Destination::Inventory => inventory::capture_size(s.aspect, s.inventory_size, window),
            Destination::Profile => profile::capture_size(s.aspect, s.profile_size, window),
            Destination::Email => profile::capture_size(s.aspect, s.postcard_size, window),
        }
    }

    /// The web profile a post goes to: the grid's with the login's OpenID
    /// cookie, or the demo's server.
    fn photo_profile_web(&mut self) -> Option<profile::Web> {
        let user_agent = crate::media::user_agent();
        if self.demo {
            if self.snapshots.demo_profile.is_none() {
                let fail = std::env::var("AURORA_DEMO_SNAPSHOT").is_ok_and(|m| m == "profile-fail");
                match profile::demo::start(fail) {
                    Ok(server) => self.snapshots.demo_profile = Some(server),
                    Err(e) => log::warn!("photo: demo web profile not started: {e}"),
                }
            }
            let server = self.snapshots.demo_profile.as_ref()?;
            return Some(profile::Web {
                profile: server.url.clone(),
                openid: profile::demo::OPENID.into(),
                openid_host: profile::demo::SIGN_IN_HOST.into(),
                user_agent,
            });
        }
        self.world.login.as_ref()?;
        let base = profile::grid_web_profile(self.settings.grid);
        let (cookie, raw) = self.media.openid.current()?;
        Some(profile::Web {
            profile: profile::profile_url(base)?,
            openid: raw,
            openid_host: cookie.domain,
            user_agent,
        })
    }

    /// What the window shows of a photo for the profile feed.
    pub(super) fn photo_profile_view(&self, window: (u32, u32)) -> ProfileView {
        ProfileView {
            connected: self.demo || self.world.login.is_some(),
            ready: self.demo || (self.world.login.is_some() && self.media.openid.current().is_some()),
            size: self.photo_size(window),
        }
    }

    /// "Post" (LLPanelSnapshotProfile::onSend): the held photo or a new one.
    fn photo_to_profile(&mut self, renderer: &Renderer) {
        if self.photo_busy() {
            return;
        }
        if let Some(held) = &self.snapshots.held {
            let (size, rgba) = ((held.width, held.height), held.rgba.clone());
            self.photo_post(size, rgba);
            return;
        }
        self.photo_job(Purpose::Profile, renderer);
    }

    /// Encode the PNG and post it, off the main thread: the session cookie
    /// of the web profile first when it is not known for this login.
    fn photo_post(&mut self, size: (u32, u32), rgba: Vec<u8>) {
        let Some(web) = self.photo_profile_web() else {
            self.snapshots.say(aurora_i18n::tr!("photo-profile-not-ready").to_owned(), true);
            return;
        };
        let caption: String = self.snapshots.ui.caption.chars().take(profile::MAX_CAPTION).collect();
        let add_location = self.settings.snapshot.profile_location;
        let auth = self.snapshots.web_auth.clone();
        let (tx, rx) = crossbeam_channel::unbounded();
        self.net.runtime().spawn(async move {
            let encoded = tokio::task::spawn_blocking(move || profile::encode_png(size.0, size.1, &rgba)).await;
            let png = match encoded {
                Ok(Ok(png)) => png,
                Ok(Err(e)) => {
                    log::warn!("photo: PNG not encoded: {e}");
                    let _ = tx.send(ProfileStep::Done(Err(profile::Error::ConfigData)));
                    return;
                }
                Err(_) => return,
            };
            let _ = tx.send(ProfileStep::Encoded(png.len()));
            let known = auth
                .lock()
                .as_ref()
                .filter(|(openid, _)| *openid == web.openid)
                .map(|(_, a)| a.clone());
            let cookie = match known {
                Some(cookie) => cookie,
                None => match profile::auth_cookie(&web).await {
                    Ok(cookie) => {
                        *auth.lock() = Some((web.openid.clone(), cookie.clone()));
                        cookie
                    }
                    Err(e) => {
                        let _ = tx.send(ProfileStep::Done(Err(e)));
                        return;
                    }
                },
            };
            let result = profile::post(&web, &cookie, png, &caption, add_location).await;
            let _ = tx.send(ProfileStep::Done(result));
        });
        self.snapshots.upload = Some(Upload::Profile { rx, bytes: None });
        self.photo_shutter();
    }

    /// What the window shows of a postcard: the region takes them
    /// (SendPostcard), or the demo.
    pub(super) fn photo_email_view(&self, window: (u32, u32)) -> EmailView {
        EmailView {
            available: self.demo || self.world.main_has_cap("SendPostcard"),
            size: self.photo_size(window),
            sender: self.photo_postcard_sender(),
        }
    }

    /// "Send" (LLPanelSnapshotPostcard::onSend): the recipients checked
    /// first (PromptRecipientEmail), then the held photo or a new one.
    fn photo_to_postcard(&mut self, renderer: &Renderer) {
        if self.photo_busy() {
            return;
        }
        if !aurora_net::postcard::valid_recipients(&self.snapshots.ui.postcard.to) {
            let text = aurora_i18n::tr!("photo-email-bad-recipient");
            self.snapshots.say(text.to_owned(), true);
            return;
        }
        if let Some(held) = &self.snapshots.held {
            let (size, rgba) = ((held.width, held.height), held.rgba.clone());
            self.photo_postcard(size, rgba);
            return;
        }
        self.photo_job(Purpose::Postcard, renderer);
    }

    /// Our full name, the sender's while "From" is empty
    /// (LLAgentUI::buildFullname).
    fn photo_postcard_sender(&self) -> String {
        self.world
            .legacy_name(&self.world.agent_id)
            .unwrap_or_else(|| self.world.own_name())
    }

    /// The postcard's fields, with the defaults of an empty name, subject
    /// or message (LLPanelSnapshotPostcard::onOpen, missingSubjMsgAlertCallback).
    fn photo_postcard_fields(&self) -> aurora_net::postcard::Postcard {
        let form = &self.snapshots.ui.postcard;
        let or = |text: &str, default: &str| {
            if text.trim().is_empty() {
                default.to_owned()
            } else {
                text.to_owned()
            }
        };
        let own = self.photo_postcard_sender();
        aurora_net::postcard::Postcard {
            to: form.to.trim().to_owned(),
            name: or(&form.name, &own),
            subject: or(&form.subject, aurora_i18n::tr!("photo-email-default-subject")),
            message: or(&form.message, aurora_i18n::tr!("photo-email-default-message")),
            pos_global: self.world.agent_global().map_or([0.0; 3], |g| g.to_array()),
        }
    }

    /// Encode the JPEG and send the postcard, off the main thread; the
    /// demo has no simulator and answers itself (AURORA_DEMO_SNAPSHOT=
    /// postcard-fail: refused).
    fn photo_postcard(&mut self, size: (u32, u32), rgba: Vec<u8>) {
        let url = self.world.main().and_then(|r| r.caps.get("SendPostcard").cloned());
        if url.is_none() && !self.demo {
            self.snapshots.say(aurora_i18n::tr!("photo-email-unavailable").to_owned(), true);
            return;
        }
        let postcard = self.photo_postcard_fields();
        let quality = self.settings.snapshot.jpeg_quality;
        let demo_fail = self.demo && std::env::var("AURORA_DEMO_SNAPSHOT").is_ok_and(|m| m == "postcard-fail");
        let http = self.net.caps_http();
        let (tx, rx) = crossbeam_channel::unbounded();
        self.net.runtime().spawn(async move {
            let encoded = tokio::task::spawn_blocking(move || save::encode_jpeg(size.0, size.1, &rgba, quality)).await;
            let jpeg = match encoded {
                Ok(Ok(jpeg)) => jpeg,
                Ok(Err(e)) => {
                    log::warn!("photo: JPEG not encoded: {e}");
                    let _ = tx.send(PostcardStep::Done(Err(aurora_net::postcard::Error::Failed(e))));
                    return;
                }
                Err(_) => return,
            };
            let _ = tx.send(PostcardStep::Encoded);
            log::info!("photo: postcard of {} bytes", jpeg.len());
            let result = match url {
                Some(url) => aurora_net::postcard::send(&http, &url, &postcard, jpeg).await,
                None if demo_fail => Err(aurora_net::postcard::Error::TooBig),
                None => Ok(()),
            };
            let _ = tx.send(PostcardStep::Done(result));
        });
        self.snapshots.upload = Some(Upload::Postcard { rx, encoded: false });
        self.photo_shutter();
    }

    /// The postcard's progress and outcome (LLPostCard::reportPostResult).
    fn photo_postcard_poll(&mut self) {
        let Some(Upload::Postcard { rx, encoded }) = &mut self.snapshots.upload else {
            return;
        };
        let mut done = None;
        while let Ok(step) = rx.try_recv() {
            match step {
                PostcardStep::Encoded => *encoded = true,
                PostcardStep::Done(result) => done = Some(result),
            }
        }
        let Some(result) = done else {
            return;
        };
        self.snapshots.upload = None;
        let s = &mut self.snapshots;
        s.message_item = None;
        s.message_profile = false;
        match result {
            Ok(()) => {
                log::info!("photo: postcard sent");
                s.say(aurora_i18n::tr!("photo-email-sent").to_owned(), false);
            }
            Err(e) => {
                log::warn!("photo: postcard not sent: {e}");
                // CannotUploadSnapshotEmailTooBig
                let text = match e {
                    aurora_net::postcard::Error::TooBig => aurora_i18n::tr!("photo-email-too-big"),
                    aurora_net::postcard::Error::Failed(_) => aurora_i18n::tr!("photo-email-failed"),
                };
                s.say(text.to_owned(), true);
            }
        }
    }

    /// Start a photo of the destination's size.
    pub(super) fn photo_job(&mut self, purpose: Purpose, renderer: &Renderer) {
        self.snapshots.clear_message_for_photo(&purpose);
        self.snapshots.draw_failures.forget(&purpose);
        let window = renderer.size();
        let outfit = purpose.outfit();
        let full = if outfit {
            (OUTFIT_PHOTO_SIDE, OUTFIT_PHOTO_SIDE)
        } else {
            self.photo_size(window)
        };
        let s = &self.settings.snapshot;
        let size = if purpose.quiet() {
            // the whole view, whatever the photo keeps of it: the window
            // shows its frame over it (`ui::snapshot::preview`)
            let (w, h) = window;
            let scale = (PREVIEW_SIDE as f32 / w.max(h) as f32).min(1.0);
            (
                ((w as f32 * scale).round() as u32).max(16),
                ((h as f32 * scale).round() as u32).max(16),
            )
        } else {
            full
        };
        self.snapshots.gpu_cost.new_photo();
        let tiles = self.photo_tiles(renderer, size);
        if !purpose.quiet() {
            log::info!(
                "photo: {} x {} planned in {} part(s), at most {} Mpx a pass (memory and GPU time; {} bytes a pixel, {})",
                size.0,
                size.1,
                tiles.len(),
                self.photo_max_pixels(renderer) / 1_000_000,
                snapshot::pass_bytes_per_pixel(self.snapshots.target_bytes, self.msaa_samples(renderer)),
                if self.snapshots.target_bytes.is_some() {
                    "measured"
                } else {
                    "estimated"
                }
            );
        }
        // an outfit's picture shows the outfit: never the interface or the
        // HUDs, whatever the Photo window has chosen
        let interface = !outfit && s.interface && snapshot::same_proportions(full, window);
        // (with the ambient occlusion on: GTAO may be forced over its method)
        let context = ContextPass::plan(size, tiles.len(), self.photo_ambient_occlusion() > 0);
        let noted = self.photo_noted(purpose.noted(), size, renderer);
        self.snapshots.jobs += 1;
        // (a photo takes the place of the preview under way)
        if let Some(replaced) = &self.snapshots.job {
            crash_photo::ended(replaced.purpose.quiet(), crash_photo::End::Abandoned);
        }
        self.snapshots.job = Some(Job {
            noted,
            known: false,
            first: true,
            purpose,
            size,
            tiles,
            next: 0,
            asked: false,
            waited: 0,
            waiting: None,
            pixels: Vec::new(),
            interface,
            huds: !outfit && s.huds,
            started: Instant::now(),
            hold: None,
            context,
            paused: Default::default(),
        });
    }

    /// What costs most in a photo, as the crash report's effect words: FSR
    /// takes MetalFX's place in a photo (`follow_metalfx`).
    pub(super) fn photo_costly(&self, renderer: &Renderer) -> String {
        let drawn = (self.photo_shadow_quality(), self.photo_ambient_occlusion());
        // (as many samples as the card has, at most those asked)
        let msaa = format!("aa-msaa{}", self.msaa_samples(renderer));
        super::crash_state::effects_drawn(&self.settings, drawn, false)
            .split(',')
            .map(|word| if word.starts_with("aa-msaa") { msaa.as_str() } else { word })
            .filter(|word| {
                ["contact-shadows", "ray-tracing", "rt-", "aa-", "blend-exact"]
                    .iter()
                    .any(|start| word.starts_with(start))
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    /// What a crash report says of a photo about to start, drawn at `size`:
    /// the free video memory before it, what costs in it. Its step's own
    /// figures come with each step.
    pub(super) fn photo_noted(&self, kind: crash_photo::Kind, size: (u32, u32), renderer: &Renderer) -> crash_photo::Photo {
        let video = renderer.video_memory.read(&renderer.device);
        crash_photo::Photo {
            id: crash_photo::new_id(),
            kind,
            size,
            scale: (snapshot::view_scale(size, renderer.size(), self.settings.render_scale_percent) * 100.0).round() as u32,
            parts: 1,
            step: crash_photo::Step::Part(1),
            again: 0,
            pass: size,
            planned_ms: None,
            limit_ms: Some(self.photo_pass_ms() as u32),
            effects: self.photo_costly(renderer),
            free_mb: video.map(|v| (v.budget as i64 - v.usage as i64) >> 20),
            need_mb: None,
        }
    }

    /// Bytes of video memory a pixel of a photo's pass takes, and what it
    /// costs the GPU: the figures the photos are planned on.
    pub(super) fn photo_pixel_cost(&self, renderer: &Renderer) -> (u64, snapshot::GpuCost) {
        let bytes = snapshot::pass_bytes_per_pixel(self.snapshots.target_bytes, self.msaa_samples(renderer));
        (bytes, self.snapshots.gpu_cost)
    }

    /// How a photo of `size` is drawn (`snapshot::plan`), with the guard
    /// band its effects need: the bloom and the depth of field (at the blur
    /// this photo gets, its `max_coc` grows with its height) read the image
    /// farther than the screen-space passes, and the contact shadows as far
    /// as their rays reach at this photo's scale.
    fn photo_tiles(&self, renderer: &Renderer, size: (u32, u32)) -> Vec<snapshot::TilePass> {
        let bloom = if self.settings.bloom { self.settings.bloom_strength } else { 0.0 };
        let dof = self
            .photo_dof_max_coc(size, renderer.size())
            .map_or(0, aurora_render::dof_tile_reach);
        let scale = snapshot::view_scale(size, renderer.size(), self.settings.render_scale_percent);
        let contact = aurora_render::contact_tile_reach(self.settings.contact_shadows, scale);
        let soft = aurora_render::soft_shadow_tile_reach(self.settings.soft_shadows);
        let guard = snapshot::TILE_GUARD
            .max(soft)
            .max(aurora_render::bloom_tile_reach(bloom))
            .max(dof)
            .max(contact);
        snapshot::plan(size, self.photo_max_side(renderer), self.photo_max_pixels(renderer), guard)
    }

    /// The largest side drawn in one pass: the card's, or in demo
    /// AURORA_DEMO_SNAPSHOT_TILE (to see the tiles and their seams).
    fn photo_max_side(&self, renderer: &Renderer) -> u32 {
        let forced = self
            .demo
            .then(|| std::env::var("AURORA_DEMO_SNAPSHOT_TILE").ok()?.parse::<u32>().ok())
            .flatten();
        forced.unwrap_or_else(|| renderer.max_texture_dimension())
    }

    /// MSAA samples the frames are drawn with (the renderer takes the most
    /// the GPU supports up to the setting's).
    fn msaa_samples(&self, renderer: &Renderer) -> u32 {
        match self.settings.render_settings().aa {
            aurora_render::AntiAliasing::Msaa(n) => renderer.msaa_supported().iter().copied().filter(|&m| m <= n).max().unwrap_or(1),
            _ => 1,
        }
    }

    /// The GPU time a part is planned within (ms).
    fn photo_pass_ms(&self) -> f32 {
        let s = &self.settings.snapshot;
        if s.interface || s.huds {
            snapshot::OVERLAY_PASS_GPU_MS
        } else {
            snapshot::PASS_GPU_MS
        }
    }

    /// The most pixels drawn in one pass (`snapshot::pass_pixels`): half of
    /// the free video memory, besides what the window's frame holds, and
    /// what the GPU draws within its time (`snapshot::GpuCost`; longer with
    /// the interface or the HUDs, which a photo in parts leaves out), never
    /// fewer than the window's.
    fn photo_max_pixels(&self, renderer: &Renderer) -> u64 {
        let ms = self.photo_pass_ms();
        let per_pixel = snapshot::pass_bytes_per_pixel(self.snapshots.target_bytes, self.msaa_samples(renderer));
        let free = renderer
            .video_memory
            .read(&renderer.device)
            .map_or(DEFAULT_TARGET_BYTES, |m| m.budget.saturating_sub(m.usage) / 2);
        snapshot::pass_pixels(free, per_pixel, renderer.size()).min(self.snapshots.gpu_cost.pass_pixels(renderer.size(), ms))
    }

    /// LLViewerWindow::playSnapshotAnimAndSound: the snapshot animation and
    /// the shutter (UISndSnapshot) as a SoundTrigger, both seen and heard by
    /// everyone around; "Quiet photos" (PlayModeUISndSnapshot, the
    /// setting off) skips the two.
    pub(super) fn photo_shutter(&mut self) {
        if !self.settings.snapshot.sound {
            return;
        }
        self.own_animation(ANIM_AGENT_SNAPSHOT, true);
        self.send_sound_trigger(self.settings.audio.ui.uuid(UiSound::Snapshot));
    }

    fn photo_save(&mut self, size: (u32, u32), rgba: Vec<u8>, chosen: Option<PathBuf>) {
        let s = &self.settings.snapshot;
        let wanted = s.format;
        let (format, path) = match chosen {
            Some(path) => (snapshot::FileFormat::of_path(&path).unwrap_or(wanted), path),
            None => {
                let stamp = s.timestamp_names.then(snapshot::local_stamp);
                (wanted, snapshot::free_path(&s.folder(), &s.base_name, stamp.as_deref(), wanted))
            }
        };
        self.snapshots.message_item = None;
        self.snapshots.message_profile = false;
        self.snapshots.saving = Some(save::Saving::start(save::Job {
            width: size.0,
            height: size.1,
            rgba,
            format,
            jpeg_quality: s.jpeg_quality,
            path,
        }));
        self.photo_shutter();
    }

    /// The title of the photo window's file dialog that is open, if one is:
    /// Save as or the photos' folder.
    fn photo_open_dialog(&self) -> Option<&'static str> {
        self.snapshots.dialog.is_some().then_some(self.snapshots.dialog_title)
    }

    /// A file dialog asked while another of the photo window's is open
    /// (#5871): one at a time, as Firestorm's pickers are modal, but the
    /// click is not dropped in silence. The dialogs run on their own thread
    /// with no parent, so the open one may sit behind the viewer: it comes
    /// back to the front (Windows), and the photo window says which one is
    /// open. True: a dialog is open, do not open another.
    pub(super) fn photo_dialog_busy(&mut self) -> bool {
        let Some(title) = self.photo_open_dialog() else {
            return false;
        };
        self.photo_dialog_refused(title);
        true
    }

    /// `title` being open, no other dialog opens: the open one comes to the
    /// front and the photo window says so until it closes.
    fn photo_dialog_refused(&mut self, title: &'static str) {
        let raised = raise_dialog(title);
        log::info!("photo: a file dialog is already open ({title}), raised: {raised}");
        let text = aurora_i18n::tr!("photo-dialog-already-open", dialog = title).to_owned();
        // (each kept once, however often the click is repeated)
        let refusal = (text.clone(), title);
        if !self.snapshots.refusals.contains(&refusal) {
            self.snapshots.refusals.push(refusal);
        }
        self.snapshots.say_refusal(text);
    }

    /// The refusals that are over go: a dialog's once that dialog is closed,
    /// even with another one opened since. The photo window's line changes
    /// only while it still says the refusal, so that a result or an error
    /// said since stays; the refusal that still holds is said in its place,
    /// or what they covered comes back. Called once the
    /// answers of the photo file dialog are read and before the interface: a dialog of the same title
    /// asked by the next click never keeps the refusal of the one that ended.
    fn photo_refusals_settle(&mut self) {
        if self.snapshots.refusals.is_empty() {
            return;
        }
        let open = self.photo_open_dialog();
        let (ended, kept) = refusals_ending(std::mem::take(&mut self.snapshots.refusals), open);
        for (text, _) in ended {
            let next = kept.last().map(|(text, _)| text.as_str());
            self.snapshots.unrefuse(&text, next);
        }
        self.snapshots.refusals = kept;
    }

    /// The photos' folder as the Disk rows show it, written again only when
    /// the setting changes.
    fn photo_folder_text(&mut self) {
        let set = &self.settings.snapshot.folder;
        if self.snapshots.folder_text.as_ref().is_none_or(|(was, _)| was != set) {
            let text = self.settings.snapshot.folder().display().to_string();
            self.snapshots.folder_text = Some((set.clone(), text));
        }
    }

    /// A photo is being taken, saved or uploaded.
    pub(super) fn photo_busy(&self) -> bool {
        let s = &self.snapshots;
        s.saving.is_some() || s.upload.is_some() || s.pipeline_wait.is_some() || s.job.as_ref().is_some_and(|j| !j.purpose.quiet())
    }

    /// A photo is being drawn in parts, waits between them included
    /// (`FrameParams::photo_job`).
    pub(super) fn photo_job_open(&self) -> Option<aurora_render::PhotoJob> {
        let job = self.snapshots.job.as_ref()?;
        let pixels = |t: &TilePass| u64::from(t.draw.width) * u64::from(t.draw.height);
        Some(aurora_render::PhotoJob {
            id: self.snapshots.jobs,
            // (its context too, from a first frame that only waits: the
            // photo keeps the pixels it began with)
            pixels: job.tiles.iter().map(pixels).max().unwrap_or(0).max(job.context.pixels()),
        })
    }

    /// Upload prices: the account's benefits (texture_upload_cost, by area
    /// for the large ones), the demo's, or the economy's single price.
    pub(super) fn photo_prices(&self) -> Prices {
        let prices = if self.demo {
            Prices {
                texture: Some(10),
                large_texture: Some(40),
                sound: Some(10),
                animation: Some(10),
            }
        } else {
            self.world.login.as_ref().map(|l| Prices::from_login(&l.raw)).unwrap_or_default()
        };
        prices.with_fallback(self.world.upload_cost)
    }

    /// What the window shows of a photo for the inventory.
    pub(super) fn photo_inventory_view(&self, window: (u32, u32)) -> InventoryView {
        let texture = inventory::texture_size(self.photo_size(window));
        InventoryView {
            texture,
            cost: self.photo_prices().cost(Kind::Snapshot, texture),
            connected: self.demo || self.world.login.is_some(),
        }
    }

    /// "Save to inventory" (LLPanelSnapshotInventory::onSend): the price
    /// confirmed first, refused when the balance cannot pay it
    /// (can_afford_transaction, ErrorPhotoCannotAfford).
    fn photo_to_inventory(&mut self, renderer: &Renderer) {
        if self.photo_busy() {
            return;
        }
        let view = self.photo_inventory_view(renderer.size());
        let Some(cost) = view.cost.filter(|_| view.connected) else {
            return;
        };
        if self.world.balance.is_some_and(|b| b < cost) {
            self.snapshots.short = Some(cost);
        } else if cost > 0 {
            self.snapshots.confirm = Some(cost);
        } else {
            self.photo_inventory_start(cost, renderer);
        }
    }

    /// The price confirmed: the held photo, or a new one.
    fn photo_inventory_start(&mut self, cost: i32, renderer: &Renderer) {
        if self.photo_busy() {
            return;
        }
        if let Some(held) = &self.snapshots.held {
            let (size, rgba) = ((held.width, held.height), held.rgba.clone());
            self.photo_encode(size, rgba, cost);
            return;
        }
        self.photo_job(Purpose::Inventory(cost), renderer);
    }

    /// Scale and encode the texture on a worker; the shutter sounds as the
    /// upload starts, like saveTexture's playSnapshotAnimAndSound.
    fn photo_encode(&mut self, size: (u32, u32), rgba: Vec<u8>, cost: i32) {
        let texture = inventory::texture_size(size);
        let (tx, rx) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            let t0 = Instant::now();
            let encoded = inventory::encode(size.0, size.1, &rgba, texture);
            if let Ok(data) = &encoded {
                log::info!(
                    "photo: texture {} x {} encoded in {} ms ({} KB)",
                    texture.0,
                    texture.1,
                    t0.elapsed().as_millis(),
                    data.len() >> 10
                );
            }
            let _ = tx.send(encoded);
        });
        self.snapshots.upload = Some(Upload::Encoding { rx, cost });
        self.photo_shutter();
    }

    /// The encoded texture: its upload to the Photo Album, named after the
    /// place (LLSnapshotLivePreview::saveTexture).
    fn photo_upload(&mut self, data: Vec<u8>, cost: i32) {
        let w = &self.world;
        let place = photo_place(w);
        // LLAgentUI::buildFullname: the legacy name
        let who = w
            .login
            .as_ref()
            .map(|l| format!("{} {}", l.first_name, l.last_name).trim().to_owned())
            .unwrap_or_else(|| w.own_name());
        let folder = crate::world::inventory::actions::system(&w.inventory, inventory::PHOTO_ALBUM).unwrap_or(w.inventory.root);
        let uploads = self.settings.imports.permissions();
        let request = Uuid::new_v4();
        let upload = upload::Request {
            kind: Kind::Snapshot,
            folder,
            name: inventory::item_name(&place),
            description: inventory::item_description(&who, &place),
            // PERM_ALL for the next owner; the group and everyone masks of
            // the uploads (LLFloaterPerms::getGroupPerms("Uploads"))
            permissions: upload::Permissions {
                next_owner: 0x7fff_ffff,
                ..uploads
            },
            expected_cost: cost,
            data,
        };
        log::info!("photo: upload of {} bytes to the Photo Album for L$ {cost}", upload.data.len());
        self.snapshots.upload = Some(Upload::Sent(request));
        self.send(NetCommand::UploadAsset { request, upload });
    }

    /// The upload this request belongs to is a photo's.
    pub(super) fn photo_owns_upload(&self, request: Uuid) -> bool {
        matches!(self.snapshots.upload, Some(Upload::Sent(r)) if r == request)
    }

    /// The server's answer to a photo's upload.
    pub(super) fn photo_uploaded(&mut self, result: Result<Receipt, upload::Error>) {
        self.snapshots.upload = None;
        match result {
            Ok(receipt) => {
                let item = receipt.item;
                log::info!("photo: saved to the inventory for L$ {}", receipt.cost);
                let id = item.id;
                self.world.inventory.add_items(vec![item]);
                // the inventory shows the new photo (upload_done_callback,
                // openInventoryPanelAndSetSelection)
                crate::ui::widgets::open_floater(&self.egui_ctx, "inventory", &mut self.panels.inventory);
                self.inventory_ui.show_original(&self.world.inventory, id);
                self.snapshots.say(aurora_i18n::tr!("photo-uploaded").to_owned(), false);
                self.snapshots.message_item = Some(id);
                self.snapshots.message_profile = false;
            }
            Err(e) => {
                log::warn!("photo: upload failed: {e}");
                let text = match e {
                    upload::Error::PriceChanged(Some(cost)) => aurora_i18n::tr!("photo-upload-price-changed", cost = cost).to_owned(),
                    upload::Error::Unknown | upload::Error::Uncertain(_) | upload::Error::Verification => {
                        aurora_i18n::tr!("photo-upload-unknown").to_owned()
                    }
                    upload::Error::Rejected | upload::Error::Refused(_) => aurora_i18n::tr!("photo-upload-refused").to_owned(),
                    other => aurora_i18n::tr!("photo-upload-failed", error = other.to_string()).to_owned(),
                };
                self.snapshots.say(text, true);
                self.snapshots.message_item = None;
            }
        }
    }

    /// The profile post's progress and outcome (reportImageUploadStatus).
    fn photo_profile_poll(&mut self) {
        let Some(Upload::Profile { rx, bytes }) = &mut self.snapshots.upload else {
            return;
        };
        let mut done = None;
        while let Ok(step) = rx.try_recv() {
            match step {
                ProfileStep::Encoded(n) => *bytes = Some(n),
                ProfileStep::Done(result) => done = Some(result),
            }
        }
        let Some(result) = done else {
            return;
        };
        let too_big = bytes.is_some_and(|n| n > profile::MAX_WEB_DATASIZE);
        self.snapshots.upload = None;
        let s = &mut self.snapshots;
        s.message_item = None;
        match result {
            Ok(()) => {
                log::info!("photo: posted to the profile feed");
                s.say(aurora_i18n::tr!("photo-profile-posted").to_owned(), false);
                s.message_profile = true;
            }
            Err(e) => {
                log::warn!("photo: not posted to the profile feed: {e}");
                // the web profile's session may be the cause: the next post
                // asks for a new one instead of failing the same way again
                *s.web_auth.lock() = None;
                // CannotUploadSnapshotWebTooBig when the PNG is over the limit
                let text = if too_big {
                    aurora_i18n::tr!("photo-profile-too-big")
                } else {
                    aurora_i18n::tr!("photo-profile-failed")
                };
                s.say(text.to_owned(), true);
                s.message_profile = false;
            }
        }
    }

    /// "Take the photo" to disk: the held one, or a new one.
    fn photo_take(&mut self, renderer: &Renderer, chosen: Option<PathBuf>) {
        if self.photo_busy() {
            return;
        }
        if let Some(held) = &self.snapshots.held {
            let (size, rgba) = ((held.width, held.height), held.rgba.clone());
            self.photo_save(size, rgba, chosen);
            return;
        }
        self.photo_job(Purpose::Save(chosen), renderer);
    }

    /// "Take a photo to disk" (Firestorm Ctrl+`): the settings of the photo
    /// window, without it.
    pub(super) fn photo_to_disk(&mut self) {
        let Some(gfx) = self.gfx.take() else {
            // (the frame's UI actions run while the frame is drawn)
            self.snapshots.to_disk = true;
            return;
        };
        self.snapshots.quiet = !self.panels.snapshot;
        self.photo_take(&gfx.renderer, None);
        self.gfx = Some(gfx);
    }

    /// Every frame: the saves, thumbnails, dialogs and preview to follow.
    pub(super) fn photo_update(&mut self, renderer: &mut Renderer) {
        // every opening (toolbar, menu, shortcut, Phototools…) draws a fresh
        // preview, as LLFloaterSnapshot::onOpen's updateSnapshot(true); the
        // preview's own guard (frozen) still holds it
        if just_opened(&mut self.snapshots.was_open, self.panels.snapshot) {
            self.snapshots.preview_wanted = true;
        }
        if std::mem::take(&mut self.snapshots.to_disk) {
            self.snapshots.quiet = !self.panels.snapshot;
            self.photo_take(renderer, None);
        }
        self.photo_demo(renderer);
        self.photo_light();
        // the photo's shadows and occlusion reach the renderer when they
        // change (the window opening and closing included), not every frame
        let drawn = (self.photo_shadow_quality(), self.photo_ambient_occlusion());
        if self.snapshots.quality_drawn != Some(drawn) {
            self.snapshots.quality_drawn = Some(drawn);
            renderer.apply_settings(self.photo_render_settings());
        }
        self.photo_free_camera();
        // (no time limit for the pipelines: without them the photo would not
        // have the shadows its window asks)
        if let Some(t) = self.snapshots.pipeline_wait
            && renderer.photo_ready()
        {
            log::info!("photo: its pipelines ready in {} ms", t.elapsed().as_millis());
            self.snapshots.pipeline_wait = None;
            self.photo_action(Action::Take, renderer);
        }
        // the texture encoded on its worker: its upload
        if let Some(Upload::Encoding { rx, cost }) = &self.snapshots.upload
            && let Ok(encoded) = rx.try_recv()
        {
            let cost = *cost;
            match encoded {
                Ok(data) => self.photo_upload(data, cost),
                Err(e) => {
                    log::warn!("photo: texture not encoded: {e}");
                    self.snapshots.upload = None;
                    self.snapshots
                        .say(aurora_i18n::tr!("photo-upload-failed", error = e.as_str()).to_owned(), true);
                }
            }
        }
        self.photo_profile_poll();
        self.photo_postcard_poll();
        let s = &mut self.snapshots;
        // the save on its worker
        if let Some(r) = s.saving.as_ref().and_then(|saving| saving.poll()) {
            s.saving = None;
            match r {
                Ok(saved) => {
                    let name = saved.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    log::info!(
                        "photo saved: {} ({} KB, written in {} ms)",
                        saved.path.display(),
                        saved.bytes >> 10,
                        saved.millis
                    );
                    s.say(aurora_i18n::tr!("photo-saved", name = name.as_str()).to_owned(), false);
                    let (w, h, px) = saved.thumb;
                    let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                    let tex = self.egui_ctx.load_texture("photo_thumb", image, egui::TextureOptions::LINEAR);
                    s.gallery.retain(|(p, _)| *p != saved.path);
                    s.gallery.insert(0, (saved.path.clone(), Some(tex)));
                    s.gallery.truncate(gallery::SHOWN);
                    if std::mem::take(&mut s.quiet) {
                        self.world.notifications.push(
                            crate::world::notifications::Kind::Info,
                            aurora_i18n::tr!("photo-saved-title"),
                            saved.path.display().to_string(),
                            crate::world::notifications::Data::None,
                        );
                    }
                    s.last_saved = Some(saved.path);
                }
                Err(e) => {
                    log::warn!("photo: not saved: {e}");
                    s.say(aurora_i18n::tr!("photo-failed", error = e.as_str()).to_owned(), true);
                }
            }
        }
        // the gallery, read when the window shows it and its folder changed
        let folder = self.settings.snapshot.folder();
        if self.panels.snapshot && s.gallery_folder.as_ref() != Some(&folder) {
            s.gallery_folder = Some(folder.clone());
            let files = gallery::recent(&folder, gallery::SHOWN);
            s.gallery = files.iter().map(|p| (p.clone(), None)).collect();
            let tx = s.thumbs.0.clone();
            std::thread::spawn(move || {
                for path in files {
                    let thumb = gallery::load_thumbnail(&path);
                    if tx.send((path, thumb)).is_err() {
                        break;
                    }
                }
            });
        }
        while let Ok((path, thumb)) = s.thumbs.1.try_recv() {
            if let (Some(slot), Some((w, h, px))) = (s.gallery.iter_mut().find(|(p, _)| *p == path), thumb) {
                let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                slot.1 = Some(self.egui_ctx.load_texture("photo_thumb", image, egui::TextureOptions::LINEAR));
            }
        }
        // the held photo, reduced for the screen
        if let Some(rx) = &s.held_view
            && let Ok((w, h, px)) = rx.try_recv()
        {
            s.held_view = None;
            if let Some(held) = &mut s.held {
                let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                held.texture = Some(self.egui_ctx.load_texture("photo_held", image, egui::TextureOptions::LINEAR));
            }
        }
        // a file dialog's answer: (Save as, the path). A thread that ended
        // without one (a panic) ends the dialog too, or every photo file
        // dialog would stay refused
        let answer = s.dialog.as_ref().map(|rx| rx.try_recv());
        if let Some(answer) = answer
            && !matches!(answer, Err(crossbeam_channel::TryRecvError::Empty))
        {
            s.dialog = None;
            if answer.is_err() {
                log::warn!("photo: the file dialog's thread ended without an answer");
            }
            if let Ok((save_as, Some(path))) = answer {
                if save_as {
                    if let Some(folder) = path.parent() {
                        self.settings.snapshot.folder = Some(folder.to_path_buf());
                    }
                    let path = if snapshot::FileFormat::of_path(&path).is_some() {
                        path
                    } else {
                        path.with_extension(self.settings.snapshot.format.extension())
                    };
                    self.settings.save();
                    self.photo_take(renderer, Some(path));
                } else {
                    self.settings.snapshot.folder = Some(path);
                    self.settings.save();
                }
            }
        }
        self.photo_refusals_settle();
        let in_world = self.in_world();
        let s = &mut self.snapshots;
        // the preview: asked, its photo changed, or the camera settled
        if !self.panels.snapshot || s.held.is_some() {
            return;
        }
        let window = renderer.size();
        let interface = self.settings.snapshot.interface && snapshot::same_proportions(self.photo_size(window), window);
        let key = (window, interface, self.settings.snapshot.huds);
        let s = &mut self.snapshots;
        if s.preview_for != Some(key) {
            s.preview_wanted = true;
        }
        let cam = &self.camera;
        let now = [
            cam.position.x,
            cam.position.y,
            cam.position.z,
            cam.target.x,
            cam.target.y,
            cam.target.z,
            cam.fov_y,
        ];
        if s.camera != Some(now) {
            s.camera = Some(now);
            s.camera_moved = Some(Instant::now());
        } else if self.settings.snapshot.auto_refresh && s.camera_moved.is_some_and(|t| t.elapsed() >= SETTLE) {
            s.camera_moved = None;
            s.preview_wanted = true;
        }
        if s.preview_wanted && s.job.is_none() && in_world {
            s.preview_wanted = false;
            s.preview_for = Some(key);
            self.photo_job(Purpose::Preview, renderer);
        }
    }

    /// What the photo window asked.
    pub(super) fn photo_action(&mut self, action: Action, renderer: &Renderer) {
        match action {
            Action::Refresh => self.snapshots.preview_wanted = true,
            Action::Take => {
                self.snapshots.quiet = false;
                // a photo waits for the pipelines its settings compile on a
                // worker (photo_update takes it then): the sun shadows or
                // the traced light the window's shadow quality turns on (the
                // scene shaders leave them out while they are off,
                // `ShaderPaths`)
                if !renderer.photo_ready() {
                    if self.snapshots.pipeline_wait.is_none() && !self.photo_busy() {
                        log::info!("photo: waiting for its pipelines");
                        self.snapshots.pipeline_wait = Some(Instant::now());
                    }
                    return;
                }
                match self.snapshots.ui.destination {
                    Destination::Disk => self.photo_take(renderer, None),
                    Destination::Inventory => self.photo_to_inventory(renderer),
                    Destination::Profile => self.photo_to_profile(renderer),
                    Destination::Email => self.photo_to_postcard(renderer),
                }
            }
            Action::Confirm(yes) => {
                if let Some(cost) = self.snapshots.confirm.take()
                    && yes
                {
                    self.photo_inventory_start(cost, renderer);
                }
            }
            Action::CloseAfford => self.snapshots.short = None,
            Action::PersonalLighting => {
                crate::ui::widgets::open_floater(&self.egui_ctx, "personal_lighting", &mut self.panels.personal_lighting)
            }
            Action::KeepLight => self.keep_photo_light(),
            Action::Controls => {
                if !self.panels.camera_controls && !self.panels.movement_controls {
                    self.panels.camera_controls = true;
                }
                crate::ui::widgets::expand_floater(&self.egui_ctx, crate::ui::controls::WINDOW);
                // opened by hand: it stays when the flight ends
                self.snapshots.free_opened_controls = false;
            }
            Action::ShowItem => {
                if let Some(id) = self.snapshots.message_item {
                    crate::ui::widgets::open_floater(&self.egui_ctx, "inventory", &mut self.panels.inventory);
                    self.inventory_ui.show_original(&self.world.inventory, id);
                }
            }
            // our profile, whose Feed tab shows the post
            Action::ShowProfile => {
                let me = self.world.agent_id;
                self.profile_ui.open(&mut self.world, me);
            }
            Action::SaveAs | Action::ChooseFolder => {
                if self.photo_dialog_busy() {
                    return;
                }
                let save_as = action == Action::SaveAs;
                self.snapshots.dialog_title = if save_as {
                    aurora_i18n::tr!("photo-save-dialog")
                } else {
                    aurora_i18n::tr!("photo-folder-dialog")
                };
                let s = &self.settings.snapshot;
                let folder = s.folder();
                let _ = std::fs::create_dir_all(&folder);
                let stamp = s.timestamp_names.then(snapshot::local_stamp);
                let name = snapshot::free_path(&folder, &s.base_name, stamp.as_deref(), s.format);
                let name = name.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let title = self.snapshots.dialog_title;
                let (tx, rx) = crossbeam_channel::bounded(1);
                std::thread::spawn(move || {
                    let dialog = rfd::FileDialog::new().set_directory(&folder).set_title(title);
                    let path = if save_as {
                        dialog
                            .set_file_name(name)
                            .add_filter(aurora_i18n::tr!("photo-images"), &["png", "jpg", "jpeg", "bmp"])
                            .save_file()
                    } else {
                        dialog.pick_folder()
                    };
                    let _ = tx.send((save_as, path));
                });
                self.snapshots.dialog = Some(rx);
            }
            Action::OpenFolder => {
                // the folder shown, its last photo selected only when it
                // is in it (a photo saved before the folder changed is not)
                let folder = self.settings.snapshot.folder();
                let last = self
                    .snapshots
                    .last_saved
                    .as_deref()
                    .filter(|f| f.parent() == Some(folder.as_path()));
                gallery::reveal(&folder, last);
            }
            Action::OpenPhoto(path) => gallery::open(&path),
            Action::Freeze(on) => {
                self.snapshots.held = None;
                self.snapshots.held_view = None;
                if on {
                    self.photo_job(Purpose::Hold, renderer);
                } else {
                    self.snapshots.preview_wanted = true;
                }
            }
            Action::Changed => {
                self.snapshots.preview_wanted = true;
                self.settings.save();
            }
            Action::Saved => self.settings.save(),
        }
    }

    /// What the photo is doing, for a progress line: the drawing, the save,
    /// the upload.
    fn photo_busy_line(&self) -> Option<(f32, String)> {
        let s = &self.snapshots;
        if s.pipeline_wait.is_some() {
            Some((0.0, aurora_i18n::tr!("photo-rendering").to_owned()))
        } else if let Some(saving) = &s.saving {
            Some((0.5 + 0.5 * saving.fraction(), aurora_i18n::tr!("photo-saving").to_owned()))
        } else if let Some(upload) = &s.upload {
            Some(match upload {
                Upload::Encoding { .. } => (0.6, aurora_i18n::tr!("photo-encoding").to_owned()),
                Upload::Sent(_) => (0.85, aurora_i18n::tr!("photo-uploading").to_owned()),
                Upload::Profile { bytes: None, .. } => (0.6, aurora_i18n::tr!("photo-profile-encoding").to_owned()),
                Upload::Profile { bytes: Some(_), .. } => (0.85, aurora_i18n::tr!("photo-profile-posting").to_owned()),
                Upload::Postcard { encoded: false, .. } => (0.6, aurora_i18n::tr!("photo-profile-encoding").to_owned()),
                Upload::Postcard { encoded: true, .. } => (0.85, aurora_i18n::tr!("photo-email-sending").to_owned()),
            })
        } else {
            s.job.as_ref().filter(|j| !j.purpose.quiet()).map(|j| {
                let f = 0.5 * j.next as f32 / j.tiles.len().max(1) as f32;
                let what = if j.tiles.len() > 1 {
                    aurora_i18n::tr!("photo-rendering-tiles", tile = j.next + 1, count = j.tiles.len()).to_owned()
                } else {
                    aurora_i18n::tr!("photo-rendering").to_owned()
                };
                (f, what)
            })
        }
    }

    /// The photo window, the full-frame view or the held photo, in the
    /// interface of the world.
    pub(super) fn photo_ui(&mut self, ctx: &egui::Context, p: &crate::theme::Palette, renderer: &Renderer) {
        // a photo with the interface does not show the photo window
        if self.snapshots.capturing.is_some_and(|c| c.interface) {
            return;
        }
        let window = renderer.size();
        let photo = self.photo_size(window);
        let mut actions = self.snapshots.ui.dialogs(ctx, p, self.snapshots.confirm, self.snapshots.short);
        if self.snapshots.ui.full_frame && self.panels.snapshot {
            actions.extend(self.snapshots.ui.full_frame(
                ctx,
                p,
                &mut self.settings.snapshot,
                &mut self.settings.camera.fov,
                crate::camera::DEFAULT_FOV,
                photo,
            ));
        } else if self.panels.snapshot {
            let inventory = (self.snapshots.ui.destination == Destination::Inventory).then(|| self.photo_inventory_view(window));
            let profile = (self.snapshots.ui.destination == Destination::Profile).then(|| self.photo_profile_view(window));
            let email = (self.snapshots.ui.destination == Destination::Email).then(|| self.photo_email_view(window));
            // (lent to the Light section while the window draws)
            self.photo_env_lists(ctx);
            let mut state = std::mem::take(&mut self.snapshots.ui);
            let tiles = self.photo_tiles(renderer, photo).len();
            self.photo_folder_text();
            let busy = self.photo_busy_line();
            let s = &self.snapshots;
            let held = s.held.as_ref().and_then(|h| h.texture.as_ref());
            let view = crate::ui::snapshot::View {
                window,
                photo,
                tiles,
                preview: held.or(s.preview.as_ref()),
                preview_is_photo: held.is_some(),
                busy,
                message: s.message.as_ref(),
                message_seq: s.message_seq,
                last_saved: s.last_saved.as_deref(),
                gallery: &s.gallery,
                folder: s.folder_text.as_ref().map_or("", |(_, text)| text),
                inventory,
                item_saved: s.message_item.is_some(),
                notice: message_is_notice(s.message.as_ref(), s.notice.as_ref()),
                refusal: s.refusal_said(),
                profile,
                profile_posted: s.message_profile,
                email,
                exposure: self.settings.exposure,
                shadow_quality: self.settings.shadow_quality,
                ambient_occlusion: self.settings.ssao,
                hdr: self.settings.hdr_emissive,
                shadows: self.photo_shadow_view(),
                env: env_view(&self.env_ui, &self.world.eep),
                back_key: self.settings.keybinds.get(crate::keybinds::Action::ResetCamera)[0].clone(),
                free_refused: self.world.rlva.camera_view_held(),
            };
            let mut open = self.panels.snapshot;
            actions.extend(state.show(
                ctx,
                p,
                &mut open,
                &mut self.settings.snapshot,
                &mut self.settings.camera.fov,
                crate::camera::DEFAULT_FOV,
                &view,
            ));
            self.snapshots.ui = state;
            self.panels.snapshot = open;
        }
        for a in actions {
            self.photo_action(a, renderer);
        }
        if !self.panels.snapshot {
            self.snapshots.ui.full_frame = false;
            if self.snapshots.held.take().is_some() {
                self.snapshots.ui.freeze = false;
            }
        }
    }

    /// The held photo over the world (drawn first, under the windows).
    pub(super) fn photo_held(&self, ctx: &egui::Context, p: &crate::theme::Palette) -> bool {
        match self.snapshots.held.as_ref().and_then(|h| h.texture.as_ref()) {
            Some(t) if self.panels.snapshot => {
                crate::ui::snapshot::frozen(ctx, p, t);
                true
            }
            _ => false,
        }
    }

    /// The full-frame view hides the rest of the interface.
    pub(super) fn photo_full_frame(&self) -> bool {
        self.panels.snapshot && self.snapshots.ui.full_frame
    }

    /// Ctrl+Shift+S (Action::PhotoWindow) and the menu's Photo. Port of the
    /// "Take Snapshot" menu item, `Floater.Show` "snapshot" (menu_viewer.xml),
    /// and of LLFloaterSnapshot::onOpen (indra/newview/llfloatersnapshot.cpp):
    /// opens the photo window, or brings an open one forward with a fresh
    /// preview, and never closes it (#4625). The toolbar button stays a
    /// toggle ([`Self::photo_window_toggle`]).
    pub(super) fn photo_window_shortcut(&mut self) {
        let id = crate::ui::snapshot::WINDOW;
        if self.panels.snapshot {
            crate::ui::widgets::bring_floater_front(&self.egui_ctx, id);
        } else {
            crate::ui::widgets::open_floater(&self.egui_ctx, id, &mut self.panels.snapshot);
        }
        self.snapshots.preview_wanted = true;
    }

    /// The toolbar's Photo button (the snapshot command, `Floater.Toggle`,
    /// commands.xml), a minimized window expanded.
    pub(super) fn photo_window_toggle(&mut self) {
        crate::ui::widgets::toggle_floater(&self.egui_ctx, crate::ui::snapshot::WINDOW, &mut self.panels.snapshot);
    }

    /// Escape leaves the full-frame view, then brings the free camera back,
    /// instead of resetting the camera. With the photo window closed it is
    /// the normal camera reset: spending that key to park a leftover free
    /// camera glided back to the last shot and the reset never ran (#5098).
    pub(super) fn photo_escape(&mut self) -> bool {
        if self.photo_full_frame() {
            if !self.build.selection.is_empty() {
                self.build.deselect_all(&self.world);
                self.flush_build();
                return true;
            }
            self.snapshots.ui.full_frame = false;
            return true;
        }
        if self.camera.free().is_some() {
            if !self.panels.snapshot {
                return false;
            }
            self.snapshots.ui.free.on = false;
            self.photo_free_camera();
            return true;
        }
        false
    }

    /// The free camera follows the window's switch while the window is
    /// open: it leaves the avatar where it is and the Controls window opens
    /// to drive it; the switch off, the window closed or Escape bring it
    /// back. Mouselook and a teleport end it too (`Camera::free`), which
    /// turns the switch off.
    pub(super) fn photo_free_camera(&mut self) {
        let flying = self.camera.free().is_some();
        if self.snapshots.free_flying && !flying {
            log::info!("free camera: ended by the camera (mouselook or teleport)");
            self.photo_free_finish();
            return;
        }
        if !self.panels.snapshot {
            // the next opening of the window starts on the avatar
            self.snapshots.ui.free.on = false;
        }
        // RLVa holds the view: the free camera ends and does not start
        // (`Rlva::camera_view_held`)
        if self.world.rlva.camera_view_held() {
            self.snapshots.ui.free.on = false;
        }
        let want = self.panels.snapshot && self.snapshots.ui.free.on && self.in_world();
        if want && !flying {
            let mouselook = self.camera.mouselook();
            self.camera.start_free(&mut self.world.agent, &self.settings.camera);
            if mouselook {
                self.set_mouselook_grab(false);
            }
            // the Controls window drives it, on its camera tab
            self.snapshots.free_opened_controls = !self.panels.camera_controls && !self.panels.movement_controls;
            self.panels.camera_controls = true;
            self.panels.movement_controls = false;
            self.snapshots.free_flying = true;
            log::info!("free camera: on at {:.1?}", self.camera.position);
        } else if !want && flying {
            self.camera.end_free(&self.settings.camera);
            log::info!("free camera: back to the avatar");
            self.photo_free_finish();
        }
    }

    /// After a flight: the switch off for the next one, the Controls window
    /// closed again if the flight opened it.
    fn photo_free_finish(&mut self) {
        self.snapshots.free_flying = false;
        self.snapshots.ui.free.on = false;
        if std::mem::take(&mut self.snapshots.free_opened_controls) {
            self.panels.camera_controls = false;
            self.panels.movement_controls = false;
        }
    }

    /// The free camera this frame: the movement keys, the Controls window's
    /// buttons (`i`, held like the keys) and its joysticks move it; Shift
    /// faster, Ctrl slower; with
    /// collisions it stops short of the objects and the ground and slides
    /// along them.
    pub(super) fn photo_free_move(&mut self, i: &crate::agent::MoveInput, dt: f32) {
        use crate::camera::free::{self, FreeMove};
        let Some(mut cam) = self.camera.free().copied() else {
            return;
        };
        let (stick, look) = self.controls_free;
        let axis = |pos: bool, neg: bool| f32::from(u8::from(pos)) - f32::from(u8::from(neg));
        let m = FreeMove {
            forward: axis(i.forward, i.back) + stick.y,
            // the turn keys slide: the free camera turns with the mouse
            left: axis(i.turn_left || i.strafe_left, i.turn_right || i.strafe_right) - stick.x,
            up: axis(i.up, i.down),
            fast: self.shift,
            slow: self.ctrl,
        };
        cam.turn(-look.x * free::LOOK_RATE * dt, look.y * free::LOOK_RATE * dt);
        let flight = self.snapshots.ui.free;
        if !m.is_still() {
            let delta = cam.step(m, flight.speed, dt);
            cam.position += if flight.no_collisions {
                delta
            } else {
                self.photo_free_collide(cam.position, delta)
            };
        }
        if let Some(f) = self.camera.free_mut() {
            *f = cam;
        }
    }

    /// `delta` from `from`, stopped short of the objects (their real
    /// triangles, the ones a click finds, phantom ones included) and of the
    /// ground.
    fn photo_free_collide(&self, from: glam::Vec3, delta: glam::Vec3) -> glam::Vec3 {
        use crate::camera::free::{CLEARANCE, collide};
        let (world, scene) = (&self.world, &self.scene);
        let moved = collide(from, delta, |at, dir, length| {
            let hit = scene.photo_probe(world, (at, dir), length);
            let mut room = hit.map_or(length, |p| (p - at).dot(dir).clamp(0.0, length));
            if dir.z < 0.0
                && let Some(land) = world.ground_height(at)
            {
                room = room.min(((at.z - land) / -dir.z).max(0.0));
            }
            room
        });
        // a slope under a level move
        let mut to = from + moved;
        if let Some(land) = world.ground_height(to) {
            to.z = to.z.max(land + CLEARANCE);
        }
        to - from
    }

    /// The photo's quick light (`snapshot::light`) while the window is open;
    /// the user's own as soon as it closes.
    fn photo_light(&mut self) {
        if !self.panels.snapshot {
            self.snapshots.ui.light = self.snapshots.ui.light.closed();
            // (the user's own fades back in)
            self.world.eep.close_photo();
        }
        let light = &mut self.snapshots.ui.light;
        // a change made elsewhere, a camera preset or "Keep this light"
        // took over part of the photo's environment
        if self.world.eep.take_photo_changed() && self.panels.snapshot {
            light.env = self.world.eep.photo_choice();
        }
        self.world.eep.set_photo(light.env);
        self.scene.attached_lights = light.attached_lights;
    }

    /// "Keep this light" (the photo window's button and Phototools'
    /// banner): the photo's environment becomes the user's own, and only it
    /// (`EnvSelector::keep_photo`).
    pub(super) fn keep_photo_light(&mut self) {
        if self.world.eep.keep_photo() {
            self.snapshots.ui.light.env = Default::default();
        }
    }

    /// The lists of the Light section load like the environment window's.
    fn photo_env_lists(&mut self, ctx: &egui::Context) {
        if !self.env_scan {
            self.env_scan = true;
            self.env_ui.scan_left = usize::MAX;
        }
        self.env_ui.refresh(ctx, &self.world.inventory);
    }

    /// The shadow quality the world is drawn with (`snapshot::light`).
    pub(super) fn photo_shadow_quality(&self) -> u8 {
        snapshot::light::drawn_levels(&self.settings, &self.snapshots.ui.light, self.panels.snapshot).0
    }

    /// The ambient occlusion the world is drawn with (`snapshot::light`).
    pub(super) fn photo_ambient_occlusion(&self) -> u8 {
        snapshot::light::drawn_levels(&self.settings, &self.snapshots.ui.light, self.panels.snapshot).1
    }

    /// The render settings with the photo's levels (`snapshot::light::render_settings`).
    pub(super) fn photo_render_settings(&self) -> aurora_render::RenderSettings {
        snapshot::light::render_settings(&self.settings, &self.snapshots.ui.light, self.panels.snapshot)
    }

    /// The exposure the frame is drawn with: the photo's, else Preferences'.
    pub(super) fn photo_exposure(&self) -> f32 {
        self.snapshots.ui.light.exposure.unwrap_or(self.settings.exposure)
    }

    /// The sun's shadows the frame is drawn with (softness, intensity): the
    /// photo's while its window is open, else Preferences'.
    pub(super) fn photo_shadows(&self) -> (f32, f32) {
        snapshot::light::drawn_shadows(&self.settings, &self.snapshots.ui.light, self.panels.snapshot)
    }

    /// Preferences' shadow values and the soft shadows' state, for the
    /// Light section's rows.
    fn photo_shadow_view(&self) -> crate::ui::snapshot::ShadowView {
        crate::ui::snapshot::ShadowView {
            softness: self.settings.shadow_softness,
            intensity: self.settings.shadow_intensity,
            soft: self.settings.soft_shadows,
        }
    }

    /// The clouds are held still: a switch of the session (never saved)
    /// shared by the photo window and Phototools, kept when the photo
    /// window closes (`PhotoLight::closed`).
    pub(super) fn photo_clouds_paused(&self) -> bool {
        self.snapshots.ui.light.clouds_paused
    }

    /// AURORA_DEMO_SNAPSHOT=open | full[-<W>x<H> proportions, e.g. full-4x5, open-1x1] |
    /// save:<W>x<H>[:png|jpg|bmp][:<folder>] | inventory… | profile[-fail] |
    /// dof | full-dof | prefs-dof | light |
    /// windlight[-keep] | open-frozen
    /// (AURORA_DEMO_SNAPSHOT_FRAME, 700 by default): the window at frame
    /// 600, the photo saved, sent or posted at that frame.
    fn photo_demo(&mut self, renderer: &Renderer) {
        if !self.demo {
            return;
        }
        if self.snapshots.demo.is_none() {
            let Ok(mode) = std::env::var("AURORA_DEMO_SNAPSHOT") else {
                return;
            };
            let frame = std::env::var("AURORA_DEMO_SNAPSHOT_FRAME")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(700);
            let mut parts = mode.split(':');
            let kind = parts.next().unwrap_or("open");
            let save = kind.starts_with("save").then(|| {
                let size = parts
                    .next()
                    .and_then(|s| s.split_once('x'))
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .unwrap_or((3840, 2160));
                let format = match parts.next() {
                    Some("jpg" | "jpeg") => snapshot::FileFormat::Jpeg,
                    Some("bmp") => snapshot::FileFormat::Bmp,
                    _ => snapshot::FileFormat::Png,
                };
                // a folder may hold a drive letter: the rest of the value
                let rest: Vec<&str> = parts.collect();
                let folder = (!rest.is_empty()).then(|| PathBuf::from(rest.join(":")));
                (size, format, folder)
            });
            // open-4x5, full-4x5: with those proportions
            let aspect = snapshot::Aspect::ALL
                .into_iter()
                .find(|x| x.short().is_some_and(|s| kind.split('-').any(|word| s.replace(':', "x") == word)));
            // inventory[:<side>|window], inventory-ask (the price left on
            // screen), inventory-poor (a balance below it)
            let inventory = kind.starts_with("inventory").then(|| {
                let side = std::env::var("AURORA_DEMO_SNAPSHOT").ok().and_then(|m| {
                    let v = m.split(':').nth(1)?.to_owned();
                    inventory::TextureSize::ALL
                        .into_iter()
                        .find(|t| t.side().map_or(v == "window", |s| s.to_string() == v))
                });
                DemoInventory {
                    size: side.unwrap_or(inventory::TextureSize::S512),
                    confirm: kind == "inventory",
                    poor: kind == "inventory-poor",
                }
            });
            let words: Vec<&str> = kind.split('-').collect();
            self.snapshots.demo = Some(DemoPhoto {
                frame,
                every: std::env::var("AURORA_DEMO_SNAPSHOT_EVERY")
                    .ok()
                    .and_then(|v| v.trim().parse().ok())
                    .filter(|every| *every > 0),
                save,
                full_frame: kind.starts_with("full"),
                aspect,
                inventory,
                profile: kind.starts_with("profile"),
                postcard: kind.starts_with("postcard"),
                dof: kind.ends_with("dof") && kind != "prefs-dof",
                prefs_dof: kind == "prefs-dof",
                light: kind == "light",
                windlight: kind.starts_with("windlight").then(|| kind == "windlight-keep"),
                frozen: words.contains(&"frozen"),
            });
        }
        let Some(demo) = self.snapshots.demo.as_ref() else {
            return;
        };
        if self.frame_count == 600 {
            self.panels.snapshot = true;
            self.panels.chat = false;
            self.panels.people = false;
            self.panels.perf = false;
            self.snapshots.ui.full_frame = demo.full_frame;
            if let Some(a) = demo.aspect {
                self.settings.snapshot.aspect = a;
            }
            if let Some(inv) = &demo.inventory {
                self.snapshots.ui.destination = Destination::Inventory;
                self.settings.snapshot.inventory_size = inv.size;
                if inv.poor {
                    self.world.balance = Some(5);
                }
            }
            if demo.light {
                let mut light = snapshot::light::PhotoLight {
                    exposure: Some(1.6),
                    clouds_paused: true,
                    attached_lights: false,
                    ..Default::default()
                };
                light.env.set_time(Some(3));
                self.snapshots.ui.light = light;
            }
            if demo.windlight.is_some() {
                let (sky, water) = crate::demo::env::photo_picks();
                let env = &mut self.snapshots.ui.light.env;
                env.pick(crate::world::env_select::SettingsKind::Sky, Some(sky));
                env.pick(crate::world::env_select::SettingsKind::Water, Some(water));
                env.sun = Some(crate::ui::environment::rotation_from(80.0, 12.0));
            }
            if demo.dof {
                self.settings.snapshot.dof = crate::dof::PhotoDof {
                    enabled: true,
                    f_number: 1.4,
                    focus: crate::dof::PhotoFocus::Manual,
                    distance: 3.3,
                };
            }
            if demo.prefs_dof {
                // a strong lens (its defaults, f/9 at 50 mm, hardly blur a
                // wide view), the window's own at All sharp: the view must
                // stay sharp
                self.settings.dof.enabled = true;
                self.settings.dof.f_number = 1.0;
                self.settings.dof.focal_length = 100.0;
                self.settings.snapshot.dof.enabled = false;
            }
            if demo.profile {
                self.snapshots.ui.destination = Destination::Profile;
                self.snapshots.ui.caption = aurora_i18n::tr!("demo-photo-caption").to_owned();
            }
            if demo.postcard {
                self.snapshots.ui.destination = Destination::Email;
                self.snapshots.ui.postcard.to = "friend@example.com".into();
                self.snapshots.ui.postcard.message = aurora_i18n::tr!("demo-photo-caption").to_owned();
            }
            self.snapshots.ui.freeze_world = demo.frozen;
        }
        if demo.windlight == Some(true) {
            if self.frame_count == 900 {
                log::info!("demo photo: the photo's light kept");
                self.photo_action(Action::KeepLight, renderer);
            }
            if self.frame_count == 960 {
                self.panels.snapshot = false;
            }
            return;
        }
        if demo.profile {
            if self.frame_count == demo.frame {
                self.snapshots.quiet = false;
                self.photo_to_profile(renderer);
            }
            return;
        }
        if demo.postcard {
            if self.frame_count == demo.frame {
                self.snapshots.quiet = false;
                self.photo_to_postcard(renderer);
            }
            return;
        }
        if let Some(inv) = &demo.inventory {
            let (frame, confirm) = (demo.frame, inv.confirm);
            if self.frame_count == frame {
                self.snapshots.quiet = false;
                self.photo_to_inventory(renderer);
            }
            if confirm && self.frame_count == frame + 60 {
                self.photo_action(Action::Confirm(true), renderer);
            }
            return;
        }
        let again = demo
            .every
            .is_some_and(|every| self.frame_count > demo.frame && (self.frame_count - demo.frame).is_multiple_of(every));
        if (self.frame_count == demo.frame || again)
            && let Some((size, format, folder)) = demo.save.clone()
        {
            let s = &mut self.settings.snapshot;
            s.resolution = snapshot::Resolution::Custom;
            s.keep_ratio = false;
            s.custom = [size.0, size.1];
            s.format = format;
            if let Some(folder) = folder {
                s.folder = Some(folder);
            }
            self.snapshots.ui.destination = Destination::Disk;
            self.photo_action(Action::Take, renderer);
        }
    }
}

/// LLAgentUI::buildLocationString(LOCATION_FORMAT_FULL), the place a photo
/// is named after (LLSnapshotLivePreview::saveTexture): under RLVa
/// `@showloc` "(Hidden parcel), (Hidden region) - Maturity", no position
/// (the restriction turns FULL into LOCATION_FORMAT_NO_COORDS,
/// indra/newview/llagentui.cpp).
pub(crate) fn photo_place(w: &crate::world::World) -> String {
    let maturity = w
        .main()
        .and_then(|r| r.info.as_ref())
        .map(|i| crate::ui::bars::maturity_name(i.sim_access))
        .unwrap_or("");
    if w.rlva.has("showloc") {
        let mut s = format!(
            "{}, {}",
            aurora_i18n::tr!("rlva-hidden-parcel"),
            aurora_i18n::tr!("rlva-hidden-region")
        );
        if !maturity.is_empty() {
            s.push_str(" - ");
            s.push_str(maturity);
        }
        return s;
    }
    inventory::location(&w.parcel_name, &w.region_name(), w.agent.position, maturity)
}

/// The Light section's view of the environment beneath the photo's.
pub(super) fn env_view<'a>(
    env_ui: &'a crate::ui::environment::EnvironmentUi,
    eep: &crate::world::eep_env::EnvSelector,
) -> crate::ui::snapshot::EnvView<'a> {
    // (the sky's own sun: the photo's turned one would be its own reset)
    let sun = eep.unturned_sun().unwrap_or(crate::world::eep::SkyFrame::default().sun_rotation);
    crate::ui::snapshot::EnvView {
        catalog: env_ui.catalog(),
        own: eep.local_view(),
        sun: crate::ui::environment::azimuth_elevation(sun),
        locked: eep.rlva_locked,
        loading: eep.photo_loading(),
    }
}

/// Whether "Freeze the world" stays on this frame: only while the Photo
/// window is open in-world, and never through a teleport.
/// LLAgent::setTeleportState (indra/newview/llagent.cpp, originally LGPL
/// 2.1) hides the snapshot floater when a teleport starts or moves on while
/// FreezeTime is on, and hiding it sets FreezeTime off
/// (LLFloaterSnapshotBase::onClose, indra/newview/llfloatersnapshot.cpp,
/// originally LGPL 2.1): Firestorm never arrives frozen. Here the switch
/// alone goes off and the windows stay open; our frozen avatar would
/// otherwise stay held where it left.
fn freeze_world_kept(window_open: bool, in_world: bool, teleport: bool) -> bool {
    window_open && in_world && !teleport
}

/// `open` rose since the last frame; `was` follows it.
fn just_opened(was: &mut bool, open: bool) -> bool {
    let opened = open && !*was;
    *was = open;
    opened
}

/// Brings this process's open file dialog with that title to the front
/// (`photo_dialog_busy`): the common item dialog rfd opens is a top-level
/// "#32770" window with no owner. True when Windows brought it there.
#[cfg(windows)]
fn raise_dialog(title: &str) -> bool {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    let class: Vec<u16> = "#32770".encode_utf16().chain(Some(0)).collect();
    let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
    // SAFETY: reads the id of the calling process.
    let me = unsafe { GetCurrentProcessId() };
    let mut after = std::ptr::null_mut();
    loop {
        // SAFETY: a search of the top-level windows with two NUL-terminated
        // UTF-16 strings that outlive the call.
        let hwnd = unsafe { FindWindowExW(std::ptr::null_mut(), after, class.as_ptr(), title.as_ptr()) };
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0;
        // SAFETY: a read-only query on a window handle just returned, with a
        // valid out pointer.
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == me {
            // SAFETY: window manager calls on this process's own dialog; the
            // viewer is in front (the click that asked for it), so Windows
            // lets it hand the foreground over.
            return unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd) != 0
            };
        }
        after = hwnd;
    }
}

/// Elsewhere the dialog is left where it is: the window that asked says
/// it is open.
#[cfg(not(windows))]
fn raise_dialog(_title: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_message_said_again_is_a_new_one() {
        // (a long error scrolls from its top each time it is said)
        let mut s = Snapshots::default();
        s.say("no folder".to_owned(), true);
        let first = s.message_seq;
        s.say("no folder".to_owned(), true);
        assert_ne!(s.message_seq, first);
        assert_eq!(s.message, Some(("no folder".to_owned(), true)));
    }

    /// A real new photo drops the previous outcome's line, so a stale failure
    /// is not shown as if it were the new photo's (#6530). A quiet preview
    /// leaves the current line alone.
    #[test]
    fn only_a_real_new_photo_drops_the_previous_outcome() {
        let mut s = Snapshots::default();
        s.say("Could not draw the photo.".to_owned(), true);
        assert!(s.message.is_some());
        s.clear_message_for_photo(&Purpose::Preview);
        assert!(s.message.is_some(), "an automatic preview must not erase a failure");
        s.clear_message_for_photo(&Purpose::Save(None));
        assert_eq!(s.message, None);
        // a refusal goes too, with what it covered
        s.say("Photo saved".to_owned(), false);
        s.say_refusal("A file window is already open".to_owned());
        s.clear_message_for_photo(&Purpose::Save(None));
        assert!(s.message.is_none() && !s.refusal_said());
    }

    #[test]
    fn failure_reasons_stay_with_their_request() {
        let outfit = Purpose::Outfit(Uuid::from_u128(1));
        let mut s = Snapshots::default();
        s.draw_failures.set(outfit.clone(), DrawFailure::Memory);
        assert_eq!(s.failure_message(&outfit), DrawFailure::Memory.message());
        assert_eq!(
            s.failure_message(&Purpose::Outfit(Uuid::from_u128(2))),
            DrawFailure::NoPicture.message()
        );
        for i in 0..Failures::KEPT as u128 {
            s.draw_failures.set(Purpose::Outfit(Uuid::from_u128(10 + i)), DrawFailure::Late);
        }
        assert_eq!(s.draw_failures.of(&outfit), None, "only the last few are kept");
        for i in 0..=Failures::KEPT as u128 {
            s.draw_failures.set(Purpose::Outfit(Uuid::from_u128(20 + i)), DrawFailure::Late);
        }
        assert_eq!(s.draw_failures.of(&Purpose::Outfit(Uuid::from_u128(20))), None);
        assert_eq!(
            s.draw_failures.of(&Purpose::Outfit(Uuid::from_u128(20 + Failures::KEPT as u128))),
            Some(DrawFailure::Late)
        );
    }

    /// A refusal said after an upload offers no Show in inventory of that
    /// upload, and gives the result back with its action once it ends; a
    /// line said since stays.
    #[test]
    fn a_refusal_goes_with_its_dialog_but_a_later_line_stays() {
        let refusal = "A file window is already open".to_owned();
        let posted = Some(("Posted to the profile feed".to_owned(), false));
        let notice = |s: &Snapshots| message_is_notice(s.message.as_ref(), s.notice.as_ref());
        // nothing said before: the line is empty again
        let mut s = Snapshots::default();
        s.say_refusal(refusal.clone());
        s.unrefuse(&refusal, None);
        assert_eq!(s.message, None);
        // a post's result, covered twice (two clicks, then the tables read)
        s.say("Posted to the profile feed".to_owned(), false);
        s.message_profile = true;
        s.say_refusal(refusal.clone());
        s.say_refusal(refusal.clone());
        s.say_refusal("Save as is open".to_owned());
        assert!(notice(&s), "no View under a refusal");
        assert!(s.refusal_said());
        s.unrefuse(&refusal, None);
        assert!(notice(&s), "the line says the other refusal");
        s.unrefuse("Save as is open", None);
        assert_eq!(s.message, posted, "the result is back");
        assert!(!s.refusal_said(), "and is no refusal");
        assert!(s.message_profile && !notice(&s), "with its View");
        // a line said since stays, and what was covered is forgotten
        s.say_refusal(refusal.clone());
        s.say("Photo saved".to_owned(), false);
        s.unrefuse(&refusal, None);
        assert_eq!(s.message, Some(("Photo saved".to_owned(), false)));
        assert!(s.covered.is_none());
        // the one said last ending first: the other still holds, and what
        // they covered comes back after it
        s.say_refusal("Save as is open".to_owned());
        s.say_refusal(refusal.clone());
        s.unrefuse(&refusal, Some("Save as is open"));
        assert_eq!(s.message, Some(("Save as is open".to_owned(), false)));
        assert!(notice(&s));
        s.unrefuse("Save as is open", None);
        assert_eq!(s.message, Some(("Photo saved".to_owned(), false)));
        // a new photo's empty line forgets it too
        s.say_refusal(refusal.clone());
        s.empty_line();
        s.say_refusal(refusal.clone());
        s.unrefuse(&refusal, None);
        assert_eq!(s.message, None);
    }

    /// A refusal ends with the dialog it names, even with another opened
    /// since; the other dialog's own refusal waits for it.
    #[test]
    fn a_dialog_refusal_ends_with_the_dialog_it_names() {
        let save_as = ("Save as is open".to_owned(), "Save as");
        let folder = ("The folder is open".to_owned(), "Folder");
        let both = || vec![save_as.clone(), folder.clone()];
        assert_eq!(
            refusals_ending(both(), Some("Save as")),
            (vec![folder.clone()], vec![save_as.clone()])
        );
        assert_eq!(refusals_ending(both(), None), (both(), Vec::new()));
    }

    #[test]
    fn a_notice_offers_no_earlier_result_action() {
        let refused = ("A file dialog is already open".to_owned(), false);
        let uploaded = ("Saved to the inventory".to_owned(), false);
        let notice = Some(refused.0.clone());
        assert!(message_is_notice(Some(&refused), notice.as_ref()));
        assert!(!message_is_notice(Some(&uploaded), notice.as_ref()));
        assert!(!message_is_notice(Some(&uploaded), None));
        assert!(!message_is_notice(None, notice.as_ref()));
    }

    /// "Freeze the world" holds only while the Photo window is open
    /// in-world, and a teleport switches it off (LLAgent::
    /// setTeleportState hides the snapshot floater while FreezeTime is on).
    #[test]
    fn a_teleport_switches_the_frozen_world_off() {
        assert!(freeze_world_kept(true, true, false));
        assert!(!freeze_world_kept(true, true, true), "teleport");
        assert!(!freeze_world_kept(false, true, false), "windows closed");
        assert!(!freeze_world_kept(true, false, false), "not in-world");
    }

    /// Only the frame the window opens asks a preview (#4625: the toolbar's
    /// opening refreshes it too).
    #[test]
    fn photo_window_opening_is_seen_once() {
        let mut was = false;
        assert!(!just_opened(&mut was, false));
        assert!(just_opened(&mut was, true));
        assert!(!just_opened(&mut was, true), "still open");
        assert!(!just_opened(&mut was, false));
        assert!(just_opened(&mut was, true), "opened again");
    }
}
