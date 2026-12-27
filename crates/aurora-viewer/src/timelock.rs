//! The time locks this viewer knows (docs/TIMELOCK.md): a second copy of each
//! locked file in the configuration folder, with a small list beside them of
//! where the user saved their own. Locked files only, never a text.
//!
//! Everything here reads or writes files: never on the frame.

use aurora_timelock::{
    EXTENSION, Lock,
    beacon::{Signature, time_of},
    file::MAX_FILE,
    keyholder::Secret,
    net, words,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

const LIST: &str = "list.json";
/// The check number of the keyholder's card whose backup was saved.
const BACKUP: &str = "backup.txt";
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
    /// The last round whose key was tried on a random date.
    pub tried: u64,
    /// The round that opens it, once its key was found.
    pub found: Option<u64>,
    /// That key, which the network makes public at the date: with it the lock
    /// opens without the internet, and even if the network is gone one day.
    pub key: Option<String>,
}

impl Note {
    /// Keep the key of its date.
    pub fn keep_key(&mut self, (round, key): net::Found) {
        (self.found, self.key) = (Some(round), Some(net::written(&key)));
    }
}

/// A lock of the list.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Its number: its copy's file name.
    pub number: String,
    /// `None`: neither the copy nor the user's file is there.
    pub lock: Option<Lock>,
    pub note: Note,
    /// The user's own file is there and whole, when it was last looked at.
    pub own: bool,
}

impl Entry {
    /// Look at the user's own file again. Reads it: never on the frame.
    pub fn own_is_whole(&self) -> bool {
        own_is_whole(self.note.file.as_deref(), &self.number)
    }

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
        !self.note.opened && self.opens_now(now)
    }

    /// Whether it opens now, for certain: a random date says so once its key is
    /// found, or at its last moment.
    pub fn opens_now(&self, now: u64) -> bool {
        self.note.found.is_some() || self.lock.as_ref().is_some_and(|lock| lock.opens() <= now)
    }

    /// Whether it may open now, for all that can be known.
    pub fn may_open(&self, now: u64) -> bool {
        self.opens_now(now) || self.lock.as_ref().and_then(Lock::earliest).is_some_and(|earliest| earliest <= now)
    }

    /// The key kept from its date, if it is there and opens this lock.
    pub fn key(&self) -> Option<Signature> {
        let key = net::signature(self.note.key.as_ref()?)?;
        self.lock.as_ref()?.fits(&key).then_some(key)
    }

    /// Whether its key is not kept yet and its date, or a moment of its random
    /// date that was not tried, has passed.
    pub fn wants_key(&self, now: u64) -> bool {
        let next = self.lock.as_ref().and_then(|lock| lock.round_after(self.note.tried));
        self.note.key.is_none() && next.is_some_and(|round| time_of(round) <= now)
    }

    /// The round after which its key is looked for.
    pub fn after(&self, now: u64) -> u64 {
        match self.note.found {
            Some(round) => round.saturating_sub(1),
            // it is among them: none is left out
            None if self.opens_now(now) => 0,
            None => self.note.tried,
        }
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

/// The lock with this number in a file.
fn numbered(path: &Path, number: &str) -> Option<Lock> {
    read(path).ok().filter(|lock| lock.number() == number)
}

fn own_is_whole(file: Option<&Path>, number: &str) -> bool {
    file.and_then(|file| numbered(file, number)).is_some_and(|lock| lock.intact())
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

/// Keep a second copy of a lock, and where the user's own is. The copy there
/// is stays unless this lock is the better one: another file under its number
/// is damaged, or was made to take its place.
pub fn keep(folder: &Path, lock: &Lock, file: Option<PathBuf>) -> io::Result<Entry> {
    std::fs::create_dir_all(folder)?;
    let number = lock.number();
    let copy = copy_of(folder, &number);
    let there = numbered(&copy, &number).filter(|there| there.intact() || !lock.intact());
    let same = there.as_ref().is_none_or(|there| there.write() == lock.write());
    let lock = match there {
        Some(there) => there,
        None => {
            write(&copy, lock)?;
            lock.clone()
        }
    };
    let file = file.filter(|_| same);
    let mut note = Note::default();
    change(folder, |list| {
        let kept = list.entry(number.clone()).or_default();
        kept.name = lock.name().to_owned();
        kept.file = file.or(kept.file.take());
        note = kept.clone();
    })?;
    Ok(Entry {
        own: own_is_whole(note.file.as_deref(), &number),
        number,
        lock: Some(lock),
        note,
    })
}

/// Remember something about a lock that is still in the list, or whose copy
/// is: the list alone may have been lost.
pub fn note(folder: &Path, number: &str, set: impl FnOnce(&mut Note)) -> io::Result<()> {
    change(folder, |list| {
        if list.contains_key(number) || copy_of(folder, number).is_file() {
            set(list.entry(number.to_owned()).or_default());
        }
    })
}

/// Take a lock out of the list, with the viewer's copy. The user's own file
/// is theirs: it stays.
pub fn forget(folder: &Path, number: &str) -> io::Result<()> {
    // with the Unlocker's files on that copy
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    for file in files.filter(|path| path.file_stem().is_some_and(|name| name == number)) {
        match std::fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    change(folder, |list| {
        list.remove(number);
    })
}

/// Every lock, the next to open first. A copy that is gone or damaged comes
/// back from the user's file, and a copy the list lost is listed again.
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
            let copy = numbered(&copy_of(folder, &number), &number);
            let mine = note.file.as_ref().and_then(|file| numbered(file, &number));
            let own = mine.as_ref().is_some_and(Lock::intact);
            let lock = match (copy, mine) {
                (Some(copy), _) if copy.intact() || !own => Some(copy),
                (_, Some(mine)) => {
                    if let Err(error) = write(&copy_of(folder, &number), &mine) {
                        log::warn!("time lock: a second copy could not be written again ({error})");
                    }
                    Some(mine)
                }
                (copy, None) => copy,
            };
            if let Some(lock) = &lock {
                lock.name().clone_into(&mut note.name);
            }
            Entry { number, lock, note, own }
        })
        .collect();
    entries.sort_by_key(|entry| entry.lock.as_ref().map_or(u64::MAX, Lock::opens));
    entries
}

/// Write the backup of a keyholder's secret, read it back, and remember that
/// this card has one.
pub fn save_backup(folder: &Path, secret: &Secret, place: &Path) -> io::Result<()> {
    crate::atomic_file::write(place, secret.line().as_bytes())?;
    let line = zeroize::Zeroizing::new(std::fs::read_to_string(place)?);
    if Secret::read(&line).and_then(|read| read.card()) != secret.card() {
        return Err(io::Error::other("the backup read back is not the one written"));
    }
    note_backup(folder, secret)
}

/// Remember that a card has a backup.
pub fn note_backup(folder: &Path, secret: &Secret) -> io::Result<()> {
    let card = secret.card().ok_or(io::ErrorKind::InvalidData)?;
    std::fs::create_dir_all(folder)?;
    crate::atomic_file::write(&folder.join(BACKUP), card.check_number().as_bytes())
}

/// Whether a backup of this card was saved from here.
pub fn backed_up(folder: &Path, secret: &Secret) -> bool {
    let number = std::fs::read_to_string(folder.join(BACKUP)).ok();
    number.is_some() && number == secret.card().map(|card| card.check_number())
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
            earliest: None,
            safety_hours: 24,
            keyholder: None,
        };
        Lock::make("very secret", &rules).unwrap()
    }

    #[test]
    fn a_random_date_is_ready_once_its_key_is_found_or_at_its_last_moment() {
        let now = 1_800_000_000;
        let rules = Rules {
            name: String::new(),
            now,
            opens: now + 3_600,
            earliest: Some(now + 600),
            safety_hours: 24,
            keyholder: None,
        };
        let lock = Lock::make("very secret", &rules).unwrap();
        let first = lock.round_after(0).unwrap();
        let mut entry = Entry {
            number: lock.number(),
            lock: Some(lock),
            note: Note::default(),
            own: false,
        };
        assert!(!entry.may_open(now + 599) && !entry.wants_key(now + 599));
        assert!(entry.may_open(now + 900) && entry.wants_key(now + 900) && !entry.ready(now + 900));
        assert!(entry.ready(now + 3_603));
        assert_eq!(entry.after(now + 3_603), 0);
        // tried: not again before the next moment
        entry.note.tried = first;
        assert!(!entry.wants_key(time_of(first)) && entry.wants_key(now + 900));
        assert_eq!(entry.after(now + 900), first);
        // every moment tried, and none fits: a damaged lock is not asked for again
        entry.note.tried = u64::MAX;
        assert!(!entry.wants_key(u64::MAX));
        entry.note.tried = first;
        entry.note.keep_key((first + 10, [7; 48]));
        assert!(entry.ready(now + 900) && !entry.wants_key(now + 900));
        assert_eq!(entry.after(now + 900), first + 9);
        entry.note.opened = true;
        assert!(!entry.ready(now + 900));
    }

    #[test]
    fn the_key_of_a_date_is_kept_and_only_a_right_one_is_used() {
        let folder = temporary();
        let lock = Lock::read(include_bytes!("../../aurora-timelock/tests/files/version-1.heartlock")).unwrap();
        let mut entry = keep(&folder.0, &lock, None).unwrap();
        assert!(!entry.wants_key(lock.opens() - 1) && entry.wants_key(lock.opens()));
        // the network's key of that date, as the test of the file gives it
        let key = "967a869488cdf89ae30b1f3f19b2a72507e466171fb0f30d77b38930469a859f2ebe0e4b3c2ac1c729e6c8db6f46d0b6";
        let found = (lock.round_after(0).unwrap(), net::signature(key).unwrap());
        note(&folder.0, &entry.number, |note| note.keep_key(found)).unwrap();
        entry = list(&folder.0).remove(0);
        assert!(!entry.wants_key(lock.opens()));
        assert!(
            lock.open_by_date(&entry.key().unwrap())
                .unwrap()
                .text
                .starts_with("The text of the test.")
        );
        for wrong in ["", "00", &key.replace('9', "8")] {
            entry.note.key = Some(wrong.to_owned());
            assert!(entry.key().is_none());
        }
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
    fn a_lock_of_a_lost_list_is_remembered_again() {
        let folder = temporary();
        let lock = lock("a", 90);
        keep(&folder.0, &lock, None).unwrap();
        std::fs::remove_file(folder.0.join(LIST)).unwrap();
        note(&folder.0, &lock.number(), |note| note.told = true).unwrap();
        assert!(list(&folder.0)[0].note.told);
    }

    /// A lock with one letter of its encrypted text changed.
    fn damaged(lock: &Lock) -> Vec<u8> {
        let mut bytes = lock.write().into_bytes();
        let at = bytes.windows(7).rposition(|part| part == b"\"text\":").unwrap() + 40;
        bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
        assert!(!Lock::read(&bytes).unwrap().intact());
        bytes
    }

    #[test]
    fn a_damaged_file_never_takes_the_place_of_a_whole_one() {
        let folder = temporary();
        let (locks, mine) = (folder.0.join("locks"), folder.0.join("mine.heartlock"));
        let lock = lock("a", 90);
        let copy = copy_of(&locks, &lock.number());
        write(&mine, &lock).unwrap();
        assert!(keep(&locks, &lock, Some(mine.clone())).unwrap().own);
        // the copy is damaged: the user's own file repairs it
        std::fs::write(&copy, damaged(&lock)).unwrap();
        assert!(list(&locks)[0].lock.as_ref().unwrap().intact());
        assert_eq!(std::fs::read(&copy).unwrap(), lock.write().as_bytes());
        // the user's own is damaged: the copy stays, and the list knows
        std::fs::write(&mine, damaged(&lock)).unwrap();
        let entry = &list(&locks)[0];
        assert!(entry.lock.as_ref().unwrap().intact() && !entry.own && !entry.own_is_whole());
        // added again: it does not replace the copy
        let bad = read(&mine).unwrap();
        let elsewhere = folder.0.join("elsewhere.heartlock");
        let kept = keep(&locks, &bad, Some(elsewhere)).unwrap();
        assert!(kept.lock.unwrap().intact() && kept.note.file == Some(mine));
        assert_eq!(std::fs::read(&copy).unwrap(), lock.write().as_bytes());
        // a whole one replaces a damaged copy
        std::fs::write(&copy, damaged(&lock)).unwrap();
        keep(&locks, &lock, None).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), lock.write().as_bytes());
    }

    #[test]
    fn a_card_has_a_backup_once_it_is_saved_and_a_new_card_has_none() {
        let folder = temporary();
        let (locks, place) = (folder.0.join("locks"), folder.0.join("backup of mine.txt"));
        let (secret, other) = (Secret::make().unwrap(), Secret::make().unwrap());
        assert!(!backed_up(&locks, &secret));
        assert!(save_backup(&locks, &secret, &folder.0.join("missing").join("a.txt")).is_err());
        assert!(!backed_up(&locks, &secret));
        save_backup(&locks, &secret, &place).unwrap();
        assert!(backed_up(&locks, &secret) && !backed_up(&locks, &other));
        let again = Secret::read(&std::fs::read_to_string(&place).unwrap()).unwrap();
        assert_eq!(again.card(), secret.card());
        assert!(list(&locks).is_empty(), "it is not a lock");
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
        std::fs::write(copy_of(&locks, &lock.number()).with_extension("heartprogress"), b"x").unwrap();
        forget(&locks, &lock.number()).unwrap();
        assert!(list(&locks).is_empty() && mine.exists());
        assert_eq!(std::fs::read_dir(&locks).unwrap().count(), 1, "only the list");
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
