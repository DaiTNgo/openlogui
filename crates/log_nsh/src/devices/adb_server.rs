//! The controls of an adb server: Restart adb server…, Restart with verbose
//! log…, Open adb log, and the question put before anything is restarted
//! (adb-server design decision 8). Used by Device Settings (the adb server
//! part) and Settings › Devices › ADB. Nothing runs until the user
//! agrees; Cancel runs nothing.

use super::browser::Note;
use super::Request;
use log_core::device::AdbHost;
use log_core::device::adb_server::{RESTART_QUESTION, can_restart, restart_label};
use crate::kit::*;
use crate::kit::overlay::tip_wrapped;
use crate::ws::*;
use nsh_core::EllipsizeMode;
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
/// `fixed` (Settings): the question and what happened share a slot of two
/// lines under the buttons, so nothing below moves.
pub fn controls(w: Ws, on: Rc<dyn Fn() -> AdbHost>, ids: &'static str, fixed: bool, after: Rc<dyn Fn()>) -> View {
    let ask: Signal<Option<Ask>> = signal(None);
    let outcome = signal(Note::None);
    let (restart_on, verbose_on, log_on) = (on.clone(), on.clone(), on.clone());
    let label = {
        let on = on.clone();
        move || restart_label(&on())
    };
    let _ = (&restart_on, &verbose_on);
    let log = move || {
        let on = log_on();
        outcome.set(Note::Working("Opening the adb log…".to_string()));
        w.root.run(|| {
            spawn(async move {
                match blocking(move || log_core::device::remote().adb_log_copy(&on)).await {
                    Ok(Ok(path)) => {
                        outcome.set(Note::None);
                        super::ask(w, Request::OpenFiles { opened: log_core::files::archives::Opened { names: Vec::new(), paths: vec![path], reports: Vec::new() }, name: Some("adb log".to_string()), check: true });
                    }
                    Ok(Err(e)) => outcome.set(Note::Failed(e)),
                    Err(e) => outcome.set(Note::Failed(e.to_string())),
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
            outcome.set(Note::Working("Restarting the adb server…".to_string()));
            w.root.run(|| {
                spawn(async move {
                    let r = blocking(move || log_core::device::remote().restart_adb_server(&on, verbose)).await;
                    after();
                    match r {
                        Ok(Ok(())) => outcome.set(Note::Done(if verbose { "Restarted with the verbose log on. Devices are found again in a moment.".to_string() } else { "Restarted. Devices are found again in a moment.".to_string() })),
                        Ok(Err(e)) => outcome.set(Note::Failed(e)),
                        Err(e) => outcome.set(Note::Failed(e.to_string())),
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
                .child(btn(a, format!("{ids}-restart")).size(BtnSize::Row).on_press(move || ask.set(Some(Ask::Restart))))
                .child(btn(b, format!("{ids}-verbose")).size(BtnSize::Row).on_press(move || ask.set(Some(Ask::Verbose))));
        }
        let log = log.clone();
        row.child(btn("Open adb log", format!("{ids}-log")).size(BtnSize::Row).on_press(move || log()))
    });
    let question = {
        let run = run.clone();
        dynamic(move || {
            let Some(which) = ask.get() else { return view() };
            let run = run.clone();
            let asked = note(RESTART_QUESTION.to_string(), NoteTone::Warn);
            let answers = view()
                .flex_row()
                .gap_2()
                .child(btn("Restart", format!("{ids}-ask-yes")).size(BtnSize::Row).on_press(move || run(which == Ask::Verbose)))
                .child(btn("Cancel", format!("{ids}-ask-cancel")).size(BtnSize::Row).on_press(move || ask.set(None)));
            if fixed {
                // Beside the buttons, so the slot stays two lines high.
                let asked = asked.line_height(px(size::NOTE_LINE_H)).number_of_lines(2u32).text_overflow(EllipsizeMode::Tail);
                return view().flex_row().items_center().gap_2().test_id(&format!("{ids}-ask")).child(answers).child(view().flex_1().min_w(px(0.0)).tooltip(tip_wrapped(RESTART_QUESTION)).child(asked));
            }
            view().gap_1p5().pt_1p5().test_id(&format!("{ids}-ask")).child(asked).child(answers)
        })
    };
    let said = dynamic(move || {
        let n = outcome.get();
        // In the fixed slot the question takes the note's place.
        if n == Note::None || (fixed && ask.get().is_some()) {
            return view();
        }
        let tone = match &n {
            Note::Done(_) => NoteTone::Ok,
            Note::Failed(_) => NoteTone::Error,
            Note::None | Note::Working(_) => NoteTone::Hint,
        };
        let line = note(n.text().to_string(), tone).test_id(&format!("{ids}-note"));
        if fixed {
            return view().tooltip(tip_wrapped(n.text().to_string())).child(line.line_height(px(size::NOTE_LINE_H)).number_of_lines(2u32).text_overflow(EllipsizeMode::Tail));
        }
        view().pt_1().child(line)
    });
    let v = view().gap_1().child(buttons);
    if fixed {
        return v.child(view().h(px(2.0 * size::NOTE_LINE_H)).justify_center().overflow_hidden().child(question).child(said));
    }
    v.child(question).child(said)
}
