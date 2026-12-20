//! Shell — the window frame: title bar, docks, center, status bar.
//! Belongs here: the title bar, the left dock, the right dock, the status bar, the center of a non-log tab (`Page` → feature entry fn), the start page with no Log Space. They host features' entry fns. This is R13's closed list (ADR 0048).
//! Not here: what is inside a dock panel or page → its feature folder (the Filter panel → `filter/`, Settings → `settings/`); `registry.rs` is the one list of features' commands (R4); pages, panels and boot are still to come (ticket 05).
//!
pub(crate) mod title;
pub(crate) mod left_dock;
pub(crate) mod right_dock;
pub(crate) mod status_bar;
pub(crate) mod page;
pub(crate) mod start;
pub(crate) mod registry;
