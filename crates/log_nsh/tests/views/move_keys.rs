//! The keys that move the current line of the Main View (headless, `nsh-testing`;
//! keyboard-scroll/01): ↑↓, Page Up / Down, Home / End and ⌘↑ / ⌘↓ (Ctrl+Home / Ctrl+End
//! off macOS), the two ends of the file, with a Filter on, and not while a field is typed in; and
//! through the lines of a Focus Tab, also in a window of its own (keyboard-scroll/02).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::time::Duration;

const LINES: usize = 300;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

/// The current line's number, as the status bar says it ("3 of 300").
fn current(app: &Headless) -> Option<usize> {
    let of = format!(" of {LINES}");
    app.screen().texts().iter().find_map(|t| t.strip_suffix(&of)?.parse().ok())
}

fn press(app: &mut Headless, key: &str) -> Option<usize> {
    app.press_key(key).unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    current(app)
}

fn until(app: &mut Headless, what: &str, done: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if done(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{what}: {:?}", texts(app));
}

/// The app on a file of `LINES` lines, one in ten an ERROR, with a config folder of its own.
fn app(os: Os, tag: &str) -> (Headless, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_move_keys_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("api.log");
    let log: String = (0..LINES).map(|i| format!("2026-12-08 10:{:02}:{:02}.000 {} api request {i}\n", i / 60, i % 60, if i % 10 == 0 { "ERROR" } else { "INFO" })).collect();
    std::fs::write(&path, log).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "the file reads", |a| a.screen().count(&format!("label:{LINES} lines")).unwrap_or(0) > 0);
    app.wait(Duration::from_millis(300)).unwrap();
    (app, root)
}

#[test]
fn each_key_moves_the_current_line_and_brings_it_into_sight() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "keys");

    // With no current line ↓ takes the first line in sight.
    assert_eq!(press(&mut app, "down"), Some(1));
    assert_eq!(press(&mut app, "down"), Some(2));
    assert_eq!(press(&mut app, "up"), Some(1));
    assert_eq!(press(&mut app, "up"), Some(1), "the first line stops it");

    let paged = press(&mut app, "pagedown").unwrap();
    assert!((10..80).contains(&paged), "a page: {paged}");
    let back = press(&mut app, "pageup").unwrap();
    assert!(back <= 3, "a page back: {back}");

    for (first, last) in [("home", "end"), ("mod+up", "mod+down")] {
        assert_eq!(press(&mut app, last), Some(LINES), "{last}");
        assert!(shows(&app, &format!("row-{}", LINES - 1)), "{last}: in sight");
        assert_eq!(press(&mut app, "down"), Some(LINES), "the last line stops it");
        assert_eq!(press(&mut app, first), Some(1), "{first}");
        assert!(shows(&app, "row-0"), "{first}: in sight");
    }

    // ↓ held past what shows: the list comes along.
    for _ in 0..60 {
        app.press_key("down").unwrap();
        app.wait(Duration::from_millis(30)).unwrap();
    }
    app.wait(Duration::from_millis(200)).unwrap();
    assert_eq!(current(&app), Some(61));
    assert!(shows(&app, "row-60"), "in sight");

    // A Filter narrows the Focus only: the keys go through every line of the Main View.
    if !shows(&app, "fcol-level") {
        app.press("id:panel-filter").unwrap();
    }
    until(&mut app, "the Filter panel", |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "its values", |a| shows(a, "fval-level-error"));
    app.press("id:fval-level-error").unwrap();
    app.wait(Duration::from_millis(500)).unwrap();
    // A press on a line gives the Main View the keys back.
    app.press("id:msg-60").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    assert_eq!(press(&mut app, "down"), Some(61));

    // In the Search field the keys are the field's.
    press(&mut app, "mod+f");
    for key in ["up", "pageup", "home", "end"] {
        assert_eq!(press(&mut app, key), Some(61), "{key} in the Search field");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn in_a_focus_tab_the_keys_go_through_the_lines_it_lists() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "focus");
    if !shows(&app, "fcol-level") {
        app.press("id:panel-filter").unwrap();
    }
    until(&mut app, "the Filter panel", |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "its values", |a| shows(a, "fval-level-error"));
    app.press("id:fval-level-error").unwrap();
    // Every tenth line is an ERROR: lines 1, 11, …, 291. The tab opens at its end.
    if !shows(&app, "fp-find") {
        app.press("id:bottom-view").unwrap();
    }
    until(&mut app, "the Focus Tab lists", |a| shows(a, "fp-msg-41"));
    app.wait(Duration::from_millis(300)).unwrap();

    app.press("id:fp-msg-41").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    assert_eq!(current(&app), Some(41));
    assert_eq!(press(&mut app, "down"), Some(51), "the next listed line");
    assert!(shows(&app, "row-50"), "the Main View shows it");
    assert_eq!(press(&mut app, "up"), Some(41));
    assert_eq!(press(&mut app, "home"), Some(1));
    assert!(shows(&app, "fp-row-1"), "in sight in the tab");
    let paged = press(&mut app, "pagedown").unwrap();
    assert!(paged > 11 && paged % 10 == 1, "a page of listed lines: {paged}");
    assert_eq!(press(&mut app, "end"), Some(291));
    assert!(shows(&app, "fp-row-291"), "in sight in the tab");
    assert_eq!(press(&mut app, "down"), Some(291), "the last listed line stops it");
    assert_eq!(press(&mut app, "home"), Some(1));
    assert!(shows(&app, "fp-row-1"), "in sight in the tab");

    // A press on a line of the Main View gives it the keys.
    app.press("id:msg-4").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    assert_eq!(press(&mut app, "down"), Some(5));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_focus_tab_in_its_own_window_takes_the_keys() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::MacOs, "window");
    if !shows(&app, "fcol-level") {
        app.press("id:panel-filter").unwrap();
    }
    until(&mut app, "the Filter panel", |a| shows(a, "fcol-level"));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "its values", |a| shows(a, "fval-level-error"));
    app.press("id:fval-level-error").unwrap();
    if !shows(&app, "fp-find") {
        app.press("id:bottom-view").unwrap();
    }
    until(&mut app, "the Focus Tab lists", |a| shows(a, "fp-msg-41"));
    app.right_click("id:focus-tab-1").unwrap();
    app.wait(Duration::from_millis(100)).unwrap();
    app.choose_menu_item("Open in new window").unwrap();
    until(&mut app, "its window", |a| shows(a, "window-fp") && shows(a, "fp-msg-291"));
    app.wait(Duration::from_millis(300)).unwrap();

    app.press("id:fp-msg-281").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    assert_eq!(press(&mut app, "down"), Some(291));
    assert_eq!(press(&mut app, "up"), Some(281));
    let _ = std::fs::remove_dir_all(&root);
}

// The Keymap's defaults are those of the system it is built for, whatever the headless one says.
#[cfg(not(target_os = "macos"))]
#[test]
fn off_macos_control_home_and_end_are_the_ends() {
    let _serial = crate::serial();
    let (mut app, root) = app(Os::Windows, "windows");
    assert_eq!(press(&mut app, "mod+end"), Some(LINES));
    assert_eq!(press(&mut app, "mod+home"), Some(1));
    assert_eq!(press(&mut app, "end"), Some(LINES));
    assert_eq!(press(&mut app, "home"), Some(1));
    let _ = std::fs::remove_dir_all(&root);
}
