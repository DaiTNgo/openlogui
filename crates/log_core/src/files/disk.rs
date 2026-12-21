//! Disk work off the UI thread.

use std::io;

/// Runs `write` (reading lines and writing a file) on a thread of the
/// blocking pool, not the UI thread: an export of many lines does not
/// freeze the window. A write that could not run says so as an error.
/// Call it from a task of the app's runtime.
pub async fn write_off_ui(write: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    #[cfg(any(test, feature = "testing"))]
    let write = {
        let ui = std::thread::current().id();
        move || {
            exports::note(std::thread::current().id() != ui);
            write()
        }
    };
    tokio::task::spawn_blocking(write).await.unwrap_or_else(|e| Err(io::Error::other(e.to_string())))
}

#[cfg(any(test, feature = "testing"))]
mod exports {
    use std::sync::Mutex;
    /// Exports written, each whether it was off the UI thread (any thread).
    static EXPORTS: Mutex<Vec<bool>> = Mutex::new(Vec::new());

    pub(super) fn note(off_ui: bool) {
        EXPORTS.lock().unwrap_or_else(|e| e.into_inner()).push(off_ui);
    }

    pub(super) fn take() -> Vec<bool> {
        std::mem::take(&mut *EXPORTS.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// The exports written since the last call: for each, whether it was
/// written off the UI thread (tests only).
#[cfg(any(test, feature = "testing"))]
pub fn take_exports() -> Vec<bool> {
    exports::take()
}
