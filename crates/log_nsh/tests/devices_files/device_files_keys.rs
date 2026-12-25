//! Which of the Shell and Device Files has the keyboard (`.scratch/coding-guides-review-2026-12-25` ticket 07):
//! the one pressed last. On macOS a press moves no focus, so the list takes the keyboard from the Shell itself:
//! what was typed after a press on a file went to the Device's shell.
//! Headless (`nsh-testing`), over a `FakeRemote`, whose Shell echoes what it gets.

use crate::device_files_many::open_on;
use nsh_core::platform::Os;
use nsh_testing::Headless;
use std::time::Duration;

const PROMPT: &str = "deploy@prod-2:~$";

fn settle(app: &mut Headless) {
    app.wait(Duration::from_millis(300)).unwrap();
}

/// What stands after the Shell's prompt.
fn in_shell(app: &Headless) -> String {
    let line = app.screen().texts().iter().find_map(|t| t.strip_prefix(PROMPT).map(str::to_string));
    line.unwrap_or_else(|| panic!("no prompt: {:?}", app.screen().texts())).trim().to_string()
}

fn says(app: &Headless, part: &str) -> bool {
    app.screen().texts().iter().any(|t| t.contains(part))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn a_press_moves_the_keyboard(os: Os, tag: &str) {
    let _serial = crate::serial();
    let (mut app, _fake, root) = open_on(tag, os);
    // Connected: the Shell has the keyboard.
    app.press_key("a").unwrap();
    settle(&mut app);
    assert_eq!(in_shell(&app), "a", "typed in the Shell");

    // ---- A press on a row: a letter, ↓ and F2 are the list's.
    app.press("id:dev-file-d000").unwrap();
    app.press_key("f").unwrap();
    settle(&mut app);
    assert!(says(&app, "1 selected: f0000.log"), "type-ahead: {:?}", app.screen().texts());
    app.press_key("down").unwrap();
    settle(&mut app);
    assert!(says(&app, "1 selected: f0001.log"), "down: {:?}", app.screen().texts());
    app.press_key("f2").unwrap();
    settle(&mut app);
    assert!(shows(&app, "id:dev-rename-name"), "F2 renames");
    // A press in the name being typed does not end it.
    app.press("id:dev-rename-name").unwrap();
    settle(&mut app);
    assert!(shows(&app, "id:dev-rename-name"), "the name is still typed");
    app.press_key("escape").unwrap();
    settle(&mut app);
    assert_eq!(in_shell(&app), "a", "the Shell got none of it");

    // ---- Back in the Shell: it has the keyboard, the list nothing.
    let line = app.screen().texts().iter().find(|t| t.starts_with(PROMPT)).map(|t| t.to_string()).unwrap();
    app.press(&line).unwrap();
    app.press_key("b").unwrap();
    settle(&mut app);
    assert_eq!(in_shell(&app), "ab", "typed in the Shell again");
    assert!(says(&app, "1 selected: f0001.log"), "the selection stays");

    // ---- The Filter's field gives the keyboard to a row pressed too.
    app.press("id:dev-files-filter-toggle").unwrap();
    settle(&mut app);
    app.type_text("id:dev-files-filter", "f00").unwrap();
    settle(&mut app);
    app.press("id:dev-file-f0001.log").unwrap();
    app.press_key("down").unwrap();
    settle(&mut app);
    assert!(says(&app, "1 selected: f0002.log"), "down from the Filter: {:?}", app.screen().texts());
    assert_eq!(app.screen().input_text("id:dev-files-filter").unwrap().map(|t| t.to_string()).as_deref(), Some("f00"));
    assert_eq!(in_shell(&app), "ab");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_press_moves_the_keyboard_on_macos() {
    a_press_moves_the_keyboard(Os::MacOs, "keys_mac");
}

#[test]
fn a_press_moves_the_keyboard_on_windows() {
    a_press_moves_the_keyboard(Os::Windows, "keys_win");
}
