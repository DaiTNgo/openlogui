//! Devices: picking rows of Files and the list's keys.

use crate::devices::Conn;
use crate::devices::DPanel;
use crate::devices::FollowIn;
use crate::devices::Request;
use crate::devices::Rt;
use crate::devices::ask;
use crate::devices::base;
use crate::devices::edit_blur;
use crate::devices::edit_cancel;
use crate::devices::go_back;
use crate::devices::go_forward;
use crate::devices::go_up;
use crate::devices::list_focus;
use crate::devices::open_files;
use crate::devices::picked;
use crate::devices::refresh;
use crate::devices::set_list_focus;
use crate::devices::side;
use crate::devices::start_rename;
use nsh_core::prelude::*;
use crate::ws::Ws;
use log_core::device::FileEntry;
use log_core::device::Kind;
use log_core::device;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use super::edit;
use super::files_view;
use super::nav::list;
use super::state::View;

use crate::files::paths::now_ms;

// ----- picking rows and the list's keys ------------------------------------------

/// A row of Files: the file or folder, its full path, and the path it is ticked by (a folder's ends in `/`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct FileLine {
    pub entry: FileEntry,
    pub full: String,
    pub key: String,
}

/// The rows of Files, in their order.
pub(crate) type Lines = Rc<Vec<Rc<FileLine>>>;

/// What [`Lines`] are made from.
#[derive(PartialEq)]
pub(super) struct LinesOf {
    entries: Arc<Vec<FileEntry>>,
    dir: String,
    filter: String,
    /// The sort and the hidden files only: a column turned on makes no row again.
    view: files_view::FilesView,
}

/// The rows Files shows of `rt`, the Device `name`: sorted, the Filter applied. Made again only when the
/// listing, the sort, the hidden files or the Filter changed: the list and each of its keys ask for them.
pub(crate) fn lines(name: &str, rt: &Rt, v: files_view::FilesView) -> Lines {
    let Some(Ok(entries)) = &rt.entries else { return Lines::default() };
    let of = LinesOf {
        entries: entries.clone(),
        dir: rt.dir.clone(),
        filter: rt.filter.clone().unwrap_or_default(),
        view: files_view::FilesView { perm: false, owner: false, ..v },
    };
    if let Some(made) = side(name, |s| s.lines.as_ref().filter(|(o, _)| *o == of).map(|(_, l)| l.clone())) {
        return made;
    }
    let made: Lines = Rc::new(
        files_view::sorted(entries, v)
            .into_iter()
            .filter(|e| files_view::kept(&e.name, &of.filter))
            .map(|e| {
                let full = format!("{}{}", of.dir, e.name);
                Rc::new(FileLine { key: if e.is_dir { format!("{full}/") } else { full.clone() }, full, entry: e.clone() })
            })
            .collect(),
    );
    side(name, |s| s.lines = Some((of, made.clone())));
    made
}

/// The rows Files shows, in their order (sorted, the Filter applied): the
/// path each is ticked by (a folder's ends in `/`).
pub fn shown_paths(w: Ws, name: &str) -> Vec<String> {
    let v = w.dev.fview.get_untracked();
    w.dev.rt_with(name, |rt| lines(name, rt, v)).iter().map(|l| l.key.clone()).collect()
}

pub(super) fn toggle(rt: &mut Rt, key: &str) {
    if let Some(i) = rt.ticks.iter().position(|t| t == key) {
        rt.ticks.remove(i);
    } else {
        rt.ticks.push(key.to_string());
    }
}

/// Selects every row from `from` to `to` (as [`shown_paths`] orders
/// them): the selection becomes that range, or grows by it with `add`.
pub(super) fn select_range(w: Ws, name: &str, from: &str, to: &str, add: bool) {
    let rows = shown_paths(w, name);
    let (Some(a), Some(b)) = (rows.iter().position(|r| r == from), rows.iter().position(|r| r == to)) else { return };
    let (a, b) = (a.min(b), a.max(b));
    w.dev.update(name, |rt| {
        if !add {
            rt.ticks.clear();
            rt.logcat_tick = false;
        }
        for r in &rows[a..=b] {
            if !rt.ticks.contains(r) {
                rt.ticks.push(r.clone());
            }
        }
        rt.cursor = Some(to.to_string());
    });
}

/// Selects only the row `key`, the cursor and the anchor on it.
pub(super) fn select_only(w: Ws, name: &str, key: &str) {
    w.dev.update(name, |rt| {
        rt.ticks = vec![key.to_string()];
        rt.logcat_tick = false;
        rt.cursor = Some(key.to_string());
        rt.anchor = Some(key.to_string());
    });
}

/// A file Follow cannot read live: an archive opens as a copy.
pub fn is_archive(path: &str) -> bool {
    [".gz", ".zst", ".xz", ".bz2", ".zip", ".tar"].iter().any(|x| path.ends_with(x))
}

/// What a double click on the row `key` does: a folder opens, a file is
/// edited with the editor of this computer ([`open_default`]). Only that
/// row, whatever is selected.
pub fn activate(w: Ws, name: &str, key: &str) {
    if key.ends_with('/') {
        list(w, name, key);
    } else {
        select_only(w, name, key);
        open_default(w, name, key);
    }
}

/// The default command on one file (a double click, Enter): Edit on an SSH
/// Device; an archive (no editor reads it) opens as a copy, as does any file
/// of a Device that cannot Edit. A file over [`edit::BIG_FILE`] asks first:
/// Open a copy or Edit anyway.
pub fn open_default(w: Ws, name: &str, path: &str) {
    let ssh = w.dev.get(name).is_some_and(|d| d.kind == Kind::Ssh);
    if !ssh || is_archive(path) {
        open_files(w, name, vec![path.to_string()], None);
        return;
    }
    let size = w.dev.rt_with(name, |rt| match &rt.entries {
        Some(Ok(v)) => v.iter().find(|e| !e.is_dir && format!("{}{}", rt.dir, e.name) == path).map_or(0, |e| e.size),
        _ => 0,
    });
    if size > edit::BIG_FILE {
        w.dev.update(name, |rt| rt.big = Some((path.to_string(), size)));
        return;
    }
    edit::edit(w, name, path);
}

/// The answer to "app.log is 1.2 GB. Open a copy here instead?": a copy, or Edit anyway.
pub fn answer_big(w: Ws, name: &str, edit_it: bool) {
    let mut asked = None;
    w.dev.update(name, |rt| asked = rt.big.take());
    let Some((path, _)) = asked else { return };
    if edit_it {
        edit::edit(w, name, &path);
    } else {
        open_files(w, name, vec![path], None);
    }
}

/// Follow logs in it: follows the glob `<dir>*.log` as a Live Glob, the
/// files that match now and those that start to match. A folder with no
/// `.log` file yet is waited on ([`wait_logs`]): Files says so, with Cancel.
pub fn follow_logs_in(w: Ws, name: &str, dir: &str, choice: FollowIn) {
    let dir = format!("{}/", dir.trim_end_matches('/'));
    // Kept with the folder: the files may come long after the menu was used.
    w.dev.update(name, |rt| {
        rt.join_logs.retain(|x| *x != dir);
        if choice == FollowIn::Open {
            rt.join_logs.push(dir.clone());
        }
    });
    if w.dev.rt_with(name, |rt| rt.waiting_logs.contains(&dir)) {
        return;
    }
    look_for_logs(w, name, dir, true);
}

/// Looks once in `dir` for `.log` files: found, they are followed as a
/// Live Glob; none, the folder is waited on (`first`: it starts to be).
pub(super) fn look_for_logs(w: Ws, name: &str, dir: String, first: bool) {
    let Some(d) = w.dev.get(name) else { return };
    let pat = format!("{dir}*.log");
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            // Cancelled meanwhile.
            if !first && !w.dev.rt_with(&n, |rt| rt.waiting_logs.contains(&dir)) {
                return;
            }
            let dir2 = dir.clone();
            let listed = blocking(move || device::remote().list(&d, &dir2)).await.unwrap_or_else(|e| Err(e.to_string()));
            if !first && !w.dev.rt_with(&n, |rt| rt.waiting_logs.contains(&dir)) {
                return;
            }
            match listed {
                Ok(entries) => {
                    let now: Vec<device::Follow> = device::glob_picks(&pat, &entries).into_iter().map(|f| device::Follow::File(format!("{dir}{f}"))).collect();
                    if now.is_empty() {
                        if first {
                            w.dev.update(&n, |rt| rt.waiting_logs.push(dir.clone()));
                            w.say(format!("No .log file in {dir} yet: waiting for one"));
                        }
                        wait_logs(w, &n, dir);
                        return;
                    }
                    w.dev.update(&n, |rt| rt.waiting_logs.retain(|x| *x != dir));
                    let into = if w.dev.rt_with(&n, |rt| rt.join_logs.contains(&dir)) { FollowIn::Open } else { FollowIn::New };
                    ask(w, Request::FollowGlob { device: n.clone(), now, pat, into });
                }
                Err(e) => {
                    w.dev.update(&n, |rt| rt.waiting_logs.retain(|x| *x != dir));
                    w.say(format!("Could not list {dir}: {e}"));
                }
            }
        })
    });
}

/// Looks again after as long as a Live Glob waits (`GLOB_SCAN`),
/// while the folder is waited on and the Device connected.
pub(super) fn wait_logs(w: Ws, name: &str, dir: String) {
    let secs = log_core::live::glob_scan();
    let n = name.to_string();
    w.root.run(|| {
        set_timeout(Duration::from_secs(secs), move || {
            if !w.dev.rt_with(&n, |rt| rt.waiting_logs.contains(&dir)) {
                return;
            }
            if w.dev.rt_with(&n, |rt| rt.conn) != Conn::On {
                // Not connected (lost, or the tab closed): it stops waiting.
                w.dev.update(&n, |rt| rt.waiting_logs.retain(|x| *x != dir));
                return;
            }
            look_for_logs(w, &n, dir, false);
        });
    });
}

/// Cancel of a folder waited on: it is not followed.
pub fn stop_waiting_logs(w: Ws, name: &str, dir: &str) {
    w.dev.update(name, |rt| rt.waiting_logs.retain(|x| x != dir));
}

/// Enter (⌘↓): a folder selected alone opens, a file selected alone does what
/// a double click does; several files selected open as copies.
pub(super) fn run_default(w: Ws, name: &str) {
    let (all, cursor) = w.dev.rt_with(name, |rt| (picked(rt), rt.cursor.clone()));
    let all = if all.is_empty() { cursor.into_iter().collect() } else { all };
    if let [one] = all.as_slice() {
        if one.ends_with('/') {
            list(w, name, one);
            return;
        }
    }
    let files: Vec<String> = all.into_iter().filter(|p| !p.ends_with('/')).collect();
    if let [one] = files.as_slice() {
        open_default(w, name, one);
        return;
    }
    open_files(w, name, files, None);
}

/// A press on the row `key` (a folder's ends in `/`), as a file manager:
/// a click selects only it; Cmd-click (Ctrl-click off the Mac) adds it or
/// takes it out; Shift-click selects from the anchor; a double click
/// opens it ([`activate`]).
pub fn row_pressed(w: Ws, name: &str, key: &str, e: &nsh_core::PressEvent) {
    set_list_focus(w.dev, name, true);
    side(name, |s| s.row_press_ms = now_ms());
    if w.dev.rt_with(name, |rt| rt.edit.is_some()) {
        edit_blur(w, name);
    }
    let mods = e.modifiers;
    let add = crate::files::paths::Platform::current().adds_to_selection(mods.cmd, mods.ctrl);
    if e.clicks >= 2 && !add && !mods.shift {
        activate(w, name, key);
        return;
    }
    if mods.shift {
        let anchor = w.dev.rt_with(name, |rt| rt.anchor.clone().or_else(|| rt.cursor.clone()));
        if let Some(a) = anchor {
            select_range(w, name, &a, key, add);
            return;
        }
    }
    if add {
        w.dev.update(name, |rt| {
            toggle(rt, key);
            rt.cursor = Some(key.to_string());
            rt.anchor = Some(key.to_string());
        });
        return;
    }
    select_only(w, name, key);
}

/// A right click on the row `key` (`full` without the folder's `/`): its
/// menu, for the whole selection when the row is in it; a row outside the
/// selection is selected alone first.
pub fn row_context(w: Ws, name: &str, key: &str, full: &str, at: Option<Point<Points>>) {
    set_list_focus(w.dev, name, true);
    side(name, |s| s.row_press_ms = now_ms());
    if !w.dev.rt_with(name, |rt| rt.ticks.iter().any(|t| t == key)) {
        select_only(w, name, key);
    }
    w.dev.update(name, |rt| {
        rt.cursor = Some(key.to_string());
        rt.menu = Some(full.to_string());
        rt.menu_at = at;
        rt.dir_menu = None;
    });
}

/// A right click on the list's empty space: the menu of the folder shown,
/// at the pointer. The selection stays.
pub fn dir_context(w: Ws, name: &str, at: Point<Points>) {
    set_list_focus(w.dev, name, true);
    w.dev.update(name, |rt| {
        rt.menu = None;
        rt.dir_menu = Some(at);
    });
}

/// A click on the list's empty space: nothing selected (a row's press is not one).
pub fn empty_pressed(w: Ws, name: &str) {
    if now_ms().saturating_sub(side(name, |s| s.row_press_ms)) < 100 {
        return;
    }
    set_list_focus(w.dev, name, true);
    clear_selection(w, name);
    w.dev.update(name, |rt| {
        rt.menu = None;
        rt.dir_menu = None;
    });
}

/// Whether a dialog of Files shows (Delete?, a name taken,
/// what Edit… asks).
pub fn dialog_open(rt: &Rt) -> bool {
    rt.asking.is_some() || !rt.clashes.is_empty() || !rt.edit_asks.is_empty() || rt.big.is_some()
}

/// The rows a PageUp or PageDown moves before the list is laid out.
pub(super) const PAGE_ROWS: usize = 12;

/// The rows a PageUp or PageDown moves: those the list shows, less one
/// (the row at the edge stays in sight), as Explorer and Finder do.
pub(super) fn page_rows(name: &str) -> usize {
    let h = side(name, |s| s.list_h);
    if h <= 0.0 { PAGE_ROWS } else { ((h / crate::kit::size::text_h(crate::kit::size::ROW_H)).floor() as usize).saturating_sub(1).max(1) }
}
/// Letters typed within this long go to a name together.
pub(super) const TYPE_AHEAD_MS: u64 = 1000;

/// Clear: nothing selected.
pub fn clear_selection(w: Ws, name: &str) {
    w.dev.update(name, |rt| {
        rt.ticks.clear();
        rt.logcat_tick = false;
        rt.anchor = None;
    });
}

/// Asks before deleting `paths` (a folder's ends in `/`).
pub fn ask_delete(w: Ws, name: &str, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    set_list_focus(w.dev, name, true);
    w.dev.update(name, |rt| rt.asking = Some(paths.into_iter().map(|p| {
        let dir = p.ends_with('/');
        (p, dir)
    }).collect()));
}

/// A key of the Files list (`up`, `shift+down`, `mod+space`, a letter, …):
/// acts only while the list was the last thing pressed. While a dialog
/// shows, Enter is its main button, Esc its Cancel, and the list's keys do
/// nothing. True: it acted.
pub fn list_key(w: Ws, name: &str, key: &str) -> bool {
    if !list_focus(w.dev, name) || w.dev.rt_with(name, |rt| rt.conn != Conn::On || rt.view != View::Shell || !rt.dock || rt.panel != DPanel::Files) {
        return false;
    }
    if w.dev.rt_with(name, dialog_open) {
        let d = side(name, |s| s.dialog.clone());
        match (key, d) {
            ("enter", Some((ok, _))) => ok(),
            ("escape", Some((_, cancel))) => cancel(),
            _ => {}
        }
        return true;
    }
    // A name being typed on a row, the field not focused (a name refused): Esc cancels it.
    if key == "escape" && w.dev.rt_with(name, |rt| rt.edit.is_some()) {
        edit_cancel(w, name);
        return true;
    }
    if w.dev.rt_with(name, |rt| rt.dir_menu.is_some() || rt.menu.is_some()) && key == "escape" {
        w.dev.update(name, |rt| {
            rt.menu = None;
            rt.dir_menu = None;
        });
        return true;
    }
    let rows = shown_paths(w, name);
    let cursor = w.dev.rt_with(name, |rt| rt.cursor.clone());
    let at = cursor.as_ref().and_then(|c| rows.iter().position(|r| r == c));
    let last = rows.len().saturating_sub(1);
    let moved = |by: isize| -> Option<String> {
        let i = match at {
            None if by < 0 => last,
            None => 0,
            Some(i) => (i as isize + by).clamp(0, last as isize) as usize,
        };
        rows.get(i).cloned()
    };
    let to = |r: Option<String>, extend: bool| {
        let Some(r) = r else { return };
        if extend {
            let anchor = w.dev.rt_with(name, |rt| rt.anchor.clone()).or(cursor.clone()).unwrap_or_else(|| r.clone());
            select_range(w, name, &anchor, &r, false);
            w.dev.update(name, |rt| rt.anchor = Some(anchor));
        } else {
            select_only(w, name, &r);
        }
    };
    let page = page_rows(name) as isize;
    match key {
        // Selecting reads nothing, so the selection follows the cursor.
        "up" => to(moved(-1), false),
        "down" => to(moved(1), false),
        "shift+up" => to(moved(-1), true),
        "shift+down" => to(moved(1), true),
        "home" => to(rows.first().cloned(), false),
        "end" => to(rows.last().cloned(), false),
        "pageup" => to(moved(-page), false),
        "pagedown" => to(moved(page), false),
        "mod+space" | "ctrl+space" | "alt+space" => {
            let Some(c) = cursor else { return true };
            w.dev.update(name, |rt| {
                toggle(rt, &c);
                rt.anchor = Some(c.clone());
            });
        }
        "enter" | "mod+down" => run_default(w, name),
        "backspace" | "mod+up" | "alt+up" => go_up(w, name),
        "alt+left" | "mod+[" => go_back(w, name),
        "alt+right" | "mod+]" => go_forward(w, name),
        "f5" | "mod+r" => refresh(w, name),
        "delete" | "mod+backspace" => {
            let picks = w.dev.rt_with(name, picked);
            let paths = if picks.is_empty() { cursor.into_iter().collect() } else { picks };
            ask_delete(w, name, paths);
        }
        "f2" => {
            if let Some(c) = cursor {
                start_rename(w, name, &c);
            }
        }
        "mod+a" => w.dev.update(name, |rt| {
            rt.ticks = rows.clone();
            rt.logcat_tick = false;
        }),
        "escape" => clear_selection(w, name),
        "mod+c" => {
            let picks = w.dev.rt_with(name, picked);
            let paths = if picks.is_empty() { cursor.into_iter().collect() } else { picks };
            if !paths.is_empty() {
                let _ = set_clipboard_text(paths.join("\n"));
                w.say(format!("Copied {}", crate::kit::plural(paths.len(), "path")));
            }
        }
        "mod+f" => w.dev.update(name, |rt| {
            if rt.filter.is_none() {
                rt.filter = Some(String::new());
            }
        }),
        // Letters go to the first name they start, those typed within a second together.
        k if k.chars().count() == 1 => {
            let now = now_ms();
            let typed = side(name, |s| {
                if now.saturating_sub(s.typed.1) > TYPE_AHEAD_MS {
                    s.typed.0.clear();
                }
                s.typed.0.push_str(k);
                s.typed.1 = now;
                s.typed.0.to_lowercase()
            });
            if let Some(r) = rows.iter().find(|r| base(r).to_lowercase().starts_with(&typed)) {
                select_only(w, name, &r.clone());
            }
        }
        _ => return false,
    }
    true
}
