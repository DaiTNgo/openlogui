//! The controls of an adb server: Restart adb server…, Restart with verbose
//! log…, Open adb log, and the question put before anything is restarted
//! (adb-server design decision 8). Used by Device Settings (the adb server
//! part) and Settings › Devices › ADB. Nothing runs until the user
//! agrees; Cancel runs nothing.

use nsh_base::theme;
use super::browser::Note;
use super::Request;
use log_core::device::AdbHost;
use log_core::device::adb_server::{RESTART_QUESTION, can_restart, restart_label};
use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use crate::ws::*;
use nsh_core::EllipsizeMode;
use nsh_core::prelude::*;
use crate::kit::tokens::AppTheme;
use std::rc::Rc;

/// A line of the fixed slot.
const LINE_H: f32 = 16.0; // token-ok: the line of `text_xs`

/// What is being asked: restart, or restart with the verbose log.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Restart,
    Verbose,
}

/// The buttons for the adb server `on` names (read when pressed, so a form's draft can change
/// it), the question when one was pressed, and what happened. `ids` prefixes the test ids; `after`
/// runs once a restart ended (Settings reads the status line again).
/// `fixed` (Settings): the question and what happened share a slot of two
/// lines under the buttons, so nothing below moves.
pub fn controls(w: Ws, on: Rc<dyn Fn() -> AdbHost>, ids: &'static str, fixed: bool, after: Rc<dyn Fn()>) -> View {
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
                match blocking(move || log_core::device::remote().adb_log_copy(&on)).await {
                    Ok(Ok(path)) => {
                        note.set(Note::None);
                        super::ask(w, Request::OpenFiles { opened: log_core::files::archives::Opened { names: Vec::new(), paths: vec![path], reports: Vec::new() }, name: Some("adb log".to_string()), check: true });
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
                    let r = blocking(move || log_core::device::remote().restart_adb_server(&on, verbose)).await;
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
        let mut row = view().flex_row().gap_2();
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
            let asked = text(RESTART_QUESTION.to_string()).font_family(sans()).text_xs().text_color(theme().warn_text());
            let answers = view()
                .flex_row()
                .gap_2()
                .child(super::tab::button("Restart", &format!("{ids}-ask-yes"), false, move || run(which == Ask::Verbose)))
                .child(super::tab::button("Cancel", &format!("{ids}-ask-cancel"), false, move || ask.set(None)));
            if fixed {
                // Beside the buttons, so the slot stays two lines high.
                let asked = asked.line_height(px(LINE_H)).number_of_lines(2u32).text_overflow(EllipsizeMode::Tail);
                return view().flex_row().items_center().gap_2().test_id(&format!("{ids}-ask")).child(answers).child(view().flex_1().min_w(px(0.0)).tooltip(tip_wrapped(RESTART_QUESTION)).child(asked));
            }
            view().gap_1p5().pt_1p5().test_id(&format!("{ids}-ask")).child(asked).child(answers)
        })
    };
    let said = dynamic(move || {
        let n = note.get();
        // In the fixed slot the question takes the note's place.
        if n == Note::None || (fixed && ask.get().is_some()) {
            return view();
        }
        let line = text(n.text().to_string()).font_family(sans()).text_xs().text_color(n.color()).test_id(&format!("{ids}-note"));
        if fixed {
            return view().tooltip(tip_wrapped(n.text().to_string())).child(line.line_height(px(LINE_H)).number_of_lines(2u32).text_overflow(EllipsizeMode::Tail));
        }
        view().pt_1().child(line)
    });
    let v = view().gap_1().child(buttons);
    if fixed {
        return v.child(view().h(px(2.0 * LINE_H)).justify_center().overflow_hidden().child(question).child(said));
    }
    v.child(question).child(said)
}
