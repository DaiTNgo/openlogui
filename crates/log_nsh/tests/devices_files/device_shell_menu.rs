//! The right-click menu of the Device Shell: Copy, Paste, Copy all, Clear, New Shell (headless,
//! over the Shells of `device_shell_input`; `.scratch/device-shell-stability/issues/17-*.md`).

use crate::device_shell_input::{Played, paste, settle, shows, start_shell, until};
use log_core::device::{Foreground, ShellEnd};
use nsh_core::geometry::{Point, Points};
use nsh_testing::{DragOptions, Headless};

const COPY: &str = "id:dev-shell-copy-text";
const PASTE: &str = "id:dev-shell-paste";

fn open_menu(app: &mut Headless) {
    app.right_click("id:dev-shell").unwrap();
    until(app, "the menu", |a| shows(a, "id:dev-shell-menu"));
    // Whether the clipboard has text comes a moment later.
    settle(app, 100);
}

fn closed(app: &mut Headless) {
    until(app, "the menu gone", |a| !shows(a, "id:dev-shell-menu"));
}

fn enabled(app: &Headless, sel: &str) -> bool {
    app.screen().enabled(sel).unwrap()
}

/// What the last Shell got since `before`.
fn sent(played: &Played, before: usize) -> String {
    played.got(0)[before..].to_string()
}

#[test]
fn copy_takes_the_selection_and_escape_closes_the_menu() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    played.print(0, "\r\nalpha-one\r\nbeta-two\r\n");
    until(&mut app, "printed", |a| shows(a, "beta-two"));

    // ---- Nothing selected, nothing on the clipboard.
    app.set_clipboard(None);
    open_menu(&mut app);
    assert!(!enabled(&app, COPY) && !enabled(&app, PASTE) && enabled(&app, "id:dev-shell-copy"));
    let before = played.got(0).len();
    app.press_key("escape").unwrap();
    closed(&mut app);
    assert_eq!(sent(&played, before), "", "Esc is the menu's, not the program's");

    // ---- A selection over two lines, kept by the right click.
    app.drag("alpha-one", Point { x: Points(0.0), y: Points(16.0) }, DragOptions::default()).unwrap();
    settle(&mut app, 100);
    open_menu(&mut app);
    assert!(enabled(&app, COPY));
    app.press(COPY).unwrap();
    closed(&mut app);
    until(&mut app, "copied", |a| a.screen().clipboard().is_some());
    let copied = app.screen().clipboard().unwrap().to_string();
    assert!(copied.contains('\n') && "alpha-one\nbeta-two".contains(&copied), "{copied:?}");
}

#[test]
fn paste_sends_what_the_shortcut_sends() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    let text = "one\r\ntwo\x1b[201~\nthree";

    // ---- Bracketed paste on: one piece, with no question.
    played.print(0, "\x1b[?2004h");
    settle(&mut app, 200);
    let before = played.got(0).len();
    paste(&mut app, text);
    let shortcut = sent(&played, before);
    assert_eq!(shortcut, "\x1b[200~one\rtwo\rthree\x1b[201~");
    app.set_clipboard(Some(text.into()));
    open_menu(&mut app);
    assert!(enabled(&app, PASTE));
    let before = played.got(0).len();
    app.press(PASTE).unwrap();
    closed(&mut app);
    until(&mut app, "pasted", |_| !sent(&played, before).is_empty());
    assert_eq!(sent(&played, before), shortcut);

    // ---- Off: the lines would run at once, so it asks as the shortcut does.
    played.print(0, "\x1b[?2004l");
    settle(&mut app, 200);
    let before = played.got(0).len();
    open_menu(&mut app);
    app.press(PASTE).unwrap();
    until(&mut app, "asked", |a| shows(a, "id:dev-paste"));
    assert_eq!(sent(&played, before), "");
    app.press("id:dev-paste-go").unwrap();
    until(&mut app, "pasted", |_| !sent(&played, before).is_empty());
    assert_eq!(sent(&played, before), "one\rtwo\rthree");

    // ---- No Shell: nowhere to paste.
    played.end(0, ShellEnd::Exited { status: Some(0), signal: None });
    settle(&mut app, 300);
    open_menu(&mut app);
    assert!(!enabled(&app, PASTE));
}

#[test]
fn clear_sends_a_running_program_nothing() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    played.print(0, "\r\nleft-here\r\n");
    until(&mut app, "printed", |a| shows(a, "left-here"));
    played.fake.run_in_shells(Foreground::Busy(Some("vim".into())), 0);
    let before = played.got(0).len();
    open_menu(&mut app);
    app.press("id:dev-shell-clear").unwrap();
    settle(&mut app, 400);
    assert_eq!(sent(&played, before), "");
    assert!(shows(&app, "left-here"), "the screen is the program's");

    // ---- At its prompt: an empty screen, and the shell draws a new prompt.
    played.fake.run_in_shells(Foreground::Idle, 0);
    open_menu(&mut app);
    app.press("id:dev-shell-clear").unwrap();
    until(&mut app, "cleared", |a| !shows(a, "left-here"));
    assert_eq!(sent(&played, before), "\x0c");
}
