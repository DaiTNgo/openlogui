//! The Undo of Highlight Templates: what ⌘Z (or the note's Undo) takes back, and how it is put back (R6, ADR 0048).

use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change of this area that ⌘Z takes back. `ws::Undo::Highlight` holds it.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// A Highlight Template written or made from a Log Space's list ("Save to
    /// template", "Save as new template"): the Highlight state of the View as
    /// it was (`before`, as `ViewHighlights`) and what the Template was
    /// (`template`), so one ⌘Z puts back both.
    TemplateHighlights { view: ViewId, space: u64, before: Box<log_core::hl_template::SpaceHighlights>, template: crate::highlight::panel::TemplateUndo },
    /// A Highlight Template deleted in Settings ▸ Log Formats, and the Log
    /// Spaces that followed it (they kept its rules as their own lists).
    TemplateDeleted { deleted: Box<log_core::hl_template_store::DeletedTemplate>, followers: Vec<u64> },
    /// The Highlight state (`SpaceHighlights`) of View `view` as it was before a change to it (the
    /// panel's, or a `highlight.*` call of an agent). The user's View: the one of its Log Space
    /// `space` (it may show another tab by now).
    ViewHighlights { view: ViewId, space: u64, before: Box<log_core::hl_template::SpaceHighlights> },
}

impl Undo {
    /// Puts the change back.
    pub fn put_back(self, w: Ws, put: crate::highlight::of_view::Put) {
        match self {
            Undo::TemplateHighlights { view, space, before, template } => crate::highlight::panel::put_template_back(w, put, view, space, *before, template),
            Undo::ViewHighlights { view, space, before } => crate::highlight::of_view::put_highlights_back(w, put, view, space, *before),
            Undo::TemplateDeleted { deleted, followers } => crate::highlight::of_view::put_deleted_template_back(w, put, *deleted, followers),
        }
    }
}

impl From<Undo> for crate::ws::Undo {
    fn from(u: Undo) -> Self {
        crate::ws::Undo::Highlight(u)
    }
}
