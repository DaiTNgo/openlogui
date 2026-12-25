//! Devices: Delete, Rename, New, and going Home.

use crate::devices::Edit;
use crate::devices::EditKind;
use crate::devices::base;
use crate::devices::edit_text;
use crate::devices::focus_term;
use crate::devices::refresh;
use crate::devices::set_edit_text;
use crate::devices::set_list_focus;
use crate::devices::shell_input;
use crate::devices::side;
use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device::Kind;
use log_core::device::ShellIn;
use log_core::device;
use super::files_view;
use super::nav::list;
use super::state::View;
use super::xfer;

/// Deletes files and folders (a folder with all it holds).
pub fn delete(w: Ws, name: &str, files: Vec<(String, bool)>) {
    xfer::delete(w, name, files);
}

/// Rename… (F2) on the row `key` (a folder's ends in `/`): its name becomes a field.
pub fn start_rename(w: Ws, name: &str, key: &str) {
    // `adb` has no rename (a Non-Goal of adb-files): say so rather than offer a name that is refused.
    if w.dev.get(name).is_some_and(|d| d.kind == Kind::Adb) {
        w.say(format!("{name} cannot rename files over adb"));
        return;
    }
    let path = key.trim_end_matches('/').to_string();
    set_edit_text(name, &base(&path));
    side(name, |s| s.edit_failed = None);
    w.dev.update(name, |rt| {
        rt.menu = None;
        rt.dir_menu = None;
        rt.edit = Some(Edit { kind: EditKind::Rename(path), error: None, busy: false });
    });
}

/// New folder or New file: a row at the top of the list with a name to type.
pub fn start_new(w: Ws, name: &str, folder: bool) {
    set_edit_text(name, if folder { "New folder" } else { "untitled.txt" });
    side(name, |s| s.edit_failed = None);
    w.dev.update(name, |rt| {
        rt.menu = None;
        rt.dir_menu = None;
        rt.edit = Some(Edit { kind: if folder { EditKind::NewFolder } else { EditKind::NewFile }, error: None, busy: false });
    });
}

/// Esc: the row is as it was (a new one goes).
pub fn edit_cancel(w: Ws, name: &str) {
    w.dev.update(name, |rt| rt.edit = None);
}

/// The field lost the focus (a click elsewhere): a Rename is saved, a New
/// one cancelled. The name just refused is not tried again.
pub fn edit_blur(w: Ws, name: &str) {
    let Some(ed) = w.dev.rt_with(name, |rt| rt.edit.clone()) else { return };
    if ed.busy {
        return;
    }
    let text = edit_text(name);
    if side(name, |s| s.edit_failed.as_deref() == Some(text.trim())) {
        return;
    }
    match ed.kind {
        EditKind::Rename(_) => edit_commit(w, name, &text),
        _ => edit_cancel(w, name),
    }
}

/// Enter in the name field: renames, or makes the folder or the empty
/// file. A name refused (taken, not a name) is said under the field, which
/// stays; once done, the row it made or renamed is selected.
pub fn edit_commit(w: Ws, name: &str, typed: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let Some(ed) = w.dev.rt_with(name, |rt| rt.edit.clone()) else { return };
    if ed.busy {
        return;
    }
    let text = typed.trim().to_string();
    let (dir, taken) = w.dev.rt_with(name, |rt| {
        let taken = match &rt.entries {
            Some(Ok(v)) => v.iter().any(|e| e.name == text),
            _ => false,
        };
        (rt.dir.clone(), taken)
    });
    // Refused: the field stays; Esc reaches it (or the list, should the field lose the focus).
    let refuse = |why: String| {
        set_list_focus(w.dev, name, true);
        side(name, |s| s.edit_failed = Some(text.clone()));
        w.dev.update(name, |rt| {
            if let Some(e) = rt.edit.as_mut() {
                e.error = Some(why.clone());
            }
        });
    };
    if let EditKind::Rename(from) = &ed.kind {
        if text == base(from) {
            edit_cancel(w, name);
            return;
        }
    }
    if text.is_empty() {
        refuse("Type a name".to_string());
        return;
    }
    if text.contains('/') || text == "." || text == ".." {
        refuse(format!("“{text}” is not a name"));
        return;
    }
    if taken {
        refuse(format!("{text} already exists"));
        return;
    }
    w.dev.update(name, |rt| {
        if let Some(e) = rt.edit.as_mut() {
            e.busy = true;
            e.error = None;
        }
    });
    let target = format!("{dir}{text}");
    let n = name.to_string();
    let kind = ed.kind.clone();
    w.root.run(|| {
        spawn(async move {
            let (k2, t2) = (kind.clone(), target.clone());
            let r = blocking(move || {
                let on = device::remote();
                let r = on.need_files(&d)?;
                match &k2 {
                    EditKind::Rename(from) => r.rename(&d, from, &t2),
                    EditKind::NewFolder => r.mkdir(&d, &t2),
                    EditKind::NewFile => r.create_file(&d, &t2),
                }
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            match r {
                Ok(()) => {
                    let key = if matches!(kind, EditKind::NewFolder) || matches!(&kind, EditKind::Rename(f) if w.dev.rt_with(&n, |rt| matches!(&rt.entries, Some(Ok(v)) if v.iter().any(|e| e.is_dir && e.name == base(f))))) {
                        format!("{target}/")
                    } else {
                        target.clone()
                    };
                    w.dev.update(&n, |rt| {
                        rt.edit = None;
                        rt.ticks = vec![key.clone()];
                        rt.cursor = Some(key.clone());
                        rt.anchor = Some(key.clone());
                    });
                    if let EditKind::Rename(from) = &kind {
                        w.say(format!("Renamed {} to {text} on {n}", base(from)));
                    }
                    refresh(w, &n);
                }
                Err(e) => {
                    set_list_focus(w.dev, &n, true);
                    side(&n, |s| s.edit_failed = Some(text.clone()));
                    w.dev.update(&n, |rt| {
                        if let Some(ed) = rt.edit.as_mut() {
                            ed.busy = false;
                            ed.error = Some(e.clone());
                        }
                    });
                }
            }
        })
    });
}

/// Home: lists the signed-in user's home folder (the Default Logs folder
/// when the Device does not say where home is).
pub fn go_home(w: Ws, name: &str) {
    let Some(d) = w.dev.get(name) else { return };
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let d2 = d.clone();
            // An ADB Device's home is where Files starts: `/sdcard/` (the phone has no home folder to ask for).
            let home = if d.kind == Kind::Adb { d.home() } else { blocking(move || device::remote().need_files(&d2)?.home_dir(&d2)).await.ok().and_then(Result::ok).unwrap_or_else(|| d.home()) };
            list(w, &n, &home);
        })
    });
}

/// Open in Shell: types `cd '<dir>'` and Enter into the Device's Shell, then focuses it.
pub fn cd_shell(w: Ws, name: &str, dir: &str) {
    w.dev.update(name, |rt| {
        rt.view = View::Shell;
        rt.menu = None;
    });
    shell_input(name, ShellIn::Data(files_view::cd_line(dir).into_bytes()));
    focus_term(name);
}
