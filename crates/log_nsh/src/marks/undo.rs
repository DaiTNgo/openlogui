//! The Undo of Bookmarks, Markers, Text Highlights and the Bookmarks lists: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Marks` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// Bookmarks, Markers, Text Highlights as they were.
    Marks(crate::marks::Kept),
    /// Close list: the Bookmarks, the Bookmarks lists, the open one and
    /// their names as they were.
    Lists { kept: crate::marks::Kept, lists: Vec<u32>, list: u32, names: Vec<(u32, String)> },
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Marks(kept) => w.marks.kept.set(kept),
            Undo::Lists { kept, lists, list, names } => crate::marks::bookmarks::put_lists_back(w, kept, lists, list, names),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Marks(u)
    }
}
