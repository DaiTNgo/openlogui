//! Showing a Log Space the sidebar or a tab chose: a Live one is followed again (`live`), a Static one read again from its files (`spaces`).

use crate::spaces::entry::SpaceKind;
use crate::ws::Ws;

/// Shows the Log Space `id` (or its file `part` alone, a File View) in
/// its tab, or a new one: a Live one is followed again, a Static one (or one
/// with its lines) is shown or read again from its files first (`spaces::open::open_static_entry`).
pub fn open_entry(w: Ws, id: u64, part: Option<usize>) {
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
