//! Marks — Line Selection, Markers, Bookmarks (CONTEXT: Marking).
//! Belongs here: the gutter selection of lines, Markers (M), highlights from selected text (H), Bookmarks (B), their export as an image, the kept Bookmarks.
//! Not here: Focus Tabs that show Bookmark cards → `focus/`; Highlight Rules → `highlight/`; Search Matches → `search/`.
//!
//! Lines selected in the gutter, Bookmarks and Markers: what the user keeps
//! and paints by hand. The gutter selects whole lines (click, drag,
//! Shift-click for a range, ⌘-click to add one); B bookmarks them, ⇧B adds
//! them to the most recent Bookmark. Text selected in a cell is for color:
//! M paints a Marker there (M again changes its color), H paints the same
//! text everywhere (a Text Highlight). Every change can be undone with ⌘Z;
//! nothing asks for a confirmation.
//!
//! The state is one [`Marks`] handle on [`Ws`]; what it keeps that Undo
//! restores is one value, [`Kept`], so a change is "keep a copy, change,
//! say so with Undo".

mod undo;
pub(crate) mod reorder;
pub use undo::Undo;
pub(crate) mod cmds;
pub(crate) mod bookmarks;
mod export;
pub(crate) mod kept;
mod model;
mod state;
pub(crate) mod actions;
pub(crate) mod selection;
pub(crate) mod markers;
mod markdown;

pub(crate) use model::{Bookmark, Kept, LIST_NAME_MAX, RowMarks};
#[cfg(test)]
pub(crate) use model::Gone;
pub(crate) use state::{GutterDrag, HoverCell, Marks, TextSel};
pub(crate) use selection::keys;
use selection::merge_rows;
pub(crate) use markers::{CellAt, SWATCH_NAMES, TextMenu, add_to_items, move_to_items, paint_rgb, painted, swatch};
use markers::{focus_value_label, text_menu_of};
pub(crate) use markdown::{bookmarks_markdown_in, card_time_in, export_names, lines_text_in, range_in};
