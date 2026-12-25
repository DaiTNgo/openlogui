//! Which Ctrl keys the Device Shell gives to the app off macOS, as VS Code does (ADR 0053, amendment
//! 2026-12-25; headless, over the Shells of `device_shell_input`).

use crate::device_shell_input::{Played, settle, shows, start_shell, start_shell_on, until};
use nsh_core::platform::Os;
use nsh_testing::Headless;

/// Presses `key` with the keyboard in the Shell; what the Shell got for it.
fn press(app: &mut Headless, played: &Played, key: &str) -> String {
    // Typing gives the Shell the keyboard.
    app.type_text("id:dev-shell", "x").unwrap();
    settle(app, 200);
    let before = played.got(0).len();
    app.press_key(key).unwrap();
    settle(app, 300);
    played.got(0)[before..].to_string()
}

#[test]
fn on_windows_ctrl_p_and_ctrl_w_are_the_apps_and_the_rest_the_shells() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell_on(root.path(), Os::Windows);
    // Ctrl+J and Ctrl+F would do nothing on a Device's tab, so they are the Shell's here.
    for (key, sent) in [("ctrl+c", "\x03"), ("ctrl+d", "\x04"), ("ctrl+r", "\x12"), ("ctrl+l", "\x0c"), ("ctrl+z", "\x1a"), ("ctrl+b", "\x02"), ("ctrl+k", "\x0b"), ("ctrl+g", "\x07"), ("ctrl+o", "\x0f"), ("ctrl+j", "\x0a"), ("ctrl+f", "\x06")] {
        assert_eq!(press(&mut app, &played, key), sent, "{key}");
    }
    assert_eq!(press(&mut app, &played, "ctrl+p"), "", "Ctrl+P is not sent");
    assert!(shows(&app, "id:pk-input"), "Ctrl+P opens the picker");
    app.press_key("escape").unwrap();
    until(&mut app, "the picker gone", |a| !shows(a, "id:pk-input"));
    assert_eq!(press(&mut app, &played, "ctrl+w"), "", "Ctrl+W is not sent");
    until(&mut app, "Ctrl+W closes the tab", |a| !shows(a, "id:dev-shell"));
}

#[test]
fn on_windows_the_key_the_user_chose_is_the_apps() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("cfg")).unwrap();
    std::fs::write(root.path().join("cfg/keymap.json"), r#"{"shortcuts":{"log_space.new":["cmd-y"]}}"#).unwrap();
    let (mut app, played) = start_shell_on(root.path(), Os::Windows);
    assert_eq!(press(&mut app, &played, "ctrl+p"), "\x10", "no longer the app's");
    assert!(!shows(&app, "id:pk-input"));
    assert_eq!(press(&mut app, &played, "ctrl+y"), "");
    assert!(shows(&app, "id:pk-input"), "Ctrl+Y opens the picker");
}

#[test]
fn on_macos_every_control_key_is_the_shells() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, played) = start_shell(root.path());
    for (key, sent) in [("ctrl+p", "\x10"), ("ctrl+w", "\x17"), ("ctrl+j", "\x0a"), ("ctrl+f", "\x06")] {
        assert_eq!(press(&mut app, &played, key), sent, "{key}");
    }
    assert_eq!(press(&mut app, &played, "mod+p"), "");
    assert!(shows(&app, "id:pk-input"), "⌘P opens the picker, as before");
}
