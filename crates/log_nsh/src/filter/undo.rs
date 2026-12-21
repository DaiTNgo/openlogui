//! The Undo of the Filter (the Scope's and Saved Scopes' are `live::Undo`): what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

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
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Filter { at, filter, from, to } => {
                if crate::highlight::of_view::view_key(w) == at {
                    w.filter.filter.set(filter);
                    w.time_from.set(from);
                    w.time_to.set(to);
                }
            }
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Filter(u)
    }
}
