//! "Re-sort" in the Patterns list (headless, `nsh-testing`; ticket
//! `patterns-ux/01`): while the pointer holds an order that is no longer the
//! sorted one, the chip is drawn over the list, so a press on it reaches it.
//! The counts change under the pointer here by an Undo of a Focus condition.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

fn log_text() -> String {
    ["heartbeat ok", "connection to db1 lost", "heartbeat ok", "connection to db2 lost", "heartbeat ok"]
        .iter()
        .enumerate()
        .map(|(i, m)| format!("2026-12-08 10:00:{:02}.000 INFO api {m}\n", i + 1))
        .collect()
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn summary(app: &Headless) -> String {
    texts(app).into_iter().find(|t| t.contains("patterns in ") || t.contains("pattern in ")).unwrap_or_default()
}

fn start(log: &Path) -> Headless {
    log_nsh::set_open_path(Some(log.to_path_buf()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app
}

/// Focus on the pattern Find leaves alone in the list; the Patterns tab is opened again after.
fn focus_on(app: &mut Headless, find: &str) {
    app.type_text("id:patterns-find", find).unwrap();
    settle(app, 200);
    app.right_click("id:patterns-row-0").unwrap();
    settle(app, 150);
    app.choose_menu_item("Focus on pattern").unwrap();
    settle(app, 800);
    app.press("id:bv-tab-pat").unwrap();
    settle(app, 600);
}

#[test]
fn re_sort_is_over_the_list_and_takes_a_press() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_resort_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, log_text()).unwrap();
    // SAFETY: set before the engine starts, under the binary's `serial()` lock.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut app = start(&log);

    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 1200);
    focus_on(&mut app, "connection");
    focus_on(&mut app, "heartbeat");
    app.press("id:patterns-over-focus").unwrap();
    settle(&mut app, 800);
    assert!(summary(&app).starts_with("2 patterns in 5 lines"), "{:?}", texts(&app));

    // The pointer holds the order; the heartbeat lines then leave the Focus.
    app.hover("id:patterns-list").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-resort"), "nothing changed yet: {:?}", texts(&app));
    app.press_key("mod+z").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-resort"), "{:?}", texts(&app));

    // `press` fails when another view is drawn over the one it names.
    app.press("id:patterns-resort").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-resort"), "{:?}", texts(&app));
}
