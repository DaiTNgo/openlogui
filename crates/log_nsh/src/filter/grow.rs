//! The rows that pass the Filter grow by the batch (ticket 07 of `rebuild-on-change`).
//!
//! When `worked::Memory` says a run is [`Answer::Grown`] from `from`, the rows before it
//! passed (or not) as the last run found: only the rows from `from` on are tested, and the
//! ones of them that pass join the rows kept from last time. Anything the new rows can
//! change in the old ones makes the run test all rows: a relative time bound (`-5m`: the
//! newest time moves), or a day the times are read against that moved.

use crate::filter::worked::Answer;
use crate::filter::compute::time_check;
use log_core::filter::FilterPass;
use log_core::row_set::RowSet;
use log_core::view_settings::TimeCheck;

fn time_bound_is_relative(typed: &str) -> bool {
    matches!(time_check(typed), TimeCheck::Relative)
}

/// What the last committed run of the passing rows left: the rows and the day (`anchor_day`
/// of the index) a time of day was read against.
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    pub rows: FilterPass,
    pub anchor: f64,
}

/// A run that may test only the rows from `from` on.
#[derive(Clone, Debug)]
pub(crate) struct Grow {
    pub from: usize,
    kept: Kept,
    timed: bool,
}

impl Grow {
    /// `None`: test all rows. `answer` is what the memory said; `kept` what the last run left.
    pub fn new(answer: Answer, time_from: &str, time_to: &str, kept: Option<Kept>) -> Option<Grow> {
        let Answer::Grown { from } = answer else { return None };
        // The newest time decides the old rows too.
        if time_bound_is_relative(time_from) || time_bound_is_relative(time_to) {
            return None;
        }
        // No set is kept when every row passes (no Filter in effect): nothing to build on.
        let kept = kept.filter(|k| matches!(k.rows, FilterPass::Rows(_)))?;
        let timed = !time_from.trim().is_empty() || !time_to.trim().is_empty();
        Some(Grow { from, kept, timed })
    }

    /// The row to start testing at, given the index's `anchor_day` now; `0` when the old rows
    /// may have changed.
    pub fn start(&self, anchor_now: f64) -> usize {
        if self.timed && self.kept.anchor != anchor_now { 0 } else { self.from }
    }

    /// The rows that pass now, from the rows `tail` (tested from `start`).
    pub fn join(&self, start: usize, tail: RowSet) -> FilterPass {
        if start == 0 {
            return FilterPass::from(tail);
        }
        self.kept.rows.grown(start, &tail).unwrap_or_else(|| FilterPass::from(tail))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::worked::Reason;

    fn kept(rows: Vec<usize>) -> Option<Kept> {
        Some(Kept { rows: FilterPass::from(rows), anchor: 100.0 })
    }

    #[test]
    fn grown_tests_only_the_new_rows_and_joins_them() {
        let g = Grow::new(Answer::Grown { from: 10 }, "", "", kept(vec![2, 5, 9])).unwrap();
        assert_eq!(g.start(100.0), 10);
        assert_eq!(g.join(10, RowSet::from(vec![11, 14])), vec![2, 5, 9, 11, 14]);
    }

    #[test]
    fn again_tests_all_rows() {
        assert!(Grow::new(Answer::Again { reason: Reason::Filter }, "", "", kept(vec![1])).is_none());
    }

    #[test]
    fn a_relative_time_bound_tests_all_rows_every_batch() {
        for (from, to) in [("-5m", ""), ("", "-30s"), ("-1h", "10:00")] {
            assert!(Grow::new(Answer::Grown { from: 10 }, from, to, kept(vec![1])).is_none(), "{from} {to}");
        }
        // A time of day as typed does not move with the rows.
        assert!(Grow::new(Answer::Grown { from: 10 }, "09:00", "", kept(vec![1])).is_some());
    }

    #[test]
    fn no_rows_kept_or_all_rows_passing_tests_all_rows() {
        assert!(Grow::new(Answer::Grown { from: 10 }, "", "", None).is_none());
        let all = Some(Kept { rows: FilterPass::All { rows: 10 }, anchor: 0.0 });
        assert!(Grow::new(Answer::Grown { from: 10 }, "", "", all).is_none());
    }

    #[test]
    fn a_moved_day_tests_all_rows_only_when_a_time_range_is_set() {
        let timed = Grow::new(Answer::Grown { from: 10 }, "09:00", "", kept(vec![1])).unwrap();
        assert_eq!(timed.start(200.0), 0);
        assert_eq!(timed.join(0, RowSet::from(vec![3])), vec![3]);
        let untimed = Grow::new(Answer::Grown { from: 10 }, "", "", kept(vec![1])).unwrap();
        assert_eq!(untimed.start(200.0), 10);
    }
}
