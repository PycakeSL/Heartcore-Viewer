// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloaterhoverheight.cpp, newview/llfloaterhoverheight.h,
//   newview/llvoavatarself.cpp, newview/llvoavatarself.h
//     Copyright (C) 2010-2014, Linden Research, Inc.
//     originally LGPL 2.1 only
//   [Second Life viewer] newview/llvoavatarself.cpp
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! LLFloaterHoverHeight / LLVOAvatarSelf::setHoverOffset (Firestorm,
//! originally LGPL 2.1): preview locally, persist and send on final commit.
use aurora_net::{NetCommand, RegionHandle};
use crossbeam_channel::{self as mpsc, Receiver, Sender};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;

pub const MIN: f32 = -3.0;
pub const MAX: f32 = 3.0;
pub const FILE: &str = "hover_height.json";
static REQUEST: AtomicU64 = AtomicU64::new(1);

pub fn bounded(value: f32) -> Option<f32> {
    value.is_finite().then(|| value.clamp(MIN, MAX))
}

/// Firestorm's +/- buttons: 1 cm, Alt 10 cm, Ctrl/Shift 1 mm.
pub fn step(alt: bool, fine: bool) -> f32 {
    if alt {
        0.1
    } else if fine {
        0.001
    } else {
        0.01
    }
}

/// The per-account file. Older files hold the height alone, as a number.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    standing: f32,
}

impl Saved {
    fn parse(bytes: &[u8]) -> Option<Saved> {
        let standing = match serde_json::from_slice::<Saved>(bytes) {
            Ok(saved) => saved.standing,
            Err(_) => serde_json::from_slice::<f32>(bytes).ok()?,
        };
        Some(Saved {
            standing: bounded(standing).unwrap_or(0.0),
        })
    }
}

struct Storage {
    loaded: Receiver<Saved>,
    writer: Option<Sender<Saved>>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Storage {
    fn drop(&mut self) {
        self.writer.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[derive(Default)]
pub struct HoverHeight {
    /// What the sliders show and our avatar is drawn with.
    preview: Saved,
    /// Saved, and sent to the simulator.
    committed: Saved,
    region: Option<RegionHandle>,
    sent: Option<f32>,
    pending: Option<(u64, RegionHandle, f32)>,
    pub failed: bool,
    storage: Option<Storage>,
    loading: bool,
    edited: bool,
}

impl HoverHeight {
    /// The account path is chosen only after login. Reading and ordered,
    /// atomic writes stay off the frame thread; demo uses Default in memory.
    pub fn load(path: PathBuf) -> Self {
        let (loaded_tx, loaded) = mpsc::unbounded();
        let (writer, writes) = mpsc::unbounded::<Saved>();
        let worker = std::thread::Builder::new().name("aurora-hover-height".into()).spawn(move || {
            let saved = match std::fs::read(&path) {
                Ok(bytes) => Saved::parse(&bytes).unwrap_or_default(),
                Err(error) => {
                    if error.kind() != std::io::ErrorKind::NotFound {
                        log::warn!("Cannot read hover height: {error}");
                    }
                    Saved::default()
                }
            };
            let _ = loaded_tx.send(saved);
            // a refused write is tried again, and once more when the
            // storage goes (save_retry)
            crate::save_retry::write_latest("hover height", &writes, |saved| {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let json = serde_json::to_vec(saved).map_err(std::io::Error::other)?;
                crate::atomic_file::write(&path, &json)
            });
        });
        match worker {
            Ok(worker) => Self {
                storage: Some(Storage {
                    loaded,
                    writer: Some(writer),
                    worker: Some(worker),
                }),
                loading: true,
                ..Self::default()
            },
            Err(error) => {
                log::warn!("Cannot start hover height storage: {error}");
                Self::default()
            }
        }
    }

    /// The height our avatar is drawn with (manual, or the automatic estimate).
    pub fn value(&self) -> f32 {
        self.preview.standing
    }

    pub fn ready(&self) -> bool {
        !self.loading
    }

    pub fn preview(&mut self, value: f32) {
        if let Some(value) = bounded(value) {
            self.preview.standing = value;
        }
    }

    pub fn commit(&mut self) {
        if self.preview.standing != self.committed.standing {
            self.committed.standing = self.preview.standing;
            self.save();
        }
    }

    fn save(&mut self) {
        self.edited = true;
        self.failed = false;
        if let Some(writer) = self.storage.as_ref().and_then(|storage| storage.writer.as_ref()) {
            let _ = writer.send(self.committed);
        }
    }

    pub fn retry(&mut self) {
        self.failed = false;
    }

    /// One HTTP write at a time, coalescing rapid commits. A height goes out
    /// only when it differs from the last one a region accepted, as
    /// LLVOAvatarSelf::setHoverOffset compares with mLastHoverOffsetSent
    /// (Second Life viewer, indra/newview/llvoavatarself.cpp): a region
    /// change (LLVOAvatarSelf::updateRegion, setHoverIfRegionEnabled) sends
    /// nothing when the height is unchanged, the simulator hands it to the
    /// next region. One difference on purpose: mLastHoverOffsetSent is set
    /// when the post leaves, `sent` when the region accepted it, so a write a
    /// region refused goes out again in the next one. `region` is None until
    /// the region has confirmed the arrival (`World::hover_height_target`).
    pub fn next_update(&mut self, region: Option<RegionHandle>) -> Option<NetCommand> {
        if self.loading
            && let Some(storage) = &self.storage
        {
            match storage.loaded.try_recv() {
                Ok(saved) => {
                    if !self.edited {
                        self.preview = saved;
                        self.committed = saved;
                    }
                    self.loading = false;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.loading = false,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.region != region {
            self.region = region;
            self.failed = false;
            self.preview = self.committed;
        }
        let region = region?;
        let target = self.committed.standing;
        if self.loading || self.pending.is_some() || self.failed || self.sent == Some(target) {
            return None;
        }
        let request = REQUEST.fetch_add(1, Ordering::Relaxed);
        log::info!("hover height: sending {target:+.3} m");
        self.pending = Some((request, region, target));
        Some(NetCommand::SetHoverHeight {
            region,
            request,
            value: target,
        })
    }

    pub fn reply(&mut self, request: u64, region: RegionHandle, success: bool) {
        let Some((pending, target, value)) = self.pending else { return };
        if request != pending || region != target {
            return;
        }
        self.pending = None;
        if self.region == Some(region) {
            if success {
                self.sent = Some(value);
            }
            // A failed older value must not block a newer user edit.
            self.failed = !success && self.committed.standing == value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(state: &mut HoverHeight, region: u64) -> (u64, f32) {
        let Some(NetCommand::SetHoverHeight { request, value, .. }) = state.next_update(Some(region)) else {
            panic!("queued height")
        };
        (request, value)
    }

    #[test]
    fn previews_wait_for_commit_and_writes_are_ordered_and_coalesced() {
        let mut height = HoverHeight::default();
        let (first, _) = request(&mut height, 1);
        height.reply(first, 1, true);
        height.preview(0.25);
        assert_eq!(height.value(), 0.25);
        assert!(height.next_update(Some(1)).is_none());
        height.commit();
        let (second, value) = request(&mut height, 1);
        assert_eq!(value, 0.25);
        for value in [0.5, 0.75] {
            height.preview(value);
            height.commit();
        }
        assert!(height.next_update(Some(1)).is_none());
        height.reply(first, 1, true);
        assert!(height.next_update(Some(1)).is_none());
        height.reply(second, 1, true);
        assert_eq!(request(&mut height, 1).1, 0.75);
    }

    #[test]
    fn region_changes_failures_and_retry_preserve_the_committed_preference() {
        let mut height = HoverHeight::default();
        height.preview(0.2);
        height.commit();
        let (first, _) = request(&mut height, 1);
        assert!(height.next_update(None).is_none());
        height.reply(first, 1, false);
        let (second, value) = request(&mut height, 2);
        assert_eq!(value, 0.2);
        height.reply(second, 2, false);
        assert!(height.failed);
        assert!(height.next_update(Some(2)).is_none());
        height.retry();
        let (third, _) = request(&mut height, 2);
        height.reply(third, 2, true);
        assert!(height.next_update(Some(2)).is_none());
        assert_eq!(height.value(), 0.2);
    }

    #[test]
    fn a_region_change_sends_only_a_height_no_region_has_accepted() {
        let mut height = HoverHeight::default();
        height.preview(0.2);
        height.commit();
        let (first, _) = request(&mut height, 1);
        height.reply(first, 1, true);
        // a crossing, a teleport and back: the simulator hands the height on
        for region in [None, Some(2), None, Some(3), Some(1)] {
            assert!(height.next_update(region).is_none(), "nothing sent again in {region:?}");
        }
        // a new height goes out where the avatar is
        height.preview(-0.1);
        height.commit();
        let (second, value) = request(&mut height, 1);
        assert_eq!(value, -0.1);
        // refused there: the next region gets it, once it has confirmed the arrival
        height.reply(second, 1, false);
        assert!(height.failed);
        assert!(height.next_update(None).is_none());
        assert!(!height.failed, "the failure was the region's");
        let (third, value) = request(&mut height, 2);
        assert_eq!(value, -0.1);
        height.reply(third, 2, true);
        assert!(height.next_update(Some(3)).is_none());
    }

    #[test]
    fn an_answer_that_comes_after_the_region_was_left_counts_for_nothing() {
        let mut height = HoverHeight::default();
        height.preview(0.2);
        height.commit();
        let (first, _) = request(&mut height, 1);
        assert!(height.next_update(None).is_none());
        // whether the region left handed the new height on is not known
        height.reply(first, 1, true);
        assert_eq!(request(&mut height, 2).1, 0.2);
    }

    #[test]
    fn limits_reject_non_finite_values_and_buttons_keep_firestorm_steps() {
        assert_eq!(bounded(f32::NAN), None);
        assert_eq!(bounded(f32::INFINITY), None);
        assert_eq!(bounded(4.0), Some(MAX));
        assert_eq!(bounded(-4.0), Some(MIN));
        assert_eq!([step(false, false), step(false, true), step(true, true)], [0.01, 0.001, 0.1]);
    }

    #[test]
    fn older_files_and_those_with_sitting_heights_still_load() {
        assert_eq!(Saved::parse(b"0.25"), Some(Saved { standing: 0.25 }));
        let saved = Saved::parse(br#"{"standing":9,"on_ground":{"separate":true,"height":-0.1}}"#);
        assert_eq!(saved, Some(Saved { standing: MAX }));
        assert_eq!(Saved::parse(b"garbage"), None);
    }

    #[test]
    fn persisted_heights_are_per_account_and_the_latest_commit_survives_restart() {
        let root = std::env::temp_dir().join(format!("aurora-hover-{}", uuid::Uuid::new_v4()));
        let path = root.join("first").join(FILE);
        let mut height = HoverHeight::load(path.clone());
        height.preview(0.2);
        height.commit();
        height.preview(-0.135);
        height.commit();
        drop(height); // drains the ordered writer
        let saved = Saved::parse(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.standing, -0.135);
        let mut reloaded = HoverHeight::load(path);
        for _ in 0..1000 {
            if let Some(NetCommand::SetHoverHeight { value, .. }) = reloaded.next_update(Some(1)) {
                assert_eq!(value, -0.135);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(!reloaded.loading);
        assert_eq!(reloaded.value(), -0.135);
        assert!(!root.join("second").join(FILE).exists());
        drop(reloaded);
        std::fs::remove_dir_all(root).unwrap();
    }
}
