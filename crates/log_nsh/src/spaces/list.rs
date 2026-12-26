//! The writers of the Log Spaces list, tabs, ids, counts and status: the only code that sets [`SpacesState`] from outside it.

use crate::files::reading::Stats;
use crate::spaces::entry::{SpaceEntry, TabRef};
use crate::ws::Ws;

/// Changes the Log Spaces list (the one writer of `Ws::spaces`).
pub fn update_entries(w: Ws, f: impl FnOnce(&mut Vec<SpaceEntry>)) {
    w.sp.entries.update(f);
}

/// Puts a whole list in place of the Log Spaces list.
pub fn set_entries(w: Ws, v: Vec<SpaceEntry>) {
    #[cfg(any(test, feature = "testing"))]
    crate::diagnostics::probe::ran(|c| &mut c.list_sets);
    w.sp.entries.set(v);
}

/// Changes the tabs of the Log Spaces.
pub fn update_tabs(w: Ws, f: impl FnOnce(&mut Vec<TabRef>)) {
    w.sp.tabs.update(f);
}

/// Puts a whole list in place of the tabs.
pub fn set_tabs(w: Ws, v: Vec<TabRef>) {
    w.sp.tabs.set(v);
}

/// The next Log Space id is `n` (ids only grow: see the callers).
pub fn set_next_id(w: Ws, n: u64) {
    w.sp.next_id.set(n);
}

/// What the log tab shows.
pub fn set_file(w: Ws, f: Option<crate::spaces::SharedSpace>) {
    w.sp.file.set(f);
}

/// The counts of what the log tab shows.
pub fn set_stats(w: Ws, s: Option<Stats>) {
    w.sp.stats.set(s);
}

/// The name of what the log tab shows.
pub fn set_shown_name(w: Ws, name: String) {
    w.sp.shown_name.set(name);
}

/// The status bar's line while an open or a copy is under way (empty: none).
pub fn set_status(w: Ws, line: String) {
    w.sp.status.set(line);
}

/// The loading bar's percent (None: no bar).
pub fn set_load_pct(w: Ws, pct: Option<u8>) {
    w.sp.load_pct.set(pct);
}

/// The sidebar shows the files of Log Space `id` (`open`) or hides them.
pub fn set_collapsed(w: Ws, id: u64, collapsed: bool) {
    w.sp.collapsed.update(|c| {
        c.retain(|x| *x != id);
        if collapsed {
            c.push(id);
        }
    });
}

/// The tab strip brings the shown tab into sight.
pub fn reveal_tab(w: Ws) {
    w.sp.tab_reveal.update(|n| *n += 1);
    // Asked for in a window of a page (Follow in a Device's Files): the main one, where it shows, comes forward.
    crate::ws::ask_main(w);
}
