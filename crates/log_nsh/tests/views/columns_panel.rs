//! The Columns panel (headless): the Log Format's name, a sample value under
//! each Detected Field, and a width per column set from the panel.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

const JSON: &str = r#"{"time":"2026-12-08T10:00:01.000Z","level":"INFO","logger":"api","msg":"order placed","region":"eu"}
{"time":"2026-12-08T10:00:02.000Z","level":"ERROR","logger":"api","msg":"order failed","region":"eu","user":"bo"}
"#;

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn has(app: &Headless, t: &str) -> bool {
    app.screen().texts().into_iter().any(|x| x == t)
}

fn wait_until(app: &mut Headless, what: &str, ok: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if ok(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{what}: {:?}", app.screen().texts());
}

fn bounds(app: &Headless, id: &str) -> (f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not shown")).bounds;
    (b.origin.x.0, b.size.width.0)
}

fn start() -> Headless {
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(1000.0) };
    config.environment.window = config.viewport;
    Headless::start(config).unwrap()
}

#[test]
fn format_samples_and_widths_from_the_panel() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_columns_panel_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("orders.log");
    std::fs::write(&path, JSON).unwrap();
    // SAFETY: tests take `serial()`, and this is set before the engine starts.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut app = start();
    wait_until(&mut app, "read", |a| has(a, "order placed"));

    app.press("id:panel-columns").unwrap();
    wait_until(&mut app, "Columns", |a| shows(a, "col-det-region") && shows(a, "col-sample-region"));
    assert!(shows(&app, "cols-format-name") && shows(&app, "cols-format-change"));
    // The value most lines hold, while the field is off.
    assert!(has(&app, "eu") && has(&app, "bo"), "{:?}", app.screen().texts());
    assert!(!shows(&app, "col-width-region"), "no width while off");

    // A width from the card, then Auto-fit all takes it back.
    let auto = bounds(&app, "columns-head-level").1;
    app.press("id:col-width-level").unwrap();
    wait_until(&mut app, "card", |a| shows(a, "col-width-card"));
    app.press("id:col-width-px-plus").unwrap();
    wait_until(&mut app, "wider", |a| bounds(a, "columns-head-level").1 > auto + 5.0);
    assert!(shows(&app, "col-width-card"), "the card stays while stepping");
    app.press("id:cols-fit-all").unwrap();
    wait_until(&mut app, "fit again", |a| (bounds(a, "columns-head-level").1 - auto).abs() < 1.0);
}

/// A Detected Field switched on keeps its column under a Log Format that does not read it, so Columns keeps its switch.
#[test]
fn a_field_no_line_holds_can_be_switched_off() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_columns_gone_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("orders.log");
    // As the built-in JSON Lines format reads them: `region` stays in the rest of the line.
    std::fs::write(
        &path,
        r#"{"time":"2026-12-08T10:00:01.000Z","level":"INFO","msg":"order placed","region":"eu"}
{"time":"2026-12-08T10:00:02.000Z","level":"ERROR","msg":"order failed","region":"eu"}
"#,
    )
    .unwrap();
    // SAFETY: tests take `serial()`, and this is set before the engine starts.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut app = start();
    wait_until(&mut app, "read", |a| has(a, "order placed"));
    app.press("id:panel-columns").unwrap();
    wait_until(&mut app, "Columns", |a| shows(a, "col-det-region"));
    app.press("id:col-det-region").unwrap();
    wait_until(&mut app, "region on", |a| shows(a, "columns-head-region") && has(a, "eu"));

    app.press("id:cols-format-change").unwrap();
    app.choose_menu_item("JSON Lines").unwrap();
    wait_until(&mut app, "no line holds region", |a| has(a, "no values"));
    assert!(shows(&app, "columns-head-region") && shows(&app, "col-det-region"), "{:?}", app.screen().texts());
    app.press("id:col-det-region").unwrap();
    wait_until(&mut app, "region off", |a| !shows(a, "columns-head-region") && !shows(a, "col-det-region"));
}
