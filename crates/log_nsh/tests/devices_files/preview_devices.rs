//! Devices in the Preview Tab (ADR-0056, `.scratch/preview-tab/issues/03`), which logs share: a click looks,
//! a double click, a changed field or a connection keeps.

use log_core::device::{self, FakeRemote, Foreground, Remote};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const NAMES: [&str; 3] = ["ant", "bee", "cat"];

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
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

/// The tabs from left to right: Devices by name, logs by their Log Space's id.
fn tabs(app: &Headless) -> Vec<String> {
    let ids = NAMES.iter().map(|n| (n.to_string(), format!("page-device-{n}"))).chain((1..4).map(|i| (i.to_string(), i.to_string()))).chain([("settings".to_string(), "page-settings".to_string())]);
    let mut v: Vec<(f32, String)> = ids.filter_map(|(n, id)| Some((app.screen().layout(&format!("id:tab-{id}")).ok()??.bounds.origin.x.0, n))).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v.into_iter().map(|(_, n)| n).collect()
}

fn preview(app: &Headless) -> Option<String> {
    let on: Vec<String> = NAMES.iter().map(|n| n.to_string()).chain(["x.log".to_string(), "y.log".to_string()]).filter(|n| shows(app, &format!("label:{n} — preview"))).collect();
    assert!(on.len() <= 1, "one Preview Tab: {on:?}");
    on.first().cloned()
}

fn is(app: &Headless, want: &[&str], looked: Option<&str>) {
    assert_eq!((tabs(app), preview(app).as_deref()), (want.iter().map(|s| s.to_string()).collect(), looked), "{:?}", texts(app));
}

fn click(app: &mut Headless, id: &str) {
    settle(app, 700);
    app.press(&format!("id:{id}")).unwrap();
    settle(app, 400);
}

fn double(app: &mut Headless, id: &str) {
    settle(app, 700);
    app.press(&format!("id:{id}")).unwrap();
    app.press(&format!("id:{id}")).unwrap();
    settle(app, 400);
}

fn start(root: &Path) -> (Headless, Arc<FakeRemote>) {
    // SAFETY: under `serial()`, before the engine starts.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    let mut servers = ServerStore::default();
    for (i, n) in NAMES.iter().enumerate() {
        let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
        servers.save(Server::new(n, &format!("10.0.0.{i}"), "deploy", agent)).unwrap();
    }
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let fake = FakeRemote::new();
    fake.put("/var/log/syslog", "boot\n");
    device::set_remote(fake.clone() as Arc<dyn Remote>);
    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    (app, fake)
}

#[test]
fn a_click_looks_at_a_device_and_work_or_a_connection_keeps_it() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path());
    for n in NAMES {
        click(&mut app, &format!("dev-{n}"));
        is(&app, &[n], Some(n));
    }
    assert_eq!(app.screen().input_text("id:set-host").unwrap(), Some("10.0.0.2"), "the third's Settings");
    assert!(fake.shell_sizes.lock().unwrap().is_empty(), "nothing connected");

    // A field changed: it stays, with the change.
    app.type_text("id:set-host", "9").unwrap();
    settle(&mut app, 200);
    is(&app, &["cat"], None);
    click(&mut app, "dev-ant");
    is(&app, &["cat", "ant"], Some("ant"));
    click(&mut app, "tab-page-device-cat");
    assert_eq!(app.screen().input_text("id:set-host").unwrap(), Some("10.0.0.29"));

    // Its menu and a double click on the tab keep one too.
    app.right_click("id:tab-page-device-ant").unwrap();
    settle(&mut app, 100);
    assert_eq!(app.menu().unwrap()[0].label, "Keep Tab");
    app.choose_menu_item("Keep Tab").unwrap();
    settle(&mut app, 200);
    is(&app, &["cat", "ant"], None);
    for n in ["ant", "cat"] {
        click(&mut app, &format!("close-tab-page-device-{n}"));
    }
    click(&mut app, "dev-ant");
    double(&mut app, "tab-page-device-ant");
    is(&app, &["ant"], None);
    click(&mut app, "close-tab-page-device-ant");

    // A double click connects, in the place of the Preview Tab, and a busy Shell is never asked about nor cut.
    click(&mut app, "dev-ant");
    double(&mut app, "dev-bee");
    until(&mut app, "the Shell", |a| texts(a).iter().any(|t| t.contains("@bee:~$")));
    is(&app, &["bee"], None);
    let before = fake.disconnected.lock().unwrap().len();
    fake.run_in_shells(Foreground::Busy(Some("make".into())), 0);
    click(&mut app, "dev-ant");
    click(&mut app, "dev-cat");
    is(&app, &["bee", "cat"], Some("cat"));
    assert!(!shows(&app, "id:dev-ending"), "nothing is asked: {:?}", texts(&app));
    let let_go = fake.disconnected.lock().unwrap()[before..].to_vec();
    assert!(!let_go.iter().any(|d| d.contains("bee")), "still connected: {let_go:?}");

    // Lost: it goes on trying, kept.
    fake.set_down(true);
    fake.drop_shells();
    settle(&mut app, 500);
    click(&mut app, "dev-ant");
    is(&app, &["bee", "ant"], Some("ant"));
}

#[test]
fn logs_and_devices_take_each_others_place() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, _fake) = start(root.path());
    click(&mut app, "dock-spaces");
    for n in ["x", "y"] {
        let f = root.path().join(format!("{n}.log"));
        std::fs::write(&f, format!("2026-12-08 10:00:01.000 INFO {n} line\n")).unwrap();
        app.press("id:open-files").unwrap();
        settle(&mut app, 200);
        app.type_text("id:pk-input", &f.display().to_string()).unwrap();
        settle(&mut app, 200);
        app.submit("id:pk-input").unwrap();
        settle(&mut app, 1000);
    }
    is(&app, &["1", "2"], None);
    click(&mut app, "close-tab-2");
    app.press_key("mod+,").unwrap();
    settle(&mut app, 300);
    is(&app, &["1", "settings"], None);

    let logs = |app: &mut Headless| {
        app.press("id:dock-spaces").unwrap();
        settle(app, 200);
    };
    let devices = |app: &mut Headless| {
        app.press("id:dock-devices").unwrap();
        settle(app, 200);
    };
    // A log, then a Device, then the log: one tab, always between the same two.
    click(&mut app, "space-2");
    is(&app, &["1", "2", "settings"], Some("y.log"));
    devices(&mut app);
    click(&mut app, "dev-ant");
    is(&app, &["1", "ant", "settings"], Some("ant"));
    assert!(shows(&app, "id:set-host"), "the Device shows, not the log beside it: {:?}", texts(&app));
    logs(&mut app);
    click(&mut app, "space-2");
    is(&app, &["1", "2", "settings"], Some("y.log"));
    assert!(texts(&app).iter().any(|t| t == "y line"), "read again: {:?}", texts(&app));

    // Work in the log keeps it: the Device opens beside, and closing that shows a log again.
    app.type_text("id:search", "line").unwrap();
    settle(&mut app, 300);
    devices(&mut app);
    click(&mut app, "dev-bee");
    is(&app, &["1", "2", "settings", "bee"], Some("bee"));
    click(&mut app, "close-tab-page-device-bee");
    assert_eq!(app.screen().input_text("id:search").unwrap(), Some("line"));

    // With no other log open there is none under the Device: closing it leaves the tabs there are.
    click(&mut app, "close-tab-2");
    click(&mut app, "close-tab-1");
    logs(&mut app);
    click(&mut app, "space-1");
    devices(&mut app);
    click(&mut app, "dev-cat");
    is(&app, &["cat", "settings"], Some("cat"));
    click(&mut app, "close-tab-page-device-cat");
    is(&app, &["settings"], None);
}
