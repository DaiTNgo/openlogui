//! Held: the limits, keys and small helpers of a Live Log Space.

use super::*;

/// The `format_key` of every Browser Console source.
pub const BROWSER_KEY: &str = "browser-console";
/// The key every Logcat's Log Format is kept by: the built-in "logcat"
/// format's glob (`logcat*`) picks it on its own.
pub use log_core::live::LOGCAT_KEY;

/// The key a Log Terminal's Log Format is kept by (a command's output has no
/// file name of its own).
pub const TERMINAL_KEY: &str = "terminal";

/// The `format_key` of a followed file at `path` on a Device: its name.
pub fn key_of_path(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// The local clock, as Breaks write it (`10:07:07`).
pub fn now() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

/// `1,204`.
pub fn grouped(n: usize) -> String {
    crate::kit::grouped(n)
}

/// The settings a Live file reads by (Settings › Live & remote).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Live Window: the newest lines each Remote File keeps.
    pub window: usize,
    /// Load More Step: older lines one Load more adds.
    pub step: usize,
    /// Full Read Limit: the most lines a file may hold.
    pub full: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { window: 100_000, step: 10_000, full: 2_000_000 }
    }
}

/// What the Break above a file's oldest line held says.
#[derive(Clone, PartialEq, Debug)]
pub enum Top {
    /// The file is held from its first line: no Break.
    Start,
    /// Older lines left the Live Window.
    Left,
    /// Load more is reading `want` older lines; `got` so far.
    Loading { want: usize, got: usize },
    /// More lines held than the Live Window: new lines no longer push them out.
    Extended,
    /// Held from the first line of `top`, the file of the oldest line held
    /// (the file followed, or a Rotated File read above it); `next`, the
    /// Generation before it (a Rotated File), is on the Device: Load more
    /// reads it.
    Generation { top: String, next: EarlierFile },
    /// As many lines held as the Full Read Limit.
    Limit,
    /// Cleared at this time; this many lines were freed.
    Cleared { at: String, freed: usize },
}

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
