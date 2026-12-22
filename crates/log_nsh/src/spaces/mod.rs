//! Spaces — Log Spaces as the user manages them (Log Space, tab, Static Log Space, Row Order).
//! Belongs here: open, show, rename a Static Log Space (`rename.rs`); what Remove Log Space took away (`Removed`, for its Undo); its tab; the Log Spaces list kept between runs; the merged timeline of a Static Log Space; what a Log Space's Row Order is kept as; the words of a tab whose file is not there yet; the cache folders (Remote Copies, archives, indexes) swept and moved by what the saved Log Spaces keep (`disk_sweep`, `cache_move`).
//! Not here: the Log Space Commands (Rename…, Add Files…, Log Format: they also act on a Live Log Space, `live/space_group.rs`); changing the Row Order, the order of files or the name of a Log Space that is Live (`live/space_ops.rs`), the Log Space menu (`shell/space_menu.rs`); closing tabs → `view/tabs.rs`; Remove Log Space itself (it stops Live reading and closes Compare tabs) → `shell/close.rs`; showing a Log Space again (a Live one follows) → `live/open_entry.rs`; reading a file or the Open picker → `files/`; the rows drawn → `view/`; a Live Log Space's held lines → `live/`; Devices → `devices/`.
//!
mod undo;
pub use undo::{Removed, Undo};
pub(crate) mod entry;
pub(crate) mod bookmark_mirror;
pub(crate) mod store;
pub(crate) mod agent_groups;
pub(crate) mod ask;
pub(crate) mod cleanup;
pub(crate) mod remote_copies;
pub(crate) mod cache_move;
pub(crate) mod disk_sweep;
mod waiting;
pub use waiting::waiting_text;
pub(crate) mod fresh;
pub(crate) mod tab_note;
pub(crate) mod rename;
pub(crate) mod timeline;
pub use timeline::{Reading, Space, SpaceFile};
pub(crate) mod actions;
mod state;
mod list;
pub(crate) mod open;
pub(crate) mod show;
pub(crate) mod keep_line;
pub(crate) mod highlights;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod paint_probe;

pub(crate) use state::{Build, CONTENTS_LABELS, RULER_BUCKETS, SharedSpace, SpacesState};
pub use list::{update_entries, set_entries, update_tabs, set_tabs, set_next_id, set_stats, set_file, set_shown_name, set_status, set_load_pct, set_collapsed, reveal_tab};
pub(crate) use open::{Plan, Then, is_quiet, load_planned, load_planned_at, load_with, load_with_formats, open_new_space, open_space, open_space_as, open_static_entry, quietly, read_quietly, unpack_note, unpacking};
