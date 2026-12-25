//! Pause on a source that writes more than a Live Window (architecture-review 01; headless, over a
//! `FakeRemote`): only the newest Live Window waits, the status bar and the Paused strip say how many
//! lines left, and Resume shows the newest lines under a Break with that count.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const APP: &str = "/var/log/api/app.log";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn says(app: &Headless, part: &str) -> bool {
    texts(app).iter().any(|x| x.contains(part))
}

/// Whether something on screen is labelled `t`: the status bar says its line count in a label, not in text.
fn bar_says(app: &Headless, t: &str) -> bool {
    app.screen().count(&format!("label:{t}")).unwrap_or(0) > 0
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

fn lines(from: usize, to: usize) -> String {
    (from..to).map(|i| format!("2026-12-08 10:{:02}:{:02}.000 INFO api line {i}\n", i / 60, i % 60)).collect()
}

#[test]
fn a_long_pause_keeps_the_newest_live_window_and_says_what_left() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_live_pause_window_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
    }
    let mut servers = ServerStore::default();
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    std::fs::write(root.join("cfg/settings.tsv"), "liveWindow\t20\nfullRead\t100\n").unwrap();
    let fake = FakeRemote::new();
    fake.put(APP, &lines(0, 3));
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press_key("mod+o").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pk-input", "prod-2").unwrap();
    until(&mut app, "listed", |a| has(a, "app.log"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| bar_says(a, "3 lines") && has(a, "Live · prod-2"));

    app.press("id:live-pause").unwrap();
    until(&mut app, "paused", |a| has(a, "Paused · 0 waiting"));
    // Up to the Live Window nothing is said to have left.
    fake.grow(APP, &lines(3, 23));
    until(&mut app, "a Live Window waits", |a| has(a, "Paused · 20 waiting"));
    fake.grow(APP, &lines(23, 53));
    until(&mut app, "the older ones left", |a| has(a, "Paused · 20 waiting · 30 left the window"));
    assert!(says(&app, "20 new lines are waiting, 30 older ones left the Live Window"), "{:?}", texts(&app));
    assert!(bar_says(&app, "3 lines"), "the view does not change while Paused");

    app.press("id:live-resume").unwrap();
    until(&mut app, "resumed", |a| bar_says(a, "20 lines") && has(a, "api line 52"));
    assert!(has(&app, "api line 33") && !has(&app, "api line 32") && !has(&app, "api line 2"), "{:?}", texts(&app));
    assert!(says(&app, "30 older lines left the Live Window"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
