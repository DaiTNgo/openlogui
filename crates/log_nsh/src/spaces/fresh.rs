//! Log Spaces made without their lines, until they are first read (Highlights and Scope start on the format's ★ then).

use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    /// Log Spaces made without their lines (a Live one made for its sources, a copy of a file): the first time they are read they start on the ★ of their format.
    static FRESH: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

/// Log Space `id` was just made without being read: its Highlights start on
/// the ★ of its format when it is first read (`spaces::highlights::reading_changed`).
pub fn mark_fresh(id: u64) {
    FRESH.with(|f| f.borrow_mut().insert(id));
}

/// Whether `id` was marked fresh; it is no longer afterwards.
pub fn take(id: u64) -> bool {
    FRESH.with(|f| f.borrow_mut().remove(&id))
}
