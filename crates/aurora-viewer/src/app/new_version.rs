//! The notice of a newer Heartcore (Preferences › Language and links): the
//! releases are asked once per launch, off the frame
//! (`aurora_updater::release`), and what they answer is said by a card of the
//! notifications once in the world. Its button opens the download page in the
//! system's browser; nothing is downloaded nor installed. A failure is only
//! logged: the viewer never waits for this answer.

use super::*;
use crate::world::notifications::{Data, Kind, Response};
use aurora_updater::release::{self, Version};

/// Where this launch's question stands.
#[derive(Default)]
pub(super) enum NewVersion {
    #[default]
    Unasked,
    Asked(crossbeam_channel::Receiver<Option<Version>>),
    /// Published, and not said yet: the world is not there.
    Found(Version),
    Done,
}

impl App {
    /// Each loop.
    pub(super) fn follow_new_version(&mut self) {
        if !self.settings.new_version_notice {
            return;
        }
        let next = match &self.new_version {
            NewVersion::Unasked => self.ask_new_version(),
            NewVersion::Asked(answer) => match answer.try_recv() {
                Ok(Some(version)) => NewVersion::Found(version),
                Ok(None) | Err(crossbeam_channel::TryRecvError::Disconnected) => NewVersion::Done,
                Err(crossbeam_channel::TryRecvError::Empty) => return,
            },
            NewVersion::Found(version) if matches!(self.screen, Screen::World) => {
                let version = *version;
                self.world.notifications.push(
                    Kind::Info,
                    aurora_i18n::tr!("new-version-title", version = version.to_string()),
                    aurora_i18n::tr!("new-version-body", current = aurora_version::version().to_owned()),
                    Data::NewVersion(version),
                );
                NewVersion::Done
            }
            NewVersion::Found(_) | NewVersion::Done => return,
        };
        self.new_version = next;
    }

    /// A build of the sources is no version of the releases, and the demo
    /// asks nobody: `AURORA_DEMO_NEW_VERSION=1` shows the card of a made-up
    /// version.
    fn ask_new_version(&self) -> NewVersion {
        if self.demo {
            return std::env::var_os("AURORA_DEMO_NEW_VERSION")
                .and_then(|_| Version::of_build("9.9.9"))
                .map_or(NewVersion::Done, NewVersion::Found);
        }
        let Some(current) = Version::of_build(aurora_version::version()) else {
            log::info!("new versions: not asked by a build between two versions");
            return NewVersion::Done;
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.net.runtime().spawn(async move {
            let found = release::newer(&Default::default(), current).await.unwrap_or_else(|e| {
                log::info!("new versions: no answer ({e:#})");
                None
            });
            match found {
                Some(version) => log::info!("new versions: {version} is published"),
                None => log::info!("new versions: none above {current}"),
            }
            let _ = tx.send(found);
        });
        NewVersion::Asked(rx)
    }

    /// The button of the card `id`, when it is this one. The card itself goes
    /// with the usual answer (`World::respond_notification`).
    pub(super) fn new_version_answer(&self, id: u64, r: &Response) {
        let version = self.world.notifications.list.iter().find_map(|n| match n.data {
            Data::NewVersion(version) if n.id == id => Some(version),
            _ => None,
        });
        if let (Some(version), Response::Accept) = (version, r) {
            self.egui_ctx.open_url(egui::OpenUrl::new_tab(version.page()));
        }
    }
}
