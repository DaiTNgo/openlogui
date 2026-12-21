//! Row Order: how the rows of a Log Space are ordered (openspec change
//! `row-order`).

use serde::{Deserialize, Serialize};

/// How the rows of a Log Space are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RowOrder {
    /// In the order the app got the lines. Live Log Space only.
    Received,
    /// Merged by timestamp.
    Time,
    /// One file after another, each in its own line order.
    File,
    /// Each Rotation Chain in File order, merged by Time with the other
    /// files. Static Log Space only.
    Auto,
}

impl RowOrder {
    /// What a Log Space of this kind starts with: Received for a Live one,
    /// Auto for a Static one.
    pub fn default_for(live: bool) -> Self {
        if live { RowOrder::Received } else { RowOrder::Auto }
    }

    /// The value as `get_state` reports it.
    pub fn name(self) -> &'static str {
        match self {
            RowOrder::Received => "received",
            RowOrder::Time => "time",
            RowOrder::File => "file",
            RowOrder::Auto => "auto",
        }
    }

    /// Whether the rows are merged by timestamp, so Clock Offset applies
    /// and the rows are in time order (Auto is, when its lanes are).
    pub fn is_time(self) -> bool {
        self == RowOrder::Time
    }

    /// Whether this value can be chosen in a Log Space of this kind.
    pub fn allowed(self, live: bool) -> bool {
        match self {
            RowOrder::Received => live,
            RowOrder::Auto => !live,
            RowOrder::Time | RowOrder::File => true,
        }
    }
}

/// Which way the numbers of a Rotation Chain count (`app.log.1`, `app.log.2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RotationNumbering {
    /// A higher number is older, as in logrotate.
    #[default]
    HigherIsOlder,
    /// A higher number is newer.
    HigherIsNewer,
}

/// The name of the environment variable that gives a new Live Log Space
/// another Row Order than Received when none is kept with it: `time` or
/// `file`. For tests that read a merged timeline, and for trying the old
/// behavior; the Log Space menu is the way a user changes it.
pub const ENV_LIVE_ORDER: &str = "LOG_NSH_LIVE_ROW_ORDER";

/// What [`ENV_LIVE_ORDER`] says: `value` is its content (None: not set).
fn parse_live_default(value: Option<&str>) -> RowOrder {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("time") => RowOrder::Time,
        Some("file") => RowOrder::File,
        _ => RowOrder::default_for(true),
    }
}

/// The Row Order a Live Log Space has when none is kept with it: Received,
/// unless [`ENV_LIVE_ORDER`] says another.
pub fn live_default() -> RowOrder {
    parse_live_default(std::env::var(ENV_LIVE_ORDER).ok().as_deref())
}

/// `order` when it holds each place `0..n` once, else the places as added.
pub fn listed_order(order: &[usize], n: usize) -> Vec<usize> {
    let mut seen = vec![false; n];
    let valid = order.len() == n
        && order.iter().all(|&i| {
            let fresh = i < n && !seen[i];
            if fresh {
                seen[i] = true;
            }
            fresh
        });
    if valid { order.to_vec() } else { (0..n).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_kind() {
        assert_eq!(RowOrder::default_for(true), RowOrder::Received);
        assert_eq!(RowOrder::default_for(false), RowOrder::Auto);
    }

    #[test]
    fn a_kind_allows_its_own_values() {
        assert!(RowOrder::Received.allowed(true) && !RowOrder::Received.allowed(false));
        assert!(RowOrder::Auto.allowed(false) && !RowOrder::Auto.allowed(true));
        assert!(RowOrder::Time.allowed(true) && RowOrder::File.allowed(false));
    }

    #[test]
    fn the_environment_names_a_live_default_and_anything_else_is_received() {
        assert_eq!(parse_live_default(None), RowOrder::Received);
        assert_eq!(parse_live_default(Some("time")), RowOrder::Time);
        assert_eq!(parse_live_default(Some(" Time ")), RowOrder::Time);
        assert_eq!(parse_live_default(Some("file")), RowOrder::File);
        // Auto is not for a Live Log Space.
        assert_eq!(parse_live_default(Some("auto")), RowOrder::Received);
        assert_eq!(parse_live_default(Some("")), RowOrder::Received);
    }
}
