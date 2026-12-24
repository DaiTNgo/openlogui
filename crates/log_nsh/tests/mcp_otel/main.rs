//! One test binary for the `mcp_otel` tests: each file here is a module, so the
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

mod mcp_agent_group;
mod mcp_agent_watch;
mod mcp_bridge;
mod mcp_bridge_until;
mod mcp_rows;
mod mcp_server;
mod mcp_set_format_every;
mod otel_model;
mod otel_plugin;
mod otel_tab;
mod otel_tab_logs;
