//! Devices — Devices in the UI (Devices panel, Device tab, Device Files).
//! Belongs here: the Devices dock panel, the Device tab, its Shell, Device Files browse/edit/transfer, add/edit dialogs, ADB and SSH settings screens, and what they ask of following and of the Log Spaces (`asks.rs`: plain requests that `shell/device_asks.rs` does).
//! Not here: the transports and Device types → `log_core::device`; following a Device into a log → `live/`; the Terminal's own input → `terminal/`.
//!
//! Devices in the UI: the Devices panel of the left dock ([`dock`]), and the
//! Device tab ([`tab`]): its Shell in the middle, its right dock with Files
//! and Transfers ([`files`]), its own status bar ([`status_bar`]),
//! Device Settings ([`settings`]) and, in the title bar, the Transfers of the
//! Devices whose tab is not shown (`title_item`).
//!
//! [`Devs`] holds the signals (one field of `Ws`); [`Rt`] is what each open
//! Device is doing (connection, folder, ticks, transfers). What cannot sit
//! in a signal (reply channels, the Shell's input, its output so far, the
//! Terminal) is in a thread-local [`Side`] per Device.

pub(crate) mod adb_app;
pub(crate) mod adb_server;
pub(crate) mod add_dialog;
pub(crate) mod browser;
pub(crate) mod bugreport;
pub(crate) mod cmds;
pub(crate) mod dock;
pub(crate) mod edit;
pub use edit::{set_opener, set_timing};
pub(crate) mod logcat_advanced;
mod files;
pub(crate) use files::{right_dock, right_dock_shows};
mod files_view;
mod forwards;
mod form_index;
mod jump_new;
pub(crate) mod name_dialog;
mod settings;
pub(crate) use settings::questions as test_questions;
pub(crate) mod sign_in_ask;
mod ssh_fill;
pub(crate) mod status_bar;
mod progress;
mod title_item;
pub(crate) use title_item::title_item;
mod transfers_chip;
pub(crate) mod tab;
mod xfer;

use nsh_core::prelude::*;


mod state;
mod conn;
mod agent_adb;
mod agent_files;
mod dir_listing;
mod nav;
mod transfers;
mod wheel;
mod follow;
mod asks;
mod reload;
mod replay;
mod paste;
mod ending;
mod delete_ask;
mod fileops;
mod list;
mod shell;
mod actions;

pub use state::View;
pub(crate) use state::{Adding, Naming, TestAsk, Tested, Ask, Conn, DPanel, Devs, Edit, EditKind, FormError, Retry, Rt, Transfer, edit_text, list_focus, lost_words, path_focus, set_dialog, set_edit_text, set_list_focus, set_list_height, set_path_focus};
use state::{SHELL_LINES, TRANSCRIPT_MAX, side};
pub(crate) use conn::{tab_work, answer, connect, connect_quiet, disconnect, hold_for_commands, live_spaces, open, open_settings, reconnect, release, release_quiet, set_live_use, shown, trust, watch_tabs};
use conn::lost;
pub use conn::set_retry_wait;
pub(crate) use dir_listing::{entries_json, list_dir};
pub use nav::list;
pub(crate) use nav::{go_back, go_forward, go_up, refresh};
pub(crate) use transfers::{download, download_ended, download_targets, download_to, picked, picked_files, targets_numbered, upload, upload_to};
use transfers::{base, transfer};
pub(crate) use follow::{LOGCAT_KEY, clear_ticks, copy_missing, copy_then, copy_targets, follow_sources, install, logcat_context, logcat_pressed, open_files, open_last_boot, open_logcat_settings, still_copying};
pub(crate) use asks::{FollowIn, Request, ask, take_asks};
pub(crate) use reload::reread_copies;
use reload::{COPYING, RELOADS};
pub(crate) use fileops::{cd_shell, delete, edit_blur, edit_cancel, edit_commit, go_home, start_new, start_rename};
pub(crate) use list::{FileLine, Lines, answer_big, ask_delete, clear_selection, dir_context, empty_pressed, follow_logs_in, is_archive, lines, list_key, open_default, row_context, row_pressed, stop_waiting_logs};
pub(crate) use shell::{attach_term, clear_shell, shell_input, shell_text, shell_tail, start_shell, sync_cwd, term_input};
use shell::{focus_term, say, say_after_program, term_api, write_term};
pub(crate) use paste::{paste_ask, paste_clipboard, send_text};
pub(crate) use delete_ask::delete_popover;
pub(crate) use ending::{End, From as EndFrom, asks_to_close, checking as checking_shell, end_shell, ending_ask, ending_at, shell_asked};
pub(crate) use actions::{add_device, copy_address, import_ssh_config, menu_items, quick_connect, quick_save, remove, row_menu};
