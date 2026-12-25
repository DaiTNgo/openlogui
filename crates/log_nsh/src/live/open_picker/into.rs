//! Where an opened file goes: the Log Space chosen as Into, and Recent.

use crate::kit::*;
use crate::files::paths as picker;
use crate::files::paths::{Recent, Verb};
use crate::spaces::entry::SpaceKind;
use log_core::files::names::{numbered, space_name};
use crate::ws::*;
use nsh_core::prelude::*;
use std::path::PathBuf;
use crate::live::open_picker::is_archive_name;

/// Whether the Log Space `id` can take files of this Mac opened the way the
/// picker says: a Static one for Open, any Live one for Follow (a Live Log
/// Space follows files on several Devices, this Mac's among them).
fn into_ok(w: Ws, id: u64, follow: bool) -> bool {
    let kind = w.spaces.with(|v| v.iter().find(|e| e.id == id).map(|e| e.kind));
    if follow {
        kind == Some(SpaceKind::Live) && crate::live::is_live(w, id)
    } else {
        kind == Some(SpaceKind::Static)
    }
}

/// Where files of this Mac go: the open Log Space picked, if it can take them.
pub fn local_into(w: Ws) -> Option<u64> {
    let follow = w.pk.opt().follow_local().get();
    w.pk.into().get().filter(|id| into_ok(w, *id, follow))
}

/// Where files followed on this Mac go: the open Live Log Space picked, if it
/// can take them (whatever the Open / Follow switch says now).
pub(crate) fn follow_dest(w: Ws) -> Option<u64> {
    w.pk.into().get_untracked().filter(|id| into_ok(w, *id, true))
}

/// Follows `paths` of this Mac, files that are not there yet included (the
/// source waits for them), in the Live Log Space `into` or a new one named
/// after them, and keeps them in Recent. Nothing is checked against the disk:
/// `pk_targets` takes only files that exist, this takes what it is given.
pub(crate) fn follow_paths(w: Ws, paths: Vec<PathBuf>, into: Option<u64>) {
    if paths.is_empty() {
        return;
    }
    let name = into.is_none().then(|| numbered(&space_name(&paths), &crate::spaces::show::names_taken(w)));
    let label = name.clone().unwrap_or_else(|| space_name(&paths));
    crate::live::follow_local(w, paths.clone(), into, name, Vec::new());
    keep_recent(w, Recent { name: label, paths, verb: Verb::Follow, at: picker::now(), ..Default::default() });
}

/// What "Browse this Mac…" does with the files picked in the system's open
/// dialog, by the Open / Follow switch (`follow`, read when it was pressed):
/// Follow follows them (Archives cannot grow, so they are left out) into the
/// Live Log Space picked (`into`) or a new one; Open opens them as they are in
/// a new Static Log Space.
pub(crate) fn browsed(w: Ws, paths: Vec<PathBuf>, follow: bool, into: Option<u64>) {
    if paths.is_empty() {
        return;
    }
    if !follow {
        crate::spaces::open::open_new_space(w, paths, None, Vec::new());
        return;
    }
    let files: Vec<PathBuf> = paths.iter().filter(|p| !is_archive_name(&p.to_string_lossy())).cloned().collect();
    if files.is_empty() {
        let label = if paths.len() == 1 { "Open it" } else { "Open them" };
        // A path may hold any character but NUL.
        let arg = paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\0");
        w.say_with("An archive opens in a Static Log Space only".to_string(), ToastAction::Call { label, arg, run: |w, paths| crate::spaces::open::open_new_space(w, paths.split('\0').map(PathBuf::from).collect(), None, Vec::new()) });
        return;
    }
    follow_paths(w, files, into);
}

/// One open Log Space as the Into choice shows it: the part of `w.spaces`
/// that a Live batch does not change.
#[derive(Clone, PartialEq)]
pub(crate) struct IntoRow {
    pub(crate) id: u64,
    pub(crate) name: String,
    /// Whether the files can go into it, the way the picker opens them.
    pub(crate) ok: bool,
    /// What the menu says: "Static · 3 files", or why it is off.
    pub(crate) hint: String,
}

/// What the Into choice reads of the open Log Spaces, as memos with
/// `PartialEq`: `w.spaces` is written by every Live batch, and these change
/// only when a Log Space comes, goes, is renamed or changes its files.
#[derive(Clone, Copy)]
pub(crate) struct IntoNow {
    pub(crate) id: Memo<Option<u64>>,
    pub(crate) rows: Memo<Vec<IntoRow>>,
}

pub(crate) fn into_now(w: Ws) -> IntoNow {
    let id = computed(move || local_into(w));
    let rows = computed(move || {
        let follow = w.pk.opt().follow_local().get();
        let spaces: Vec<(u64, String, SpaceKind, usize)> = w.spaces.with(|v| v.iter().map(|e| (e.id, e.name.clone(), e.kind, e.names.len())).collect());
        spaces
            .into_iter()
            .map(|(id, name, kind, n)| {
                let live = kind == SpaceKind::Live;
                let files = format!("{}", plural(n, "file"));
                let ok = into_ok(w, id, follow);
                let hint = if ok {
                    if live { format!("Live · {files}") } else { format!("Static · {files}") }
                } else {
                    match (follow, live) {
                        (true, false) => "Static — can't follow".to_string(),
                        (true, true) => "Live — closed, open it first".to_string(),
                        (false, _) => "Live — opens no files as they are".to_string(),
                    }
                };
                IntoRow { id, name, ok, hint }
            })
            .collect()
    });
    IntoNow { id, rows }
}

/// What the picker opens on this Mac: the files ticked or typed (not
/// Archives, when following: what is inside one cannot grow).
pub fn local_targets(w: Ws) -> Vec<PathBuf> {
    let mut t = crate::files::picker::actions::pk_targets(w);
    if w.pk.opt().follow_local().get() {
        t.retain(|p| !is_archive_name(&p.to_string_lossy()));
    }
    t
}

/// What gets a name in Options: the files, then those picked inside Archives
/// (by their own file name).
pub fn local_named(w: Ws) -> Vec<PathBuf> {
    let mut v = local_targets(w);
    if !w.pk.opt().follow_local().get() {
        v.extend(w.pk.opt().entries().get().into_iter().map(|(_, e)| PathBuf::from(e.rsplit('/').next().unwrap_or(&e))));
    }
    v
}

/// The name suggested for a new Log Space: that of the Archive when what is
/// opened is one Archive (or entries ticked from one), else as `space_name`.
pub(crate) fn suggested_base(w: Ws, paths: &[PathBuf]) -> String {
    let local = local_targets(w);
    let entries = w.pk.opt().entries().get();
    let from_one = |a: &PathBuf| entries.iter().all(|(x, _)| x == a);
    match (local.as_slice(), entries.first()) {
        ([], Some((a, _))) if !w.pk.opt().follow_local().get() && from_one(a) => log_core::files::archives::space_name(a),
        ([one], None) if log_core::files::archives::kind(one).is_some() => log_core::files::archives::space_name(one),
        _ => space_name(paths),
    }
}

/// Puts `r` first in Recent.
pub fn keep_recent(w: Ws, r: Recent) {
    crate::files::picker::actions::keep_recent(w, r);
}
