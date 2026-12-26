//! Device Variables… of the Commands dock's ▾ (headless, `nsh-testing`): its dialog opens on the Device of the tab
//! shown, else the first; what is typed is saved to the Device chosen at once, and a name that cannot be kept is said.

use log_core::device::{Device, Kind, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn press(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap();
    settle(app, 150);
}

fn type_in(app: &mut Headless, id: &str, text: &str) {
    app.clear(&format!("id:{id}")).unwrap();
    app.type_text(&format!("id:{id}"), text).unwrap();
    settle(app, 200);
}

fn kept(name: &str) -> Device {
    Store::load().devices().into_iter().find(|d| d.name == name).expect("the Device")
}

#[test]
fn device_variables_are_edited_from_the_commands_dock() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_vars_dialog_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, while `serial()` is held.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let mut servers = ServerStore::default();
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    let mut pixel = Device::new("pixel-7", Kind::Adb);
    pixel.adb_serial = "R58N123ABC".into();
    pixel.variables = vec![("package".into(), "com.example.app".into())];
    store.put("pixel-7", &pixel).unwrap();

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 800);

    press(&mut app, "dock-commands");
    press(&mut app, "cmds-add-more");
    let menu: Vec<String> = app.menu().unwrap_or_default().into_iter().map(|e| e.label).collect();
    assert!(menu.iter().any(|l| l == "Device Variables…"), "{menu:?}");
    app.choose_menu_item("Device Variables…").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:vars-dialog"), "{:?}", texts(&app));

    // Another Device has its own; the ADB app stored before is still there.
    press(&mut app, "vars-device");
    press(&mut app, "vars-device-pixel-7");
    assert_eq!(app.screen().input_text("id:vars-value-0").unwrap(), Some("com.example.app"));
    press(&mut app, "vars-device");
    press(&mut app, "vars-device-prod-2");
    assert!(!shows(&app, "id:vars-name-0"), "{:?}", texts(&app));

    // Added, saved as typed; a bad name is said and not kept.
    press(&mut app, "vars-add");
    type_in(&mut app, "vars-name-0", "log_dir");
    type_in(&mut app, "vars-value-0", "/srv/api/logs");
    assert_eq!(kept("prod-2").variables, vec![("log_dir".to_string(), "/srv/api/logs".to_string())]);
    press(&mut app, "vars-add");
    type_in(&mut app, "vars-name-1", "user");
    type_in(&mut app, "vars-value-1", "bob");
    assert!(shows(&app, "id:vars-not-kept-0"), "{:?}", texts(&app));
    assert_eq!(kept("prod-2").variables.len(), 1);
    type_in(&mut app, "vars-name-1", "unit");
    assert_eq!(kept("prod-2").variables.len(), 2);
    press(&mut app, "vars-remove-0");
    assert_eq!(kept("prod-2").variables, vec![("unit".to_string(), "bob".to_string())]);
    assert_eq!((kept("prod-2").default_logs, kept("pixel-7").variables), ("/var/log/api/".to_string(), pixel.variables));

    // Many rows scroll: Done stays in the window.
    for _ in 0..9 {
        press(&mut app, "vars-add");
    }
    assert!(!app.screen().layout("id:vars-done").unwrap().expect("Done").clipped);
    press(&mut app, "vars-done");
    assert!(!shows(&app, "id:vars-dialog"));
}
