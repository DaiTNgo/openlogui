//! The number running over the right dock's Transfers button: up as transfers
//! start, down as they are cancelled and finish, gone at 0, said by the
//! button's name, and nothing of the footer moves. Headless (`nsh-testing`),
//! over a `FakeRemote`. Agent transfers are rows of the same Device (`xfer`).

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::sync::Arc;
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

/// Waits up to 6 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..120 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

fn seed(root: &Path) {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/srv/app/".into();
    store.put("prod-2", &p2).unwrap();
}

#[test]
fn transfers_button_counts_the_running() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_transfers_badge_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    seed(&root);
    let fake = FakeRemote::new();
    fake.put("/srv/app/app.log", "a\n");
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
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "listed", |a| shows(a, "id:dev-file-app.log"));

    let footer = |a: &Headless| {
        ["id:dev-panel-transfers", "id:dev-hide-dock"].map(|s| a.screen().layout(s).unwrap().expect("in the footer").bounds)
    };
    let before = footer(&app);
    assert!(!shows(&app, "id:dev-xbadge"), "hidden at 0");

    // Start: two files sent.
    let uris: Vec<String> = ["one.bin", "two.bin"]
        .iter()
        .map(|n| {
            let p = root.join(n);
            std::fs::write(&p, vec![1u8; 100]).unwrap();
            format!("file://{}", p.display())
        })
        .collect();
    fake.set_upload_ms(3000);
    app.drop_files("id:dev-drop-target", uris).unwrap();
    until(&mut app, "two running", |a| shows(a, "label:Transfers, 2 running"));
    assert!(shows(&app, "id:dev-xbadge"));
    assert_eq!(footer(&app), before, "nothing moves when the count shows");

    // Cancel one. The press on the button switches to the panel.
    app.press("id:dev-panel-transfers").unwrap();
    settle(&mut app, 150);
    let cancel = (1..200).map(|i| format!("id:dev-x-cancel-{i}")).find(|s| shows(&app, s)).expect("a row with Cancel");
    app.press(&cancel).unwrap();
    until(&mut app, "one running", |a| shows(a, "label:Transfers, 1 running"));

    // Finish.
    until(&mut app, "none running", |a| !shows(a, "id:dev-xbadge"));
    assert!(!shows(&app, "label:Transfers, 1 running"));
}
