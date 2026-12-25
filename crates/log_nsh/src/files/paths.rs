//! The non-UI part of the Open picker lives in `log_core::files::picker`; this adds the one
//! thing that reads the app's Settings.

pub use log_core::files::picker::{Platform, Recent, Verb, remember, tilde};
pub(crate) use log_core::files::picker::{Entry, ago, cache_dir, config_dir, downloads_dir_with, ends_in_sep, expand, home, is_glob, is_local, list, load_recent, now, now_ms, split_query};
use std::path::PathBuf;

/// Where files the user downloads or exports go: `$LOG_NSH_DOWNLOAD_DIR`,
/// else Settings › Download folder, else `~/Downloads`.
pub fn downloads_dir() -> PathBuf {
    downloads_dir_with(&log_core::prefs::Prefs::load().choice(log_core::prefs::DOWNLOAD_DIR))
}

/// The name of the Device copies folder.
pub const COPIES_FOLDER: &str = "device-copies";

/// The Device copies folder, in the app's cache folder: one folder a Device.
pub fn copies_root() -> PathBuf {
    cache_dir().join(COPIES_FOLDER)
}
