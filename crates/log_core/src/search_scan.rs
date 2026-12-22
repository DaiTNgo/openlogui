//! Scanning every row of a Log Space for Matches.

use crate::row_set::RowSet;
use crate::search::Compiled;
use crate::space::Space;
use std::sync::atomic::AtomicBool;

/// Rows scanned between two looks at whether the scan is still wanted.
const SCAN_BLOCK: usize = 65_536;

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
