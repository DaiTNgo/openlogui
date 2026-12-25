//! Saving and reading back the Log Spaces list: `spaces.json` under the config folder is written
//! (gathered, half a second after a change, and at quit); `shell/start_spaces.rs` reads it at start.

use super::entry::{SPACES_VERSION, SpacesFile, UPGRADED};
use crate::ws::Ws;
use nsh_core::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// How long changes are gathered before `spaces.json` is written.
const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(500);

pub fn spaces_file() -> PathBuf {
    crate::files::paths::config_dir().join("spaces.json")
}

/// `spaces.json` was written by a newer version of the app: this one leaves it as it is.
static NEWER: AtomicBool = AtomicBool::new(false);

/// Whether `text` (of a `spaces.json`) was written by a newer version of the app, which this one
/// would cut down to what it knows. Remembered, for the note ([`left_to_newer`]).
fn newer(text: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Version {
        version: u64,
    }
    // The version alone: the rest may not read here.
    let newer = serde_json::from_str::<Version>(text).is_ok_and(|v| v.version > u64::from(SPACES_VERSION));
    if newer && !NEWER.swap(true, Ordering::Relaxed) {
        log::warn!("saved Log Spaces are from a newer version of the app: spaces.json is not written");
    }
    newer
}

/// Whether nothing is saved because `spaces.json` is a newer version's, since the start or since
/// that version wrote it.
pub(crate) fn left_to_newer() -> bool {
    NEWER.load(Ordering::Relaxed)
}

/// What the saving of this window knows: its run (a window made again
/// starts a new one, and a write scheduled by the one before is dropped),
/// whether a write is waiting, and what `spaces.json` held when it was read
/// (None once a save was given to the writer, which looks at the file itself).
struct Saver {
    run: u64,
    waiting: bool,
    written: Option<String>,
}

thread_local! {
    static SAVER: std::cell::RefCell<Saver> = const { std::cell::RefCell::new(Saver { run: 0, waiting: false, written: None }) };
}

/// Called on every change to the Log Spaces, the tabs or the view shown:
/// writes `spaces.json` [`SAVE_AFTER`] later, with every change made by
/// then (a Live Log Space changes many times a second: one write gathers
/// them). Nothing is written when the text is what the file holds.
pub fn schedule_save(w: Ws) {
    let run = SAVER.with(|s| {
        let mut s = s.borrow_mut();
        if s.waiting || s.run == 0 {
            return None;
        }
        s.waiting = true;
        Some(s.run)
    });
    let Some(run) = run else { return };
    w.root.run(|| {
        set_timeout(SAVE_AFTER, move || {
            if SAVER.with(|s| s.borrow().run) != run {
                return;
            }
            SAVER.with(|s| s.borrow_mut().waiting = false);
            save_now(w);
        })
    });
}

/// Gives `spaces.json` to the writer thread now, if it would change. It is on disk after
/// `config_file::flush`.
pub fn save_now(w: Ws) {
    #[cfg(any(test, feature = "testing"))]
    crate::diagnostics::probe::ran(|c| &mut c.saves_made);
    let text = {
        let _t = crate::diagnostics::probe::timed("write.spaces_json_made");
        SpacesFile::now(w).to_json()
    };
    if SAVER.with(|s| s.borrow().written.as_ref() == Some(&text)) {
        return;
    }
    let _t = crate::diagnostics::probe::timed("write.spaces_json");
    // Whether this write succeeds is not known here: from now on the writer compares with the
    // file, so one that failed is tried again at the next change.
    SAVER.with(|s| s.borrow_mut().written = None);
    log_core::files::config_file::write_later_unless(spaces_file(), text, newer);
}

/// Reads `spaces.json`: None when there is none. A file that does not read
/// is renamed `spaces.json.bad` (Err with what to say). One whose text cannot
/// be read is kept by the next save (`log_core::damaged`). A newer version's
/// is read as far as it can be and stays where it is ([`left_to_newer`]).
fn read_file() -> Result<Option<SpacesFile>, String> {
    NEWER.store(false, Ordering::Relaxed);
    let path = spaces_file();
    let Some(text) = log_core::fail::read_config(&path, "saved Log Spaces") else { return Ok(None) };
    let newer = newer(&text);
    match SpacesFile::from_json(&text) {
        Ok(mut f) => {
            // What moved to the cache folder is read from there.
            crate::spaces::cache_move::follow_saved(&mut f);
            Ok(Some(f))
        }
        Err(e) if newer => {
            log::warn!("read saved Log Spaces failed: spaces.json of a newer version ({}): {}", path.display(), log_core::fail::json(&e));
            Ok(None)
        }
        Err(e) => {
            log::warn!("read saved Log Spaces failed: spaces.json ({}): {}", path.display(), log_core::fail::json(&e));
            let kept = match log_core::damaged::set_aside(&path) {
                Ok(bad) => format!("kept as {}", log_core::fail::file_name(&bad)),
                Err(re) => {
                    log::warn!("set aside saved Log Spaces failed: spaces.json ({}): {}", path.display(), log_core::fail::describe(&re));
                    // Tried again before the first save, which fails when it still cannot move.
                    log_core::damaged::found(&path, log_core::fail::json(&e));
                    "left as it is".to_string()
                }
            };
            Err(format!("Could not read the saved Log Spaces ({e}): {kept}"))
        }
    }
}

/// A new run of this window's saving begins: a write scheduled by an earlier run is dropped.
pub(crate) fn begin_run() -> u64 {
    SAVER.with(|s| {
        let mut s = s.borrow_mut();
        s.run += 1;
        s.waiting = false;
        s.run
    })
}

/// `spaces.json` is read for the run `run`: what it holds is `text` (the first save writes only if it differs).
pub(crate) fn set_written(run: u64, text: String) {
    SAVER.with(|s| {
        let mut s = s.borrow_mut();
        if s.run == run {
            s.written = Some(text);
        }
    });
}

/// `spaces.json` read, and whether it was an older version that was upgraded while reading.
pub(crate) fn read_saved() -> (Result<Option<SpacesFile>, String>, bool) {
    UPGRADED.with(|u| u.set(false));
    let read = read_file();
    let upgraded = UPGRADED.with(|u| u.replace(false));
    (read, upgraded)
}
