//! The Filter and the Scope panel say which conditions are on (headless): the head how many, a card of a column its
//! own, folded or open, and neither says anything at zero.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

const JSON: &str = r#"{"time":"2026-12-08T10:00:01.000Z","level":"INFO","msg":"order placed","region":"eu"}
{"time":"2026-12-08T10:00:02.000Z","level":"ERROR","msg":"order failed","region":"us"}
"#;

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn on(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().filter(|t| t.contains(" on") && t.starts_with(|c: char| c.is_ascii_digit())).map(str::to_string).collect()
}

fn until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if ok(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("never: {what}: {:?}", app.screen().texts());
}

/// The head of the card: left, top, width.
fn place(app: &Headless, id: &str) -> (f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not shown")).bounds;
    (b.origin.x.0, b.origin.y.0, b.size.width.0)
}

#[test]
fn the_filter_and_the_scope_say_how_many_conditions_are_on() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_dock_conditions_{}", std::process::id()));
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
    until(&mut app, "read", |a| shows(a, "panel-filter"));

    // The Filter: two values of LEVEL, then the Time Range as one more.
    app.press("id:panel-filter").unwrap();
    until(&mut app, "LEVEL", |a| shows(a, "fcol-level"));
    assert!(on(&app).is_empty(), "nothing at zero: {:?}", on(&app));
    app.press("id:fcol-level").unwrap();
    until(&mut app, "its values", |a| shows(a, "fval-level-error"));
    let head = place(&app, "fcol-level");
    app.press("id:fval-level-error").unwrap();
    app.press("id:fval-level-info").unwrap();
    until(&mut app, "two on, in the head and on the card", |a| on(a) == ["2 on", "2 on"]);
    assert_eq!(place(&app, "fcol-level"), head, "the count moves nothing");
    assert!(app.screen().count("label:LEVEL, 2 conditions").unwrap_or(0) > 0, "screen readers hear it");
    app.press("id:fcol-level").unwrap();
    until(&mut app, "folded", |a| !shows(a, "fval-level-error"));
    assert_eq!(on(&app), ["2 on", "2 on"], "the folded card says it too");
    app.type_text("id:time-from", "10:00:00").unwrap();
    until(&mut app, "the Time Range", |a| on(a) == ["3 on", "2 on"]);
    app.press("id:filter-pause").unwrap();
    until(&mut app, "paused", |a| on(a) == ["3 on · paused", "2 on"]);
    app.press("id:filter-clear-all").unwrap();
    until(&mut app, "cleared", |a| on(a).is_empty());

    // The Scope: a value of LEVEL on its folded card.
    app.press("id:panel-scope").unwrap();
    until(&mut app, "the Scope", |a| shows(a, "scol-level"));
    assert!(on(&app).is_empty() && !shows(&app, "scope-clear-all"));
    app.press("id:scol-level").unwrap();
    until(&mut app, "its values", |a| shows(a, "sval-level-error"));
    app.press("id:sval-level-error").unwrap();
    until(&mut app, "one on", |a| on(a) == ["1 on", "1 on"]);
    app.press("id:scol-level").unwrap();
    until(&mut app, "folded", |a| !shows(a, "sval-level-error"));
    app.press("id:scope-show-all").unwrap();
    until(&mut app, "off", |a| on(a) == ["1 on · off", "1 on"]);
    assert!(!shows(&app, "scope-sources"), "every source is kept");
    app.press("id:scope-clear-all").unwrap();
    until(&mut app, "cleared", |a| on(a).is_empty() && !shows(a, "scope-clear-all"));
}
