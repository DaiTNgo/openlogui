//! One test binary for the `perf` tests: each file here is a module, so the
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

mod batch_cost;
mod column_resize_cost;
mod filter_change_latency;
mod column_resize_redraws;
mod effect_cost;
mod file_order_latency;
mod flood_interactions;
mod live_batch_ui_work;
mod live_keep_place_flood;
mod live_row_redraws;
mod preview_tab_cost;
mod row_redraws;
mod ruler_cost;
mod ruler_late_lines;
mod ruler_redraws;
mod search_append_cost;
