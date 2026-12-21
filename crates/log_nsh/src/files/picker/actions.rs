//! The Open picker's actions on the window (⌘O).

use nsh_icon_lucide::Lucide;
use crate::files::reading::{GoTo, Stats, parse_go_to};
use crate::files::paths::{self as picker, Entry, Recent};
use nsh_core::prelude::*;
use crate::ws::*;
use crate::kit::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

pub fn open_picker(w: Ws) {
    let pk = w.pk;
    pk.q.set(String::new());
    pk.ticked.set(Vec::new());
    pk.into.set(None);
    w.open_menu.set(false);
    pk.names.reset();
    pk.opt.reset();
    w.live.pk.reset();
    pk.open.set(true);
}

/// Add files… (the menu of a Static Log Space's row): Open Files with the
/// Log Space `id` already picked as where the files go (it can still be changed).
pub fn open_picker_into(w: Ws, id: u64) {
    open_picker(w);
    w.pk.into.set(Some(id));
}

pub fn close_picker(w: Ws) {
    w.pk.open.set(false);
    w.pk.opt.pop.set(None);
}

/// A path on this Mac lists its folder; anything else (a server) waits for the Devices dock.
pub fn pk_local(w: Ws) -> bool {
    picker::is_local(w.pk.q.get().trim())
}

pub fn pk_listing(w: Ws) -> Result<(PathBuf, String, Vec<Entry>), String> {
    let (dir, pat) = picker::split_query(w.pk.q.get().trim());
    picker::list(&dir, &pat).map(|v| (dir, pat, v)).map_err(|e| e.to_string())
}

pub fn pk_targets(w: Ws) -> Vec<PathBuf> {
    let ticked = w.pk.ticked.get();
    if !ticked.is_empty() {
        return ticked;
    }
    let q = w.pk.q.get();
    let q = q.trim();
    if !picker::is_local(q) {
        return Vec::new();
    }
    let p = picker::expand(q);
    if p.is_file() {
        return vec![p];
    }
    // Following, a file that is not there yet is taken when the folder is: the
    // source waits for it ("Waiting for <path>"), as for a log that is deleted
    // and made again.
    if w.pk.opt.follow_local.get() && p.is_absolute() && !q.ends_with('/') && !picker::is_glob(&p.to_string_lossy()) && !p.exists() && p.parent().is_some_and(|d| d.is_dir()) {
        return vec![p];
    }
    let (dir, pat) = picker::split_query(q);
    if !picker::is_glob(&pat) {
        return Vec::new();
    }
    picker::list(&dir, &pat).map(|v| v.into_iter().filter(|e| !e.is_dir).map(|e| e.path).collect()).unwrap_or_default()
}

pub fn pk_go(w: Ws) {
    // A Device typed: Follow (or Copy whole).
    if !w.pk.q.get().trim().is_empty() && !pk_local(w) {
        crate::live::picker::go(w);
        return;
    }
    crate::files::picker::go_local(w);
}

/// "Browse this Mac…": the system's open dialog. The files picked follow the
/// picker's Open / Follow switch as it was when pressed: Follow follows them
/// (into the Live Log Space picked, or a new one), Open opens them as they are.
pub fn browse_mac(w: Ws) {
    let Ws { root, .. } = w;
    let follow = w.pk.opt.follow_local.get_untracked();
    let into = crate::files::picker::follow_dest(w).filter(|_| follow);
    let close_picker = move || close_picker(w);
    close_picker();
    root.run(|| spawn(async move {
        let dialog = nsh_core::file_dialog::OpenDialog::files().multiple(true).title(if follow { "Follow log files" } else { "Open log files" }).button_label(if follow { "Follow" } else { "Open" });
        if let Ok(Some(paths)) = nsh_core::element::pick_paths(dialog).await {
            crate::files::picker::browsed(w, paths, follow, into);
        }
    }));
}
