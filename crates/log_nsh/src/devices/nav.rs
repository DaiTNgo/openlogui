//! Devices: Files navigation, folder history and Back/Forward/Up.

use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device;
use std::sync::Arc;

/// The most folders Back remembers.
pub(super) const HISTORY_MAX: usize = 50;

/// How a folder was reached: Back and Forward move along the history,
/// anything else adds to it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hist {
    Push,
    Moved,
    /// From the path bar: as `Push`, and kept in the Path History once it opened.
    Typed,
}

/// Lists a folder (or the folder of a file or glob) in Files; the folder
/// left is kept for Back. The same folder again (Refresh) keeps the selection.
pub fn list(w: Ws, name: &str, path: &str) {
    go(w, name, path, Hist::Push);
}

/// [`list`] of a path the user gave the path bar: recorded in the Device's Path
/// History when it opens. Only the path bar calls this (never an agent).
pub(super) fn open_typed(w: Ws, name: &str, path: &str) {
    go(w, name, path, Hist::Typed);
}

/// Back: the folder shown before (the one left is kept for Forward).
pub fn go_back(w: Ws, name: &str) {
    let Some(prev) = w.dev.rt_with(name, |rt| rt.back.last().cloned()) else { return };
    w.dev.update(name, |rt| {
        rt.back.pop();
        let cur = rt.dir.clone();
        rt.fwd.push(cur);
    });
    go(w, name, &prev, Hist::Moved);
}

/// Forward: the folder Back left.
pub fn go_forward(w: Ws, name: &str) {
    let Some(next) = w.dev.rt_with(name, |rt| rt.fwd.last().cloned()) else { return };
    w.dev.update(name, |rt| {
        rt.fwd.pop();
        let cur = rt.dir.clone();
        rt.back.push(cur);
    });
    go(w, name, &next, Hist::Moved);
}

/// Up one folder.
pub fn go_up(w: Ws, name: &str) {
    let dir = w.dev.rt_with(name, |rt| rt.dir.clone());
    if dir != "/" {
        list(w, name, &device::dir_of(dir.trim_end_matches('/')));
    }
}

/// Refresh: the folder again, as it is now.
pub fn refresh(w: Ws, name: &str) {
    let path = w.dev.rt_with(name, |rt| rt.path.clone());
    list(w, name, &path);
}

pub(super) fn go(w: Ws, name: &str, path: &str, hist: Hist) {
    let Some(d) = w.dev.get(name) else { return };
    let dir = device::dir_of(path);
    let path = path.to_string();
    w.dev.update(name, |rt| {
        if rt.dir != dir {
            let old = rt.dir.clone();
            if hist != Hist::Moved && !old.is_empty() {
                rt.back.push(old.clone());
                if rt.back.len() > HISTORY_MAX {
                    rt.back.remove(0);
                }
                rt.fwd.clear();
            }
            rt.left = Some(old);
            rt.ticks.clear();
            rt.logcat_tick = false;
            rt.edit = None;
            rt.filter = None;
            rt.cursor = None;
            rt.anchor = None;
        }
        rt.path = path.clone();
        rt.dir = dir.clone();
        rt.menu = None;
        rt.menu_at = None;
        rt.dir_menu = None;
    });
    let name = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let d2 = dir.clone();
            let r = blocking(move || device::remote().need_files(&d)?.list(&d, &d2)).await.unwrap_or_else(|e| Err(e.to_string()));
            // Another folder was typed meanwhile.
            if w.dev.rt_of(&name).dir != dir {
                return;
            }
            // A file typed in full opened only if it is there.
            let opened = r.as_ref().is_ok_and(|v| path.ends_with('/') || device::is_glob(&path) || v.iter().any(|e| format!("{dir}{}", e.name) == path));
            if hist == Hist::Typed && opened {
                // A failure is in the log; the folder shows all the same.
                let _ = device::Store::load().record_path(&name, &path);
            }
            w.dev.update(&name, |rt| {
                // A file typed in full is ticked.
                if let Ok(v) = &r {
                    if !path.ends_with('/') && !device::is_glob(&path) && v.iter().any(|e| !e.is_dir && format!("{dir}{}", e.name) == path) && !rt.ticks.contains(&path) {
                        rt.ticks.push(path.clone());
                    }
                }
                // The folder just left, when it is in this one: selected, the list scrolls to it.
                if let (Some(left), Ok(v)) = (rt.left.take(), &r) {
                    let base = left.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
                    if device::dir_of(left.trim_end_matches('/')) == dir && v.iter().any(|e| e.is_dir && e.name == base) && rt.ticks.is_empty() {
                        rt.ticks = vec![left.clone()];
                        rt.cursor = Some(left.clone());
                        rt.anchor = Some(left);
                    }
                }
                rt.entries = Some(r.map(Arc::new));
            });
        })
    });
}
