//! The Undo of Remove Log Space: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::spaces::entry::{CompareSpec, SpaceEntry, TabRef};
use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// What Remove Log Space took away, for its Undo.
#[derive(Clone, PartialEq, Debug)]
pub struct Removed {
    pub entry: SpaceEntry,
    pub index: usize,
    pub tabs: Vec<(usize, TabRef)>,
    /// The tab of it that showed (its Log Space, or a File View), if one did.
    pub shown: Option<Option<usize>>,
    pub collapsed: bool,
    pub bookmarks: Vec<log_core::bookmarks::Bookmark>,
    pub markers: Vec<log_core::bookmarks::RowMarks>,
    /// The Compare tabs that used it (closed with it, back with Undo).
    pub compares: Vec<CompareSpec>,
}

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
            Undo::RemoveSpace(r) => crate::shell::close::put_back(w, *r),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Spaces(u)
    }
}
