//! Devices: what the Terminal of a Device tab sends to its Shell, and the question before a paste
//! whose lines would run at once.

use super::shell::{focus_term, shell_input};
use super::{Conn, side};
use crate::kit::*;
use crate::kit::ansi::ProgramModes;
use crate::kit::tokens::AppTheme;
use crate::ws::*;
use log_core::device::ShellIn;
use log_core::text_metrics::text_cells;
use nsh_base::theme;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// How a program that asked for bracketed paste gets one: as one piece, which it does not run.
const BRACKETED: &str = "\x1b[200~";
const BRACKETED_END: &str = "\x1b[201~";
/// The most rows of the text shown at once; the rest scrolls.
const ROWS: usize = 10;
/// The most characters of a line shown: a longer one is cut in its middle, and sent whole.
const LINE_MAX: usize = 1000;
/// Until the dialog is laid out: a button not on screen takes no focus.
const FOCUS_WAIT: Duration = Duration::from_millis(30);

/// A paste that waits for an answer.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Pasted {
    /// As the Terminal sends it: line breaks as `\r`.
    data: Arc<str>,
    /// The Shell it was meant for (`Side::shell_gen`).
    shell: u64,
}

/// Whether `data` is a paste whose lines run as they come: Enter alone comes as one `\r`, and an
/// input method's text and the Terminal's own answers hold no line break.
fn runs_at_once(data: &str) -> bool {
    data.len() > 1 && data.contains(['\r', '\n']) && !data.starts_with(BRACKETED)
}

/// The lines of a paste; the break at its end begins no line.
fn lines(data: &str) -> Vec<&str> {
    let mut all: Vec<&str> = data.split(['\r', '\n']).collect();
    if all.len() > 1 && all.last().is_some_and(|l| l.is_empty()) {
        all.pop();
    }
    all
}

/// Sends `data` to the Shell of `name` as the Terminal says it (keys, a paste, an answer of its
/// own). A paste that would run at once asks first; with no Shell it is dropped.
pub(crate) fn send_text(w: Ws, name: &str, data: &str) {
    let Some(shell) = side(name, |s| s.shell.is_some().then_some(s.shell_gen)) else { return };
    if runs_at_once(data) {
        w.dev.update(name, |rt| rt.paste = Some(Pasted { data: data.into(), shell }));
    } else {
        shell_input(name, ShellIn::Data(data.as_bytes().to_vec()));
    }
}

/// `text` as the Terminal's own paste sends it (nsh-base keeps its `encode_paste` to itself): line
/// breaks as Enter sends them, between the markers when the program asked for `bracketed` paste. The
/// markers in the text go, each as it completes, so that none can end the paste early.
fn encode(text: &str, bracketed: bool) -> String {
    let mut out = String::with_capacity(text.len() + BRACKETED.len() + BRACKETED_END.len());
    if bracketed {
        out.push_str(BRACKETED);
    }
    let from = out.len();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                out.push('\r');
            }
            '\n' => out.push('\r'),
            c => out.push(c),
        }
        // Both markers are the same length.
        if out[from..].ends_with(BRACKETED) || out[from..].ends_with(BRACKETED_END) {
            out.truncate(out.len() - BRACKETED.len());
        }
    }
    if bracketed {
        out.push_str(BRACKETED_END);
    }
    out
}

/// Paste of the Shell's menu: the clipboard's text goes the way of the shortcut's.
pub(crate) fn paste_clipboard(w: Ws, name: &str, mode: &ProgramModes) {
    let (name, mode) = (name.to_string(), mode.clone());
    // The window's: the menu that asked closes meanwhile.
    w.root.run(|| {
        let text = clipboard_text();
        spawn(async move {
            let text = text.await;
            if text.is_empty() {
                return;
            }
            focus_term(&name);
            send_text(w, &name, &encode(&text, mode.bracketed()));
        });
    });
}

/// The paste that waits, while the Shell it was meant for runs.
fn waiting(w: Ws, name: &str) -> Option<Pasted> {
    let p = w.dev.rt_with(name, |rt| if rt.conn == Conn::On && !rt.shell_ended { rt.paste.clone() } else { None })?;
    side(name, |s| s.shell.is_some() && s.shell_gen == p.shell).then_some(p)
}

/// Paste (`yes`) or Cancel: the question goes, and typing goes to the Shell again.
fn answer(w: Ws, name: &str, yes: bool) {
    let p = waiting(w, name);
    w.dev.update(name, |rt| rt.paste = None);
    if let Some(p) = p.filter(|_| yes) {
        shell_input(name, ShellIn::Data(p.data.as_bytes().to_vec()));
    }
    let name = name.to_string();
    // Once the dialog, which holds the focus, is gone (and with it the owner of this press).
    w.root.run(|| {
        set_timeout(FOCUS_WAIT, move || focus_term(&name));
    });
}

/// "Paste 3 lines into prod-2?", with the text. Paste has the focus, so Enter pastes; Esc and a
/// press outside cancel. It goes with the tab, and when the Shell ends.
pub(crate) fn paste_ask(w: Ws, name: &str) -> View {
    let (n, on) = (name.to_string(), name.to_string());
    view().absolute().child(when(move || waiting(w, &on).is_some(), move || {
        let Some(p) = waiting(w, &n) else { return view().into_element() };
        let (n1, n2, n3) = (n.clone(), n.clone(), n.clone());
        // The focus is on a button, not in a field: the app's own Esc would take the key first.
        let n4 = n.clone();
        on_key_with("escape", KeyOptions { when: When::Always, ..KeyOptions::default() }, move |_| answer(w, &n4, false));
        let go = element_ref();
        set_timeout(FOCUS_WAIT, move || go.focus());
        let card = dialog_card(size::DIALOG_LG)
            .test_id("dev-paste")
            .on_press(|| {})
            .child(dialog_title(format!("Paste {} into {n}?", plural(lines(&p.data).len(), "line"))))
            .child(note("Each line runs as soon as it arrives.", NoteTone::Muted))
            .child(preview(&p.data))
            .child(dialog_foot(vec![
                btn("Cancel", "dev-paste-cancel").on_press(move || answer(w, &n1, false)),
                // `face()`: the focus needs a ref on the button itself.
                btn("Paste", "dev-paste-go").primary(true).face().on_press(move || answer(w, &n2, true)).focusable(true).element_ref(&go),
            ]));
        dialog(size::DIALOG_TOP, Scrim::new().backdrop_id("dev-paste-backdrop"), move || answer(w, &n3, false), card).into_element()
    }))
}

/// The text of a paste, read only: a row per line, a long one wrapped, only those in sight made.
fn preview(data: &str) -> View {
    let text: Rc<Vec<String>> = Rc::new(lines(data).into_iter().map(|l| cut_middle(l, LINE_MAX)).collect());
    let cells = (size::DIALOG_LG - 2.0 * size::DIALOG_PAD - 2.0 * sp::MD) / font::mono_char_w();
    let rows: f32 = text.iter().take(ROWS).map(|l| (text_cells(l) as f32 / cells).ceil().max(1.0)).sum();
    let count = text.len();
    let list = nsh_core::element::list(move || count, move |at| {
        let text = text.clone();
        let line = mono(move || SharedString::from(text.get(at.index()).cloned().unwrap_or_default()));
        view().min_h(px(size::text_h(size::LINE_MONO))).child(line.text_xs().whitespace_normal().text_color(theme().fg_2()))
    })
    .estimated_item_size(px(size::text_h(size::LINE_MONO)))
    .content_padding_x(px(sp::MD))
    .content_padding_top(px(sp::SM))
    .content_padding_bottom(px(sp::SM))
    .size_full();
    let high = rows.min(ROWS as f32) * size::text_h(size::LINE_MONO) + 2.0 * sp::SM;
    view().h(px(high)).child(compact_card().flex_1().label("Text to paste").test_id("dev-paste-text").child(list))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_paste_with_a_line_break_asks() {
        for data in ["ls\r", "one\rtwo", "\r\r", "one\ntwo"] {
            assert!(runs_at_once(data), "{data:?}");
        }
        for data in ["\r", "\n", "a", "ls -l", "tiếng Việt", "\x1b[200~one\rtwo\x1b[201~", "\x1b[200~ls\r\x1b[201~", "\x1b[1;3R", "\x1b[A", ""] {
            assert!(!runs_at_once(data), "{data:?}");
        }
    }

    #[test]
    fn a_paste_is_encoded_as_the_terminal_does() {
        assert_eq!(encode("one\r\ntwo\nthree\r", false), "one\rtwo\rthree\r");
        assert_eq!(encode("one\ntwo", true), "\x1b[200~one\rtwo\x1b[201~");
        // The markers in the text go, also one that dropping another joins up.
        for text in ["a\x1b[201~b\x1b[200~c", "ab\x1b[20\x1b[201~1~c"] {
            assert_eq!(encode(text, false), "abc", "{text:?}");
            assert_eq!(encode(text, true), "\x1b[200~abc\x1b[201~", "{text:?}");
        }
    }

    #[test]
    fn a_break_at_the_end_begins_no_line() {
        assert_eq!(lines("one\rtwo"), ["one", "two"]);
        assert_eq!(lines("ls\r"), ["ls"]);
        assert_eq!(lines("one\r\rtwo\r"), ["one", "", "two"]);
    }
}
