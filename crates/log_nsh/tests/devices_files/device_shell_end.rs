//! How a Device Shell ends (headless, over a `FakeRemote`): `exit` ends it, a lost connection
//! gets a new Shell by itself, and nothing is asked of the Device to tell the two apart
//! (`.scratch/device-shell-stability/issues/04-*.md`, `05-*.md`).

use log_core::device::{Device, FakeRemote, Kind, Remote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device;
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

/// Whether a text on screen (the Shell's rows are texts) holds `t`.
fn says(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to `secs` for `f`.
fn until(app: &mut Headless, what: &str, secs: u64, f: impl Fn(&Headless) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

fn start() -> Headless {
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app
}

/// A double click on the Device in the dock: its tab, connecting.
fn open(app: &mut Headless, name: &str) {
    let row = format!("id:dev-{name}");
    app.press(&row).unwrap();
    app.press(&row).unwrap();
}

const ENDED: &str = "The shell ended";

/// An SSH Device `prod-2` and an ADB one `pixel-7`, over a fake network.
fn setup(name: &str) -> (std::path::PathBuf, Arc<FakeRemote>) {
    let root = std::env::temp_dir().join(format!("log_nsh_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, under the lock of `serial()`.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut pixel = Device::new("pixel-7", Kind::Adb);
    pixel.adb_serial = "R58N123ABC".into();
    Store::load().put("pixel-7", &pixel).unwrap();
    let fake = FakeRemote::new();
    fake.put("/var/log/syslog", "boot\n");
    device::set_remote(fake.clone() as Arc<dyn Remote>);
    (root, fake)
}

/// Waits for the prompt of the Shell of `name`.
fn prompt(app: &mut Headless, name: &str) {
    until(app, "the Shell's prompt", 5, |a| says(a, &format!("@{name}:~$")));
}

#[test]
fn exit_ends_the_shell_even_when_files_cannot_be_listed() {
    let _serial = crate::serial();
    let (root, fake) = setup("shell_exit");
    let mut app = start();
    open(&mut app, "prod-2");
    prompt(&mut app, "prod-2");
    // A Server with no SFTP, or one too slow to list: nothing answers but the Shell.
    fake.set_down(true);
    app.type_text("id:dev-shell", "exit 3\n").unwrap();
    until(&mut app, "the Shell ended", 5, |a| says(a, ENDED));
    // Longer than the first retry of a lost connection (4 s).
    settle(&mut app, 5000);
    assert!(says(&app, ENDED) && !shows(&app, "id:dev-lost"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_lost_connection_gets_a_new_shell_though_the_device_answers_again() {
    let _serial = crate::serial();
    let (root, fake) = setup("shell_lost");
    let mut app = start();
    open(&mut app, "prod-2");
    prompt(&mut app, "prod-2");
    settle(&mut app, 600);
    // The network is back at once: listing a folder would work.
    fake.drop_shells();
    until(&mut app, "lost", 5, |a| shows(a, "id:dev-lost"));
    assert!(!says(&app, ENDED), "{:?}", texts(&app));
    until(&mut app, "connected again", 15, |a| !shows(a, "id:dev-lost"));
    settle(&mut app, 600);
    app.type_text("id:dev-shell", "echo again\n").unwrap();
    until(&mut app, "the new Shell takes a command", 5, |a| says(a, "echo again"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn disconnect_by_the_user_does_not_reconnect() {
    let _serial = crate::serial();
    let (root, fake) = setup("shell_disconnect");
    let mut app = start();
    open(&mut app, "prod-2");
    prompt(&mut app, "prod-2");
    // Closing the tab is its disconnect.
    app.press("id:close-tab-page-device-prod-2").unwrap();
    until(&mut app, "disconnected", 5, |_| !fake.disconnected.lock().unwrap().is_empty());
    let sizes = fake.shell_sizes.lock().unwrap().len();
    settle(&mut app, 5000);
    assert_eq!(fake.shell_sizes.lock().unwrap().len(), sizes, "no Shell was started again");
    assert!(!shows(&app, "id:dev-lost"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_replugged_adb_device_gets_a_new_shell_and_exit_ends_it() {
    let _serial = crate::serial();
    let (root, fake) = setup("shell_adb");
    let mut app = start();
    open(&mut app, "pixel-7");
    prompt(&mut app, "pixel-7");
    settle(&mut app, 600);
    fake.drop_shells();
    until(&mut app, "lost", 5, |a| shows(a, "id:dev-lost"));
    until(&mut app, "connected again", 15, |a| !shows(a, "id:dev-lost"));
    settle(&mut app, 600);
    app.type_text("id:dev-shell", "echo again\n").unwrap();
    until(&mut app, "the new Shell takes a command", 5, |a| says(a, "echo again"));

    fake.set_down(true);
    app.type_text("id:dev-shell", "exit\n").unwrap();
    until(&mut app, "the Shell ended", 5, |a| says(a, ENDED));
    // Longer than the wait before a USB device is tried again (2 s).
    settle(&mut app, 3000);
    assert!(says(&app, ENDED) && !shows(&app, "id:dev-lost"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}
