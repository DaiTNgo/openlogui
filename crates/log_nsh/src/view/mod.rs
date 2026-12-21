//! View — the Main View (rows, column headers, overview ruler, view bar, View Settings).
//! Belongs here: the rows and column headers, Column Resize Handle and its guide line, the overview ruler and Ruler Lens, the view bar (Search field + Go to time), landmarks and the Time Gap mark, Copy/Paste View Settings, View commands, the test bridge.
//! Not here: the Search itself → `search/`; the Filter → `filter/`; Highlight Rules → `highlight/`; the Inspector → `inspector/`; Line Selection, Markers, Bookmarks → `marks/`.
//!
mod undo;
pub(crate) mod agent_groups;
pub use undo::Undo;
pub(crate) mod grid;
pub use grid::ROW_H;
pub(crate) mod columns;
pub(crate) mod ruler;
mod ruler_lens;
pub(crate) use ruler_lens::Lens;
pub(crate) mod bar;
pub(crate) mod nav;
pub(crate) mod share;
pub(crate) mod cmds;
pub(crate) mod delta;
#[cfg(test)]
mod cols;
mod tab_view;
mod view_state;
mod actions;

pub use log_core::view_cols::*; // layout shim: ticket 13 (Cols moved to log_core)
pub use tab_view::*;
#[cfg(feature = "testing")]
pub mod testing;
