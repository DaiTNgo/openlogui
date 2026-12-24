//! The panels of the right dock stand in one frame (headless): under the head the first block starts at the
//! same place, and blocks share a left and a right edge, in Scope, Filter, Columns and Highlights.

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

fn wait_for(app: &mut Headless, id: &str) {
    for _ in 0..60 {
        if shows(app, id) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{id} not shown: {:?}", app.screen().texts());
}

/// Left, right and top.
fn edges(app: &Headless, id: &str) -> (f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} not shown")).bounds;
    (b.origin.x.0, b.origin.x.0 + b.size.width.0, b.origin.y.0)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

#[test]
fn the_panels_of_the_right_dock_share_their_edges_and_the_place_of_their_first_block() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_dock_frame_{}", std::process::id()));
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
    wait_for(&mut app, "panel-scope");

    app.press("id:panel-scope").unwrap();
    wait_for(&mut app, "sisland-level");
    let (left, right, top) = edges(&app, "scope-add-text");
    let head = edges(&app, "panel-head");
    assert!(near(left - head.0, head.1 - right), "the same margin at both sides: {head:?}, {left} to {right}");
    // The head is 32 pt high; the room under it is the margin at the sides.
    assert!(near(top - head.2 - 32.0, left - head.0), "the first block: {top} under {head:?}");

    let same = |app: &Headless, id: &str| {
        let (l, r, _) = edges(app, id);
        assert!(near(l, left) && near(r, right), "{id}: {l} to {r}, the frame is {left} to {right}");
    };
    let first = |app: &Headless, id: &str| {
        let t = edges(app, id).2;
        assert!(near(t, top), "{id} starts at {t}, the Scope's first block at {top}");
    };
    same(&app, "scope-saved");
    same(&app, "sisland-level");

    app.press("id:panel-filter").unwrap();
    wait_for(&mut app, "time-row");
    first(&app, "time-row");
    same(&app, "time-row");
    same(&app, "filter-by-column");
    app.press("id:filter-by-column").unwrap();
    wait_for(&mut app, "fpick-region");
    same(&app, "filter-pick");
    app.press("id:fpick-region").unwrap();
    wait_for(&mut app, "fisland-region");
    same(&app, "fisland-region");

    app.press("id:panel-columns").unwrap();
    wait_for(&mut app, "cols-format");
    first(&app, "cols-format");
    same(&app, "cols-format");

    // No rule: words, and the head's New rule is the only one.
    app.press("id:panel-highlights").unwrap();
    wait_for(&mut app, "hl-empty");
    first(&app, "hl-empty");
    assert!(near(edges(&app, "hl-empty").0, left));
    assert_eq!(app.screen().texts().into_iter().filter(|t| *t == "New rule").count(), 1);
    app.press("id:hl-new").unwrap();
    wait_for(&mut app, "hl-new-input");
    app.type_text("id:hl-new-input", "LEVEL = ERROR").unwrap();
    app.press_key("enter").unwrap();
    wait_for(&mut app, "hl-rules");
    same(&app, "hl-rules");
}
