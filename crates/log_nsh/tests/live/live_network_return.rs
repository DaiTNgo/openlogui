//! The network comes back (`network()` goes from no link to a link): a file of
//! a Live Log Space that waits to reconnect is told to try at once. A change
//! from one link to another tells it nothing.

use log_core::device::{self, FakeRemote, Store};
use log_core::live::SourceCommand;
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Network, NetworkKind, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const API: &str = "/var/log/api/app.log";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn has_start(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.starts_with(t))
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

fn link(app: &mut Headless, kind: NetworkKind) {
    app.set_environment("network", |e| e.network = Network::new(kind)).unwrap();
    settle(app, 200);
}

#[test]
fn a_file_waiting_to_reconnect_tries_when_the_network_returns() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_live_network_return_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-1", "10.20.4.11", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let _ = Store::load();

    let fake = FakeRemote::new();
    fake.put(API, "2026-12-08 10:00:01.000 INFO api line 1\n");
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
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &format!("prod-1:{API}")).unwrap();
    until(&mut app, "file listed", |a| has(a, "app.log") && has(a, "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| has(a, "api line 1") && has(a, "Live · prod-1"));
    let tries = || fake.told(API).iter().filter(|c| **c == SourceCommand::Reconnect).count();

    link(&mut app, NetworkKind::None);
    fake.lose_device("prod-1");
    until(&mut app, "reconnecting", |a| has_start(a, "Reconnecting prod-1"));
    assert_eq!(tries(), 0, "nothing while there is no link");

    link(&mut app, NetworkKind::Wifi);
    assert_eq!(tries(), 1, "told to try when the link returns");

    link(&mut app, NetworkKind::Wired);
    assert_eq!(tries(), 1, "another link is no return");
}
