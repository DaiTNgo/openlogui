//! Saving and reading back the Log Spaces list: `spaces.json` under the config folder is written
//! (gathered, half a second after a change, and at quit); `shell/start_spaces.rs` reads it at start.

use super::entry::{SpacesFile, UPGRADED};
use crate::ws::Ws;
use nsh_core::prelude::*;
use std::path::PathBuf;

/// How long changes are gathered before `spaces.json` is written.
const SAVE_AFTER: std::time::Duration = std::time::Duration::from_millis(500);

pub fn spaces_file() -> PathBuf {
    crate::files::paths::config_dir().join("spaces.json")
}

/// What the saving of this window knows: its run (a window made again
/// starts a new one, and a write scheduled by the one before is dropped),
/// whether a write is waiting, and what `spaces.json` holds.
struct Saver {
    run: u64,
    waiting: bool,
    written: String,
}

thread_local! {
    static SAVER: std::cell::RefCell<Saver> = const { std::cell::RefCell::new(Saver { run: 0, waiting: false, written: String::new() }) };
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

/// Writes `spaces.json` now, if it would change.
pub fn save_now(w: Ws) {
    #[cfg(any(test, feature = "testing"))]
    crate::diagnostics::probe::ran(|c| &mut c.saves_made);
    let text = {
        let _t = crate::diagnostics::probe::timed("write.spaces_json_made");
        SpacesFile::now(w).to_json()
    };
    if SAVER.with(|s| s.borrow().written == text) {
        return;
    }
    // Not written (a full disk, a folder not writable): tried again at the next change.
    let _t = crate::diagnostics::probe::timed("write.spaces_json");
    let path = spaces_file();
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| log_core::fs_util::write_atomic(&path, text.as_bytes()));
    match written {
        Ok(()) => SAVER.with(|s| s.borrow_mut().written = text),
        // Tried again at every change: told once a minute.
        Err(e) if log_core::fail::limited("save spaces.json") => {
            log::warn!("save Log Spaces failed: spaces.json ({}): {}; tried again at the next change", path.display(), log_core::fail::describe(&e));
        }
        Err(_) => {}
    }
}

/// Reads `spaces.json`: None when there is none. A file that does not read
/// is renamed `spaces.json.bad` (Err with what was wrong).
fn read_file() -> Result<Option<SpacesFile>, String> {
    let path = spaces_file();
    let Some(text) = log_core::fail::read_text(&path, "saved Log Spaces") else { return Ok(None) };
    match SpacesFile::from_json(&text) {
        Ok(mut f) => {
            // What moved to the cache folder is read from there.
            crate::spaces::cache_move::follow_saved(&mut f);
            Ok(Some(f))
        }
        Err(e) => {
            let bad = path.with_extension("json.bad");
            log::warn!("read saved Log Spaces failed: spaces.json ({}): {}; set aside as {}", path.display(), log_core::fail::json(&e), log_core::fail::file_name(&bad));
            if let Err(re) = std::fs::rename(&path, &bad) {
                log::warn!("set aside saved Log Spaces failed: spaces.json ({}): {}", path.display(), log_core::fail::describe(&re));
            }
            Err(e.to_string())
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
            s.written = text;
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
