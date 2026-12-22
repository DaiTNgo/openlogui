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
                    .child(ui("Transfers").text_xs().font_weight(FontWeight::SEMIBOLD).text_color(theme().foreground))
                    .child(ui(if editing > 0 { format!("{running} running · {done} done · {editing} editing") } else { format!("{running} running · {done} done") }).flex_1().text_xs().text_color(theme().faint()).test_id("dev-xsum"))
                    .child(if done > 0 {
                        pressable()
                            .px_1p5()
                            .py_0p5()
                            .rounded_md()
                            .test_id("dev-xclear")
                            .on_press(move || devs.update(&n2, |rt| rt.transfers.retain(|t| !t.finished)))
                            .child(ui("Clear finished").text_xs().text_color(theme().primary))
                    } else {
                        view()
                    }),
            )
            .test_id("dev-transfers");
        if transfers.is_empty() {
            return v.child(text("No transfers yet. Upload, download or drop files in Files.").font_family(sans()).text_xs().text_color(theme().faint()).p_3());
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
                                .child(ui("✎").text_color(theme().primary))
                                .child(mono(t.what.clone()).flex_1().truncate().text_xs().text_color(theme().foreground).label(t.what.clone())),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(ui(state).flex_1().min_w(px(0.0)).truncate().text_xs().text_color(if t.error.is_some() { theme().destructive } else { theme().hint() }).test_id(&format!("dev-x-state-{id}")))
                                .child(
                                    pressable()
                                        .px_1p5()
                                        .rounded_md()
                                        .test_id(&format!("dev-x-stop-{id}"))
                                        .on_press(move || edit::stop(w, &n, id))
                                        .child(ui("Stop").text_xs().text_color(theme().primary)),
                                ),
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
                pressable()
                    .px_1p5()
                    .rounded_md()
                    .test_id(&format!("dev-x-cancel-{id}"))
                    .on_press(move || xfer::cancel(w, &n, id))
                    .child(ui("Cancel").text_xs().text_color(theme().primary))
            });
            // Failed: Retry copies again only the files that failed.
            let retry = (t.finished && t.error.is_some() && xfer::can_retry(t.id)).then(|| {
                let (n, id) = (n.clone(), t.id);
                pressable()
                    .px_1p5()
                    .rounded_md()
                    .test_id(&format!("dev-x-retry-{id}"))
                    .on_press(move || xfer::retry(w, &n, id))
                    .child(ui("Retry").text_xs().text_color(theme().primary))
            });
            // A finished download: Show in Finder.
            let reveal = t.saved.clone().map(|p| {
                pressable()
                    .px_1p5()
                    .rounded_md()
                    .test_id(&format!("dev-x-reveal-{}", t.id))
                    .on_press(move || {
                        let p = p.clone();
                        w.root.run(|| spawn(async move {
                            if let Err(e) = nsh_core::element::reveal_path(p).await {
                                w.say(format!("Could not show it: {e}"));
                            }
                        }));
                    })
                    .child(ui(crate::kit::os_words::show_in_label_here()).text_xs().text_color(theme().primary))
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
                            .child(ui(if t.up { "↑" } else { "↓" }).text_color(if t.up { theme().primary } else { theme().ok_text() }))
                            .child(mono(t.what.clone()).flex_1().truncate().text_xs().text_color(theme().foreground).label(t.what.clone()))
                            .child({
                                // ×: the row goes (a running one is cancelled first).
                                let (n, id) = (n.clone(), t.id);
                                box_btn(size::BTN_SM, size::BTN_SM).rounded_md()
                                    .label(if t.finished { "Remove from the list".to_string() } else { "Cancel and remove from the list".to_string() })
                                    .test_id(&format!("dev-x-close-{id}"))
                                    .on_press(move || xfer::close(w, &n, id))
                                    .child(icon(Lucide::X, size::ICON_SM).text_color(theme().muted_foreground))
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
                                let line = ui(state).flex_1().min_w(px(0.0));
                                let line = if t.install && t.error.is_some() { line.whitespace_normal() } else { line.truncate() };
                                line.text_xs().text_color(if t.error.is_some() { theme().destructive } else { theme().hint() }).test_id(&format!("dev-x-state-{}", t.id))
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
