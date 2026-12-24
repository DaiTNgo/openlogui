//! Scanning every row of a Log Space for Matches.

use crate::line_test::LineTest;
use crate::row_set::RowSet;
use crate::search::Compiled;
use crate::space::Space;
use std::sync::atomic::AtomicBool;

/// Rows scanned between two looks at whether the scan is still wanted.
const SCAN_BLOCK: usize = 65_536;

/// The rows of `range` the Search matches, looked for a block of lines at a
/// time. Reports `(done, total)` work units to `on_progress`; `None` once
/// `cancel` is set. Runs off the UI thread.
pub fn scan_range(
    space: &Space,
    range: std::ops::Range<usize>,
    c: &Compiled,
    cancel: &AtomicBool,
    on_progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<RowSet> {
    let line = |l: &str| c.is_match(l);
    space.scan_rows_with(range, cancel, on_progress, &LineTest::at(&line, c.candidates()))
}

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
        let part = scan_range(space, from..to, c, &never, &|_, _| {})?;
        out.union_with(&part);
        from = to;
    }
    out.optimize();
    Some(out)
}
