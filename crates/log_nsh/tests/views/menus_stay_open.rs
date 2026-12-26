//! A native menu stays open when the view that opened it is made again under it, and what is picked acts on the
//! tab it was opened on, also when another one closed meanwhile (coding-guides-review 09). The Agent Group's and the
//! Pattern's are in `terminal_commands/agent_groups.rs` and `live/patterns_live.rs`.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::time::Duration;

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if ok(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("{what} never happened: {:?}", app.screen().texts());
}

/// Picks the item whose label starts with `label` (a Shortcut may follow it).
fn pick(app: &mut Headless, label: &str) {
    let items = app.menu().unwrap_or_else(|| panic!("no menu is open to pick {label} in"));
    let whole = items.iter().find(|e| e.label.starts_with(label)).unwrap_or_else(|| panic!("no {label}")).label.clone();
    app.choose_menu_item(&whole).unwrap();
    settle(app, 300);
}

/// The app with an empty config folder, and `logs` small log files beside it.
fn start(name: &str, logs: usize) -> (Headless, Vec<PathBuf>) {
    let root = std::env::temp_dir().join(format!("log_nsh_menus_stay_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let paths: Vec<PathBuf> = (1..=logs)
        .map(|n| {
            let p = root.join(format!("app-{n}.log"));
            std::fs::write(&p, "2026-12-08 10:00:01.000 INFO api one\n2026-12-08 10:00:02.000 INFO api two\n").unwrap();
            p
        })
        .collect();
    // SAFETY: set before the engine starts, under the binary's `serial()` lock.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(paths[0].clone()));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "the first log", |a| shows(a, "tab-1"));
    for (i, p) in paths.iter().enumerate().skip(1) {
        app.press("id:open-files").unwrap();
        settle(&mut app, 200);
        app.type_text("id:pk-input", &p.display().to_string()).unwrap();
        settle(&mut app, 200);
        app.submit("id:pk-input").unwrap();
        until(&mut app, "the next log", |a| shows(a, &format!("tab-{}", i + 1)));
    }
    settle(&mut app, 300);
    (app, paths)
}

#[test]
fn a_log_space_tabs_menu() {
    let _serial = crate::serial();
    let (mut app, _) = start("tab", 3);
    app.right_click("id:tab-2").unwrap();
    app.press("id:close-tab-1").unwrap();
    until(&mut app, "tab 1 closed", |a| !shows(a, "tab-1"));
    pick(&mut app, "Close Tab");
    assert!(!shows(&app, "tab-2") && shows(&app, "tab-3"), "the tab it was opened on closes: {:?}", app.screen().texts());
}

/// The ⋯ of a Log Space's row shows only under the pointer. On Windows an open menu takes the pointer from the
/// window, so the ⋯ goes the moment its menu is up: the menu stays.
#[test]
fn a_log_space_rows_more_menu() {
    let _serial = crate::serial();
    let (mut app, _) = start("more", 1);
    app.hover("id:space-1").unwrap();
    until(&mut app, "the row's ⋯", |a| shows(a, "row-more-1-space"));
    app.press("id:row-more-1-space").unwrap();
    app.hover("id:msg-1").unwrap();
    until(&mut app, "the ⋯ gone", |a| !shows(a, "row-more-1-space"));
    pick(&mut app, "Remove Log Space");
    until(&mut app, "the Log Space removed", |a| !shows(a, "space-1"));
}

#[test]
fn a_focus_tabs_menu() {
    let _serial = crate::serial();
    let (mut app, _) = start("focus", 1);
    app.press("id:bottom-view").unwrap();
    settle(&mut app, 200);
    app.press("id:new-focus-tab").unwrap();
    settle(&mut app, 200);
    app.press("id:new-focus-tab").unwrap();
    until(&mut app, "three Focus Tabs", |a| shows(a, "focus-tab-3"));
    app.right_click("id:focus-tab-2").unwrap();
    app.hover("id:focus-tab-1").unwrap();
    settle(&mut app, 100);
    app.press("id:focus-tab-1 >> label:Close tab").unwrap();
    until(&mut app, "Focus Tab 1 closed", |a| !shows(a, "focus-tab-1"));
    pick(&mut app, "Close tab");
    // The one left is numbered 1 again: it was the third.
    assert!(!shows(&app, "focus-tab-2") && !shows(&app, "focus-tab-3") && shows(&app, "focus-tab-1"), "{:?}", app.screen().texts());
}

#[test]
fn a_bookmarks_lists_menu() {
    let _serial = crate::serial();
    let (mut app, _) = start("list", 1);
    app.press_key("mod+shift+b").unwrap();
    settle(&mut app, 200);
    app.press("id:gutter-1").unwrap();
    app.press_key("b").unwrap();
    settle(&mut app, 200);
    app.press("id:new-bookmarks").unwrap();
    until(&mut app, "a second list", |a| shows(a, "fp-bookmarks-2"));
    // Another list shown: the tab row is drawn anew.
    app.right_click("id:fp-bookmarks-2").unwrap();
    app.press("id:fp-bookmarks").unwrap();
    until(&mut app, "the first list shows", |a| shows(a, "bm-card-1"));
    pick(&mut app, "Close list");
    assert!(shows(&app, "fp-bookmarks") && !shows(&app, "fp-bookmarks-2"), "{:?}", app.screen().texts());
}
