//! Reload of a Remote Copy: a Static Log Space reads again the files it holds as copies of a
//! Device's. The Device reads them (`devices::reread_copies`); the Log Space then reads its files
//! again.

use super::entry::{SourceSpec, SpaceEntry, SpaceKind};
use crate::ws::*;
use std::path::PathBuf;

/// The file a Static Log Space reads the source `s` from, when the app may
/// have it under the Device copies folder: a Remote Copy's, or a plain path.
pub fn copy_path(s: &SourceSpec) -> Option<&PathBuf> {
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
pub fn copies_held(w: Ws, locals: &[PathBuf]) -> (Vec<SpaceEntry>, Vec<bool>) {
    let spaces: Vec<SpaceEntry> = w.spaces.with_untracked(|v| v.iter().filter(|e| e.kind == SpaceKind::Static).cloned().collect());
    let undoable = crate::spaces::cleanup::undoable();
    let held = locals.iter().map(|p| p.is_file() && spaces.iter().chain(&undoable).any(|e| e.sources.iter().any(|s| copy_path(s) == Some(p)))).collect();
    (spaces, held)
}

/// What file `i` of the Static Log Space `id` is a Remote Copy of: its
/// Device, its path there, and the copy it is read from. None: it is not a
/// Remote Copy.
pub fn remote_copy_of(w: Ws, id: u64, i: usize) -> Option<(String, String, PathBuf)> {
    w.spaces.with_untracked(|v| match v.iter().find(|e| e.id == id && e.kind == SpaceKind::Static)?.sources.get(i)? {
        SourceSpec::RemoteCopy { device, path, data_path } => Some((device.clone(), path.clone(), data_path.clone())),
        _ => None,
    })
}

/// Reload: the Remote Copies among the files `files` of the Static Log
/// Space `id` are read again from their Device (`devices::reread_copies`).
/// Then the Log Space reads them again, every file keeping its place and name.
pub fn reload_copies(w: Ws, id: u64, files: Vec<usize>) {
    let copies: Vec<(String, String, PathBuf)> = files.into_iter().filter_map(|i| remote_copy_of(w, id, i)).collect();
    crate::devices::reread_copies(w, copies, move |note| crate::spaces::set_status(w, note), move |what, devices, note, count, failed| reloaded(w, id, what, devices, note, count, failed));
}

/// Every file of a Reload was read again (but `failed`, with why): the Log
/// Space `id` reads its files again, if a tab reads it (else it reads the
/// new copies when it opens), and the note says how it went.
fn reloaded(w: Ws, id: u64, what: &str, devices: &[String], note: &str, count: usize, failed: Vec<(String, String)>) {
    if failed.len() < count && super::show::loaded_space_untracked(w, id).is_some() {
        super::open::load_planned(w, id, false, std::rc::Rc::new(|e: &super::entry::SpaceEntry| Some(e.clone())));
    } else if w.status.with_untracked(|s| s == note) {
        crate::spaces::set_status(w, String::new());
    }
    if failed.is_empty() {
        w.say(format!("Reloaded {what} from {}", devices.join(", ")));
        return;
    }
    let names = failed.iter().map(|f| f.0.as_str()).collect::<Vec<_>>().join(", ");
    let stays = if failed.len() == 1 { "the copy it had stays" } else { "the copies they had stay" };
    w.say(format!("Could not reload {names}: {}; {stays}", failed[0].1));
}
