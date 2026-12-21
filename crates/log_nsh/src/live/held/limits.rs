//! Held: the limits, keys and small helpers of a Live Log Space.

use super::*;

pub use crate::ws::live::{BROWSER_KEY, TERMINAL_KEY, key_of_path}; // layout shim: ticket 17
pub use log_core::live::LOGCAT_KEY;

/// The local clock, as Breaks write it (`10:07:07`).
pub fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// `1,204`.
pub fn grouped(n: usize) -> String {
    crate::kit::grouped(n)
}

pub use crate::ws::live::{Limits, Top}; // layout shim: ticket 17

/// A lost connection: since when, which try comes next (1 after the
/// connection dropped, one more after each failed try), and when.
#[derive(Clone, PartialEq, Debug)]
pub struct Lost {
    pub at: String,
    pub tries: u32,
    pub next: Instant,
    /// Why the last try failed (the source's Problem), when it said.
    pub why: Option<String>,
}

/// The wait before the source's next try after `tries` failed ones: the
/// source doubles it from 1 s up to 30 s (`RemoteFileSource::run`).
pub fn backoff(tries: u32) -> Duration {
    Duration::from_secs(1u64 << tries.saturating_sub(1).min(5)).min(Duration::from_secs(30))
}
