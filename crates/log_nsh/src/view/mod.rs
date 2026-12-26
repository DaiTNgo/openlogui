//! View — the Main View (rows, column headers, overview ruler, view bar, View Settings).
//! Belongs here: the rows and column headers, Column Resize Handle and its guide line, the overview ruler and Ruler Lens, the view bar (Search field + Go to time), landmarks and the Time Gap mark, the keys that move the current line, Copy/Paste View Settings, View commands, the test bridge, the Main View's tabs (`tabs.rs`: showing a tab, closing tabs, letting go of an Agent Tab's View), opening and closing Agent Tabs.
//! Not here: the Search itself → `search/`; the Filter → `filter/`; Highlight Rules → `highlight/`; the Inspector → `inspector/`; Line Selection, Markers, Bookmarks → `marks/`.
//!
mod alt_menu;
mod undo;
mod move_keys;
pub(crate) use move_keys::{Step, focus_window_keys, line_keys, move_line};
pub(crate) mod agent_groups;
pub use undo::Undo;
pub(crate) mod grid;
pub use grid::ROW_H;
pub(crate) mod columns;
pub(crate) mod columns_panel;
pub(crate) mod ruler;
mod ruler_lens;
pub(crate) use ruler_lens::Lens;
pub(crate) mod bar;
pub(crate) mod nav;
pub(crate) mod share;
pub(crate) mod cmds;
pub(crate) mod count_rows;
pub(crate) mod hl_templates;
pub(crate) mod delta;
#[cfg(test)]
mod cols;
mod tab_view;
mod state;
mod view_state;
pub(crate) mod filter_run;
pub(crate) mod focus_lines;
pub(crate) mod actions;
pub(crate) mod tabs;

pub(crate) use tab_view::{TabView, ViewRuns};
pub use state::ViewsState;
