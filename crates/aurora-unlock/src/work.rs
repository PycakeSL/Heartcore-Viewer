//! The safety unlock at work: one thread that squares, checks itself and
//! saves where it stands every minute, next to the lock.

use crate::system;
use aurora_timelock::{
    Lock, Opened,
    puzzle::{Progress, Solver},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

const FORMAT: &str = "heartlock-progress";
const MAX_FILE: u64 = 64 * 1024;
/// Steps between two looks at the buttons: some 60 ms.
const TURN: u64 = 100_000;
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// How often, and how long apart, a save held by another program is tried.
const TRIES: u32 = 20;
const TRY_AGAIN: Duration = Duration::from_millis(100);
/// After this many errors in a row the computer is not to be trusted.
const MAX_FAULTS: u32 = 5;

/// The progress file.
#[derive(Serialize, Deserialize)]
struct Saved {
    format: String,
    version: u32,
    /// Its lock's number.
    lock: String,
    progress: Progress,
}

/// Where a lock's progress is kept: next to it, so that both can be copied to
/// another computer.
pub fn progress_file(lock: &Path) -> PathBuf {
    lock.with_extension("heartprogress")
}

/// The save before the last one.
fn before(file: &Path) -> PathBuf {
    file.with_extension("heartprogress-old")
}

/// There is a saved progress, and it cannot be used: damaged, another lock's,
/// or held by another program for now. Hours of work may be in it, so nothing
/// takes its place before the user says so.
#[derive(Debug, PartialEq, Eq)]
pub struct Lost;

/// The work saved in a file, checked. `None`: there is no file.
fn saved(file: &Path, lock: &Lock) -> Result<Option<Solver>, Lost> {
    let mut bytes = Vec::new();
    match std::fs::File::open(file) {
        Ok(open) => open.take(MAX_FILE).read_to_end(&mut bytes).map_err(|_| Lost)?,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Lost),
    };
    let saved: Saved = serde_json::from_slice(&bytes).map_err(|_| Lost)?;
    let ours = saved.format == FORMAT && saved.version == 1 && saved.lock == lock.number();
    let solver = ours.then(|| Solver::resume(&lock.puzzle(), &saved.progress)).flatten();
    solver.map(Some).ok_or(Lost)
}

/// The furthest of the two saves.
fn furthest(file: &Path, lock: &Lock) -> Result<Option<Solver>, Lost> {
    let saves = [saved(file, lock), saved(&before(file), lock)];
    let lost = saves.iter().any(Result::is_err);
    let best = saves.into_iter().filter_map(|save| save.ok()?).max_by_key(Solver::done);
    if best.is_none() && lost { Err(Lost) } else { Ok(best) }
}

/// Out of the way, but not deleted, nor in the place of one set aside before.
fn set_aside(file: &Path) -> std::io::Result<()> {
    let mut names = (1..100).map(|number| file.with_extension(format!("heartprogress-damaged-{number}")));
    let free = names.find(|name| !name.exists()).ok_or(ErrorKind::AlreadyExists)?;
    std::fs::rename(file, free)
}

/// The user starts again from nothing: what cannot be used makes room.
pub fn start_over(path: &Path) -> std::io::Result<()> {
    let file = progress_file(path);
    for file in [before(&file), file] {
        match set_aside(&file) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// Replaced in one go, and the last save kept beside: a power cut leaves the
/// old progress or the new one. What another Unlocker did beyond it stays.
fn write_progress(file: &Path, lock: &Lock, progress: Progress) -> std::io::Result<()> {
    let done = progress.done;
    let saved = Saved {
        format: FORMAT.to_owned(),
        version: 1,
        lock: lock.number(),
        progress,
    };
    let temporary = file.with_extension("heartprogress-new");
    let mut out = std::fs::File::create(&temporary)?;
    out.write_all(serde_json::to_string_pretty(&saved)?.as_bytes())?;
    out.sync_data()?;
    drop(out);
    match self::saved(file, lock) {
        Ok(Some(there)) if there.done() > done => return std::fs::remove_file(&temporary),
        Ok(Some(_)) => std::fs::rename(file, before(file))?,
        Ok(None) => {}
        Err(Lost) => set_aside(file)?,
    }
    std::fs::rename(&temporary, file)
}

/// How far a lock's saved progress is, from 0 to 1.
pub fn saved_part(lock: &Lock, path: &Path) -> Result<f64, Lost> {
    let solver = furthest(&progress_file(path), lock)?;
    Ok(solver.map_or(0.0, |solver| solver.done() as f64 / lock.puzzle().steps as f64))
}

pub enum End {
    Open(Opened),
    Refused(aurora_timelock::Error),
    /// The computer made the same calculation wrong again and again.
    Faulty,
    /// The saved progress cannot be used: nothing was started.
    Lost,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    battery: AtomicBool,
    waiting: AtomicBool,
    unsaved: AtomicBool,
    done: AtomicU64,
    /// Steps a second, once measured.
    speed: AtomicU64,
    end: Mutex<Option<End>>,
}

/// The running work. It stops and saves when dropped.
pub struct Work {
    shared: Arc<Shared>,
    steps: u64,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Work {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Work {
    pub fn start(lock: Lock, path: &Path, on_battery: bool) -> std::io::Result<Self> {
        Self::every(lock, path, on_battery, SAVE_EVERY)
    }

    fn every(lock: Lock, path: &Path, on_battery: bool, save_every: Duration) -> std::io::Result<Self> {
        let shared = Arc::new(Shared::default());
        shared.battery.store(on_battery, Relaxed);
        let (theirs, file, steps) = (shared.clone(), progress_file(path), lock.puzzle().steps);
        let thread = std::thread::Builder::new().name("safety unlock".to_owned()).spawn(move || {
            system::gentle_thread();
            let end = run(&lock, &file, &theirs, save_every);
            system::stay_awake(false);
            *theirs.end.lock().unwrap_or_else(PoisonError::into_inner) = end;
        })?;
        Ok(Self {
            shared,
            steps,
            thread: Some(thread),
        })
    }

    pub fn set_on_battery(&self, on: bool) {
        self.shared.battery.store(on, Relaxed);
    }

    /// Stopped by the battery, until the power is back.
    pub fn waiting(&self) -> bool {
        self.shared.waiting.load(Relaxed)
    }

    /// The last progress could not be written.
    pub fn unsaved(&self) -> bool {
        self.shared.unsaved.load(Relaxed)
    }

    pub fn part(&self) -> f64 {
        self.shared.done.load(Relaxed) as f64 / self.steps as f64
    }

    /// Seconds left at this computer's speed, once it is known.
    pub fn left(&self) -> Option<u64> {
        let left = self.steps.saturating_sub(self.shared.done.load(Relaxed));
        left.checked_div(self.shared.speed.load(Relaxed))
    }

    pub fn end(&self) -> Option<End> {
        self.shared.end.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// `None`: stopped before the end.
fn run(lock: &Lock, file: &Path, shared: &Shared, save_every: Duration) -> Option<End> {
    let puzzle = lock.puzzle();
    let mut found = furthest(file, lock);
    for _ in 0..TRIES {
        if found.is_ok() || shared.stop.load(Relaxed) {
            break;
        }
        std::thread::sleep(TRY_AGAIN);
        found = furthest(file, lock);
    }
    let Ok(resumed) = found else {
        return Some(End::Lost);
    };
    let Some(mut solver) = resumed.or_else(|| Solver::new(&puzzle)) else {
        return Some(End::Refused(aurora_timelock::Error::Damaged));
    };
    // the last state the check found right: where to go back to
    let mut good = solver.progress()?;
    let (mut faults, mut saved) = (0, Instant::now());
    let (mut since, mut counted) = (Instant::now(), solver.done());
    loop {
        shared.done.store(solver.done(), Relaxed);
        let stop = shared.stop.load(Relaxed);
        let waiting = !stop && system::on_battery() && !shared.battery.load(Relaxed);
        // on the way into a pause, what is done is kept too
        let pausing = waiting && !shared.waiting.swap(waiting, Relaxed);
        if stop || pausing || solver.finished() || saved.elapsed() >= save_every {
            saved = Instant::now();
            if solver.right() {
                good = solver.progress()?;
                faults = 0;
                shared.unsaved.store(write_progress(file, lock, good.clone()).is_err(), Relaxed);
            } else {
                faults += 1;
                if faults == MAX_FAULTS {
                    return Some(End::Faulty);
                }
                solver = Solver::resume(&puzzle, &good)?;
                counted = solver.done();
                since = Instant::now();
                continue;
            }
        }
        if let Some(answer) = solver.answer() {
            return Some(lock.open_by_puzzle(&answer).map_or_else(End::Refused, End::Open));
        }
        if stop {
            return None;
        }
        system::stay_awake(!waiting);
        if waiting {
            std::thread::sleep(Duration::from_millis(500));
            since = Instant::now();
            counted = solver.done();
            continue;
        }
        shared.waiting.store(false, Relaxed);
        solver.run(TURN);
        // the speed of the last seconds: other programs come and go
        let measured = since.elapsed();
        if measured >= Duration::from_secs(4) {
            let speed = (solver.done() - counted) as f64 / measured.as_secs_f64();
            shared.speed.store(speed as u64, Relaxed);
            since = Instant::now();
            counted = solver.done();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_timelock::{Rules, puzzle};

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("aurora-unlock-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A lock of the shortest kind there is: a day of work.
    fn lock() -> Lock {
        let rules = Rules {
            name: String::new(),
            now: 1_800_000_000,
            opens: 1_800_000_100,
            earliest: None,
            safety_hours: 24,
            keyholder: None,
        };
        Lock::make("text", &rules).unwrap()
    }

    #[test]
    fn work_that_stops_goes_on_where_it_was() {
        let folder = folder("resume");
        let (lock, path) = (lock(), folder.join("a.heartlock"));
        let mut before = 0.0;
        for _ in 0..3 {
            let work = Work::start(lock.clone(), &path, true).unwrap();
            while work.part() <= before {
                std::thread::sleep(Duration::from_millis(5));
            }
            drop(work);
            let part = saved_part(&lock, &path).unwrap();
            assert!(part > before, "{part} after {before}");
            before = part;
        }
        // another lock does not take it, nor its place
        let other = self::lock();
        assert_eq!(saved_part(&other, &path), Err(Lost));
        let work = Work::start(other.clone(), &path, true).unwrap();
        let end = loop {
            match work.end() {
                Some(end) => break end,
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        assert!(matches!(end, End::Lost));
        assert_eq!(saved_part(&lock, &path), Ok(before));
        // until the user says so, and even then it is not deleted
        start_over(&path).unwrap();
        assert_eq!(saved_part(&other, &path), Ok(0.0));
        let aside = |number| progress_file(&path).with_extension(format!("heartprogress-damaged-{number}"));
        assert!(aside(1).is_file() && aside(2).is_file(), "both saves are still there");
        let kept = saved(&aside(2), &lock).unwrap().unwrap();
        assert_eq!(kept.done() as f64 / lock.puzzle().steps as f64, before);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_progress_leaves_the_one_before_and_never_a_silent_start() {
        let folder = folder("damaged");
        let (lock, path) = (lock(), folder.join("a.heartlock"));
        let file = progress_file(&path);
        assert_eq!(saved_part(&lock, &path), Ok(0.0), "nothing yet");
        let mut solver = Solver::new(&lock.puzzle()).unwrap();
        let mut save = |steps| {
            solver.run(steps);
            write_progress(&file, &lock, solver.progress().unwrap()).unwrap();
            (solver.progress().unwrap(), saved_part(&lock, &path).unwrap())
        };
        let (first, first_part) = save(1_000);
        let (mut wrong, second_part) = save(1_000);
        assert!(second_part > first_part);
        // less than what is there does not take its place
        write_progress(&file, &lock, first).unwrap();
        assert_eq!(saved_part(&lock, &path), Ok(second_part));
        // damaged: the one before is used, then kept
        wrong.value[9] ^= 1;
        let damaged = Saved {
            format: FORMAT.to_owned(),
            version: 1,
            lock: lock.number(),
            progress: wrong,
        };
        let whole = std::fs::read(&file).unwrap();
        for bytes in [serde_json::to_vec(&damaged).unwrap(), vec![], b"{}".to_vec(), vec![b'['; 100_000]] {
            std::fs::write(&file, bytes).unwrap();
            assert_eq!(saved_part(&lock, &path), Ok(first_part));
        }
        write_progress(&file, &lock, solver.progress().unwrap()).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), whole);
        assert_eq!(saved_part(&lock, &path), Ok(second_part));
        // both of them: it says so
        std::fs::write(&file, "x").unwrap();
        std::fs::write(before(&file), "x").unwrap();
        assert_eq!(saved_part(&lock, &path), Err(Lost));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn it_saves_as_it_goes_and_tells_when_it_cannot() {
        let folder = folder("save");
        let (lock, path) = (lock(), folder.join("a.heartlock"));
        let work = Work::every(lock.clone(), &path, true, Duration::from_millis(50)).unwrap();
        while saved_part(&lock, &path) == Ok(0.0) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!work.unsaved() && work.end().is_none());
        drop(work);
        let nowhere = folder.join("missing").join("a.heartlock");
        let work = Work::every(lock, &nowhere, true, Duration::from_millis(50)).unwrap();
        while !work.unsaved() {
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(work);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The speed the format counts on, against this computer's: `cargo test
    /// --workspace speed_of_this_computer -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measure of ten seconds"]
    fn speed_of_this_computer() {
        let mut solver = Solver::new(&lock().puzzle()).unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            solver.run(TURN);
        }
        let speed = solver.done() as f64 / start.elapsed().as_secs_f64();
        println!("{speed:.0} steps a second, {:.2} of the format's", speed / puzzle::SPEED as f64);
    }
}
