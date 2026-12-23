//! The Columns panel (headless): the Log Format's name, a sample value under
//! each Detected Field, a width per column set from the panel, and a column
//! dragged to another place in both views, undone with ⌘Z.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size, point};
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

#[test]
fn format_samples_widths_and_order_from_the_panel() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_columns_panel_{}", std::process::id()));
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

    // MODULE dragged onto LEVEL comes before it; ⌘Z puts it back.
    let before = |a: &Headless| bounds(a, "columns-head-level").0 < bounds(a, "columns-head-module").0;
    assert!(before(&app));
    let at = |a: &Headless, id: &str| {
        let b = a.screen().layout(&format!("id:{id}")).unwrap().unwrap().bounds;
        (b.origin.x.0 + b.size.width.0 / 2.0, b.origin.y.0 + b.size.height.0 / 2.0)
    };
    let (from, to) = (at(&app, "col-grip-module"), at(&app, "col-row-level"));
    app.drag("id:col-grip-module", point(Points(to.0 - from.0), Points(to.1 - from.1)), Default::default()).unwrap();
    wait_until(&mut app, "moved", |a| !before(a));
    app.press_key("mod+z").unwrap();
    wait_until(&mut app, "undone", before);
}
