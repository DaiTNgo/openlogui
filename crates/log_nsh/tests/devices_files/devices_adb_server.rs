//! The adb server of an ADB Device (openspec adb-server; headless, over a
//! `FakeRemote`): Settings has an "adb server" part with This Computer,
//! Through an SSH Device and At an address; the list of devices names the
//! server; at an address the unencrypted note shows and "Pair with code…"
//! is greyed; a server through an SSH Device offers "Restart adb server on
//! lab-box…", which asks first and runs nothing on Cancel; Settings › Live &
//! remote › ADB shows the status line, the port, and the same restart. Its
//! own test binary: the config folder and the fake are per process.

use log_core::adb::DeviceState;
use log_core::device::{self, AdbHost, Device, FakeRemote, Kind, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has_part(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

#[test]
fn the_adb_server_of_a_device_and_its_restart() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_devices_adb_server_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };

    let mut store = Store::load();
    let mut lab = Device::new("lab-box", Kind::Ssh);
    lab.host = "10.0.0.9".into();
    lab.user = "ops".into();
    store.put("lab-box", &lab).unwrap();
    let mut pixel = Device::new("pixel", Kind::Adb);
    pixel.adb_serial = "R58N123ABC".into();
    store.put("pixel", &pixel).unwrap();

    let fake = FakeRemote::new();
    fake.adb_found(Ok(vec![FakeRemote::adb_device("R58N123ABC", "Pixel_7", DeviceState::Device)]));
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
    app.press("id:dev-pixel").unwrap();
    until(&mut app, "pixel's Settings", |a| shows(a, "id:dev-settings") && shows(a, "id:set-adb-server-local"));
    // This Computer is the default: no SSH Device, no address, no restart here.
    assert!(has_part(&app, "Devices adb sees") && !has_part(&app, "Devices adb sees on"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:set-adb-server-restart") && !shows(&app, "id:set-adb-host"));
    assert!(app.screen().accessibility_state("id:set-index-adb-device").unwrap().selected, "the device is in view and marked");

    // ---- Through lab-box: the list names it, and its restart is offered with its name.
    app.press("id:set-adb-server-ssh").unwrap();
    until(&mut app, "the list names lab-box", |a| has_part(a, "Devices adb sees on lab-box"));
    assert!(has_part(&app, "Restart adb server on lab-box…"), "{:?}", texts(&app));
    assert!(shows(&app, "id:set-index-adb-device"), "the entry stays whatever the section is titled");
    assert!(fake.discovered.lock().unwrap().contains(&AdbHost::Ssh { device: "lab-box".into() }), "the list asks lab-box's server");
    // Cancel runs nothing.
    app.press("id:set-adb-server-restart").unwrap();
    until(&mut app, "the question", |a| shows(a, "id:set-adb-server-ask"));
    assert!(has_part(&app, "Restart the adb server? Every program using it (Android Studio, scrcpy, other terminals) loses its devices for a few seconds; Logcats in this app go on by themselves."), "{:?}", texts(&app));
    app.press("id:set-adb-server-ask-cancel").unwrap();
    until(&mut app, "the question gone", |a| !shows(a, "id:set-adb-server-ask"));
    assert!(fake.restarted.lock().unwrap().is_empty(), "Cancel runs nothing");
    // Agreeing restarts that server, once.
    app.press("id:set-adb-server-restart").unwrap();
    until(&mut app, "the question again", |a| shows(a, "id:set-adb-server-ask-yes"));
    app.press("id:set-adb-server-ask-yes").unwrap();
    until(&mut app, "restarted", |_| !fake.restarted.lock().unwrap().is_empty());
    assert_eq!(*fake.restarted.lock().unwrap(), vec![(AdbHost::Ssh { device: "lab-box".into() }, false)]);

    // ---- At an address: the note, no restart, Pair greyed.
    app.press("id:set-adb-server-address").unwrap();
    until(&mut app, "the address fields", |a| shows(a, "id:set-adb-host") && shows(a, "id:set-adb-port"));
    assert!(has_part(&app, "must be started with `adb -a nodaemon server start`") && has_part(&app, "is not encrypted"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:set-adb-server-restart"), "an address is never restarted from here");
    assert!(has_part(&app, "Pair on the machine that runs the adb server"), "{:?}", texts(&app));
    assert!(!shows(&app, "id:set-adb-pair-go"));
    app.type_text("id:set-adb-host", "10.0.0.9").unwrap();
    until(&mut app, "the list names the address", |a| has_part(a, "Devices adb sees at 10.0.0.9:5037"));

    // ---- Back to This Computer.
    app.press("id:set-adb-server-local").unwrap();
    until(&mut app, "no address fields", |a| !shows(a, "id:set-adb-host"));
    assert!(!has_part(&app, "Devices adb sees at") && !has_part(&app, "Devices adb sees on"));

    // ---- Settings › Devices › ADB: the status line, the port, Restart.
    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    app.press("id:set-page-devices").unwrap();
    until(&mut app, "the ADB rows", |a| shows(a, "id:set-adbPort-input") || shows(a, "id:set-adbPort-env"));
    until(&mut app, "the status line", |a| has_part(a, "server 1.0.41 running on port 5037 · mDNS on (openscreen)"));
    app.press("id:set-adb-restart").unwrap();
    until(&mut app, "its question", |a| shows(a, "id:set-adb-ask"));
    app.press("id:set-adb-ask-cancel").unwrap();
    settle(&mut app, 100);
    assert_eq!(fake.restarted.lock().unwrap().len(), 1, "Cancel ran nothing more");
    app.press("id:set-adb-verbose").unwrap();
    until(&mut app, "the question of the verbose restart", |a| shows(a, "id:set-adb-ask-yes"));
    app.press("id:set-adb-ask-yes").unwrap();
    until(&mut app, "restarted verbose", |_| fake.restarted.lock().unwrap().len() == 2);
    assert_eq!(fake.restarted.lock().unwrap()[1], (AdbHost::Local, true));
}
