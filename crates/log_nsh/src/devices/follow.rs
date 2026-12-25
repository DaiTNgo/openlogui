//! Devices: Follow and Open a copy of files, Logcat, Install.

use crate::devices::COPYING;
use crate::devices::FollowIn;
use crate::devices::Request;
use crate::devices::ask;
use crate::devices::base;
use crate::devices::edit_blur;
use crate::devices::open_settings;
use crate::devices::set_list_focus;
use crate::devices::side;
use crate::devices::transfer;
use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device;
use std::cell::RefCell;
use std::path::PathBuf;
use super::adb_app;
use super::settings;
use super::xfer;

use crate::files::paths::{copies_root, now_ms};
use log_core::remote::copy_place::copy_place;
use log_core::unpack::Platform;

/// Follow (`follow`: where to, see [`FollowIn`]): the files are followed live (`live`).
/// Open a copy (None): they are copied to this computer, then open as one Static
/// Log Space. Files whose Remote Copies a Static Log Space reads already
/// are not read from the Device again: the app goes to the Log Space of
/// exactly these files and says so; when only some are held, or no one Log
/// Space has exactly these, the others are read and all open as a new one.
pub fn open_files(w: Ws, name: &str, files: Vec<String>, follow: Option<FollowIn>) {
    if files.is_empty() {
        return;
    }
    // Follow: the files are read live, in a new Live Log Space or the Device's open one.
    if let Some(choice) = follow {
        clear_ticks(w, name);
        ask(w, Request::Follow { device: name.to_string(), what: files.into_iter().map(device::Follow::File).collect(), into: choice });
        return;
    }
    ask(w, Request::OpenCopy { device: name.to_string(), files });
}

/// The ticks of the Device's Files cleared: what they were ticked for is under way.
pub fn clear_ticks(w: Ws, name: &str) {
    w.dev.update(name, |rt| rt.ticks.clear());
}

/// Where Open a copy keeps the copies of `files` of the Device `name` (each file under its own
/// folder path, so two `app.log` of two folders stay apart; always the same place for the same
/// file, see [`copy_place`]), and the names of the files.
pub fn copy_targets(name: &str, files: &[String]) -> (Vec<PathBuf>, Vec<String>) {
    let root = copies_root();
    (files.iter().map(|f| copy_place(&root, name, f, Platform::current())).collect(), files.iter().map(|f| base(f)).collect())
}

/// Whether an Open a copy that has not opened its Log Space yet reads one of `locals` now: said,
/// as files are not read twice at once.
pub fn still_copying(w: Ws, name: &str, locals: &[PathBuf], names: &[String]) -> bool {
    if COPYING.with(|c| locals.iter().any(|p| c.borrow().contains(p))) {
        w.say(format!("Still copying {} of {name}", names.join(", ")));
        return true;
    }
    false
}

/// Reads the files of `files` that are not `held` (their copy is there already) from the Device
/// `name` into `locals`, then calls `open` with the copies, in the order picked, that could be
/// had; the ticks are cleared first.
pub fn copy_missing(w: Ws, name: &str, files: Vec<String>, locals: Vec<PathBuf>, held: Vec<bool>, open: impl Fn(Vec<PathBuf>) + 'static) {
    // Every file's copy, in the order picked: there already, or once read (None: it could not be).
    let got: std::rc::Rc<RefCell<Vec<Option<PathBuf>>>> = std::rc::Rc::new(RefCell::new(locals.iter().zip(&held).map(|(p, h)| h.then(|| p.clone())).collect()));
    let left = std::rc::Rc::new(std::cell::Cell::new(held.iter().filter(|h| !**h).count()));
    let n = name.to_string();
    let open: std::rc::Rc<dyn Fn()> = std::rc::Rc::new({
        let got = got.clone();
        move || {
            let paths: Vec<PathBuf> = got.borrow().iter().flatten().cloned().collect();
            clear_ticks(w, &n);
            open(paths);
        }
    });
    if left.get() == 0 {
        open();
        return;
    }
    for (i, (f, local)) in files.into_iter().zip(locals).enumerate() {
        if held[i] {
            continue;
        }
        COPYING.with(|c| c.borrow_mut().push(local.clone()));
        let (got, left, open, target) = (got.clone(), left.clone(), open.clone(), local.clone());
        transfer(w, name, false, local, f, move |r| {
            COPYING.with(|c| c.borrow_mut().retain(|p| p != &target));
            got.borrow_mut()[i] = r.ok();
            left.set(left.get() - 1);
            if left.get() == 0 {
                open();
            }
        });
    }
}

/// Copies the `files` of the Device `name` to this computer (each under its
/// own folder path, as [`open_files`] does; one a Static Log Space reads
/// already is not read again) and calls `then` with the copies' paths, in
/// the order of `files`, or with why one could not be copied. Nothing opens:
/// the caller does (an Agent Tab's `open_tab` with a `device`). `held[i]`: the
/// copy `i` is read by a Log Space already (`spaces::remote_copies::copies_held`).
pub fn copy_then(w: Ws, name: &str, files: Vec<String>, held: Vec<bool>, then: impl FnOnce(Result<Vec<PathBuf>, String>) + 'static) {
    if files.is_empty() {
        return then(Err("no files to copy".into()));
    }
    let (locals, _) = copy_targets(name, &files);
    if COPYING.with(|c| locals.iter().any(|p| c.borrow().contains(p))) {
        return then(Err(format!("Still copying files of {name}: try again in a moment")));
    }
    let left = std::rc::Rc::new(std::cell::Cell::new(held.iter().filter(|h| !**h).count()));
    let failed: std::rc::Rc<RefCell<Option<String>>> = std::rc::Rc::new(RefCell::new(None));
    let boxed: Box<dyn FnOnce(Result<Vec<PathBuf>, String>)> = Box::new(then);
    let done = std::rc::Rc::new(RefCell::new(Some(boxed)));
    let finish = {
        let (locals, failed, done) = (locals.clone(), failed.clone(), done.clone());
        move || {
            if let Some(then) = done.borrow_mut().take() {
                then(match failed.borrow_mut().take() {
                    Some(e) => Err(e),
                    None => Ok(locals.clone()),
                });
            }
        }
    };
    if left.get() == 0 {
        return finish();
    }
    let finish = std::rc::Rc::new(finish);
    for (i, (f, local)) in files.into_iter().zip(locals).enumerate() {
        if held[i] {
            continue;
        }
        COPYING.with(|c| c.borrow_mut().push(local.clone()));
        let (left, failed, finish, target) = (left.clone(), failed.clone(), finish.clone(), local.clone());
        transfer(w, name, false, local, f.clone(), move |r| {
            COPYING.with(|c| c.borrow_mut().retain(|p| p != &target));
            if let Err(e) = r {
                failed.borrow_mut().get_or_insert(format!("Could not copy {f} of the Device: {e}"));
            }
            left.set(left.get() - 1);
            if left.get() == 0 {
                finish();
            }
        });
    }
}

/// The Logcat row of an ADB Device's Files has no path: this is the key its
/// ⋯ menu is open under (`Rt::menu`), a name no full path can be.
pub const LOGCAT_KEY: &str = "logcat";

/// The Logcat the Logcat row of `name`'s Files follows: the Device's buffers
/// and the apps typed in the row's App field.
pub fn logcat_spec(w: Ws, name: &str) -> Option<device::LogcatSpec> {
    let d = w.dev.get(name)?;
    let app = w.dev.rt_with(name, |rt| rt.adb.app.clone());
    Some(adb_app::logcat_of(&d, &app))
}

/// A press on the Logcat row, as a file manager's on a file: a click selects
/// only it; Cmd-click (Ctrl-click off the Mac) adds it to the selection or takes it out.
pub fn logcat_pressed(w: Ws, name: &str, e: &nsh_core::PressEvent) {
    set_list_focus(w.dev, name, true);
    side(name, |s| s.row_press_ms = now_ms());
    if w.dev.rt_with(name, |rt| rt.edit.is_some()) {
        edit_blur(w, name);
    }
    let mods = e.modifiers;
    let add = if cfg!(target_os = "macos") { mods.cmd } else { mods.ctrl || mods.cmd };
    w.dev.update(name, |rt| {
        rt.menu = None;
        rt.dir_menu = None;
        if add {
            rt.logcat_tick = !rt.logcat_tick;
        } else {
            rt.ticks.clear();
            rt.anchor = None;
            rt.cursor = None;
            rt.logcat_tick = true;
        }
    });
}

/// A right click on the Logcat row (`at`), or its ⋯ (None): its menu. The row is
/// selected alone first, unless it is in the selection already.
pub fn logcat_context(w: Ws, name: &str, at: Option<Point<Points>>) {
    set_list_focus(w.dev, name, true);
    side(name, |s| s.row_press_ms = now_ms());
    w.dev.update(name, |rt| {
        if !rt.logcat_tick {
            rt.ticks.clear();
            rt.logcat_tick = true;
        }
        rt.menu = Some(LOGCAT_KEY.to_string());
        rt.menu_at = at;
        rt.dir_menu = None;
    });
}

/// Follow of an ADB Device's Files: the Logcat (when its row is ticked) and
/// the files, in one Live Log Space, the Logcat first.
pub fn follow_sources(w: Ws, name: &str, files: Vec<String>, logcat: bool, choice: FollowIn) {
    let mut what = Vec::new();
    if logcat {
        match logcat_spec(w, name) {
            Some(spec) => what.push(device::Follow::Logcat(spec)),
            None => return,
        }
    }
    what.extend(files.into_iter().map(device::Follow::File));
    if what.is_empty() {
        return;
    }
    w.dev.update(name, |rt| {
        rt.ticks.clear();
        rt.logcat_tick = false;
    });
    ask(w, Request::Follow { device: name.to_string(), what, into: choice });
}

/// Install APK…: the `.apk` files picked on this computer, each its own Transfer "Install <name>".
pub fn install(w: Ws, name: &str, paths: Vec<PathBuf>) {
    xfer::install(w, name, paths);
}

/// Open last boot's log of the Logcat row's menu: the Logcat's buffers and apps read once
/// from the last boot (`logcat -L -d`), a source of its own.
pub fn open_last_boot(w: Ws, name: &str) {
    if let Some(spec) = logcat_spec(w, name) {
        ask(w, Request::LastBoot { device: name.to_string(), spec });
    }
}

/// Logcat settings… of the Logcat row's menu: Device Settings, shown at its Logcat.
pub fn open_logcat_settings(w: Ws, name: &str) {
    settings::reveal_logcat_when_built();
    open_settings(w, name);
}
