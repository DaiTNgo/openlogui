//! A Log Format picked shows at once (`spaces/format_switch.rs`; headless,
//! `nsh-testing`): on a big file scrolled to its middle the columns are the
//! new format's in the frame of the pick, before the file is read again; the
//! view does not move, then or when the read ends; of two picks in a row the
//! last is the one that stays; picking the format in use reads nothing.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::fmt::Write as _;
use std::time::Duration;

const LINES: usize = 150_000;

const FORMATS: &str = r#"{"formats":[
{"id":"fmt-api","name":"api","template":"%{TIMESTAMP:timestamp} %{LEVEL:level} %{INT:pid} %{NOTSPACE:module} %{GREEDY:message}","globs":["api*.log"]},
{"id":"fmt-worker","name":"worker","template":"%{TIMESTAMP:timestamp} %{LEVEL:level} %{INT:thread} %{NOTSPACE:verb} %{GREEDY:message}","globs":["worker*.log"]}
]}"#;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..600 {
        if ok(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The first line drawn, by the number in its MESSAGE ("order 75000 placed").
fn first_line(app: &Headless) -> Option<usize> {
    texts(app).iter().filter_map(|t| t.split("order ").nth(1)?.split(' ').next()?.parse().ok()).min()
}

fn pick(app: &mut Headless, format: &str) {
    app.right_click("id:space-1").unwrap();
    settle(app, 100);
    app.choose_menu_item(&format!("Log Format > {format}")).unwrap();
}

/// The loading bar came (the read took a moment) or the read is over; then it is over.
fn read_ends(app: &mut Headless) {
    settle(app, 400);
    until(app, "the read ends", |a| !shows(a, "loading-bar") && !texts(a).iter().any(|t| t.starts_with("Reading as")));
}

#[test]
fn a_log_format_picked_shows_at_once_and_the_view_stays() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_format_at_once_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    std::fs::write(root.join("cfg/log_formats.json"), FORMATS).unwrap();
    let mut text = String::new();
    for i in 0..LINES {
        writeln!(text, "2026-12-08 {:02}:{:02}:{:02}.000 INFO 42 checkout.Api order {i} placed", i / 3600 % 24, i / 60 % 60, i % 60).unwrap();
    }
    let api = root.join("api.log");
    std::fs::write(&api, text).unwrap();
    // SAFETY: set before the engine starts; every test of this binary holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(api));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1500.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "read", |a| shows(a, "columns-head-pid") && first_line(a) == Some(0));

    // To the middle of the file.
    app.wheel("id:hscroll", point(Points(0.0), Points(1_500_000.0))).unwrap();
    until(&mut app, "scrolled", |a| first_line(a).is_some_and(|n| n > 10_000));
    let at = first_line(&app);

    // In the frame of the pick: the new columns, their cells, the format's name; the same lines.
    pick(&mut app, "worker");
    assert!(shows(&app, "columns-head-thread") && !shows(&app, "columns-head-pid"), "{:?}", texts(&app));
    assert!(texts(&app).iter().any(|t| t == "worker"), "the status bar names it: {:?}", texts(&app));
    assert_eq!(first_line(&app), at, "the view stays");
    read_ends(&mut app);
    assert!(shows(&app, "columns-head-thread"));
    assert_eq!(first_line(&app), at, "the view stays when the file is read");

    // Two picks in a row: the last one stays, whichever read ends last.
    pick(&mut app, "api");
    pick(&mut app, "Auto-detect");
    assert!(!shows(&app, "columns-head-pid") && !shows(&app, "columns-head-thread"));
    read_ends(&mut app);
    settle(&mut app, 2000);
    assert!(!shows(&app, "columns-head-pid") && !shows(&app, "columns-head-thread"), "{:?}", texts(&app));
    assert_eq!(first_line(&app), at);

    // The format in use picked again: nothing is read.
    pick(&mut app, "Auto-detect");
    for _ in 0..10 {
        settle(&mut app, 50);
        assert!(!shows(&app, "loading-bar"));
    }
    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
