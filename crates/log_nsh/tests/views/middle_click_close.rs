//! A middle click closes a tab that has a ×, and only such a tab (headless,
//! `nsh-testing`): a main tab and a Focus Tab close; a Focus Tab alone in its
//! group and the Inspector's tab stay. No other button closes one.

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

#[test]
fn a_middle_click_closes_a_tab_that_has_a_close_box() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_middle_click_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let log = root.join("api.log");
    std::fs::write(&log, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    // SAFETY: set before the engine starts; `serial()` keeps other tests out.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();
    app.press("id:bottom-view").unwrap();
    settle(&mut app);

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
