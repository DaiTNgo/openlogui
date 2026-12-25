//! The details of a pattern beside the list or under it, and the splitter between them (headless,
//! `nsh-testing`; ticket patterns-ux/04): the group at 1200, 660, 659 and 360 pt. Its own test binary's
//! config (the open path is one per process).

use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::path::Path;
use std::time::Duration;

fn log_text() -> String {
    let mut s = String::new();
    let messages = ["job 11ms worker alpha done", "heartbeat ok", "job 12ms worker alpha done", "session 71 closed", "job 13ms worker beta done", "session 72 closed"];
    for (at, msg) in messages.iter().enumerate() {
        s.push_str(&format!("2026-12-08 10:00:{:02}.000 INFO api {msg}\n", at + 1));
    }
    s
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

/// x, y, width, height.
fn rect(app: &Headless, sel: &str) -> (f32, f32, f32, f32) {
    let b = app.screen().layout(sel).unwrap().unwrap_or_else(|| panic!("{sel} is not shown: {:?}", app.screen().texts())).bounds;
    (b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0)
}

/// Resizes the window until the group is `target` wide.
fn group_width(app: &mut Headless, window: &mut f32, target: f32) {
    for _ in 0..6 {
        let now = rect(app, "id:patterns-parts").2;
        if (now - target).abs() < 0.5 {
            return;
        }
        *window += target - now;
        app.set_viewport(Size { width: Points(*window), height: Points(900.0) }).unwrap();
        settle(app, 300);
    }
    panic!("the group does not get {target} wide: {}", rect(app, "id:patterns-parts").2);
}

fn beside(app: &Headless) {
    let (parts, details, list) = (rect(app, "id:patterns-parts"), rect(app, "id:patterns-details"), rect(app, "id:patterns-list"));
    assert!((details.1 - parts.1).abs() < 1.0 && details.0 > list.0, "beside: {parts:?} {details:?}");
    assert!(details.0 - parts.0 >= 359.5 && details.2 >= 299.5, "the list and the details keep their least: {parts:?} {details:?}");
    assert!(shows(app, "id:patterns-split"));
}

fn under(app: &Headless) {
    let (parts, details) = (rect(app, "id:patterns-parts"), rect(app, "id:patterns-details"));
    assert!((details.0 - parts.0).abs() < 1.0 && (details.2 - parts.2).abs() < 1.0 && details.1 > parts.1, "under: {parts:?} {details:?}");
    assert!(details.3 <= parts.3 * 0.58 + 1.0, "at most 58% of the height: {parts:?} {details:?}");
    let third = rect(app, "id:patterns-row-2");
    assert!(third.1 + third.3 <= details.1 + 1.0, "three rows of the list stay in sight: {third:?} {details:?}");
    assert!(!shows(app, "id:patterns-split"));
}

fn hold(app: &mut Headless, dx: f32) {
    app.drag_and_hold("id:patterns-split", Point { x: Points(dx), y: Points(0.0) }, DragOptions::default()).unwrap();
    settle(app, 150);
}

fn release(app: &mut Headless) {
    app.drop_held().unwrap();
    settle(app, 300);
}

fn details_w(app: &Headless) -> f32 {
    rect(app, "id:patterns-details").2
}

fn kept(cfg: &Path) -> String {
    std::fs::read_to_string(cfg.join("patterns.tsv")).unwrap_or_default().trim().to_string()
}

#[test]
fn the_details_beside_or_under_the_list() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_narrow_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, log_text()).unwrap();
    let cfg = root.join("cfg");
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    let mut window = 1700.0;
    config.viewport = Size { width: Points(window), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:bv-tab-pat").unwrap();
    settle(&mut app, 1200);
    app.press("id:patterns-row-0").unwrap();
    settle(&mut app, 800);
    app.press("id:patterns-details-chip-0").unwrap();
    settle(&mut app, 200);

    // ---- The layout follows the group's width; crossing 660 keeps the pattern and its values.
    for (width, is_beside) in [(1200.0, true), (660.0, true), (659.0, false), (360.0, false), (1200.0, true)] {
        group_width(&mut app, &mut window, width);
        assert!(shows(&app, "id:patterns-values") && !shows(&app, "id:patterns-values-reading"), "nothing is read again at {width}");
        if is_beside {
            beside(&app);
        } else {
            under(&app);
        }
    }

    // ---- The splitter: a guide line while held, the width set on release, Esc leaves it.
    let usual = details_w(&app);
    assert!((usual - 520.0).abs() < 1.0, "{usual}");
    hold(&mut app, -100.0);
    assert!(shows(&app, "id:patterns-split-guide") && (details_w(&app) - usual).abs() < 1.0);
    release(&mut app);
    assert!(!shows(&app, "id:patterns-split-guide"));
    assert!((details_w(&app) - (usual + 100.0)).abs() < 2.0, "{}", details_w(&app));
    let set = kept(&cfg);
    assert!(!set.is_empty());
    hold(&mut app, -50.0);
    app.press_key("escape").unwrap();
    release(&mut app);
    assert!((details_w(&app) - (usual + 100.0)).abs() < 2.0 && kept(&cfg) == set && shows(&app, "id:patterns-details"));

    // Both keep their least.
    hold(&mut app, -3000.0);
    release(&mut app);
    assert!((details_w(&app) - (1200.0 - 360.0)).abs() < 2.0, "{}", details_w(&app));
    let set = kept(&cfg);

    // A width that does not fit is narrowed for display, and kept.
    group_width(&mut app, &mut window, 800.0);
    assert!((details_w(&app) - 440.0).abs() < 1.0 && kept(&cfg) == set, "{}", details_w(&app));
    group_width(&mut app, &mut window, 1200.0);
    assert!((details_w(&app) - 840.0).abs() < 2.0, "{}", details_w(&app));

    // A double click puts the usual width back.
    app.press("id:patterns-split").unwrap();
    app.press("id:patterns-split").unwrap();
    settle(&mut app, 300);
    assert!((details_w(&app) - usual).abs() < 1.0 && kept(&cfg).is_empty(), "{}", details_w(&app));
    let _ = std::fs::remove_dir_all(&root);
}
