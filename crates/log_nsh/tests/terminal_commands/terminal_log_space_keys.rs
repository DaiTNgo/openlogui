//! Which Ctrl keys the Log Terminal gives to the app off macOS, as VS Code's terminal panel does
//! (ADR 0053, amendment 2026-12-25; headless `nsh-testing`). The window's keys are those of Windows,
//! the shell is this computer's, so Unix only.

#![cfg(unix)]

use log_core::device::{self, FakeRemote};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 15 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..300 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// Types `text` in the panel's screen, then presses `key` there.
fn type_then(app: &mut Headless, text: &str, key: &str) {
    app.type_text("id:log-terminal-screen", text).unwrap();
    settle(app, 200);
    app.press_key(key).unwrap();
    settle(app, 300);
}

#[test]
fn on_windows_ctrl_j_f_and_p_are_the_apps_and_ctrl_w_the_shells() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("cfg")).unwrap();
    // SAFETY: under `serial()`, before the engine starts.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.path().join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.path().join("downloads"));
    }
    device::set_remote(FakeRemote::new() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::Windows, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 200);
    app.press("id:pk-terminal").unwrap();
    until(&mut app, "the shell is up", |a| shows(a, "id:log-terminal-screen") && !has(a, "Starting the shell…"));
    settle(&mut app, 600);

    // Ctrl+W deletes a word at the prompt, and the tab stays.
    type_then(&mut app, "echo aaa bbb", "ctrl+w");
    type_then(&mut app, "ccc", "enter");
    until(&mut app, "the line without the word", |a| has(a, "aaa ccc"));

    // Ctrl+J shows and hides the Bottom View; the shell gets no line break.
    let open = shows(&app, "id:focus");
    type_then(&mut app, "echo ddd", "ctrl+j");
    assert_eq!(shows(&app, "id:focus"), !open, "Ctrl+J: {:?}", texts(&app));
    assert!(!has(&app, "ddd"), "the line did not run: {:?}", texts(&app));
    type_then(&mut app, " ", "ctrl+j");
    assert_eq!(shows(&app, "id:focus"), open, "Ctrl+J again");

    // Ctrl+C is the shell's: it drops the line.
    type_then(&mut app, " ", "ctrl+c");
    type_then(&mut app, "echo eee", "enter");
    until(&mut app, "a line of its own", |a| has(a, "eee"));

    // Ctrl+F: the keyboard goes to Search.
    type_then(&mut app, " ", "ctrl+f");
    app.press_key("x").unwrap();
    settle(&mut app, 200);
    assert_eq!(app.screen().input_text("id:search").unwrap(), Some("x"), "Ctrl+F");

    // Ctrl+P: the Open picker.
    type_then(&mut app, " ", "ctrl+p");
    assert!(shows(&app, "id:pk-input"), "Ctrl+P: {:?}", texts(&app));
}
