//! Device Files: the list box, file rows and their menu.

use crate::devices::FileLine;
use crate::devices::files::LINK_NUDGE;
use crate::devices::files::OWNER_COL_W;
use crate::devices::files::PERM_COL_W;
use crate::devices::files::ctx_menu;
use crate::devices::files::ctx_menu_fill;
use crate::devices::files::dir_menu;
use crate::devices::files::follow_rows;
use crate::devices::files::is_adb;
use crate::devices::files::is_ssh;
use crate::devices::files::listing;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use crate::kit::overlay::menu_list;
use crate::kit::overlay::menu_row;
use crate::kit::overlay::menu_sep;
use log_core::units::format_bytes;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use std::collections::HashSet;
use std::path::PathBuf;
use super::META_COL_W;
use super::progress;
use super::ROW_MENU_W;
use super::path_of_uri;
use super::super::Rt;
use super::super::files_view;
use super::super::picked;

/// The list; files or folders dragged over it: drop them to upload here.
pub(super) fn list_box(w: Ws, name: &str, files: Memo<Rt>) -> View {
    let devs = w.dev;
    let list = listing(w, name, files);
    let (n, nd) = (name.to_string(), name.to_string());
    let drop_note = when(move || devs.rt_with(&nd, |rt| rt.dropping), {
        let n = name.to_string();
        move || {
            let dir = devs.rt_with(&n, |rt| rt.dir.clone());
            view()
                .absolute()
                .top(px(0.0))
                .left(px(0.0))
                .right(px(0.0))
                .bottom(px(0.0))
                .m_1p5()
                .rounded_lg()
                .border_2()
                .border_color(theme().primary)
                .bg(theme().primary_soft().opacity(0xE6 as f32 / 255.0))
                .items_center()
                .justify_center()
                .test_id("dev-drop")
                .child(ui("Drop to upload").font_weight(FontWeight::SEMIBOLD).text_color(theme().primary))
                .child(mono(format!("→ {n}:{dir}")).text_xs().text_color(theme().primary))
        }
    });
    let (na, nb, nc) = (n.clone(), n.clone(), n.clone());
    let ne = n.clone();
    let area = view()
        .flex_1()
        .min_h(px(0.0))
        .relative()
        .on_press(move || crate::devices::empty_pressed(w, &ne))
        .on_file_drag_enter(move |_: &FileDragEvent| devs.update(&na, |rt| rt.dropping = true))
        .on_file_drag_leave(move |_: &()| devs.update(&nb, |rt| rt.dropping = false))
        .on_file_drop(move |e: &FileDropEvent| {
            let paths: Vec<PathBuf> = e.uris.iter().map(|u| path_of_uri(u)).collect();
            crate::devices::upload(w, &nc, paths);
        })
        .test_id("dev-drop-target")
        .child(list)
        .child(drop_note);
    // A right click on the list's empty space: the menu of the folder shown, at the pointer (a row's own right
    // click opens the row's). `dir_menu` only says it is open now; the pointer is the menu's own.
    let (open, o1, o2, o3) = (n.clone(), n.clone(), n.clone(), n.clone());
    ctx_menu_fill(
        area,
        move || devs.rt_with(&open, |rt| rt.dir_menu.is_some()),
        move || crate::devices::dir_context(w, &o1, Point { x: Points(0.0), y: Points(0.0) }),
        move || devs.update(&o2, |rt| rt.dir_menu = None),
        move || dir_menu(w, &o3),
        ROW_MENU_W,
    )
}

/// What the rows of the list read their own state from.
#[derive(Clone, Copy)]
pub(super) struct RowsState {
    pub files: Memo<Rt>,
    /// The paths ticked, or those the glob typed picks.
    pub picks: Memo<HashSet<String>>,
    pub glob: Memo<bool>,
    pub marks: Memo<progress::Marks>,
}

/// The row of `line`. What it holds is made once; its state (selected, the cursor, its menu open) is read in
/// place, so a change of it draws only the rows it touches.
pub(super) fn file_row(w: Ws, name: &str, line: &FileLine, fv: files_view::FilesView, state: RowsState) -> View {
    let devs = w.dev;
    let FileLine { entry: e, full, key } = line;
    let RowsState { files, picks, glob, marks } = state;
    crate::diagnostics::probe::file_row(&e.name, true);
    let k = key.clone();
    let on = computed(move || picks.with(|p| p.contains(&k)));
    let (is_dir, broken) = (e.is_dir, e.broken);
    let dimmed = computed(move || (glob.get() && !is_dir && !on.get()) || broken);
    let archive = crate::devices::is_archive(&e.name);
    let size = if e.is_dir { String::new() } else { format_bytes(e.size) };
    let at = e.modified.and_then(|s| chrono::DateTime::from_timestamp(s as i64, 0)).map(|t| t.with_timezone(&chrono::Local));
    let modified = at.map(|t| modified_label(t, chrono::Local::now())).unwrap_or_default();
    let modified_full = at.map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
    let (f, k) = (full.clone(), key.clone());
    let menu_open = computed(move || files.with(|rt| rt.menu.as_deref() == Some(f.as_str())));
    let cursor = computed(move || files.with(|rt| rt.cursor.as_deref() == Some(k.as_str())));
    let (n1, n2) = (name.to_string(), name.to_string());
    let k1 = key.clone();
    let f2 = full.clone();
    let more = format!("More for {}", e.name);
    // A menu's ⋯, or × while this file is being copied.
    let dots = {
        let (k, more, id) = (key.clone(), more.clone(), format!("dev-more-{}", e.name));
        move || {
            let (n2, f2, k) = (n2.clone(), f2.clone(), k.clone());
            more_btn(more.clone(), id.clone())
                .in_row()
                .popup(move || menu_open.get())
                .on_press(move || {
                    if devs.rt_with(&n2, |rt| rt.menu.as_deref() == Some(f2.as_str())) {
                        devs.update(&n2, |rt| rt.menu = None);
                    } else {
                        crate::devices::row_context(w, &n2, &k, &f2, None);
                    }
                })
        }
    };
    let en = e.name.clone();
    let mark = computed(move || marks.with(|m| m.rows.get(&en).cloned()));
    let label = match (&e.link, e.broken) {
        (Some(t), true) => format!("Broken link → {t}"),
        (Some(t), false) => format!("→ {t}"),
        _ if e.is_dir => format!("{full}/ · double-click opens it"),
        _ if archive || !is_ssh(devs, name) => format!("{full} · double-click opens a copy"),
        _ => format!("{full} · double-click edits it"),
    };
    let looked = e.name.clone();
    let mut row = list_row(format!("dev-file-{}", e.name))
        .appearance(RowAppearance::Sidebar)
        .selected(move || {
            crate::diagnostics::probe::file_row(&looked, false);
            on.get()
        })
        .current(cursor)
        .dimmed(dimmed)
        .face()
        .focusable(false)
        .label(label)
        .on_press(move |p: &PressEvent| crate::devices::row_pressed(w, &n1, &k1, p))
        .child(
            view()
                .relative()
                .child(progress::row_icon(mark, e.is_dir, e.name.clone()))
                .child(if e.link.is_some() {
                    icon(Lucide::Link, size::ICON_SM).absolute().right(px(-LINK_NUDGE)).bottom(px(-LINK_NUDGE)).text_color(theme().primary).test_id(&format!("dev-link-{}", e.name))
                } else {
                    icon(Lucide::Link, 0.0)
                }),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_1p5()
                // A long name is cut with …, never into the Size column.
                .child(mono(if e.is_dir { format!("{}/", e.name) } else { e.name.clone() }).flex_shrink(1.0).min_w(px(0.0)).truncate().text_color(theme().foreground))
                .child(progress::files_note(mark, e.name.clone())),
        );
    if fv.perm {
        let p = e.perm.map(|m| files_view::perm_text(m, e.is_dir, e.link.is_some())).unwrap_or_default();
        row = row.child(mono(p).w(px(PERM_COL_W)).flex_none().truncate().text_xs().text_color(theme().faint()).test_id(&format!("dev-perm-of-{}", e.name)));
    }
    if fv.owner {
        let o = match (&e.owner, &e.group) {
            (Some(o), Some(g)) => format!("{o}:{g}"),
            (Some(o), None) => o.clone(),
            _ => String::new(),
        };
        row = row.child(mono(o).w(px(OWNER_COL_W)).flex_none().truncate().text_xs().text_color(theme().faint()));
    }
    let idle = move || {
        view()
            .flex_row()
            .items_center()
            .gap_1p5()
            .child(mono(size.clone()).w(px(META_COL_W)).flex_none().text_right().text_xs().text_color(theme().faint()))
            .child(ui(modified.clone()).w(px(META_COL_W)).flex_none().text_right().text_xs().text_color(theme().faint()).tooltip(crate::kit::overlay::tip(modified_full.clone())))
    };
    row = row
        .relative()
        .child(progress::meta(w, name, mark, e.name.clone(), e.size, idle))
        .child(progress::row_end(w, name, mark, e.name.clone(), dots))
        .child(progress::row_bar(mark, e.name.clone(), e.name.clone()));
    // A right click on the row opens its menu at the pointer (the row is selected first, in `row_context`);
    // the ⋯ opens it too, under the row. Beside the row's own presses: the menu is a popup of its own.
    let (n4, k4, f4, n5) = (name.to_string(), key.clone(), full.clone(), name.to_string());
    let (full_c, dir, arch) = (full.clone(), e.is_dir, archive);
    ctx_menu(
        row,
        move || menu_open.get(),
        move || crate::devices::row_context(w, &n4, &k4, &f4, None),
        move || devs.update(&n5, |rt| rt.menu = None),
        {
            let n = name.to_string();
            move || row_menu(w, &n, &full_c, dir, arch)
        },
        ROW_MENU_W,
    )
}

/// When a file was changed, in the Mac's own time: the hour today, the
/// day this year ("Dec 11"), else the month and year ("Mar 2025").
pub(super) fn modified_label<Tz: chrono::TimeZone>(at: chrono::DateTime<Tz>, now: chrono::DateTime<Tz>) -> String
where
    Tz::Offset: std::fmt::Display,
{
    use chrono::Datelike;
    if at.date_naive() == now.date_naive() {
        at.format("%H:%M").to_string()
    } else if at.year() == now.year() {
        at.format("%b %-d").to_string()
    } else {
        at.format("%b %Y").to_string()
    }
}

/// Picks files or folders of this computer, then uploads them into `dir` of the Device.
pub(super) fn upload_into(w: Ws, name: &str, dir: String, folders: bool) {
    let n = name.to_string();
    w.root.run(|| {
        spawn(async move {
            let dialog = file_dialog().title("Upload to the Device").button_label("Upload");
            let picked = if folders { dialog.open_folders().await } else { dialog.open_files().await };
            if let Ok(paths) = picked && !paths.is_empty() {
                crate::devices::upload_to(w, &n, paths, dir);
            }
        })
    });
}

/// The menu of a file or folder (a right click, its ⋯): what a double
/// click does first, in bold.
pub(super) fn row_menu(w: Ws, name: &str, full: &str, is_dir: bool, archive: bool) -> View {
    let devs = w.dev;
    let item = |label: &str, key: &str, danger: bool, bold: bool, id: &str, go: Box<dyn Fn()>| menu_row(label.to_string(), key.to_string(), danger, bold, id, go);
    let n = name.to_string();
    let ssh = is_ssh(devs, name);
    // What the menu acts on: the selection when this row is in it, else this row.
    let key = if is_dir { format!("{full}/") } else { full.to_string() };
    let ticks = devs.rt_with(name, picked);
    let targets: Vec<String> = if ticks.contains(&key) { ticks } else { vec![key.clone()] };
    let (t_dl, t_dlto, t_del) = (targets.clone(), targets.clone(), targets.clone());
    let f = full.to_string();
    let mut m = menu_list("dev-row-menu");
    let adb = is_adb(devs, name);
    let (a, b, c, d, e, g, h, i) = (n.clone(), n.clone(), n.clone(), n.clone(), n.clone(), n.clone(), n.clone(), n.clone());
    let k_rename = key.clone();
    if is_dir {
        let (fa, fb, fc, fd, ff, fg) = (f.clone(), f.clone(), f.clone(), f.clone(), f.clone(), f.clone());
        m = m.child(item("Open", "", false, true, "dev-m-open", Box::new(move || crate::devices::list(w, &a, &format!("{fa}/")))));
        if ssh {
            let nn = n.clone();
            m = m.child(item("Open in Shell", "cd", false, false, "dev-m-cd", Box::new(move || crate::devices::cd_shell(w, &nn, &format!("{ff}/")))));
        }
        m = m
            .child(menu_sep());
        m = follow_rows(m, "Follow logs in it (*.log)", "dev-m-follow-logs", false, move |choice| crate::devices::follow_logs_in(w, &c, &fc, choice));
        m = m
            .child(menu_sep())
            .child(item("Upload here…", "", false, false, "dev-m-upload", Box::new(move || upload_into(w, &b, format!("{fb}/"), false))))
            .child(item("Upload a folder here…", "", false, false, "dev-m-upload-folder", Box::new(move || upload_into(w, &i, format!("{fg}/"), true))))
            .child(menu_sep())
            .child(item("Download", "folder", false, false, "dev-m-download", Box::new(move || crate::devices::download(w, &g, t_dl.clone()))))
            .child(item("Download to…", "", false, false, "dev-m-download-to", Box::new(move || crate::devices::download_to(w, &h, t_dlto.clone()))))
            .child(item("Copy path", "", false, false, "dev-m-copy-path", Box::new(move || {
                let _ = set_clipboard_text(fd.clone());
            })));
        // `adb` has no rename.
        if !adb {
            m = m.child(item("Rename…", "F2", false, false, "dev-m-rename", Box::new(move || crate::devices::start_rename(w, &e, &k_rename))));
        }
    } else {
        let fd = f.clone();
        // Open a copy reads every file of the targets; Follow those it can read live (not an archive).
        let files: Vec<String> = targets.iter().filter(|p| !p.ends_with('/')).cloned().collect();
        let live: Vec<String> = files.iter().filter(|p| !crate::devices::is_archive(p)).cloned().collect();
        let (follow, copy) = if files.len() > 1 {
            (format!("Follow {}", plural(live.len(), "file")), format!("Open {} as copies", files.len()))
        } else {
            ("Follow in a Log Space".to_string(), "Open a copy".to_string())
        };
        let can_follow = !live.is_empty();
        // Edit… leads and is bold: it is what a double click does, for one file of an SSH
        // Device that an editor can read. Open a copy is the default where it cannot Edit.
        let copy_files = files.clone();
        let on = files.len() == 1 && !archive;
        if ssh {
            let (nn, ff) = (n.clone(), f.clone());
            let go = move || {
                if on {
                    crate::devices::open_default(w, &nn, &ff)
                }
            };
            let edit_item = item("Edit…", if archive { "archive" } else { "⏎" }, false, true, "dev-m-edit", Box::new(go));
            m = m.child(edit_item.disabled(!on));
        }
        m = m
            .child(item(&copy, "", false, !ssh, "dev-m-copy", Box::new(move || crate::devices::open_files(w, &b, copy_files.clone(), None))));
        m = if can_follow {
            follow_rows(m.child(menu_sep()), follow, "dev-m-follow", false, move |choice| crate::devices::open_files(w, &a, live.clone(), Some(choice)))
        } else {
            m.child(item(&follow, if archive { "archive" } else { "" }, false, false, "dev-m-follow", Box::new(|| {})).disabled(true))
        };
        m = m
            .child(menu_sep())
            .child(item("Download", "", false, false, "dev-m-download", Box::new(move || crate::devices::download(w, &g, t_dl.clone()))))
            .child(item("Download to…", "", false, false, "dev-m-download-to", Box::new(move || crate::devices::download_to(w, &h, t_dlto.clone()))))
            .child(item("Copy path", "", false, false, "dev-m-copy-path", Box::new(move || {
                let _ = set_clipboard_text(fd.clone());
            })));
        // `adb` has no rename.
        if !adb {
            m = m.child(item("Rename…", "F2", false, false, "dev-m-rename", Box::new(move || crate::devices::start_rename(w, &e, &k_rename))));
        }
    }
    m.child(menu_sep()).child(item("Delete…", &crate::kit::key_label(if apple_keys() { "mod+backspace" } else { "delete" }), true, false, "dev-m-delete", Box::new(move || crate::devices::ask_delete(w, &d, t_del.clone()))))
}

#[cfg(test)]
mod tests {
    use super::modified_label;
    use chrono::{FixedOffset, TimeZone};

    #[test]
    fn modified_reads_as_the_hour_the_day_or_the_month() {
        let tz = FixedOffset::east_opt(7 * 3600).unwrap();
        let now = tz.with_ymd_and_hms(2026, 12, 12, 9, 30, 0).unwrap();
        assert_eq!(modified_label(tz.with_ymd_and_hms(2026, 12, 12, 0, 5, 0).unwrap(), now), "00:05");
        assert_eq!(modified_label(tz.with_ymd_and_hms(2026, 12, 11, 23, 48, 0).unwrap(), now), "Dec 11");
        assert_eq!(modified_label(tz.with_ymd_and_hms(2025, 3, 4, 8, 0, 0).unwrap(), now), "Mar 2025");
    }
}

