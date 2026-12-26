//! The Open picker with a Device chosen (headless, `nsh-testing`): the Device, Files or Command and the field in its
//! head, the folder a name is looked for in, Options for a command, and what the rows and the foot say of what cannot
//! be followed (`.scratch/follow-dialog`).

use log_core::device::{self, FakeRemote, Store};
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

fn value(app: &Headless, id: &str) -> String {
    app.screen().input_text(&format!("id:{id}")).unwrap().unwrap_or_default().to_string()
}

/// The picker on prod-2 (Default Log `/srv/api/app.log`) and web (none: `/var/log/`).
fn start(name: &str) -> (Headless, Arc<FakeRemote>) {
    let root = std::env::temp_dir().join(format!("log_nsh_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, while `serial()` is held.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut servers = ServerStore::default();
    for (n, h) in [("prod-2", "10.20.4.12"), ("web", "10.20.4.13")] {
        servers.save(Server::new(n, h, "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
    }
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/srv/api/app.log".into();
    store.put("prod-2", &p2).unwrap();
    let fake = FakeRemote::new();
    fake.put("/srv/api/app.log", "2026-12-08 10:00:00.000 INFO api line\n");
    fake.put("/var/log/syslog", "2026-12-08 10:00:00.000 INFO sys line\n");
    fake.put("/var/log/syslog.2.gz", "x");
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
    (app, fake)
}

#[test]
fn a_typed_device_moves_to_the_head_and_a_name_is_looked_for_in_the_folder_listed() {
    let _serial = crate::serial();
    let (mut app, _fake) = start("pick_head");
    // A name alone may still be the start of another: the field keeps it.
    type_in(&mut app, "pk-input", "web");
    assert_eq!(value(&app, "pk-input"), "web");
    assert!(!shows(&app, "id:pk-device"));
    app.type_text("id:pk-input", ":").unwrap();
    until(&mut app, "listed", |a| shows(a, "id:pk-rfile-syslog"));
    assert!(shows(&app, "id:pk-device") && shows(&app, "id:pk-side-files"), "{:?}", texts(&app));
    assert_eq!(value(&app, "pk-input"), "");
    assert!(has(&app, "web:/var/log/"), "the folder listed: {:?}", texts(&app));
    assert!(has(&app, "Tick a file to follow"), "{:?}", texts(&app));

    // An archive says why it has no box to tick; Copy takes it.
    assert!(shows(&app, "id:pk-copy-only-syslog.2.gz") && !shows(&app, "id:pk-copy-only-syslog"), "{:?}", texts(&app));
    press(&mut app, "pk-options");
    press(&mut app, "pk-opt-copy");
    assert!(!shows(&app, "id:pk-copy-only-syslog.2.gz") && has(&app, "Tick a file to copy"), "{:?}", texts(&app));
    press(&mut app, "pk-opt-follow");

    // Not `/sys*`: the folder listed.
    app.type_text("id:pk-input", "sys*g").unwrap();
    settle(&mut app, 200);
    assert_eq!(value(&app, "pk-input"), "/var/log/sys*g");
    assert!(has(&app, "Follow") && has(&app, "sys*g — 1 file now"), "{:?}", texts(&app));
    type_in(&mut app, "pk-input", "/var/log/*.foo");
    assert!(has(&app, "No file matches *.foo"), "{:?}", texts(&app));

    // Another Device keeps the path; typed whole over it, one takes its place.
    press(&mut app, "pk-device");
    press(&mut app, "pk-device-is-prod-2");
    assert_eq!(value(&app, "pk-input"), "/var/log/*.foo");
    type_in(&mut app, "pk-input", "web:/var/log/syslog");
    assert_eq!(value(&app, "pk-input"), "/var/log/syslog");
    until(&mut app, "web's", |a| has(a, "a new Live Log Space “web”"));

    // Chosen with nothing typed, a Device ticks what is pinned.
    type_in(&mut app, "pk-input", "");
    press(&mut app, "pk-device");
    press(&mut app, "pk-device-is-prod-2");
    until(&mut app, "its Default Log", |a| shows(a, "id:pk-dlog-/srv/api/app.log") && has(a, "app.log"));
    assert_eq!(value(&app, "pk-input"), "");
    assert!(has(&app, "prod-2:/srv/api/") && has(&app, "Pinned on prod-2"), "{:?}", texts(&app));
    assert!(!has(&app, "Tick a file to follow"), "it is ticked: {:?}", texts(&app));
}

#[test]
fn a_command_has_its_side_and_only_the_options_that_work() {
    let _serial = crate::serial();
    let (mut app, _fake) = start("pick_command");
    type_in(&mut app, "pk-input", "web:/var/log/");
    until(&mut app, "listed", |a| shows(a, "id:pk-rfile-syslog"));
    press(&mut app, "pk-rfile-syslog");
    press(&mut app, "pk-options");
    press(&mut app, "pk-opt-copy");
    assert!(has(&app, "Copy") && shows(&app, "id:pk-opt-rot") && shows(&app, "id:pk-opt-name-off"), "{:?}", texts(&app));

    press(&mut app, "pk-side-command");
    assert_eq!(value(&app, "pk-input"), "");
    for id in ["pk-opt-follow", "pk-opt-copy", "pk-opt-rot", "pk-opt-newest", "pk-opt-name-off"] {
        assert!(!shows(&app, &format!("id:{id}")), "{id}: {:?}", texts(&app));
    }
    assert!(shows(&app, "id:pk-opt-name") && shows(&app, "id:pk-live-into-seg-new"), "{:?}", texts(&app));
    assert!(has(&app, "Type a command. What it prints is the log.") && has(&app, "Follow"), "{:?}", texts(&app));

    // An example fills the field, its part to type over chosen, and runs nothing.
    press(&mut app, "pk-example-1");
    assert_eq!(value(&app, "pk-input"), "docker logs -f <container>");
    assert!(shows(&app, "id:picker"));
    type_in(&mut app, "pk-input", "tail -f  a:b ");
    assert_eq!(value(&app, "pk-input"), "tail -f  a:b ", "as typed");
    assert!(has(&app, "tail -f  a:b"), "the foot says it: {:?}", texts(&app));

    // Another Device keeps the command.
    press(&mut app, "pk-device");
    press(&mut app, "pk-device-is-prod-2");
    assert_eq!(value(&app, "pk-input").trim(), "tail -f  a:b");
    press(&mut app, "pk-device");
    press(&mut app, "pk-device-is-web");

    // Files again: the path, the tick and Copy as they were; and the command still there.
    press(&mut app, "pk-side-files");
    assert_eq!(value(&app, "pk-input"), "/var/log/");
    assert!(shows(&app, "id:pk-opt-rot") && has(&app, "Copy whole") && has(&app, "syslog"), "{:?}", texts(&app));
    press(&mut app, "pk-side-command");
    assert_eq!(value(&app, "pk-input").trim(), "tail -f  a:b");
    // Followed, though Copy is chosen for files.
    press(&mut app, "pk-follow");
    until(&mut app, "followed", |a| !shows(a, "id:picker") && texts(a).iter().any(|t| t.starts_with("Following ") && t.contains(" of web ")));
}
