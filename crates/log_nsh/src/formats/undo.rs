//! The Undo of Log Formats and Reader Plugins: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Formats` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// A Log Format chosen for a Log Space or one of its files (ADR-0029): the
    /// Log Space's Log Format (`space`; None: none was kept) and its Source
    /// File's Log Formats as they were, together, so one ⌘Z puts back both
    /// whether or not "Use ‹format› for every file" wrote them. A Static Log
    /// Space keeps them by the file's place (`files`), a Live one by its name (`live`).
    Format { id: u64, space: Option<log_core::log_format::FormatChoice>, files: BTreeMap<usize, log_core::log_format::FormatChoice>, live: BTreeMap<String, log_core::log_format::FormatChoice> },
    /// A Reader Plugin removed in Settings › Plugins (kept until the app starts again).
    Plugin(log_core::plugin::Removed),
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws) {
        match self {
            Undo::Format { id, space, files, live } => crate::formats::editor::put_formats_back(w, id, space, files, live),
            Undo::Plugin(r) => crate::formats::plugins_page::put_back(w, r),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Formats(u)
    }
}
