//! The Undo of Terminal Command files: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use super::actions::{Files, close_tab, move_tab, restore, set_name, set_options, write_waiting};
use crate::ws::*;
use log_core::device::Kind;
use std::path::{Path, PathBuf};

/// A change of this area that ⌘Z takes back. `ws::Undo::Commands` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// Terminal Command files as they were (`None`: the file was not there).
    Files(Files),
    /// A command made (New Command, Duplicate) in `file`: the files, and its Commands tab, which closes.
    Made { files: Files, file: PathBuf, name: String },
    /// A line of the Terminal saved as the command `name` of `file`. Only the command goes, so that what was
    /// changed in the file since stays.
    Saved { file: PathBuf, name: String },
    /// A command moved from one Set file to another: the files, and its Commands tab, which follows it back.
    Moved { files: Files, name: String, from: PathBuf, to: PathBuf },
    /// A command of `file` renamed. Only the name goes back, so that what was typed since stays.
    Renamed { file: PathBuf, from: String, to: String },
    /// The options of ⋯ as they were; only they go back.
    Options { file: PathBuf, name: String, ask: bool, types: Vec<Kind> },
}

impl Undo {
    /// The command `name` of `file` is gone for good: the files kept here do not hold it either.
    pub(super) fn forget(&mut self, file: &Path, name: &str) {
        let (Undo::Files(files) | Undo::Made { files, .. } | Undo::Moved { files, .. }) = self else { return };
        for text in files.iter_mut().filter(|(f, _)| f == file).filter_map(|(_, text)| text.as_mut()) {
            *text = super::store::without(text, name);
        }
    }

    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        // Before the files go back and the tabs move: written after, it would undo the Undo.
        write_waiting(w);
        let done = match self {
            Undo::Files(files) => {
                restore(w, files);
                Ok(())
            }
            Undo::Made { files, file, name } => {
                restore(w, files);
                close_tab(w, &file, &name);
                Ok(())
            }
            Undo::Saved { file, name } => crate::commands::actions::take_out(w, &file, &name),
            Undo::Moved { files, name, from, to } => {
                move_tab(w, &name, &to, &from);
                restore(w, files);
                Ok(())
            }
            Undo::Renamed { file, from, to } => set_name(w, &file, &to, &from),
            Undo::Options { file, name, ask, types } => set_options(w, &file, &name, ask, types),
        };
        if let Err(e) = done {
            w.say(e);
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Commands(u)
    }
}
