//! The view bar gives way by its own width, in the tiers of the status bars (headless, `nsh-testing`;
//! ADR-0050, responsive-and-hints 03). The bar here is its fullest without a Terminal: a Logcat Log
//! Space with a Scope that holds lines outside it, so the chip has its "Drop them now".

use log_core::adb::DeviceState;
use log_core::device::{self, FakeRemote};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const HEIGHT: f32 = 800.0;

/// Each tier at its narrowest width, a width in the last one, and the least the docks leave the log.
const FULL: (f32, &str) = (900.0, "Full");
const MEDIUM: (f32, &str) = (720.0, "Medium");
const NARROW: (f32, &str) = (560.0, "Narrow");
const TIGHT: (f32, &str) = (480.0, "Tight");
const LEAST: (f32, &str) = (360.0, "Tight");

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}: {:?}", texts(app));
}

/// The box of `id`: left, right, width, height. It is on screen and nothing around it cuts it.
fn whole(app: &Headless, id: &str) -> (f32, f32, f32, f32) {
    let l = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown: {:?}", texts(app)));
    assert!(!l.hidden && !l.clipped, "{id} is cut or hidden: {:?}", l.bounds);
    let (x, w, h) = (l.bounds.origin.x.0, l.bounds.size.width.0, l.bounds.size.height.0);
    assert!(w > 0.0, "{id} has no width");
    (x, x + w, w, h)
}

fn name(app: &Headless, id: &str) -> String {
    app.screen().accessibility(Some(&format!("id:{id}"))).unwrap().unwrap_or_else(|| panic!("{id} has no name")).name
}

/// Makes the window as wide as gives the view bar the width `want`, and checks the tier it says.
fn set_bar(app: &mut Headless, window: &mut f32, (want, tier): (f32, &str)) {
    // Twice: the window's other parts may give way as it narrows.
    for _ in 0..2 {
        let now = whole(app, "viewbar").2;
        *window += want - now;
        app.set_viewport(Size { width: Points(*window), height: Points(HEIGHT) }).unwrap();
        settle(app, 250);
    }
    let now = whole(app, "viewbar").2;
    assert!((now - want).abs() < 0.5, "the bar is {now} wide, not {want}");
    let said = app.screen().accessibility(Some("id:viewbar")).unwrap().unwrap().value;
    assert_eq!(said.as_deref(), Some(tier), "at {want}");
}

/// The bar's items, left to right: each whole, inside the bar and clear of the next.
const ITEMS: [&str; 8] = ["search-field", "go-to-time-slot", "scope-chip", "scope-chip-drop", "live-pause", "live-clear", "live-copy", "live-more"];

fn check(app: &Headless, at: f32) {
    let (left, right, _, _) = whole(app, "viewbar");
    let boxes = ITEMS.map(|id| (id, whole(app, id)));
    for (id, (x, end, ..)) in boxes {
        assert!(x >= left - 0.5 && end <= right + 0.5, "{at}: {id} ({x}..{end}) overflows the bar ({left}..{right})");
    }
    for pair in boxes.windows(2) {
        assert!(pair[0].1 .1 <= pair[1].1 .0 + 0.5, "{at}: {} lies over {}: {:?}", pair[0].0, pair[1].0, pair);
    }
    // Search keeps its arrows, inside its field.
    let field = whole(app, "search-field");
    for id in ["search-prev", "search-next"] {
        let b = whole(app, id);
        assert!(b.0 >= field.0 && b.1 <= field.1 + 0.5, "{at}: {id} leaves the field: {b:?} {field:?}");
    }
}

/// A Logcat Log Space following, one of its two lines held outside the Scope. The left dock is closed,
/// so the bar is as wide as the window.
fn logcat(tag: &str) -> (Headless, f32, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_view_bar_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58N12", "Pixel_7", DeviceState::Device)]));
    fake.put(
        "logcat",
        "2026-12-17 09:00:01.000 +0700  1234  1250 I ActivityManager: Start proc\n\
         2026-12-17 09:00:02.000 +0700  1234  1250 E MapsCore: tile fetch failed\n",
    );
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(HEIGHT) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press_key("mod+o").unwrap();
    until(&mut app, "Android devices", |a| shows(a, "pk-android-R58N12"));
    app.press("id:pk-android-follow-R58N12").unwrap();
    until(&mut app, "following", |a| shows(a, "cell-level-1") && shows(a, "live-pause"));
    settle(&mut app, 300);
    // The pointer over the cell is what the menu takes its value from.
    app.hover("id:cell-level-1").unwrap();
    app.right_click("id:cell-level-1").unwrap();
    settle(&mut app, 150);
    let hide = app.menu().unwrap_or_default().into_iter().map(|e| e.label).find(|l| l.starts_with("Hide level")).expect("Hide level");
    app.choose_menu_item(&hide).unwrap();
    until(&mut app, "lines held outside", |a| shows(a, "scope-chip-drop"));
    app.press("id:dock-spaces").unwrap();
    settle(&mut app, 300);
    let window = 1400.0;
    (app, window, root)
}

fn bar_at(tier: (f32, &str)) {
    let _serial = crate::serial();
    let (mut app, mut window, root) = logcat(&format!("{}_{}", tier.1, tier.0));
    set_bar(&mut app, &mut window, FULL);
    let height = whole(&app, "viewbar").3;
    let names = [name(&app, "live-sources"), name(&app, "scope-chip"), name(&app, "scope-chip-drop")];
    let full_sources = whole(&app, "live-sources").2;

    set_bar(&mut app, &mut window, tier);
    let at = tier.0;
    check(&app, at);
    assert_eq!(whole(&app, "viewbar").3, height, "{at}: the bar's height");
    // A compact item says what its full form says.
    assert_eq!([name(&app, "live-sources"), name(&app, "scope-chip"), name(&app, "scope-chip-drop")], names, "{at}");

    // Sources is an icon under Full.
    let sources = whole(&app, "live-sources").2;
    assert_eq!(sources < full_sources, at < FULL.0, "{at}: Sources is {sources} wide, {full_sources} at Full");
    // Go to time is an icon under Medium.
    assert_eq!(shows(&app, "go-to-time-open"), at < MEDIUM.0, "{at}");
    if at < MEDIUM.0 {
        assert!(name(&app, "go-to-time-open").starts_with("Go to time"), "{at}");
    }
    // The Scope chip is its icon and count under Narrow, and "Drop them now" says "Drop".
    let tight = at < NARROW.0;
    assert_eq!(texts(&app).iter().any(|t| t == "Drop"), tight, "{at}: {:?}", texts(&app));
    assert_eq!(texts(&app).iter().any(|t| t == "Drop them now"), !tight, "{at}: {:?}", texts(&app));
    assert_eq!(texts(&app).iter().any(|t| t.starts_with("Scope · ")), !tight, "{at}: {:?}", texts(&app));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn view_bar_full() {
    bar_at(FULL);
}

#[test]
fn view_bar_medium() {
    bar_at(MEDIUM);
}

#[test]
fn view_bar_narrow() {
    bar_at(NARROW);
}

#[test]
fn view_bar_tight() {
    bar_at(TIGHT);
}

#[test]
fn view_bar_at_the_least_the_docks_leave() {
    bar_at(LEAST);
}

/// What is typed, and the focus, stay through a tier change; the compact Go to time opens from its icon or
/// Ctrl+G, inside the bar, and Escape closes it.
#[test]
fn typed_text_and_focus_survive_a_tier_change() {
    let _serial = crate::serial();
    let (mut app, mut window, root) = logcat("typed");
    set_bar(&mut app, &mut window, FULL);
    app.type_text("id:search", "tile").unwrap();
    app.type_text("id:go-to-time-input", "09:00").unwrap();
    settle(&mut app, 200);
    let typed = |app: &Headless| {
        assert_eq!(app.screen().input_text("id:search"), Ok(Some("tile")));
        assert_eq!(app.screen().input_text("id:go-to-time-input"), Ok(Some("09:00")));
    };

    // The field had the focus: it stays open in the narrower tier.
    set_bar(&mut app, &mut window, NARROW);
    typed(&app);
    assert!(!shows(&app, "go-to-time-open"), "the focused field stays open");
    let (bar, field) = (whole(&app, "viewbar"), whole(&app, "go-to-time"));
    assert!(field.0 >= bar.0 && field.1 <= bar.1 + 0.5, "the open field leaves the bar: {field:?} {bar:?}");

    // Escape closes it; the text waits; the icon and Ctrl+G open it again.
    app.press_key("escape").unwrap();
    until(&mut app, "closed", |a| shows(a, "go-to-time-open"));
    // The closed field takes no input, so its text is read once it opens.
    assert_eq!(app.screen().input_text("id:search"), Ok(Some("tile")));
    app.press("id:go-to-time-open").unwrap();
    until(&mut app, "opened by the icon", |a| !shows(a, "go-to-time-open"));
    typed(&app);
    set_bar(&mut app, &mut window, LEAST);
    let (bar, field) = (whole(&app, "viewbar"), whole(&app, "go-to-time"));
    assert!(field.0 >= bar.0 && field.1 <= bar.1 + 0.5, "the open field leaves the bar: {field:?} {bar:?}");
    app.press_key("escape").unwrap();
    until(&mut app, "closed again", |a| shows(a, "go-to-time-open"));
    app.press_key("ctrl+g").unwrap();
    until(&mut app, "opened by Ctrl+G", |a| !shows(a, "go-to-time-open"));
    set_bar(&mut app, &mut window, FULL);
    typed(&app);
    let _ = std::fs::remove_dir_all(root);
}
