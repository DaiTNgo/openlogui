//! The controls of an adb server: Restart adb server…, Restart with verbose
//! log…, Open adb log, and the question put before anything is restarted
//! (adb-server design decision 8). Used by Device Settings (the adb server
//! part) and Settings › Live & remote › ADB. Nothing runs until the user
//! agrees; Cancel runs nothing.

use super::browser::Note;
use crate::device::AdbHost;
use crate::device::adb_server::{RESTART_QUESTION, can_restart, restart_label};
use crate::kit::*;
use crate::state::*;
use nsh_core::prelude::*;
use std::rc::Rc;

/// What is being asked: restart, or restart with the verbose log.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Restart,
    Verbose,
}

/// The buttons for the adb server `on` names (read when pressed, so a form's draft can change
/// it), the question when one was pressed, and what happened. `ids` prefixes the test ids; `after`
/// runs once a restart ended (Settings reads the status line again).
pub fn controls(w: Ws, on: Rc<dyn Fn() -> AdbHost>, ids: &'static str, after: Rc<dyn Fn()>) -> View {
    let ask: Signal<Option<Ask>> = signal(None);
    let note = signal(Note::None);
    let (restart_on, verbose_on, log_on) = (on.clone(), on.clone(), on.clone());
    let label = {
        let on = on.clone();
        move || restart_label(&on())
    };
    let _ = (&restart_on, &verbose_on);
    let log = move || {
        let on = log_on();
        note.set(Note::Working("Opening the adb log…".to_string()));
        w.root.run(|| {
            spawn(async move {
                match blocking(move || crate::device::remote().adb_log_copy(&on)).await {
                    Ok(Ok(path)) => {
                        note.set(Note::None);
                        crate::picker_ui::open_local(w, vec![path], None, Some("adb log".to_string()), Vec::new());
                    }
                    Ok(Err(e)) => note.set(Note::Failed(e)),
                    Err(e) => note.set(Note::Failed(e.to_string())),
                }
            })
        });
    };
    let run = {
        let on = on.clone();
        Rc::new(move |verbose: bool| {
            let after = after.clone();
            let on = on();
            ask.set(None);
            note.set(Note::Working("Restarting the adb server…".to_string()));
            w.root.run(|| {
                spawn(async move {
                    let r = blocking(move || crate::device::remote().restart_adb_server(&on, verbose)).await;
                    after();
                    match r {
                        Ok(Ok(())) => note.set(Note::Done(if verbose { "Restarted with the verbose log on. Devices are found again in a moment.".to_string() } else { "Restarted. Devices are found again in a moment.".to_string() })),
                        Ok(Err(e)) => note.set(Note::Failed(e)),
                        Err(e) => note.set(Note::Failed(e.to_string())),
                    }
                })
            });
        })
    };
    let buttons = dynamic(move || {
        let current = on();
        let mut row = view().flex_row().gap(px(sp::MD));
        if can_restart(&current) {
            let (a, b) = (label(), "Restart with verbose log…");
            row = row
                .child(super::tab::button(a, &format!("{ids}-restart"), false, move || ask.set(Some(Ask::Restart))))
                .child(super::tab::button(b, &format!("{ids}-verbose"), false, move || ask.set(Some(Ask::Verbose))));
        }
        let log = log.clone();
        row.child(super::tab::button("Open adb log", &format!("{ids}-log"), false, move || log()))
    });
    let question = {
        let run = run.clone();
        dynamic(move || {
            let Some(which) = ask.get() else { return view() };
            let run = run.clone();
            view()
                .gap(px(sp::SM))
                .pt(px(sp::SM))
                .test_id(&format!("{ids}-ask"))
                .child(text(RESTART_QUESTION.to_string()).font_family(SANS).text_size(px(font::MONO)).text_color(rgb(pal::WARN_TEXT.get())))
                .child(
                    view()
                        .flex_row()
                        .gap(px(sp::MD))
                        .child(super::tab::button("Restart", &format!("{ids}-ask-yes"), false, move || run(which == Ask::Verbose)))
                        .child(super::tab::button("Cancel", &format!("{ids}-ask-cancel"), false, move || ask.set(None))),
                )
        })
    };
    let said = dynamic(move || {
        let n = note.get();
        if n == Note::None {
            return view();
        }
        view().pt(px(sp::XS)).child(text(n.text().to_string()).font_family(SANS).text_size(px(font::MONO)).text_color(rgb(n.color())).test_id(&format!("{ids}-note")))
    });
    view().gap(px(sp::XS)).child(buttons).child(question).child(said)
}
