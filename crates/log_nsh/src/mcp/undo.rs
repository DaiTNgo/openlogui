//! The Undo of what an Agent Tab did to a View: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Mcp` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// "Apply to my view": what the user's view of a Log Space (or File
    /// View) held before an Agent Tab's was copied in (`agent_group`).
    Applied { at: (u64, Option<usize>), before: Box<crate::mcp::agent_groups::ViewLooks> },
    /// The Highlight state (`SpaceHighlights`) of View `view` as it was before
    /// a `highlight.*` call of an agent changed it. The user's View: the one
    /// of its Log Space `space` (it may show another tab by now).
    ViewHighlights { view: ViewId, space: u64, before: Box<log_core::hl_template::SpaceHighlights> },
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            // In the user's view it was applied to, shown or kept.
            Undo::Applied { at, before } => crate::mcp::agent_groups::put_user_looks(w, at, *before),
            // A change to the Highlight state of the user's tab or an Agent Tab (`highlight.*` over MCP).
            Undo::ViewHighlights { view, space, before } => crate::mcp::agent_groups::put_highlights_back(w, view, space, *before),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Mcp(u)
    }
}
