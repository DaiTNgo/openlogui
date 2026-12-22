//! Device Files: the Transfers panel.

use crate::devices::files::edit_box;
use crate::kit::tokens::AppTheme;
use crate::kit::*;
use crate::ws::*;
use nsh_core::prelude::*;
use log_core::units::format_bytes;
use nsh_base::theme;
use nsh_icon_lucide::Lucide;
use super::super::edit;
use super::super::xfer;

pub(super) fn transfers_panel(w: Ws, name: String) -> View {
    let devs = w.dev;
    let n = name.clone();
    // Edit…'s questions are asked here too: a file is saved while Transfers shows.
    view().flex_1().child(edit_box(w, &name)).child(dynamic(move || {
        let transfers = devs.rt_with(&n, |rt| rt.transfers.clone());
        let done = transfers.iter().filter(|t| t.finished).count();
        let editing = transfers.iter().filter(|t| t.editing).count();
        let running = transfers.len() - done - editing;
        let n2 = n.clone();
        let mut v = view()
            .child(
                view()
                    .h(px(size::TAB_BAR_H))
                    .flex_none()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .pl_3()
                    .pr_2()
                    .border_b(px(1.0))
                    .border_color(theme().cell_line())
                    .child(heading("Transfers"))
                    .child(note_line(if editing > 0 { format!("{running} running · {done} done · {editing} editing") } else { format!("{running} running · {done} done") }, NoteTone::Hint).flex_1().test_id("dev-xsum"))
                    .child(if done > 0 {
                        text_btn("Clear finished", "dev-xclear", move || devs.update(&n2, |rt| rt.transfers.retain(|t| !t.finished)))
                    } else {
                        view()
                    }),
            )
            .test_id("dev-transfers");
        if transfers.is_empty() {
            return v.child(empty_state("No transfers yet. Upload, download or drop files in Files.", NoteTone::Hint, "dev-xnone", Vec::new()));
        }
        for t in transfers {
            // A file being edited: what it is, how its saves go, Stop.
            if t.editing {
                let (n, id) = (n.clone(), t.id);
                let state = if t.note.is_empty() { "Each save is uploaded".to_string() } else { t.note.clone() };
                v = v.child(
                    view()
                        .px_3()
                        .py_2()
                        .gap_1p5()
                        .border_b(px(1.0))
                        .border_color(theme().line_soft())
                        .test_id(&format!("dev-x-{id}"))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(icon(Lucide::Pencil, size::ICON_SM).text_color(theme().primary))
                                .child(mono(t.what.clone()).flex_1().truncate().text_xs().text_color(theme().foreground).label(t.what.clone())),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(note_line(state, if t.error.is_some() { NoteTone::Error } else { NoteTone::Hint }).flex_1().min_w(px(0.0)).test_id(&format!("dev-x-state-{id}")))
                                .child(text_btn("Stop", format!("dev-x-stop-{id}"), move || edit::stop(w, &n, id))),
                        ),
                );
                continue;
            }
            let pct = t.pct();
            let files = t.files.map(|(d, n)| format!(" · {d}/{n} files")).unwrap_or_default();
            let state = match (&t.error, t.finished) {
                _ if t.cancelled => format!("Cancelled{files}"),
                (Some(e), _) => format!("Failed: {e}"),
                (None, true) => format!("{}{files}{}", if t.install { "Installed" } else if t.up { "Uploaded" } else { "Saved" }, if t.note.is_empty() { String::new() } else { format!(" · {}", t.note) }),
                (None, false) if t.waiting || (t.done == 0 && t.files.is_none()) => "Waiting".to_string(),
                (None, false) => match (t.speed(crate::files::paths::now_ms()), t.files.is_some() && t.total > 0) {
                    (Some(b), true) => format!("{pct}%{files} · {}/{} · {}/s", format_bytes(t.done), format_bytes(t.total), format_bytes(b)),
                    (None, true) => format!("{pct}%{files} · {}/{}", format_bytes(t.done), format_bytes(t.total)),
                    (Some(b), false) => format!("{pct}%{files} · {} · {}/s", format_bytes(t.done), format_bytes(b)),
                    (None, false) => format!("{pct}%{files} · {}", format_bytes(t.done)),
                },
            };
            // Running or waiting: Cancel.
            let cancel = (!t.finished).then(|| {
                let (n, id) = (n.clone(), t.id);
                text_btn("Cancel", format!("dev-x-cancel-{id}"), move || xfer::cancel(w, &n, id))
            });
            // Failed: Retry copies again only the files that failed.
            let retry = (t.finished && t.error.is_some() && xfer::can_retry(t.id)).then(|| {
                let (n, id) = (n.clone(), t.id);
                text_btn("Retry", format!("dev-x-retry-{id}"), move || xfer::retry(w, &n, id))
            });
            // A finished download: Show in Finder.
            let reveal = t.saved.clone().map(|p| {
                text_btn(crate::kit::os_words::show_in_label_here(), format!("dev-x-reveal-{}", t.id), move || {
                        let p = p.clone();
                        w.root.run(|| spawn(async move {
                            if let Err(e) = nsh_core::element::reveal_path(p).await {
                                w.say(format!("Could not show it: {e}"));
                            }
                        }));
                })
            });
            let bar = if t.error.is_some() { theme().destructive } else if t.cancelled { theme().border } else if t.finished { theme().ok_dot() } else { theme().primary };
            v = v.child(
                view()
                    .px_3()
                    .py_2()
                    .gap_1p5()
                    .border_b(px(1.0))
                    .border_color(theme().line_soft())
                    .test_id(&format!("dev-x-{}", t.id))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1p5()
                            .child(icon(if t.up { Lucide::Upload } else { Lucide::Download }, size::ICON_SM).text_color(if t.up { theme().primary } else { theme().ok_text() }))
                            .child(mono(t.what.clone()).flex_1().truncate().text_xs().text_color(theme().foreground).label(t.what.clone()))
                            .child({
                                // ×: the row goes (a running one is cancelled first).
                                let (n, id) = (n.clone(), t.id);
                                let label = if t.finished { "Remove from the list" } else { "Cancel and remove from the list" };
                                ibtn(Lucide::X, label, format!("dev-x-close-{id}")).no_tip().on_press(move || xfer::close(w, &n, id))
                            }),
                    )
                    // The bar on the full row, the state on its own line with the
                    // link at its end: a tick or the end of a transfer does not
                    // change the bar's length (ticket 23, row 5).
                    .child(view().w_full().h_1().rounded_xs().bg(theme().border).child(view().h_1().rounded_xs().w(percentage(pct as f32 / 100.0)).bg(bar)))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child({
                                // An install's refusal is read whole: its hint is the part that helps.
                                let tone = if t.error.is_some() { NoteTone::Error } else { NoteTone::Hint };
                                let line = if t.install && t.error.is_some() { note(state, tone) } else { note_line(state, tone) };
                                line.flex_1().min_w(px(0.0)).test_id(&format!("dev-x-state-{}", t.id))
                            })
                            .child(retry.unwrap_or_else(view))
                            .child(reveal.unwrap_or_else(view))
                            .child(cancel.unwrap_or_else(view)),
                    ),
            );
        }
        v
    }))
}
