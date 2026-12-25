//! The Terminal Commands read from the files: the built-ins, the project's, the user's and the Sets' (`Cmds::loaded`), read again when a file or the shown Log Space's project changed.

use super::model::{TermCmd, builtins, load, project_file, set_files, stamp, user_file};
use crate::spaces::SharedSpace;
use crate::ws::Ws;
use nsh_core::prelude::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the `commands.toml` files are looked at again.
const RELOAD: Duration = Duration::from_secs(2);

/// Reads the `commands.toml` files now, whenever the shown space changes, and every few seconds.
pub fn watch(w: Ws) {
    reload(w);
    // Only when another space (or another first file) shows: a Live Log
    // Space's new build, every tick, is the same space, so its files are not
    // looked at again on the UI thread then.
    let shown = std::cell::RefCell::new(None::<Option<(u64, Option<PathBuf>)>>);
    effect(move || {
        let now = w.file.with(|f| f.as_ref().map(|f| (f.id, f.space.files.first().map(|x| x.path.clone()))));
        if shown.borrow().as_ref() == Some(&now) {
            return;
        }
        *shown.borrow_mut() = Some(now);
        untracked(|| reload(w));
    });
    // An ADB Device saved: the Android commands are written, once (the mark says it was done).
    let adb_seen = std::cell::Cell::new(false);
    effect(move || {
        let any = w.dev.list().with(|l| l.iter().any(|d| d.kind == log_core::device::Kind::Adb));
        if any && !adb_seen.replace(true) {
            untracked(|| {
                super::android::device_saved(log_core::device::Kind::Adb);
                reload(w);
            });
        }
    });
    fn tick(w: Ws) {
        set_timeout(RELOAD, move || {
            reload(w);
            tick(w);
        });
    }
    tick(w);
}

/// Every command: the built-ins, then the project's and the user's.
pub fn all(w: Ws) -> Vec<TermCmd> {
    let mut v = builtins();
    v.extend(w.cmds.loaded.with(|l| l.cmds.clone()));
    v
}

/// The project's `commands.toml` for the shown Log Space: the one of its first
/// file's folder. A Live Log Space's files are on its Device, so it takes the
/// project of the first Log Space open from this Mac, else of the folder the
/// app was started in. With it, this Project's folder: where `.logviewer/`
/// is, else the folder looked from.
fn project_of(w: Ws) -> (Option<PathBuf>, Option<PathBuf>) {
    fn local_dir(s: &SharedSpace) -> Option<PathBuf> {
        let d = s.space.files.first()?.path.parent()?.to_path_buf();
        (d.is_absolute() && d.is_dir()).then_some(d)
    }
    let shown = w.file.with(|f| f.as_ref().map(|f| (f.id, local_dir(f))));
    let dir = match &shown {
        Some((_, Some(d))) => Some(d.clone()),
        _ => crate::spaces::show::loaded(w).iter().filter(|s| shown.as_ref().map(|x| x.0) != Some(s.id)).find_map(local_dir).or_else(|| std::env::current_dir().ok()),
    };
    let Some(dir) = dir else { return (None, None) };
    let file = project_file(&dir);
    let root = file.as_ref().and_then(|f| f.parent()?.parent().map(Path::to_path_buf)).unwrap_or(dir);
    (Some(root), file)
}

/// This Project's name: its folder's.
pub fn project_name(w: Ws) -> String {
    w.cmds.loaded.with(|l| l.root.as_ref().and_then(|r| r.file_name()).map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "this Project".to_string())
}

/// Reads the files again when they changed (or the shown space's project did).
pub fn reload(w: Ws) {
    refresh(w, false);
}

/// Reads the files again now (before the app changes one, and after). What is
/// typed and not written yet is written first.
pub fn reload_now(w: Ws) {
    // It reads them again itself once it wrote.
    if !super::actions::write_waiting(w) {
        refresh(w, true);
    }
}

/// Reads the files (`force`: even when none changed) and writes `loaded` only
/// when what was read differs, so a read that finds the same does not wake
/// every reader (the Terminal binds the shortcuts again when a name or a key moved:
/// a keystroke in a Script changes neither). The open tabs follow what differs.
pub(super) fn refresh(w: Ws, force: bool) {
    let (root, project) = project_of(w);
    if !force {
        let user = user_file();
        let mut stamps = vec![project.as_deref().and_then(stamp), stamp(&user)];
        stamps.extend(set_files().iter().map(|f| stamp(f)));
        let fresh = w.cmds.loaded.with(|l| l.project == project && l.root == root && l.user == user && l.stamp == stamps);
        if fresh && w.cmds.loaded.with(|l| !l.stamp.is_empty()) {
            return;
        }
    }
    let now = load(root, project);
    let same = w.cmds.loaded.with_untracked(|old| *old == now);
    if same {
        return;
    }
    w.cmds.loaded.set(now);
    super::actions::follow_files(w);
}
