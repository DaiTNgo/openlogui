//! Device Files: the dialogs that ask (Delete, a name taken, Edit, big file).

use crate::devices::files::PERM_WHO_W;
use crate::devices::files::short;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::units::format_bytes;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use super::DIALOG_W;
use super::SCRIM_ALPHA;
use super::super::base;
use super::super::edit;
use super::super::xfer;

/// A dialog of Files (Delete?, a name taken): its card.
pub(super) fn ask_box(id: &str, danger: bool) -> View {
    view()
        .w(px(DIALOG_W))
        .max_w(percentage(0.9))
        .p_2p5()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(if danger { theme().destructive } else { theme().border })
        .bg(theme().background)
        .test_id(id)
}

/// A dialog floating in the middle of Files: the panel behind it dims and
/// takes no click or key; the Shell beside it still works.
pub(super) fn float(card: View) -> View {
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .items_center()
        .justify_center()
        .bg(theme().sidebar.opacity(SCRIM_ALPHA))
        .on_press(|| {})
        .on_context_menu(|_: &ContextMenuEvent| {})
        .test_id("dev-dialog")
        .child(card)
}

/// A size and a time, as a dialog says them: `2.1 KB · 2026-12-17 10:20`.
pub(super) fn meta_text(size: u64, modified: Option<u64>) -> String {
    let at = modified.and_then(|s| chrono::DateTime::from_timestamp(s as i64, 0)).map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string());
    match at {
        Some(t) => format!("{} · {t}", format_bytes(size)),
        None => format_bytes(size),
    }
}

/// The size and time of a file of this computer.
pub(super) fn local_meta(p: &std::path::Path) -> Option<(u64, Option<u64>)> {
    let m = std::fs::metadata(p).ok()?;
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs());
    Some((m.len(), at))
}

/// Delete asks first; for a folder it says how much goes with it.
pub(super) fn ask_delete(w: Ws, name: &str) -> impl IntoElement {
    let devs = w.dev;
    let n = name.to_string();
    let asking = computed(move || devs.rt_with(&n, |rt| rt.asking.clone()));
    let n = name.to_string();
    dynamic(move || {
        let Some(items) = asking.get() else { return view() };
        let what: Vec<String> = items.iter().map(|(p, _)| short(p)).collect();
        let dirs: Vec<String> = items.iter().filter(|(_, d)| *d).map(|(p, _)| p.clone()).collect();
        let counted: Signal<Option<(usize, usize)>> = signal(None);
        if !dirs.is_empty() {
            xfer::count(w, &n, dirs.clone(), counted);
        }
        let n = n.clone();
        let (n1, n2) = (n.clone(), n.clone());
        let what = what.join(", ");
        let has_dirs = !dirs.is_empty();
        let ok = {
            let n = n.clone();
            move || {
                if let Some(v) = devs.rt_with(&n, |rt| rt.asking.clone()) {
                    devs.update(&n, |rt| rt.asking = None);
                    crate::devices::delete(w, &n, v);
                }
            }
        };
        let cancel = {
            let n = n.clone();
            move || devs.update(&n, |rt| rt.asking = None)
        };
        crate::devices::set_dialog(&n, ok, cancel);
        float(ask_box("dev-delete-ask", true)
            .child(dynamic({
                let n = n.clone();
                move || {
                    let inside = match (has_dirs, counted.get()) {
                        (false, _) => String::new(),
                        (true, None) => " (counting…)".to_string(),
                        (true, Some((f, d))) => format!(" ({}, {})", plural(f, "file"), plural(d, "folder")),
                    };
                    ui(format!("Delete {what}{inside} from {n}? It cannot be undone.")).text_xs().text_color(theme().destructive).whitespace_normal().test_id("dev-delete-text")
                }
            }))
            .child(
                view()
                    .flex_row()
                    .gap_1p5()
                    .child(crate::devices::tab::button("Delete", "dev-delete-go", true, move || {
                        if let Some(v) = devs.rt_with(&n1, |rt| rt.asking.clone()) {
                            devs.update(&n1, |rt| rt.asking = None);
                            crate::devices::delete(w, &n1, v);
                        }
                    }))
                    .child(crate::devices::tab::button("Cancel", "dev-delete-cancel", false, move || devs.update(&n2, |rt| rt.asking = None))),
            ))
    })
}

/// A name already taken where a file goes: Overwrite, Skip or Keep both, for it or for all.
pub(super) fn clash_box(w: Ws, name: &str) -> impl IntoElement {
    let devs = w.dev;
    let n = name.to_string();
    let first = computed(move || devs.rt_with(&n, |rt| (rt.clashes.first().cloned(), rt.clashes.len())));
    let all = signal(false);
    let n = name.to_string();
    dynamic(move || {
        let (Some(c), count) = first.get() else { return view() };
        let (file, dir) = c.place();
        let n = n.clone();
        let n0 = n.clone();
        let go = move |choice: xfer::Choice| {
            let n = n.clone();
            move || xfer::answer_clash(w, &n, choice, all.get_untracked())
        };
        // Enter keeps both (nothing is lost); Overwrite takes a click.
        crate::devices::set_dialog(&n0, go(xfer::Choice::KeepBoth), go(xfer::Choice::Skip));
        // The copy there now and the one coming: their size and time.
        let (there, coming) = if c.up { (c.remote_meta, local_meta(&c.local)) } else { (local_meta(&c.local), c.remote_meta) };
        let line = |label: &str, m: Option<(u64, Option<u64>)>, id: &str| {
            view()
                .flex_row()
                .gap_1p5()
                .child(ui(label.to_string()).w(px(PERM_WHO_W)).text_xs().text_color(theme().faint()))
                .child(mono(m.map(|(s, t)| meta_text(s, t)).unwrap_or_else(|| "—".to_string())).text_xs().text_color(theme().fg_2()).test_id(id))
        };
        let mut b = ask_box("dev-clash", false)
            .child(ui(format!("{file} already exists in {dir}")).text_xs().text_color(theme().foreground).whitespace_normal().test_id("dev-clash-text"))
            .child(line("There", there, "dev-clash-there"))
            .child(line("New", coming, "dev-clash-new"));
        if count > 1 {
            let flip = press_of(move || all.update(|a| *a = !*a));
            let label = format!("Apply to all {count}");
            b = b.child(
                row_btn()
                    .gap_1p5()
                    .test_id("dev-clash-all")
                    .on_press(run_of(&flip))
                    .child(dynamic(move || checkbox_in_row(all.get(), size::ICON, theme().primary, Lucide::Check, label.clone(), &flip)))
                    .child(ui(format!("Apply to all {count}")).text_xs().text_color(theme().fg_2())),
            );
        }
        float(b.child(
            view()
                .flex_row()
                .gap_1p5()
                .child(crate::devices::tab::button("Keep both", "dev-clash-both", true, go(xfer::Choice::KeepBoth)))
                .child(crate::devices::tab::button("Overwrite", "dev-clash-over", false, go(xfer::Choice::Overwrite)))
                .child(crate::devices::tab::button("Skip", "dev-clash-skip", false, go(xfer::Choice::Skip))),
        ))
    })
}

/// Edit…'s questions, the first one: a file changed on the Device since it
/// was opened (Overwrite, Keep server's, Save as), or changes not uploaded
/// when it is stopped or its tab closes (Upload, Discard, Keep editing). A
/// dialog over Files and over Transfers: an edit is saved while either shows.
/// Enter is its main button; Esc leaves a conflict asked (nothing is
/// written) and is Keep editing for the other.
pub(super) fn edit_box(w: Ws, name: &str) -> impl IntoElement {
    let devs = w.dev;
    let n = name.to_string();
    let first = computed(move || devs.rt_with(&n, |rt| rt.edit_asks.first().cloned()));
    let (n, dn) = (name.to_string(), name.to_string());
    dynamic(move || {
        let Some(a) = first.get() else { return view() };
        let file = base(&a.remote);
        let n = n.clone();
        let go = |c: edit::Answer| {
            let (n, r) = (n.clone(), a.remote.clone());
            move || edit::answer(w, &n, &r, c)
        };
        match a.kind {
            edit::AskKind::Conflict => {
                crate::devices::set_dialog(&n, go(edit::Answer::Overwrite), || {});
                let copy = crate::devices::files_view::keep_both_name(&file, |_| false);
                float(
                    ask_box("dev-edit-conflict", false)
                        .child(ui(format!("{file} changed on {dn} since you opened it")).text_xs().text_color(theme().foreground).whitespace_normal().test_id("dev-edit-conflict-text"))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .gap_1p5()
                                .child(crate::devices::tab::button("Overwrite", "dev-edit-overwrite", true, go(edit::Answer::Overwrite)))
                                .child(crate::devices::tab::button("Keep server's", "dev-edit-keep-server", false, go(edit::Answer::KeepServers)))
                                .child(crate::devices::tab::button(format!("Save as {copy}"), "dev-edit-save-as", false, go(edit::Answer::SaveAs))),
                        ),
                )
            }
            edit::AskKind::Unsaved => {
                crate::devices::set_dialog(&n, go(edit::Answer::Upload), go(edit::Answer::KeepEditing));
                float(
                    ask_box("dev-edit-unsaved", false)
                        .child(ui(format!("{file} has changes not uploaded to {dn}")).text_xs().text_color(theme().foreground).whitespace_normal().test_id("dev-edit-unsaved-text"))
                        .child(
                            view()
                                .flex_row()
                                .gap_1p5()
                                .child(crate::devices::tab::button("Upload", "dev-edit-upload", true, go(edit::Answer::Upload)))
                                .child(crate::devices::tab::button("Discard", "dev-edit-discard", false, go(edit::Answer::Discard)))
                                .child(crate::devices::tab::button("Keep editing", "dev-edit-keep", false, go(edit::Answer::KeepEditing))),
                        ),
                )
            }
        }
    })
}

/// A file too big to Edit: "app.log is 1.2 GB. Open a copy here instead?"
/// Enter opens the copy; Esc asks no more and does nothing.
pub(super) fn big_box(w: Ws, name: &str) -> impl IntoElement {
    let devs = w.dev;
    let n = name.to_string();
    let big = computed(move || devs.rt_with(&n, |rt| rt.big.clone()));
    let n = name.to_string();
    dynamic(move || {
        let Some((path, size)) = big.get() else { return view() };
        let (a, b, c, d) = (n.clone(), n.clone(), n.clone(), n.clone());
        crate::devices::set_dialog(&n, move || crate::devices::answer_big(w, &a, false), move || devs.update(&d, |rt| rt.big = None));
        float(
            ask_box("dev-edit-big", false)
                .child(ui(format!("{} is {}. Open a copy here instead?", base(&path), format_bytes(size))).text_xs().text_color(theme().foreground).whitespace_normal().test_id("dev-edit-big-text"))
                .child(
                    view()
                        .flex_row()
                        .gap_1p5()
                        .child(crate::devices::tab::button("Open a copy", "dev-edit-big-copy", true, move || crate::devices::answer_big(w, &b, false)))
                        .child(crate::devices::tab::button("Edit anyway", "dev-edit-big-edit", false, move || crate::devices::answer_big(w, &c, true))),
                ),
        )
    })
}
