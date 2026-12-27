//! Time lock (docs/TIMELOCK.md): a text in a file that nobody can open before
//! a date. Any one of three things gives the file's key back:
//!
//! - the date (`beacon`): the key is encrypted to a signature that a public
//!   network publishes at that moment, and that does not exist before;
//! - the safety unlock (`puzzle`): hours of squarings that can only be done
//!   one after the other;
//! - a keyholder (`keyholder`), when the author chose one.
//!
//! No part of it holds a secret of ours, so an edited viewer opens nothing
//! earlier. The viewer and the Unlocker (`aurora-unlock`) share this crate.

pub mod beacon;
mod bn;
pub mod clipboard;
pub mod file;
pub mod keyholder;
pub mod net;
pub mod puzzle;
mod seal;
pub mod store;
pub mod words;

pub use file::{Error, Lock, Opened, Rules, check_dates};

/// The longest a text may be, in bytes.
pub const MAX_TEXT: usize = 64 * 1024;
/// The shortest and the longest time before a lock opens, in seconds.
pub const SHORTEST: u64 = 60;
pub const LONGEST: u64 = 365 * 24 * 60 * 60;
/// The least time between a random date's two ends, in seconds.
pub const NARROWEST: u64 = 120;
/// The end of a lock's file name.
pub const EXTENSION: &str = "heartlock";
