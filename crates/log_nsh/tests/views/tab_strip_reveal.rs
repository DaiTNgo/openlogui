//! The tab strip keeps the shown tab in sight (headless, `nsh-testing`): a
//! tab opened or shown from the sidebar scrolls the strip to it, while a
//! scroll the user made by hand stays until the shown tab changes. It comes
//! back into sight when the strip gets narrower (a dock, the window), and a
//! page's tab is kept in sight the same way.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

/// A node's horizontal extent: (x, right edge).
fn span(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("no {id}")).bounds;
    (b.origin.x.0, b.origin.x.0 + b.size.width.0)
}

/// Whether tab `id` lies whole inside the strip.
fn in_strip(app: &Headless, id: &str) -> bool {
    let (left, right) = span(app, "tabbar-scroll");
    let (x, end) = span(app, id);
    x >= left - 0.5 && end <= right + 0.5
}

fn open(app: &mut Headless, path: &std::path::Path) {
    app.press("id:open-files").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.type_text("id:pk-input", &path.display().to_string()).unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.submit("id:pk-input").unwrap();
    app.wait(Duration::from_millis(1000)).unwrap();
}

/// The app with ten Log Spaces open, the last one shown: more tabs than the strip is wide.
fn ten_tabs(name: &str) -> (Headless, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_strip_reveal_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1000.0), height: Points(700.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    for n in 1..=10 {
        let p = root.join(format!("service-{n:02}.log"));
        std::fs::write(&p, format!("2026-12-08 10:00:01.000 INFO service {n} ready\n")).unwrap();
        open(&mut app, &p);
    }
    app.wait(Duration::from_millis(300)).unwrap();
    (app, root)
}

fn assert_in_strip(app: &Headless, id: &str, when: &str) {
    assert!(in_strip(app, id), "{when}: {id} is not whole in the strip: strip {:?} tab {:?}", span(app, "tabbar-scroll"), span(app, id));
}

#[test]
fn the_shown_tab_scrolls_into_the_strip_and_a_hand_scroll_stays_until_it_changes() {
    let _serial = crate::serial();
    let (mut app, root) = ten_tabs("hand");

    // The strip overflows, and the last one opened shows.
    assert_in_strip(&app, "tab-10", "opened");

    // A hand scroll back to the start hides the last tab, and it stays hidden.
    app.wheel("id:tabbar-scroll", point(Points(-5000.0), Points(0.0))).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    assert!(!in_strip(&app, "tab-10"), "the hand scroll did not move the strip");
    app.wait(Duration::from_millis(300)).unwrap();
    assert!(!in_strip(&app, "tab-10"), "the strip moved again without a change of the shown tab");

    // Shown from the sidebar: the strip scrolls back to it.
    app.press("id:space-10").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert!(in_strip(&app, "tab-10"), "the tab shown from the sidebar is not in the strip");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_shown_tab_stays_whole_when_the_strip_gets_narrower() {
    let _serial = crate::serial();
    let (mut app, root) = ten_tabs("narrow");
    let shows = |app: &Headless, id: &str| app.screen().layout(id).unwrap().is_some();

    // The right dock hidden, then shown again: it takes its width from the strip.
    if shows(&app, "id:right-dock") {
        app.press("id:hide-right-dock").unwrap();
        app.wait(Duration::from_millis(400)).unwrap();
    }
    assert_in_strip(&app, "tab-10", "the right dock hidden");
    let wide = span(&app, "tabbar-scroll");
    app.press("id:dock-right").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    let strip = span(&app, "tabbar-scroll");
    assert!(strip.1 < wide.1 - 100.0, "the dock did not narrow the strip: {wide:?} -> {strip:?}");
    assert!(strip.1 <= span(&app, "right-dock").0 + 0.5, "the strip goes under the right dock");
    assert_in_strip(&app, "tab-10", "the right dock shown");

    // A narrower window does the same.
    app.set_viewport(Size { width: Points(900.0), height: Points(700.0) }).unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_in_strip(&app, "tab-10", "a narrower window");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_tab_of_a_page_scrolls_into_the_strip() {
    let _serial = crate::serial();
    let (mut app, root) = ten_tabs("page");

    app.press("id:space-1").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_in_strip(&app, "tab-1", "the first tab shown");

    // Settings opens a tab after all the others.
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_in_strip(&app, "tab-page-settings", "Settings opened");

    // Away to the first tab and back to the page, whose tab is open already.
    app.press("id:space-1").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_in_strip(&app, "tab-1", "back to the first tab");
    assert!(!in_strip(&app, "tab-page-settings"), "the strip is wide enough for all the tabs");
    app.press_key("mod+,").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_in_strip(&app, "tab-page-settings", "Settings shown again");

    // The page closed: the Log Space it covered shows, and so does its tab.
    app.press("id:close-tab-page-settings").unwrap();
    app.wait(Duration::from_millis(400)).unwrap();
    assert_in_strip(&app, "tab-1", "Settings closed");

    let _ = std::fs::remove_dir_all(&root);
}
