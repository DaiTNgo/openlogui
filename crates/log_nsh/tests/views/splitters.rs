//! The splitters that resize as they are dragged (the docks' inner edges, the
//! Bottom View's top edge, its columns): Esc and a part hidden while its
//! splitter is held put the size back and let go of the pointer; a click sets
//! nothing; a smaller window shows the docks and the Bottom View smaller, and
//! gives them back what was kept when it grows.

use nsh_core::element::Root;
use nsh_core::geometry::{Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::time::Duration;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:02.000 WARN api slow request\n";

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn size(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not on screen")).bounds;
    (b.size.width.0, b.size.height.0)
}

fn near(a: f32, b: f32, what: &str) {
    assert!((a - b).abs() < 2.0, "{what}: {a} vs {b}");
}

fn hold(app: &mut Headless, id: &str, dx: f32, dy: f32) {
    app.drag_and_hold(&format!("id:{id}"), Point { x: Points(dx), y: Points(dy) }, DragOptions::default()).unwrap();
    settle(app, 150);
}

/// Where a view comes in the tree: a pointer reaches the later of two that overlap. A test's drag goes
/// to its handle whatever is over it, so the order is checked on its own.
fn order(app: &Headless, id: &str) -> usize {
    app.screen().layout_nodes().iter().position(|n| n.test_id.as_deref() == Some(id)).unwrap_or_else(|| panic!("{id} not on screen"))
}

fn release(app: &mut Headless) {
    // The handle may be gone with its part: then there is nothing to let go of.
    let _ = app.drop_held();
    settle(app, 200);
}

#[test]
fn a_splitter_lets_go_on_esc_and_a_small_window_keeps_room_for_the_log() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_splitters_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, LOG).unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    // ---- One column: its tab row starts at the very top, and the edge is still taken there.
    assert!(!shows(&app, "bv-col-1"));
    assert!(order(&app, "bv-splitter") > order(&app, "bv-col-0"), "the column covers the Bottom View's splitter");
    let before = size(&app, "focus").1;
    hold(&mut app, "bv-splitter", 0.0, -80.0);
    release(&mut app);
    near(size(&app, "focus").1, before + 80.0, "one column: the Bottom View follows its top edge");
    hold(&mut app, "bv-splitter", 0.0, 80.0);
    release(&mut app);

    app.press("id:bv-tab-insp").unwrap();
    settle(&mut app, 150);
    app.press("id:insp-place").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Split Right").unwrap();
    settle(&mut app, 300);

    // ---- Esc while held: the part is as it was, and moving on changes nothing.
    for (splitter, part, dx, dy) in [
        ("left-dock-splitter", "left-dock", 60.0, 0.0),
        ("right-dock-splitter", "right-dock", -60.0, 0.0),
        ("bv-splitter", "focus", 0.0, -80.0),
        ("col-splitter-0", "bv-col-0", -60.0, 0.0),
    ] {
        let before = size(&app, part);
        hold(&mut app, splitter, dx, dy);
        let held = size(&app, part);
        assert!(held != before, "{part} follows the pointer: {before:?}");
        assert!(shows(&app, "drag-cursor"), "{splitter} held");
        app.press_key("escape").unwrap();
        settle(&mut app, 150);
        assert!(!shows(&app, "drag-cursor"), "{splitter} let go");
        release(&mut app);
        let after = size(&app, part);
        near(after.0, before.0, &format!("{part} width after Esc"));
        near(after.1, before.1, &format!("{part} height after Esc"));
    }

    // ---- The Bottom View hidden while its edge is held: nothing stays held.
    let before = size(&app, "focus").1;
    hold(&mut app, "bv-splitter", 0.0, -80.0);
    app.press_key("mod+j").unwrap();
    settle(&mut app, 200);
    assert!(!shows(&app, "focus") && !shows(&app, "drag-cursor"), "the drag went with the Bottom View");
    release(&mut app);
    app.press_key("mod+j").unwrap();
    settle(&mut app, 300);
    near(size(&app, "focus").1, before, "the height is as before the drag");

    // ---- A smaller window: the log view keeps its room; a bigger one gives the sizes back.
    for (splitter, dx, dy) in [("left-dock-splitter", 150.0, 0.0), ("right-dock-splitter", -200.0, 0.0), ("bv-splitter", 0.0, -200.0)] {
        hold(&mut app, splitter, dx, dy);
        release(&mut app);
    }
    let (left, right, tall) = (size(&app, "left-dock").0, size(&app, "right-dock").0, size(&app, "focus").1);
    near(left, 400.0, "the left dock");
    near(right, 520.0, "the right dock");
    app.set_viewport(Size { width: Points(1000.0), height: Points(600.0) }).unwrap();
    settle(&mut app, 300);
    near(size(&app, "right-dock").0, 240.0, "the right dock gives way first");
    near(size(&app, "left-dock").0, 400.0, "the left dock gives way last");
    assert!(size(&app, "focus").1 <= 600.0 - 28.0 - 220.0 + 1.0, "the Bottom View: {:?}", size(&app, "focus"));
    // Dragged there, the edge follows the pointer from where it is drawn.
    let drawn = size(&app, "focus").1;
    hold(&mut app, "bv-splitter", 0.0, 50.0);
    near(size(&app, "focus").1, drawn - 50.0, "follows from the drawn height");
    app.press_key("escape").unwrap();
    release(&mut app);
    app.set_viewport(Size { width: Points(1400.0), height: Points(900.0) }).unwrap();
    settle(&mut app, 300);
    near(size(&app, "left-dock").0, left, "the left dock is back");
    near(size(&app, "right-dock").0, right, "the right dock is back");
    near(size(&app, "focus").1, tall, "the Bottom View is back");
    let _ = std::fs::remove_dir_all(root);
}

/// The docks on screen: (left, right).
fn docks(app: &Headless) -> (bool, bool) {
    (shows(app, "left-dock"), shows(app, "right-dock"))
}

#[test]
fn a_window_too_narrow_for_both_docks_shows_the_one_opened_last() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_one_dock_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, LOG).unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let at = |w: f32| Size { width: Points(w), height: Points(700.0) };
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = at(720.0);
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    assert_eq!(docks(&app), (true, false), "at the start the left one");

    // The right one's button shows it and hides the left; the left's button goes back.
    app.press("id:dock-right").unwrap();
    settle(&mut app, 200);
    assert_eq!(docks(&app), (false, true));
    app.press("id:dock-spaces").unwrap();
    settle(&mut app, 200);
    assert_eq!(docks(&app), (true, false));
    // ⌘⌥B on the hidden right dock shows it, and does not switch it off.
    app.press_key("mod+alt+b").unwrap();
    settle(&mut app, 200);
    assert_eq!(docks(&app), (false, true));

    // Wide enough: both are back; narrow again: the one opened last.
    for w in [780.0, 960.0] {
        app.set_viewport(at(w)).unwrap();
        settle(&mut app, 300);
        assert_eq!(docks(&app), (true, true), "{w}");
        assert!(size(&app, "left-dock").0 + size(&app, "right-dock").0 <= w - 360.0 + 1.0, "{w}: the log's room");
    }
    app.set_viewport(at(720.0)).unwrap();
    settle(&mut app, 300);
    assert_eq!(docks(&app), (false, true));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_long_log_space_name_stays_inside_its_row() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_long_name_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // 60 characters.
    let name = format!("{}.log", "payments-checkout-".repeat(4).chars().take(56).collect::<String>());
    assert_eq!(name.len(), 60);
    let log = root.join(&name);
    std::fs::write(&log, LOG).unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(720.0), height: Points(700.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    let span = |id: String| app.screen().layout(&id).unwrap().unwrap_or_else(|| panic!("{id} not on screen")).bounds;
    let (text, dock) = (span(format!("id:sidebar >> text:{name}")), span("id:left-dock".to_string()));
    assert!(text.origin.x.0 + text.size.width.0 <= dock.origin.x.0 + dock.size.width.0, "{text:?} in {dock:?}");
    let _ = std::fs::remove_dir_all(root);
}
