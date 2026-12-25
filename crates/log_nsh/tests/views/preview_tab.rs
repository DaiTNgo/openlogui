//! The Preview Tab (ADR-0056, `.scratch/preview-tab`): a press on a row of the sidebar shows a Log Space in
//! one tab that the next one takes the place of; a double click, the menu, a drag or work in it keeps it.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

const FILES: [(&str, usize); 4] = [("a", 3), ("b", 4), ("c", 5), ("d", 6)];

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The tabs of the strip from left to right, by Log Space.
fn tabs(app: &Headless) -> Vec<u64> {
    let mut v: Vec<(f32, u64)> = (1..=4).filter_map(|i| Some((app.screen().layout(&format!("id:tab-{i}")).ok()??.bounds.origin.x.0, i))).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|(_, i)| i).collect()
}

/// The Log Space (its name) whose tab says it is the Preview Tab.
fn preview(app: &Headless) -> Option<&'static str> {
    let on: Vec<_> = FILES.iter().map(|(n, _)| *n).filter(|n| shows(app, &format!("label:{n}.log — preview"))).collect();
    assert!(on.len() <= 1, "one Preview Tab: {on:?}");
    on.first().copied()
}

/// One press on the row of the Log Space `i`, once its lines show; apart from the press before.
fn look(app: &mut Headless, i: usize) {
    settle(app, 700);
    app.press(&format!("id:space-{i}")).unwrap();
    let lines = format!("label:{} lines", FILES[i - 1].1);
    until(app, &lines, |a| shows(a, &lines) && shows(a, &format!("id:tab-{i}")));
    settle(app, 200);
}

fn launch() -> Headless {
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 800);
    app
}

/// Four Log Spaces on the sidebar, a.log to d.log, none with a tab.
fn start(root: &Path) -> Headless {
    // SAFETY: under `serial()`, before the engine starts.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut app = launch();
    for (name, n) in FILES {
        let f = root.join(format!("{name}.log"));
        let lines: String = (0..n).map(|i| format!("2026-12-08 10:00:{:02}.000 INFO {name} line {i}\n", i + 1)).collect();
        std::fs::write(&f, lines).unwrap();
        app.press("id:open-files").unwrap();
        settle(&mut app, 200);
        app.type_text("id:pk-input", &f.display().to_string()).unwrap();
        settle(&mut app, 200);
        app.submit("id:pk-input").unwrap();
        until(&mut app, "opened", |a| shows(a, &format!("label:{n} lines")));
    }
    assert_eq!(preview(&app), None, "Open Files opens kept tabs");
    assert_eq!(tabs(&app), [1, 2, 3, 4]);
    for i in 1..=4 {
        app.press(&format!("id:close-tab-{i}")).unwrap();
        settle(&mut app, 150);
    }
    assert_eq!(tabs(&app), [] as [u64; 0]);
    app
}

/// The name of a menu item, without the Shortcut after it, which each platform writes its own way.
fn name(label: &str) -> String {
    label.split("  ").next().unwrap_or_default().to_string()
}

fn choose(app: &mut Headless, item: &str) {
    let label = app.menu().unwrap_or_default().into_iter().map(|e| e.label).find(|l| name(l) == item).unwrap_or_else(|| panic!("no {item}"));
    app.choose_menu_item(&label).unwrap();
}

#[test]
fn the_next_log_looked_at_takes_the_place_of_the_preview_tab() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    look(&mut app, 1);
    assert_eq!((tabs(&app), preview(&app)), (vec![1], Some("a")));
    look(&mut app, 2);
    assert_eq!((tabs(&app), preview(&app)), (vec![2], Some("b")));

    // A double click on the row keeps it, and the next one opens beside it.
    settle(&mut app, 700);
    app.press("id:space-2").unwrap();
    app.press("id:space-2").unwrap();
    settle(&mut app, 200);
    assert_eq!((tabs(&app), preview(&app)), (vec![2], None));
    look(&mut app, 3);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 3], Some("c")));

    // A Log Space with a tab shows in it; the Preview Tab stays.
    look(&mut app, 2);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 3], Some("c")));

    // The menu keeps it; it is offered only while it is the Preview Tab.
    app.right_click("id:tab-3").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Keep Tab").unwrap();
    settle(&mut app, 100);
    assert_eq!(preview(&app), None);
    app.right_click("id:tab-3").unwrap();
    settle(&mut app, 100);
    let labels: Vec<_> = app.menu().unwrap_or_default().into_iter().map(|e| name(&e.label)).collect();
    assert!(!labels.iter().any(|l| l == "Keep Tab") && labels.iter().any(|l| l == "Close All Tabs"), "{labels:?}");
    choose(&mut app, "Close Tab");
    settle(&mut app, 200);

    // A double click on its tab keeps it too.
    look(&mut app, 4);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 4], Some("d")));
    settle(&mut app, 700);
    app.press("id:tab-4").unwrap();
    settle(&mut app, 700);
    assert_eq!(preview(&app), Some("d"), "one press only shows it");
    app.press("id:tab-4").unwrap();
    app.press("id:tab-4").unwrap();
    settle(&mut app, 200);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 4], None));
}

#[test]
fn the_last_of_rows_pressed_fast_is_the_one_that_shows() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    for i in [1, 2, 3] {
        app.press(&format!("id:space-{i}")).unwrap();
    }
    until(&mut app, "c.log", |a| shows(a, "label:5 lines"));
    settle(&mut app, 700);
    assert_eq!((tabs(&app), preview(&app)), (vec![3], Some("c")));
    // A double click before its lines were read.
    app.press("id:space-4").unwrap();
    app.press("id:space-4").unwrap();
    until(&mut app, "d.log", |a| shows(a, "label:6 lines"));
    settle(&mut app, 300);
    assert_eq!((tabs(&app), preview(&app)), (vec![4], None), "it took the place of c.log, and is kept");
    // Pressed, closed and pressed again at once: it opens.
    settle(&mut app, 700);
    app.press("id:space-4").unwrap();
    app.press("id:close-tab-4").unwrap();
    app.press("id:space-4").unwrap();
    until(&mut app, "d.log again", |a| shows(a, "id:tab-4") && shows(a, "label:6 lines"));
    assert_eq!(preview(&app), Some("d"));
}

#[test]
fn work_in_the_preview_tab_keeps_it() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    // Scrolling, selecting a line, a dock and other tabs are only looking.
    look(&mut app, 1);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press("id:dock-spaces").unwrap();
    settle(&mut app, 300);
    assert_eq!(preview(&app), Some("a"));
    // A Search.
    app.type_text("id:search", "line").unwrap();
    settle(&mut app, 300);
    assert_eq!(preview(&app), None);
    look(&mut app, 2);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 2], Some("b")));
    // A Filter.
    app.press("id:fcol-level").unwrap();
    until(&mut app, "the values", |a| shows(a, "id:fval-level-info"));
    assert_eq!(preview(&app), Some("b"));
    app.press("id:fval-level-info").unwrap();
    settle(&mut app, 300);
    assert_eq!(preview(&app), None);
    // Its Filter is put back when it shows again: that is not work.
    app.press("id:close-tab-2").unwrap();
    look(&mut app, 2);
    settle(&mut app, 500);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 2], Some("b")));
    look(&mut app, 1);
    app.press("id:tab-2").unwrap();
    settle(&mut app, 500);
    assert_eq!(preview(&app), Some("b"));
    look(&mut app, 3);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 3], Some("c")));
}

#[test]
fn the_preview_tab_comes_back_after_a_restart() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    look(&mut app, 1);
    settle(&mut app, 700);
    app.press("id:tab-1").unwrap();
    app.press("id:tab-1").unwrap();
    look(&mut app, 2);
    settle(&mut app, 1200);
    drop(app);
    log_core::files::config_file::flush();
    let mut app = launch();
    until(&mut app, "b.log", |a| shows(a, "label:4 lines"));
    settle(&mut app, 300);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 2], Some("b")));
    look(&mut app, 3);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 3], Some("c")));
}

#[test]
fn close_other_and_all_tabs_close_pages_too() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    look(&mut app, 1);
    settle(&mut app, 700);
    app.press("id:tab-1").unwrap();
    app.press("id:tab-1").unwrap();
    look(&mut app, 2);
    app.press_key("cmd+,").unwrap();
    until(&mut app, "Settings", |a| shows(a, "id:tab-page-settings"));
    // From the page in front: it is the one kept.
    app.right_click("id:tab-page-settings").unwrap();
    settle(&mut app, 100);
    let labels: Vec<_> = app.menu().unwrap_or_default().into_iter().map(|e| name(&e.label)).filter(|l| !l.is_empty()).collect();
    assert_eq!(labels, ["Close Tab", "Close Other Tabs", "Close All Tabs"]);
    choose(&mut app, "Close Other Tabs");
    settle(&mut app, 400);
    assert!(tabs(&app).is_empty() && shows(&app, "id:tab-page-settings"), "{:?}", texts(&app));
    // From a log: the page closes, the log shows.
    look(&mut app, 3);
    app.press("id:tab-page-settings").unwrap();
    settle(&mut app, 200);
    app.right_click("id:tab-3").unwrap();
    settle(&mut app, 100);
    choose(&mut app, "Close Other Tabs");
    settle(&mut app, 400);
    assert_eq!(tabs(&app), [3]);
    assert!(!shows(&app, "id:tab-page-settings") && shows(&app, "label:5 lines"), "{:?}", texts(&app));
    // All.
    app.press_key("cmd+,").unwrap();
    until(&mut app, "Settings", |a| shows(a, "id:tab-page-settings"));
    app.right_click("id:tab-3").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Close All Tabs").unwrap();
    settle(&mut app, 400);
    assert!(tabs(&app).is_empty() && !shows(&app, "id:tab-page-settings"), "{:?}", texts(&app));
}

/// Bookmark, Highlight Rule, column, Focus Find…: each on a new Preview Tab.
#[test]
fn each_kind_of_work_keeps_the_tab() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    let kept = |app: &mut Headless, what: &str| {
        settle(app, 400);
        assert_eq!(preview(app), None, "{what} keeps the tab");
    };
    // Selecting a line and copying it is looking; the Bookmark is work, and stays so when undone.
    look(&mut app, 1);
    app.press("id:gutter-1").unwrap();
    app.press_key("mod+c").unwrap();
    app.press_key("mod+j").unwrap();
    settle(&mut app, 400);
    app.press_key("mod+j").unwrap();
    settle(&mut app, 400);
    assert_eq!(preview(&app), Some("a"));
    app.press("id:gutter-1").unwrap();
    app.press_key("b").unwrap();
    kept(&mut app, "a Bookmark");
    app.press_key("mod+z").unwrap();
    kept(&mut app, "a Bookmark taken back");

    look(&mut app, 2);
    assert_eq!(preview(&app), Some("b"));
    app.press("id:panel-highlights").unwrap();
    settle(&mut app, 200);
    app.press("id:hl-new").unwrap();
    app.type_text("id:hl-new-input", "LEVEL = WARN").unwrap();
    settle(&mut app, 200);
    assert_eq!(preview(&app), Some("b"), "not added yet");
    app.press("id:hl-add").unwrap();
    kept(&mut app, "a Highlight Rule");

    look(&mut app, 3);
    assert_eq!(preview(&app), Some("c"));
    app.press("id:panel-columns").unwrap();
    settle(&mut app, 200);
    app.press("id:col-width-level").unwrap();
    settle(&mut app, 200);
    app.press("id:col-width-px-plus").unwrap();
    kept(&mut app, "a column's width");

    // A Log Space with old Bookmarks and Rules is looked at like any other.
    app.press("id:close-tab-2").unwrap();
    look(&mut app, 2);
    settle(&mut app, 500);
    assert_eq!(preview(&app), Some("b"));
}

/// Put somewhere by hand it stays; and the next one takes the place of a Preview Tab in a dragged strip.
#[test]
fn a_dragged_tab_is_kept_and_a_replaced_one_keeps_its_place() {
    use nsh_core::geometry::point;
    use nsh_testing::DragOptions;
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let mut app = start(root.path());
    let twice = |app: &mut Headless, i: usize| {
        look(app, i);
        settle(app, 700);
        app.press(&format!("id:tab-{i}")).unwrap();
        app.press(&format!("id:tab-{i}")).unwrap();
        settle(app, 200);
    };
    let onto = |app: &mut Headless, from: usize, to: usize| {
        let b = |app: &Headless, i: usize| app.screen().layout(&format!("id:tab-{i}")).unwrap().unwrap().bounds;
        let (f, t) = (b(app, from), b(app, to));
        let dx = t.origin.x.0 + 4.0 - f.center().x.0;
        app.drag(&format!("id:tab-{from}"), point(Points(dx), Points(0.0)), DragOptions::default()).unwrap();
        settle(app, 300);
    };
    twice(&mut app, 1);
    look(&mut app, 2);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 2], Some("b")));
    onto(&mut app, 2, 1);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 1], None));
    look(&mut app, 3);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 1, 3], Some("c")));
    // A kept tab goes behind it: the Preview Tab is in the middle, and the next one too.
    onto(&mut app, 3, 1);
    look(&mut app, 4);
    assert_eq!((tabs(&app), preview(&app)), (vec![2, 3, 1, 4], Some("d")));
    onto(&mut app, 1, 2);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 2, 3, 4], Some("d")));
    app.press("id:close-tab-3").unwrap();
    look(&mut app, 3);
    assert_eq!((tabs(&app), preview(&app)), (vec![1, 2, 3], Some("c")));
}
