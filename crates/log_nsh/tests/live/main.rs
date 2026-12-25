//! One test binary for the `live` tests: each file here is a module, so the
//! crate and its dependencies are linked once, not once per file (145 files made
//! `target/` tens of GB). The tests set process-wide state (`LOG_NSH_CONFIG_DIR`,
//! the open path), which used to be safe because each file was its own process;
//! now every test takes `serial()` first.

use std::sync::{Mutex, MutexGuard};

static SERIAL: Mutex<()> = Mutex::new(());

/// Held by a test for its whole run. A test that panicked poisons it; the next one goes on.
pub fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

mod follow_browser;
mod live;
mod live_arrival_time;
mod live_bookmarks;
mod live_clock_offset;
mod live_dormant_cache;
mod live_edit;
mod live_keep_place;
mod live_log_format;
mod live_network_return;
mod live_note_buttons;
mod live_pause_window;
mod live_rotated_files;
mod live_rule44;
mod live_save_output;
mod live_sign_in;
mod live_sources_ui_logic;
mod live_starting_time;
mod live_tab_scroll;
mod live_trim;
mod live_two_devices_drop;
mod live_watch;
mod logcat;
mod logcat_kernel;
mod patterns_live;
mod spaces_sidebar_live_batch;
mod time_deltas_live;
