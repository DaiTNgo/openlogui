//! Go to time (headless, `nsh-testing`): a file of its own with timestamps, so
//! it sits in its own test binary (the open path is one per process).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::time::Duration;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:03.000 INFO api ready\n\
2026-12-08 10:00:05.000 WARN cache miss\n\
2026-12-08 10:00:09.000 ERROR billing charge failed\n";

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

#[test]
fn goes_to_the_first_line_at_or_after_a_time_and_undoes() {
    let _serial = crate::serial();
    let path = std::env::temp_dir().join(format!("log_nsh_go_to_time_{}.log", std::process::id()));
    std::fs::File::create(&path).unwrap().write_all(LOG.as_bytes()).unwrap();
    // Recent goes to a scratch folder, not the user's.
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", std::env::temp_dir().join(format!("log_nsh_cfg_{}", std::process::id()))) };
    log_nsh::set_open_path(Some(path.clone()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    // Wide enough for the view bar to show the Go to time field, not its icon.
    config.viewport = Size { width: Points(1400.0), height: Points(800.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    assert!(bar_says(&app, "4 lines"), "{:?}", texts(&app));

    // Not a time, then a time outside the file: Enter jumps nowhere and says why, under the field.
    for (q, why) in [("soon", "\"soon\" is not a time"), ("09:00", "09:00 is outside this view")] {
        app.clear("id:go-to-time-input").unwrap();
        app.type_text("id:go-to-time-input", q).unwrap();
        app.submit("id:go-to-time-input").unwrap();
        app.wait(Duration::from_millis(300)).unwrap();
        assert!(bar_says(&app, "4 lines"), "{q} must not jump: {:?}", texts(&app));
        assert!(texts(&app).iter().any(|t| t.starts_with(why)), "{q}: {:?}", texts(&app));
        let at = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds;
        let (field, said) = (at("id:go-to-time"), at("id:go-to-time-refused"));
        let gap = said.origin.y.0 - (field.origin.y.0 + field.size.height.0);
        assert!((0.0..12.0).contains(&gap) && (said.origin.x.0 - field.origin.x.0).abs() < 4.0, "under the field: {field:?} {said:?}");
        assert_eq!(app.screen().input_text("id:go-to-time-input"), Ok(Some(q)), "what was typed stays");
    }

    // 10:00:04 lands on the first line at or after it: line 3 (10:00:05).
    app.clear("id:go-to-time-input").unwrap();
    app.type_text("id:go-to-time-input", "10:00:04").unwrap();
    app.wait(Duration::from_millis(100)).unwrap();
    assert_eq!(app.screen().count("id:go-to-time-refused").unwrap(), 0, "typing takes the reason away");
    app.submit("id:go-to-time-input").unwrap();
    app.wait(Duration::from_millis(500)).unwrap();
    let all = texts(&app);
    println!("WENT {all:?}");
    assert!(all.iter().any(|t| t == "3 of 4"), "{all:?}");
    assert_eq!(app.screen().input_text("id:go-to-time-input"), Ok(Some("")), "the field empties after a jump");
    assert!(all.iter().any(|t| t.starts_with("Went to 2026-12-08 10:00:05")), "toast: {all:?}");

    // Undo goes back to no selection.
    app.press("id:undo").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    let all = texts(&app);
    assert!(bar_says(&app, "4 lines"), "undone: {all:?}");
    assert!(!all.iter().any(|t| t.starts_with("Went to")), "toast gone: {all:?}");
    let _ = std::fs::remove_file(&path);
}
