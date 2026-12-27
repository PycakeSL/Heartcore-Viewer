//! The keyholder: someone the author chose, who can let the lock open early.
//! They make a [`Secret`] once and share its [`Card`]. The lock holds its file
//! key encrypted to the card; the author sends that part alone (a request,
//! without the text) and gets the file key back (an answer).
//!
//! Everything that travels is one line of small letters and digits, made to be
//! pasted into an instant message by the user: nothing sends it.

use crate::seal::{self, Key, TAG};
use aws_lc_rs::agreement::{PrivateKey, UnparsedPublicKey, X25519, agree};
use zeroize::Zeroizing;

const ALPHABET: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";
const CARD: &str = "heartcard1-";
const REQUEST: &str = "heartask1-";
const ANSWER: &str = "heartkey1-";
const SECRET: &str = "heartsecret1-";
const CHECK: usize = 4;

/// A line: its kind, then its bytes and a checksum in base 32.
fn line(kind: &str, bytes: &[u8]) -> Zeroizing<String> {
    let check = seal::sha256(&[kind.as_bytes(), bytes]);
    let mut out = Zeroizing::new(String::with_capacity(kind.len() + (bytes.len() + CHECK) * 8 / 5 + 1));
    out.push_str(kind);
    let (mut held, mut bits) = (0u32, 0);
    for byte in bytes.iter().chain(&check[..CHECK]) {
        held = held << 8 | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(char::from(ALPHABET[(held >> bits & 31) as usize]));
        }
        held &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(char::from(ALPHABET[(held << (5 - bits) & 31) as usize]));
    }
    out
}

/// The bytes of a pasted line of this kind; the spaces, the line breaks and
/// the capitals a message may have added do not matter.
fn read<const LENGTH: usize>(kind: &str, text: &str) -> Option<Zeroizing<[u8; LENGTH]>> {
    let clean = Zeroizing::new(
        text.chars()
            .filter(|c| !c.is_whitespace())
            .take(1024)
            .collect::<String>()
            .to_ascii_lowercase(),
    );
    let digits = clean.strip_prefix(kind)?;
    let mut bytes = Zeroizing::new(Vec::with_capacity(LENGTH + CHECK));
    let (mut held, mut bits) = (0u32, 0);
    for digit in digits.bytes() {
        held = held << 5 | ALPHABET.iter().position(|letter| *letter == digit)? as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
        }
        held &= (1 << bits) - 1;
    }
    let (bytes, check) = bytes.split_last_chunk::<CHECK>()?;
    let mut out = Zeroizing::new([0; LENGTH]);
    let sound = bytes.len() == LENGTH && held == 0 && seal::sha256(&[kind.as_bytes(), bytes])[..CHECK] == *check;
    sound.then(|| out.copy_from_slice(bytes))?;
    Some(out)
}

/// What a keyholder shares: a public key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card([u8; 32]);

impl Card {
    pub fn read(text: &str) -> Option<Self> {
        read(CARD, text).map(|bytes| Self(*bytes))
    }

    pub fn line(&self) -> String {
        line(CARD, &self.0).to_string()
    }

    /// What a lock keeps of the card, to know it again.
    pub fn mark(&self) -> [u8; 8] {
        let hash = seal::sha256(&[b"heartlock card", &self.0]);
        std::array::from_fn(|i| hash[i])
    }

    /// Twelve digits both people can read to each other, to be sure nobody
    /// changed the card on its way.
    pub fn check_number(&self) -> String {
        let number = u64::from_be_bytes(self.mark()) % 1_000_000_000_000;
        format!("{:04} {:04} {:04}", number / 100_000_000, number / 10_000 % 10_000, number % 10_000)
    }
}

/// The part of a lock its keyholder can open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub mark: [u8; 8],
    /// The public key of a pair used once.
    pub once: [u8; 32],
    /// The file key, encrypted.
    pub key: [u8; 32 + TAG],
}

/// What ties a slot to its lock: the keyholder sees the real date.
fn bound(id: &[u8; 16], opens: u64) -> Vec<u8> {
    [b"heartlock keyholder".as_slice(), id, &opens.to_be_bytes()].concat()
}

/// The key two pairs share.
fn shared(private: &PrivateKey, theirs: &[u8; 32], once: &[u8; 32], card: &[u8; 32]) -> Option<Key> {
    let theirs = UnparsedPublicKey::new(&X25519, theirs);
    agree(private, theirs, (), |secret| {
        seal::derive(secret, &[*once, *card].concat(), "heartlock 1 keyholder").ok_or(())
    })
    .ok()
}

fn public(private: &PrivateKey) -> Option<[u8; 32]> {
    private.compute_public_key().ok()?.as_ref().try_into().ok()
}

fn private(bytes: &[u8; 32]) -> Option<PrivateKey> {
    PrivateKey::from_private_key(&X25519, bytes).ok()
}

impl Slot {
    pub(crate) fn make(card: &Card, id: &[u8; 16], opens: u64, file_key: &Key) -> Option<Self> {
        let pair = private(&Zeroizing::new(seal::random::<32>()?))?;
        let make = || -> Option<Self> {
            let once = public(&pair)?;
            let key = shared(&pair, &card.0, &once, &card.0)?;
            Some(Self {
                mark: card.mark(),
                once,
                key: seal::seal(&key, &bound(id, opens), file_key.as_slice())?.try_into().ok()?,
            })
        };
        // twice: only the keyholder could find a mistake of this computer
        let slot = make()?;
        (make()? == slot).then_some(slot)
    }

    pub(crate) fn request(&self, id: &[u8; 16], opens: u64) -> String {
        let bytes = [id.as_slice(), &opens.to_be_bytes(), &self.mark, &self.once, &self.key].concat();
        line(REQUEST, &bytes).to_string()
    }
}

/// What the author sent: which lock, and when it opens by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: [u8; 16],
    pub opens: u64,
    slot: Slot,
}

const REQUEST_BYTES: usize = 16 + 8 + 8 + 32 + 32 + TAG;

impl Request {
    pub fn read(text: &str) -> Option<Self> {
        let bytes = read::<REQUEST_BYTES>(REQUEST, text)?;
        let (id, rest) = bytes.split_first_chunk()?;
        let (opens, rest) = rest.split_first_chunk()?;
        let (mark, rest) = rest.split_first_chunk()?;
        let (once, key) = rest.split_first_chunk()?;
        Some(Self {
            id: *id,
            opens: u64::from_be_bytes(*opens),
            slot: Slot {
                mark: *mark,
                once: *once,
                key: key.try_into().ok()?,
            },
        })
    }
}

/// The keyholder's own half. It stays with them.
#[derive(Clone)]
pub struct Secret(Zeroizing<[u8; 32]>);

impl Secret {
    pub fn make() -> Option<Self> {
        seal::random().map(|bytes| Self(Zeroizing::new(bytes)))
    }

    /// From its backup line.
    pub fn read(text: &str) -> Option<Self> {
        read(SECRET, text).map(Self)
    }

    /// The line the credential store and the backup file keep.
    pub fn line(&self) -> Zeroizing<String> {
        line(SECRET, self.0.as_slice())
    }

    pub fn card(&self) -> Option<Card> {
        public(&private(&self.0)?).map(Card)
    }

    /// Whether the request is for this keyholder. Its date is only certain
    /// once [`Secret::answer`] worked.
    pub fn is_for(&self, request: &Request) -> bool {
        self.card().is_some_and(|card| card.mark() == request.slot.mark)
    }

    /// The line that opens that lock. `None`: not this keyholder's, or its
    /// number or date was changed.
    pub fn answer(&self, request: &Request) -> Option<Zeroizing<String>> {
        let card = self.card()?;
        let slot = &request.slot;
        let key = shared(&private(&self.0)?, &slot.once, &slot.once, &card.0)?;
        let file_key = seal::open_key(&key, &bound(&request.id, request.opens), &slot.key)?;
        let bytes = Zeroizing::new([&request.id[..4], file_key.as_slice()].concat());
        Some(line(ANSWER, &bytes))
    }
}

/// The file key of the lock `id` in an answer; `None` when it is not a whole
/// answer, or another lock's.
pub(crate) fn file_key(id: &[u8; 16], text: &str) -> Option<Key> {
    let bytes = read::<36>(ANSWER, text)?;
    let (lock, key) = bytes.split_first_chunk::<4>()?;
    let mut out = Key::default();
    (*lock == id[..4]).then(|| out.copy_from_slice(key))?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_survives_a_message_and_shows_a_wrong_letter() {
        let card = Secret::make().unwrap().card().unwrap();
        let line = card.line();
        assert!(line.starts_with(CARD) && line.len() < 80, "{line}");
        let (first, second) = line.split_at(30);
        assert_eq!(Card::read(&format!("  {}\r\n {second} ", first.to_uppercase())), Some(card));
        for position in CARD.len()..line.len() {
            let mut wrong = line.clone().into_bytes();
            wrong[position] = if wrong[position] == b'a' { b'b' } else { b'a' };
            assert_eq!(Card::read(std::str::from_utf8(&wrong).unwrap()), None, "{position}");
        }
        assert_eq!(Card::read(&line[..line.len() - 2]), None);
        assert_eq!(Card::read(""), None);
        assert_eq!(Card::read("heartcard1-é"), None);
        assert_eq!(Card::read(&"a".repeat(100_000)), None);
        assert!(Request::read(&line).is_none(), "another kind");
    }

    #[test]
    fn the_check_number_is_twelve_digits_of_that_card() {
        let (one, two) = (Card([1; 32]), Card([2; 32]));
        assert_eq!(one.check_number().len(), 14);
        assert!(one.check_number().chars().all(|c| c == ' ' || c.is_ascii_digit()));
        assert_ne!(one.check_number(), two.check_number());
    }

    #[test]
    fn a_keyholder_opens_their_lock_and_no_other() {
        let (holder, stranger) = (Secret::make().unwrap(), Secret::make().unwrap());
        let (id, key) = ([5; 16], Key::new([8; 32]));
        let slot = Slot::make(&holder.card().unwrap(), &id, 1_900_000_000, &key).unwrap();
        let request = Request::read(&slot.request(&id, 1_900_000_000)).unwrap();
        assert_eq!((request.id, request.opens), (id, 1_900_000_000));
        assert!(holder.is_for(&request) && !stranger.is_for(&request));
        let answer = holder.answer(&request).unwrap();
        assert_eq!(file_key(&id, &answer), Some(key));
        assert_eq!(file_key(&[6; 16], &answer), None, "another lock");
        assert!(stranger.answer(&request).is_none());
        let later = Request {
            opens: 1_900_000_001,
            ..request
        };
        assert!(holder.answer(&later).is_none(), "a date that was changed");
    }

    #[test]
    fn a_secret_comes_back_from_its_backup() {
        let secret = Secret::make().unwrap();
        let again = Secret::read(&secret.line()).unwrap();
        assert_eq!(secret.card(), again.card());
        assert!(Secret::read(&secret.card().unwrap().line()).is_none(), "a card is not a secret");
    }
}
