//! The Undo of Log Formats and Reader Plugins: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;

/// A change of this area that ⌘Z takes back. `ws::Undo::Formats` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// A Reader Plugin removed in Settings › Plugins (kept until the app starts again).
    Plugin(log_core::plugin::Removed),
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Plugin(r) => crate::formats::plugins_page::put_back(w, r),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Formats(u)
    }
}
