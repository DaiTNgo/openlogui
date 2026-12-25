//! The Scope's head (headless): the Saved Scopes dropdown names the one the conditions match, saves and renames; the
//! switch turns the Scope off and on again; in the narrowest dock the dropdown gives way and nothing is pushed out.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::{DragOptions, Headless};
use std::time::Duration;

const JSON: &str = r#"{"time":"2026-12-08T10:00:01.000Z","level":"INFO","msg":"order placed","region":"eu"}
{"time":"2026-12-08T10:00:02.000Z","level":"ERROR","msg":"order failed","region":"us"}
{"time":"2026-12-08T10:00:03.000Z","level":"INFO","msg":"order sent","region":"us"}
"#;
const LONG: &str = "Quiet production without errors";

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn text(app: &Headless, id: &str) -> String {
    let nodes = app.screen().layout_nodes();
    nodes.iter().find(|n| n.test_id.as_ref().is_some_and(|t| t.to_string() == id)).and_then(|n| n.text.as_ref()).map(|t| t.text.text.to_string()).unwrap_or_default()
}

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..80 {
        if ok(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("never: {what}: {:?}", app.screen().texts());
}

fn title(app: &mut Headless, name: &str) {
    until(app, name, |a| text(a, "scope-saved-title") == name);
}

fn lines(app: &mut Headless, n: usize) {
    until(app, &format!("{n} lines"), |a| a.screen().texts().iter().filter(|t| t.to_string().starts_with("order ")).count() == n);
}

/// Left and right.
fn span(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not shown")).bounds;
    (b.origin.x.0, b.origin.x.0 + b.size.width.0)
}

#[test]
fn the_scope_head_picks_saved_scopes_and_turns_the_scope_off_and_on() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_dock_saved_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("orders.log");
    std::fs::write(&path, JSON).unwrap();
    // SAFETY: tests take `serial()`, and this is set before the engine starts.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "read", |a| shows(a, "panel-scope"));
    app.press("id:panel-scope").unwrap();
    until(&mut app, "LEVEL", |a| shows(a, "scol-level"));
    title(&mut app, "Saved Scopes");
    assert!(!shows(&app, "scope-switch"), "nothing to turn off");

    // Show, then Hide ERROR.
    app.press("id:scol-level").unwrap();
    until(&mut app, "its values", |a| shows(a, "sval-level-error"));
    app.press("id:sval-level-error").unwrap();
    lines(&mut app, 1);
    app.press("id:sval-level-error").unwrap();
    lines(&mut app, 2);

    // Saved from the head: the dropdown names it.
    app.press("id:scope-saved").unwrap();
    app.choose_menu_item("Save current Scope…").unwrap();
    until(&mut app, "the name field", |a| shows(a, "scope-name"));
    app.type_text("id:scope-name", "Quiet").unwrap();
    app.press_key("enter").unwrap();
    title(&mut app, "Quiet");

    // Off: every line, the conditions kept, the name too. On again. Each is one step back.
    app.press("id:scope-switch").unwrap();
    lines(&mut app, 3);
    until(&mut app, "off", |a| text(a, "panel-sum") == "1 on · off");
    title(&mut app, "Quiet");
    app.press("id:scope-switch").unwrap();
    lines(&mut app, 2);
    until(&mut app, "on", |a| text(a, "panel-sum") == "1 on");
    app.press_key("mod+z").unwrap();
    until(&mut app, "off again", |a| text(a, "panel-sum") == "1 on · off");
    app.press_key("mod+z").unwrap();
    until(&mut app, "on again", |a| text(a, "panel-sum") == "1 on");
    lines(&mut app, 2);

    // Other conditions: no name. Applied: its name again.
    app.press("id:scope-clear-all").unwrap();
    title(&mut app, "Saved Scopes");
    lines(&mut app, 3);
    app.press("id:scope-saved").unwrap();
    app.choose_menu_item("Quiet > Apply").unwrap();
    title(&mut app, "Quiet");
    lines(&mut app, 2);

    // Renamed from the head, and ⌘Z.
    app.press("id:scope-saved").unwrap();
    app.choose_menu_item("Quiet  ✓ > Rename…").unwrap();
    until(&mut app, "the name field", |a| shows(a, "scope-name"));
    app.clear("id:scope-name").unwrap();
    app.type_text("id:scope-name", LONG).unwrap();
    app.press_key("enter").unwrap();
    title(&mut app, LONG);
    app.press_key("mod+z").unwrap();
    title(&mut app, "Quiet");
    app.press("id:scope-saved").unwrap();
    app.choose_menu_item("Quiet  ✓ > Rename…").unwrap();
    until(&mut app, "the name field", |a| shows(a, "scope-name"));
    app.clear("id:scope-name").unwrap();
    app.type_text("id:scope-name", LONG).unwrap();
    app.press_key("enter").unwrap();
    title(&mut app, LONG);

    // The narrowest dock, on and off: name, count, dropdown, Clear all, switch, one after another inside the head.
    app.drag("id:right-dock-splitter", nsh_core::geometry::Point { x: Points(400.0), y: Points(0.0) }, DragOptions::default()).unwrap();
    until(&mut app, "240 pt", |a| { let d = span(a, "right-dock"); (d.1 - d.0 - 240.0).abs() < 1.0 });
    for sum in ["1 on", "1 on · off"] {
        until(&mut app, sum, |a| text(a, "panel-sum") == sum);
        let at: Vec<(f32, f32)> = ["scope-head", "panel-sum", "scope-saved", "scope-clear-all", "scope-switch"].iter().map(|id| span(&app, id)).collect();
        assert!(at.windows(2).all(|p| p[0].1 <= p[1].0 + 0.6), "nothing overlaps: {at:?}");
        assert!(at[4].1 <= span(&app, "panel-head").1 - 9.0, "nor is pushed out: {at:?}");
        assert!(at[2].1 - at[2].0 >= 45.0, "the dropdown can still be pressed: {at:?}");
        let title = span(&app, "scope-saved-title");
        assert!(title.1 - title.0 >= 6.0, "some of the name shows: {title:?}");
        app.press("id:scope-switch").unwrap();
    }
    let _ = std::fs::remove_dir_all(&root);
}
