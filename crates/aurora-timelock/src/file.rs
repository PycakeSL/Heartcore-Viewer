//! A lock's file (docs/TIMELOCK.md, section 11): readable JSON around the
//! encrypted text. Read as hostile: sizes and numbers are bounded before use.

use crate::{
    LONGEST, MAX_TEXT, SHORTEST, beacon,
    keyholder::{self, Card, Slot},
    puzzle::{self, Answer, Puzzle},
    seal::{self, Key, TAG},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const FORMAT: &str = "heartlock";
const VERSION: u32 = 1;
/// The largest file read.
pub const MAX_FILE: usize = 1024 * 1024;
/// The longest name, in characters.
pub const MAX_NAME: usize = 80;
/// The sizes a text is filled up to, so that the file's own does not tell
/// the length of a password.
const SIZES: [usize; 5] = [256, 1024, 4 * 1024, 16 * 1024, MAX_TEXT];

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("no text to lock")]
    Empty,
    #[error("the text is too long")]
    TooLong,
    #[error("the date is too close")]
    TooSoon,
    #[error("the date is more than a year away")]
    TooFar,
    #[error("not one of the lengths of the safety unlock")]
    Safety,
    #[error("not a lock, or a damaged one")]
    Damaged,
    #[error("a lock of a later version")]
    Version,
    #[error("this does not open the lock")]
    WrongKey,
    #[error("the system gave no random numbers")]
    System,
}

/// Binary fields: base 64.
pub(crate) mod base64 {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<T: AsRef<[u8]>, S: Serializer>(bytes: &T, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, T: TryFrom<Vec<u8>>, D: Deserializer<'de>>(from: D) -> Result<T, D::Error> {
        let bytes = STANDARD.decode(String::deserialize(from)?).map_err(D::Error::custom)?;
        T::try_from(bytes).map_err(|_| D::Error::custom("length"))
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct DatePart {
    chain: String,
    round: u64,
    #[serde(with = "base64")]
    seed: [u8; beacon::SEALED],
    #[serde(with = "base64")]
    key: [u8; 32 + TAG],
}

#[derive(Clone, Serialize, Deserialize)]
struct SafetyPart {
    hours: u32,
    steps: u64,
    #[serde(with = "base64")]
    n: Vec<u8>,
    #[serde(with = "base64")]
    start: Vec<u8>,
    #[serde(with = "base64")]
    check: [u8; 8],
    #[serde(with = "base64")]
    key: [u8; 32 + TAG],
}

#[derive(Clone, Serialize, Deserialize)]
struct KeyholderPart {
    #[serde(with = "base64")]
    card: [u8; 8],
    #[serde(with = "base64")]
    once: [u8; 32],
    #[serde(with = "base64")]
    key: [u8; 32 + TAG],
}

/// The file as it is written, its fields in this order.
#[derive(Clone, Serialize, Deserialize)]
struct Raw {
    format: String,
    version: u32,
    #[serde(with = "base64")]
    id: [u8; 16],
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    created: u64,
    opens: u64,
    date: DatePart,
    safety: SafetyPart,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keyholder: Option<KeyholderPart>,
    #[serde(with = "base64")]
    text: Vec<u8>,
    #[serde(with = "base64")]
    sum: [u8; 32],
}

/// What is read before the rest: a later version may have other fields.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

impl Raw {
    /// Every readable field, each with its length: what the encrypted text
    /// remembers of them.
    fn outside(&self) -> [u8; 32] {
        let safety = &self.safety;
        let (round, steps) = (self.date.round.to_be_bytes(), safety.steps.to_be_bytes());
        let (created, opens) = (self.created.to_be_bytes(), self.opens.to_be_bytes());
        let (version, hours) = (self.version.to_be_bytes(), safety.hours.to_be_bytes());
        let mut fields: Vec<&[u8]> = vec![self.format.as_bytes(), &version, &self.id, self.name.as_bytes(), &created, &opens];
        fields.extend::<[&[u8]; 4]>([self.date.chain.as_bytes(), &round, &self.date.seed, &self.date.key]);
        fields.extend::<[&[u8]; 6]>([&hours, &steps, &safety.n, &safety.start, &safety.check, &safety.key]);
        if let Some(part) = &self.keyholder {
            fields.extend::<[&[u8]; 3]>([&part.card, &part.once, &part.key]);
        }
        let lengths: Vec<_> = fields.iter().map(|field| (field.len() as u64).to_be_bytes()).collect();
        let parts: Vec<&[u8]> = lengths
            .iter()
            .zip(&fields)
            .flat_map(|(length, field)| [length.as_slice(), field])
            .collect();
        seal::sha256(&parts)
    }

    fn total(&self) -> [u8; 32] {
        seal::sha256(&[&self.outside(), &self.text])
    }
}

/// What the author chose.
pub struct Rules {
    pub name: String,
    /// The network's time now (`net::Network::now`), never the computer's.
    pub now: u64,
    pub opens: u64,
    /// One of `puzzle::HOURS`.
    pub safety_hours: u32,
    pub keyholder: Option<Card>,
}

/// A lock that opened.
pub struct Opened {
    pub text: Zeroizing<String>,
    /// Something readable in the file is not as it was written.
    pub changed: bool,
}

/// What the debug print of a lock that opened may show: never its text.
impl std::fmt::Debug for Opened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opened").field("changed", &self.changed).finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Lock(Raw);

impl std::fmt::Debug for Lock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Lock").field(&self.number()).finish()
    }
}

/// A name on one line, of a bounded length.
fn clean_name(name: &str) -> String {
    let line: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    line.trim().chars().take(MAX_NAME).collect::<String>().trim_end().to_owned()
}

const DATE_KEY: &str = "heartlock 1 date";
const SAFETY_KEY: &str = "heartlock 1 safety";

/// Text, its length in front, filled up to a round size.
fn inside(created: u64, opens: u64, outside: &[u8; 32], text: &str) -> Zeroizing<Vec<u8>> {
    let size = SIZES.into_iter().find(|size| text.len() <= *size).unwrap_or(text.len());
    let mut plain = Zeroizing::new(Vec::with_capacity(HEAD + size));
    plain.extend_from_slice(&created.to_be_bytes());
    plain.extend_from_slice(&opens.to_be_bytes());
    plain.extend_from_slice(outside);
    plain.extend_from_slice(&(text.len() as u32).to_be_bytes());
    plain.extend_from_slice(text.as_bytes());
    plain.resize(HEAD + size, 0);
    plain
}
const HEAD: usize = 8 + 8 + 32 + 4;

impl Lock {
    /// Lock `text`. Slow (it looks for two large primes): never on the frame.
    pub fn make(text: &str, rules: &Rules) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::Empty);
        }
        if text.len() > MAX_TEXT {
            return Err(Error::TooLong);
        }
        let round = beacon::round_at(rules.opens);
        // the time the file tells is the one its key appears at
        let (opens, wait) = (beacon::time_of(round), rules.opens.saturating_sub(rules.now));
        if wait < SHORTEST {
            return Err(Error::TooSoon);
        }
        if wait > LONGEST {
            return Err(Error::TooFar);
        }
        if !puzzle::HOURS.contains(&rules.safety_hours) {
            return Err(Error::Safety);
        }
        Self::with_steps(text, rules, round, opens, puzzle::steps(rules.safety_hours)).ok_or(Error::System)
    }

    fn with_steps(text: &str, rules: &Rules, round: u64, opens: u64, steps: u64) -> Option<Self> {
        let (id, file_key) = (seal::random::<16>()?, Key::new(seal::random()?));
        let seed = Zeroizing::new(seal::random::<16>()?);
        let (puzzle, answer) = Puzzle::make(steps)?;
        let wrap = |secret: &[u8], purpose| -> Option<[u8; 32 + TAG]> {
            seal::seal(&seal::derive(secret, &id, purpose)?, &id, file_key.as_slice())?
                .try_into()
                .ok()
        };
        let keyholder = match &rules.keyholder {
            Some(card) => {
                let slot = Slot::make(card, &id, opens, &file_key)?;
                Some(KeyholderPart {
                    card: slot.mark,
                    once: slot.once,
                    key: slot.key,
                })
            }
            None => None,
        };
        let mut raw = Raw {
            format: FORMAT.to_owned(),
            version: VERSION,
            id,
            name: clean_name(&rules.name),
            created: rules.now,
            opens,
            date: DatePart {
                chain: beacon::CHAIN.to_owned(),
                round,
                seed: beacon::encrypt(round, &seed)?,
                key: wrap(seed.as_slice(), DATE_KEY)?,
            },
            safety: SafetyPart {
                hours: rules.safety_hours,
                steps,
                key: wrap(&answer.0, SAFETY_KEY)?,
                n: puzzle.n,
                start: puzzle.start,
                check: puzzle.check.to_be_bytes(),
            },
            keyholder,
            text: Vec::new(),
            sum: [0; 32],
        };
        raw.text = seal::seal(&file_key, &id, &inside(raw.created, opens, &raw.outside(), text))?;
        raw.sum = raw.total();
        Some(Self(raw))
    }

    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_FILE {
            return Err(Error::Damaged);
        }
        let header: Header = serde_json::from_slice(bytes).map_err(|_| Error::Damaged)?;
        if header.format != FORMAT {
            return Err(Error::Damaged);
        }
        if header.version != VERSION {
            return Err(if header.version > VERSION { Error::Version } else { Error::Damaged });
        }
        let raw: Raw = serde_json::from_slice(bytes).map_err(|_| Error::Damaged)?;
        let lock = Self(raw);
        let raw = &lock.0;
        let sound = raw.date.chain == beacon::CHAIN
            && lock.puzzle().sound()
            && raw.safety.steps <= puzzle::steps(puzzle::HOURS[puzzle::HOURS.len() - 1])
            && raw.name.chars().count() <= MAX_NAME
            && raw.text.len() <= HEAD + MAX_TEXT + TAG;
        sound.then_some(lock).ok_or(Error::Damaged)
    }

    pub fn write(&self) -> String {
        // plain structs of numbers and strings: this cannot fail
        serde_json::to_string_pretty(&self.0).unwrap_or_default()
    }

    pub fn id(&self) -> &[u8; 16] {
        &self.0.id
    }

    /// The lock's number, as its file name in the viewer's folder.
    pub fn number(&self) -> String {
        self.0.id.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }

    pub fn created(&self) -> u64 {
        self.0.created
    }

    /// When the date opens it: read from the round, which is what counts.
    pub fn opens(&self) -> u64 {
        beacon::time_of(self.0.date.round)
    }

    /// The round whose signature opens it.
    pub fn round(&self) -> u64 {
        self.0.date.round
    }

    pub fn safety_hours(&self) -> u32 {
        self.0.safety.hours
    }

    /// The mark of its keyholder's card.
    pub fn keyholder(&self) -> Option<[u8; 8]> {
        self.0.keyholder.as_ref().map(|part| part.card)
    }

    /// Whether the readable part is as it was written, as far as the file
    /// itself can tell. Someone who changes it on purpose can hide that until
    /// it opens.
    pub fn intact(&self) -> bool {
        self.0.sum == self.0.total() && self.0.opens == self.opens()
    }

    pub fn puzzle(&self) -> Puzzle {
        let part = &self.0.safety;
        Puzzle {
            steps: part.steps,
            n: part.n.clone(),
            start: part.start.clone(),
            check: u64::from_be_bytes(part.check),
        }
    }

    /// What to send the keyholder.
    pub fn request(&self) -> Option<String> {
        let part = self.0.keyholder.as_ref()?;
        let slot = Slot {
            mark: part.card,
            once: part.once,
            key: part.key,
        };
        Some(slot.request(&self.0.id, self.0.opens))
    }

    /// Open it with the signature of its round.
    pub fn open_by_date(&self, signature: &beacon::Signature) -> Result<Opened, Error> {
        let part = &self.0.date;
        let seed = beacon::decrypt(&part.seed, signature).ok_or(Error::WrongKey)?;
        self.unwrap(seed.as_slice(), DATE_KEY, &part.key)
    }

    /// Open it with the safety unlock's answer.
    pub fn open_by_puzzle(&self, answer: &Answer) -> Result<Opened, Error> {
        self.unwrap(&answer.0, SAFETY_KEY, &self.0.safety.key)
    }

    /// Open it with the keyholder's answer.
    pub fn open_by_keyholder(&self, answer: &str) -> Result<Opened, Error> {
        self.open(&keyholder::file_key(&self.0.id, answer).ok_or(Error::WrongKey)?)
    }

    fn unwrap(&self, secret: &[u8], purpose: &str, sealed: &[u8]) -> Result<Opened, Error> {
        let key = seal::derive(secret, &self.0.id, purpose).ok_or(Error::System)?;
        self.open(&seal::open_key(&key, &self.0.id, sealed).ok_or(Error::WrongKey)?)
    }

    fn open(&self, file_key: &Key) -> Result<Opened, Error> {
        let raw = &self.0;
        let plain = seal::open(file_key, &raw.id, &raw.text).ok_or(Error::WrongKey)?;
        let read = || -> Option<Opened> {
            let (created, rest) = plain.split_first_chunk()?;
            let (opens, rest) = rest.split_first_chunk()?;
            let (outside, rest) = rest.split_first_chunk::<32>()?;
            let (length, rest) = rest.split_first_chunk()?;
            let text = std::str::from_utf8(rest.get(..u32::from_be_bytes(*length) as usize)?).ok()?;
            let same = *outside == raw.outside()
                && u64::from_be_bytes(*created) == raw.created
                && u64::from_be_bytes(*opens) == self.opens()
                && raw.sum == raw.total();
            Some(Opened {
                text: Zeroizing::new(text.to_owned()),
                changed: !same,
            })
        };
        read().ok_or(Error::Damaged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        beacon::tests::round_1000,
        keyholder::{Request, Secret},
        puzzle::Solver,
    };

    const NOW: u64 = 1_800_000_000;

    fn rules(wait: u64) -> Rules {
        Rules {
            name: "  my\nlock ".to_owned(),
            now: NOW,
            opens: NOW + wait,
            safety_hours: 24,
            keyholder: None,
        }
    }

    /// A lock to a round whose signature is known, with a puzzle of a moment.
    fn quick(text: &str, keyholder: Option<Card>) -> Lock {
        let rules = Rules { keyholder, ..rules(0) };
        Lock::with_steps(text, &rules, 1000, beacon::time_of(1000), 500).unwrap()
    }

    #[test]
    fn the_date_opens_a_lock_after_a_trip_through_its_file() {
        for text in ["é", "a line\nand another\0", &"x".repeat(MAX_TEXT)] {
            let file = quick(text, None).write();
            assert!(!file.contains(text) || text.len() < 3);
            let lock = Lock::read(file.as_bytes()).unwrap();
            assert!(lock.intact());
            let opened = lock.open_by_date(&round_1000()).unwrap();
            assert_eq!((opened.text.as_str(), opened.changed), (text, false));
        }
    }

    #[test]
    fn the_key_of_the_round_before_opens_nothing() {
        let lock = Lock::with_steps("text", &rules(0), 1001, beacon::time_of(1001), 1).unwrap();
        assert_eq!(lock.open_by_date(&round_1000()).unwrap_err(), Error::WrongKey);
    }

    #[test]
    fn the_safety_unlock_opens_it_without_the_network() {
        let lock = quick("text", None);
        let mut solver = Solver::new(&lock.puzzle()).unwrap();
        solver.run(u64::MAX);
        assert_eq!(*lock.open_by_puzzle(&solver.answer().unwrap()).unwrap().text, "text");
        let other = quick("text", None);
        assert_eq!(other.open_by_puzzle(&solver.answer().unwrap()).unwrap_err(), Error::WrongKey);
    }

    #[test]
    fn the_keyholder_opens_it_and_their_answer_opens_no_other() {
        let holder = Secret::make().unwrap();
        let lock = quick("text", holder.card());
        let lock = Lock::read(lock.write().as_bytes()).unwrap();
        let request = Request::read(&lock.request().unwrap()).unwrap();
        assert_eq!((request.id, request.opens), (*lock.id(), lock.opens()));
        let answer = holder.answer(&request).unwrap();
        assert_eq!(*lock.open_by_keyholder(&answer).unwrap().text, "text");
        assert_eq!(
            quick("text", holder.card()).open_by_keyholder(&answer).unwrap_err(),
            Error::WrongKey
        );
        assert_eq!(lock.open_by_keyholder("heartkey1-abc").unwrap_err(), Error::WrongKey);
        assert_eq!(quick("text", None).request(), None);
    }

    #[test]
    fn the_shortest_and_the_longest_time_are_kept() {
        let make = |wait| Lock::make("text", &rules(wait)).map(|lock| lock.opens());
        assert_eq!(make(SHORTEST - 1).unwrap_err(), Error::TooSoon);
        assert_eq!(make(LONGEST + 1).unwrap_err(), Error::TooFar);
        for wait in [SHORTEST, LONGEST] {
            assert!((NOW + wait..NOW + wait + 3).contains(&make(wait).unwrap()));
        }
        let earlier = Rules {
            opens: NOW - 1,
            ..rules(0)
        };
        assert_eq!(Lock::make("text", &earlier).unwrap_err(), Error::TooSoon);
        assert_eq!(Lock::make("", &rules(100)).unwrap_err(), Error::Empty);
        assert_eq!(Lock::make(&"x".repeat(MAX_TEXT + 1), &rules(100)).unwrap_err(), Error::TooLong);
        let short = Rules {
            safety_hours: 1,
            ..rules(100)
        };
        assert_eq!(Lock::make("text", &short).unwrap_err(), Error::Safety);
    }

    #[test]
    fn a_new_lock_tells_its_name_its_date_and_its_safety_unlock() {
        let lock = Lock::make("text", &rules(3600)).unwrap();
        assert_eq!((lock.name(), lock.created(), lock.safety_hours()), ("my lock", NOW, 24));
        assert_eq!(lock.puzzle().steps, puzzle::steps(24));
        assert_eq!((lock.keyholder(), lock.number().len()), (None, 32));
        assert_eq!(clean_name(&"é".repeat(200)).chars().count(), MAX_NAME);
    }

    #[test]
    fn a_change_in_the_readable_part_is_reported_and_the_text_still_opens() {
        let mut raw = quick("text", None).0;
        raw.name = "other".to_owned();
        assert!(!Lock(raw.clone()).intact());
        // even with a new sum
        raw.sum = raw.total();
        assert!(Lock(raw.clone()).intact());
        let opened = Lock(raw).open_by_date(&round_1000()).unwrap();
        assert_eq!((opened.text.as_str(), opened.changed), ("text", true));

        let mut raw = quick("text", None).0;
        raw.opens -= 1000;
        raw.sum = raw.total();
        assert!(!Lock(raw.clone()).intact(), "the date shown is the round's");
        assert_eq!(Lock(raw).opens(), beacon::time_of(1000));
    }

    #[test]
    fn a_password_does_not_show_its_length() {
        let size = |text: &str| quick(text, None).0.text.len();
        assert_eq!(size("a"), size(&"a".repeat(256)));
        assert!(size(&"a".repeat(257)) > size("a"));
    }

    #[test]
    fn hostile_files_are_refused_without_a_panic() {
        let file = quick("text", Secret::make().unwrap().card()).write();
        assert_eq!(Lock::read(b"").unwrap_err(), Error::Damaged);
        assert_eq!(Lock::read(&vec![b'['; MAX_FILE]).unwrap_err(), Error::Damaged);
        assert_eq!(Lock::read(&vec![b' '; MAX_FILE + 1]).unwrap_err(), Error::Damaged);
        assert_eq!(Lock::read(br#"{"format":"heartlock","version":2}"#).unwrap_err(), Error::Version);
        assert_eq!(Lock::read(br#"{"format":"other","version":2}"#).unwrap_err(), Error::Damaged);
        for cut in (0..file.len()).step_by(7) {
            assert!(Lock::read(&file.as_bytes()[..cut]).is_err());
        }
        for place in (0..file.len()).step_by(3) {
            let mut bytes = file.clone().into_bytes();
            bytes[place] ^= 1;
            if let Ok(lock) = Lock::read(&bytes) {
                // what is left of it answers, and never with a wrong text
                let _ = (lock.request(), Solver::new(&lock.puzzle()).is_some());
                assert!(lock.open_by_date(&round_1000()).is_ok_and(|opened| *opened.text == "text") || !lock.intact());
            }
        }
        let mut raw = quick("text", None).0;
        raw.safety.steps = u64::MAX;
        assert_eq!(Lock::read(Lock(raw).write().as_bytes()).unwrap_err(), Error::Damaged);
    }

    #[test]
    fn the_debug_print_never_shows_the_text() {
        let lock = quick("very secret", None);
        let opened = lock.open_by_date(&round_1000()).unwrap();
        assert!(!format!("{lock:?} {opened:?}").contains("secret"));
    }
}
