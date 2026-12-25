//! Device Files changes for agents: Delete, Rename, New folder, New file.
//! The user confirms these in the app (a Delete asks; a Rename or a New is a
//! field they type in); an agent says `confirm: true`, and is refused
//! without it. Each says on the status bar which agent did it (as Clear
//! does) and answers when the Device has. Rename and the New ones go
//! straight to the Device; Delete is the Files panel's own
//! (`xfer::delete`: a folder with all it holds, progress in the tab).

use crate::ws::Ws;
use log_core::device::{Device, Kind};
use log_core::unpack::{Platform, local_file_name};
use super::cmds::{allowed, connected, device_of};
use super::*;
use crate::command::ctx::Ctx;
use serde_json::{Value, json};

/// Why a change without `confirm: true` is refused.
pub(crate) const NEEDS_CONFIRM: &str = "this changes the Device's files for good: pass `confirm: true` once the user wants it";

/// The Device `cx` names, checked for a change of its files: `confirm`, the
/// agent's gate, a type with files, connected.
fn target(cx: &Ctx, what: &str) -> Result<Device, String> {
    if cx.flag("confirm") != Some(true) {
        return Err(format!("{what}: {NEEDS_CONFIRM}"));
    }
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.has_files() {
        return Err(format!("{} connects with {}: it has no files", d.name, d.kind.label()));
    }
    connected(cx, &d)?;
    Ok(d)
}

/// `path` as the folder it is in and its name: `Err` unless it is a full path with a name.
pub(crate) fn split(path: &str) -> Result<(String, String), String> {
    let p = path.trim().trim_end_matches('/');
    let (dir, name) = p.rsplit_once('/').ok_or_else(|| format!("\"{path}\" is not a full path"))?;
    if name.is_empty() {
        return Err(format!("\"{path}\" has no name"));
    }
    Ok((format!("{dir}/"), name.to_string()))
}

/// Whether `text` is a name for a file or folder (not empty, no `/`, not `.` or `..`).
pub(crate) fn is_name(text: &str) -> bool {
    !text.is_empty() && !text.contains('/') && text != "." && text != ".."
}

/// The full path `path` names, required.
fn path_arg(cx: &Ctx) -> Result<String, String> {
    cx.text("path").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).ok_or_else(|| "missing `path`".to_string())
}

enum Op {
    Rename(String, String),
    Folder(String),
    File(String),
}

/// Runs `op` on `d` off the UI thread; `done` is called back on it. The
/// folder the Device tab shows is listed again when it was the one changed.
fn run(w: Ws, d: &Device, parent: String, op: Op, done: impl FnOnce(Result<(), String>) + 'static) {
    let d = d.clone();
    w.root.run(|| {
        spawn(async move {
            let name = d.name.clone();
            let r = blocking(move || {
                let on = log_core::device::remote();
                let r = on.need_files(&d)?;
                match &op {
                    Op::Rename(from, to) => r.rename(&d, from, to),
                    Op::Folder(p) => r.mkdir(&d, p),
                    Op::File(p) => r.create_file(&d, p),
                }
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()));
            if r.is_ok() && w.dev.rt_with(&name, |rt| rt.dir == parent) {
                refresh(w, &name);
            }
            done(r);
        })
    });
}

fn answer(slot: crate::command::ctx::Later, body: Value) -> impl FnOnce(Result<(), String>) + 'static {
    move |r| {
        slot.try_set(Some(r.map(|()| body)));
    }
}

pub(super) fn rename(cx: &Ctx) -> Result<Value, String> {
    let d = target(cx, "devices.rename")?;
    if d.kind == Kind::Adb {
        return Err(format!("{} cannot rename files over adb", d.name));
    }
    let from = path_arg(cx)?;
    let (dir, old) = split(&from)?;
    let new = cx.text("new_name").map(str::trim).unwrap_or_default().to_string();
    if !is_name(&new) {
        return Err(format!("\"{new}\" is not a name (no /, not empty)"));
    }
    if new == old {
        return Err("it already has that name".into());
    }
    let to = format!("{dir}{new}");
    cx.shared_note(format!("Renaming {old} to {new} on {}", d.name));
    let slot = cx.later();
    let body = json!({ "device": d.name, "from": from.trim_end_matches('/'), "to": to });
    run(cx.w, &d, dir, Op::Rename(from.trim_end_matches('/').to_string(), to), answer(slot, body));
    Ok(Value::Null)
}

fn make(cx: &Ctx, folder: bool) -> Result<Value, String> {
    let d = target(cx, if folder { "devices.mkdir" } else { "devices.new_file" })?;
    let path = path_arg(cx)?;
    let (dir, name) = split(&path)?;
    if !is_name(&name) {
        return Err(format!("\"{name}\" is not a name"));
    }
    let full = format!("{dir}{name}");
    cx.shared_note(format!("Making {} {name} on {}", if folder { "folder" } else { "file" }, d.name));
    let slot = cx.later();
    let body = json!({ "device": d.name, "path": full, "kind": if folder { "folder" } else { "file" } });
    run(cx.w, &d, dir, if folder { Op::Folder(full) } else { Op::File(full) }, answer(slot, body));
    Ok(Value::Null)
}

pub(super) fn mkdir(cx: &Ctx) -> Result<Value, String> {
    make(cx, true)
}

pub(super) fn new_file(cx: &Ctx) -> Result<Value, String> {
    make(cx, false)
}

/// Delete files and folders: each path is looked up in its folder (a folder is
/// deleted with all it holds), then the Files panel's Delete runs. The answer
/// comes when they are found and the delete has started; its end is said on the
/// Device's status bar, and the tab's `get_state` shows it running.
pub(super) fn delete_files(cx: &Ctx) -> Result<Value, String> {
    let d = target(cx, "devices.delete_files")?;
    let paths: Vec<String> = cx.arg("paths").and_then(Value::as_array).map(|a| a.iter().filter_map(|f| f.as_str().map(|s| s.trim().to_string())).filter(|f| !f.is_empty()).collect()).unwrap_or_default();
    if paths.is_empty() {
        return Err("missing `paths`".into());
    }
    let mut wanted: Vec<(String, String)> = Vec::new();
    for p in &paths {
        let (dir, name) = split(p)?;
        wanted.push((dir, name));
    }
    cx.shared_note(format!("Deleting {} on {}", crate::kit::plural(paths.len(), "item"), d.name));
    let slot = cx.later();
    let w = cx.w;
    // One listing per folder, then one Delete of everything found.
    let mut dirs: Vec<String> = wanted.iter().map(|(d, _)| d.clone()).collect();
    dirs.sort();
    dirs.dedup();
    let found: std::rc::Rc<std::cell::RefCell<Vec<(String, bool)>>> = Default::default();
    let missing: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
    let left = std::rc::Rc::new(std::cell::Cell::new(dirs.len()));
    let (n, total) = (d.name.clone(), paths.len());
    for dir in dirs {
        let (found, missing, left, n) = (found.clone(), missing.clone(), left.clone(), n.clone());
        let mine: Vec<String> = wanted.iter().filter(|(d, _)| *d == dir).map(|(_, name)| name.clone()).collect();
        list_dir(w, &d, &dir.clone(), move |r| {
            match r {
                Ok(entries) => {
                    for name in mine {
                        match entries.iter().find(|e| e.name == name) {
                            Some(e) => found.borrow_mut().push((format!("{dir}{name}"), e.is_dir)),
                            None => missing.borrow_mut().push(format!("{dir}{name}")),
                        }
                    }
                }
                Err(e) => missing.borrow_mut().extend(mine.into_iter().map(|name| format!("{dir}{name}: {e}"))),
            }
            left.set(left.get() - 1);
            if left.get() > 0 {
                return;
            }
            // Nothing is deleted unless every path was found.
            let missing = missing.take();
            if !missing.is_empty() {
                slot.try_set(Some(Err(format!("nothing deleted; not found: {}", missing.join(", ")))));
                return;
            }
            let items = found.take();
            let deleting: Vec<String> = items.iter().map(|(p, _)| p.clone()).collect();
            xfer::delete(w, &n, items);
            slot.try_set(Some(Ok(json!({ "device": n, "deleting": deleting, "count": total }))));
        });
    }
    Ok(Value::Null)
}

/// Download to…: `paths` (a folder ends in `/`) of the Device go into the folder `to` of this
/// computer, which is made when it is not there. A file whose name is already there is refused
/// (the app would ask the user); a folder there is merged, as the app does.
pub(super) fn download(cx: &Ctx) -> Result<Value, String> {
    let d = files_device(cx)?;
    let paths = paths_arg(cx, "paths")?;
    let to = crate::files::paths::expand(cx.text("to").map(str::trim).filter(|t| !t.is_empty()).ok_or("missing `to`")?);
    if to.exists() && !to.is_dir() {
        return Err(format!("{} is not a folder", to.display()));
    }
    let taken: Vec<String> = paths.iter().filter(|p| !p.ends_with('/')).filter(|p| to.join(local_file_name(&base(p), Platform::current())).exists()).map(|p| base(p)).collect();
    if !taken.is_empty() {
        return Err(format!("already in {}: {} (use another `to`, or remove them first)", to.display(), taken.join(", ")));
    }
    std::fs::create_dir_all(&to).map_err(|e| format!("cannot make {}: {e}", to.display()))?;
    xfer::download(cx.w, &d.name, paths.clone(), Some(to.clone()));
    Ok(json!({ "device": d.name, "downloading": paths, "to": crate::files::paths::tilde(&to) }))
}

/// Upload a folder: the folder `from` of this computer is copied whole into the folder `to` of
/// the Device (left out: the folder Files shows), as one Transfer; a folder already there is merged.
pub(super) fn upload_folder(cx: &Ctx) -> Result<Value, String> {
    let d = files_device(cx)?;
    let from = crate::files::paths::expand(cx.text("from").map(str::trim).filter(|t| !t.is_empty()).ok_or("missing `from`")?);
    if !from.is_dir() {
        return Err(format!("{} is not a folder on this computer", from.display()));
    }
    let to = dir_or_shown(cx, &d, "to");
    upload_to(cx.w, &d.name, vec![from.clone()], to.clone());
    Ok(json!({ "device": d.name, "uploading": crate::files::paths::tilde(&from), "to": to }))
}

/// Refresh: the folder `path` (left out: the one Files shows) is listed again in the Device tab.
pub(super) fn refresh_files(cx: &Ctx) -> Result<Value, String> {
    let d = files_device(cx)?;
    match text_arg(cx, "path") {
        Some(p) => list(cx.w, &d.name, &p),
        None => refresh(cx.w, &d.name),
    }
    Ok(json!({ "device": d.name, "path": cx.w.dev.rt_of(&d.name).path }))
}

/// Follow logs in this folder: `<folder>/*.log` is followed as a Live Glob, as Files' "Follow logs in
/// it" does (a folder with no .log yet is waited on). The folder: `path`, else the one Files shows.
pub(super) fn follow_logs(cx: &Ctx) -> Result<Value, String> {
    let d = files_device(cx)?;
    let dir = dir_or_shown(cx, &d, "path");
    follow_logs_in(cx.w, &d.name, &dir, crate::devices::FollowIn::New);
    Ok(json!({ "device": d.name, "following": format!("{dir}*.log") }))
}

fn text_arg(cx: &Ctx, name: &str) -> Option<String> {
    cx.text(name).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// `name` as a folder of the Device ending in `/`: given, else the one Files shows, else its home.
fn dir_or_shown(cx: &Ctx, d: &Device, name: &str) -> String {
    let shown = cx.w.dev.rt_of(&d.name).dir;
    let dir = text_arg(cx, name).unwrap_or(shown);
    let home = d.home();
    log_core::device::dir_of(if dir.is_empty() { &home } else { &dir })
}

fn paths_arg(cx: &Ctx, name: &str) -> Result<Vec<String>, String> {
    let v: Vec<String> = cx.arg(name).and_then(Value::as_array).map(|a| a.iter().filter_map(|f| f.as_str().map(|s| s.trim().to_string())).filter(|f| !f.is_empty()).collect()).unwrap_or_default();
    if v.is_empty() { Err(format!("missing `{name}`")) } else { Ok(v) }
}

/// The connected Device with files `cx` names (no `confirm`: these do not change its files).
fn files_device(cx: &Ctx) -> Result<Device, String> {
    let d = device_of(cx)?;
    allowed(cx, &d)?;
    if !d.kind.has_files() {
        return Err(format!("{} connects with {}: it has no files", d.name, d.kind.label()));
    }
    connected(cx, &d)?;
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_splits_into_its_folder_and_name() {
        assert_eq!(split("/var/log/app.log"), Ok(("/var/log/".into(), "app.log".into())));
        assert_eq!(split("/var/log/old/"), Ok(("/var/log/".into(), "old".into())));
        assert_eq!(split("/x"), Ok(("/".into(), "x".into())));
        assert!(split("app.log").is_err());
        assert!(split("/").is_err());
    }

    #[test]
    fn a_name_has_no_slash_and_is_not_dots() {
        assert!(is_name("a.log"));
        for bad in ["", "a/b", ".", ".."] {
            assert!(!is_name(bad), "{bad}");
        }
    }
}
