//! Scrolling the Device Shell (headless, over the Shells of `device_shell_input`): how many lines it
//! keeps, and the wheel in a full-screen program
//! (`.scratch/device-shell-stability/issues/18-*.md`, `19-*.md`).

use crate::device_shell_input::{Played, settings_and_back, settle, shows, start_shell, until};
use log_core::device::ShellEnd;
use nsh_core::geometry::{Points, point};
use nsh_testing::Headless;

/// The height of a row of the Terminal.
const ROW: f32 = 18.0;

/// What Copy all of the right-click menu gives.
fn copy_all(app: &mut Headless) -> String {
    app.set_clipboard(None);
    app.right_click("id:dev-shell").unwrap();
    until(app, "the menu", |a| shows(a, "id:dev-shell-copy"));
    app.press("id:dev-shell-copy").unwrap();
    until(app, "copied", |a| a.screen().clipboard().is_some());
    app.screen().clipboard().unwrap().to_string()
}

/// Turns the wheel by `rows` rows (down when positive): what the Shell got.
fn wheel(app: &mut Headless, played: &Played, rows: f32) -> String {
    let before = played.got(0).len();
    app.wheel("id:dev-shell", point(Points(0.0), Points(rows * ROW))).unwrap();
    settle(app, 150);
    played.got(0)[before..].to_string()
}

#[test]
fn thousands_of_lines_are_kept_also_when_the_terminal_is_made_again() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    // 100 bytes each, as a line of a log.
    let lines: String = (0..5000).map(|i| format!("\r\nline-{i:05} {}", "x".repeat(87))).collect();
    played.print(0, &lines);
    until(&mut app, "printed", |a| a.screen().texts().iter().any(|t| t.contains("line-04999")));
    let all = copy_all(&mut app);
    assert!(all.contains("line-00000 ") && all.contains("line-04999 "), "{} bytes", all.len());

    settings_and_back(&mut app);
    until(&mut app, "drawn again", |a| a.screen().texts().iter().any(|t| t.contains("line-04999")));
    let again = copy_all(&mut app);
    assert!(again.contains("line-00000 ") && again.contains("line-04999 "), "{} bytes", again.len());
}

#[test]
fn the_wheel_goes_to_a_full_screen_program_as_arrows() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    let lines: String = (0..200).map(|i| format!("\r\nline-{i}")).collect();
    played.print(0, &lines);
    settle(&mut app, 300);
    let last = |a: &Headless| a.screen().texts().iter().any(|t| t.contains("line-199"));
    assert!(last(&app));

    // ---- The normal screen: the lines scroll, and nothing is sent.
    assert_eq!(wheel(&mut app, &played, -100.0), "");
    assert!(!last(&app), "scrolled up");
    assert_eq!(wheel(&mut app, &played, 200.0), "");
    assert!(last(&app), "back at the end");

    // ---- `less`: arrows, in the cursor mode it asked for.
    played.print(0, "\x1b[?1049h\x1b[Hfull-screen");
    settle(&mut app, 300);
    assert_eq!(wheel(&mut app, &played, 3.0), "\x1b[B\x1b[B\x1b[B");
    assert_eq!(wheel(&mut app, &played, -2.0), "\x1b[A\x1b[A");
    played.print(0, "\x1b[?1h");
    settle(&mut app, 200);
    assert_eq!(wheel(&mut app, &played, -1.0), "\x1bOA");
    // Half a row, then the other half.
    assert_eq!(wheel(&mut app, &played, 0.5), "");
    assert_eq!(wheel(&mut app, &played, 0.5), "\x1bOB");

    // ---- It ends: the lines scroll again.
    played.print(0, "\x1b[?1l\x1b[?1049l");
    settle(&mut app, 300);
    assert_eq!(wheel(&mut app, &played, -100.0), "");
    assert!(!last(&app), "scrolled up again");

    // ---- With no Shell nothing is sent, now or later.
    played.print(0, "\x1b[?1049h");
    settle(&mut app, 200);
    played.end(0, ShellEnd::Exited { status: Some(0), signal: None });
    settle(&mut app, 300);
    assert_eq!(wheel(&mut app, &played, 3.0), "");
}
