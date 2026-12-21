//! Saving and reading back the Log Spaces list: `spaces.json` under the config folder is written
//! (gathered, half a second after a change, and at quit) and read at start ([`install`]).

use crate::spaces::{quietly};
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
    let text = SpacesFile::now(w).to_json();
    if SAVER.with(|s| s.borrow().written == text) {
        return;
    }
    // Not written (a full disk, a folder not writable): tried again at the next change.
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

/// Puts back the Log Spaces and tabs of `f`, none read (Dormant). The tab
/// shown at quit is shown and read, unless `show` is false (a file from
/// the command line shows instead).
fn restore(w: Ws, f: SpacesFile, show: bool) {
    let next = f.spaces.iter().map(|e| e.id + 1).max().unwrap_or(1);
    w.next_id.set(next.max(w.next_id.get_untracked()));
    // (The Highlight Rules are each Log Space's, in its entry: `w.fh.rules` is worked out when a tab shows.)
    w.spaces.set(f.spaces);
    w.tabs.set(f.tabs);
    // The Compare tabs come back as they were left, each read when shown.
    crate::compare::restore(w, f.compares);
    if let (true, Some(i)) = (show, f.active) {
        w.activate_tab(i);
    }
    // A tab on Watch reads at once too, without showing (live-tab-watch);
    // every other tab stays Dormant until chosen.
    let watched: Vec<u64> = w.tabs.with_untracked(|v| v.iter().filter(|t| t.watch).map(|t| t.space).collect());
    for id in watched {
        if w.loaded_space_untracked(id).is_none() && !crate::live::is_live(w, id) {
            crate::spaces::quietly(|| crate::live::reopen(w, id));
        }
    }
}

/// Puts back what `spaces.json` kept (`show_active`: read and show the tab
/// shown at quit), then writes it again whenever the Log Spaces, the tabs
/// or the view shown change, and at quit. Called once, by the root component.
pub fn install(w: Ws, show_active: bool) {
    let run = SAVER.with(|s| {
        let mut s = s.borrow_mut();
        s.run += 1;
        s.waiting = false;
        s.run
    });
    crate::spaces::cache_move::move_old_folders();
    UPGRADED.with(|u| u.set(false));
    let read = read_file();
    let upgraded = UPGRADED.with(|u| u.replace(false));
    // What no saved Log Space reads goes from the app's folders, on a thread
    // of its own; with no list that read, nothing goes.
    // The sweep then brings the Index Cache within its limit; with nothing
    // swept, that is done on its own.
    // Remote Caches of earlier runs go before a tab is read (live-remote-cache 4.3).
    crate::live::sweep_old_runs();
    // A command an earlier run left running (it crashed) is said, with its process id.
    crate::live::terminal::report_leftovers(w);
    match crate::spaces::disk_sweep::spaces_of(&read) {
        Some(spaces) => crate::spaces::disk_sweep::start(spaces),
        None => crate::files::index_cache::first_limit_pass(Vec::new()),
    }
    let written = match read {
        Ok(Some(f)) => {
            let text = f.to_json();
            restore(w, f, show_active);
            // Upgraded when read: what the file holds is not this text, so the first save writes it.
            if upgraded { String::new() } else { text }
        }
        Ok(None) => SpacesFile::empty().to_json(),
        Err(e) => {
            w.say(format!("Could not read the saved Log Spaces ({e}): kept as spaces.json.bad"));
            SpacesFile::empty().to_json()
        }
    };
    SAVER.with(|s| {
        let mut s = s.borrow_mut();
        if s.run == run {
            s.written = written;
        }
    });
    effect(move || {
        w.spaces.with(|_| ());
        // Bookmarks and their Notes: not in `w.spaces` until saved (kept_bookmarks `fold`).
        w.marks.kept.with(|_| ());
        w.tabs.with(|_| ());
        w.cmp.specs().with(|_| ());
        w.file.with(|_| ());
        // (Not Search or the Focus Tabs: `spaces.json` does not keep them.)
        w.fh.filter.with(|_| ());
        w.fh.rules.with(|_| ());
        w.time_from.with(|_| ());
        w.time_to.with(|_| ());
        w.cols.with(|_| ());
        w.det_cols.with(|_| ());
        untracked(|| schedule_save(w));
    });
    nsh_core::element::desktop::on_app_quit(move || {
        save_now(w);
        // This run's Remote Caches go with it.
        crate::live::quit_caches();
        async {}
    });
}
