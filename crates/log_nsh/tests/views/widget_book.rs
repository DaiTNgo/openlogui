//! The Widget Book (`log_nsh --widget-book`, `src/kit/book/`) opens, shows each group, and holds every builder of `kit/`.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::time::Duration;

#[test]
fn every_group_of_the_book_opens() {
    let _serial = crate::serial();
    let mut config = EngineConfig::new(Root::of::<log_nsh::kit::WidgetBook>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1200.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    for (id, title, first) in [
        ("buttons", "Button", "btn"),
        ("button-parts", "Button parts", "split_btn"),
        ("segments", "Segments", "segments"),
        ("switches", "Switch and Checkbox", "switch"),
        ("chips", "Chips", "chip"),
        ("fields", "Fields", "field"),
        ("text", "Text", "ui"),
        ("headings", "Headings and labels", "heading"),
        ("surfaces", "Cards and dialogs", "card"),
        ("rows", "Bars and rows", "small_bar"),
        ("menus", "Menus and tooltips", "menu_row"),
        ("marks", "Marks", "icon"),
    ] {
        app.press(&format!("id:book-nav-{id}")).unwrap();
        app.wait(Duration::from_millis(50)).unwrap();
        assert_eq!(app.screen().count(&format!("id:book-{first}")).unwrap(), 1, "{title}: {:?}", app.screen().texts());
    }
    // Only the builders with a double stay.
    app.press("id:book-nav-menus").unwrap();
    app.press("id:book-only-overlaps").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();
    assert_eq!(app.screen().count("id:book-menu_row").unwrap(), 0);
    assert_eq!(app.screen().count("id:book-tip").unwrap(), 1);
    // A group with none says so.
    app.press("id:book-nav-segments").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();
    assert!(app.screen().texts().iter().any(|t| t.to_string() == "Nothing in this group is done twice."), "{:?}", app.screen().texts());
}

/// A builder is a `pub(crate) fn` of `kit/*.rs` that gives something to draw. One marked `dead_code` has no user to show.
#[test]
fn every_kit_builder_is_in_the_book() {
    let kit = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/kit");
    let book = std::fs::read_to_string(kit.join("book/pages.rs")).unwrap();
    let mut missing = Vec::new();
    let mut seen = 0;
    for e in std::fs::read_dir(&kit).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let src = std::fs::read_to_string(&p).unwrap();
        for (at, _) in src.match_indices("\npub(crate) fn ") {
            let rest = &src[at + "\npub(crate) fn ".len()..];
            let name = &rest[..rest.find(['(', '<']).unwrap()];
            let head = &rest[..rest.find(" {\n").unwrap_or(rest.len())];
            let gives = head.rsplit("-> ").next().unwrap_or_default();
            let draws = ["View", "Text", "Input", "Btn", "Switch", "Checkbox", "Dialog"].contains(&gives) || gives.starts_with("Segment") || gives.ends_with("Element") || gives.ends_with("Svg");
            let dead = src[..at].lines().next_back().is_some_and(|l| l.contains("dead_code"));
            if draws && !dead {
                seen += 1;
                if !book.contains(&format!("\"{name}\"")) {
                    missing.push(name.to_string());
                }
            }
        }
    }
    assert!(seen > 60, "the builders were not read: {seen}");
    assert!(missing.is_empty(), "add to src/kit/book/pages.rs, beside the builders of the same purpose: {missing:?}");
}
