//! The Undo of Remove Log Space: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::spaces::entry::{SpaceEntry, TabRef};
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
    pub collapsed: bool,
    pub bookmarks: Vec<log_core::bookmarks::Bookmark>,
    pub markers: Vec<log_core::bookmarks::RowMarks>,
}

/// A change of this area that ⌘Z takes back. `ws::Undo::Spaces` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// A Log Space removed: put back at `index` in the sidebar, with its
    /// tabs at their places (`tabs`), and its Bookmarks and Markers. The Compare tabs
    /// that used it and the tab that showed are other steps of the same Undo (`shell::close::remove_space`).
    RemoveSpace(Box<Removed>),
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::RemoveSpace(r) => put_back(w, *r),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Spaces(u)
    }
}

/// Undo of Remove Log Space: the Log Space at its place, its tabs at
/// theirs, its Bookmarks.
fn put_back(w: Ws, r: Removed) {
    let id = r.entry.id;
    crate::spaces::cleanup::undone(id);
    if w.spaces.with_untracked(|v| v.iter().any(|e| e.id == id)) {
        return;
    }
    // The Bookmarks first: once the entry is back, `kept_bookmarks::sync` puts a Static
    // Log Space's own (from its entry) in place of any of its that are there.
    if !r.bookmarks.is_empty() || !r.markers.is_empty() {
        w.marks.kept.update(|k| {
            k.bookmarks.extend(r.bookmarks);
            k.markers.extend(r.markers);
        });
    }
    crate::spaces::update_entries(w, |v| {
        let at = r.index.min(v.len());
        v.insert(at, r.entry);
    });
    crate::spaces::update_tabs(w, |v| {
        for (i, t) in r.tabs {
            let at = i.min(v.len());
            v.insert(at, t);
        }
    });
    if r.collapsed {
        crate::spaces::set_collapsed(w, id, true);
    }
}
