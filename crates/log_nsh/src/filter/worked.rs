//! What a View last worked out, and whether a new run can build on it.
//!
//! A Live batch that only appends rows keeps the Log Space's
//! [`Build`] (its key and `Space::lineage`): the rows already there did not
//! change. If the inputs of the work are the same too, the work of the old rows
//! stands and only the rows from `from` on are new: [`Answer::Grown`]. A batch
//! that merged lines in above the last row has another lineage, but says how
//! many rows stand (`Space::rows_shared_with`): that is `Grown` too, with
//! `from` below the rows covered, so what is kept past `from` is cut first.
//! Anything else, the work is done over all rows: [`Answer::Again`], with the
//! reason.
//!
//! This type knows nothing of the Filter's or the paint's internals: a work
//! brings its own inputs ([`Inputs`]), and says which of them changed. The
//! passing rows (`filter/compute.rs`, ticket 07) and the paints (ticket 08) each
//! hold one `Memory`, and ask it at the start of a run.

use log_core::filter::FilterState;
use crate::highlight::paint::Rule;

/// Which rows a run was on: the Log Space's `SharedSpace::key` and `Space::lineage`
/// (the same as `spaces::Build`, kept here so `filter` does not import `spaces`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Build {
    pub key: u64,
    pub lineage: u64,
}

/// Why the work is done over all rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// Nothing worked out yet (or the last run never finished).
    First,
    /// Another Log Space (or the same one shown whole or by one file).
    LogSpace,
    /// The rows were built again (trim, Row Order, a file rewritten): the old ones may differ.
    Lineage,
    /// Fewer rows than covered: the rows are not the ones worked out.
    Shrunk,
    Filter,
    TimeRange,
    Rules,
}

/// What a run may do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// The same Log Space and inputs as the last finished run: its work of
    /// rows `..from` stands, rows `from..` are to be worked out. `from` is at
    /// most the rows that run covered; it is less when rows from there on
    /// moved, and what was kept of them goes.
    Grown { from: usize },
    /// Work every row out again.
    Again { reason: Reason },
}

/// The inputs of one kind of work. `differs` gives the reason of the first one that changed.
pub trait Inputs: PartialEq {
    fn differs(&self, now: &Self) -> Option<Reason>;
}

/// The inputs of the passing rows: the Filter and the Time Range as typed.
/// (A relative bound such as `-5m` reads the newest time, which moves with the
/// rows: ticket 07 tests all rows then, whatever this says.)
#[derive(Clone, PartialEq, Debug)]
pub struct PassInputs {
    pub filter: FilterState,
    pub time_from: String,
    pub time_to: String,
}

impl Inputs for PassInputs {
    fn differs(&self, now: &Self) -> Option<Reason> {
        if self.filter != now.filter {
            Some(Reason::Filter)
        } else if self.time_from != now.time_from || self.time_to != now.time_to {
            Some(Reason::TimeRange)
        } else {
            None
        }
    }
}

/// The inputs of the paints: the Highlight Rules in force.
#[derive(Clone, PartialEq, Debug)]
pub struct PaintInputs {
    pub rules: Vec<Rule>,
}

impl Inputs for PaintInputs {
    fn differs(&self, now: &Self) -> Option<Reason> {
        (self.rules != now.rules).then_some(Reason::Rules)
    }
}

/// The last finished run of one work: for which build, how many rows, from which inputs.
#[derive(Clone, PartialEq, Debug)]
pub struct Memory<I: Inputs> {
    done: Option<Done<I>>,
}

#[derive(Clone, PartialEq, Debug)]
struct Done<I> {
    build: Build,
    rows: usize,
    inputs: I,
}

impl<I: Inputs> Default for Memory<I> {
    fn default() -> Self {
        Memory { done: None }
    }
}

impl<I: Inputs> Memory<I> {
    /// [`Self::answer_over`] for a build that shares rows with no other lineage.
    #[allow(dead_code)] // For a work that cuts nothing: rows moved is `Again` for it.
    pub fn answer(&self, build: Build, rows: usize, inputs: &I) -> Answer {
        self.answer_over(build, rows, inputs, |_| None)
    }

    /// What a run on `build`, whose rows number `rows` now, with `inputs`, may do.
    /// `shared` says how many first rows `build` has of another lineage
    /// (`Space::rows_shared_with`).
    pub fn answer_over(&self, build: Build, rows: usize, inputs: &I, shared: impl FnOnce(u64) -> Option<usize>) -> Answer {
        let Some(d) = &self.done else { return Answer::Again { reason: Reason::First } };
        if d.build.key != build.key {
            return Answer::Again { reason: Reason::LogSpace };
        }
        let same = if d.build.lineage == build.lineage {
            None
        } else {
            match shared(d.build.lineage) {
                Some(n) => Some(n),
                None => return Answer::Again { reason: Reason::Lineage },
            }
        };
        if let Some(reason) = d.inputs.differs(inputs) {
            return Answer::Again { reason };
        }
        match same {
            Some(n) => Answer::Grown { from: n.min(d.rows).min(rows) },
            None if rows < d.rows => Answer::Again { reason: Reason::Shrunk },
            None => Answer::Grown { from: d.rows },
        }
    }

    /// A run that finished and was written covered `rows` rows of `build`. Call this
    /// only when the result is committed (`run_commits`): a stopped run is never work done.
    pub fn done(&mut self, build: Build, rows: usize, inputs: I) {
        self.done = Some(Done { build, rows, inputs });
    }

    /// Forgets what was worked out (the shown result is no longer this work's).
    pub fn forget(&mut self) {
        self.done = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use log_core::filter::ColumnFilter;

    fn b(key: u64, lineage: u64) -> Build {
        Build { key, lineage }
    }

    fn pass(from: &str) -> PassInputs {
        PassInputs { filter: FilterState::default(), time_from: from.into(), time_to: String::new() }
    }

    fn mem(build: Build, rows: usize) -> Memory<PassInputs> {
        let mut m = Memory::default();
        m.done(build, rows, pass(""));
        m
    }

    #[test]
    fn nothing_worked_out_yet_is_again_first() {
        let m: Memory<PassInputs> = Memory::default();
        assert_eq!(m.answer(b(1, 1), 10, &pass("")), Answer::Again { reason: Reason::First });
    }

    #[test]
    fn rows_added_to_the_same_lineage_are_grown_from_the_rows_covered() {
        let m = mem(b(1, 7), 100);
        assert_eq!(m.answer(b(1, 7), 140, &pass("")), Answer::Grown { from: 100 });
        // A batch that added nothing is the same, grown from the end.
        assert_eq!(m.answer(b(1, 7), 100, &pass("")), Answer::Grown { from: 100 });
    }

    #[test]
    fn a_changed_lineage_is_again() {
        let m = mem(b(1, 7), 100);
        assert_eq!(m.answer(b(1, 8), 140, &pass("")), Answer::Again { reason: Reason::Lineage });
    }

    #[test]
    fn a_merged_lineage_is_grown_from_the_rows_it_shares() {
        let m = mem(b(1, 7), 100);
        let shared = |n: usize| move |l: u64| (l == 7).then_some(n);
        assert_eq!(m.answer_over(b(1, 8), 140, &pass(""), shared(80)), Answer::Grown { from: 80 });
        // More rows stand than were covered: only those covered are done.
        assert_eq!(m.answer_over(b(1, 8), 140, &pass(""), shared(120)), Answer::Grown { from: 100 });
        assert_eq!(m.answer_over(b(1, 8), 140, &pass("-5m"), shared(80)), Answer::Again { reason: Reason::TimeRange });
        assert_eq!(m.answer_over(b(1, 9), 140, &pass(""), |_| None), Answer::Again { reason: Reason::Lineage });
    }

    #[test]
    fn another_log_space_is_again_even_with_the_same_lineage_number() {
        let m = mem(b(1, 7), 100);
        assert_eq!(m.answer(b(2, 7), 100, &pass("")), Answer::Again { reason: Reason::LogSpace });
    }

    #[test]
    fn fewer_rows_than_covered_is_again() {
        let m = mem(b(1, 7), 100);
        assert_eq!(m.answer(b(1, 7), 60, &pass("")), Answer::Again { reason: Reason::Shrunk });
    }

    #[test]
    fn a_changed_filter_or_time_range_is_again_with_its_reason() {
        let m = mem(b(1, 7), 100);
        let mut f = pass("");
        f.filter.columns.push(ColumnFilter::default());
        assert_eq!(m.answer(b(1, 7), 120, &f), Answer::Again { reason: Reason::Filter });
        assert_eq!(m.answer(b(1, 7), 120, &pass("-5m")), Answer::Again { reason: Reason::TimeRange });
    }

    #[test]
    fn changed_highlight_rules_are_again() {
        let rule = |on: bool| Rule { id: 1, kind: crate::highlight::paint::RuleKind::Expr("x".into()), text: "x".into(), color: 0xff0000, on, pinned: false };
        let mut m = Memory::default();
        m.done(b(1, 7), 50, PaintInputs { rules: vec![rule(true)] });
        assert_eq!(m.answer(b(1, 7), 60, &PaintInputs { rules: vec![rule(true)] }), Answer::Grown { from: 50 });
        assert_eq!(m.answer(b(1, 7), 60, &PaintInputs { rules: vec![] }), Answer::Again { reason: Reason::Rules });
    }

    #[test]
    fn a_run_not_recorded_is_not_work_done() {
        // The caller records only a run that `run_commits`; a stopped one leaves the memory as it was.
        let mut m = mem(b(1, 7), 100);
        let stopped = std::sync::atomic::AtomicBool::new(true);
        if crate::filter::compute::run_commits(&stopped, 5, 5) {
            m.done(b(1, 7), 500, pass(""));
        }
        assert_eq!(m.answer(b(1, 7), 600, &pass("")), Answer::Grown { from: 100 });
    }

    #[test]
    fn forget_makes_the_next_run_first() {
        let mut m = mem(b(1, 7), 100);
        m.forget();
        assert_eq!(m.answer(b(1, 7), 100, &pass("")), Answer::Again { reason: Reason::First });
    }
}
