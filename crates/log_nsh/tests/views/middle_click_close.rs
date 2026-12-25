//! A middle click closes a tab that has a ×, and only such a tab (headless,
//! `nsh-testing`): a main tab and a Focus Tab close; a Focus Tab alone in its
//! group and the Inspector's tab stay. No other button closes one.
//! Closing by × one after another needs no move of the pointer.

use nsh_core::MouseButton;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless) {
    app.wait(Duration::from_millis(300)).unwrap();
}

fn click(app: &mut Headless, id: &str, button: MouseButton) {
    app.press_button(&format!("id:{id}"), None, button).unwrap();
    settle(app);
}

/// The app on a small log with the Bottom View shown, its files in the folder `name` (the folder, too).
fn start(name: &str) -> (Headless, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    std::fs::write(root.join("cfg/bottom_tabs.tsv"), "lists\t1 2 3 4\nlist\t4\n").unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    // SAFETY: set before the engine starts; `serial()` keeps other tests out.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1800.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    app.press("id:bottom-view").unwrap();
    settle(&mut app);
    (app, root)
}

/// Where the middle of `id` is across the window.
fn middle_x(app: &Headless, id: &str) -> f32 {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not on screen")).bounds;
    b.origin.x.0 + b.size.width.0 / 2.0
}

/// Closes `ids` by their × in turn, the pointer put on the first tab only: each next × shows by itself where the last one was.
fn close_in_turn(app: &mut Headless, ids: &[(&str, &str)]) {
    app.hover(&format!("id:{}", ids[0].0)).unwrap();
    settle(app);
    let at = middle_x(app, ids[0].1);
    for (tab, close) in ids {
        assert!(shows(app, close), "{close} shows with the pointer at rest");
        assert!((middle_x(app, close) - at).abs() < 6.0, "{close} is where the last × was: {} for {at}", middle_x(app, close));
        app.press(&format!("id:{close}")).unwrap();
        settle(app);
        assert!(!shows(app, tab), "{tab} closed");
    }
}

#[test]
fn tabs_close_one_after_another_with_the_pointer_at_rest() {
    let _serial = crate::serial();
    let (mut app, root) = start("close_in_turn");
    app.press("id:focus-tab-1").unwrap();
    for _ in 0..4 {
        app.press("id:new-focus-tab").unwrap();
        settle(&mut app);
    }
    close_in_turn(&mut app, &[("focus-tab-2", "focus-tab-2-close"), ("focus-tab-3", "focus-tab-3-close"), ("focus-tab-4", "focus-tab-4-close")]);
    assert!(shows(&app, "focus-tab-5-close"), "the last one shows its × too");
    // The pointer elsewhere: no × stays behind.
    app.hover("id:focus-tab-1").unwrap();
    settle(&mut app);
    assert!(!shows(&app, "focus-tab-5-close") && shows(&app, "focus-tab-1-close"));

    app.press("id:bv-tab-bm").unwrap();
    app.wait(Duration::from_millis(600)).unwrap();
    close_in_turn(&mut app, &[("fp-bookmarks-2", "bm-list-2-close"), ("fp-bookmarks-3", "bm-list-3-close")]);
    assert!(shows(&app, "bm-list-4-close"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_middle_click_closes_a_tab_that_has_a_close_box() {
    let _serial = crate::serial();
    let (mut app, root) = start("middle_click");

    // A Focus Tab alone has no ×: it stays.
    click(&mut app, "focus-tab-1", MouseButton::Middle);
    assert!(shows(&app, "focus-tab-1"), "alone, it cannot close");
    // Nor has the Inspector's tab.
    click(&mut app, "bv-tab-insp", MouseButton::Middle);
    assert!(shows(&app, "bv-tab-insp"), "the Inspector's tab never closes");

    // With two Focus Tabs, the middle button closes the one clicked.
    app.press("id:focus-tab-1").unwrap();
    app.press("id:new-focus-tab").unwrap();
    settle(&mut app);
    assert!(shows(&app, "focus-tab-2"));
    click(&mut app, "focus-tab-2", MouseButton::Forward);
    assert!(shows(&app, "focus-tab-2"), "forward is not the middle button");
    click(&mut app, "focus-tab-2", MouseButton::Middle);
    assert!(!shows(&app, "focus-tab-2") && shows(&app, "focus-tab-1"));

    // The main tab bar.
    assert!(shows(&app, "tab-1"));
    click(&mut app, "tab-1", MouseButton::Forward);
    assert!(shows(&app, "tab-1"), "forward is not the middle button");
    click(&mut app, "tab-1", MouseButton::Middle);
    assert!(!shows(&app, "tab-1"), "a middle click closes the tab");

    let _ = std::fs::remove_dir_all(&root);
}
