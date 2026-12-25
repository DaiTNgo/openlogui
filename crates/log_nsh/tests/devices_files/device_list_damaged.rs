//! A `servers.json` that does not parse is not lost (architecture-review/04): the app says so at
//! its start and leaves the file, and the first Device saved keeps it as `servers.json.bad`.

use log_core::device::Store;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

#[test]
fn a_damaged_device_list_is_said_and_kept() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_list_damaged_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cfg = root.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    // Cut short, as a sync tool may leave it.
    let damaged = "{\"servers\": [{\"id\": \"srv-1\", \"name\": \"web1\"";
    std::fs::write(cfg.join("servers.json"), damaged).unwrap();

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    let said = |app: &Headless| app.screen().texts().into_iter().any(|t| t.contains("Could not read servers.json"));
    assert!(said(&app), "{:?}", app.screen().texts());
    // It is about work that can be lost: no timeout.
    app.wait(Duration::from_secs(8)).unwrap();
    assert!(said(&app), "{:?}", app.screen().texts());
    // Nothing the app does by itself touches the file.
    assert_eq!(std::fs::read_to_string(cfg.join("servers.json")).unwrap(), damaged);
    drop(app);

    let (name, _) = Store::load().quick_connect("ops@10.0.0.5").unwrap();
    assert_eq!(std::fs::read_to_string(cfg.join("servers.json.bad")).unwrap(), damaged);
    assert_eq!(Store::load().devices().into_iter().map(|d| d.name).collect::<Vec<_>>(), [name]);

    let _ = std::fs::remove_dir_all(&root);
}
