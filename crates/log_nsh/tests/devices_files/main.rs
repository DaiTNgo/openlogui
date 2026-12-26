//! One test binary for the `devices_files` tests: each file here is a module, so the
//! crate and its dependencies are linked once, not once per file (145 files made
//! `target/` tens of GB). The tests set process-wide state (`LOG_NSH_CONFIG_DIR`,
//! the open path), which used to be safe because each file was its own process;
//! now every test takes `serial()` first.

use std::sync::{Mutex, MutexGuard};

static SERIAL: Mutex<()> = Mutex::new(());

/// Held by a test for its whole run. A test that panicked poisons it; the next one goes on.
/// The `LOG_NSH_*` variables an earlier test set are removed first: a Cache Folder left
/// behind moves the next test's remote copies away from where it reads them.
pub fn serial() -> MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let ours: Vec<_> = std::env::vars_os().map(|(k, _)| k).filter(|k| k.to_string_lossy().starts_with("LOG_NSH_")).collect();
    for k in ours {
        // SAFETY: under the lock, with no engine of another test running.
        unsafe { std::env::remove_var(k) };
    }
    guard
}

mod add_device_dialog;
mod archive_unpack;
mod cache_folder;
mod copy_one_file;
mod device_downloads;
mod device_files_browse;
mod device_files_edit;
mod device_files_keys;
mod device_files_many;
mod device_files_row_progress;
mod device_files_transfer;
mod device_form_positions;
mod device_host_key;
mod device_jump_new;
mod device_next_connect;
mod device_path_history;
mod device_port_forwards;
mod device_read_whole;
mod device_rename;
mod device_route;
mod device_route_choices;
mod device_row_menu;
mod device_list_damaged;
mod device_save_keeps_server;
mod device_shell_again;
mod device_shell_end;
mod device_shell_ending;
mod device_shell_folder;
mod preview_devices;
mod device_shell_input;
mod device_shell_keys;
mod device_shell_menu;
mod device_shell_scroll;
mod device_shell_sshd;
mod device_status_bar;
mod device_test_button;
mod device_variables;
mod device_window;
mod devices;
mod devices_adb;
mod devices_adb_server;
mod devices_adb_wifi;
mod exports;
mod long_names;
mod missing_files;
mod open_a_copy_again;
mod open_files;
mod open_files_into;
mod open_picker;
mod open_picker_device_head;
mod open_picker_kept;
mod remote_copy_reload;
mod source_file_set_format;
mod source_file_shown_alone;
mod this_computer;
mod title_transfers;
mod transfers_badge;
mod unpacked_file_menu;
mod utf16_file;
