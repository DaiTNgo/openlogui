//! Live — Live Log Spaces (Live Log Space, held lines, Follow, Live Window).
//! Belongs here: following Devices into a Live Log Space, its held lines, logcat, Edit, its Terminal embed, the Bottom View Terminal's console (`console/`: it counts the lines a command caused in the Live Log Space), the Follow browser, Copy as one file (reads a Live Log Space, writes nothing of it, R12), the Log Space Commands (`space_group.rs`: Rename…, Add Files…, Log Format, they also act on a Live one), the order of a Log Space's rows and files and its name when changed (`space_ops.rs`: a Live one is built again from what it holds, a Static one read again), applying a Log Format to a Log Space or file (`format_apply.rs`: it writes the Log Space's format and reads it again), the Warm Tab Budget (which tabs left go Dormant: it counts what a Live Log Space holds), showing a Log Space again (`open_entry.rs`: a Live one follows, any other goes to `spaces::open::open_static_entry`).
//! Not here: the Device and its connection → `devices/`; the engine's live rules → `log_core::live`; the Terminal's own shell and input → `terminal/`; Static Log Spaces → `spaces/`.
//!
//! Live Log Spaces: files followed on a Device as they grow (and Remote
//! Commands, whose output is the log). Each one is a tab like a Static Log
//! Space, its files merged by timestamp; new lines are added at the end of
//! the view, which stays at the bottom until the user scrolls up.
//!
//! The lines come from a source per file (`device::Remote::follow`: log_core's
//! `RemoteFileSource` / `RemoteCommandSource` over SSH, a fake in tests).
//! A pump takes what they sent every [`TICK`], and the space shown gets a new
//! build with the new rows at its end (`held`), so Search, Filter and the
//! rest see the lines as they come. The pump (taking the batches, indexing
//! the new bytes, trimming the Live Window) and the build run on a worker
//! thread; the UI thread only takes in the finished build and the status.
//!
//! The log tab's top bar has Pause and Clear while the tab is live, and the
//! ⋯ menu Load more and Download (a Remote File) or Save output (a Remote
//! Command). Breaks show above rows: older lines that left the Live Window
//! (with Load more), a cleared file, a rotated file, a lost connection.

mod undo;
pub use undo::Undo;
pub(crate) mod open_entry;
pub mod format_apply;
pub mod follow_browser;
pub mod copy_one_file;

pub mod android;
pub mod browser;
pub mod call;
pub mod edit;
pub mod held;
mod logcat_edit;
pub(crate) use logcat_edit::overlay as logcat_overlay;
mod new_lines;
pub mod picker;
pub mod open_picker;
mod sources;
pub mod console;
pub mod terminal;
pub mod terminal_panel;
pub mod scope;
pub mod ui;
mod watch;
pub(crate) mod warm;
pub(crate) mod space_ops;
pub(crate) mod space_group;

// What live-tab-watch groups 2, 4 and 5 build on (the tab's sign, Agent Tabs).
pub use watch::{Reason, WATCH_FULL, WATCH_MAX, can_watch, has_command, is_watched, new_errors, reads_hidden, reads_now, set_watch, tab_name, toggle_watch, watch_full, watch_of};
pub use new_lines::has_new_lines;

use crate::command::ctx::Ctx;
use log_core::device::{self, Follow};
use crate::kit::os_words::{LOCAL_DEVICE, shown_device_here, shown_source_here};
use crate::spaces::entry::{SourceSpec, SpaceEntry, SpaceKind, ViewState};
use crate::ws::*;
use held::{Limits, LiveFile, LiveSpace, Prepared, Top};
pub use held::{BROWSER_KEY, TERMINAL_KEY, key_of_path};
use log_core::row_order::RowOrder;
use nsh_core::prelude::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How often the sources are read.
pub const TICK: Duration = Duration::from_millis(150);

mod state;
mod follow;
mod cache;
mod lifecycle;
mod pump;
mod anchors;
mod controls;
mod format_clock;
mod order;
mod files;
mod install;
pub(crate) mod cmds;

pub use state::{FileInfo, Info, Live, limits, shown, devices_of, follows_on, follow_into, device_states_of, lost_devices, followed_files_on, is_live, waits_to_reconnect, can_reconnect, SidebarInfo, sidebar, spaces};
pub(crate) use state::{stops, apply_scope, drop_outside, scope_counts, device_of_row};
use crate::devices::sign_in_ask::{SignIn, SignInOwner};
use state::{Shared, lock, SPACES, BUSY, STOPS, SLEEPING_MARKS, SYNC_TICKS, shared, with_space, sign_ins, read_space};
pub use follow::{follow, follow_since, follow_local};
pub(crate) use follow::{follow_with};
use follow::follow_open;
#[cfg(test)]
use follow::{local_source, tail_offset};
pub use cache::{cache_root, space_cache_dir, sweep_old_runs, quit_caches};
pub(crate) use cache::{all_terminal_links, cached};
use cache::remove_space_caches;
#[cfg(test)]
use cache::remove_caches_in;
pub use lifecycle::{keep_sources, reopen, stop, let_go, is_asleep, uses_device, uses_browser, release_device, release_device_quiet, held_bytes, command_name};
pub(crate) use lifecycle::{own_format};
use lifecycle::{closed_live, source_of, is_source_of, options_for};
#[cfg(test)]
use lifecycle::{sleep_space, wake_space, end_shells, let_go_lines, sources_devices};
pub use pump::{is_hidden};
pub(crate) use pump::{settle_reads};
use pump::{start, tick_space, rows_now, show_info};
#[cfg(test)]
use pump::info_of;
use anchors::{Anchored, anchor_bookmarks, follow_bookmarks};
pub use controls::{pause, resume, toggle_pause, is_paused};
use controls::{on_shown, control, control_shown};
pub use format_clock::{rename, set_format, source_format, source_formats, set_source_format, set_source_formats, set_clock_offset, set_raw_time};
use format_clock::keep_source_formats;
#[cfg(test)]
use format_clock::adopt_upgraded_formats;
pub(crate) use order::{kept_row_order, kept_file_order, switch_row_order, rebuild_now};
use order::{keep_clock};
pub use files::{reading_format_id, file_format_changed, remove_file, clear, put_cleared_back, load_more, cancel_load, back_to_window, retry, retry_space, download, save_output};
pub use install::{viewed, follow_end, install, install_sign_in_owner, mark, lines_since, rows_held};
#[cfg(test)]
use install::reading;
pub use cmds::{register, follow_other_in};
#[cfg(test)]
use cmds::{WATCH_ARGS, watch_cmd, FOLLOW_OTHER_ARGS, follow_other_cmd, space_of, pause_cmd, clear_cmd, load_more_cmd};
