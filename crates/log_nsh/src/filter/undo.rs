//! The Undo of the Filter, the Scope and Saved Scopes: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Filter` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// The Filter and its Time Range as they were before "Clear all" or the
    /// Time Range's ×, in the view it was cleared in.
    Filter { at: Option<(u64, Option<usize>)>, filter: log_core::filter::FilterState, from: String, to: String },
    /// A change to the Scope of Log Space `id`: its conditions as they were.
    Scope { id: u64, before: log_core::scope::Scope },
    /// A change to the library of Saved Scopes (save, overwrite, rename, delete, ★).
    SavedScopes(crate::filter::scope::LibUndo),
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Filter { at, filter, from, to } => {
                if w.view_key() == at {
                    w.fh.filter.set(filter);
                    w.time_from.set(from);
                    w.time_to.set(to);
                }
            }
            Undo::Scope { id, before } => crate::filter::scope::put_scope_back(w, id, before),
            Undo::SavedScopes(u) => crate::filter::scope::put_library_back(u),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Filter(u)
    }
}
