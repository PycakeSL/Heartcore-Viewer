//! Downloads the media plugins (SLPlugin, CEF, LibVLC or GStreamer) the web
//! pages and the streams need: an archive of an exact size and SHA-256,
//! unpacked into the user's data folder ([`media_pack`]). Also asks whether
//! a newer Heartcore is published ([`release`]).
//!
//! Heartcore does not download its own versions nor replace its files: this
//! crate keeps the name it has in Aurora Viewer, whose updater it was, so
//! that changes are still merged easily.

pub mod feed;
pub mod media_pack;
pub(crate) mod package;
pub mod release;
mod tree;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn check(&self) -> anyhow::Result<()> {
        anyhow::ensure!(!self.0.load(Ordering::Relaxed), "download cancelled");
        Ok(())
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub async fn cancelled(&self) {
        while !self.is_cancelled() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Failure {
    Network,
    Integrity,
    Filesystem,
    Package,
    Unsupported,
    /// Another viewer is installing the plugins.
    Busy,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub received: u64,
    pub total: u64,
    pub preparing: bool,
}
