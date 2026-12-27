//! The safety unlock: the time-lock puzzle of Rivest, Shamir and Wagner
//! ("Time-lock puzzles and timed-release crypto", 1996). Its answer is a
//! number squared `steps` times modulo `n`. Whoever makes it takes a short
//! cut through the two primes of `n` and forgets them; anyone else squares
//! one step after the other, so more computers do not help.
//!
//! The work is done modulo `n` times a prime of 64 bits (Rivest's check of
//! 1999): the part modulo that prime can be calculated apart, at once, which
//! shows a mistake of the memory before it costs more than a minute.

use crate::{
    bn::{Num, Squarer},
    seal,
};
use zeroize::Zeroizing;

/// The hours the author can choose; the first is the default.
pub const HOURS: [u32; 6] = [24, 48, 72, 7 * 24, 14 * 24, 30 * 24];
/// Steps in a second, for a format 1 lock: measured with this code on a fast
/// home processor (Ryzen 9 5900X: 1.65 million, December 2026). Part of the
/// format, never measured on the author's computer: a slow one would make
/// weak locks.
pub const SPEED: u64 = 1_700_000;

/// The steps done for real when a puzzle is made: more than the bits of `n`,
/// so that the short cut is one.
const TRIAL: u64 = 5_000;

const PRIME_BITS: i32 = 992;
const N: usize = 248;
/// `n` and the check together: 2048 bits, the size the squaring is fastest at.
const WHOLE: usize = N + 8;

pub fn steps(hours: u32) -> u64 {
    u64::from(hours) * 3600 * SPEED
}

/// The squarings a second this computer does, over half a second: only to
/// show how long a safety unlock would take on it, never to choose its steps.
/// `None`: the library could not. Never on the frame.
pub fn measure() -> Option<u64> {
    const PART: u64 = 200_000;
    // only the size of the numbers counts
    let mut solver = Solver::new(&Puzzle {
        steps: u64::MAX,
        n: vec![0xff; N],
        start: vec![0x5a; N],
        check: u64::MAX,
    })?;
    // the best of a few parts: the one other programs disturbed the least
    let mut speed = 0;
    for _ in 0..5 {
        let start = std::time::Instant::now();
        solver.run(PART).then_some(())?;
        speed = speed.max((PART as f64 / start.elapsed().as_secs_f64()) as u64);
    }
    Some(speed).filter(|speed| *speed > 0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    pub steps: u64,
    /// The product of two forgotten primes, big-endian.
    pub n: Vec<u8>,
    /// The number to square, big-endian.
    pub start: Vec<u8>,
    /// The check's prime.
    pub check: u64,
}

/// The puzzle's answer: a secret.
pub struct Answer(pub(crate) Zeroizing<Vec<u8>>);

/// Where a solver stands, to go on later or on another computer.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Progress {
    pub done: u64,
    #[serde(with = "crate::file::base64")]
    pub value: Vec<u8>,
}

fn times(a: u64, b: u64, modulus: u64) -> u64 {
    (u128::from(a) * u128::from(b) % u128::from(modulus)) as u64
}

fn power(mut base: u64, mut exponent: u64, modulus: u64) -> u64 {
    let mut out = 1 % modulus;
    base %= modulus;
    while exponent > 0 {
        if exponent & 1 == 1 {
            out = times(out, base, modulus);
        }
        base = times(base, base, modulus);
        exponent >>= 1;
    }
    out
}

impl Puzzle {
    /// A new puzzle and its answer. `None`: the system gave no random numbers.
    pub fn make(steps: u64) -> Option<(Self, Answer)> {
        let (p, q, check) = (Num::prime(PRIME_BITS)?, Num::prime(PRIME_BITS)?, Num::prime(64)?);
        let n = p.times(&q)?;
        let start = Num::from_bytes(&seal::random::<N>()?)?.modulo(&n)?;
        let short_cut = Num::two_to(steps, &p.minus_one()?.times(&q.minus_one()?)?)?;
        let answer = start.power(&short_cut, &n)?;
        let puzzle = Self {
            steps,
            n: n.to_bytes(N)?.to_vec(),
            start: start.to_bytes(N)?.to_vec(),
            check: u64::from_be_bytes(check.to_bytes(8)?.as_slice().try_into().ok()?),
        };
        let answer = Answer(answer.to_bytes(N)?);
        (puzzle.sound() && puzzle.agrees(&answer, [&p, &q])?).then_some((puzzle, answer))
    }

    /// Calculate the answer again on other ways: a mistake of this computer
    /// here would make a lock whose safety unlock ends on nothing.
    fn agrees(&self, answer: &Answer, primes: [&Num; 2]) -> Option<bool> {
        let (n, start) = (Num::from_bytes(&self.n)?, Num::from_bytes(&self.start)?);
        let answer = Num::from_bytes(&answer.0)?;
        // the answer, apart for each prime
        let mut same = true;
        let mut others = Vec::new();
        for prime in primes {
            let other = prime.minus_one()?;
            let part = start.modulo(prime)?.power(&Num::two_to(self.steps, &other)?, prime)?;
            same &= part.to_bytes(N)? == answer.modulo(prime)?.to_bytes(N)?;
            others.push(other);
        }
        // the first steps, as the safety unlock does them, against the short cut
        let mut solver = Solver::new(&Self {
            steps: TRIAL,
            ..self.clone()
        })?;
        solver.run(TRIAL);
        let short_cut = Num::two_to(TRIAL, &others[0].times(&others[1])?)?;
        Some(same && solver.answer()?.0 == start.power(&short_cut, &n)?.to_bytes(N)?)
    }

    /// Whether a file's puzzle has the sizes and the kind of numbers of ours.
    pub fn sound(&self) -> bool {
        self.steps > 0
            && self.n.len() == N
            && self.start.len() == N
            && self.n[0] >> 7 == 1
            && self.n[N - 1] & 1 == 1
            && self.start < self.n
            && self.check >> 63 == 1
            && self.check & 1 == 1
    }
}

/// The work itself, on one core.
pub struct Solver {
    done: u64,
    steps: u64,
    n: Num,
    check: u64,
    /// `start` modulo `check`.
    small: u64,
    squarer: Squarer,
}

impl Solver {
    pub fn new(puzzle: &Puzzle) -> Option<Self> {
        Self::at(puzzle, 0, &puzzle.start)
    }

    /// Go on from `progress`; `None` when it is not this puzzle's, or damaged.
    pub fn resume(puzzle: &Puzzle, progress: &Progress) -> Option<Self> {
        let solver = Self::at(puzzle, progress.done, &progress.value)?;
        solver.right().then_some(solver)
    }

    fn at(puzzle: &Puzzle, done: u64, value: &[u8]) -> Option<Self> {
        (puzzle.sound() && done <= puzzle.steps && value.len() <= WHOLE).then_some(())?;
        let n = Num::from_bytes(&puzzle.n)?;
        let whole = n.times(&Num::from_word(puzzle.check)?)?;
        let value = Num::from_bytes(value)?.modulo(&whole)?;
        Some(Self {
            done,
            steps: puzzle.steps,
            check: puzzle.check,
            small: Num::from_bytes(&puzzle.start)?.modulo_word(puzzle.check),
            squarer: Squarer::new(&value, &whole)?,
            n,
        })
    }

    pub fn done(&self) -> u64 {
        self.done
    }

    pub fn finished(&self) -> bool {
        self.done == self.steps
    }

    /// Up to `steps` more steps; `false` when the library could not.
    pub fn run(&mut self, steps: u64) -> bool {
        let steps = steps.min(self.steps - self.done);
        self.done += steps;
        self.squarer.square(steps)
    }

    /// Whether every step until now was right, as far as the check tells.
    pub fn right(&self) -> bool {
        // the check is a prime, so powers modulo it repeat every `check - 1`
        let expected = power(self.small, power(2, self.done, self.check - 1), self.check);
        self.squarer.value().is_some_and(|value| value.modulo_word(self.check) == expected)
    }

    pub fn progress(&self) -> Option<Progress> {
        Some(Progress {
            done: self.done,
            value: self.squarer.value()?.to_bytes(WHOLE)?.to_vec(),
        })
    }

    /// The answer, once finished.
    pub fn answer(&self) -> Option<Answer> {
        (self.finished() && self.right()).then_some(())?;
        self.squarer.value()?.modulo(&self.n)?.to_bytes(N).map(Answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_long_way_gives_the_short_cuts_answer() {
        let (puzzle, answer) = Puzzle::make(20_011).unwrap();
        let mut solver = Solver::new(&puzzle).unwrap();
        assert!(solver.answer().is_none(), "not before the end");
        while !solver.finished() {
            assert!(solver.run(3_000) && solver.right());
        }
        assert_eq!(solver.done(), 20_011);
        assert_eq!(*solver.answer().unwrap().0, *answer.0);
        assert_ne!(puzzle.n, Puzzle::make(20_011).unwrap().0.n, "each puzzle has its own primes");
    }

    #[test]
    fn a_mistake_while_a_puzzle_is_made_is_found() {
        let (p, q) = (Num::prime(PRIME_BITS).unwrap(), Num::prime(PRIME_BITS).unwrap());
        let n = p.times(&q).unwrap();
        let start = Num::from_bytes(&[90; N]).unwrap().modulo(&n).unwrap();
        let order = p.minus_one().unwrap().times(&q.minus_one().unwrap()).unwrap();
        let answer = |steps| {
            let answer = start.power(&Num::two_to(steps, &order).unwrap(), &n).unwrap();
            Answer(answer.to_bytes(N).unwrap())
        };
        let bytes = |number: &Num| number.to_bytes(N).unwrap().to_vec();
        let puzzle = Puzzle {
            steps: 7_000_000,
            n: bytes(&n),
            start: bytes(&start),
            check: u64::from_be_bytes(Num::prime(64).unwrap().to_bytes(8).unwrap().as_slice().try_into().unwrap()),
        };
        let right = answer(7_000_000);
        assert_eq!(puzzle.agrees(&right, [&p, &q]), Some(true));
        assert_eq!(puzzle.agrees(&answer(7_000_001), [&p, &q]), Some(false), "one step too many");
        let mut wrong = Answer(right.0.clone());
        wrong.0[200] ^= 1;
        assert_eq!(puzzle.agrees(&wrong, [&p, &q]), Some(false), "one wrong bit in the answer");
        for byte in [30, 200] {
            let mut wrong = puzzle.clone();
            wrong.n[byte] ^= 2;
            assert_eq!(wrong.agrees(&right, [&p, &q]), Some(false), "one wrong bit in n");
            let mut wrong = puzzle.clone();
            wrong.start[byte] ^= 2;
            assert_eq!(wrong.agrees(&right, [&p, &q]), Some(false), "one wrong bit in the number to square");
        }
        let wrong = Puzzle {
            steps: 7_000_002,
            ..puzzle
        };
        assert_eq!(wrong.agrees(&right, [&p, &q]), Some(false), "other steps");
    }

    #[test]
    fn a_stopped_solver_goes_on_and_a_damaged_state_is_refused() {
        let (puzzle, answer) = Puzzle::make(5_000).unwrap();
        let mut first = Solver::new(&puzzle).unwrap();
        first.run(1_234);
        let state = first.progress().unwrap();
        let state: Progress = serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        let mut second = Solver::resume(&puzzle, &state).unwrap();
        assert_eq!(second.done(), 1_234);
        second.run(u64::MAX);
        assert_eq!(*second.answer().unwrap().0, *answer.0);

        let mut flipped = state.clone();
        flipped.value[100] ^= 4;
        assert!(Solver::resume(&puzzle, &flipped).is_none(), "one wrong bit");
        let skipped = Progress {
            done: 4_999,
            ..state.clone()
        };
        assert!(Solver::resume(&puzzle, &skipped).is_none(), "steps not done");
        let beyond = Progress {
            done: 5_001,
            ..state.clone()
        };
        assert!(Solver::resume(&puzzle, &beyond).is_none());
        let long = Progress {
            value: vec![1; WHOLE + 1],
            ..state.clone()
        };
        assert!(Solver::resume(&puzzle, &long).is_none());
        assert!(Solver::resume(&Puzzle::make(5_000).unwrap().0, &state).is_none(), "another lock's");
    }

    #[test]
    fn a_puzzle_of_other_sizes_is_refused() {
        let puzzle = Puzzle::make(1).unwrap().0;
        assert!(puzzle.sound());
        let mut wrong = vec![puzzle.clone(); 7];
        wrong[0].steps = 0;
        wrong[1].n.pop();
        wrong[2].n[N - 1] ^= 1;
        wrong[3].n[0] = 0;
        wrong[4].check = 4;
        wrong[5].start = wrong[5].n.clone();
        wrong[6].start.clear();
        for (index, puzzle) in wrong.iter().enumerate() {
            assert!(!puzzle.sound() && Solver::new(puzzle).is_none(), "{index}");
        }
    }

    #[test]
    fn a_computer_has_a_speed() {
        assert!(measure().unwrap() > 10_000);
    }

    #[test]
    fn a_day_is_the_shortest_choice_and_the_default() {
        assert_eq!(HOURS[0], 24);
        assert!(HOURS.is_sorted());
        assert_eq!(steps(24), 146_880_000_000);
    }
}
