//! Hide pattern (headless, `nsh-testing`; change `line-patterns`, tasks 6.1, 6.3
//! and 4.4): a pattern put in the Scope drops its lines when they are read, the
//! Scope chip counts it, the Scope panel's Patterns card and the Patterns group's
//! "Hidden by the Scope" section list it, and Undo / Show again bring it back. Its
//! own test binary: the config folder and the open path are per process.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn log_text() -> String {
    let mut s = String::new();
    let mut at = 0;
    let mut line = |level: &str, msg: &str| {
        at += 1;
        s.push_str(&format!("2026-12-08 10:00:{:02}.000 {level} api {msg}\n", at));
    };
    line("INFO", "request id=17 took 120 ms");
    line("INFO", "heartbeat ok");
    line("INFO", "request id=18 took 80 ms");
    line("ERROR", "connection to db1 lost");
    line("INFO", "heartbeat ok");
    line("INFO", "request id=19 took 95 ms");
    line("ERROR", "connection to db2 lost");
    line("INFO", "heartbeat ok");
    s
}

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

fn start(log: &Path) -> Headless {
    log_nsh::set_open_path(Some(log.to_path_buf()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "8 lines"), "{:?}", texts(&app));
    app
}

#[test]
fn hide_pattern_writes_the_scope() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_scope_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, log_text()).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut app = start(&log);

    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 1200);
    assert!(shows(&app, "id:patterns-row-2") && !shows(&app, "id:patterns-hidden"), "three patterns, none hidden: {:?}", texts(&app));

    // Find the heartbeat pattern, hide it: its three lines are dropped when the file is read again.
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Hide pattern").unwrap();
    settle(&mut app, 1800);
    assert!(bar_says(&app, "5 lines"), "the Main View keeps 5 of 8 lines: {:?}", texts(&app));
    assert!(texts(&app).iter().any(|t| t.starts_with("Scope · 1")), "the Scope chip counts it: {:?}", texts(&app));
    app.clear("id:patterns-find").unwrap();
    settle(&mut app, 600);
    assert!(shows(&app, "id:patterns-row-1") && !shows(&app, "id:patterns-row-2"), "two patterns are left: {:?}", texts(&app));
    assert!(!has(&app, "api heartbeat ok"), "no heartbeat line is left: {:?}", texts(&app));

    // "Hidden by the Scope (1)": folded; open, it lists the template with Show again and no count.
    assert!(has(&app, "Hidden by the Scope (1)"), "{:?}", texts(&app));
    app.press("id:patterns-hidden").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:patterns-hidden-0") && has(&app, "api heartbeat ok") && shows(&app, "id:patterns-hidden-show-0"), "{:?}", texts(&app));

    // The Scope panel has a Patterns card with the same condition; its × shows it again.
    app.press("id:panel-scope").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:scope-pattern-0") && shows(&app, "id:scope-pattern-remove-0"), "{:?}", texts(&app));

    // One Undo step takes the condition away and the lines come back.
    app.press_key("mod+z").unwrap();
    settle(&mut app, 1800);
    assert!(bar_says(&app, "8 lines") && !shows(&app, "id:scope-pattern-0") && !shows(&app, "id:patterns-hidden"), "{:?}", texts(&app));
    assert!(shows(&app, "id:patterns-row-2"), "the three patterns are back: {:?}", texts(&app));

    // Hide again, then Show again from the Scope card.
    app.type_text("id:patterns-find", "connection").unwrap();
    settle(&mut app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(&mut app, 150);
    app.choose_menu_item("Hide pattern").unwrap();
    settle(&mut app, 1800);
    assert!(bar_says(&app, "6 lines") && shows(&app, "id:scope-pattern-0"), "{:?}", texts(&app));
    app.press("id:scope-pattern-remove-0").unwrap();
    settle(&mut app, 1800);
    assert!(bar_says(&app, "8 lines") && !shows(&app, "id:scope-pattern-0"), "{:?}", texts(&app));
}
