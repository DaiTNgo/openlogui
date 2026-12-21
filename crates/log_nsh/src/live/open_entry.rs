//! Showing a Log Space the sidebar or a tab chose: a Live one is followed again (`live`), a Static one read again from its files (`spaces`).

use crate::spaces::SharedSpace;
use crate::spaces::entry::SpaceKind;
use crate::ws::*;
use nsh_core::prelude::*;

/// Shows the Log Space `id` (or its file `part` alone, a File View) in
/// its tab, or a new one: read again from its files first when no tab had it.
pub fn open_entry(w: Ws, id: u64, part: Option<usize>) {
    let Some(e) = w.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else { return };
    if let Some(space) = e.loaded.clone() {
        match part {
            Some(i) => crate::spaces::actions::show_file(w, id, i),
            None => crate::spaces::show::activate(w, Some(SharedSpace { id, space, part: None })),
        }
        return;
    }
    match e.kind {
        SpaceKind::Live => {
            crate::live::reopen(w, id);
            // A File View shows its file again once the space reads (a Live Glob's files come later).
            if let Some(i) = part.filter(|_| crate::spaces::show::loaded_space_untracked(w, id).is_some()) {
                crate::spaces::actions::show_file(w, id, i);
            }
        }
        SpaceKind::Static => {
            if e.sources.is_empty() {
                w.say(format!("Could not open {}: none of its files is here", e.name));
                return;
            }
            // A file not there opens as missing; an old Archive Entry is
            // turned into an Unpacked File first (`saved.rs`).
            let recent = e.sources.iter().filter_map(|s| s.local_path()).collect();
            let format = e.format.clone();
            let file_formats = e.file_formats.clone();
            crate::spaces::open::load_with_formats(w, Some(id), e.name.clone(), recent, part, None, format, file_formats, move || e.open_files());
        }
    }
}
