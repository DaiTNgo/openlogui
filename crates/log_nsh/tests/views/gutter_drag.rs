//! A drag in the gutter that scrolls (headless, `nsh-testing`): turning the wheel with the button
//! held selects the lines that went by, the pointer still or not; held at the edge of the list it
//! scrolls by itself; a drag counts rows as tall as Density makes them; a click selects one line.
//! What is selected is read from the Bookmark B makes of it.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

const LINES: usize = 400;

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// The app on a log of `LINES` lines, with these settings and the Bookmarks tab open.
fn start(tag: &str, settings: &str) -> Headless {
    let dir = std::env::temp_dir().join(format!("log_nsh_gutter_drag_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("cfg")).unwrap();
    std::fs::write(dir.join("cfg/settings.tsv"), settings).unwrap();
    let log: String = (0..LINES).map(|i| format!("2026-12-08 10:{:02}:{:02}.000 INFO api step {}\n", i / 60, i % 60, i + 1)).collect();
    std::fs::write(dir.join("app.log"), log).unwrap();
    // SAFETY: set before the engine starts; the tests of this binary run one at a time (`serial`).
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", dir.join("cfg")) };
    log_nsh::set_open_path(Some(dir.join("app.log")));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app.press_key("mod+shift+b").unwrap();
    settle(&mut app, 200);
    app
}

/// Presses B: the first and last line of the Bookmark made, which is taken back.
fn selected(app: &mut Headless) -> (usize, usize) {
    app.press_key("b").unwrap();
    settle(app, 200);
    let texts: Vec<String> = app.screen().texts().into_iter().map(str::to_string).collect();
    let said = texts.iter().find_map(|t| t.strip_prefix(": ").filter(|t| t.starts_with(|c: char| c.is_ascii_digit()))).unwrap_or_else(|| panic!("no Bookmark: {texts:?}")).to_string();
    app.press_key("mod+z").unwrap();
    settle(app, 200);
    let mut ends = said.split('–').map(|n| n.parse().unwrap());
    let a = ends.next().unwrap();
    (a, ends.next().unwrap_or(a))
}

fn down(rows: f32, row_h: f32) -> nsh_core::geometry::Point<Points> {
    point(Points(0.0), Points(rows * row_h))
}

#[test]
fn the_wheel_with_the_button_held_selects_the_lines_that_went_by() {
    let _serial = crate::serial();
    let mut app = start("wheel", "");
    let h = log_nsh::view::ROW_H;

    // Two rows down, then 100 rows of wheel: the row the drag began on is gone from the screen.
    app.drag_and_hold("id:gutter-3", down(2.0, h), Default::default()).unwrap();
    app.wheel("id:grid", down(100.0, h)).unwrap();
    settle(&mut app, 100);
    assert!(shows(&app, "gutter-105"), "it scrolled");
    app.drop_held().unwrap();
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (3, 105));

    // Back up past where it began.
    app.drag_and_hold("id:gutter-110", down(2.0, h), Default::default()).unwrap();
    app.wheel("id:grid", down(-50.0, h)).unwrap();
    settle(&mut app, 100);
    app.drop_held().unwrap();
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (62, 110));
}

#[test]
fn a_still_pointer_selects_as_the_wheel_turns_and_a_click_selects_one_line() {
    let _serial = crate::serial();
    let mut app = start("still", "");
    let h = log_nsh::view::ROW_H;
    app.drag_and_hold("id:gutter-3", down(0.0, h), Default::default()).unwrap();
    app.wheel("id:grid", down(10.0, h)).unwrap();
    settle(&mut app, 100);
    app.drop_held().unwrap();
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (3, 13));

    // The next click is a click again.
    app.press("id:gutter-15").unwrap();
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (15, 15));
}

#[test]
fn held_past_the_bottom_edge_the_list_scrolls_by_itself_to_its_end() {
    let _serial = crate::serial();
    let mut app = start("edge", "");
    assert!(!shows(&app, &format!("gutter-{LINES}")));
    app.drag_and_hold("id:gutter-3", point(Points(0.0), Points(850.0)), Default::default()).unwrap();
    settle(&mut app, 5000);
    assert!(shows(&app, &format!("gutter-{LINES}")), "it scrolls by itself");
    app.drop_held().unwrap();
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (3, LINES));
    // Let go, it stands still: scrolled back up, line 1 stays in view.
    app.wheel("id:grid", point(Points(0.0), Points(-20000.0))).unwrap();
    settle(&mut app, 1000);
    app.press("id:gutter-1").unwrap();
    assert_eq!(selected(&mut app), (1, 1));
}

#[test]
fn a_drag_counts_rows_as_tall_as_density_makes_them() {
    let _serial = crate::serial();
    let mut app = start("compact", "density\tcompact\n");
    app.drag("id:gutter-3", down(10.0, 18.0), Default::default()).unwrap();
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (3, 13));
}

#[test]
fn a_drag_in_a_focus_tab_follows_its_scroll_too() {
    let _serial = crate::serial();
    let mut app = start("pane", "");
    app.press("id:bv-tab-fp").unwrap();
    settle(&mut app, 200);
    app.type_text("id:search", "step").unwrap();
    settle(&mut app, 1500);
    // A list just filled is at its end: up to its first line.
    app.wheel("id:fp-list", point(Points(0.0), Points(-20000.0))).unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "fp-gutter-2"), "{:?}", app.screen().texts());
    // A click takes the keyboard out of Search, for B.
    app.press("id:fp-gutter-1").unwrap();
    settle(&mut app, 200);
    let h = log_nsh::view::ROW_H;
    app.drag_and_hold("id:fp-gutter-2", down(1.0, h), Default::default()).unwrap();
    app.wheel("id:fp-list", down(40.0, h)).unwrap();
    settle(&mut app, 100);
    app.drop_held().unwrap();
    settle(&mut app, 100);
    app.press_key("b").unwrap();
    app.press("id:bv-tab-bm").unwrap();
    settle(&mut app, 300);
    assert!(app.screen().texts().iter().any(|t| *t == ": 2–43"), "{:?}", app.screen().texts());
}

/// A finger goes down in the gutter of line 3 and nsh cancels it, as on Windows when the row it is on leaves the list.
fn cancelled_in_line_3(app: &mut Headless) {
    use nsh_testing::{TouchAction, TouchPointer};
    let down = TouchAction::Down { target: "id:gutter-3".into(), position: None };
    app.touch(&[TouchPointer::new(1, vec![down, TouchAction::Cancel])]).unwrap();
}

#[test]
fn a_cancelled_drag_goes_on_while_the_button_is_down() {
    let _serial = crate::serial();
    use log_nsh::diagnostics::probe::hold_mouse;
    let mut app = start("cancelled", "");
    // Under the list: it scrolls by itself, with no touch to tell.
    hold_mouse(Some(890.0));
    cancelled_in_line_3(&mut app);
    settle(&mut app, 5000);
    assert!(shows(&app, &format!("gutter-{LINES}")), "it scrolls on");
    hold_mouse(None);
    settle(&mut app, 100);
    assert_eq!(selected(&mut app), (3, LINES));
    // The button is up: it is over.
    app.wheel("id:grid", point(Points(0.0), Points(-20000.0))).unwrap();
    settle(&mut app, 1000);
    assert!(shows(&app, "gutter-1"));
    // Cancelled with the button up: nothing goes on.
    cancelled_in_line_3(&mut app);
    settle(&mut app, 500);
    assert!(shows(&app, "gutter-1"));
}
