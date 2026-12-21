//! Scanning rows for Matches off the UI thread, and stepping between them; shared with Focus Find.

use crate::spaces::timeline::Space;
use crate::filter::compute::Latest;
use crate::kit::grouped;
use log_core::row_set::RowSet;
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;
use super::{Compiled, SCAN_BLOCK};

/// Every row of `space` the Search matches, or `None` once `cancel` says
/// to stop (asked between blocks of rows). The user's Search cancels when a
/// newer Search was typed; other callers (MCP `search_rows`) pass their own.
/// Runs off the UI thread.
pub fn scan(space: &Space, c: &Compiled, cancel: &dyn Fn() -> bool) -> Option<RowSet> {
    let n = space.len();
    let mut out = RowSet::new();
    let mut from = 0;
    let never = AtomicBool::new(false);
    while from < n {
        if cancel() {
            return None;
        }
        let to = (from + SCAN_BLOCK).min(n);
        let part = space.scan_rows(from..to, &never, &|_, _| {}, &|line| c.is_match(line))?;
        out.union_with(&part);
        from = to;
    }
    out.optimize();
    Some(out)
}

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
    use crate::kit::tokens::Palette;
    use log_core::palette::Tone;
    use std::ops::Range;
    use super::super::{field_segments, pieces_of, position_label};
    use super::*;

    #[test]
    fn a_long_message_is_cut_into_pieces_on_character_boundaries() {
        assert!(pieces_of("", 4).is_empty());
        assert_eq!(pieces_of("abcdefghij", 4), vec![0..4, 4..8, 8..10]);
        // "é" is two bytes: no piece ends inside it, and together they are the whole text.
        let s = "aaaé".repeat(3);
        let p = pieces_of(&s, 4);
        assert!(p.iter().all(|r| s.is_char_boundary(r.start) && s.is_char_boundary(r.end)));
        assert_eq!(p.iter().map(|r| &s[r.clone()]).collect::<String>(), s);
        assert_eq!(p.first().map(|r| r.start), Some(0));
        assert_eq!(p.last().map(|r| r.end), Some(s.len()));
    }

    #[test]
    fn compiles_expressions_and_regexes() {
        let c = Compiled::compile("payment && (timeout || refused)", false, Tone::Light).unwrap().unwrap();
        assert!(c.is_match("PAYMENT timeout"));
        assert!(!c.is_match("payment ok"));
        assert_eq!(c.colors.len(), 3, "one color per Phrase");
        assert!(Compiled::compile("  ", false, Tone::Light).unwrap().is_none());
        let bad = Compiled::compile("payment &&", false, Tone::Light).err().unwrap();
        assert_eq!(bad.message, "Missing term");

        let r = Compiled::compile(r"5\d\d|REFUSED", true, Tone::Light).unwrap().unwrap();
        assert!(r.is_match("code 503") && r.is_match("refused"));
        assert_eq!(r.ranges("a 503 b"), vec![(2, 5, 0)]);
        let bad = Compiled::compile("time(out", true, Tone::Light).err().unwrap();
        assert_eq!(bad.message, "Not a valid regex: unclosed group");
    }

    #[test]
    fn scan_finds_rows_and_stops_when_cancelled() {
        let sp = crate::spaces::test_support::space_of("search_scan", 30);
        let c = Compiled::compile(r"line 1\d*$", true, Tone::Light).unwrap().unwrap();
        let rows = scan(&sp.space, &c, &|| false).expect("not cancelled");
        // "line 1", "line 10".."line 19".
        assert_eq!(rows.len(), 11);
        assert!(scan(&sp.space, &c, &|| true).is_none());
    }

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

    #[test]
    fn the_ruler_counts_the_matches_of_each_stretch_from_the_rows() {
        let mut rows = RowSet::new();
        rows.extend([0usize, 1, 2, 95]);
        let counts = log_core::ruler::count_by_prefix(0..100, 10, |r| rows.partition_point(r));
        assert_eq!(counts, vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn the_wrong_part_of_the_field_is_underlined() {
        let c = Compiled::compile("a || b", false, Tone::Light).unwrap().unwrap();
        let segs = field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", false, None, Some(&c));
        assert!(segs.iter().filter(|s| s.1.is_some()).count() == 2 && segs.iter().all(|s| !s.2));
        let bad = Compiled::compile("a ||", false, Tone::Light).err().unwrap();
        let segs = field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a ||", false, Some(&bad), Some(&c));
        assert!(segs.iter().any(|s| s.2) && segs.iter().all(|s| s.1.is_none()));
    }

    #[test]
    fn searching_label_overrides_stale_matches_with_progress() {
        let mut prior = RowSet::new();
        prior.extend([2usize, 5, 9]);
        // User scan starting at 0% overrides prior match count.
        assert_eq!(position_label(true, Some(0), &prior, None), SEARCHING);
        // Live intermediate percentage updates cleanly.
        assert_eq!(position_label(true, Some(42), &prior, None), "Searching… 42%");
        // Background silent Live append keeps prior match count visible.
        assert_eq!(position_label(false, None, &prior, None), "3 matches");
        assert_eq!(position_label(true, None, &prior, Some(5)), "2 of 3");
        // Empty prior rows still show Searching….
        assert_eq!(position_label(true, None, &RowSet::new(), None), SEARCHING);
    }

    #[test]
    fn the_field_reuses_the_compiled_search_only_for_its_own_text() {
        let c = Compiled::compile("a || b", false, Tone::Light).unwrap().unwrap();
        let colored = |segs: Vec<(Range<usize>, Option<u32>, bool)>| segs.iter().filter(|s| s.1.is_some()).count();
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", false, None, Some(&c))), 2);
        // Typed ahead of the Search in use, or the Regex switch flipped: no
        // colors until `install` compiles the new text.
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || bc", false, None, Some(&c))), 0);
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", true, None, Some(&c))), 0);
        assert_eq!(colored(field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", false, None, None)), 0);
        let r = Compiled::compile("a || b", true, Tone::Light).unwrap().unwrap();
        let segs = field_segments(&Palette::of(&log_core::zed_theme::LOG_NSH_LIGHT), "a || b", true, None, Some(&r));
        assert_eq!(colored(segs.clone()), 1);
        assert_eq!(segs[0].0, 0..6);
    }
}
