//! What a Device screen asked of the Log Spaces and of following (`devices::Request`), done.
//!
//! The Device's Files, Browser tab, Settings and Reloads write what they want as plain data
//! (`devices::ask`); this Effect reads it and calls what the Device screen may not: follow in a
//! Live Log Space (`live`), open files or copies in a Static one (`spaces`), go to a Log Space
//! that holds the copies already (`open_entry`).

use crate::devices::Request;
use crate::spaces::entry::{SourceSpec, SpaceEntry, SpaceKind};
use crate::ws::*;
use nsh_core::prelude::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Called once by the root component: reads the requests as they are made.
pub fn install(w: Ws) {
    effect(move || {
        for a in crate::devices::take_asks(w) {
            untracked(|| done(w, a));
        }
    });
}

fn done(w: Ws, a: Request) {
    match a {
        Request::Follow { device, what } => {
            let into = crate::live::follow_into(w, &device);
            crate::live::follow(w, &device, what, into, None);
        }
        Request::FollowGlob { device, now, pat } => {
            let into = crate::live::follow_into(w, &device);
            crate::live::picker::follow_glob(w, &device, now, into, None, None, pat);
        }
        Request::LastBoot { device, spec } => {
            let into = crate::live::follow_into(w, &device);
            crate::live::android::open_last_boot(w, &device, spec, into);
        }
        Request::OpenFiles { opened, name, check } => {
            log_core::files::archives::note_unpacked(opened.reports);
            if check {
                crate::spaces::open::open_new_space(w, opened.paths, name, opened.names);
            } else {
                crate::spaces::open::open_space_as(w, opened.paths, None, name, opened.names);
            }
            let _ = log_core::files::archives::take_noted();
        }
        Request::OpenCopy { device, files } => open_copy(w, device, files),
        Request::FollowBrowser { device, tabs, ticks, pattern, into } => follow_browser(w, device, tabs, ticks, pattern, into),
    }
}

/// The tabs ticked and the URL Pattern, read in the Live Log Space `into` or a new one.
fn follow_browser(w: Ws, device: String, tabs: Vec<log_core::cdp::TabInfo>, ticks: Vec<String>, pattern: String, into: Option<u64>) {
    use crate::live::browser::{FollowRequest, follow, follow_picks};
    let said = follow_picks(&device, &tabs, &ticks, &pattern).and_then(|picks| follow(w, FollowRequest { device: device.clone(), picks, into, name: None }));
    crate::devices::browser::followed(w, &device, said);
}

/// The file a Static Log Space reads the source `s` from, when the app may
/// have it under the Device copies folder: a Remote Copy's, or a plain path.
fn copy_path(s: &SourceSpec) -> Option<&PathBuf> {
    match s {
        SourceSpec::RemoteCopy { data_path, .. } => Some(data_path),
        SourceSpec::Local(p) => Some(p),
        _ => None,
    }
}

/// The Static Log Spaces of the sidebar, and which of the Remote Copies
/// `locals` a Log Space reads: one of those, or one removed whose Undo is
/// still there (Undo shows it again, read from that copy). Such a copy is
/// not written: the Log Space reads it through its Line Index.
fn copies_held(w: Ws, locals: &[PathBuf]) -> (Vec<SpaceEntry>, Vec<bool>) {
    let spaces: Vec<SpaceEntry> = w.spaces.with_untracked(|v| v.iter().filter(|e| e.kind == SpaceKind::Static).cloned().collect());
    let undoable = crate::spaces::cleanup::undoable();
    let held = locals.iter().map(|p| p.is_file() && spaces.iter().chain(&undoable).any(|e| e.sources.iter().any(|s| copy_path(s) == Some(p)))).collect();
    (spaces, held)
}

/// Open a copy of `files` of the Device `name`: copied to this computer (the Device's), then open
/// as one Static Log Space. Files whose Remote Copies a Static Log Space reads already are not
/// read from the Device again: the app goes to the Log Space of exactly these files and says so;
/// when only some are held, or no one Log Space has exactly these, the others are read and all
/// open as a new one.
fn open_copy(w: Ws, name: String, files: Vec<String>) {
    let (locals, names) = crate::devices::copy_targets(&name, &files);
    // Read by an earlier Open a copy that has not opened its Log Space yet: not read twice at once.
    if crate::devices::still_copying(w, &name, &locals, &names) {
        return;
    }
    let what = names.join(", ");
    // A Remote Copy a Log Space reads is never written over: not read again.
    let (spaces, held) = copies_held(w, &locals);
    if held.iter().all(|h| *h) {
        // The Static Log Space of exactly these files, in any order: the app goes to it.
        let mine: BTreeSet<&PathBuf> = locals.iter().collect();
        let same = spaces.iter().find(|e| {
            let theirs: Vec<Option<&PathBuf>> = e.sources.iter().map(copy_path).collect();
            theirs.iter().all(|p| p.is_some()) && theirs.into_iter().flatten().collect::<BTreeSet<_>>() == mine
        });
        if let Some(e) = same {
            let (copies, was) = if names.len() == 1 { ("A copy", "was") } else { ("Copies", "were") };
            let note = format!("{copies} of {what} of {name} {was} already open in the Log Space {}: not read again.", e.name);
            let id = e.id;
            crate::devices::clear_ticks(w, &name);
            crate::live::open_entry::open_entry(w, id, None);
            w.say(note);
            return;
        }
    }
    crate::devices::copy_missing(w, &name, files, locals, held, move |paths| {
        if !paths.is_empty() {
            crate::spaces::open::open_space(w, paths, None);
        }
    });
}
