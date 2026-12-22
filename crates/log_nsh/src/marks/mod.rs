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

pub(crate) use model::{Bookmark, Gone, Kept, RowMarks};
pub(crate) use state::{HoverCell, Marks, TextSel, row_mark_index};
pub(crate) use actions::{add_rows_to_bookmark, add_to_bookmark, add_to_last, bookmark_lines, bookmark_number, bookmark_rows_in, bookmark_span, bookmarks, card_menu, change_kept, end_target, export_bookmarks, in_bookmark, move_bookmark, move_to_list, range_of, remove_bookmark, remove_gone_line, set_bookmark_rows, set_note, space_id, target, toggle_target};
pub(crate) use selection::keys;
use selection::merge_rows;
pub(crate) use markers::{CellAt, SWATCH_NAMES, TextAct, TextMenu, add_to_items, color_menu, flip_text_highlight, focus_on_text, has_paint, mark_everywhere, mark_here, mark_range, move_to_items, paint_rgb, painted, remove_marker, remove_markers, remove_text_highlight, swatch, text_highlights_section, text_menu, text_menu_items, text_selected};
use markers::{focus_value_label, text_menu_of};
pub(crate) use markdown::{bookmarks_markdown_in, card_time_in, export_names, lines_text_in, range_in};
use markdown::fence_for;
