//! Showing a Log Space the sidebar or a tab chose: a Live one is followed again (`live`), a Static one read again from its files (`spaces`).

use crate::spaces::SharedSpace;
use crate::spaces::entry::SpaceKind;
use crate::ws::*;
use nsh_core::prelude::*;

impl Ws {
    /// Shows the Log Space `id` (or its file `part` alone, a File View) in
    /// its tab, or a new one: read again from its files first when no tab had it.
    pub fn open_entry(self, id: u64, part: Option<usize>) {
        let Some(e) = self.spaces.with_untracked(|v| v.iter().find(|e| e.id == id).cloned()) else { return };
        if let Some(space) = e.loaded.clone() {
            match part {
                Some(i) => self.show_file(id, i),
                None => self.activate(Some(SharedSpace { id, space, part: None })),
            }
            return;
        }
        match e.kind {
            SpaceKind::Live => {
                crate::live::reopen(self, id);
                // A File View shows its file again once the space reads (a Live Glob's files come later).
                if let Some(i) = part.filter(|_| self.loaded_space_untracked(id).is_some()) {
                    self.show_file(id, i);
                }
            }
            SpaceKind::Static => {
                if e.sources.is_empty() {
                    self.say(format!("Could not open {}: none of its files is here", e.name));
                    return;
                }
                // A file not there opens as missing; an old Archive Entry is
                // turned into an Unpacked File first (`saved.rs`).
                let recent = e.sources.iter().filter_map(|s| s.local_path()).collect();
                let format = e.format.clone();
                let file_formats = e.file_formats.clone();
                self.load_with_formats(Some(id), e.name.clone(), recent, part, None, format, file_formats, move || e.open_files());
            }
        }
    }
}
