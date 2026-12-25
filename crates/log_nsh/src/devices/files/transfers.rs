//! Device Files: the Transfers panel.

use crate::devices::Transfer;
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
    let (n, n2) = (name.clone(), name.clone());
    let transfers = computed(move || devs.rt_with(&n, |rt| rt.transfers.clone()));
    let empty = computed(move || transfers.with(|t| t.is_empty()));
    let any_done = computed(move || transfers.with(|t| t.iter().any(|t| t.finished)));
    let summary = move || {
        transfers.with(|t| {
            let done = t.iter().filter(|t| t.finished).count();
            let editing = t.iter().filter(|t| t.editing).count();
            let running = t.len() - done - editing;
            SharedString::from(if editing > 0 { format!("{running} running · {done} done · {editing} editing") } else { format!("{running} running · {done} done") })
        })
    };
    let head = view()
        .h(px(size::text_h(size::TAB_BAR_H)))
        .flex_none()
        .flex_row()
        .items_center()
        .gap_2()
        .pl_3()
        .pr_2()
        .border_b(px(1.0))
        .border_color(theme().cell_line())
        .child(heading("Transfers"))
        .child(note_line(summary, NoteTone::Hint).flex_1().test_id("dev-xsum"))
        .child(when(move || any_done.get(), move || {
            let n = n2.clone();
            link_btn("Clear finished", "dev-xclear").on_press(move || devs.update(&n, |rt| rt.transfers.retain(|t| !t.finished)))
        }));
    // Rows are kept by their id: a tick of the progress changes the text and the bar only. A button made again
    // under the pointer would lose the press.
    let rows = each(
        move || transfers.get(),
        |t: &Transfer| t.id,
        {
            let name = name.clone();
            move |t: ReadSignal<Transfer>, _| {
                let first = t.get_untracked();
                if first.editing { editing_row(w, name.clone(), first.id, t) } else { row(w, name.clone(), first.id, t) }
            }
        },
    );
    // Edit…'s questions are asked here too: a file is saved while Transfers shows.
    view().flex_1().child(edit_box(w, &name)).child(
        view()
            .test_id("dev-transfers")
            .child(head)
            .child(when(move || empty.get(), || empty_state("No transfers yet. Upload, download or drop files in Files.", NoteTone::Hint, "dev-xnone", Vec::new())))
            .child(view().child(rows)),
    )
}

fn frame(id: u64) -> View {
    view().px_3().py_2().gap_1p5().border_b(px(1.0)).border_color(theme().line_soft()).test_id(&format!("dev-x-{id}"))
}

/// What is copied or edited: the whole of it is what screen readers say.
fn what(t: ReadSignal<Transfer>) -> Text {
    let text = move || t.with(|t| SharedString::from(t.what.clone()));
    mono(text).flex_1().truncate().text_xs().text_color(theme().foreground).label(text)
}

/// A file being edited: what it is, how its saves go, Stop.
fn editing_row(w: Ws, name: String, id: u64, t: ReadSignal<Transfer>) -> View {
    let state = move || t.with(|t| SharedString::from(if t.note.is_empty() { "Each save is uploaded".to_string() } else { t.note.clone() }));
    let kind = computed(move || tone(t));
    let state_id = format!("dev-x-state-{id}");
    frame(id)
        .child(view().flex_row().items_center().gap_1p5().child(icon(Lucide::Pencil, size::ICON_SM).text_color(theme().primary)).child(what(t)))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view().flex_1().min_w(px(0.0)).child(dynamic(move || note_line(state, kind.get()).test_id(&state_id))))
                .child(link_btn("Stop", format!("dev-x-stop-{id}")).on_press(move || edit::stop(w, &name, id))),
        )
}

fn tone(t: ReadSignal<Transfer>) -> NoteTone {
    if t.with(|t| t.error.is_some()) { NoteTone::Error } else { NoteTone::Hint }
}

fn state_of(t: &Transfer) -> String {
    let pct = t.pct();
    let files = t.files.map(|(d, n)| format!(" · {d}/{n} files")).unwrap_or_default();
    match (&t.error, t.finished) {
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
    }
}

fn row(w: Ws, name: String, id: u64, t: ReadSignal<Transfer>) -> View {
    let state = computed(move || t.with(state_of));
    let bar = move || {
        t.with(|t| if t.error.is_some() { theme().destructive } else if t.cancelled { theme().border } else if t.finished { theme().ok_dot() } else { theme().primary })
    };
    // An install's refusal is read whole: its hint is the part that helps.
    let whole = computed(move || t.with(|t| t.install && t.error.is_some()));
    let kind = computed(move || tone(t));
    let (n_close, n_cancel, n_retry) = (name.clone(), name.clone(), name);
    frame(id)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(icon(if t.with_untracked(|t| t.up) { Lucide::Upload } else { Lucide::Download }, size::ICON_SM).text_color(if t.with_untracked(|t| t.up) { theme().primary } else { theme().ok_text() }))
                .child(what(t))
                // ×: the row goes (a running one is cancelled first).
                .child(
                    remove_btn("Remove from the list", format!("dev-x-close-{id}"))
                        .name(move || SharedString::from(if t.with(|t| t.finished) { "Remove from the list" } else { "Cancel and remove from the list" }))
                        .on_press(move || xfer::close(w, &n_close, id)),
                ),
        )
        // The bar on the full row, the state on its own line with the
        // link at its end: a tick or the end of a transfer does not
        // change the bar's length (ticket 23, row 5).
        .child(view().w_full().h_1().rounded_xs().bg(theme().border).child(view().h_1().rounded_xs().w(move || Length::from(percentage(t.with(|t| t.pct()) as f32 / 100.0))).bg(bar)))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view().flex_1().min_w(px(0.0)).child(dynamic(move || {
                    let words = move || SharedString::from(state.get());
                    let line = if whole.get() { note(words, kind.get()) } else { note_line(words, kind.get()) };
                    line.test_id(&format!("dev-x-state-{id}"))
                })))
                // Failed: Retry copies again only the files that failed.
                .child(when(move || t.with(|t| t.finished && t.error.is_some()) && xfer::can_retry(id), move || {
                    let n = n_retry.clone();
                    link_btn("Retry", format!("dev-x-retry-{id}")).on_press(move || xfer::retry(w, &n, id))
                }))
                // A finished download: Show in Finder.
                .child(when(move || t.with(|t| t.saved.is_some()), move || {
                    link_btn(crate::kit::os_words::show_in_label_here(), format!("dev-x-reveal-{id}")).on_press(move || {
                        let Some(p) = t.with_untracked(|t| t.saved.clone()) else { return };
                        w.root.run(|| spawn(async move {
                            if let Err(e) = nsh_core::element::reveal_path(p).await {
                                w.say(format!("Could not show it: {e}"));
                            }
                        }));
                    })
                }))
                // Running or waiting: Cancel.
                .child(when(move || !t.with(|t| t.finished), move || {
                    let n = n_cancel.clone();
                    link_btn("Cancel", format!("dev-x-cancel-{id}")).on_press(move || xfer::cancel(w, &n, id))
                })),
        )
}
