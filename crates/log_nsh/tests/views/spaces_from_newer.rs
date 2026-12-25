//! A `spaces.json` of a newer version of the app (architecture-review/04) is never written over,
//! nor set aside: what reads of it shows, the note says that nothing is saved, and the same holds
//! when the newer version writes it while this one runs.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

const SAYS: &str = "from a newer version of the app";

fn start() -> Headless {
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    app
}

fn says(app: &Headless) -> bool {
    app.screen().texts().into_iter().any(|t| t.contains(SAYS))
}

fn open(app: &mut Headless, file: &Path) {
    app.press("id:open-files").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.type_text("id:pk-input", file.to_str().unwrap()).unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.submit("id:pk-input").unwrap();
    // Read, and saved half a second after.
    app.wait(Duration::from_millis(2000)).unwrap();
    log_core::files::config_file::flush();
}

#[test]
fn the_log_spaces_of_a_newer_version_stay_as_it_wrote_them() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_spaces_newer_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    let logs: Vec<_> = ["one", "two", "three"].iter().map(|n| root.join(format!("{n}.log"))).collect();
    for f in &logs {
        std::fs::write(f, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    }
    let file = cfg.join("spaces.json");
    let read = || std::fs::read_to_string(&file).unwrap();

    // This version writes its own.
    let mut app = start();
    open(&mut app, &logs[0]);
    assert!(!says(&app));
    let mut saved: serde_json::Value = serde_json::from_str(&read()).unwrap();
    assert_eq!(saved["spaces"].as_array().unwrap().len(), 1);

    // A newer version writes it while this one runs: from then on it is left.
    saved["version"] = 99.into();
    saved["wall"] = "only the newer version knows it".into();
    let theirs = saved.to_string();
    std::fs::write(&file, &theirs).unwrap();
    open(&mut app, &logs[1]);
    app.wait(Duration::from_millis(2500)).unwrap();
    assert_eq!(read(), theirs);
    assert!(says(&app), "{:?}", app.screen().texts());
    drop(app);
    log_core::files::config_file::flush();
    assert_eq!(read(), theirs, "nor at the end");

    // Started on it: its Log Space shows, and nothing is saved.
    let mut app = start();
    assert!(says(&app), "{:?}", app.screen().texts());
    assert_eq!(app.screen().count("id:space-1").unwrap(), 1);
    open(&mut app, &logs[2]);
    assert_eq!(read(), theirs);
    drop(app);

    // One this version cannot read at all is not set aside either.
    let theirs = r#"{"version": 99, "spaces": {"by": "id"}}"#;
    std::fs::write(&file, theirs).unwrap();
    let mut app = start();
    assert!(says(&app), "{:?}", app.screen().texts());
    open(&mut app, &logs[2]);
    assert_eq!(read(), theirs);
    assert!(!cfg.join("spaces.json.bad").exists());
    drop(app);

    let _ = std::fs::remove_dir_all(&root);
}
