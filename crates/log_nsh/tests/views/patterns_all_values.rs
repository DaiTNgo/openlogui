//! All the values of a wildcard (headless, `nsh-testing`; ticket patterns-ux/09): "Show all n" in the
//! details, "Find in values", Focus on a rare value, and the ways back.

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

/// One pattern, `task worker ∅ done`, with 12 workers: alpha on three lines, the others on one each,
/// `zeta` the last of the 12.
fn log_text() -> String {
    let others = ["beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "omega"];
    let workers = ["alpha"; 3].into_iter().chain(others);
    workers.enumerate().map(|(i, w)| format!("2026-12-08 10:00:{:02}.000 INFO api task worker {w} done\n", i + 1)).collect()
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
    assert!(bar_says(&app, "14 lines"), "{:?}", texts(&app));
    app
}

#[test]
fn all_the_values_of_a_wildcard() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_all_values_{}", std::process::id()));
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
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-all-open-0") && has(&app, "Show all 12") && !shows(&app, "id:patterns-all"), "{:?}", texts(&app));

    app.press("id:patterns-all-open-0").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-all") && shows(&app, "id:patterns-all-value-0-0") && !shows(&app, "id:patterns-all-more"), "{:?}", texts(&app));

    // Find: contains, in any case. The row keeps its place among all the values.
    app.type_text("id:patterns-all-find", "ZET").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:patterns-all-value-0-11") && !shows(&app, "id:patterns-all-value-0-0"), "{:?}", texts(&app));
    app.press("id:patterns-all-value-0-11").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-all") && shows(&app, "id:patterns-all-value-on-0-11"), "{:?}", texts(&app));
    assert!(has(&app, "Focus on after worker = zeta"), "{:?}", texts(&app));

    // Esc after a press goes back to the details first, then closes them.
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-all") && shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-details"), "{:?}", texts(&app));

    // The same from what is being typed.
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);
    app.press("id:patterns-all-open-0").unwrap();
    settle(&mut app, 800);
    app.type_text("id:patterns-all-find", "nobody").unwrap();
    settle(&mut app, 300);
    assert!(shows(&app, "id:patterns-all-empty"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-all") && shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-details"), "{:?}", texts(&app));

    // Opened again, nothing typed is left, and the arrow goes back.
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);
    app.press("id:patterns-all-open-0").unwrap();
    settle(&mut app, 800);
    assert!(shows(&app, "id:patterns-all-value-0-0") && !shows(&app, "id:patterns-all-empty"), "{:?}", texts(&app));
    app.press("id:patterns-all-back").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-all") && shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
