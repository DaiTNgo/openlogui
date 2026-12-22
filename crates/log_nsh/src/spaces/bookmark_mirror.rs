//! The Bookmarks of each Static Log Space read now, as kept now: what `marks::kept::sync` works out on every
//! change of `kept` (a Note keystroke is one). Not in `Ws::spaces`: writing there on each keystroke wakes every
//! reader of the Log Spaces. They go into the entry ([`fold`], [`fold_entry`]) where the entry is saved or left
//! behind by its tab. The model owns them (they are `SpaceEntry::bookmarks`); `marks` writes them.

use crate::spaces::entry::SpaceEntry;
use log_core::bookmarks::Saved;
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static MIRROR: RefCell<HashMap<u64, Vec<Saved>>> = RefCell::new(HashMap::new());
}

/// Takes the Bookmarks held for the Log Space `id` (none held: None).
pub(crate) fn take(id: u64) -> Option<Vec<Saved>> {
    MIRROR.with(|m| m.borrow_mut().remove(&id))
}

/// Holds `saved` for the Log Space `id`.
pub(crate) fn set(id: u64, saved: Vec<Saved>) {
    MIRROR.with(|m| m.borrow_mut().insert(id, saved));
}

/// Forgets what is held for every Log Space `keep` says no to.
pub(crate) fn keep_only(keep: impl Fn(u64) -> bool) {
    MIRROR.with(|m| m.borrow_mut().retain(|id, _| keep(*id)));
}

/// Puts into `e` the Bookmarks kept now for it, if it is a Static Log Space
/// read now: what is saved with it, and what its tab leaves behind when it
/// closes. `forget`: the entry is no longer read (its tab closes), so what
/// is held for it goes.
pub(crate) fn fold_entry(e: &mut SpaceEntry, forget: bool) {
    let now = if forget { take(e.id) } else { MIRROR.with(|m| m.borrow().get(&e.id).cloned()) };
    if let Some(now) = now {
        e.bookmarks = now;
    }
}

/// [`fold_entry`] for each of `spaces` (a copy that is saved).
pub(crate) fn fold(spaces: &mut [SpaceEntry]) {
    for e in spaces {
        fold_entry(e, false);
    }
}
