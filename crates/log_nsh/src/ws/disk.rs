//! Disk work off the UI thread.

use nsh_core::prelude::*;

/// Runs `write` (reading lines and writing a file) on a thread of the
/// blocking pool, not the UI thread: an export of many lines does not
/// freeze the window. A write that could not run says so as an error.
pub async fn write_off_ui(write: impl FnOnce() -> std::io::Result<()> + Send + 'static) -> std::io::Result<()> {
    #[cfg(any(test, feature = "testing"))]
    let write = {
        let ui = std::thread::current().id();
        move || {
            crate::diagnostics::probe::export_on(std::thread::current().id() != ui);
            write()
        }
    };
    blocking(write).await.unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())))
}
