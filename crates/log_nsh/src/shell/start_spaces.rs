//! Putting back the Log Spaces and tabs of the last run at start, and keeping `spaces.json` saved from then on.
//! The window's start orchestrates the Log Space model (`spaces`) with Compare's tabs and Live's tabs on Watch.

use crate::spaces::entry::{SpaceEntry, SpacesFile, save_now, schedule_save};
use crate::spaces::store;
use crate::ws::{StripTab, Ws};
use nsh_core::prelude::*;

/// Puts back the Log Spaces and tabs of `f`, none read (Dormant). The tab
/// shown at quit is shown and read, unless `show` is false (a file from
/// the command line shows instead).
fn restore(w: Ws, f: SpacesFile, show: bool) {
    let next = f.spaces.iter().map(|e| e.id + 1).max().unwrap_or(1);
    crate::spaces::set_next_id(w, next.max(w.next_id.get_untracked()));
    // (The Highlight Rules are each Log Space's, in its entry: `w.hl.rules()` is worked out when a tab shows.)
    crate::spaces::set_entries(w, f.spaces);
    crate::spaces::set_tabs(w, f.tabs);
    // The Compare tabs come back as they were left, each read when shown.
    crate::compare::restore(w, f.compares);
    super::tab_order::restore(w, f.tab_order.into_iter().map(|t| t.strip_tab()).collect());
    let open = |t: &StripTab| w.tabs.with_untracked(|v| v.iter().any(|x| *t == StripTab::Log(x.space, x.part)));
    crate::ws::set_preview(w, f.preview.map(|t| t.strip_tab()).filter(open));
    if let (true, Some(i)) = (show, f.active) {
        crate::view::tabs::activate_tab(w, i);
    }
    // A tab on Watch reads at once too, without showing (live-tab-watch);
    // every other tab stays Dormant until chosen.
    let watched: Vec<u64> = w.tabs.with_untracked(|v| v.iter().filter(|t| t.watch).map(|t| t.space).collect());
    for id in watched {
        if crate::spaces::show::loaded_space_untracked(w, id).is_none() && !crate::live::is_live(w, id) {
            crate::spaces::quietly(|| crate::live::reopen(w, id));
        }
    }
}

/// Waits for the config files still being written when it is dropped.
struct FlushAtEnd;

impl Drop for FlushAtEnd {
    fn drop(&mut self) {
        log_core::files::config_file::flush();
    }
}

/// Puts back what `spaces.json` kept (`show_active`: read and show the tab
/// shown at quit), then writes it again whenever the Log Spaces, the tabs
/// or the view shown change, and at quit. Called once, by the root component.
pub fn install(w: Ws, show_active: bool) {
    let run = store::begin_run();
    crate::spaces::cache_move::move_old_folders();
    let (read, upgraded) = store::read_saved();
    // What no saved Log Space reads goes from the app's folders, on a thread
    // of its own; with no list that read, nothing goes.
    // The sweep then brings the Index Cache within its limit; with nothing
    // swept, that is done on its own.
    // Remote Caches of earlier runs go before a tab is read (live-remote-cache 4.3).
    crate::live::sweep_old_runs();
    // A command an earlier run left running (it crashed) is said, with its process id.
    crate::live::terminal::report_leftovers(w);
    // A newer version's list may use a folder in a way this one does not know: nothing goes.
    match crate::spaces::disk_sweep::spaces_of(&read).filter(|_| !store::left_to_newer()) {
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
            w.say(e);
            SpacesFile::empty().to_json()
        }
    };
    store::set_written(run, written);
    // A Live batch writes `w.spaces` (each Log Space's lines are in its entry): only a
    // change to what is saved of them wakes the saving.
    let kept = std::cell::RefCell::new(Vec::<SpaceEntry>::new());
    effect(move || {
        let _t = crate::diagnostics::probe::timed("spaces.start_spaces");
        let changed = w.spaces.with(|now| {
            let mut was = kept.borrow_mut();
            let same = was.len() == now.len() && was.iter().zip(now).all(|(a, b)| a.same_saved(b));
            if !same {
                // Without the lines: holding them here would keep a closed Log Space's.
                *was = now.iter().map(|e| SpaceEntry { loaded: None, ..e.clone() }).collect();
            }
            !same
        });
        if changed {
            untracked(|| schedule_save(w));
        }
    });
    effect(move || {
        // Bookmarks and their Notes: not in `w.spaces` until saved (kept_bookmarks `fold`).
        w.marks.kept().with(|_| ());
        w.tabs.with(|_| ());
        w.cmp.specs().with(|_| ());
        w.tab_order.with(|_| ());
        w.preview.tab().with(|_| ());
        // Which view is shown (not `w.file`: a Live batch writes it).
        w.shown_key.get();
        // (Not Search or the Focus Tabs: `spaces.json` does not keep them.)
        w.filter.filter().with(|_| ());
        w.hl.rules().with(|_| ());
        w.filter.time_from().with(|_| ());
        w.filter.time_to().with(|_| ());
        w.vw.cols().with(|_| ());
        w.vw.det_cols().with(|_| ());
        untracked(|| schedule_save(w));
    });
    nsh_core::element::desktop::on_app_quit(move || {
        save_now(w);
        // On disk before anything slower: the layout, the history and the Bookmarks lists too.
        log_core::files::config_file::flush();
        // This run's Remote Caches go with it.
        crate::live::quit_caches();
        async {}
    });
    // Effects may still run once after the quit hooks, and a window can go without the app quitting.
    // As the engine stops it drops cleanups without running them: the drop is what flushes.
    let end = FlushAtEnd;
    cleanup(move || drop(end));
}
