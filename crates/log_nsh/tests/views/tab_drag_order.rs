//! Tabs are reordered by dragging them along the tab strip (headless,
//! `nsh-testing`): a tab dropped on the right half of another goes after it,
//! on the left half before it, past the last one to the end; a page's tab
//! goes among those of Log Spaces. Its own test binary: no file comes from the
//! command line.

use nsh_core::element::Root;
use nsh_core::geometry::{Bounds, Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::time::Duration;

fn bounds(app: &Headless, id: &str) -> Bounds<Points> {
    app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("no {id}")).bounds
}

/// The tabs' Log Space ids, left to right, as the strip draws them.
fn order<T: Copy + std::fmt::Display>(app: &Headless, ids: &[T]) -> Vec<T> {
    let mut shown: Vec<(f32, T)> = ids.iter().map(|&id| (bounds(app, &format!("tab-{id}")).origin.x.0, id)).collect();
    shown.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    shown.into_iter().map(|(_, id)| id).collect()
}

/// Drags tab `from` onto tab `to`'s right half (`after`) or left half.
fn drag_onto(app: &mut Headless, from: impl std::fmt::Display, to: impl std::fmt::Display, after: bool) {
    let target = bounds(app, &format!("tab-{to}"));
    let c = bounds(app, &format!("tab-{from}")).center();
    let x = if after { target.origin.x.0 + target.size.width.0 * 0.8 } else { target.origin.x.0 + target.size.width.0 * 0.2 };
    let y = target.center().y.0;
    app.drag(&format!("id:tab-{from}"), point(Points(x - c.x.0), Points(y - c.y.0)), DragOptions::default()).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
}

fn open(app: &mut Headless, path: &std::path::Path) {
    app.press("id:open-files").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.type_text("id:pk-input", &path.display().to_string()).unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.submit("id:pk-input").unwrap();
    app.wait(Duration::from_millis(1000)).unwrap();
}

#[test]
fn a_dragged_tab_moves_before_or_after_the_tab_it_is_dropped_on() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_tab_drag_order_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let files: Vec<_> = (1..=3)
        .map(|n| {
            let p = root.join(format!("svc-{n}.log"));
            std::fs::write(&p, format!("2026-12-08 10:00:01.000 INFO service {n} ready\n")).unwrap();
            p
        })
        .collect();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1000.0), height: Points(700.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();

    for p in &files {
        open(&mut app, p);
    }
    app.wait(Duration::from_millis(300)).unwrap();
    let ids = [1, 2, 3];
    assert_eq!(order(&app, &ids), vec![1, 2, 3], "the tabs open in order");

    // Tab 1 dropped on the right half of tab 3: it goes after it.
    drag_onto(&mut app, 1, 3, true);
    assert_eq!(order(&app, &ids), vec![2, 3, 1], "after a drop on the right half");

    // Tab 3 dropped on the left half of tab 2: it goes before it.
    drag_onto(&mut app, 3, 2, false);
    assert_eq!(order(&app, &ids), vec![3, 2, 1], "before a drop on the left half");

    // Tab 3 dropped on the empty bar past the last tab: it goes to the end.
    let from = bounds(&app, "tab-3").center();
    let bar = bounds(&app, "tabbar");
    app.drag("id:tab-3", point(Points(bar.origin.x.0 + bar.size.width.0 - 20.0 - from.x.0), Points(0.0)), DragOptions::default()).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    assert_eq!(order(&app, &ids), vec![2, 1, 3], "after a drop past the last tab");

    // A page's tab goes between those of Log Spaces, and they go around it.
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    let all = ["1", "2", "3", "page-settings"];
    assert_eq!(order(&app, &all), ["2", "1", "3", "page-settings"], "a page opens at the end");
    drag_onto(&mut app, "page-settings", "1", false);
    assert_eq!(order(&app, &all), ["2", "page-settings", "1", "3"], "a page's tab before a Log Space's");
    drag_onto(&mut app, "2", "page-settings", true);
    assert_eq!(order(&app, &all), ["page-settings", "2", "1", "3"], "a Log Space's tab after a page's");

    // A drag that starts on the × moves nothing and closes nothing.
    let (x, to) = (bounds(&app, "close-tab-2").center(), bounds(&app, "tab-3").center());
    app.drag("id:close-tab-2", point(Points(to.x.0 + 10.0 - x.x.0), Points(0.0)), DragOptions::default()).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    assert_eq!(order(&app, &all), ["page-settings", "2", "1", "3"], "a drag from the ×");
    assert!(app.screen().layout("id:tab-grabbing").unwrap().is_none(), "nothing is held any more");

    // The keyboard goes in the order drawn: Settings is the first tab, and not the last.
    let settings = |app: &Headless| app.screen().count("id:settings-search").unwrap() > 0;
    for (key, shows) in [("mod+9", false), ("mod+1", true), ("ctrl+tab", false), ("ctrl+shift+tab", true)] {
        app.press_key(key).unwrap();
        app.wait(Duration::from_millis(400)).unwrap();
        assert_eq!(settings(&app), shows, "{key}");
    }

    // A tab closed lets go of its place: opened again it comes last of the Log Spaces, and so does a page.
    app.press("id:close-tab-2").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    app.press("id:space-2").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_eq!(order(&app, &all), ["page-settings", "1", "3", "2"], "a Log Space's tab closed and opened");
    app.press("id:close-tab-page-settings").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_eq!(order(&app, &all), ["1", "3", "2", "page-settings"], "a page closed and opened");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn file_views_keep_their_places_when_a_file_before_them_is_taken_out() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_tab_drag_files_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(700.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();

    // A Log Space of three files, the File Views of the last two open, Settings dragged between them.
    for n in 0..3 {
        let p = root.join(format!("svc-{n}.log"));
        std::fs::write(&p, format!("2026-12-08 10:00:0{n}.000 INFO service {n} ready\n")).unwrap();
        if n == 0 {
            open(&mut app, &p);
            continue;
        }
        app.right_click("id:space-1").unwrap();
        app.wait(Duration::from_millis(100)).unwrap();
        app.choose_menu_item("Add files…").unwrap();
        app.wait(Duration::from_millis(200)).unwrap();
        app.type_text("id:pk-input", &p.display().to_string()).unwrap();
        app.wait(Duration::from_millis(300)).unwrap();
        app.submit("id:pk-input").unwrap();
        app.wait(Duration::from_millis(1000)).unwrap();
    }
    for id in ["id:space-1-file-1", "id:space-1-file-2"] {
        // Twice: kept, not the Preview Tab.
        app.press(id).unwrap();
        app.press(id).unwrap();
        app.wait(Duration::from_millis(400)).unwrap();
    }
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    drag_onto(&mut app, "page-settings", "1-2", false);
    assert_eq!(order(&app, &["1", "1-1", "1-2", "page-settings"]), ["1", "1-1", "page-settings", "1-2"], "dragged");

    app.right_click("id:space-1-file-0").unwrap();
    app.wait(Duration::from_millis(100)).unwrap();
    app.choose_menu_item("Remove from Log Space").unwrap();
    app.wait(Duration::from_millis(1000)).unwrap();
    assert_eq!(order(&app, &["1", "1-0", "1-1", "page-settings"]), ["1", "1-0", "page-settings", "1-1"], "the first file taken out");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn compare_tabs_come_back_where_they_were_dragged() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_tab_drag_restart_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(None);
    let start = || {
        let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
        config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
        config.viewport = Size { width: Points(1300.0), height: Points(700.0) };
        config.environment.window = config.viewport;
        let mut app = Headless::start(config).unwrap();
        app.wait(Duration::from_millis(1000)).unwrap();
        app
    };
    let mut app = start();
    for n in 1..=2 {
        let p = root.join(format!("svc-{n}.log"));
        std::fs::write(&p, "2026-12-08 10:00:01.000 INFO START one\n2026-12-08 10:00:02.000 INFO START two\n").unwrap();
        open(&mut app, &p);
    }
    drop(app);

    // Two Compare tabs, in a file as written before the order was kept: they come after the Log Spaces.
    let file = root.join("cfg").join("spaces.json");
    let read = || serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let mut v = read();
    assert!(v.get("tab_order").is_none(), "no Compare tab, no order: {v}");
    let side = |run: usize| serde_json::json!({ "space": 1, "keyword": { "text": "START", "regex": false }, "run": run });
    v["compares"] = serde_json::json!([{ "id": 8, "left": side(0), "right": side(1) }, { "id": 9, "left": side(1), "right": side(0) }]);
    std::fs::write(&file, v.to_string()).unwrap();
    let mut app = start();
    let all = ["1", "2", "page-compare-8", "page-compare-9"];
    assert_eq!(order(&app, &all), all, "a file without an order");

    // Dragged among the Log Spaces, after a page that does not come back.
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    drag_onto(&mut app, "page-settings", "1", false);
    drag_onto(&mut app, "page-compare-9", "1", false);
    drag_onto(&mut app, "page-compare-8", "1", true);
    let dragged = ["page-compare-9", "1", "page-compare-8", "2"];
    assert_eq!(order(&app, &all), dragged, "dragged");
    app.wait(Duration::from_millis(1500)).unwrap();
    drop(app);
    assert_eq!(read()["tab_order"], serde_json::json!([{ "Compare": 9 }, { "Log": [1, null] }, { "Compare": 8 }, { "Log": [2, null] }]));

    let mut app = start();
    assert_eq!(order(&app, &all), dragged, "after a restart");
    // A tab opened now still goes to the end.
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_eq!(order(&app, &["page-compare-9", "2", "page-settings"]), ["page-compare-9", "2", "page-settings"], "a page opened after it");

    let _ = std::fs::remove_dir_all(&root);
}
