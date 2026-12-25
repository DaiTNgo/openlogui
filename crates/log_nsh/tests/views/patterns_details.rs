//! The details of a pattern beside the Patterns list (headless, `nsh-testing`; ticket
//! patterns-ux/03): opened by a row and by a chip, the wildcards in their three groups, Focus on a
//! value and Stop, Hide then Undo, and a pattern changed while values are read. Its own test
//! binary's config (the open path is one per process).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

/// Three patterns: `job ∅ worker ∅ done code ∅` (4 lines: a time different on every line, a worker
/// alpha three times and beta once, always 502), `heartbeat ok` (3) and `session ∅ closed` (2).
fn log_text() -> String {
    let mut s = String::new();
    let mut at = 0;
    let mut line = |msg: &str| {
        at += 1;
        s.push_str(&format!("2026-12-08 10:00:{:02}.000 INFO api {msg}\n", at));
    };
    line("job 11ms worker alpha done code 502");
    line("heartbeat ok");
    line("job 12ms worker alpha done code 502");
    line("session 71 closed");
    line("heartbeat ok");
    line("job 13ms worker beta done code 502");
    line("heartbeat ok");
    line("session 72 closed");
    line("job 14ms worker alpha done code 502");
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

fn top(app: &Headless, sel: &str) -> f32 {
    app.screen().layout(sel).unwrap().unwrap_or_else(|| panic!("{sel} is not shown: {:?}", texts(app))).bounds.origin.y.0
}

fn start(log: &Path) -> Headless {
    log_nsh::set_open_path(Some(log.to_path_buf()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    assert!(bar_says(&app, "9 lines"), "{:?}", texts(&app));
    app
}

#[test]
fn the_details_of_a_pattern() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_details_{}", std::process::id()));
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
    assert!(shows(&app, "id:patterns-row-2") && !shows(&app, "id:patterns-details"), "{:?}", texts(&app));

    // A row opens the details; the groups are Varied (∅2), Same (∅3), Different (∅1).
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-details") && shows(&app, "id:patterns-details-chart") && shows(&app, "id:patterns-values"), "{:?}", texts(&app));
    let (varied, same, different) = (top(&app, "id:patterns-values-slot-1"), top(&app, "id:patterns-values-slot-2"), top(&app, "id:patterns-values-slot-0"));
    assert!(varied < same && same < different, "{varied} {same} {different}");
    assert!(shows(&app, "id:patterns-value-1-0") && shows(&app, "id:patterns-value-1-1") && !shows(&app, "id:patterns-value-0-0"), "{:?}", texts(&app));
    assert!(has(&app, "75%") && has(&app, "always") && has(&app, "different on every line, first"), "{:?}", texts(&app));

    // A value pressed: the Focus is on it, the details stay (no Focus Tab over them), and the toast says what.
    app.press("id:patterns-value-1-0").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    assert!(shows(&app, "id:patterns-value-on-1-0"), "{:?}", texts(&app));
    assert!(has(&app, "Focus on after worker = alpha"), "{:?}", texts(&app));
    app.press("id:patterns-value-1-0").unwrap();
    settle(&mut app, 800);
    assert!(!shows(&app, "id:patterns-value-on-1-0") && has(&app, "Stopped focusing on after worker = alpha"), "{:?}", texts(&app));

    // After a press of the pointer the details have the keyboard: Esc closes them.
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);

    // × closes and gives the keyboard to the list; the arrows do not open the details.
    app.press("id:patterns-details-close").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    app.press_key("down").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:patterns-details"), "{:?}", texts(&app));

    // A chip opens them; ↓ changes the pattern they show, ↑ goes back. Esc with the keyboard in the list
    // is not theirs.
    app.press("id:patterns-chip-0-1").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-details") && shows(&app, "id:patterns-value-1-0"), "{:?}", texts(&app));
    app.press_key("down").unwrap();
    settle(&mut app, 800);
    assert!(has(&app, "This pattern has no ∅: every line says the same."), "{:?}", texts(&app));
    app.press_key("up").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-value-1-0"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:patterns-details"), "{:?}", texts(&app));

    // Another pattern before the values are there: only its own come.
    app.press("id:patterns-details-close").unwrap();
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 50);
    app.press("id:patterns-row-2").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-values-slot-0") && !shows(&app, "id:patterns-values-slot-1"), "{:?}", texts(&app));

    // Hide from the details: they close, the lines go, and Undo brings the row back.
    app.press("id:patterns-row-1").unwrap();
    settle(&mut app, 800);
    app.press("id:patterns-details-hide").unwrap();
    settle(&mut app, 1800);
    assert!(has(&app, "2 patterns in 6 lines") && !shows(&app, "id:patterns-details") && !shows(&app, "id:patterns-row-2"), "{:?}", texts(&app));
    app.press_key("mod+z").unwrap();
    settle(&mut app, 1800);
    assert!(has(&app, "3 patterns in 9 lines") && shows(&app, "id:patterns-row-2"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
