//! The real binary and `--devices`. What a Device gives is tested on
//! `FakeRemote` in `src/devices/tests.rs`.

use std::process::{Command, Stdio};

#[test]
fn with_devices_a_root_may_be_left_out() {
    let config = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_log_mcp")).arg("--devices").env("LOG_NSH_CONFIG_DIR", config.path()).stdin(Stdio::null()).output().unwrap();
    // It starts, and ends for want of a client: not the usage error.
    assert_ne!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stdout.is_empty());
}
