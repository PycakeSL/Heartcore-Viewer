//! A lock's file (docs/TIMELOCK.md, section 11): readable JSON around the
//! encrypted text. Read as hostile: sizes and numbers are bounded before use.

use crate::{
    LONGEST, MAX_TEXT, NARROWEST, SHORTEST, beacon,
    keyholder::{self, Card, Secret, Slot},
    puzzle::{self, Answer, Puzzle},
    seal::{self, Key, TAG},
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const FORMAT: &str = "heartlock";
const VERSION: u32 = 1;
/// A lock with a random date: a program that only knows single dates must
/// refuse it, not wait for the last one.
const VERSION_RANDOM: u32 = 2;
/// The most steps between a random date's first moment and its last: whoever
/// opens it tries the key of each moment that has passed.
const MOMENTS: u64 = 365;
/// The least time between two of them, in rounds: 30 seconds.
const LEAST_STEP: u64 = 10;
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
    #[error("too little time for a random date")]
    Narrow,
    #[error("not one of the lengths of the safety unlock")]
    Safety,
    #[error("not a lock, or a damaged one")]
    Damaged,
    #[error("a lock of a later version")]
    Version,
    #[error("this does not open the lock")]
    WrongKey,
    #[error("not an answer to a request of this computer for this lock")]
    OtherAnswer,
    #[error("the system gave no random numbers, or this computer calculated wrong")]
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

/// The moments a random date can open at: from the round `first` to the lock's
/// own, every `step` rounds. Which one it is stands nowhere: the encryption
/// to a round does not tell the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Random {
    first: u64,
    step: u64,
}

impl Random {
    /// From `first`, or a little later, to `last`.
    fn between(first: u64, last: u64) -> Self {
        let width = last.saturating_sub(first);
        let step = width.div_ceil(MOMENTS).max(LEAST_STEP);
        Self {
            first: last - width / step * step,
            step,
        }
    }

    fn sound(&self, last: u64) -> bool {
        let steps = last.checked_sub(self.first).and_then(|width| width.checked_div(self.step));
        steps.is_some_and(|steps| (1..=MOMENTS).contains(&steps) && self.first + steps * self.step == last)
    }

    /// One of its moments, picked at random.
    fn pick(&self, last: u64) -> Option<u64> {
        let moments = (last - self.first) / self.step + 1;
        // some 2^-55 from even
        Some(self.first + u64::from_be_bytes(seal::random()?) % moments * self.step)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct DatePart {
    chain: String,
    /// The round whose signature opens it; a random date's last one.
    round: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    random: Option<Random>,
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
        let random = self.date.random.map(|of| [of.first.to_be_bytes(), of.step.to_be_bytes()]);
        fields.extend(random.iter().flatten().map(|number| number.as_slice()));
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
    /// A random date: it opens at a secret moment between this time and
    /// `opens`.
    pub earliest: Option<u64>,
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

/// Whether a lock made at `now` can open at `opens`, at random from
/// `earliest` on.
pub fn check_dates(now: u64, earliest: Option<u64>, opens: u64) -> Result<(), Error> {
    let wait = opens.saturating_sub(now);
    if wait < SHORTEST {
        return Err(Error::TooSoon);
    }
    if wait > LONGEST {
        return Err(Error::TooFar);
    }
    if earliest.is_some_and(|earliest| opens.saturating_sub(earliest.max(now + SHORTEST)) < NARROWEST) {
        return Err(Error::Narrow);
    }
    Ok(())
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
        check_dates(rules.now, rules.earliest, rules.opens)?;
        if !puzzle::HOURS.contains(&rules.safety_hours) {
            return Err(Error::Safety);
        }
        let round = beacon::round_at(rules.opens);
        let random = rules.earliest.map(|earliest| {
            let first = beacon::round_at(earliest.max(rules.now + SHORTEST));
            Random::between(first, round)
        });
        let moment = random.map_or(Some(round), |random| random.pick(round)).ok_or(Error::System)?;
        let steps = puzzle::steps(rules.safety_hours);
        Self::with_steps(text, rules, (round, random, moment), steps).ok_or(Error::System)
    }

    /// `moment`: the round it is encrypted to, which a random date never tells.
    fn with_steps(text: &str, rules: &Rules, (round, random, moment): (u64, Option<Random>, u64), steps: u64) -> Option<Self> {
        let opens = beacon::time_of(round);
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
            version: if random.is_some() { VERSION_RANDOM } else { VERSION },
            id,
            name: clean_name(&rules.name),
            created: rules.now,
            opens,
            date: DatePart {
                chain: beacon::CHAIN.to_owned(),
                round,
                random,
                seed: beacon::encrypt(moment, &seed)?,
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
        // the lock as its file gives it back must open by its date's seed and
        // by its safety unlock, before anyone forgets the text
        let lock = Self::read(Self(raw).write().as_bytes()).ok()?;
        let whole = |opened: Result<Opened, Error>| opened.is_ok_and(|opened| *opened.text == *text && !opened.changed);
        let opens = lock.intact() && whole(lock.unwrap(seed.as_slice(), DATE_KEY, &lock.0.date.key)) && whole(lock.open_by_puzzle(&answer));
        opens.then_some(lock)
    }

    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_FILE {
            return Err(Error::Damaged);
        }
        let header: Header = serde_json::from_slice(bytes).map_err(|_| Error::Damaged)?;
        if header.format != FORMAT {
            return Err(Error::Damaged);
        }
        if header.version > VERSION_RANDOM {
            return Err(Error::Version);
        }
        let raw: Raw = serde_json::from_slice(bytes).map_err(|_| Error::Damaged)?;
        let lock = Self(raw);
        let raw = &lock.0;
        let date = match raw.version {
            VERSION => raw.date.random.is_none(),
            VERSION_RANDOM => raw.date.random.is_some_and(|random| random.sound(raw.date.round)),
            _ => false,
        };
        let sound = date
            && raw.date.chain == beacon::CHAIN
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

    /// When the date opens it, at the latest for a random date: read from the
    /// round, which is what counts.
    pub fn opens(&self) -> u64 {
        beacon::time_of(self.0.date.round)
    }

    /// The first moment a random date can open at; `None`: its date is known.
    pub fn earliest(&self) -> Option<u64> {
        self.0.date.random.map(|random| beacon::time_of(random.first))
    }

    /// The next round after `after` whose signature may open it: its only
    /// one, or a random date's next moment.
    pub fn round_after(&self, after: u64) -> Option<u64> {
        let last = self.0.date.round;
        if after >= last {
            return None;
        }
        let next = match self.0.date.random {
            Some(Random { first, step }) if after >= first => first + ((after - first) / step + 1) * step,
            Some(Random { first, .. }) => first,
            None => last,
        };
        (next <= last).then_some(next)
    }

    /// Whether this signature is the one its date waits for.
    pub fn fits(&self, signature: &beacon::Signature) -> bool {
        beacon::decrypt(&self.0.date.seed, signature).is_some()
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

    /// What to send the keyholder. `asker`: the card of this computer's own
    /// secret, which alone reads the answer.
    pub fn request(&self, asker: &Card) -> Option<String> {
        let part = self.0.keyholder.as_ref()?;
        let slot = Slot {
            mark: part.card,
            once: part.once,
            key: part.key,
        };
        Some(slot.request(&self.0.id, self.0.opens, asker))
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

    /// Open it with the keyholder's answer to a request of `asker`.
    pub fn open_by_keyholder(&self, answer: &str, asker: &Secret) -> Result<Opened, Error> {
        self.open(&keyholder::file_key(&self.0.id, self.0.opens, asker, answer).ok_or(Error::OtherAnswer)?)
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
pub(crate) mod tests {
    use super::*;
    use crate::{
        beacon::tests::{hex, round_1000},
        keyholder::Request,
        puzzle::Solver,
    };

    const NOW: u64 = 1_800_000_000;

    fn rules(wait: u64) -> Rules {
        Rules {
            name: "  my\nlock ".to_owned(),
            now: NOW,
            opens: NOW + wait,
            earliest: None,
            safety_hours: 24,
            keyholder: None,
        }
    }

    /// A lock to a round whose signature is known, with a puzzle of a moment.
    fn quick(text: &str, keyholder: Option<Card>) -> Lock {
        let rules = Rules { keyholder, ..rules(0) };
        Lock::with_steps(text, &rules, (1000, None, 1000), 500).unwrap()
    }

    /// One that can open at the rounds 980 to 1040, and does at `moment`.
    pub(crate) fn quick_random(moment: u64) -> Lock {
        let random = Random { first: 980, step: 20 };
        Lock::with_steps("text", &rules(0), (1040, Some(random), moment), 500).unwrap()
    }

    #[test]
    fn a_random_date_opens_at_its_moment_and_never_tells_which() {
        let lock = Lock::read(quick_random(1000).write().as_bytes()).unwrap();
        assert!(lock.intact() && lock.fits(&round_1000()));
        let opened = lock.open_by_date(&round_1000()).unwrap();
        assert_eq!((opened.text.as_str(), opened.changed), ("text", false));
        assert_eq!((lock.earliest(), lock.opens()), (Some(beacon::time_of(980)), beacon::time_of(1040)));
        // another moment: the same readable fields, and this key is wrong
        let other = quick_random(1020);
        assert!(!other.fits(&round_1000()));
        assert_eq!(other.open_by_date(&round_1000()).unwrap_err(), Error::WrongKey);
        let readable = |lock: &Lock| {
            let mut raw = lock.0.clone();
            (raw.id, raw.date.seed, raw.date.key, raw.sum) = ([0; 16], [0; beacon::SEALED], [0; 48], [0; 32]);
            (raw.safety.n, raw.safety.start, raw.safety.check, raw.safety.key) = (Vec::new(), Vec::new(), [0; 8], [0; 48]);
            raw.text = vec![0; raw.text.len()];
            Lock(raw).write()
        };
        assert_eq!(readable(&lock), readable(&other));
    }

    /// Files of every version stay readable: one that the first version
    /// made, and the key the network gave at its date.
    #[test]
    fn a_lock_of_the_first_version_still_opens() {
        let lock = Lock::read(include_bytes!("../tests/files/version-1.heartlock")).unwrap();
        assert_eq!((lock.name(), lock.earliest(), lock.opens()), ("Test soon", None, 1_798_320_906));
        assert!(lock.intact() && lock.keyholder().is_some());
        assert_eq!(lock.round_after(0), Some(35_172_514));
        let key = hex("967a869488cdf89ae30b1f3f19b2a72507e466171fb0f30d77b38930469a859f2ebe0e4b3c2ac1c729e6c8db6f46d0b6");
        let opened = lock.open_by_date(&key).unwrap();
        assert!(opened.text.starts_with("The text of the test.") && !opened.changed);
    }

    #[test]
    fn the_rounds_of_a_lock_come_one_after_the_other() {
        let rounds = |lock: &Lock| -> Vec<u64> { std::iter::successors(lock.round_after(0), |round| lock.round_after(*round)).collect() };
        assert_eq!(rounds(&quick("text", None)), [1000]);
        assert_eq!(rounds(&quick_random(1000)), [980, 1000, 1020, 1040]);
        assert_eq!(quick_random(1000).round_after(990), Some(1000));
        assert_eq!(quick_random(1000).round_after(u64::MAX), None);
    }

    #[test]
    fn a_random_date_covers_the_time_it_was_given() {
        let make = |wait, earliest| {
            let rules = Rules {
                earliest: Some(NOW + earliest),
                ..rules(wait)
            };
            Lock::make("text", &rules)
        };
        for (wait, earliest) in [(600, 0), (600, 450), (86_400, 43_200), (LONGEST, 0)] {
            let lock = make(wait, earliest).unwrap();
            let (first, last) = (lock.earliest().unwrap(), lock.opens());
            assert!((NOW + wait..NOW + wait + 3).contains(&last));
            let step = lock.0.date.random.unwrap().step * 3;
            let from = NOW + earliest.max(SHORTEST);
            assert!((from..from + step + 3).contains(&first), "{wait}: {}", first - NOW);
            assert!((last - first) / step <= MOMENTS && step <= 86_500);
            assert!(Lock::read(lock.write().as_bytes()).is_ok());
        }
        // the narrowest, whatever its rounds
        for now in 0..3 {
            let rules = Rules {
                now: NOW + now,
                opens: NOW + now + 180,
                earliest: Some(NOW),
                ..rules(0)
            };
            assert!(Lock::read(Lock::make("text", &rules).unwrap().write().as_bytes()).is_ok());
        }
        assert_eq!(make(179, 0).unwrap_err(), Error::Narrow);
        assert_eq!(make(600, 900).unwrap_err(), Error::Narrow);
        assert_eq!(make(LONGEST + 1, 0).unwrap_err(), Error::TooFar);
        // every moment is picked, the first and the last too
        let random = Random { first: 980, step: 20 };
        let picked: std::collections::BTreeSet<_> = (0..500).filter_map(|_| random.pick(1040)).collect();
        assert_eq!(picked.into_iter().collect::<Vec<_>>(), [980, 1000, 1020, 1040]);
    }

    #[test]
    fn a_random_date_that_makes_no_sense_is_refused() {
        let read = |change: fn(&mut Raw)| {
            let mut raw = quick_random(1000).0;
            change(&mut raw);
            raw.sum = raw.total();
            Lock::read(Lock(raw).write().as_bytes()).map(|_| ()).unwrap_err()
        };
        let of = |first, step| Some(Random { first, step });
        assert_eq!(read(|raw| raw.date.random = None), Error::Damaged);
        assert_eq!(read(|raw| raw.version = 1), Error::Damaged);
        assert_eq!(read(|raw| raw.version = 0), Error::Damaged);
        let mut raw = quick_random(1000).0;
        for wrong in [of(980, 0), of(981, 20), of(1040, 20), of(2000, 20), of(0, 1), of(0, u64::MAX)] {
            raw.date.random = wrong;
            assert_eq!(
                Lock::read(Lock(raw.clone()).write().as_bytes()).unwrap_err(),
                Error::Damaged,
                "{wrong:?}"
            );
        }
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
        let lock = Lock::with_steps("text", &rules(0), (1001, None, 1001), 1).unwrap();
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
        let (holder, asker) = (Secret::make().unwrap(), Secret::make().unwrap());
        let card = asker.card().unwrap();
        let lock = quick("text", holder.card());
        let lock = Lock::read(lock.write().as_bytes()).unwrap();
        let request = Request::read(&lock.request(&card).unwrap()).unwrap();
        assert_eq!((request.id, request.opens), (*lock.id(), lock.opens()));
        let answer = holder.answer(&request).unwrap();
        assert_eq!(*lock.open_by_keyholder(&answer, &asker).unwrap().text, "text");
        let refused = |lock: &Lock, answer: &str, asker: &Secret| lock.open_by_keyholder(answer, asker).unwrap_err();
        assert_eq!(refused(&quick("text", holder.card()), &answer, &asker), Error::OtherAnswer);
        assert_eq!(refused(&lock, "heartkey2-abc", &asker), Error::OtherAnswer);
        assert_eq!(
            refused(&lock, &answer, &Secret::make().unwrap()),
            Error::OtherAnswer,
            "another computer"
        );
        assert_eq!(quick("text", None).request(&card), None);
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

    /// Someone who has the file, this source and every tool, before the date.
    #[test]
    fn a_file_changed_on_purpose_opens_nothing_earlier() {
        let (holder, thief) = (Secret::make().unwrap(), Secret::make().unwrap());
        let rules = Rules {
            keyholder: holder.card(),
            ..rules(0)
        };
        let lock = Lock::with_steps("text", &rules, (1001, None, 1001), 500).unwrap();
        // with a sum of its own, so that nothing shows
        let changed = |change: &dyn Fn(&mut Raw)| {
            let mut raw = lock.0.clone();
            change(&mut raw);
            raw.sum = raw.total();
            let lock = Lock::read(Lock(raw).write().as_bytes()).unwrap();
            assert!(lock.intact());
            lock
        };
        let by_date = |lock: &Lock| lock.open_by_date(&round_1000()).unwrap_err();
        // its date moved to a moment that has passed
        let earlier = changed(&|raw| (raw.date.round, raw.opens) = (1000, beacon::time_of(1000)));
        assert_eq!(by_date(&earlier), Error::WrongKey);
        // the date of a lock that is open, or the safety unlock's key, in its place
        let open = quick("other", None);
        let mixed = changed(&|raw| (raw.date, raw.opens) = (open.0.date.clone(), open.0.opens));
        assert!(mixed.fits(&round_1000()));
        assert_eq!(by_date(&mixed), Error::WrongKey);
        let crossed = changed(&|raw| {
            (raw.date, raw.opens) = (open.0.date.clone(), open.0.opens);
            raw.date.key = raw.safety.key;
        });
        assert_eq!(by_date(&crossed), Error::WrongKey);
        // a shorter safety unlock
        for steps in [1, 499] {
            let short = changed(&|raw| raw.safety.steps = steps);
            let mut solver = Solver::new(&short.puzzle()).unwrap();
            solver.run(u64::MAX);
            assert_eq!(short.open_by_puzzle(&solver.answer().unwrap()).unwrap_err(), Error::WrongKey);
        }
        // the thief as its keyholder
        let mark = thief.card().unwrap().mark();
        let theirs = changed(&|raw| raw.keyholder.iter_mut().for_each(|part| part.card = mark));
        let request = Request::read(&theirs.request(&thief.card().unwrap()).unwrap()).unwrap();
        assert!(thief.is_for(&request) && !thief.can_answer(&request) && thief.answer(&request).is_none());
    }

    #[test]
    fn a_password_does_not_show_its_length() {
        let size = |text: &str| quick(text, None).0.text.len();
        assert_eq!(size("a"), size(&"a".repeat(256)));
        assert!(size(&"a".repeat(257)) > size("a"));
    }

    #[test]
    fn hostile_files_are_refused_without_a_panic() {
        let card = Secret::make().unwrap().card().unwrap();
        let file = quick("text", Some(card)).write();
        assert_eq!(Lock::read(b"").unwrap_err(), Error::Damaged);
        assert_eq!(Lock::read(&vec![b'['; MAX_FILE]).unwrap_err(), Error::Damaged);
        assert_eq!(Lock::read(&vec![b' '; MAX_FILE + 1]).unwrap_err(), Error::Damaged);
        assert_eq!(Lock::read(br#"{"format":"heartlock","version":3}"#).unwrap_err(), Error::Version);
        assert_eq!(Lock::read(br#"{"format":"other","version":2}"#).unwrap_err(), Error::Damaged);
        for cut in (0..file.len()).step_by(7) {
            assert!(Lock::read(&file.as_bytes()[..cut]).is_err());
        }
        for place in (0..file.len()).step_by(3) {
            let mut bytes = file.clone().into_bytes();
            bytes[place] ^= 1;
            if let Ok(lock) = Lock::read(&bytes) {
                // what is left of it answers, and never with a wrong text
                let _ = (lock.request(&card), Solver::new(&lock.puzzle()).is_some());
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
