//! The Undo of Terminal Command files: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Commands` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// Terminal Command files as they were (`None`: the file was not there).
    Files(Vec<(PathBuf, Option<String>)>),
    /// A command made by New Command: its file as it was, and its Commands tab, which closes.
    Made { files: Vec<(PathBuf, Option<String>)>, name: String },
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Files(files) => crate::commands::restore(w, files),
            Undo::Made { files, name } => {
                crate::commands::restore(w, files);
                super::actions::close_tab(w, &name);
            }
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Commands(u)
    }
}
