//! Undo: what the Undo stack holds and how ⌘Z puts it back.

use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A change ⌘Z (or the toast's Undo) takes back: what to put back.
#[derive(Clone, PartialEq)]
pub enum Undo {
    /// Go to time: the line selected before the jump.
    Line(Option<usize>),
    /// Bookmarks, Markers, Text Highlights as they were.
    Marks(crate::marks::Kept),
    /// Close list: the Bookmarks, the Bookmarks lists, the open one and
    /// their names as they were.
    Lists { kept: crate::marks::Kept, lists: Vec<u32>, list: u32, names: Vec<(u32, String)> },
    /// Terminal Command files as they were (`None`: the file was not there).
    Files(Vec<(PathBuf, Option<String>)>),
    /// A Log Space removed: put back at `index` in the sidebar, with its
    /// tabs at their places (`tabs`), the one that showed (`shown`), and its
    /// Bookmarks and Markers.
    RemoveSpace(Box<Removed>),
    /// The columns as they were before one was hidden from its Column
    /// Header, in the view it was hidden in (a Log Space or a File View).
    Cols { at: Option<(u64, Option<usize>)>, cols: Cols, det: Vec<String> },
    /// The Filter and its Time Range as they were before "Clear all" or the
    /// Time Range's ×, in the view it was cleared in.
    Filter { at: Option<(u64, Option<usize>)>, filter: log_core::filter::FilterState, from: String, to: String },
    /// A Highlight Template written or made from a Log Space's list ("Save to
    /// template", "Save as new template"): the Highlight state of the View as
    /// it was (`before`, as `ViewHighlights`) and what the Template was
    /// (`template`), so one ⌘Z puts back both.
    TemplateHighlights { view: ViewId, space: u64, before: Box<crate::hl_template::SpaceHighlights>, template: crate::highlight::panel::TemplateUndo },
    /// A Highlight Template deleted in Settings ▸ Log Formats, and the Log
    /// Spaces that followed it (they kept its rules as their own lists).
    TemplateDeleted { deleted: Box<log_core::hl_template_store::DeletedTemplate>, followers: Vec<u64> },
    /// "Apply to my view": what the user's view of a Log Space (or File
    /// View) held before an Agent Tab's was copied in (`agent_group`).
    Applied { at: (u64, Option<usize>), before: Box<crate::mcp::agent_groups::ViewLooks> },
    /// The Highlight state (`SpaceHighlights`) of View `view` as it was before
    /// a `highlight.*` call of an agent changed it. The user's View: the one
    /// of its Log Space `space` (it may show another tab by now).
    ViewHighlights { view: ViewId, space: u64, before: Box<crate::hl_template::SpaceHighlights> },
    /// A Log Format chosen for a Log Space or one of its files (ADR-0029): the
    /// Log Space's Log Format (`space`; None: none was kept) and its Source
    /// File's Log Formats as they were, together, so one ⌘Z puts back both
    /// whether or not "Use ‹format› for every file" wrote them. A Static Log
    /// Space keeps them by the file's place (`files`), a Live one by its name (`live`).
    Format { id: u64, space: Option<log_core::log_format::FormatChoice>, files: BTreeMap<usize, log_core::log_format::FormatChoice>, live: BTreeMap<String, log_core::log_format::FormatChoice> },
    /// A Clock Offset (or "Giờ như trong file") of the Live Log Space `id`
    /// changed in Sources: the offsets of every Device and the switch as they
    /// were before the press (or the run of presses that followed one another).
    Clock { id: u64, offsets: BTreeMap<String, i64>, raw: bool },
    /// A change to the Scope of Log Space `id`: its conditions as they were.
    Scope { id: u64, before: log_core::scope::Scope },
    /// A change to the library of Saved Scopes (save, overwrite, rename, delete, ★).
    SavedScopes(crate::filter::scope::LibUndo),
    /// Clear on a Terminal Log Space `id`: its lines and Breaks, to put back
    /// (what a command that still runs wrote since stays below them).
    Cleared { id: u64, kept: Vec<crate::live::held::ClearedText> },
    /// A Reader Plugin removed in Settings › Plugins (kept until the app starts again).
    Plugin(log_core::plugin::Removed),
    /// Several changes made together that one ⌘Z takes back together (View
    /// Settings pasted: the Scope, then the rest). Put back last to first.
    Group(Vec<Undo>),
}

impl Ws {
    /// ⌘Z, or the toast's Undo: takes back the newest change.
    pub fn undo(self) {
        let Ws { undo_stack, toast, .. } = self;
        let mut v = undo_stack.get();
        let Some(last) = v.pop() else { return };
        undo_stack.set(v);
        self.put_back_step(last);
        toast.set(None);
    }

    /// Puts one step back (a `Group`: its steps, last first).
    fn put_back_step(self, last: Undo) {
        let Ws { selected, .. } = self;
        match last {
            Undo::Group(steps) => {
                for step in steps.into_iter().rev() {
                    self.put_back_step(step);
                }
            }
            Undo::Line(Some(n)) => self.show_line(n),
            Undo::Line(None) => selected.set(None),
            Undo::Marks(kept) => self.marks.kept.set(kept),
            Undo::Lists { kept, lists, list, names } => crate::marks::bookmarks::put_lists_back(self, kept, lists, list, names),
            Undo::Files(files) => crate::commands::restore(self, files),
            Undo::RemoveSpace(r) => self.put_back(*r),
            // Only in the view it was hidden in (another tab shows: nothing).
            Undo::Cols { at, cols, det } => {
                if self.view_key() == at {
                    // Only what was switched: a width set since stays (⌘Z does not undo it).
                    let mut cols = cols;
                    cols.widths = self.cols.with_untracked(|c| c.widths.clone());
                    self.cols.set(cols);
                    self.det_cols.set(det);
                }
            }
            Undo::Filter { at, filter, from, to } => {
                if self.view_key() == at {
                    self.fh.filter.set(filter);
                    self.time_from.set(from);
                    self.time_to.set(to);
                }
            }
            Undo::TemplateHighlights { view, space, before, template } => crate::highlight::panel::put_template_back(self, view, space, *before, template),
            Undo::TemplateDeleted { deleted, followers } => crate::highlight::panel::put_deleted_template_back(self, *deleted, followers),
            // In the user's view it was applied to, shown or kept.
            Undo::Applied { at, before } => crate::mcp::agent_groups::put_user_looks(self, at, *before),
            // A change to the Highlight state of the user's tab or an Agent Tab (`highlight.*` over MCP).
            Undo::ViewHighlights { view, space, before } => crate::mcp::agent_groups::put_highlights_back(self, view, space, *before),
            Undo::Format { id, space, files, live } => crate::formats::editor::put_formats_back(self, id, space, files, live),
            Undo::Clock { id, offsets, raw } => crate::live::sources::put_clock_back(self, id, offsets, raw),
            Undo::Scope { id, before } => crate::filter::scope::put_scope_back(self, id, before),
            Undo::SavedScopes(u) => crate::filter::scope::put_library_back(u),
            Undo::Cleared { id, kept } => crate::live::put_cleared_back(self, id, kept),
            Undo::Plugin(r) => crate::formats::plugins_page::put_back(self, r),
        }
    }
}
