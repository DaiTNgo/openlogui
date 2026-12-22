//! A very long Log Space name leaves the Command Palette its field: the scope
//! beside it is cut short (headless, `nsh-testing`).

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

#[test]
fn a_long_log_space_name_leaves_room_to_type() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_palette_scope_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // The Log Space takes the file's name.
    let path = root.join(format!("{}.log", "very-long-command-name-".repeat(8)));
    std::fs::write(&path, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1500)).unwrap();

    app.press_key("mod+k").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    app.type_text("id:pal-input", "wrap").unwrap();
    app.wait(Duration::from_millis(150)).unwrap();
    assert_eq!(app.screen().input_text("id:pal-input"), Ok(Some("wrap")));

    let layout = |id: &str| app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    let (card, field, scope) = (layout("palette"), layout("pal-input"), layout("pal-scope"));
    assert!(field.size.width.0 >= 300.0, "field {field:?}, scope {scope:?}");
    assert!(scope.origin.x.0 + scope.size.width.0 <= card.origin.x.0 + card.size.width.0, "scope {scope:?} leaves the card {card:?}");
}
