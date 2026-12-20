//! The non-UI part of the Open picker lives in `log_core::files::picker`; this adds the one
//! thing that reads the app's Settings.

pub use log_core::files::picker::*;
use std::path::PathBuf;

/// Where files the user downloads or exports go: `$LOG_NSH_DOWNLOAD_DIR`,
/// else Settings › Download folder, else `~/Downloads`.
pub fn downloads_dir() -> PathBuf {
    downloads_dir_with(&crate::settings::prefs::Prefs::load().choice(crate::settings::prefs::DOWNLOAD_DIR))
}
