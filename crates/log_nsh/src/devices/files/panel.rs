//! Device Files: the Files panel and its list keys.

use crate::devices::files::ask_delete;
use crate::devices::files::big_box;
use crate::devices::files::bug_strip;
use crate::devices::files::clash_box;
use crate::devices::files::edit_box;
use crate::devices::files::edit_path;
use crate::devices::files::list_box;
use crate::devices::files::path_row;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::Kind;
use log_core::device;
use nsh_core::keymap::When;
use super::selection;
use super::super::Devs;
use super::super::Rt;
use super::toolbar;

/// What Files shows of one Device: its connection, path, folder, list,
/// ticks, open ⋯ menu, Filter, keys' row and the boxes that ask. The rest
/// of `Rt` is left at its default, so a transfer's progress, or another
/// Device, does not make the toolbar, the list and the selection again:
/// `rt` is one signal for every Device, set on each progress chunk.
pub(super) fn files_of(devs: Devs, name: &str) -> Memo<Rt> {
    let n = name.to_string();
    computed(move || {
        // Read by field: no clone of the whole `Rt` (transfers, steps) per progress chunk. The path
        // counts only as a glob (it decides what a glob picks): typing a folder in the path field,
        // which writes `rt.path` per keystroke, does not make the list again.
        devs.rt_with(&n, |rt| Rt {
            conn: rt.conn,
            path: if device::is_glob(&rt.path) { rt.path.clone() } else { String::new() },
            dir: rt.dir.clone(),
            entries: rt.entries.clone(),
            ticks: rt.ticks.clone(),
            logcat_tick: rt.logcat_tick,
            bug: rt.bug.clone(),
            menu: rt.menu.clone(),
            menu_at: rt.menu_at,
            dir_menu: rt.dir_menu,
            edit: rt.edit.clone(),
            follow_cwd: rt.follow_cwd,
            filter: rt.filter.clone(),
            cursor: rt.cursor.clone(),
            ..Rt::default()
        })
    })
}

/// Whether the Device `name` is reached over SSH (Edit…, Open in Shell).
pub(super) fn is_ssh(devs: Devs, name: &str) -> bool {
    devs.get(name).is_some_and(|d| d.kind == Kind::Ssh)
}

/// Whether the Device `name` is an ADB one: the Logcat row, Install APK…,
/// and no Rename, New file or "Files follows the Shell's folder".
pub(super) fn is_adb(devs: Devs, name: &str) -> bool {
    devs.get(name).is_some_and(|d| d.kind == Kind::Adb)
}

/// The keys of the list (`crate::devices::list_key`), bound only while the list was
/// the last thing pressed: a key typed in the Shell or a field is theirs.
pub(super) fn list_keys(w: Ws, name: &str) {
    let apple = apple_keys();
    let mut keys: Vec<String> = [
        "up", "down", "shift+up", "shift+down", "home", "end", "pageup", "pagedown", "mod+space", "enter", "mod+down", "mod+up", "alt+up", "delete", "mod+backspace", "f2", "mod+a", "escape", "mod+c",
        "mod+f", "f5", "mod+l",
    ]
    .iter()
    .map(|k| k.to_string())
    .collect();
    // Backspace goes up off the Mac only; Back and Forward, Refresh as each platform does.
    // On the Mac ⌘Space is often Spotlight's: ⌥Space adds or takes a row too.
    if apple {
        keys.extend(["mod+[", "mod+]", "mod+r", "alt+space"].map(String::from));
    } else {
        keys.extend(["backspace", "alt+left", "alt+right"].map(String::from));
    }
    // Type-ahead: a letter, a digit, a dot or a dash goes to a name.
    keys.extend(('a'..='z').chain('0'..='9').chain(['.', '-']).map(|c| c.to_string()));
    for key in keys {
        let n = name.to_string();
        let opts = KeyOptions { when: When::NotEditing, repeat: matches!(key.as_str(), "up" | "down" | "shift+up" | "shift+down" | "pageup" | "pagedown"), ..KeyOptions::default() };
        let k = key.clone();
        on_key_with(&key, opts, move |_| {
            if k == "mod+l" {
                edit_path(&n);
            } else {
                crate::devices::list_key(w, &n, &k);
            }
        });
    }
}

pub(super) fn files_panel(w: Ws, name: String) -> View {
    let files = files_of(w.dev, &name);
    let devs = w.dev;
    let (n, nk) = (name.clone(), name.clone());
    view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        .test_id("dev-files-panel")
        .child(when(move || devs.list_on.get().as_deref() == Some(nk.as_str()), move || {
            list_keys(w, &n);
            view()
        }))
        .child(toolbar(w, &name, files))
        .child(bug_strip(w, &name, files))
        .child(path_row(w, &name))
        .child(list_box(w, &name, files))
        .child(selection(w, &name, files))
        .child(ask_delete(w, &name))
        .child(clash_box(w, &name))
        .child(edit_box(w, &name))
        .child(big_box(w, &name))
}
