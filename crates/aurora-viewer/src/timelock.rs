//! The time locks this viewer knows (docs/TIMELOCK.md): a second copy of each
//! locked file in the configuration folder, with a small list beside them of
//! where the user saved their own. Locked files only, never a text.
//!
//! Everything here reads or writes files: never on the frame.

use aurora_timelock::{EXTENSION, Lock, file::MAX_FILE, keyholder::Secret, words};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

const LIST: &str = "list.json";
/// The credential store's entry of the keyholder's secret (service, account).
pub const STORE_ENTRY: (&str, &str) = ("Heartcore Viewer keyholder", "time lock card v1");

/// What the list remembers of a lock, beside its copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// Where the user saved it.
    pub file: Option<PathBuf>,
    /// Its name, for a lock whose files are gone.
    pub name: String,
    /// It was opened here.
    pub opened: bool,
    /// The notification that it is ready was shown.
    pub told: bool,
}

/// A lock of the list.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Its number: its copy's file name.
    pub number: String,
    /// `None`: neither the copy nor the user's file is there.
    pub lock: Option<Lock>,
    pub note: Note,
}

impl Entry {
    /// What the list shows: its name, else its date.
    pub fn title(&self) -> String {
        if !self.note.name.is_empty() {
            return self.note.name.clone();
        }
        self.lock
            .as_ref()
            .map_or_else(|| self.number.clone(), |lock| words::date(lock.opens()))
    }

    /// Whether its date has come and it was not opened yet.
    pub fn ready(&self, now: u64) -> bool {
        !self.note.opened && self.lock.as_ref().is_some_and(|lock| lock.opens() <= now)
    }
}

pub fn folder() -> PathBuf {
    crate::settings::config_dir().join("locks")
}

pub fn copy_of(folder: &Path, number: &str) -> PathBuf {
    folder.join(number).with_extension(EXTENSION)
}

/// Read a lock's file, or say why not.
pub fn read(path: &Path) -> Result<Lock, &'static str> {
    let bytes = || -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        // one byte more than a lock may have, never a whole film
        std::fs::File::open(path)?.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = bytes().map_err(|_| aurora_i18n::tr!("timelock-error-unreadable"))?;
    Lock::read(&bytes).map_err(words::refusal)
}

/// Write a lock and read it back: its text is only forgotten after that.
pub fn write(path: &Path, lock: &Lock) -> io::Result<()> {
    let bytes = lock.write();
    crate::atomic_file::write(path, bytes.as_bytes())?;
    if std::fs::read(path)? != bytes.as_bytes() {
        return Err(io::Error::other("the file read back is not the one written"));
    }
    Ok(())
}

fn notes(folder: &Path) -> BTreeMap<String, Note> {
    let bytes = std::fs::read(folder.join(LIST)).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

/// Change the list, read again first: another viewer may have changed it.
fn change(folder: &Path, change: impl FnOnce(&mut BTreeMap<String, Note>)) -> io::Result<()> {
    // one thread of this viewer at a time
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let mut list = notes(folder);
    change(&mut list);
    crate::atomic_file::write(&folder.join(LIST), &serde_json::to_vec_pretty(&list)?)
}

/// Keep a second copy of a lock, and where the user's own is.
pub fn keep(folder: &Path, lock: &Lock, file: Option<PathBuf>) -> io::Result<Entry> {
    std::fs::create_dir_all(folder)?;
    let number = lock.number();
    write(&copy_of(folder, &number), lock)?;
    let mut note = Note::default();
    change(folder, |list| {
        let kept = list.entry(number.clone()).or_default();
        kept.name = lock.name().to_owned();
        kept.file = file.or(kept.file.take());
        note = kept.clone();
    })?;
    Ok(Entry {
        number,
        lock: Some(lock.clone()),
        note,
    })
}

/// Remember something about a lock that is still in the list.
pub fn note(folder: &Path, number: &str, set: impl FnOnce(&mut Note)) -> io::Result<()> {
    change(folder, |list| {
        if let Some(note) = list.get_mut(number) {
            set(note);
        }
    })
}

/// Take a lock out of the list, with the viewer's copy. The user's own file
/// is theirs: it stays.
pub fn forget(folder: &Path, number: &str) -> io::Result<()> {
    let copy = copy_of(folder, number);
    // with the Unlocker's progress on that copy
    for file in [copy.with_extension("heartprogress"), copy] {
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    change(folder, |list| {
        list.remove(number);
    })
}

/// Every lock, the next to open first. A copy that is gone comes back from
/// the user's file, and a copy the list lost is listed again.
pub fn list(folder: &Path) -> Vec<Entry> {
    let mut notes = notes(folder);
    let copies = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    for path in copies.filter(|path| path.extension().is_some_and(|end| end == EXTENSION)) {
        if let Some(number) = path.file_stem().and_then(|name| name.to_str()) {
            notes.entry(number.to_owned()).or_default();
        }
    }
    let mut entries: Vec<Entry> = notes
        .into_iter()
        .map(|(number, mut note)| {
            let right = |lock: &Lock| lock.number() == number;
            let copy = read(&copy_of(folder, &number)).ok().filter(right);
            let lock = copy.or_else(|| {
                let lock = read(note.file.as_ref()?).ok().filter(right)?;
                if let Err(error) = write(&copy_of(folder, &number), &lock) {
                    log::warn!("time lock: a second copy could not be written again ({error})");
                }
                Some(lock)
            });
            if let Some(lock) = &lock {
                lock.name().clone_into(&mut note.name);
            }
            Entry { number, lock, note }
        })
        .collect();
    entries.sort_by_key(|entry| entry.lock.as_ref().map_or(u64::MAX, Lock::opens));
    entries
}

/// Neither the unit tests nor the demo touch the user's own secret.
fn store() -> Option<keyring::Entry> {
    if cfg!(test) || std::env::var_os("AURORA_DEMO").is_some() {
        return None;
    }
    keyring::Entry::new(STORE_ENTRY.0, STORE_ENTRY.1)
        .map_err(|error| log::warn!("time lock: credential store unavailable ({error})"))
        .ok()
}

/// The keyholder's secret of this computer, if there is one. The store may
/// ask the user to unlock it first. An error is not "none": a new card would
/// take the place of the one that could not be read.
pub fn load_secret() -> Result<Option<Secret>, ()> {
    let Some(entry) = store() else {
        return if std::env::var_os("AURORA_DEMO").is_some() {
            Ok(None)
        } else {
            Err(())
        };
    };
    match entry.get_password() {
        Ok(line) => Secret::read(&zeroize::Zeroizing::new(line)).map(Some).ok_or(()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => {
            log::warn!("time lock: the keyholder's secret could not be read ({error})");
            Err(())
        }
    }
}

/// Keep a secret, in place of the one there was; `false` when the store did
/// not take it.
pub fn store_secret(secret: &Secret) -> bool {
    let Some(entry) = store() else {
        // the demo's, for as long as it runs
        return std::env::var_os("AURORA_DEMO").is_some();
    };
    let kept = entry
        .set_password(&secret.line())
        .and_then(|()| entry.get_password())
        .map(zeroize::Zeroizing::new);
    match kept {
        Ok(line) => *line == *secret.line(),
        Err(error) => {
            log::warn!("time lock: the keyholder's secret was not kept ({error})");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aurora_timelock::Rules;

    struct Temporary(PathBuf);

    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temporary() -> Temporary {
        let folder = std::env::temp_dir().join(format!("aurora-locks-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        Temporary(folder)
    }

    fn lock(name: &str, wait: u64) -> Lock {
        let rules = Rules {
            name: name.to_owned(),
            now: 1_800_000_000,
            opens: 1_800_000_000 + wait,
            safety_hours: 24,
            keyholder: None,
        };
        Lock::make("very secret", &rules).unwrap()
    }

    #[test]
    fn a_kept_lock_is_listed_with_where_the_user_saved_it() {
        let folder = temporary();
        let (late, soon) = (lock("late", 9_000), lock("soon", 90));
        let file = folder.0.join("mine.heartlock");
        keep(&folder.0.join("locks"), &late, Some(file.clone())).unwrap();
        keep(&folder.0.join("locks"), &soon, None).unwrap();
        let entries = list(&folder.0.join("locks"));
        let titles: Vec<_> = entries.iter().map(Entry::title).collect();
        assert_eq!(titles, ["soon", "late"]);
        assert_eq!(entries[1].note.file, Some(file));
        assert!(entries[0].ready(1_800_000_093) && !entries[1].ready(1_800_000_093));
        for file in std::fs::read_dir(folder.0.join("locks")).unwrap().flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap();
            assert!(!text.contains("very secret"));
        }
    }

    #[test]
    fn a_lost_copy_comes_back_and_a_lost_lock_says_so() {
        let folder = temporary();
        let (locks, mine) = (folder.0.join("locks"), folder.0.join("mine.heartlock"));
        let lock = lock("a", 90);
        write(&mine, &lock).unwrap();
        keep(&locks, &lock, Some(mine.clone())).unwrap();
        std::fs::remove_file(copy_of(&locks, &lock.number())).unwrap();
        assert!(list(&locks)[0].lock.is_some());
        assert!(copy_of(&locks, &lock.number()).exists());
        // kept again without a place: the known one stays
        keep(&locks, &lock, None).unwrap();
        assert_eq!(list(&locks)[0].note.file, Some(mine.clone()));
        std::fs::remove_file(copy_of(&locks, &lock.number())).unwrap();
        std::fs::remove_file(mine).unwrap();
        let entry = &list(&locks)[0];
        assert!(entry.lock.is_none() && !entry.ready(u64::MAX));
        assert_eq!(entry.title(), "a");
    }

    #[test]
    fn a_forgotten_lock_leaves_the_users_file() {
        let folder = temporary();
        let (locks, mine) = (folder.0.join("locks"), folder.0.join("mine.heartlock"));
        let lock = lock("a", 90);
        write(&mine, &lock).unwrap();
        keep(&locks, &lock, Some(mine.clone())).unwrap();
        note(&locks, &lock.number(), |note| note.opened = true).unwrap();
        assert!(list(&locks)[0].note.opened);
        forget(&locks, &lock.number()).unwrap();
        assert!(list(&locks).is_empty() && mine.exists());
        forget(&locks, &lock.number()).unwrap();
        note(&locks, &lock.number(), |note| note.opened = true).unwrap();
        assert!(list(&locks).is_empty(), "a note alone brings nothing back");
    }

    #[test]
    fn a_folder_of_other_files_lists_nothing_wrong() {
        let folder = temporary();
        assert!(list(&folder.0.join("nowhere")).is_empty());
        std::fs::write(folder.0.join(LIST), b"{ not json").unwrap();
        std::fs::write(folder.0.join("notes.txt"), b"x").unwrap();
        assert!(list(&folder.0).is_empty());
        // another lock under a wrong number is not that lock
        write(&copy_of(&folder.0, "00ff"), &lock("a", 90)).unwrap();
        assert!(list(&folder.0)[0].lock.is_none());
        assert!(read(&folder.0.join("notes.txt")).is_err());
    }
}
