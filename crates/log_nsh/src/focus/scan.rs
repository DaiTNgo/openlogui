//! The scan of a field's Matches, shared by Search (over every row of the Log Space) and Focus Find (over
//! the lines a Focus Tab lists): which step a change takes, a scan that waits for typing to pause, runs off the
//! UI thread and is stopped by a newer one, and the stepping and counting of its Matches. It sits here
//! because Search reuses it and Focus is the lower of the two (ticket 18).

use crate::filter::compute::Latest;
use crate::kit::grouped;
use log_core::search::Compiled;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

/// How long typing must pause before the Matches are looked for.
pub const PAUSE: Duration = Duration::from_millis(100);
/// How often a running scan publishes progress to its UI signal.
pub const PROGRESS_TICK: Duration = Duration::from_millis(120);

/// What a field does when its text or the lines it looks among change.
#[derive(Debug, PartialEq)]
pub(crate) enum ScanStep<C> {
    /// Nothing: the Matches and any scan under way stay.
    Keep,
    /// No Search: no Matches.
    Clear,
    /// Scan the lines for `C`.
    Scan(C),
}

/// The step for what is typed (`Err`: not a valid Search). Wrong text keeps
/// the last valid Search, its Matches and its pending scan, while the lines
/// stay (`same_lines`); new lines (another Log Space, a Filter) are scanned
/// for the last valid Search (`last_valid`, `None` before any).
pub(crate) fn next_scan_step<C: Clone>(typed: Result<Option<C>, ()>, same_lines: bool, last_valid: Option<&Option<C>>) -> ScanStep<C> {
    match typed {
        Ok(None) => ScanStep::Clear,
        Ok(Some(c)) => ScanStep::Scan(c),
        Err(()) if same_lines => ScanStep::Keep,
        Err(()) => match last_valid {
            None => ScanStep::Keep,
            Some(None) => ScanStep::Clear,
            Some(Some(c)) => ScanStep::Scan(c.clone()),
        },
    }
}

/// The scan of a field's Matches, Search's (over every row of the Log
/// Space) and Focus Find's (over the lines the tab lists) alike: which step
/// a change takes ([`Scanner::next`]), and a scan that waits for typing to
/// pause, runs off the UI thread, and is stopped by a newer one
/// ([`Scanner::scan`]). `L` is what the scan looks among: it tells new
/// lines from the same ones.
pub(crate) struct Scanner<L> {
    pub run: Latest,
    /// The lines last scanned among, and the last valid Search.
    seen: Rc<RefCell<(Option<L>, Option<Option<Arc<Compiled>>>)>>,
}

impl<L: PartialEq + Clone> Scanner<L> {
    pub fn new(run: Latest) -> Self {
        Scanner { run, seen: Rc::default() }
    }

    /// Notes what is typed over `lines` and says what to do ([`next_scan_step`]).
    pub fn next(&self, typed: Result<Option<Arc<Compiled>>, ()>, lines: &L) -> ScanStep<Arc<Compiled>> {
        let mut seen = self.seen.borrow_mut();
        let same_lines = seen.0.as_ref() == Some(lines);
        seen.0 = Some(lines.clone());
        if let Ok(c) = &typed {
            seen.1 = Some(c.clone());
        }
        next_scan_step(typed, same_lines, seen.1.as_ref())
    }

    /// Stops the scan under way, if any.
    pub fn stop(&self) {
        self.run.stop();
    }

    /// Stops the scan under way and starts `work` after the pause ([`PAUSE`]):
    /// on a worker thread, it gives up with `None` once the flag it is given
    /// is set. Its result goes to `commit` (on the UI thread) unless a newer
    /// scan, or [`Scanner::stop`], came since. Call it under the owner the
    /// scan belongs to.
    #[allow(dead_code)] // no caller seen with grep, only scan_with; cannot tell without the compiler
    pub fn scan<R: Send + 'static>(&self, work: impl FnOnce(&AtomicBool) -> Option<R> + Send + 'static, commit: impl FnOnce(R) + 'static) {
        self.scan_with(PAUSE, None, move |stop, _| work(stop), commit);
    }

    /// Runs `work` after `delay`, polling `progress` on the UI thread while it runs.
    pub fn scan_with<R: Send + 'static>(
        &self,
        delay: Duration,
        progress: Option<Signal<Option<u8>>>,
        work: impl FnOnce(&AtomicBool, Arc<AtomicU8>) -> Option<R> + Send + 'static,
        commit: impl FnOnce(R) + 'static,
    ) {
        let cancel = self.run.start();
        let start = move || {
            // Typed again since: that scan runs instead.
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            spawn(async move {
                let stop = cancel.clone();
                let pct = Arc::new(AtomicU8::new(0));
                let pct_w = pct.clone();
                let mut job = blocking(move || work(&stop, pct_w));
                let res = loop {
                    tokio::select! {
                        r = &mut job => break r,
                        _ = timer(PROGRESS_TICK) => {
                            if cancel.load(Ordering::Relaxed) {
                                return;
                            }
                            if let Some(sig) = progress {
                                sig.set(Some(pct.load(Ordering::Relaxed)));
                            }
                        }
                    }
                };
                let Ok(Some(out)) = res else {
                    return;
                };
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                commit(out);
            });
        };
        if delay.is_zero() {
            start();
        } else {
            set_timeout(delay, start);
        }
    }
}

/// The index to go to from `from` (a row; `None`: none selected) among
/// `len` sorted rows, wrapping around; `None` with no row. `partition_point(r)`
/// is how many of the rows are before row `r`. The next one is the first
/// after `from`, the previous the last before it, whether or not `from`
/// is one of them.
pub fn wrap_step(len: usize, partition_point: impl Fn(usize) -> usize, from: Option<usize>, forward: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match from {
        Some(s) if forward => {
            let p = partition_point(s + 1);
            if p >= len { 0 } else { p }
        }
        Some(s) => {
            let p = partition_point(s);
            if p == 0 { len - 1 } else { p - 1 }
        }
        None if forward => 0,
        None => len - 1,
    })
}

/// What a count says while its scan has found nothing yet.
pub const SEARCHING: &str = "Searching…";

/// Where the selection is among `len` hits: "2 of 5" (`at`: its index among
/// them), or how many there are: "5 matches", "1 match", "No matches"
/// (`one` and `many` name them).
pub fn position_text(at: Option<usize>, len: usize, one: &str, many: &str) -> String {
    match at {
        _ if len == 0 => format!("No {many}"),
        Some(i) => format!("{} of {}", grouped(i + 1), grouped(len)),
        None if len == 1 => format!("1 {one}"),
        None => format!("{} {many}", grouped(len)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_wrap_around_the_matches() {
        let rows = [2usize, 5, 9];
        let before = |r: usize| rows.partition_point(|&x| x < r);
        let go = |from, forward| wrap_step(rows.len(), before, from, forward);
        assert_eq!(go(Some(5), true), Some(2));
        assert_eq!(go(Some(9), true), Some(0), "past the last: the first");
        assert_eq!(go(Some(6), true), Some(2), "from a row that is none of them");
        assert_eq!(go(Some(5), false), Some(0));
        assert_eq!(go(Some(2), false), Some(2), "before the first: the last");
        assert_eq!(go(Some(6), false), Some(1));
        assert_eq!(go(None, true), Some(0));
        assert_eq!(go(None, false), Some(2));
        assert_eq!(wrap_step(0, before, Some(1), true), None);
    }

    #[test]
    fn the_count_says_where_the_selection_is() {
        assert_eq!(position_text(Some(1), 5, "match", "matches"), "2 of 5");
        assert_eq!(position_text(None, 5, "match", "matches"), "5 matches");
        assert_eq!(position_text(None, 1, "find", "finds"), "1 find");
        assert_eq!(position_text(None, 0, "match", "matches"), "No matches");
    }
}
