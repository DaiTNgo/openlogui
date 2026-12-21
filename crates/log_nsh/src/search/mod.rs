//! Search — Search, its Matches and its history.
//! Belongs here: the Search query and its Matches, stepping between them, the Search history.
//! Not here: the Search field in the view bar → `view/`; the Filter → `filter/`; painting Matches in rows → `view/`.
//!
//! Search: what the view bar's field holds, the Matches it finds among every
//! row of the Log Space shown, moving between them, and how a matched stretch
//! of text is painted.
//!
//! Off, the field holds a Search Expression (`log_core::search_expr`: `&&`,
//! `||`, parentheses, quoted phrases), each Phrase in a color of its own
//! (`log_core::search_color`). With the Regex switch on, the whole field is
//! one regex, case-insensitive, in one color (ADR-0019). Search never hides
//! a row: the Parsed View paints the matched text and the ruler marks the
//! rows; the Matches are kept as a `RowSet` for the Focus Pane.
//!
//! While the field holds no valid Search, the Matches of the last valid one
//! stay and the field says why. A new Search is looked for 100 ms after the
//! last keystroke, on worker threads, and a scan made stale by newer text
//! stops between blocks of rows (ADR-0014).
//!
//! Focus Find (`focus_pane`) does the same work over the lines a Focus Tab
//! lists, and shares it (it lives in `focus/scan.rs`, the lower of the two): the `Scanner` (pause, scan off the UI
//! thread, a newer one stops the older, `next_scan_step`'s rules for wrong
//! text), `wrap_step` for ↑↓, `position_text` for the count; the
//! keys of both fields are [`install`]'s.

pub(crate) mod cmds;
pub(crate) mod history;
mod model;
mod scan;
mod actions;
mod paint;

pub(crate) use model::{Bad, Compiled, SameSearch, Search};
use model::SCAN_BLOCK;
pub(crate) use scan::scan;
pub(crate) use actions::{SearchView, install, position, start, step};
use actions::position_label;
pub(crate) use paint::{Finds, PIECES_AFTER, field_segments, hit_bg, painted_marked, painted_message, painted_pieces, pieces_of};
