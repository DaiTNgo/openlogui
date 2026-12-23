//! The Bottom View's columns at their least widths (headless, `nsh-testing`; tickets
//! `responsive-and-hints/05` and `07`): Bookmarks at 260, the Inspector at 220, the Focus
//! Tab at 360. What the narrow column used to cut is inside it and whole. Also the hints
//! of the right dock. Its own test binary's config (the open path is one per process).

use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Left and right edge of `sel`, which is neither hidden nor cut.
fn edges(app: &Headless, sel: &str) -> (f32, f32) {
    let l = app.screen().layout(sel).unwrap().unwrap_or_else(|| panic!("{sel} is not shown: {:?}", texts(app)));
    assert!(!l.hidden && !l.clipped, "{sel} is cut or hidden: {:?}", l.bounds);
    assert!(l.bounds.size.width.0 > 0.0, "{sel} has no width");
    (l.bounds.origin.x.0, l.bounds.origin.x.0 + l.bounds.size.width.0)
}

fn width(app: &Headless, id: &str) -> f32 {
    let (left, right) = edges(app, &format!("id:{id}"));
    right - left
}

/// Every one of `ids` is whole and inside column `col`.
fn inside(app: &Headless, col: usize, ids: &[&str]) {
    let (left, right) = edges(app, &format!("id:bv-col-{col}"));
    for id in ids {
        let (x, end) = edges(app, &format!("id:bv-col-{col} >> id:{id}"));
        assert!(x >= left - 0.5 && end <= right + 0.5, "{id} ({x}..{end}) overflows column {col} ({left}..{right})");
    }
}

fn drag_splitter(app: &mut Headless, n: usize, dx: f32) {
    app.drag(&format!("id:col-splitter-{n}"), Point { x: Points(dx), y: Points(0.0) }, DragOptions::default()).unwrap();
    settle(app, 250);
}

#[test]
fn narrow_columns_cut_nothing() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_narrow_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    let mut lines = String::new();
    for i in 1..=6 {
        lines.push_str(&format!("2026-12-08 10:00:{i:02}.000 INFO [API] step {i}\n"));
    }
    std::fs::write(&log, lines).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1700.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);

    // The hints of the right dock: the Filter's words are its head's tooltip; the Scope of a file
    // warns of nothing; an empty Highlights panel says the next step.
    app.press("id:panel-filter").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "filter-head") && !shows(&app, "filter-hint"), "{:?}", texts(&app));
    app.press("id:panel-scope").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "scope-hint"), "{:?}", texts(&app));
    app.press("id:panel-highlights").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "hl-empty"), "{:?}", texts(&app));
    app.press("id:hl-new-empty").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "hl-new-input"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();

    // [Bookmarks] [Focus Tab] [Inspector].
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:gutter-2").unwrap();
    app.press_key("b").unwrap();
    settle(&mut app, 200);
    app.press("id:bv-tab-insp").unwrap();
    app.press("id:insp-place").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Split Right").unwrap();
    settle(&mut app, 200);
    app.right_click("id:fp-bookmarks").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Split Left").unwrap();
    settle(&mut app, 300);

    // ---- Bookmarks and the Inspector at their least.
    drag_splitter(&mut app, 0, -3000.0);
    drag_splitter(&mut app, 1, 3000.0);
    assert!(width(&app, "bv-col-0") <= 262.0, "Bookmarks at its least: {}", width(&app, "bv-col-0"));
    assert!(width(&app, "bv-col-2") <= 222.0, "the Inspector at its least: {}", width(&app, "bv-col-2"));
    // The card: the file, the range and the time on a row of their own, under the number.
    inside(&app, 0, &["bm-1-file", "bm-1-range", "bm-1-time", "bm-1-target", "bm-1-remove"]);
    let y = |app: &Headless, id: &str| app.screen().layout(&format!("id:bv-col-0 >> id:{id}")).unwrap().unwrap().bounds.origin.y.0;
    assert!(y(&app, "bm-1-time") > y(&app, "bm-1-target"), "a row of their own");
    // Adding here: the strip keeps Done.
    app.press("id:bm-1-target").unwrap();
    settle(&mut app, 200);
    inside(&app, 0, &["fp-target-strip-done"]);
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    // The Time band.
    app.press("id:msg-3").unwrap();
    settle(&mut app, 500);
    inside(&app, 2, &["time-prev-label", "time-prev-value", "time-first-label", "time-first-value"]);

    // ---- The Focus Tab at its least.
    app.press("id:bv-col-1 >> id:focus-tab-1").unwrap();
    drag_splitter(&mut app, 1, -3000.0);
    assert!(width(&app, "bv-col-1") <= 362.0, "the Focus Tab at its least: {}", width(&app, "bv-col-1"));
    inside(&app, 1, &["fp-find-filter", "fp-search-highlight", "fp-search-highlight-global", "fp-search-highlight-settings", "fp-count"]);
    app.press("id:fp-find-filter").unwrap();
    app.type_text("id:fp-find", "nothing has this").unwrap();
    settle(&mut app, 500);
    inside(&app, 1, &["fp-notice"]);
}
