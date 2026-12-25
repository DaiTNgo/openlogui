//! The reads of Static Log Spaces under way (`open::read`), and which of them stop before they
//! end: nobody is left to see them. A read is stopped only when nothing is lost with it: what
//! the user changed (files added, a new name) is in the entry already, or the read goes on.

use crate::spaces::entry::{SpaceEntry, TabRef};
use crate::spaces::state::{Read, ReadKind};
use crate::ws::*;
use log_core::files::archives::Progress;

thread_local! {
    /// The key of the last read: a read that ends late never takes another's place.
    static LAST: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl Read {
    /// `kept`: it brings nothing the entry does not keep, so it may be stopped.
    pub(super) fn new(kind: ReadKind, id: Option<u64>, part: Option<usize>, kept: bool, quiet: bool, progress: Progress) -> Self {
        Read { key: LAST.with(|l| l.replace(l.get() + 1)) + 1, kind, id, part, kept, quiet, base: None, progress, pct: None }
    }

    /// It is for the user, and may be stopped.
    fn stops(&self) -> bool {
        self.kept && !self.quiet
    }

    /// Whether closing the tab `t` ends the need for it; `left`: its Log Space has a tab still.
    fn ends_with(&self, t: &TabRef, left: bool) -> bool {
        self.stops()
            && self.id == Some(t.space)
            && match self.kind {
                ReadKind::Open => t.is_user() && t.part == self.part,
                ReadKind::Again | ReadKind::Switch => !left,
            }
    }

    /// Whether the tab `t` waits for it: a read again is for every tab of its Log Space.
    fn shows_on(&self, t: &TabRef) -> bool {
        !self.quiet && self.id == Some(t.space) && (self.kind != ReadKind::Open || (t.is_user() && t.part == self.part))
    }

    /// Whether `next`, which starts now, takes its place. `tabbed`: what it opens has a tab, which
    /// stays, not read, when the user chose another one meanwhile.
    fn gives_way_to(&self, next: &Read, tabbed: bool) -> bool {
        self.stops() && next.stops() && self.kind == next.kind && (self.id == next.id || (self.kind == ReadKind::Open && tabbed))
    }
}

/// `read` starts: the reads whose place it takes stop.
pub(super) fn begin(w: Ws, mut read: Read) -> u64 {
    let key = read.key;
    read.base = read.id.and_then(|id| w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned())).map(|e| SpaceEntry { loaded: None, ..e });
    let tabs = w.tabs.get_untracked();
    stop_where(w, |r| {
        let tabbed = tabs.iter().any(|t| t.is_user() && Some(t.space) == r.id && t.part == r.part);
        r.gives_way_to(&read, tabbed)
    });
    w.sp.reads.update(|v| v.push(read));
    key
}

/// The read `key` ended, or what stopped it already took it out.
pub(super) fn ended(w: Ws, key: u64) {
    if w.sp.reads.with_untracked(|v| v.iter().any(|r| r.key == key)) {
        w.sp.reads.update(|v| v.retain(|r| r.key != key));
    }
}

/// The read `key` (None: files unpacked before any read) is at `pct` percent.
pub(super) fn progressed(w: Ws, key: Option<u64>, pct: u8) {
    if key.is_some_and(|key| w.sp.reads.with_untracked(|v| v.iter().any(|r| r.key == key && r.pct != Some(pct)))) {
        w.sp.reads.update(|v| {
            if let Some(r) = v.iter_mut().find(|r| Some(r.key) == key) {
                r.pct = Some(pct);
            }
        });
    }
    crate::spaces::set_load_pct(w, Some(pct));
}

/// How far the read that the tab `t` waits for is, in percent. Tracked.
pub(crate) fn tab_pct(w: Ws, t: &TabRef) -> Option<u8> {
    w.sp.reads.with(|v| v.iter().filter(|r| r.shows_on(t)).find_map(|r| r.pct))
}

/// Whether every read that shows how far it is has a tab to show it on ([`tab_pct`]); a new Log
/// Space has none yet. Tracked.
pub(crate) fn all_on_tabs(w: Ws) -> bool {
    w.sp.reads.with(|v| {
        let mut shown = v.iter().filter(|r| r.pct.is_some()).peekable();
        shown.peek().is_some() && w.tabs.with(|tabs| shown.all(|r| tabs.iter().any(|t| r.shows_on(t))))
    })
}

/// Whether the Log Space `e` (its file `part` alone) is being opened now, just as it is kept.
pub(super) fn is_opening(w: Ws, e: &SpaceEntry, part: Option<usize>) -> bool {
    w.sp.reads.with_untracked(|v| {
        v.iter().any(|r| r.stops() && r.kind == ReadKind::Open && r.id == Some(e.id) && r.part == part && r.base.as_ref().is_some_and(|b| b.same_saved(e)))
    })
}

/// The tab `t` was closed: what was read for it only stops. An agent's read goes on.
pub(crate) fn tab_closed(w: Ws, t: &TabRef) {
    let left = w.tabs.with_untracked(|v| v.iter().any(|o| o.space == t.space));
    stop_where(w, |r| r.ends_with(t, left));
}

/// The Log Space `id` was removed: every read of it stops, an agent's too.
pub(crate) fn space_removed(w: Ws, id: u64) {
    stop_where(w, |r| r.id == Some(id));
}

/// Stops the reads `which` picks. The status line and the loading bar go at once, unless another
/// read shows there.
fn stop_where(w: Ws, which: impl Fn(&Read) -> bool) {
    let stopped: Vec<Read> = w.sp.reads.with_untracked(|v| v.iter().filter(|r| which(r)).cloned().collect());
    if stopped.is_empty() {
        return;
    }
    for r in &stopped {
        log::info!("read of Log Space {:?} stopped", r.id);
        r.progress.cancel();
    }
    w.sp.reads.update(|v| v.retain(|r| !stopped.iter().any(|s| s.key == r.key)));
    if stopped.iter().any(|r| !r.quiet) && !w.sp.reads.with_untracked(|v| v.iter().any(|r| !r.quiet)) {
        crate::spaces::set_status(w, String::new());
        crate::spaces::set_load_pct(w, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(kind: ReadKind, id: u64, part: Option<usize>, kept: bool) -> Read {
        Read::new(kind, Some(id), part, kept, false, Progress::new())
    }

    #[test]
    fn closing_a_tab_ends_only_what_was_read_for_it() {
        let (space, file) = (TabRef::user(1, None), TabRef::user(1, Some(2)));
        let open = read(ReadKind::Open, 1, None, true);
        assert!(open.ends_with(&space, true), "another tab of it does not show this one");
        assert!(!open.ends_with(&file, true) && !open.ends_with(&TabRef::user(2, None), false));
        // Read again for every tab of it.
        let again = read(ReadKind::Again, 1, None, true);
        assert!(!again.ends_with(&space, true) && again.ends_with(&space, false));
        // It brings a change of the user's, or an agent waits for it.
        assert!(!read(ReadKind::Again, 1, None, false).ends_with(&space, false));
        let quiet = Read { quiet: true, ..open };
        assert!(!quiet.ends_with(&space, false));
    }

    #[test]
    fn a_read_shows_on_the_tabs_that_wait_for_it() {
        let (space, file) = (TabRef::user(1, None), TabRef::user(1, Some(2)));
        let open = read(ReadKind::Open, 1, Some(2), true);
        assert!(open.shows_on(&file) && !open.shows_on(&space));
        let again = read(ReadKind::Again, 1, None, false);
        assert!(again.shows_on(&file) && again.shows_on(&space) && !again.shows_on(&TabRef::user(2, None)));
        assert!(!Read { quiet: true, ..again }.shows_on(&space));
    }

    #[test]
    fn a_read_takes_the_place_of_one_like_it() {
        let open = read(ReadKind::Open, 1, None, true);
        assert!(open.gives_way_to(&read(ReadKind::Open, 1, Some(0), true), false));
        // Another Log Space is chosen: a tab stays for the first; without one it would be lost.
        let other = read(ReadKind::Open, 2, None, true);
        assert!(open.gives_way_to(&other, true) && !open.gives_way_to(&other, false));
        let switch = read(ReadKind::Switch, 1, None, true);
        assert!(switch.gives_way_to(&read(ReadKind::Switch, 1, None, true), true));
        assert!(!switch.gives_way_to(&read(ReadKind::Switch, 2, None, true), true));
        assert!(!switch.gives_way_to(&read(ReadKind::Again, 1, None, true), true));
        // Files are being added: that read is never dropped, and none is dropped for it.
        let adds = read(ReadKind::Again, 1, None, false);
        let again = read(ReadKind::Again, 1, None, true);
        assert!(!adds.gives_way_to(&again, true) && !again.gives_way_to(&adds, true));
    }
}
