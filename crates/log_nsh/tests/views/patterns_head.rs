//! The one-row head of the Patterns group (headless, `nsh-testing`; ticket patterns-ux/07): each
//! sort, a level with Find, New since set and cleared, and the head when narrow.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

/// Four patterns whose four orders differ.
fn log_text() -> String {
    let lines = [
        ("INFO", "heartbeat ok"),
        ("WARN", "disk is almost full"),
        ("ERROR", "connection refused by peer host"),
        ("WARN", "disk is almost full"),
        ("INFO", "heartbeat ok"),
        ("INFO", "cache warmed"),
        ("INFO", "heartbeat ok"),
        ("INFO", "heartbeat ok"),
    ];
    lines.iter().enumerate().map(|(i, (level, msg))| format!("2026-12-08 10:00:{:02}.000 {level} api {msg}\n", i + 1)).collect()
}

const HEART: &str = "heartbeat ok";
const DISK: &str = "disk is almost full";
const CONN: &str = "connection refused";
const CACHE: &str = "cache warmed";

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

fn press(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap_or_else(|e| panic!("{id}: {e}"));
    settle(app, 250);
}

/// The patterns of the list, in the order it has them.
fn order(app: &Headless) -> Vec<&'static str> {
    let list: Vec<String> = texts(app).into_iter().skip_while(|t| t != "When").collect();
    let mut at: Vec<(usize, &str)> = [HEART, DISK, CONN, CACHE].into_iter().filter_map(|p| list.iter().position(|t| t.contains(p)).map(|i| (i, p))).collect();
    at.sort_unstable();
    at.into_iter().map(|(_, p)| p).collect()
}

/// `(left, top, right)` of an element.
fn place(app: &Headless, id: &str) -> (f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown: {:?}", texts(app))).bounds;
    (b.origin.x.0, b.origin.y.0, b.origin.x.0 + b.size.width.0)
}

fn start(log: &Path) -> Headless {
    log_nsh::set_open_path(Some(log.to_path_buf()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app
}

#[test]
fn the_head_of_the_patterns_group() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_patterns_head_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, log_text()).unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut app = start(&log);
    press(&mut app, "bottom-view");
    press(&mut app, "bv-tab-pat");
    settle(&mut app, 1000);
    assert!(has(&app, "4 patterns in 8 lines"), "{:?}", texts(&app));

    // Each sort.
    assert_eq!(order(&app), [HEART, DISK, CONN, CACHE]);
    for (sort, expected) in [
        ("level", [CONN, DISK, HEART, CACHE]),
        ("first", [CACHE, CONN, DISK, HEART]),
        ("last", [HEART, CACHE, DISK, CONN]),
        ("count", [HEART, DISK, CONN, CACHE]),
    ] {
        press(&mut app, "patterns-sort");
        press(&mut app, &format!("patterns-sortby-{sort}"));
        assert_eq!(order(&app), expected, "by {sort}");
    }
    // The column title and the control say the same order.
    press(&mut app, "patterns-sort-level");
    assert!(has(&app, "Worst level") && order(&app)[0] == CONN, "{:?}", texts(&app));
    press(&mut app, "patterns-sort-count");

    // Level: one, then two (the menu stays open), then with Find.
    press(&mut app, "patterns-level");
    press(&mut app, "patterns-level-error");
    assert!(has(&app, "1 of 4 patterns") && order(&app) == [CONN], "{:?}", texts(&app));
    press(&mut app, "patterns-level-warn");
    assert!(has(&app, "2 of 4 patterns") && has(&app, "Error, Warn"), "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    app.type_text("id:patterns-find", "disk").unwrap();
    settle(&mut app, 250);
    assert!(has(&app, "1 of 4 patterns") && order(&app) == [DISK], "{:?}", texts(&app));
    app.clear("id:patterns-find").unwrap();
    app.type_text("id:patterns-find", "heartbeat").unwrap();
    settle(&mut app, 250);
    assert!(has(&app, "No pattern has the chosen level."), "{:?}", texts(&app));
    app.clear("id:patterns-find").unwrap();
    press(&mut app, "patterns-level");
    press(&mut app, "patterns-level-all");
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    assert!(has(&app, "4 patterns in 8 lines"), "{:?}", texts(&app));

    // New since, set and cleared.
    press(&mut app, "patterns-since-menu");
    press(&mut app, "patterns-since-at");
    app.type_text("id:patterns-since", "10:00:06").unwrap();
    settle(&mut app, 300);
    assert!(has(&app, "1 of 4 patterns") && order(&app) == [CACHE], "{:?}", texts(&app));
    app.press_key("escape").unwrap();
    settle(&mut app, 200);
    press(&mut app, "patterns-since-clear");
    assert!(has(&app, "4 patterns in 8 lines"), "{:?}", texts(&app));

    // Wide: one row. At the least window width it wraps and nothing leaves the group.
    let controls = ["patterns-find", "patterns-summary", "patterns-level", "patterns-sort", "patterns-since-menu", "patterns-over-main", "patterns-over-focus"];
    assert!((place(&app, "patterns-find").1 - place(&app, "patterns-over-main").1).abs() < 8.0, "one row");
    app.set_viewport(Size { width: Points(720.0), height: Points(900.0) }).unwrap();
    settle(&mut app, 500);
    let (left, _, right) = place(&app, "patterns");
    for id in controls {
        let (l, _, r) = place(&app, id);
        assert!(l >= left - 1.0 && r <= right + 1.0 && r - l > 8.0, "{id}: {l}..{r} in {left}..{right}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
