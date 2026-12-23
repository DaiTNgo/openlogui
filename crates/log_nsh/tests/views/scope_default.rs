//! The default Saved Scope (★) of a format is the Scope a new Log Space of
//! that format starts on (headless, `nsh-testing`): the file is read under it
//! from its first line and the Scope chip shows from the first frame. Its own
//! test binary (the open path and the config folder are one per process).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::time::Duration;

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
}

fn line(i: usize) -> String {
    let level = if i == 4 { "error" } else { "info" };
    format!(r#"{{"ts":"2026-12-08T10:00:{i:02}Z","level":"{level}","msg":"api step {i}","user":"bob{i}"}}"#)
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

#[test]
fn a_new_log_space_starts_on_the_default_saved_scope_of_its_format() {
    let _serial = crate::serial();
    let log: String = (1..=12).map(|i| line(i) + "\n").collect();
    let path = std::env::temp_dir().join(format!("log_nsh_scope_default_{}.log", std::process::id()));
    std::fs::File::create(&path).unwrap().write_all(log.as_bytes()).unwrap();
    let cfg = std::env::temp_dir().join(format!("log_nsh_scope_default_cfg_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cfg);
    std::fs::create_dir_all(&cfg).unwrap();
    // A library with "Quiet" (level error hidden) as the ★ of Auto-detect.
    std::fs::write(
        cfg.join("saved_scopes.json"),
        r#"{"formats":{"auto-detect":{"default":1,"scopes":[{"id":1,"name":"Quiet","scope":{"columns":[{"column":"level","values":[],"custom":[],"hidden":["error"]}]}}]}},"next_id":1}"#,
    )
    .unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(path.clone()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(2500)).unwrap();
    let t = texts(&app);
    assert!(bar_says(&app, "11 lines"), "the line `error` is not kept: {t:?}");
    assert!(t.iter().any(|x| x == "Scope · 1"), "the chip: {t:?}");
}
