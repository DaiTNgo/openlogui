//! Device Files: the sorted header and the listing.

use crate::devices::files::cols_menu;
use crate::devices::files::edit_row;
use crate::devices::files::file_row;
use crate::devices::files::is_adb;
use crate::devices::files::logcat_row;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::device::FileEntry;
use log_core::device;
use nsh_base::theme;
use super::META_COL_W;
use super::NAME_INSET;
use super::REVEAL_WAIT_MS;
use super::super::Rt;
use super::super::files_view::SortKey;
use super::super::files_view;
use super::super::picked;

/// The name-taken dialog: the width of a line's label (There, New).
pub(super) const PERM_WHO_W: f32 = 52.0;
/// The header's Columns menu.
pub(super) const COLS_MENU_W: f32 = 180.0;
/// The Filter field in the path row.
pub(super) const FILTER_W: f32 = 160.0;
/// The line under the path: as high whatever it says (a hint, Deleting…, a folder waited on).
pub(super) const HINT_H: f32 = 18.0;
/// The left edge that marks the row cursor.
pub(super) const CURSOR_EDGE: f32 = 2.0;
/// How far the link mark sits out of a symlink's icon.
pub(super) const LINK_NUDGE: f32 = 3.0;

/// Width of the Permissions column: `drwxr-x---`.
pub(super) const PERM_COL_W: f32 = 70.0;
/// Width of the Owner column: `deploy:adm`.
pub(super) const OWNER_COL_W: f32 = 76.0;

/// A header that sorts: its name, and an arrow while it is the column used.
pub(super) fn sort_head(w: Ws, label: &'static str, key: SortKey, width: Option<f32>, id: &'static str) -> View {
    let fv = w.dev.fview;
    let v = fv.get();
    let on = v.key == key;
    let arrow = if !on { "" } else if v.desc { " ↓" } else { " ↑" };
    let mut h = pressable()
        .h(px(size::BTN))
        .flex_row()
        .items_center()
        .rounded_sm()
        .label(format!("Sort by {label}"))
        .test_id(id)
        .on_press(move || {
            let nv = fv.get_untracked().pressed(key);
            fv.set(nv);
            nv.save();
        })
        .child({
            let t = cap(format!("{label}{arrow}")).flex_1().text_color(if on { theme().fg_2() } else { theme().faint() });
            if width.is_some() { t.text_right() } else { t }
        });
    h = match width {
        Some(wd) => h.w(px(wd)).flex_none(),
        None => h.flex_1(),
    };
    h
}

/// The list: a header that sorts, then a row per file the Filter keeps (or why there is none).
pub(super) fn listing(w: Ws, name: &str, files: Memo<Rt>) -> impl IntoElement {
    let n = name.to_string();
    let cols_open = signal(false);
    // The row the keys move: the list scrolls to it when it changes.
    let cur = element_ref();
    let last_cursor: std::rc::Rc<std::cell::RefCell<Option<String>>> = Default::default();
    let devs = w.dev;
    // An ADB Device: the Logcat row's App field. Its text and the apps found for it are made
    // here, not in the region: the list is made again on a tick, the typing stays.
    let adb = is_adb(devs, name);
    let logcat_app = signal(devs.rt_with(name, |rt| rt.adb.app.clone()));
    let logcat_apps: Signal<Vec<String>> = signal(Vec::new());
    if adb {
        let na = name.to_string();
        let listed = computed(move || devs.rt_with(&na, |rt| match &rt.adb.apps {
            Some(Ok(v)) => v.clone(),
            _ => Vec::new(),
        }));
        // The Device's default app lands in the field when connecting has set it.
        let nd = name.to_string();
        effect(move || {
            let v = devs.rt_with(&nd, |rt| rt.adb.app.clone());
            if logcat_app.get_untracked() != v {
                logcat_app.set(v);
            }
        });
        // The apps are offered once something is typed: not under the row of every folder.
        effect(move || {
            let typed = logcat_app.get();
            let all = listed.get();
            logcat_apps.set(if typed.trim().is_empty() { Vec::new() } else { all });
        });
    }
    dynamic(move || {
        let rt = files.get();
        if *last_cursor.borrow() != rt.cursor {
            *last_cursor.borrow_mut() = rt.cursor.clone();
            if rt.cursor.is_some() {
                let cur = cur.clone();
                set_timeout(std::time::Duration::from_millis(REVEAL_WAIT_MS), move || {
                    cur.reveal(nsh_core::RevealOptions::default().vertical(nsh_core::ScrollAlignment::Nearest).animated(false));
                });
            }
        }
        let fv = devs.fview.get();
        let mut v = view().pb_1p5().test_id("dev-files");
        let mut head = view()
            .h(px(size::BTN))
            .flex_row()
            .items_center()
            .gap_1p5()
            .pl(px(NAME_INSET))
            .pr_1p5()
            .child(sort_head(w, "Name", SortKey::Name, None, "dev-sort-name"));
        if fv.perm {
            head = head.child(cap("Permissions").w(px(PERM_COL_W)).flex_none());
        }
        if fv.owner {
            head = head.child(cap("Owner").w(px(OWNER_COL_W)).flex_none());
        }
        // The Columns button stands where a row's ⋯ does: the columns line up.
        head = head
            .child(sort_head(w, "Size", SortKey::Size, Some(META_COL_W), "dev-sort-size"))
            .child(sort_head(w, "Modified", SortKey::Modified, Some(META_COL_W), "dev-sort-modified"))
            .child(cols_menu(w, cols_open));
        v = v.child(head);
        // The Logcat: the first row of every folder of an ADB Device, before what the folder holds.
        if adb {
            v = v.child(logcat_row(w, &n, &rt, logcat_app, logcat_apps));
        }
        match &rt.entries {
            None if rt.edit.is_some() => {}
            None => v = v.child(text("Listing…").font_family(sans()).text_xs().text_color(theme().faint()).px_3().py_1p5()),
            Some(Err(e)) => v = v.child(text(format!("Could not list {}: {e}", rt.dir)).font_family(sans()).text_xs().text_color(theme().destructive).px_3().py_1p5().test_id("dev-list-error")),
            Some(Ok(entries)) => {
                let filter = rt.filter.clone().unwrap_or_default();
                let rows: Vec<&FileEntry> = files_view::sorted(entries, fv).into_iter().filter(|e| files_view::kept(&e.name, &filter)).collect();
                if entries.is_empty() {
                    v = v.child(text("This folder is empty.").font_family(sans()).text_xs().text_color(theme().faint()).px_3().py_1p5());
                } else if rows.is_empty() && filter.trim().is_empty() && !fv.hidden {
                    // Everything here is hidden: say so, so the folder does not look empty.
                    v = v.child(text("Only hidden files here. Press the eye in the toolbar to show them.").font_family(sans()).text_xs().text_color(theme().faint()).px_3().py_1p5().test_id("dev-files-only-hidden"));
                } else if rows.is_empty() {
                    v = v.child(text(format!("No names contain “{}”", filter.trim())).font_family(sans()).text_xs().text_color(theme().faint()).px_3().py_1p5().test_id("dev-files-filter-none"));
                }
                let picks = picked(&rt);
                let glob = device::is_glob(&rt.path);
                if let Some(ed) = rt.edit.as_ref().filter(|e| !matches!(e.kind, crate::devices::EditKind::Rename(_))) {
                    v = v.child(edit_row(w, &n, ed, matches!(ed.kind, crate::devices::EditKind::NewFolder)));
                }
                for e in rows {
                    let full = format!("{}{}", rt.dir, e.name);
                    match rt.edit.as_ref() {
                        Some(ed) if matches!(&ed.kind, crate::devices::EditKind::Rename(p) if *p == full) => v = v.child(edit_row(w, &n, ed, e.is_dir)),
                        _ => v = v.child(file_row(w, &n, &rt, e, &picks, glob, fv, &cur)),
                    }
                }
            }
        }
        v
    })
}
