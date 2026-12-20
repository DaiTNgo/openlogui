//! Recounting over the Scope, Filter or Search (task 3.3, design D7, change
//! `line-patterns`): the counts of every pattern over the counted rows, from
//! the per-pattern row sets, reading no text; and when to do it.

use super::counts::{self, Counted, TimeSpan};
use super::drain::PatternId;
use super::table::{PatternRows, PatternTable};
use crate::row_set::RowSet;
use rayon::prelude::*;
use std::time::{Duration, Instant};

/// A refresh waits for this long without a change.
pub const PAUSE: Duration = Duration::from_millis(100);

/// There are at most this many refreshes a second.
pub const MAX_PER_SECOND: u32 = 4;

/// The counts of every pattern over the counted rows.
#[derive(Debug, Clone, Default)]
pub struct Recount {
    /// Counted lines in all: the shares are over it.
    pub total: usize,
    pub span: Option<TimeSpan>,
    /// A pattern and its counts, in id order; those with no counted line are
    /// left out.
    pub patterns: Vec<(PatternId, Counted)>,
    /// "Other messages", when it has counted lines.
    pub other: Option<Counted>,
}

impl Recount {
    pub fn get(&self, id: PatternId) -> Option<&Counted> {
        if id.is_other() {
            return self.other.as_ref();
        }
        self.patterns.binary_search_by_key(&id, |(i, _)| *i).ok().map(|i| &self.patterns[i].1)
    }
}

/// Count every pattern of `table` over `counted`. `time_of` gives the time of
/// a row (`None` when it has none).
pub fn recount(
    table: &PatternTable,
    rows: &PatternRows,
    counted: &RowSet,
    time_of: &(dyn Fn(usize) -> Option<f64> + Sync),
) -> Recount {
    let span = counts::time_span(counted, time_of);
    let mut patterns: Vec<(PatternId, Counted)> = table
        .ids()
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter_map(|id| {
            let set = rows.rows(id);
            if set.is_empty() {
                return None;
            }
            let c = counts::count(set, counted, span, time_of);
            (c.count > 0).then_some((id, c))
        })
        .collect();
    patterns.sort_by_key(|(id, _)| *id);
    let other = {
        let set = rows.rows(PatternId::OTHER);
        (!set.is_empty())
            .then(|| counts::count(set, counted, span, time_of))
            .filter(|c| c.count > 0)
    };
    Recount { total: counted.len(), span, patterns, other }
}

/// When a recount runs: after a pause of [`PAUSE`] since the last change, and
/// never more than [`MAX_PER_SECOND`] times a second.
#[derive(Debug, Clone, Default)]
pub struct Refresher {
    changed: Option<Instant>,
    ran: Option<Instant>,
}

impl Refresher {
    /// Something the counts depend on changed.
    pub fn changed(&mut self, now: Instant) {
        self.changed = Some(now);
    }

    /// Whether a recount is wanted at `now`; asking says it was started.
    pub fn due(&mut self, now: Instant) -> bool {
        let Some(at) = self.changed else { return false };
        let quiet = now.saturating_duration_since(at) >= PAUSE;
        let spaced = self.ran.is_none_or(|r| now.saturating_duration_since(r) >= Duration::from_secs(1) / MAX_PER_SECOND);
        if quiet && spaced {
            self.changed = None;
            self.ran = Some(now);
            true
        } else {
            false
        }
    }

    /// When to ask again, if a refresh is waiting.
    pub fn next_check(&self, now: Instant) -> Option<Instant> {
        let at = self.changed?;
        let quiet = at + PAUSE;
        let spaced = self.ran.map_or(now, |r| r + Duration::from_secs(1) / MAX_PER_SECOND);
        Some(quiet.max(spaced))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::LogLevel;
    use crate::pattern::mask::Analyzed;
    use crate::pattern::table::LineInfo;

    fn feed(t: &mut PatternTable, line: usize, m: &str) {
        let info = LineInfo { level: LogLevel::Info, module: None, timed: true };
        t.feed(0, line, &Analyzed::new(m), info);
    }

    fn secs(r: usize) -> Option<f64> {
        Some(r as f64)
    }

    #[test]
    fn every_pattern_is_counted_over_the_counted_rows() {
        let mut t = PatternTable::new();
        for (i, m) in ["alpha one", "beta two three", "alpha one", "alpha one", "beta two three"].iter().enumerate() {
            feed(&mut t, i, m);
        }
        let rows = t.rowsets((0..5).map(|l| (0, l)));
        // All rows, then only the last three.
        let all = recount(&t, &rows, &(0..5).collect(), &secs);
        assert_eq!(all.total, 5);
        assert_eq!(all.get(PatternId(0)).unwrap().count, 3);
        assert_eq!(all.get(PatternId(1)).unwrap().count, 2);
        let tail = recount(&t, &rows, &(2..5).collect(), &secs);
        assert_eq!(tail.get(PatternId(0)).unwrap().count, 2);
        assert_eq!(tail.get(PatternId(1)).unwrap().count, 1);
        assert_eq!(tail.span.map(|s| (s.from, s.to)), Some((2.0, 4.0)));
    }

    #[test]
    fn a_pattern_with_no_counted_line_is_left_out() {
        let mut t = PatternTable::new();
        feed(&mut t, 0, "alpha one");
        feed(&mut t, 1, "beta two three");
        let rows = t.rowsets((0..2).map(|l| (0, l)));
        let r = recount(&t, &rows, &(0..1).collect(), &secs);
        assert!(r.get(PatternId(1)).is_none());
        assert_eq!(r.patterns.len(), 1);
    }

    #[test]
    fn the_refresh_waits_for_a_pause() {
        let mut r = Refresher::default();
        let t0 = Instant::now();
        assert!(!r.due(t0));
        r.changed(t0);
        assert!(!r.due(t0 + Duration::from_millis(50)));
        // A new change moves the pause.
        r.changed(t0 + Duration::from_millis(80));
        assert!(!r.due(t0 + Duration::from_millis(150)));
        assert!(r.due(t0 + Duration::from_millis(180)));
        assert!(!r.due(t0 + Duration::from_millis(200)));
    }

    #[test]
    fn there_are_at_most_four_refreshes_a_second() {
        let mut r = Refresher::default();
        let t0 = Instant::now();
        r.changed(t0);
        assert!(r.due(t0 + PAUSE));
        // Changed again at once: quiet for the pause, but too soon.
        r.changed(t0 + PAUSE);
        assert!(!r.due(t0 + PAUSE * 2));
        assert!(r.due(t0 + PAUSE + Duration::from_millis(250)));
        assert!(r.next_check(t0).is_none());
    }
}
