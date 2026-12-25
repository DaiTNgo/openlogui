//! No empty columns in the Patterns list (headless, `nsh-testing`; ticket patterns-ux/08): a log with
//! times and levels, one with neither, and one with levels only.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn press(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap_or_else(|e| panic!("{id}: {e}"));
    settle(app, 300);
}

/// The Patterns group of a log of `lines`, open in a window 1700 wide.
fn open(name: &str, lines: &[&str]) -> (Headless, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_columns_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1700.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    press(&mut app, "bottom-view");
    press(&mut app, "bv-tab-pat");
    settle(&mut app, 1500);
    assert!(shows(&app, "patterns-row-0"), "{:?}", texts(&app));
    (app, root)
}

/// Makes the group `target` wide by the window's width.
fn group_width(app: &mut Headless, target: f32) {
    let mut window = 1700.0;
    for _ in 0..6 {
        let now = app.screen().layout("id:patterns-parts").unwrap().unwrap().bounds.size.width.0;
        if (now - target).abs() < 0.5 {
            return;
        }
        window += target - now;
        app.set_viewport(Size { width: Points(window), height: Points(900.0) }).unwrap();
        settle(app, 300);
    }
    panic!("the group does not get {target} wide");
}

#[test]
fn a_log_with_times_and_levels_keeps_its_columns() {
    let _serial = crate::serial();
    let (mut app, root) = open(
        "both",
        &["2026-12-08 10:00:01.000 INFO api heartbeat ok", "2026-12-08 10:00:02.000 ERROR api connection refused", "2026-12-08 10:00:03.000 INFO api heartbeat ok"],
    );
    for id in ["patterns-sort-level", "patterns-sort-first", "patterns-sort-last", "patterns-level", "patterns-since-menu"] {
        assert!(shows(&app, id), "{id}");
    }
    assert!(!shows(&app, "patterns-missing") && has(&app, "When"), "{:?}", texts(&app));

    // Beside the details, a list narrower than 660 has no First and Last; under them it has.
    press(&mut app, "patterns-row-0");
    for (width, ends) in [(1300.0, true), (900.0, false), (500.0, true)] {
        group_width(&mut app, width);
        assert_eq!((shows(&app, "patterns-sort-first"), shows(&app, "patterns-sort-last")), (ends, ends), "at {width}");
        assert!(shows(&app, "patterns-sort-level") && shows(&app, "patterns-since-menu"), "at {width}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_log_with_neither_has_one_line_that_closes() {
    let _serial = crate::serial();
    let (mut app, root) = open("neither", &["worker started", "queue drained", "worker started"]);
    for id in ["patterns-sort-level", "patterns-sort-first", "patterns-sort-last", "patterns-level", "patterns-since-menu", "patterns-missing-format"] {
        assert!(!shows(&app, id), "{id}");
    }
    assert!(has(&app, "These lines have no time or level of their own."), "{:?}", texts(&app));
    assert!(has(&app, "When, by line"), "{:?}", texts(&app));
    press(&mut app, "patterns-sort");
    assert!(shows(&app, "patterns-sortby-count") && !shows(&app, "patterns-sortby-level") && !shows(&app, "patterns-sortby-first"));
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    press(&mut app, "patterns-row-0");
    settle(&mut app, 500);
    assert!(shows(&app, "patterns-details-by-line"), "{:?}", texts(&app));
    press(&mut app, "patterns-missing-close");
    assert!(!shows(&app, "patterns-missing"));
    // The group drawn again keeps it closed.
    press(&mut app, "fp-bookmarks");
    press(&mut app, "bv-tab-pat");
    settle(&mut app, 1000);
    assert!(shows(&app, "patterns-row-0") && !shows(&app, "patterns-missing"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_log_with_levels_only_keeps_the_level_column() {
    let _serial = crate::serial();
    let (app, root) = open("level", &["INFO api heartbeat ok", "ERROR api connection refused", "INFO api heartbeat ok"]);
    assert!(shows(&app, "patterns-sort-level") && shows(&app, "patterns-level"));
    for id in ["patterns-sort-first", "patterns-sort-last", "patterns-since-menu"] {
        assert!(!shows(&app, id), "{id}");
    }
    assert!(has(&app, "These lines have no time of their own."), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

/// Ticket patterns-ux/10: an OTLP line has the time and level of its records.
#[test]
fn an_otlp_file_has_levels_and_times() {
    let _serial = crate::serial();
    let line = |second: u32, severity: &str| {
        format!(r#"{{"resourceLogs":[{{"scopeLogs":[{{"logRecords":[{{"timeUnixNano":"17659000{second:02}000000000",{severity},"body":{{"stringValue":"heartbeat"}}}}]}}]}}]}}"#)
    };
    let lines = [line(1, r#""severityText":"ERROR""#), line(2, r#""severityText":"ERROR""#), line(3, r#""severityNumber":17"#)];
    let (app, root) = open("otlp", &lines.each_ref().map(String::as_str));
    for id in ["patterns-sort-level", "patterns-sort-first", "patterns-sort-last", "patterns-level", "patterns-since-menu"] {
        assert!(shows(&app, id), "{id}: {:?}", texts(&app));
    }
    assert!(!shows(&app, "patterns-missing") && has(&app, "ERROR") && has(&app, "When"), "{:?}", texts(&app));
    // The pattern is of what the records say, not of the JSON around it.
    assert!(has(&app, "heartbeat") && has(&app, "1 pattern in 3 lines"), "{:?}", texts(&app));
    // 1765900001 is 15:46:41 UTC.
    assert!(texts(&app).iter().any(|t| t.contains("15:46:41")), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
