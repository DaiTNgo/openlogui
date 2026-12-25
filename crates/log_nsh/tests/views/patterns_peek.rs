//! The card over a `∅` chip of the Patterns list (headless, `nsh-testing`; ticket patterns-ux/05): what
//! each kind of wildcard says, no card while the pointer only passes, never the row's first line beside
//! it, and the keyboard's focus with Esc. Its own test binary's config (the open path is one per process).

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

/// `job ∅ worker ∅ done code ∅` (4 lines: a time different on every line, a worker alpha three times and
/// beta once, always 502), `heartbeat ok` (3) and `session ∅ closed` (2).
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

const FIRST_LINE: &str = "2026-12-08 10:00:01.000 INFO api job 11ms worker alpha done code 502";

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

fn hover(app: &mut Headless, sel: &str, ms: u64) {
    app.hover(sel).unwrap();
    settle(app, ms);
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
fn the_card_of_a_chip() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_peek_{}", std::process::id()));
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
    assert!(shows(&app, "id:patterns-chip-0-2"), "{:?}", texts(&app));

    // Passing over the chips opens nothing.
    hover(&mut app, "id:patterns-chip-0-0", 100);
    hover(&mut app, "id:patterns-chip-0-1", 100);
    hover(&mut app, "id:patterns-summary", 900);
    assert!(!shows(&app, "id:patterns-peek"), "{:?}", texts(&app));

    // Resting on a varied one: its name, its values and shares, and not the row's first line.
    hover(&mut app, "id:patterns-chip-0-1", 1200);
    assert!(shows(&app, "id:patterns-peek"), "{:?}", texts(&app));
    for t in ["after worker", "alpha", "75%", "beta", "25%"] {
        assert!(has(&app, t), "{t}: {:?}", texts(&app));
    }
    assert!(!has(&app, FIRST_LINE) && !shows(&app, "id:patterns-details"), "{:?}", texts(&app));

    hover(&mut app, "id:patterns-chip-0-2", 1200);
    assert!(has(&app, "always") && has(&app, "502") && !has(&app, "75%") && !has(&app, FIRST_LINE), "{:?}", texts(&app));
    hover(&mut app, "id:patterns-chip-0-0", 1200);
    assert!(has(&app, "different on every line"), "{:?}", texts(&app));
    hover(&mut app, "id:patterns-summary", 900);
    assert!(!shows(&app, "id:patterns-peek"), "{:?}", texts(&app));

    // The keyboard: Tab to a chip shows its card (macOS shows no tooltip for focus by itself), Esc closes
    // it and leaves the details open.
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);
    hover(&mut app, "id:patterns-summary", 900);
    assert!(shows(&app, "id:patterns-details") && !shows(&app, "id:patterns-peek"), "{:?}", texts(&app));
    let mut tabs = 0;
    while !shows(&app, "id:patterns-peek") && tabs < 40 {
        app.press_key("tab").unwrap();
        settle(&mut app, 200);
        tabs += 1;
    }
    assert!(shows(&app, "id:patterns-peek"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:patterns-peek") && shows(&app, "id:patterns-details"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
