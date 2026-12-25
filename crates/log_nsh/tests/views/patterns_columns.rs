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
    press(&mut app, "bv-tab-bm");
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

/// Ticket patterns-ux/10: what a row says after its pattern has room of its own before the chart.
#[test]
fn the_place_in_a_pattern_is_beside_the_chart_not_over_it() {
    let _serial = crate::serial();
    let (mut app, root) = open(
        "place",
        &["2026-12-08 10:00:01.000 INFO api card declined for the order of a customer", "2026-12-08 10:00:02.000 INFO api card declined for the order of a customer", "2026-12-08 10:00:03.000 INFO api heartbeat ok"],
    );
    let places = |app: &Headless| texts(app).iter().filter(|t| *t == "1 of 2").count();
    press(&mut app, "patterns-row-0");
    group_width(&mut app, 700.0);
    // The details say it: the row does not say it again.
    assert_eq!((places(&app), shows(&app, "patterns-place")), (1, false), "{:?}", texts(&app));
    press(&mut app, "patterns-details-close");
    group_width(&mut app, 560.0);
    assert_eq!(places(&app), 1, "{:?}", texts(&app));
    let at = |id: &str| app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    let (place, when) = (at("patterns-place"), at("patterns-col-when"));
    assert!(place.origin.x.0 + place.size.width.0 <= when.origin.x.0 + 0.5, "{place:?} {when:?}");
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// Ticket patterns-ux/10: a pattern with no space to break at goes on the next line, not under the ×.
#[test]
fn a_long_word_wraps_in_the_details() {
    let _serial = crate::serial();
    let word = r#"{"service":"checkout","component":"payment","message":"declined","region":"europe","customer":"anonymous","gateway":"stripe"}"#;
    let line = format!("2026-12-08 10:00:01.000 INFO api {word}");
    let (mut app, root) = open("word", &[&line, &line]);
    press(&mut app, "patterns-row-0");
    group_width(&mut app, 700.0);
    let at = |id: &str| app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    let (text, close) = (at("patterns-details-text"), at("patterns-details-close"));
    assert!(text.size.height.0 > 60.0, "it takes several lines: {text:?}");
    assert!(text.origin.x.0 + text.size.width.0 <= close.origin.x.0 + 0.5, "{text:?} {close:?}");
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// Beside the details the When of a list too narrow for all of it is not drawn, in place of a piece of it.
#[test]
fn when_is_whole_or_not_there_beside_the_details() {
    let _serial = crate::serial();
    let (mut app, root) = open("when", &["2026-12-08 10:00:01.000 INFO api heartbeat ok", "2026-12-08 10:00:02.000 INFO api heartbeat ok"]);
    press(&mut app, "patterns-row-0");
    for (width, when) in [(1300.0, true), (760.0, false), (500.0, true)] {
        group_width(&mut app, width);
        assert_eq!(shows(&app, "patterns-col-when"), when, "at {width}");
    }
    press(&mut app, "patterns-details-close");
    group_width(&mut app, 760.0);
    assert!(shows(&app, "patterns-col-when"), "{:?}", texts(&app));
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

/// A value with no space to break at wraps in the details too.
#[test]
fn a_long_value_wraps_in_the_details() {
    let _serial = crate::serial();
    let line = |n: u32| format!(r#"2026-12-08 10:00:{n:02}.000 INFO api {{"service":"checkout","component":"payment","region":"europe","customer":"u{n}","gateway":"stripe","order":{}}}"#, 1000 + 7 * n);
    let lines: Vec<String> = (1..9).map(line).collect();
    let (mut app, root) = open("value", &lines.iter().map(String::as_str).collect::<Vec<_>>());
    press(&mut app, "patterns-row-0");
    group_width(&mut app, 700.0);
    settle(&mut app, 500);
    let at = |id: &str| app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown: {:?}", texts(&app))).bounds;
    let (value, pane) = (at("patterns-values-only-0"), at("patterns-details"));
    assert!(value.size.height.0 > 40.0, "it takes several lines: {value:?}");
    assert!(value.origin.x.0 + value.size.width.0 <= pane.origin.x.0 + pane.size.width.0, "{value:?} {pane:?}");
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
