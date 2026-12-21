//! The note a Bookmark gets from the Search, Find, Filter and time range in force (Focus Tabs and Marks both ask).

use crate::ws::Ws;
use nsh_core::prelude::*;

/// The Log Space's Search, the tab's Find (while its Find Filter is on) and
/// the Filter in words, the note of a Bookmark made here: "timeout && payment
/// · user=42 · ERROR, WARN". An empty part is left out with its " · ".
pub fn note(w: Ws) -> String {
    let mut parts = Vec::new();
    let q = w.search.query().get_untracked();
    if !q.trim().is_empty() {
        parts.push(q.trim().to_string());
    }
    let find = w.fp.find().get_untracked();
    if w.fp.find_filter().get_untracked() && !find.trim().is_empty() {
        parts.push(find.trim().to_string());
    }
    let cols = w.hl.columns().get_untracked();
    w.filter.filter().with_untracked(|f| {
        for c in f.columns.iter().filter(|c| c.is_active()) {
            let info = cols.iter().find(|i| i.key == c.condition.column);
            parts.push(c.summary(|v| info.map_or_else(|| v.to_string(), |i| i.display(v))));
        }
    });
    let (from, to) = (w.filter.time_from().get_untracked(), w.filter.time_to().get_untracked());
    match (from.trim(), to.trim()) {
        ("", "") => {}
        (a, "") => parts.push(format!("from {a}")),
        ("", b) => parts.push(format!("to {b}")),
        (a, b) => parts.push(format!("{a}–{b}")),
    }
    parts.join(" · ")
}

/// The note B gives the Bookmark of `rows`: the tab's, when they were selected in this pane.
pub fn note_for(w: Ws, rows: &[usize]) -> String {
    if !rows.is_empty() && w.fp.sel().with_untracked(|s| s.as_slice() == rows) { note(w) } else { String::new() }
}
