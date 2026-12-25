//! A Log Space being read for a tab stops being read when nobody needs it (architecture-review/02):
//! its tab was closed, or another tab was chosen meanwhile. While it is read, its tab shows how far. Nothing of it comes back when the
//! Indexing goes on, and it opens again as before (headless, `nsh-testing`).

use log_core::index::indexing::hold;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

/// Holds every Indexing after its first block until it is dropped (also when the test fails).
struct Held;

impl Held {
    fn new() -> Self {
        hold::set(true);
        Held
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        hold::set(false);
    }
}

fn start() -> Headless {
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 800);
    app
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

/// Whether a text on screen has `t` in it.
fn says(app: &Headless, t: &str) -> bool {
    app.screen().texts().into_iter().any(|x| x.contains(t))
}

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..200 {
        if ok(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", app.screen().texts());
}

fn open(app: &mut Headless, file: &Path) {
    app.press("id:open-files").unwrap();
    settle(app, 200);
    app.type_text("id:pk-input", file.to_str().unwrap()).unwrap();
    settle(app, 200);
    app.submit("id:pk-input").unwrap();
}

#[test]
fn a_read_nobody_needs_stops_and_does_not_come_back() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_stopped_reads_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    // Larger than the first block Indexing reads (256 KB).
    let logs: Vec<_> = ["alpha", "bravo", "carol"]
        .iter()
        .map(|n| {
            let mut text = String::new();
            for i in 0..8_000 {
                writeln!(text, "2026-12-08 10:{:02}:{:02}.000 INFO api {n}-row number {i} of the file", i / 60 % 60, i % 60).unwrap();
            }
            let f = root.join(format!("{n}.log"));
            std::fs::write(&f, text).unwrap();
            f
        })
        .collect();

    // Three tabs kept from a run before.
    let mut app = start();
    for (f, n) in logs.iter().zip(["alpha", "bravo", "carol"]) {
        open(&mut app, f);
        until(&mut app, "the file is read", |a| says(a, &format!("{n}-row")));
    }
    settle(&mut app, 1500);
    drop(app);
    log_core::files::config_file::flush();

    // Only the tab shown is read, and that read is held.
    let held = Held::new();
    let mut app = start();
    until(&mut app, "the third is being read", |a| says(a, "Opening 1 file"));
    assert!(shows(&app, "tab-3") && !says(&app, "carol-row"));
    // How far it is shows on its tab, and nowhere twice.
    assert!(shows(&app, "tab-loading-3") && !shows(&app, "tab-loading-1") && !shows(&app, "loading-bar"));
    let width = |app: &Headless| app.screen().layout("id:tab-3").unwrap().unwrap().bounds.size.width.0;
    let reading = width(&app);

    // Its tab is closed: the read stops, and what showed of it goes at once.
    app.press("id:close-tab-3").unwrap();
    settle(&mut app, 100);
    assert!(!shows(&app, "tab-3") && !shows(&app, "loading-bar") && !says(&app, "Opening 1 file"), "{:?}", app.screen().texts());

    // One tab is chosen, then another: only the last one shows, whichever read would end last.
    app.press("id:tab-1").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "tab-loading-1"));
    app.press("id:tab-2").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "tab-loading-2") && !shows(&app, "tab-loading-1"));
    drop(held);
    until(&mut app, "the second is read", |a| says(a, "bravo-row"));
    settle(&mut app, 1000);
    assert!(says(&app, "bravo-row") && !says(&app, "alpha-row"));
    assert!(!shows(&app, "tab-3") && !shows(&app, "loading-bar") && !says(&app, "Opening 1 file"), "{:?}", app.screen().texts());

    // What was stopped opens as before.
    app.press("id:tab-1").unwrap();
    until(&mut app, "the first is read", |a| says(a, "alpha-row"));
    app.press("id:space-3").unwrap();
    until(&mut app, "the third is read", |a| says(a, "carol-row") && shows(a, "tab-3"));
    // The bar goes with the read, and took no room.
    assert!(!shows(&app, "tab-loading-3"));
    assert_eq!(width(&app), reading);
    drop(app);

    let _ = std::fs::remove_dir_all(&root);
}
