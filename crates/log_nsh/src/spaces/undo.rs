//! The Undo of Remove Log Space: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::spaces::{Removed};
use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Spaces` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// A Log Space removed: put back at `index` in the sidebar, with its
    /// tabs at their places (`tabs`), the one that showed (`shown`), and its
    /// Bookmarks and Markers.
    RemoveSpace(Box<Removed>),
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::RemoveSpace(r) => w.put_back(*r),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Spaces(u)
    }
}
