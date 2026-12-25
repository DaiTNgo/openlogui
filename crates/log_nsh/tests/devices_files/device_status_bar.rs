//! The Device tab's status bar (headless, `nsh-testing`, over a `FakeRemote`): the menu of the state
//! (Disconnect, Connect, Reconnect), the address a press copies, a failed transfer that stays until
//! Transfers shows it, and "retrying" said only while another try comes.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::PathBuf;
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
    for _ in 0..120 {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// prod-2, connected, on its Shell.
fn connected(tag: &str, asks: bool) -> (Headless, Arc<FakeRemote>, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_device_status_bar_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts; tests take turns (`serial`).
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", AuthMethod::Agent { socket: Default::default(), preferred_key: None })).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    if asks {
        let mut store = Store::load();
        let mut d = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
        d.asks = true;
        store.put("prod-2", &d).unwrap();
    }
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
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "connected", |a| has(a, "Connected · 38 ms"));
    (app, fake, root)
}

fn choose(app: &mut Headless, item: &str) {
    app.press("id:dev-state").unwrap();
    until(app, "the menu of the state", |a| shows(a, "id:dev-state-menu"));
    app.press(item).unwrap();
}

#[test]
fn the_state_menu_disconnects_connects_and_reconnects() {
    let _serial = crate::serial();
    let (mut app, fake, root) = connected("menu", false);
    let gone = |f: &FakeRemote| f.disconnected.lock().unwrap().len();

    choose(&mut app, "id:dev-m-disconnect");
    until(&mut app, "not connected", |a| has(a, "Not connected") && shows(a, "id:dev-connect"));
    until(&mut app, "the connection let go", |_| gone(&fake) == 1);
    choose(&mut app, "id:dev-m-connect");
    until(&mut app, "connected again", |a| has(a, "Connected · 38 ms"));

    // Reconnect ends the old connection, then makes a new one with a Shell.
    choose(&mut app, "id:dev-m-reconnect");
    until(&mut app, "the old one gone", |_| gone(&fake) == 2);
    until(&mut app, "reconnected", |a| has(a, "Connected · 38 ms") && shows(a, "id:dev-shell"));
    settle(&mut app, 500);
    assert!(has(&app, "Connected · 38 ms") && gone(&fake) == 2, "it stays: {:?}", texts(&app));

    // The address: a press copies it, and the note says so.
    app.press("id:dev-addr").unwrap();
    until(&mut app, "copied", |a| texts(a).iter().any(|t| t.starts_with("Copied ") && t.contains("10.20.4.12")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_device_that_waits_for_the_user_does_not_say_retrying() {
    let _serial = crate::serial();
    let (mut app, fake, root) = connected("asks", true);
    fake.set_down(true);
    fake.drop_shells();
    until(&mut app, "lost", |a| has(a, "Connection lost · waits for you"));
    assert!(!has(&app, "Connection lost · retrying"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_failed_transfer_stays_until_transfers_shows_it() {
    let _serial = crate::serial();
    let (mut app, fake, root) = connected("failed", false);
    let local = root.join("build.tar.gz");
    std::fs::write(&local, vec![7u8; 5000]).unwrap();
    until(&mut app, "Files", |a| shows(a, "id:dev-drop-target"));
    let drop = |app: &mut Headless| app.drop_files("id:dev-drop-target", vec![format!("file://{}", local.display())]).unwrap();

    // Ended well: said for a moment, then gone by itself.
    fake.set_upload_ms(300);
    drop(&mut app);
    until(&mut app, "uploaded", |a| has(a, "Uploaded build.tar.gz"));
    until(&mut app, "gone by itself", |a| !shows(a, "id:dev-xchip"));

    fake.cut_uploads(true);
    let other = root.join("other.bin");
    std::fs::write(&other, vec![7u8; 5000]).unwrap();
    app.drop_files("id:dev-drop-target", vec![format!("file://{}", other.display())]).unwrap();
    until(&mut app, "failed", |a| has(a, "1 transfer failed"));
    settle(&mut app, 3000);
    assert!(has(&app, "1 transfer failed"), "it stays: {:?}", texts(&app));
    app.press("id:dev-xchip").unwrap();
    until(&mut app, "Transfers", |a| shows(a, "id:dev-transfers") && !shows(a, "id:dev-xchip"));
    app.press("id:dev-panel-files").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:dev-xchip"), "seen: not said again");
    let _ = std::fs::remove_dir_all(root);
}
