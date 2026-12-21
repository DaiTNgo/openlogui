//! The Undo of Live Log Spaces: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Live` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// A Clock Offset (or "Giờ như trong file") of the Live Log Space `id`
    /// changed in Sources: the offsets of every Device and the switch as they
    /// were before the press (or the run of presses that followed one another).
    Clock { id: u64, offsets: BTreeMap<String, i64>, raw: bool },
    /// Clear on a Terminal Log Space `id`: its lines and Breaks, to put back
    /// (what a command that still runs wrote since stays below them).
    Cleared { id: u64, kept: Vec<crate::live::held::ClearedText> },
    /// A change to the Scope of Log Space `id`: its conditions as they were.
    Scope { id: u64, before: log_core::scope::Scope },
    /// A change to the library of Saved Scopes (save, overwrite, rename, delete, ★).
    SavedScopes(crate::live::scope::LibUndo),
    /// The removal of the Log Space `id` is undone: the tab that showed (its Log Space, or
    /// the File View `part`) shows again.
    OpenSpace { id: u64, part: Option<usize> },
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Clock { id, offsets, raw } => crate::live::sources::put_clock_back(w, id, offsets, raw),
            Undo::Cleared { id, kept } => crate::live::put_cleared_back(w, id, kept),
            Undo::Scope { id, before } => crate::live::scope::put_scope_back(w, id, before),
            Undo::SavedScopes(u) => crate::live::scope::put_library_back(u),
            Undo::OpenSpace { id, part } => crate::live::open_entry::open_entry(w, id, part),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Live(u)
    }
}
