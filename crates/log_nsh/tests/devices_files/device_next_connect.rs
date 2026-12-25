//! "Changes apply on the next connect" in Device Settings (headless, `nsh-testing`, over a
//! `FakeRemote`): shown only while the Device is connected and has changes not yet in effect,
//! unsaved ones or ones saved since it connected.

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, Device, FakeRemote, Kind};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const LINE: &str = "Changes apply on the next connect";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 3 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// A double click on prod-2 in the dock, then its Settings once connected.
fn connect_then_settings(app: &mut Headless) {
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(app, "connected", |a| has(a, "Connected · 38 ms"));
    app.press("id:dev-state").unwrap();
    settle(app, 150);
    app.press("id:dev-m-settings").unwrap();
    until(app, "Settings", |a| shows(a, "id:dev-settings"));
}

fn save(app: &mut Headless) {
    app.press("id:set-save").unwrap();
    until(app, "saved", |a| has(a, "Saved prod-2"));
}

#[test]
fn the_line_shows_only_while_a_change_waits_for_a_connect() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_next_connect_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let fake = FakeRemote::new();
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);

    // ---- Not connected: no line, changed or not.
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "Settings", |a| shows(a, "id:dev-settings"));
    assert!(!has(&app, LINE), "{:?}", texts(&app));
    app.type_text("id:set-user", "x").unwrap();
    settle(&mut app, 150);
    assert!(shows(&app, "id:set-revert") && !has(&app, LINE), "{:?}", texts(&app));
    app.press("id:set-revert").unwrap();
    settle(&mut app, 600);

    // ---- Connected, nothing changed: no line.
    connect_then_settings(&mut app);
    assert!(!has(&app, LINE), "{:?}", texts(&app));

    // ---- An edit shows it; Revert takes it away.
    app.type_text("id:set-user", "x").unwrap();
    until(&mut app, "the line for an edit", |a| has(a, LINE));
    app.press("id:set-revert").unwrap();
    until(&mut app, "no line once reverted", |a| !has(a, LINE));

    // ---- Tags take effect at once: saved, no line.
    app.type_text("id:set-tag-new", "lab").unwrap();
    app.submit("id:set-tag-new").unwrap();
    settle(&mut app, 150);
    save(&mut app);
    assert!(!has(&app, LINE), "{:?}", texts(&app));

    // ---- It stays after Save, also away from Settings and back.
    app.type_text("id:set-user", "x").unwrap();
    settle(&mut app, 150);
    save(&mut app);
    assert!(has(&app, LINE), "{:?}", texts(&app));
    app.press("id:set-back").unwrap();
    settle(&mut app, 200);
    assert!(!has(&app, LINE), "only in Settings");
    app.press("id:dev-state").unwrap();
    settle(&mut app, 150);
    app.press("id:dev-m-settings").unwrap();
    until(&mut app, "the line again", |a| has(a, LINE));

    // ---- The next connect takes the change: no line.
    app.press("id:close-tab-page-device-prod-2").unwrap();
    settle(&mut app, 600);
    connect_then_settings(&mut app);
    assert!(!has(&app, LINE), "{:?}", texts(&app));

    // ---- A connection kept (a Live Log Space, a forward) is used again: the line stays.
    app.press("id:close-tab-page-device-prod-2").unwrap();
    settle(&mut app, 600);
    let mut old = Device::new("prod-2", Kind::Ssh);
    old.host = "10.20.4.12".into();
    old.user = "deploy".into();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    device::Connection::connect(&*fake, &old, tx);
    for _ in 0..60 {
        if device::Connection::live_settings(&*fake, &old).is_some() {
            break;
        }
        settle(&mut app, 50);
    }
    connect_then_settings(&mut app);
    until(&mut app, "the line for the kept connection", |a| has(a, LINE));

    let _ = std::fs::remove_dir_all(&root);
}
