//! The Patterns list's row hover and `∅` chips (headless, `nsh-testing`;
//! change `line-patterns`, tasks 4.2 and 4.2a): hovering a pattern shows its
//! first line as stored, and pressing a `∅` chip opens the values behind that
//! wildcard. Its own test binary: the config folder and the open path are per
//! process.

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

/// The first line of each of the three patterns, as the file has it.
const FIRST_LINES: [&str; 3] = [
    "2026-12-08 10:00:01.000 INFO api request id=17 took 120 ms",
    "2026-12-08 10:00:02.000 INFO api heartbeat ok",
    "2026-12-08 10:00:04.000 ERROR api connection to db1 lost",
];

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
fn the_row_hover_and_the_chips() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_hover_{}", std::process::id()));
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
    assert!(shows(&app, "id:patterns-row-0") && shows(&app, "id:patterns-row-2"), "{:?}", texts(&app));

    // Hovering a row shows its pattern's first line as stored, whole; the three rows say the three first lines.
    let mut seen = Vec::new();
    for i in 0..3 {
        app.hover(&format!("id:patterns-row-{i}")).unwrap();
        let mut found = None;
        for _ in 0..40 {
            settle(&mut app, 100);
            found = FIRST_LINES.iter().find(|l| has(&app, l)).copied();
            if found.is_some() {
                break;
            }
        }
        let found = found.unwrap_or_else(|| panic!("row {i}: no first line in {:?}", texts(&app)));
        seen.push(found);
        // The row keeps its place: the next row is still where it was.
        assert!(shows(&app, &format!("id:patterns-row-{}", i + 1)) || i == 2, "{:?}", texts(&app));
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3, "each pattern shows its own first line: {seen:?}");

    // A `∅` chip opens the values behind that wildcard: the connection pattern's ∅ is db1 and db2.
    app.hover("id:bottom-view").unwrap();
    settle(&mut app, 300);
    let row = (0..3).find(|i| shows(&app, &format!("id:patterns-chip-{i}-0"))).unwrap_or_else(|| panic!("no chip: {:?}", texts(&app)));
    assert!(!shows(&app, "id:patterns-values"), "the values are read on request: {:?}", texts(&app));
    app.press(&format!("id:patterns-chip-{row}-0")).unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-values"), "{:?}", texts(&app));
    assert!(shows(&app, "id:patterns-values-slot-0") && has(&app, "∅ 1"), "{:?}", texts(&app));
    assert!(shows(&app, "id:patterns-value-0-0"), "the first value of the wildcard: {:?}", texts(&app));

    // Another chip of a pattern with two (the request's id and time) marks its wildcard without reading again.
    if let Some(two) = (0..3).find(|i| shows(&app, &format!("id:patterns-chip-{i}-1"))) {
        app.press(&format!("id:patterns-chip-{two}-1")).unwrap();
        settle(&mut app, 800);
        assert!(shows(&app, "id:patterns-values-slot-1"), "{:?}", texts(&app));
    }

    app.press("id:patterns-values-close").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "id:patterns-values"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
