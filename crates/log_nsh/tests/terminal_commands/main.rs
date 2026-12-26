//! One test binary for the `terminal_commands` tests: each file here is a module, so the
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

mod agent_commands;
mod agent_command_limits;
mod agent_devices;
mod agent_groups;
mod agent_reads_view;
mod agent_sets;
mod agent_shortcuts_live_files;
mod agent_tab_views;
mod browser_console_gui;
mod command_args;
mod command_dialogs;
mod command_files;
mod command_window;
mod commands;
mod commands_dock;
mod commands_tab;
mod device_variables_dialog;
mod menu_parity;
mod patterns_compare_commands;
mod preview_commands;
mod script_key_cost;
mod tab_window_commands;
mod script_writes;
mod shell_remote;
mod terminal;
mod terminal_ask_stop;
mod terminal_close;
mod terminal_flood;
mod terminal_live_batch;
mod terminal_log_space;
mod terminal_log_space_keys;
mod terminal_log_space_lifecycle;
mod terminal_save_line;
mod terminal_shell;
mod terminal_shell_close;
mod terminal_shell_retry;
mod terminal_shell_sshd;
mod view_commands;
