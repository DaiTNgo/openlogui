//! The Route section of an SSH Device (ssh-route-and-tunnels 5.1, 5.2, 5.5; headless,
//! `nsh-testing`): one choice of four; Proxy shows its type, host, port and user; Proxy command shows
//! its field and says it runs on this computer; Save refuses an unknown token and a blank host,
//! and a saved Proxy command shows "via command" on the Device. Its own test binary: the config
//! folder and the fake are per process.

use log_core::remote::server::{AuthMethod, Route, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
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
fn route_choices_and_their_refusals() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_route_choices_{}", std::process::id()));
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
    device::set_remote(FakeRemote::new() as Arc<dyn device::Remote>);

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
    assert!(!shows(&app, "id:set-proxy-host") && !shows(&app, "id:set-proxy-command"), "Direct has neither");

    // ---- Proxy: type, host, port (1080, 8080 for HTTP), user; a blank host is refused.
    app.press("id:set-route-proxy").unwrap();
    until(&mut app, "the Proxy fields", |a| shows(a, "id:set-proxy-host") && shows(a, "id:set-proxy-socks5"));
    assert!(shows(&app, "id:set-proxy-socks4") && shows(&app, "id:set-proxy-http") && shows(&app, "id:set-proxy-port") && shows(&app, "id:set-proxy-user"));
    app.press("id:set-proxy-http").unwrap();
    settle(&mut app, 150);
    app.press("id:set-save").unwrap();
    until(&mut app, "the refusal", |a| has(a, "Enter the proxy's address"));
    app.type_text("id:set-proxy-host", "proxy.corp").unwrap();
    settle(&mut app, 100);
    app.press("id:set-save").unwrap();
    settle(&mut app, 300);
    let saved = Store::load().servers;
    let db = saved.by_name("db").unwrap();
    match &db.route {
        Route::Proxy(p) => assert_eq!((p.host.as_str(), p.port), ("proxy.corp", 8080), "HTTP took its usual port"),
        other => panic!("{other:?}"),
    }
    assert!(has(&app, "ops@10.0.1.9 via HTTP proxy.corp:8080") || texts(&app).iter().any(|t| t.contains("via HTTP proxy.corp:8080")), "{:?}", texts(&app));

    // ---- Proxy command: the field, its note, an unknown token refused, a good one saved and shown.
    app.press("id:set-route-command").unwrap();
    until(&mut app, "the command field", |a| shows(a, "id:set-proxy-command") && !shows(a, "id:set-proxy-host"));
    assert!(texts(&app).iter().any(|t| t.starts_with("Runs on this computer each time this Device connects")), "{:?}", texts(&app));
    app.type_text("id:set-proxy-command", "nc %h %x").unwrap();
    settle(&mut app, 100);
    app.press("id:set-save").unwrap();
    until(&mut app, "the token refused", |a| has(a, "Unknown token %x"));
    // Choosing another way and back drops the draft of this one: the field starts empty.
    app.press("id:set-route-direct").unwrap();
    settle(&mut app, 150);
    app.press("id:set-route-command").unwrap();
    until(&mut app, "the command field again", |a| shows(a, "id:set-proxy-command"));
    app.type_text("id:set-proxy-command", "ssh -W %h:%p gw.corp").unwrap();
    settle(&mut app, 100);
    app.press("id:set-save").unwrap();
    settle(&mut app, 300);
    let saved = Store::load().servers;
    assert_eq!(saved.by_name("db").unwrap().route, Route::Command("ssh -W %h:%p gw.corp".into()));
    assert!(texts(&app).iter().any(|t| t.contains("via command")), "the Device says a command runs: {:?}", texts(&app));

    // ---- Back to Direct drops it.
    app.press("id:set-route-direct").unwrap();
    settle(&mut app, 150);
    app.press("id:set-save").unwrap();
    settle(&mut app, 300);
    assert_eq!(Store::load().servers.by_name("db").unwrap().route, Route::Direct);
    let _ = std::fs::remove_dir_all(&root);
}
