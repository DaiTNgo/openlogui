//! The Undo of Go to time and the columns: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use log_core::view_cols::{Cols};
use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::View` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// Go to time: the line selected before the jump.
    Line(Option<usize>),
    /// The columns as they were before one was hidden from its Column
    /// Header, in the view it was hidden in (a Log Space or a File View).
    Cols { at: Option<(u64, Option<usize>)>, cols: Cols, det: Vec<String> },
    /// "Apply to my view": what the user's view of a Log Space (or File
    /// View) held before an Agent Tab's was copied in.
    Applied { at: (u64, Option<usize>), before: Box<super::agent_groups::ViewLooks> },
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Line(Some(n)) => crate::spaces::show::show_line(w, n),
            Undo::Line(None) => w.selected.set(None),
            // Only in the view it was hidden in (another tab shows: nothing).
            Undo::Cols { at, cols, det } => {
                if crate::spaces::show::view_key(w) == at {
                    // Only what was switched: a width set since stays (⌘Z does not undo it).
                    let mut cols = cols;
                    cols.widths = w.vw.cols.with_untracked(|c| c.widths.clone());
                    w.vw.cols.set(cols);
                    w.vw.det_cols.set(det);
                }
            }
            // In the user's view it was applied to, shown or kept.
            Undo::Applied { at, before } => super::agent_groups::put_user_looks(w, at, *before),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::View(u)
    }
}
