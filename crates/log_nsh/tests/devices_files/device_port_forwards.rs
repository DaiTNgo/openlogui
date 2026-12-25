//! Port forwards of an SSH Device (ssh-route-and-tunnels 6.4–6.6; headless, `nsh-testing`): the
//! form's rules (Add rule, kind, the non-loopback warning, a refusal), a switch that connects the
//! Device and opens the rule, a port in use that leaves it off with the reason, and rules off
//! until switched on. Its own test binary: the config folder and the fake are per process.

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::remote::RuleState;
use log_core::device::{self, FakeRemote, Forwards, Store};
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
    for _ in 0..100 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

#[test]
fn rules_are_written_switched_on_and_fail_alone() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_port_forwards_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, in this test binary's only test.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    servers.save(Server::new("db", "10.0.1.9", "ops", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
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
    app.press("id:dev-db").unwrap();
    until(&mut app, "its Settings", |a| shows(a, "id:dev-settings"));
    assert!(!shows(&app, "id:set-fwd-0-bind-port"), "no rule yet");

    // ---- A Local rule: a blank port is refused, a good one is saved with an id.
    app.press("id:set-fwd-add").unwrap();
    until(&mut app, "the rule's fields", |a| shows(a, "id:set-fwd-0-bind-port") && shows(a, "id:set-fwd-0-dest-host"));
    app.press("id:set-save").unwrap();
    until(&mut app, "the refusal", |a| texts(a).iter().any(|t| t.contains("Listening port must be 1")));
    app.type_text("id:set-fwd-0-bind-port", "8080").unwrap();
    app.type_text("id:set-fwd-0-dest-host", "db.internal").unwrap();
    app.type_text("id:set-fwd-0-dest-port", "5432").unwrap();
    settle(&mut app, 100);
    assert!(!has(&app, "Anyone on your network can use this"), "loopback: no warning");
    app.clear("id:set-fwd-0-bind-addr").unwrap();
    app.type_text("id:set-fwd-0-bind-addr", "0.0.0.0").unwrap();
    until(&mut app, "the warning", |a| has(a, "Anyone on your network can use this"));
    app.press("id:set-save").unwrap();
    settle(&mut app, 300);
    let saved = Store::load().servers;
    let rules = &saved.by_name("db").unwrap().forwards;
    assert_eq!(rules.len(), 1, "{rules:?}");
    assert!(!rules[0].id.is_empty());
    assert_eq!((rules[0].bind_port, rules[0].dest_host.as_str(), rules[0].dest_port), (8080, "db.internal", 5432));

    // ---- Dynamic has no destination; a second rule, then delete it.
    app.press("id:set-fwd-add").unwrap();
    until(&mut app, "the second rule", |a| shows(a, "id:set-fwd-1-bind-port"));
    app.press("id:set-fwd-1-dynamic").unwrap();
    until(&mut app, "no destination", |a| !shows(a, "id:set-fwd-1-dest-host"));
    app.press("id:set-fwd-1-delete").unwrap();
    until(&mut app, "the second rule gone", |a| !shows(a, "id:set-fwd-1-bind-port"));

    // ---- All rules are off until switched on: nothing is on, the Device is not connected.
    let d = Store::load().devices().into_iter().find(|d| d.name == "db").unwrap();
    assert!(fake.forward_states(&d).is_empty(), "off at start");
    assert!(fake.disconnected.lock().unwrap().is_empty());

    // ---- The switch connects the Device the normal way and opens the rule.
    let id = d.forwards[0].id.clone();
    app.press(&format!("id:fwd-{id}-switch")).unwrap();
    for _ in 0..100 {
        if fake.forward_states(&d).iter().any(|(r, s)| r == &id && *s == RuleState::On) {
            break;
        }
        settle(&mut app, 50);
    }
    assert_eq!(fake.forward_states(&d), vec![(id.clone(), RuleState::On)]);
    until(&mut app, "its state says On", |a| has(a, "On"));

    // ---- The status bar says one is on; its menu switches it off, and on again while it stays open.
    until(&mut app, "the bar says so", |a| has(a, "1 forward"));
    app.press("id:dev-fwd-chip").unwrap();
    until(&mut app, "its menu", |a| shows(a, "id:dev-fwd-menu"));
    let row = format!("id:dev-fwd-m-{id}");
    app.press(&row).unwrap();
    until(&mut app, "off from the menu", |a| has(a, "Forwards"));
    assert!(fake.forward_states(&d).is_empty());
    app.press(&row).unwrap();
    until(&mut app, "on from the menu", |a| has(a, "1 forward"));
    assert_eq!(fake.forward_states(&d), vec![(id.clone(), RuleState::On)]);
    app.press_key("escape").unwrap();
    until(&mut app, "the menu closed", |a| !shows(a, "id:dev-fwd-menu"));

    // ---- Off again: the Device's tab is open, so it keeps the connection (a rule was not its only user).
    app.press(&format!("id:fwd-{id}-switch")).unwrap();
    for _ in 0..100 {
        if fake.forward_states(&d).is_empty() {
            break;
        }
        settle(&mut app, 50);
    }
    assert!(fake.forward_states(&d).is_empty());
    settle(&mut app, 200);
    assert!(fake.disconnected.lock().unwrap().is_empty(), "the open tab keeps the connection");
    until(&mut app, "none on: the chip stays, to switch one on", |a| has(a, "Forwards"));

    // ---- A port in use: the rule stays off with the reason.
    fake.port_busy(8080);
    app.press(&format!("id:fwd-{id}-switch")).unwrap();
    until(&mut app, "the reason", |a| has(a, "Port 8080 is in use"));
    assert!(fake.forward_states(&d).is_empty());

    // ---- In the Shell there is no strip over it; the status bar's menu says why the rule is off.
    app.press("id:set-back").unwrap();
    until(&mut app, "the Shell", |a| shows(a, "id:dev-shell") && !has(a, "Port 8080 is in use"));
    app.press("id:dev-fwd-chip").unwrap();
    until(&mut app, "the reason in the menu", |a| has(a, "Port 8080 is in use"));
    let _ = std::fs::remove_dir_all(&root);
}
