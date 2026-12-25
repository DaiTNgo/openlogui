//! The Device Shell of the app over a real sshd (headless): what the app does when the Shell ends
//! or the network breaks. Needs the test sshd (`scripts/ssh-test-env.sh`), as `log_core`'s
//! `device_shell_sshd`, whose support it uses; skipped without it.
#![cfg(unix)]

#[path = "../../../log_core/tests/ssh_support/mod.rs"]
mod ssh_support;

use log_core::device::{Connection, Remote};
use ssh_support::{Net, connect, remote, router, sshd};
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

#[test]
fn exit_ends_and_a_cut_connection_comes_back() {
    let _serial = crate::serial();
    let Some(sshd) = sshd() else { return };
    let net = Net::to(sshd.port);
    let there = sshd.device("cut", "sh", net.port);
    let no_sftp = sshd.device("nosftp", "sh", sshd.no_sftp);
    // Their host keys are trusted before the app starts: it asks nothing.
    let first = remote();
    for d in [&there, &no_sftp] {
        connect(&first, d).unwrap();
        first.disconnect(d);
    }
    device::set_remote(Arc::new(router()) as Arc<dyn Remote>);
    let mut app = start();

    // ---- No SFTP on the Server: `exit` ends the Shell and nothing connects again.
    open(&mut app, "nosftp");
    until(&mut app, "connected", 15, |a| says(a, "Connected."));
    settle(&mut app, 1000);
    app.type_text("id:dev-shell", "exit 3\n").unwrap();
    until(&mut app, "the Shell ended", 10, |a| says(a, ENDED));
    settle(&mut app, 5000);
    assert!(says(&app, ENDED) && !shows(&app, "id:dev-lost"), "{:?}", texts(&app));

    // ---- Cut, and back at once: lost, then a new Shell by itself.
    open(&mut app, "cut");
    until(&mut app, "connected", 15, |a| says(a, "Connected."));
    settle(&mut app, 1000);
    net.cut();
    net.back();
    until(&mut app, "lost", 10, |a| shows(a, "id:dev-lost"));
    until(&mut app, "connected again", 20, |a| !shows(a, "id:dev-lost"));
    settle(&mut app, 1000);
    app.type_text("id:dev-shell", "echo one''two\n").unwrap();
    until(&mut app, "the new Shell takes a command", 10, |a| says(a, "onetwo"));

    // ---- Cut until the retries run out, then back: Enter starts it again.
    log_nsh::devices::set_retry_wait(Some(100));
    net.cut();
    until(&mut app, "it gave up", 60, |a| says(a, "Could not reconnect: "));
    net.back();
    settle(&mut app, 1000);
    assert!(shows(&app, "id:dev-lost"), "it waits for the user");
    app.type_text("id:dev-shell", "\n").unwrap();
    until(&mut app, "connected again", 20, |a| !shows(a, "id:dev-lost"));
    log_nsh::devices::set_retry_wait(None);
    settle(&mut app, 1000);
    app.type_text("id:dev-shell", "echo three''four\n").unwrap();
    until(&mut app, "the new Shell takes a command", 10, |a| says(a, "threefour"));
}

#[test]
fn closing_a_tab_whose_shell_runs_a_command_asks() {
    let _serial = crate::serial();
    let Some(sshd) = sshd() else { return };
    let d = sshd.device("busy", "sh", sshd.port);
    let first = remote();
    connect(&first, &d).unwrap();
    first.disconnect(&d);
    device::set_remote(Arc::new(router()) as Arc<dyn Remote>);
    let mut app = start();
    let (tab, close) = ("id:tab-page-device-busy", "id:close-tab-page-device-busy");
    open(&mut app, "busy");
    until(&mut app, "connected", 15, |a| says(a, "Connected."));
    settle(&mut app, 1000);
    app.type_text("id:dev-shell", "echo one''two; sleep 100\n").unwrap();
    until(&mut app, "it runs", 10, |a| says(a, "onetwo"));
    settle(&mut app, 500);

    // ---- Cancel keeps the command: it still has the terminal.
    app.press(close).unwrap();
    until(&mut app, "asked", 5, |a| shows(a, "id:dev-ending") && says(a, "sleep is running"));
    app.press("id:dev-ending-cancel").unwrap();
    until(&mut app, "kept", 5, |a| !shows(a, "id:dev-ending"));
    assert!(shows(&app, tab));
    app.press(close).unwrap();
    until(&mut app, "asked again", 5, |a| shows(a, "id:dev-ending"));
    app.press("id:dev-ending-go").unwrap();
    until(&mut app, "closed", 5, |a| !shows(a, tab));

    // ---- At its prompt it closes with no question.
    open(&mut app, "busy");
    until(&mut app, "connected", 15, |a| says(a, "Connected."));
    settle(&mut app, 1500);
    app.press(close).unwrap();
    until(&mut app, "closed", 5, |a| !shows(a, tab));
    assert!(!shows(&app, "id:dev-ending"));
}
