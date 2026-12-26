//! The big numbers of the safety unlock, from AWS-LC (already in the viewer
//! for its secure connections): its squaring is written in assembly for each
//! processor. Every number wipes its memory when it goes.

use aws_lc_sys as ffi;
use std::ptr::{NonNull, null_mut};
use zeroize::Zeroizing;

pub struct Num(NonNull<ffi::BIGNUM>);

impl Drop for Num {
    fn drop(&mut self) {
        // SAFETY: the pointer came from BN_new and is freed once, here.
        unsafe { ffi::BN_clear_free(self.0.as_ptr()) }
    }
}

/// Room for the calculations.
struct Scratch(NonNull<ffi::BN_CTX>);

impl Scratch {
    fn new() -> Option<Self> {
        // SAFETY: no argument; a null answer (no memory) is refused.
        NonNull::new(unsafe { ffi::BN_CTX_new() }).map(Self)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // SAFETY: the pointer came from BN_CTX_new and is freed once, here.
        unsafe { ffi::BN_CTX_free(self.0.as_ptr()) }
    }
}

impl Num {
    fn new() -> Option<Self> {
        // SAFETY: no argument; a null answer (no memory) is refused.
        NonNull::new(unsafe { ffi::BN_new() }).map(Self)
    }

    /// Fill a new number with `write`, which answers 1 when it could.
    fn with(write: impl FnOnce(*mut ffi::BIGNUM) -> i32) -> Option<Self> {
        let out = Self::new()?;
        (write(out.0.as_ptr()) == 1).then_some(out)
    }

    pub fn from_bytes(big_endian: &[u8]) -> Option<Self> {
        let out = Self::new()?;
        // SAFETY: the pointer and the length are one slice's; `out` is alive.
        let done = unsafe { ffi::BN_bin2bn(big_endian.as_ptr(), big_endian.len(), out.0.as_ptr()) };
        (!done.is_null()).then_some(out)
    }

    pub fn from_word(word: u64) -> Option<Self> {
        Self::from_bytes(&word.to_be_bytes())
    }

    /// Big-endian, with zeros in front up to `length`; `None` when it does
    /// not fit.
    pub fn to_bytes(&self, length: usize) -> Option<Zeroizing<Vec<u8>>> {
        let mut out = Zeroizing::new(vec![0; length]);
        // SAFETY: `out` has the `length` bytes the call may write.
        (unsafe { ffi::BN_bn2bin_padded(out.as_mut_ptr(), length, self.0.as_ptr()) } == 1).then_some(out)
    }

    /// A random prime of exactly `bits` bits, its two highest set.
    pub fn prime(bits: i32) -> Option<Self> {
        // SAFETY: the three optional arguments may be null (bn.h).
        Self::with(|out| unsafe { ffi::BN_generate_prime_ex(out, bits, 0, null_mut(), null_mut(), null_mut()) })
    }

    pub fn minus_one(&self) -> Option<Self> {
        let one = Self::from_word(1)?;
        // SAFETY: three live numbers.
        Self::with(|out| unsafe { ffi::BN_sub(out, self.0.as_ptr(), one.0.as_ptr()) })
    }

    pub fn times(&self, other: &Self) -> Option<Self> {
        let scratch = Scratch::new()?;
        // SAFETY: three live numbers and their scratch room.
        Self::with(|out| unsafe { ffi::BN_mul(out, self.0.as_ptr(), other.0.as_ptr(), scratch.0.as_ptr()) })
    }

    pub fn modulo(&self, modulus: &Self) -> Option<Self> {
        let scratch = Scratch::new()?;
        // SAFETY: three live numbers and their scratch room; a zero modulus
        // answers 0.
        Self::with(|out| unsafe { ffi::BN_nnmod(out, self.0.as_ptr(), modulus.0.as_ptr(), scratch.0.as_ptr()) })
    }

    /// The remainder by a word that is not zero.
    pub fn modulo_word(&self, word: u64) -> u64 {
        // SAFETY: a live number; `word` is not zero (the callers' check).
        unsafe { ffi::BN_mod_word(self.0.as_ptr(), word) }
    }

    /// 2 to the power `exponent`, modulo `modulus` (odd or even).
    pub fn two_to(exponent: u64, modulus: &Self) -> Option<Self> {
        let (scratch, out) = (Scratch::new()?, Self::from_word(1)?.modulo(modulus)?);
        for bit in (0..u64::BITS - exponent.leading_zeros()).rev() {
            // SAFETY: live numbers and their scratch room; the result may be
            // one of the operands (bn.h).
            let done = unsafe {
                let (x, m, room) = (out.0.as_ptr(), modulus.0.as_ptr(), scratch.0.as_ptr());
                ffi::BN_mod_sqr(x, x, m, room) == 1 && (exponent >> bit & 1 == 0 || ffi::BN_mod_lshift1(x, x, m, room) == 1)
            };
            done.then_some(())?;
        }
        Some(out)
    }

    /// `self` to a secret power, modulo an odd `modulus` larger than it.
    pub fn power(&self, exponent: &Self, modulus: &Self) -> Option<Self> {
        let scratch = Scratch::new()?;
        let (a, e, m, room) = (self.0.as_ptr(), exponent.0.as_ptr(), modulus.0.as_ptr(), scratch.0.as_ptr());
        // SAFETY: live numbers and their scratch room; the last argument may
        // be null (bn.h).
        Self::with(|out| unsafe { ffi::BN_mod_exp_mont_consttime(out, a, e, m, room, null_mut()) })
    }
}

/// A number squared again and again modulo an odd one.
pub struct Squarer {
    value: Num,
    modulus: NonNull<ffi::BN_MONT_CTX>,
    scratch: Scratch,
}

impl Drop for Squarer {
    fn drop(&mut self) {
        // SAFETY: made by BN_MONT_CTX_new_for_modulus, freed once, here.
        unsafe { ffi::BN_MONT_CTX_free(self.modulus.as_ptr()) }
    }
}

impl Squarer {
    /// `start` must be smaller than `modulus`.
    pub fn new(start: &Num, modulus: &Num) -> Option<Self> {
        let scratch = Scratch::new()?;
        // SAFETY: live arguments; null (an even modulus, no memory) is refused.
        let modulus = NonNull::new(unsafe { ffi::BN_MONT_CTX_new_for_modulus(modulus.0.as_ptr(), scratch.0.as_ptr()) })?;
        let out = Self {
            value: Num::new()?,
            modulus,
            scratch,
        };
        // SAFETY: live numbers, their modulus and their scratch room.
        let done = unsafe { ffi::BN_to_montgomery(out.value.0.as_ptr(), start.0.as_ptr(), out.modulus.as_ptr(), out.scratch.0.as_ptr()) };
        (done == 1).then_some(out)
    }

    /// Square `times` times; `false` when the library could not.
    pub fn square(&mut self, times: u64) -> bool {
        let (x, m, room) = (self.value.0.as_ptr(), self.modulus.as_ptr(), self.scratch.0.as_ptr());
        // SAFETY: live numbers, their modulus and their scratch room; the
        // result may be one of the operands (bn.h).
        (0..times).all(|_| unsafe { ffi::BN_mod_mul_montgomery(x, x, x, m, room) } == 1)
    }

    pub fn value(&self) -> Option<Num> {
        let (x, m, room) = (self.value.0.as_ptr(), self.modulus.as_ptr(), self.scratch.0.as_ptr());
        // SAFETY: live numbers, their modulus and their scratch room.
        Num::with(|out| unsafe { ffi::BN_from_montgomery(out, x, m, room) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(number: &Num) -> u64 {
        u64::from_be_bytes(number.to_bytes(8).unwrap().as_slice().try_into().unwrap())
    }

    #[test]
    fn small_numbers_calculate_right() {
        let n = |x| Num::from_word(x).unwrap();
        assert_eq!(word(&n(7).times(&n(6)).unwrap()), 42);
        assert_eq!(word(&n(100).modulo(&n(33)).unwrap()), 1);
        assert_eq!(n(100).modulo_word(7), 2);
        assert_eq!(word(&n(1).minus_one().unwrap()), 0);
        // even and odd moduli
        assert_eq!(word(&Num::two_to(10, &n(1000)).unwrap()), 24);
        assert_eq!(word(&Num::two_to(0, &n(1000)).unwrap()), 1);
        assert_eq!(word(&n(3).power(&n(5), &n(101)).unwrap()), 41);
        let mut squarer = Squarer::new(&n(3), &n(101)).unwrap();
        assert!(squarer.square(3));
        assert_eq!(word(&squarer.value().unwrap()), 6561 % 101);
        assert!(Squarer::new(&n(3), &n(100)).is_none(), "an even modulus");
        assert!(n(300).to_bytes(1).is_none());
        assert!(n(5).modulo(&n(0)).is_none());
    }
}
