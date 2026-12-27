// The encryption to a round follows tlock-rs
// (https://github.com/thibmeu/drand-rs, tlock/src/ibe.rs), written again on
// another curve library, with errors instead of panics on bad data. Its
// notice:
//
// MIT License
//
// Copyright (c) 2023 Thibault Meunier
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! The time network: drand's *quicknet*, run by the independent members of the
//! League of Entropy. Every three seconds they publish together the signature
//! of a round's number, which no one can make before. Something can be
//! encrypted to a round of the future ("tlock: practical timelock encryption
//! from threshold BLS", Gailly, Melissaris and Romailler, 2023): that
//! signature is its key.

use crate::seal::{random, sha256};
use blst::*;
use zeroize::Zeroizing;

/// The network's own name: the hash of its description.
pub const CHAIN: &str = "52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971";
/// Built in, so that no server can put its own in its place.
const PUBLIC_KEY: [u8; 96] = *b"\x83\xcf\x0f\x28\x96\xad\xee\x7e\xb8\xb5\xf0\x1f\xca\xd3\x91\x22\
\x12\xc4\x37\xe0\x07\x3e\x91\x1f\xb9\x00\x22\xd3\xe7\x60\x18\x3c\
\x8c\x4b\x45\x0b\x6a\x0a\x6c\x3a\xc6\xa5\x77\x6a\x2d\x10\x64\x51\
\x0d\x1f\xec\x75\x8c\x92\x1c\xc2\x2b\x0e\x17\xe6\x3a\xaf\x4b\xcb\
\x5e\xd6\x63\x04\xde\x9c\xf8\x09\xbd\x27\x4c\xa7\x3b\xab\x4a\xf5\
\xa6\xe9\xc7\x6a\x4b\xc0\x9e\x76\xea\xe8\x99\x1e\xf5\xec\xe4\x5a";
/// Unix time of round 1, and the seconds between two rounds.
const FIRST: u64 = 1_692_803_367;
const PERIOD: u64 = 3;
/// The scheme's name for its hashes to the curve (bls-unchained-g1-rfc9380).
const DOMAIN: &[u8] = b"BLS_SIG_BLS12381G1_XMD:SHA-256_SSWU_RO_NUL_";

pub const SIGNATURE: usize = 48;
/// What the network publishes for a round.
pub type Signature = [u8; SIGNATURE];
/// 16 bytes encrypted to a round.
pub const SEALED: usize = POINT + 2 * BLOCK;
const POINT: usize = 96;
const BLOCK: usize = 16;

/// The first round published at `time` or after: never before it.
pub fn round_at(time: u64) -> u64 {
    time.saturating_sub(FIRST).div_ceil(PERIOD) + 1
}

/// The Unix time a round is published at.
pub fn time_of(round: u64) -> u64 {
    round.saturating_sub(1).saturating_mul(PERIOD).saturating_add(FIRST)
}

fn message(round: u64) -> [u8; 32] {
    sha256(&[&round.to_be_bytes()])
}

/// Whether `signature` is the network's for this round.
pub fn verify(round: u64, signature: &Signature) -> bool {
    let (Ok(key), Ok(signature)) = (
        min_sig::PublicKey::uncompress(&PUBLIC_KEY),
        min_sig::Signature::uncompress(signature),
    ) else {
        return false;
    };
    signature.verify(true, &message(round), DOMAIN, &[], &key, true) == BLST_ERROR::BLST_SUCCESS
}

/// The mask of `sigma`: the pairing's 576 bytes, in the reference's order.
fn mask(point: &blst_p1_affine, other: &blst_p2_affine) -> [u8; 32] {
    const PART: usize = 48;
    const ORDER: [usize; 12] = [11, 10, 7, 6, 3, 2, 9, 8, 5, 4, 1, 0];
    let pairing = blst_fp12::miller_loop(other, point).final_exp();
    let mut bytes = Zeroizing::new([0u8; 12 * PART]);
    // SAFETY: the call writes the 576 bytes of `bytes`.
    unsafe { blst_bendian_from_fp12(bytes.as_mut_ptr(), &pairing) }
    let mut parts: Vec<&[u8]> = vec![b"IBE-H2"];
    parts.extend(ORDER.map(|part| &bytes[part * PART..][..PART]));
    sha256(&parts)
}

fn xor(bytes: &[u8], mask: &[u8; 32]) -> Zeroizing<[u8; BLOCK]> {
    let mut out = Zeroizing::new([0; BLOCK]);
    for ((out, byte), mask) in out.iter_mut().zip(bytes).zip(mask) {
        *out = byte ^ mask;
    }
    out
}

/// The secret multiplier of one encryption: drawn from what is encrypted, so
/// that the reader can check it.
fn multiplier(sigma: &[u8; BLOCK], plain: &[u8; BLOCK]) -> Option<blst_scalar> {
    let seed = sha256(&[b"IBE-H3", sigma, plain]);
    (1..u16::MAX).find_map(|turn| {
        let mut bytes = sha256(&[&turn.to_le_bytes(), &seed]);
        bytes[0] >>= 1;
        let mut scalar = blst_scalar::default();
        // SAFETY: the call reads the 32 bytes of `bytes`; the second reads
        // the scalar just written.
        let in_field = unsafe {
            blst_scalar_from_bendian(&mut scalar, bytes.as_ptr());
            blst_scalar_fr_check(&scalar)
        };
        in_field.then_some(scalar)
    })
}

/// `multiplier` times the second group's generator, compressed.
fn commitment(multiplier: &blst_scalar) -> [u8; POINT] {
    let (mut point, mut out) = (blst_p2::default(), [0; POINT]);
    // SAFETY: the generator is a constant of the library, the scalar has the
    // 32 bytes (255 bits) read, and `out` the 96 bytes written.
    unsafe {
        blst_p2_mult(&mut point, blst_p2_generator(), multiplier.b.as_ptr(), 255);
        blst_p2_compress(out.as_mut_ptr(), &point);
    }
    out
}

/// A point of the second group, checked.
fn second_group(bytes: &[u8; POINT]) -> Option<blst_p2_affine> {
    let mut point = blst_p2_affine::default();
    // SAFETY: the calls read the 96 bytes of `bytes`, then the point.
    let sound = unsafe {
        blst_p2_uncompress(&mut point, bytes.as_ptr()) == BLST_ERROR::BLST_SUCCESS
            && !blst_p2_affine_is_inf(&point)
            && blst_p2_affine_in_g2(&point)
    };
    sound.then_some(point)
}

/// Encrypt 16 bytes to a round. Calculated twice, each time another way: a
/// mistake of this computer would only show at the date, when it is too late.
pub fn encrypt(round: u64, plain: &[u8; BLOCK]) -> Option<[u8; SEALED]> {
    let sigma = Zeroizing::new(random::<BLOCK>()?);
    let sealed = encrypt_with(round, plain, &sigma, Scale::Message)?;
    (encrypt_with(round, plain, &sigma, Scale::Network)? == sealed).then_some(sealed)
}

/// Which of the pairing's two points takes the secret multiplier: the result
/// is the same.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scale {
    Message,
    Network,
}

fn encrypt_with(round: u64, plain: &[u8; BLOCK], sigma: &[u8; BLOCK], scale: Scale) -> Option<[u8; SEALED]> {
    let multiplier = multiplier(sigma, plain)?;
    let mut network = second_group(&PUBLIC_KEY)?;
    let (message, mut point, mut affine) = (message(round), blst_p1::default(), blst_p1_affine::default());
    // SAFETY: every pointer comes with the length of its own slice (no extra
    // data: null and 0), and the scalar has the 32 bytes (255 bits) read.
    unsafe {
        blst_hash_to_g1(
            &mut point,
            message.as_ptr(),
            message.len(),
            DOMAIN.as_ptr(),
            DOMAIN.len(),
            std::ptr::null(),
            0,
        );
        if scale == Scale::Message {
            let one = point;
            blst_p1_mult(&mut point, &one, multiplier.b.as_ptr(), 255);
        } else {
            let (mut one, mut scaled) = (blst_p2::default(), blst_p2::default());
            blst_p2_from_affine(&mut one, &network);
            blst_p2_mult(&mut scaled, &one, multiplier.b.as_ptr(), 255);
            blst_p2_to_affine(&mut network, &scaled);
        }
        blst_p1_to_affine(&mut affine, &point);
    }
    let mut out = [0; SEALED];
    out[..POINT].copy_from_slice(&commitment(&multiplier));
    out[POINT..][..BLOCK].copy_from_slice(xor(sigma, &mask(&affine, &network)).as_slice());
    out[POINT + BLOCK..].copy_from_slice(xor(plain, &sha256(&[b"IBE-H4", sigma])).as_slice());
    Some(out)
}

/// The 16 bytes, with the signature of their round. `None`: another round's
/// signature, or damaged bytes.
pub fn decrypt(sealed: &[u8; SEALED], signature: &Signature) -> Option<Zeroizing<[u8; BLOCK]>> {
    let committed: &[u8; POINT] = sealed.first_chunk()?;
    let other = second_group(committed)?;
    let mut point = blst_p1_affine::default();
    // SAFETY: the calls read the 48 bytes of `signature`, then the point.
    let sound = unsafe {
        blst_p1_uncompress(&mut point, signature.as_ptr()) == BLST_ERROR::BLST_SUCCESS
            && !blst_p1_affine_is_inf(&point)
            && blst_p1_affine_in_g1(&point)
    };
    sound.then_some(())?;
    let sigma = xor(&sealed[POINT..][..BLOCK], &mask(&point, &other));
    let plain = xor(&sealed[POINT + BLOCK..], &sha256(&[b"IBE-H4", sigma.as_slice()]));
    (commitment(&multiplier(&sigma, &plain)?) == *committed).then_some(plain)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn hex<const LENGTH: usize>(text: &str) -> [u8; LENGTH] {
        std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
    }

    /// Round 1000 as the network published it (tlock-rs, tests).
    pub fn round_1000() -> Signature {
        hex("b44679b9a59af2ec876b1a6b1ad52ea9b1615fc3982b19576350f93447cb1125e342b73a8dd2bacbe47e4b6b63ed5e39")
    }

    #[test]
    fn rounds_and_times_follow_the_network() {
        assert_eq!((time_of(1), round_at(FIRST), round_at(0)), (FIRST, 1, 1));
        // seen on the network on 26 December 2026
        assert_eq!(time_of(35_171_500), 1_798_317_864);
        for time in FIRST + 1_000..FIRST + 1_010 {
            let published = time_of(round_at(time));
            assert!((time..time + PERIOD).contains(&published), "never before the date");
        }
        assert!(time_of(u64::MAX) > time_of(1));
    }

    #[test]
    fn only_the_networks_signature_of_the_round_passes() {
        assert!(verify(1000, &round_1000()));
        assert!(!verify(1001, &round_1000()));
        let mut changed = round_1000();
        changed[20] ^= 1;
        assert!(!verify(1000, &changed));
        assert!(!verify(1000, &[0; SIGNATURE]));
        let mut infinity = [0; SIGNATURE];
        infinity[0] = 0xc0;
        assert!(!verify(1000, &infinity));
    }

    #[test]
    fn a_round_opens_what_is_encrypted_to_it_only() {
        for plain in [[7; BLOCK], [0; BLOCK], *b"ends with zero\0\0"] {
            let sealed = encrypt(1000, &plain).unwrap();
            assert_eq!(*decrypt(&sealed, &round_1000()).unwrap(), plain);
            assert_ne!(sealed, encrypt(1000, &plain).unwrap(), "never twice the same");
            assert!(decrypt(&encrypt(1001, &plain).unwrap(), &round_1000()).is_none());
        }
        assert_eq!(second_group(&PUBLIC_KEY).map(|_| ()), Some(()));
    }

    #[test]
    fn damaged_bytes_are_refused_without_a_panic() {
        let sealed = encrypt(1000, &[9; BLOCK]).unwrap();
        for byte in 0..SEALED {
            let mut changed = sealed;
            changed[byte] ^= 1;
            assert!(decrypt(&changed, &round_1000()).is_none(), "byte {byte}");
        }
        assert!(decrypt(&[0; SEALED], &round_1000()).is_none());
        assert!(decrypt(&[0xff; SEALED], &round_1000()).is_none());
        assert!(decrypt(&sealed, &[0; SIGNATURE]).is_none());
        let mut infinity = [0; SIGNATURE];
        infinity[0] = 0xc0;
        assert!(decrypt(&sealed, &infinity).is_none());
    }

    /// Made by tlock-rs 0.0.10, which follows drand's own tlock.
    #[test]
    fn what_the_reference_encrypted_opens() {
        for (plain, sealed) in REFERENCE {
            assert_eq!(*decrypt(&hex(sealed), &round_1000()).unwrap(), plain);
        }
    }

    const REFERENCE: [([u8; BLOCK], &str); 2] = [
        (
            *b"made by tlock-rs",
            "a22964f4ab3ac3c85a0c37d5f6e51ecac3ad1730178685a687861c6cb7cd600e5231c5e6cbf7efc032c991859bd313d417e42090298fd48c2322922366fd21edbcfbba876e445ffffc6c02e53114470a4b2d59af9e6d2ba38f2d8d3c293fea2065a201a6ad847ff65e9667b8d57602861496b9bef79b07dc90ab1c0428cf9ed9",
        ),
        (
            *b"zeros after it\0\0",
            "930a486cfc142c62132e8e5154a75aa4650203690e18ae7732659aeef7066e0b6087c98a91ea8767fc4917b6d09282601817645442c324257b11f68c13254085cfa0d5a970b45a1be273ef84a0c8ddf608479900e323fa21df731c2722ffb6cd9a5a8b861228482b1b2b1a2203beaa7bab442e2a2e63324c25c3d06bfcfe682d",
        ),
    ];
}
