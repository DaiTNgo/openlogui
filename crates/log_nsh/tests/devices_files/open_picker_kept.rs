//! The Open picker keeps what a Device keeps (headless, `nsh-testing`): the group "Default logs of
//! <device>", the Keep / Default pin of a file row, and the Device Variables under the list, each
//! saved at once. Its own test binary: the config folder and the fake are per process.

use log_core::device::{self, Device, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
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

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..60 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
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
fn default_logs_and_variables_in_the_picker() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_pick_kept_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut servers = ServerStore::default();
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    // A folder, and a file of another folder that no listing here shows.
    p2.default_logs = "/var/log/api/, /srv/other/x.log".into();
    store.put("prod-2", &p2).unwrap();
    let fake = FakeRemote::new();
    fake.put("/var/log/api/app.log", "2026-12-08 10:00:00.000 INFO api line\n");
    fake.put("/var/log/api/app.log.1", "2026-12-07 10:00:00.000 INFO old line\n");
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);

    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    type_in(&mut app, "pk-input", "prod-2");
    until(&mut app, "listed", |a| shows(a, "id:pk-rfile-app.log.1"));
    assert!(shows(&app, "id:pk-dlog-/var/log/api/") && shows(&app, "id:pk-dlog-/srv/other/x.log"), "{:?}", texts(&app));
    assert!(has(&app, "2 ticked"), "app.log by the folder, and x.log: {:?}", texts(&app));

    let at = |a: &Headless, id: &str| a.screen().layout(&format!("id:{id}")).unwrap().expect("shown").bounds;
    let (row, pin) = (at(&app, "pk-rfile-app.log.1"), at(&app, "pk-pin-app.log.1"));
    // ---- Keep adds the file and the others stay; nothing moves.
    press(&mut app, "pk-pin-app.log.1");
    assert_eq!(kept("prod-2").default_logs, "/var/log/api/, /srv/other/x.log, /var/log/api/app.log.1");
    assert_eq!((at(&app, "pk-rfile-app.log.1"), at(&app, "pk-pin-app.log.1")), (row, pin), "no layout shift");
    // Default takes it out again.
    press(&mut app, "pk-pin-app.log.1");
    assert_eq!(kept("prod-2").default_logs, "/var/log/api/, /srv/other/x.log");

    // An entry of the group taken out stays in the list, to be kept again.
    press(&mut app, "pk-dlog-pin-/srv/other/x.log");
    assert_eq!(kept("prod-2").default_logs, "/var/log/api/");
    assert!(shows(&app, "id:pk-dlog-/srv/other/x.log"), "{:?}", texts(&app));
    assert_eq!(at(&app, "pk-rfile-app.log.1"), row, "no layout shift");
    press(&mut app, "pk-dlog-pin-/srv/other/x.log");
    assert_eq!(kept("prod-2").default_logs, "/var/log/api/, /srv/other/x.log");

    // With the folder taken out, its file can be kept by itself; the listing stays where it is.
    press(&mut app, "pk-dlog-pin-/var/log/api/");
    assert_eq!(kept("prod-2").default_logs, "/srv/other/x.log");
    assert!(shows(&app, "id:pk-rfile-app.log"), "{:?}", texts(&app));
    press(&mut app, "pk-pin-app.log");
    assert_eq!(kept("prod-2").default_logs, "/srv/other/x.log, /var/log/api/app.log");

    // ---- Variables: added, saved as typed; a bad name is said and not kept.
    press(&mut app, "pk-var-add");
    type_in(&mut app, "pk-var-name-0", "log_dir");
    type_in(&mut app, "pk-var-value-0", "/srv/api/logs");
    assert_eq!(kept("prod-2").variables, vec![("log_dir".to_string(), "/srv/api/logs".to_string())]);
    press(&mut app, "pk-var-add");
    type_in(&mut app, "pk-var-name-1", "user");
    type_in(&mut app, "pk-var-value-1", "bob");
    assert!(shows(&app, "id:pk-vars-not-kept-0"), "{:?}", texts(&app));
    assert_eq!(kept("prod-2").variables.len(), 1);
    type_in(&mut app, "pk-var-name-1", "unit");
    assert_eq!(kept("prod-2").variables.len(), 2);
    press(&mut app, "pk-var-remove-0");
    assert_eq!(kept("prod-2").variables, vec![("unit".to_string(), "bob".to_string())]);
    assert_eq!(kept("prod-2").default_logs, "/srv/other/x.log, /var/log/api/app.log");
}
