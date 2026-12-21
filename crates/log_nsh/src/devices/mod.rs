//! Devices — Devices in the UI (Devices panel, Device tab, Device Files).
//! Belongs here: the Devices dock panel, the Device tab, its Shell, Device Files browse/edit/transfer, add/edit dialogs, ADB and SSH settings screens, and what they ask of following and of the Log Spaces (`asks.rs`: plain requests that `shell/device_asks.rs` does).
//! Not here: the transports and Device types → `log_core::device`; following a Device into a log → `live/`; the Terminal's own input → `terminal/`.
//!
//! Devices in the UI: the Devices panel of the left dock ([`dock`]), and the
//! Device tab ([`tab`]): its Shell in the middle, its right dock with Files
//! and Transfers ([`files`]), its own status bar ([`tab::status_bar`]) and
//! Device Settings ([`settings`]).
//!
//! [`Devs`] holds the signals (one field of `Ws`); [`Rt`] is what each open
//! Device is doing (connection, folder, ticks, transfers). What cannot sit
//! in a signal (reply channels, the Shell's input, its output so far, the
//! Terminal) is in a thread-local [`Side`] per Device.

pub mod adb_app;
pub mod adb_server;
pub mod add_dialog;
pub mod browser;
pub(crate) mod bugreport;
pub mod cmds;
pub mod dock;
pub mod edit;
pub mod logcat_advanced;
mod files;
pub(crate) use files::right_dock;
mod files_view;
mod forwards;
mod form_index;
mod jump_new;
mod settings;
pub mod sign_in_ask;
mod ssh_fill;
pub mod tab;
mod xfer;

use log_core::device::{self, ConnEvent, Device, FileEntry, Kind, ShellIn, Store};
use crate::files::reading::fmt_clock;
use crate::ws::{Page, Ws};
use nsh_base::{Terminal, TerminalApi};
use nsh_core::element::desktop::{MenuItem, popup_menu_at};
use nsh_core::prelude::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};


mod state;
mod conn;
mod nav;
mod transfers;
mod follow;
mod asks;
mod reload;
mod fileops;
mod list;
mod shell;
mod actions;

pub use state::View;
pub use state::*;
pub use conn::*;
pub use nav::list;
pub use nav::*;
pub use transfers::*;
pub use follow::*;
pub use asks::*;
pub use reload::*;
pub use fileops::*;
pub use list::*;
pub use shell::*;
pub use actions::*;
