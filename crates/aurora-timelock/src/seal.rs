//! The encryption of the locks: AES-256-GCM under keys that each encrypt one
//! thing only, so the nonce can be fixed.

use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    digest, hkdf, rand,
};
use zeroize::Zeroizing;

pub type Key = Zeroizing<[u8; 32]>;

/// Bytes the encryption adds.
pub const TAG: usize = 16;

pub fn random<const N: usize>() -> Option<[u8; N]> {
    let mut out = [0; N];
    rand::fill(&mut out).ok().map(|()| out)
}

pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut context = digest::Context::new(&digest::SHA256);
    parts.iter().for_each(|part| context.update(part));
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}

struct Length;

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        32
    }
}

/// A key out of a secret (HKDF-SHA256), its own for each `purpose`.
pub fn derive(secret: &[u8], salt: &[u8], purpose: &str) -> Option<Key> {
    let mut key = Key::default();
    let info = [purpose.as_bytes()];
    let extracted = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(secret);
    extracted.expand(&info, Length).ok()?.fill(key.as_mut_slice()).ok()?;
    Some(key)
}

fn aes(key: &Key) -> Option<LessSafeKey> {
    UnboundKey::new(&AES_256_GCM, key.as_slice()).ok().map(LessSafeKey::new)
}

/// `key` must encrypt nothing else.
pub fn seal(key: &Key, bound: &[u8], plain: &[u8]) -> Option<Vec<u8>> {
    // room for the tag from the start: a buffer that grows would leave a copy
    // of the plain bytes behind
    let mut data = Vec::with_capacity(plain.len() + TAG);
    data.extend_from_slice(plain);
    let nonce = Nonce::assume_unique_for_key([0; NONCE_LEN]);
    aes(key)?.seal_in_place_append_tag(nonce, Aad::from(bound), &mut data).ok()?;
    Some(data)
}

pub fn open(key: &Key, bound: &[u8], sealed: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    let mut data = Zeroizing::new(sealed.to_vec());
    let nonce = Nonce::assume_unique_for_key([0; NONCE_LEN]);
    let length = aes(key)?.open_in_place(nonce, Aad::from(bound), &mut data).ok()?.len();
    data.truncate(length);
    Some(data)
}

/// [`open`] for a sealed key.
pub fn open_key(key: &Key, bound: &[u8], sealed: &[u8]) -> Option<Key> {
    let plain = open(key, bound, sealed)?;
    let mut out = Key::default();
    (plain.len() == out.len()).then(|| out.copy_from_slice(&plain))?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_key_opens_with_its_key_and_its_context_only() {
        let (key, inside) = (derive(b"secret", b"salt", "a").unwrap(), Key::new([7; 32]));
        let sealed = seal(&key, b"lock 1", inside.as_slice()).unwrap();
        assert_eq!(sealed.len(), 32 + TAG);
        assert_eq!(open_key(&key, b"lock 1", &sealed).unwrap(), inside);
        assert!(open_key(&key, b"lock 2", &sealed).is_none());
        assert!(open_key(&derive(b"secret", b"salt", "b").unwrap(), b"lock 1", &sealed).is_none());
        assert!(open(&key, b"lock 1", &sealed[..10]).is_none());
        assert!(open_key(&key, b"", &seal(&key, b"", b"short").unwrap()).is_none());
    }
}
