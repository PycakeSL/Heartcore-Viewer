// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloaterimcontainer.cpp, newview/fsfloaterimcontainer.h,
//   newview/llrecentpeople.cpp, newview/llrecentpeople.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The recent people, scoped to one account and grid. Unlike LLRecentPeople,
//! published during use, not just at the logout. One bounded mailbox
//! coalesces snapshots; the worker loads, serializes and atomically flushes
//! them without blocking frames. The end of a session leaves its last state to
//! that worker: the exit and the next login of the same account wait for it
//! (saves.rs), the frame does not.

use super::{World, recent::Met};
use crossbeam_channel::{Receiver, Sender, TrySendError};
use serde::{Deserialize, Serialize};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use uuid::Uuid;

const FILE: &str = "social_history.json";
const ACTIVITY_INTERVAL: Duration = Duration::from_secs(30);
const MAX_BYTES: u64 = 16 * 1024 * 1024;
/// New residents have a short crash-recovery window.
const SAVE_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Saved {
    version: u32,
    recent: Vec<Met>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            version: 1,
            recent: Vec::new(),
        }
    }
}

/// What the worker is given to write.
struct State {
    recent: Vec<Met>,
    /// The session ended before its first read: the worker merges that read.
    unread: bool,
}

impl State {
    /// The people to write, `read` being those the file held at first: as
    /// `World::poll_social_history` merges them.
    fn merged(&self, read: &[Met]) -> std::borrow::Cow<'_, [Met]> {
        if !self.unread {
            return std::borrow::Cow::Borrowed(&self.recent);
        }
        let mut recent = super::recent::RecentPeople::default();
        recent.merge(Uuid::nil(), self.recent.iter().chain(read).cloned());
        std::borrow::Cow::Owned(recent.list().to_vec())
    }
}

/// The bounded, newest-snapshot queue follows world/rlva/login.rs::Writer.
/// Load/poll follows notification_history.rs.
struct Storage {
    file: PathBuf,
    loaded: Receiver<io::Result<Saved>>,
    writer: Option<Sender<State>>,
    discard: Receiver<State>,
    /// Hands the worker the place of its end among the saves of the file.
    end: Sender<crate::saves::Ticket>,
}

impl Storage {
    fn save(&self, mut state: State) {
        let Some(writer) = &self.writer else { return };
        loop {
            match writer.try_send(state) {
                Ok(()) | Err(TrySendError::Disconnected(_)) => return,
                Err(TrySendError::Full(latest)) => {
                    state = latest;
                    let _ = self.discard.try_recv();
                }
            }
        }
    }
}

impl Drop for Storage {
    /// The worker writes the last state it was given, then ends. Its end
    /// takes its place among the saves of the file (a saves.rs ticket, which
    /// the worker drops as it ends), so that the waits of saves.rs cover it:
    /// the exit's, bounded (a stuck disk must not hold the viewer open), and
    /// the next session's read of the same file ([`run`]). Nothing waits for
    /// it here: the 500 ms waited before, then a cancelled write, lost the
    /// last changes on a disk that takes 100 to 400 ms per flushed file, and
    /// a wait run by a save thread fell back to the caller, bounded, and
    /// stopped counting, when no thread could be started.
    fn drop(&mut self) {
        // handed over before the writer closes, which ends the worker; a
        // worker already ended drops it at once
        let _ = self.end.try_send(crate::saves::ticket(&self.file));
        self.writer.take();
    }
}

#[derive(Default)]
pub struct History {
    /// None while the log setting is off: nothing is read nor written.
    storage: Option<Storage>,
    loading: bool,
    recent_revision: u64,
    membership_revision: u64,
    profile: Option<(PathBuf, Uuid, String)>,
    log_recent: bool,
    ready: bool,
    save_due: Option<Instant>,
}

/// The folder of the login's grid.
pub fn grid_key(grid: &crate::settings::GridChoice) -> String {
    match grid {
        crate::settings::GridChoice::SecondLife => "agni".into(),
        crate::settings::GridChoice::SecondLifeBeta => "aditi".into(),
    }
}

fn path(accounts: &Path, agent: Uuid, grid: &str) -> PathBuf {
    accounts.join(agent.to_string()).join("social").join(grid).join(FILE)
}

fn read(path: &Path) -> io::Result<Option<Saved>> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::other("social history exceeds size limit"));
    }
    let mut saved: Saved = serde_json::from_slice(&bytes).map_err(|_| io::Error::other("invalid social history"))?;
    if saved.version != 1 {
        return Err(io::Error::other("unsupported social history version"));
    }
    // Normalize older, uncapped files on the reader thread too. The frame
    // thread receives at most MAX_PEOPLE entries to merge with early activity.
    let mut recent = super::recent::RecentPeople::default();
    recent.merge(Uuid::nil(), std::mem::take(&mut saved.recent));
    saved.recent = recent.list().to_vec();
    Ok(Some(saved))
}

fn write(path: &Path, saved: &Saved) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(saved).map_err(io::Error::other)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::other("social history exceeds size limit"));
    }
    crate::atomic_file::write(path, &bytes)
}

fn run(
    loaded: Sender<io::Result<Saved>>,
    writes: Receiver<State>,
    previous: Receiver<()>,
    path: PathBuf,
    mut write: impl FnMut(&Path, &Saved) -> io::Result<()>,
) {
    // The session before this one may still be writing its last changes (a
    // slow disk, the log setting just switched): they are read, never
    // overwritten. No limit here: no frame waits for this thread.
    if previous.recv_timeout(crate::saves::BEFORE_READ) == Err(crossbeam_channel::RecvTimeoutError::Timeout) {
        log::warn!("Social history: the previous session's save is still being written; read once it ends");
        // (the end of that save may wait for a thread the system refused)
        while previous.recv_timeout(crate::saves::BEFORE_READ) == Err(crossbeam_channel::RecvTimeoutError::Timeout) {
            crate::saves::retry();
        }
    }
    let saved = read(&path).map(Option::unwrap_or_default);
    let read = saved.as_ref().ok().cloned();
    let _ = loaded.send(saved);
    let Some(read) = read else {
        // said here: the session may have ended before its frame saw it
        log::warn!("Social history could not be read; the existing file will not be overwritten");
        return;
    };
    let mut last = read.recent.clone();
    // A refused write is tried again, once more when the session ends.
    crate::save_retry::write_latest("social history", &writes, |state: &State| {
        let recent = state.merged(&read.recent);
        if last != *recent {
            let saved = Saved {
                recent: recent.into_owned(),
                ..Saved::default()
            };
            write(&path, &saved)?;
            last = saved.recent;
        }
        Ok(())
    });
}

impl History {
    pub fn load(accounts: &Path, agent: Uuid, grid: &str, log_recent: bool) -> Self {
        Self::load_with(accounts, agent, grid, log_recent, write)
    }

    /// [`History::load`] with what writes a file (the tests' slow disk).
    fn load_with(
        accounts: &Path,
        agent: Uuid,
        grid: &str,
        log_recent: bool,
        write: impl FnMut(&Path, &Saved) -> io::Result<()> + Send + 'static,
    ) -> Self {
        if agent.is_nil() || grid.is_empty() {
            return Self::default();
        }
        let profile = Some((accounts.to_owned(), agent, grid.to_owned()));
        if !log_recent {
            return Self {
                profile,
                ..Self::default()
            };
        }
        let (loaded_tx, loaded) = crossbeam_channel::bounded(1);
        let (writer, writes) = crossbeam_channel::bounded(1);
        let discard = writes.clone();
        let (end, end_rx) = crossbeam_channel::bounded::<crate::saves::Ticket>(1);
        let file = path(accounts, agent, grid);
        let worker_file = file.clone();
        // Queued here, not by the worker: a session dropped before its worker
        // runs queues its own end behind this, never in front.
        let (ended, previous) = crossbeam_channel::bounded::<()>(0);
        crate::saves::change(&file, move || drop(ended));
        match std::thread::Builder::new().name("aurora-social-history".into()).spawn(move || {
            run(loaded_tx, writes, previous, worker_file, write);
            // the session's end, there once its writer closed: dropped, the
            // saves of the file after it go on (saves.rs)
            drop(end_rx.try_recv());
        }) {
            Ok(_) => Self {
                storage: Some(Storage {
                    file,
                    loaded,
                    writer: Some(writer),
                    discard,
                    end,
                }),
                loading: true,
                log_recent,
                profile,
                ..Self::default()
            },
            Err(_) => {
                log::warn!("Social history worker could not start; keeping this session in memory");
                Self::default()
            }
        }
    }

    fn take_loaded(&mut self) -> Option<Saved> {
        if !self.loading {
            return None;
        }
        let result = self.storage.as_ref()?.loaded.try_recv().ok()?;
        self.loading = false;
        match result {
            Ok(saved) => {
                self.ready = true;
                self.recent_revision = u64::MAX;
                Some(saved)
            }
            // the worker said so
            Err(_) => None,
        }
    }

    fn save(&mut self, recent: &super::recent::RecentPeople) {
        if !self.ready || self.recent_revision == recent.revision {
            return;
        }
        self.recent_revision = recent.revision;
        self.membership_revision = recent.membership_revision;
        self.hand_over(recent, false);
    }

    /// The session ends before its first read was seen: the worker merges
    /// that read with the people met meanwhile.
    fn save_unread(&self, recent: &super::recent::RecentPeople) {
        if self.loading && !recent.is_empty() {
            self.hand_over(recent, true);
        }
    }

    fn hand_over(&self, recent: &super::recent::RecentPeople, unread: bool) {
        if let Some(storage) = &self.storage {
            storage.save(State {
                recent: recent.list().to_vec(),
                unread,
            });
        }
    }
}

impl World {
    /// Switch per-profile storage before processing the next frame's interactions.
    /// The last enabled snapshot survives an opt-out. A fresh enable starts
    /// from that history, so encounters during the disabled period stay private.
    pub fn sync_recent_logging(&mut self) {
        let enabled = self.chat_log.cfg.log_conversations;
        if self.social_history.log_recent == enabled {
            return;
        }
        let Some((accounts, agent, grid)) = self.social_history.profile.clone() else {
            return;
        };
        self.finish_social_history();
        if enabled {
            self.recent = Default::default();
        }
        self.social_history = History::load(&accounts, agent, &grid, enabled);
    }

    pub fn poll_social_history(&mut self) {
        if let Some(saved) = self.social_history.take_loaded() {
            self.recent.merge(self.agent_id, saved.recent);
        }
    }

    /// The session ends (a logout, the exit, the log setting switched): its
    /// last state is handed to the worker, which nothing here waits for. A
    /// fast logout may precede the first read: the worker merges it.
    pub fn finish_social_history(&mut self) {
        self.poll_social_history();
        self.save_social_history_at(Instant::now(), true);
        self.social_history.save_unread(&self.recent);
        self.social_history = Default::default();
    }

    /// Called during use and before logout.
    pub fn save_social_history(&mut self) {
        self.save_social_history_at(Instant::now(), false);
    }

    fn save_social_history_at(&mut self, now: Instant, force: bool) {
        if !self.social_history.ready {
            return;
        }
        if self.social_history.recent_revision == self.recent.revision {
            self.social_history.save_due = None;
            return;
        }
        let interval = if self.social_history.membership_revision != self.recent.membership_revision {
            SAVE_INTERVAL
        } else {
            ACTIVITY_INTERVAL
        };
        let deadline = now + interval;
        let due = self.social_history.save_due.map_or(deadline, |old| old.min(deadline));
        self.social_history.save_due = Some(due);
        if !force && now < due {
            return;
        }
        self.social_history.save_due = None;
        self.social_history.save(&self.recent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;

    /// The waits below end on what they wait for, whatever the disk takes;
    /// this only ends a test whose wait would never do.
    const HUNG: Duration = Duration::from_secs(120);

    fn until(what: &str, mut reached: impl FnMut() -> bool) {
        let limit = Instant::now() + HUNG;
        while !reached() {
            assert!(Instant::now() < limit, "{what}: never happened");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The session's state as it is now has reached the files, the session
    /// still open.
    fn on_disk(w: &World, file: &Path) {
        until("saved during use", || {
            read(file).ok().flatten().is_some_and(|saved| saved.recent == w.recent.list())
        });
    }

    /// The last save of every session of `file` that ended.
    fn written(file: &Path) {
        assert!(crate::saves::wait_for(file, HUNG), "the last save never ended");
    }

    /// The session ends as at a logout, its last save on the disk.
    fn finish(w: &mut World, file: &Path) {
        w.finish_social_history();
        written(file);
    }

    fn save_during_use(w: &mut World) {
        let now = Instant::now();
        w.save_social_history_at(now, false);
        w.save_social_history_at(now + SAVE_INTERVAL, false);
    }

    fn world() -> World {
        World::new(Arc::new(crate::scene::avatar::AvatarLibrary::load()))
    }

    fn root() -> PathBuf {
        std::env::temp_dir().join(format!("aurora-social-history-{}", Uuid::new_v4()))
    }

    fn loaded(w: &mut World) {
        until("storage load", || {
            w.poll_social_history();
            !w.social_history.loading
        });
    }

    fn start(root: &Path, agent: Uuid, grid: &str) -> World {
        let mut w = world();
        w.agent_id = agent;
        w.social_history = History::load(root, agent, grid, true);
        loaded(&mut w);
        w
    }

    #[test]
    fn social_history_saves_during_use() {
        let root = root();
        let me = Uuid::from_u128(1);
        let other = Uuid::from_u128(2);
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let file = path(&root, me, "agni");
        let mut w = start(&root, me, "agni");
        w.recent.add(me, other, false, "", when);
        save_during_use(&mut w);
        on_disk(&w, &file);
        // Read while the first session is still alive: no logout/drop saved it.
        let next = start(&root, me, "agni");
        assert_eq!(next.recent.list(), w.recent.list());
        assert!(next.social.ims.is_empty(), "no conversation opens by itself");
        drop((w, next));
        written(&file);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn social_history_accounts_and_grids_are_isolated() {
        let root = root();
        let (me, other) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut agni = start(&root, me, "agni");
        agni.recent.add(me, other, false, "", SystemTime::UNIX_EPOCH);
        save_during_use(&mut agni);
        on_disk(&agni, &path(&root, me, "agni"));
        for (agent, grid) in [(me, "aditi"), (other, "agni")] {
            let w = start(&root, agent, grid);
            assert!(w.recent.is_empty());
            drop(w);
            written(&path(&root, agent, grid));
        }
        drop(agni);
        written(&path(&root, me, "agni"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn social_history_merges_early_activity() {
        let root = root();
        let (me, a, b) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        write(
            &path(&root, me, "agni"),
            &Saved {
                recent: vec![Met {
                    id: a,
                    when: old,
                    region: String::new(),
                }],
                ..Saved::default()
            },
        )
        .unwrap();
        let mut w = world();
        w.agent_id = me;
        w.social_history = History::load(&root, me, "agni", true);
        w.recent.add(me, a, false, "", old + Duration::from_secs(10));
        w.recent.add(me, b, false, "", old + Duration::from_secs(20));
        loaded(&mut w);
        assert_eq!(w.recent.list().iter().map(|m| m.id).collect::<Vec<_>>(), [b, a]);
        save_during_use(&mut w);
        on_disk(&w, &path(&root, me, "agni"));
        drop(w);
        written(&path(&root, me, "agni"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn social_history_never_overwrites_unreadable_or_newer_formats() {
        for bytes in [b"broken".as_slice(), br#"{"version":2,"recent":[]}"#] {
            let root = root();
            let me = Uuid::from_u128(1);
            let p = path(&root, me, "agni");
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, bytes).unwrap();
            let mut w = start(&root, me, "agni");
            w.recent.add(me, Uuid::from_u128(2), false, "", SystemTime::UNIX_EPOCH);
            save_during_use(&mut w);
            finish(&mut w, &p);
            assert_eq!(std::fs::read(p).unwrap(), bytes);
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn social_history_merges_a_fast_logout() {
        let root = root();
        let (me, a, b) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let file = path(&root, me, "agni");
        let previous = Saved {
            recent: vec![Met {
                id: a,
                when: SystemTime::UNIX_EPOCH,
                region: String::new(),
            }],
            ..Saved::default()
        };
        write(&file, &previous).unwrap();
        let mut w = world();
        w.agent_id = me;
        w.social_history = History::load(&root, me, "agni", true);
        w.recent.add(me, b, false, "", SystemTime::UNIX_EPOCH + Duration::from_secs(10));
        finish(&mut w, &file);
        assert_eq!(read(&file).unwrap().unwrap().recent.len(), 2);
        assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn social_history_coalesces_busy_chat_and_flushes_the_last_change() {
        let root = root();
        let (me, peer) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut w = start(&root, me, "agni");
        let base = Instant::now();
        let when = SystemTime::UNIX_EPOCH;
        let file = path(&root, me, "agni");
        let mut publications = 0;
        for frame in 0..600 {
            w.recent.add(me, peer, false, "", when + Duration::from_millis(frame * 16));
            let before = w.social_history.recent_revision;
            w.save_social_history_at(base + Duration::from_millis(frame * 16), false);
            publications += usize::from(w.social_history.recent_revision != before);
            if frame < 125 {
                assert!(!file.exists(), "no per-line snapshot before the coalescing deadline");
            }
        }
        assert_eq!(publications, 1, "only the new resident needs a checkpoint in the first 9.6 seconds");
        let before = w.social_history.recent_revision;
        w.save_social_history_at(base + Duration::from_secs(29), false);
        assert_eq!(w.social_history.recent_revision, before);
        w.save_social_history_at(base + Duration::from_secs(33), false);
        assert_eq!(w.social_history.recent_revision, w.recent.revision);
        finish(&mut w, &file);
        assert_eq!(read(&file).unwrap().unwrap().recent, w.recent.list());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn social_history_bounds_an_existing_uncapped_file_before_publication() {
        let root = root();
        let me = Uuid::from_u128(1);
        let file = path(&root, me, "agni");
        let saved = Saved {
            recent: (2..super::super::recent::MAX_PEOPLE + 102)
                .map(|n| Met {
                    id: Uuid::from_u128(n as u128),
                    when: SystemTime::UNIX_EPOCH + Duration::from_secs(n as u64),
                    region: String::new(),
                })
                .collect(),
            ..Saved::default()
        };
        write(&file, &saved).unwrap();
        let restored = read(&file).unwrap().unwrap();
        assert_eq!(restored.recent.len(), super::super::recent::MAX_PEOPLE);
        assert_eq!(restored.recent[0].id, saved.recent.last().unwrap().id);
        assert_eq!(restored.recent.last().unwrap().id, saved.recent[100].id);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_new_resident_shortens_an_existing_activity_deadline() {
        let root = root();
        let me = Uuid::from_u128(1);
        let peer = Uuid::from_u128(2);
        let file = path(&root, me, "agni");
        let mut w = start(&root, me, "agni");
        let base = Instant::now();
        w.recent.add(me, peer, false, "", SystemTime::UNIX_EPOCH);
        w.save_social_history_at(base, true);
        on_disk(&w, &file);
        w.recent.add(me, peer, false, "", SystemTime::UNIX_EPOCH + Duration::from_secs(1));
        w.save_social_history_at(base, false);
        w.recent
            .add(me, Uuid::from_u128(3), false, "", SystemTime::UNIX_EPOCH + Duration::from_secs(2));
        w.save_social_history_at(base + Duration::from_secs(5), false);
        w.save_social_history_at(base + Duration::from_secs(7), false);
        on_disk(&w, &file);
        drop(w);
        written(&file);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn logging_off_preserves_old_history() {
        let root = root();
        let me = Uuid::from_u128(1);
        let old = Uuid::from_u128(2);
        let private = Uuid::from_u128(3);
        let file = path(&root, me, "agni");
        let mut w = start(&root, me, "agni");
        w.recent.add(me, old, false, "saved", SystemTime::UNIX_EPOCH);
        w.save_social_history_at(Instant::now(), true);
        on_disk(&w, &file);
        let original = std::fs::read(&file).unwrap();
        w.chat_log.cfg.log_conversations = false;
        w.sync_recent_logging();
        loaded(&mut w);
        w.recent.add(me, private, false, "private", SystemTime::now());
        finish(&mut w, &file);
        assert_eq!(std::fs::read(&file).unwrap(), original);
        let mut w = world();
        w.agent_id = me;
        w.chat_log.cfg.log_conversations = false;
        w.social_history = History::load(&root, me, "agni", false);
        loaded(&mut w);
        assert!(w.recent.is_empty());
        w.recent.add(me, private, false, "private", SystemTime::now());
        let asks = w.social.avatar_names.take_asks();
        assert!(!asks.contains(&old), "opted-out login must not look up a saved contact");
        w.chat_log.cfg.log_conversations = true;
        w.sync_recent_logging();
        loaded(&mut w);
        assert_eq!(w.recent.list().iter().map(|m| m.id).collect::<Vec<_>>(), [old]);
        assert!(
            w.social.avatar_names.take_asks().is_empty(),
            "restoring Recent cannot queue name lookups"
        );
        finish(&mut w, &file);
        assert_eq!(std::fs::read(&file).unwrap(), original);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A disk that keeps every write waiting until the test lets it go: the
    /// logout returns before anything is written, the exit's wait knows of
    /// the write and is bounded, and a login made meanwhile reads the last
    /// changes once they are there, instead of the file before them.
    #[test]
    fn social_history_survives_a_logout_on_a_slow_disk() {
        let root = root();
        let (me, peer) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let file = path(&root, me, "agni");
        let (release, gate) = crossbeam_channel::bounded::<()>(0);
        let mut w = world();
        w.agent_id = me;
        w.social_history = History::load_with(&root, me, "agni", true, move |path, saved| {
            let _ = gate.recv();
            write(path, saved)
        });
        loaded(&mut w);
        w.recent.add(me, peer, false, "", SystemTime::UNIX_EPOCH);
        let people = w.recent.list().to_vec();
        w.reset();
        assert!(read(&file).unwrap().is_none(), "the disk still holds the write");
        assert!(!crate::saves::wait_for(&file, Duration::from_millis(20)), "the exit waits for it");
        let mut next = world();
        next.agent_id = me;
        next.social_history = History::load(&root, me, "agni", true);
        std::thread::sleep(Duration::from_millis(50));
        next.poll_social_history();
        assert!(next.social_history.loading, "read before the last changes were written");
        drop(release);
        loaded(&mut next);
        assert_eq!(next.recent.list(), people);
        drop(next);
        written(&file);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Keeps the first read of `file` waiting until the sender is dropped, as
    /// the last save of the session before does.
    fn hold(file: &Path) -> Sender<()> {
        let (release, gate) = crossbeam_channel::bounded::<()>(0);
        crate::saves::change(file, move || {
            let _ = gate.recv();
        });
        release
    }

    fn one_person(id: Uuid) -> Saved {
        Saved {
            recent: vec![Met {
                id,
                when: SystemTime::UNIX_EPOCH,
                region: String::new(),
            }],
            ..Saved::default()
        }
    }

    /// The session ends while its first read has not been made: the worker
    /// merges the people met meanwhile.
    #[test]
    fn social_history_merges_a_logout_made_before_the_first_read() {
        let root = root();
        let (me, a, b) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let file = path(&root, me, "agni");
        write(&file, &one_person(a)).unwrap();
        let release = hold(&file);
        let mut w = world();
        w.agent_id = me;
        w.social_history = History::load(&root, me, "agni", true);
        w.recent.add(me, b, false, "", SystemTime::UNIX_EPOCH + Duration::from_secs(10));
        w.reset();
        drop(release);
        written(&file);
        let saved = read(&file).unwrap().unwrap();
        assert_eq!(saved.recent.iter().map(|m| m.id).collect::<Vec<_>>(), [b, a]);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The log setting switched before the first read: only the people met
    /// while logging was on are written, beside those of the file.
    #[test]
    fn logging_switched_before_the_first_read_keeps_the_saved_people() {
        for was_on in [true, false] {
            let root = root();
            let (me, a, before, after) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3), Uuid::from_u128(4));
            let file = path(&root, me, "agni");
            write(&file, &one_person(a)).unwrap();
            let release = hold(&file);
            let met = |n| SystemTime::UNIX_EPOCH + Duration::from_secs(n);
            let mut w = world();
            w.agent_id = me;
            w.social_history = History::load(&root, me, "agni", was_on);
            w.recent.add(me, before, false, "", met(10));
            w.chat_log.cfg.log_conversations = !was_on;
            w.sync_recent_logging();
            w.recent.add(me, after, false, "", met(20));
            drop(release);
            loaded(&mut w);
            save_during_use(&mut w);
            finish(&mut w, &file);
            let saved = read(&file).unwrap().unwrap();
            let logged = if was_on { before } else { after };
            assert_eq!(saved.recent.iter().map(|m| m.id).collect::<Vec<_>>(), [logged, a]);
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    /// The end of a session holds neither the thread that ends it nor, past
    /// the 500 ms it once waited, the count of the saves under way: the
    /// exit and the next read still wait for a disk slower than that.
    #[test]
    fn social_history_end_is_counted_until_written_on_a_disk_slower_than_500_ms() {
        let root = root();
        let (me, peer) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let file = path(&root, me, "agni");
        let (release, gate) = crossbeam_channel::bounded::<()>(0);
        let mut w = world();
        w.agent_id = me;
        w.social_history = History::load_with(&root, me, "agni", true, move |path, saved| {
            let _ = gate.recv();
            write(path, saved)
        });
        loaded(&mut w);
        w.recent.add(me, peer, false, "", SystemTime::UNIX_EPOCH);
        let people = w.recent.list().to_vec();
        w.reset();
        std::thread::sleep(Duration::from_millis(700));
        assert!(read(&file).unwrap().is_none(), "the disk still holds the write");
        assert!(!crate::saves::wait_for(&file, Duration::from_millis(20)), "no longer counted");
        drop(release);
        written(&file);
        assert_eq!(read(&file).unwrap().unwrap().recent, people);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A session dropped before its worker runs ends all the same, and the
    /// next one reads the file.
    #[test]
    fn social_history_dropped_at_once_does_not_block_the_next_login() {
        let root = root();
        let (me, a) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let file = path(&root, me, "agni");
        write(&file, &one_person(a)).unwrap();
        for _ in 0..50 {
            drop(History::load(&root, me, "agni", true));
        }
        let mut w = start(&root, me, "agni");
        assert_eq!(w.recent.list()[0].id, a);
        finish(&mut w, &file);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A write refused just before the logout is tried once more by it.
    #[test]
    fn social_history_refused_before_the_logout_is_written_by_it() {
        let root = root();
        let (me, peer) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let file = path(&root, me, "agni");
        let tries = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&tries);
        let mut w = world();
        w.agent_id = me;
        w.social_history = History::load_with(&root, me, "agni", true, move |path, saved| {
            if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            write(path, saved)
        });
        loaded(&mut w);
        w.recent.add(me, peer, false, "", SystemTime::UNIX_EPOCH);
        save_during_use(&mut w);
        until("the refused write", || tries.load(Ordering::SeqCst) > 0);
        finish(&mut w, &file);
        assert_eq!(read(&file).unwrap().unwrap().recent, w.recent.list());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn social_history_crash_child() {
        let Some(root) = std::env::var_os("AURORA_SOCIAL_TEST_CHILD") else {
            return;
        };
        let root = PathBuf::from(root);
        let mut w = start(&root, Uuid::from_u128(1), "agni");
        w.recent.add(w.agent_id, Uuid::from_u128(2), false, "", SystemTime::UNIX_EPOCH);
        save_during_use(&mut w);
        on_disk(&w, &path(&root, w.agent_id, "agni"));
        std::fs::write(root.join("ready"), b"ready").unwrap();
        loop {
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    #[test]
    fn social_history_survives_a_killed_process_without_logout() {
        let root = root();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "world::social_history::tests::social_history_crash_child", "--nocapture"])
            .env("AURORA_SOCIAL_TEST_CHILD", &root)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let limit = Instant::now() + HUNG;
        while !root.join("ready").exists() && Instant::now() < limit && child.try_wait().unwrap().is_none() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let ready = root.join("ready").exists();
        let _ = child.kill();
        let _ = child.wait();
        assert!(ready, "child did not save during use");
        let w = start(&root, Uuid::from_u128(1), "agni");
        assert_eq!(w.recent.list()[0].id, Uuid::from_u128(2));
        drop(w);
        written(&path(&root, Uuid::from_u128(1), "agni"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
