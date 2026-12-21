//! Spaces — Log Spaces as the user manages them (Log Space, tab, Static Log Space, Row Order, Warm Tab Budget).
//! Belongs here: open, show, close, remove, rename a Log Space; its tab and the tab bar; the Log Spaces list kept between runs; the merged timeline of a Static Log Space; Row Order and Rotation Chain direction; Warm Tab Budget; the words of a tab whose file is not there yet; Log Space commands.
//! Not here: reading a file or the Open picker → `files/`; the rows drawn → `view/`; a Live Log Space's held lines → `live/`; Devices → `devices/`.
//!
mod undo;
pub use undo::Undo;
pub(crate) mod entry;
mod store;
mod tab_bar;
pub(crate) use tab_bar::tab_bar;
pub(crate) mod agent_groups;
pub(crate) mod ask;
pub(crate) mod cleanup;
pub mod row_order;
pub(crate) mod warm;
pub mod waiting;
pub(crate) mod fresh;
pub(crate) mod tab_note;
pub(crate) mod cmds;
pub mod timeline;
pub(crate) mod actions;
mod state;
mod open;
mod close;
mod show;
pub(crate) mod highlights;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod paint_probe;

pub use state::*;
pub use open::*;
pub use close::*;
