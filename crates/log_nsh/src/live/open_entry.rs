//! Showing a Log Space the sidebar or a tab chose: a Live one is followed again (`live`), a Static one read again from its files (`spaces`).

use crate::spaces::entry::SpaceKind;
use crate::ws::{PressedOn, StripTab, Ws, keep_tab, open_kept, pressed_twice, wish_preview, wished};

/// Shows the Log Space `id` (or its file `part` alone, a File View) in
/// its tab, or a new one: a Live one is followed again, a Static one (or one
/// with its lines) is shown or read again from its files first (`spaces::open::open_static_entry`).
pub fn open_entry(w: Ws, id: u64, part: Option<usize>) {
    open_kept(w, &StripTab::Log(id, part));
    open(w, id, part);
}

/// A press on the row of the Log Space `id` (or of its file `part`) in the left dock: it shows in its
/// tab, or in the Preview Tab. A double click keeps the tab. A Live one opens kept: closing its last tab
/// stops it, so it is never replaced.
pub fn look_at(w: Ws, id: u64, part: Option<usize>) {
    let tab = StripTab::Log(id, part);
    if pressed_twice(w, &tab, PressedOn::Row) {
        keep_tab(w, &tab);
        // The first press shows it, or is reading it. Closed in between, this one is a first press again.
        if wished(w, &tab) || w.tabs.with_untracked(|v| v.iter().any(|t| t.is_user() && t.space == id && t.part == part)) {
            return;
        }
    }
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id && e.kind == SpaceKind::Live)) {
        return open_entry(w, id, part);
    }
    wish_preview(w, &tab);
    open(w, id, part);
}

fn open(w: Ws, id: u64, part: Option<usize>) {
    let Some((kind, loaded)) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).map(|e| (e.kind, e.loaded.is_some()))) else { return };
    if loaded || kind != SpaceKind::Live {
        return crate::spaces::open::open_static_entry(w, id, part);
    }
    if !crate::live::reopen(w, id) {
        // The tab that showed closed (this one was to take its place): nothing shows.
        if w.file.with_untracked(|f| f.is_some()) && crate::spaces::show::shown_tab(w).is_none() {
            crate::spaces::show::activate(w, None);
        }
        return;
    }
    // A File View shows its file again once the space reads (a Live Glob's files come later).
    if let Some(i) = part.filter(|_| crate::spaces::show::loaded_space_untracked(w, id).is_some()) {
        crate::spaces::actions::show_file(w, id, i);
    }
}
