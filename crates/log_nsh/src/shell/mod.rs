//! Shell — the window frame: title bar, docks, center, status bar.
//! Belongs here: the tab bar (the tabs of Log Spaces, File Views and pages, composing spaces, live and compare), the Log Space menu (`space_menu.rs`), doing what a Device screen asked of following and of the Log Spaces (`device_asks.rs`: it reads `devices::Request`, and calls `live` and `spaces`), Remove Log Space (`close.rs`: it stops Live reading and closes Compare tabs; it also asks the user's close of a page, `page.rs`, and of many tabs, `close_many.rs`), keeping the tab the user only looked at once they work in it (`keep_worked.rs`), the title bar, the macOS menu bar (`app_menu.rs`: it lists commands of every feature), the window itself, closed and back again (`main_window.rs`), the left dock, the right dock, the status bar, the Bottom View's tab rows and windows (`bottom_tabs.rs`, `bottom_view.rs`: they hold the tabs of the features that have a group there), the center of a non-log tab (`Page` → feature entry fn), the window of its own such a tab can be moved into (`page_windows.rs`), the start page with no Log Space, the note about config files that did not read or are a newer version's (`damaged_files.rs`), the start of the Log Spaces and tabs saved by the last run (`start_spaces.rs`). They host features' entry fns. This is R13's closed list (ADR 0048).
//! Not here: what is inside a dock panel or page → its feature folder (the Filter panel → `filter/`, Settings → `settings/`); `registry.rs` is the one list of features' commands, in the palette's order (R4); `cmds.rs` holds the window's own Commands (Workspace, Dock, Panel). Pages, panels and boot are listed here later (ticket 22).
//!
pub(crate) mod absent_note;
pub(crate) mod app_menu;
pub(crate) mod close;
pub(crate) mod close_many;
pub(crate) mod damaged_files;
pub(crate) mod device_asks;
pub(crate) mod space_menu;
pub(crate) mod start_spaces;
mod tab_bar;
mod tab_drag;
pub(crate) mod tab_order;
mod tab_strip;
mod bottom_tabs;
pub(crate) use tab_bar::tab_bar;
mod title;
pub(crate) use title::title;
pub(crate) mod left_dock;
pub(crate) mod main_window;
pub(crate) mod right_dock;
pub(crate) mod bottom_view;
pub(crate) mod status_bar;
pub(crate) use status_bar::status_bar;
pub(crate) mod page;
pub(crate) mod page_windows;
pub(crate) use page::page_view;
mod start;
pub(crate) use start::start_page;
pub(crate) mod registry;
pub(crate) mod cmds;
pub(crate) mod keys;
pub(crate) mod keep_worked;
