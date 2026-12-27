//! The secrets of Time lock in the computer's password store (Windows'
//! Credential Manager, the Keychain, the Secret Service): the viewer and the
//! Unlocker find the same ones. Never on the frame: the store may ask the user
//! to unlock it first. The demo (`AURORA_DEMO`) never touches it.

use crate::keyholder::Secret;
use zeroize::Zeroizing;

/// An entry of the store: service, account.
pub type Entry = (&'static str, &'static str);
/// The secret half of this user's keyholder card.
pub const KEYHOLDER: Entry = ("Heartcore Viewer keyholder", "time lock card v1");
/// What the answers to this computer's requests are encrypted to.
pub const ASKER: Entry = ("Heartcore Viewer keyholder", "time lock requests v1");

/// The store did not answer, or what it holds is damaged.
#[derive(Debug, PartialEq, Eq)]
pub struct Unread;

fn demo() -> bool {
    std::env::var_os("AURORA_DEMO").is_some()
}

fn open((service, account): Entry) -> Result<keyring::Entry, keyring::Error> {
    keyring::Entry::new(service, account)
}

/// The secret of an entry, if there is one. An error is not "none": a new
/// secret would take the place of the one that could not be read.
pub fn load(entry: Entry) -> Result<Option<Secret>, Unread> {
    if demo() {
        return Ok(None);
    }
    match open(entry).and_then(|entry| entry.get_password()) {
        Ok(line) => Secret::read(&Zeroizing::new(line)).map(Some).ok_or(Unread),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => {
            log::warn!("time lock: a secret of the password store could not be read ({error})");
            Err(Unread)
        }
    }
}

/// Keep a secret, in place of the one there was, and read it back; `false`
/// when the store did not take it. The demo's lasts as long as it runs.
pub fn keep(entry: Entry, secret: &Secret) -> bool {
    if demo() {
        return true;
    }
    let kept = open(entry).and_then(|entry| {
        entry.set_password(&secret.line())?;
        entry.get_password().map(Zeroizing::new)
    });
    match kept {
        Ok(line) => *line == *secret.line(),
        Err(error) => {
            log::warn!("time lock: a secret was not kept in the password store ({error})");
            false
        }
    }
}

/// The secret that reads the answers to this computer's requests.
#[derive(Clone)]
pub struct Asker {
    pub secret: Secret,
    /// The store has it: an answer can come after a restart. Otherwise it
    /// lasts as long as the program.
    pub kept: bool,
}

impl Asker {
    /// This computer's, made at its first request. `None`: the system gave no
    /// random numbers.
    pub fn of_this_computer() -> Option<Self> {
        let there = load(ASKER);
        if let Ok(Some(secret)) = there {
            return Some(Self { secret, kept: true });
        }
        let secret = Secret::make()?;
        let kept = there.is_ok() && keep(ASKER, &secret);
        Some(Self { secret, kept })
    }
}
