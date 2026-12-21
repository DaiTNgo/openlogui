//! Shell — the window frame: title bar, docks, center, status bar.
//! Belongs here: the title bar, the left dock, the right dock, the status bar, the Bottom View's tab rows and windows (`bottom_view.rs`: they hold the tabs of the features that have a group there), the center of a non-log tab (`Page` → feature entry fn), the start page with no Log Space. They host features' entry fns. This is R13's closed list (ADR 0048).
//! Not here: what is inside a dock panel or page → its feature folder (the Filter panel → `filter/`, Settings → `settings/`); `registry.rs` is the one list of features' commands, in the palette's order (R4); `cmds.rs` holds the window's own Commands (Workspace, Dock, Panel). Pages, panels and boot are listed here later (ticket 22).
//!
mod title;
pub(crate) use title::title;
pub(crate) mod left_dock;
pub(crate) mod right_dock;
pub(crate) mod bottom_view;
mod status_bar;
pub(crate) use status_bar::status_bar;
mod page;
pub(crate) use page::page_view;
mod start;
pub(crate) use start::start_page;
pub(crate) mod registry;
pub(crate) mod cmds;
