//! Path History in Device Files: only the path bar records, a failed path does
//! not, the list under the bar, its keys and removal. Headless (`nsh-testing`),
//! over a `FakeRemote`: no network.

use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_core::device::{self, FakeRemote, Store};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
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
    panic!("never: {what}\n{:?}", app.screen().texts());
}

fn history() -> Vec<String> {
    Store::load().path_history("prod-2")
}

/// Types `path` in the path bar and presses Enter.
fn enter(app: &mut Headless, path: &str) {
    app.clear("id:dev-path").unwrap();
    app.type_text("id:dev-path", path).unwrap();
    app.submit("id:dev-path").unwrap();
    settle(app, 500);
}

#[test]
fn device_path_history() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_device_path_history_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    let fake = FakeRemote::new();
    fake.put("/var/log/api/app.log", "a\n");
    fake.put("/var/log/api/old/x.log", "x\n");
    fake.put("/srv/data/y.log", "y\n");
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
    until(&mut app, "listed", |a| shows(a, "id:dev-file-app.log") && shows(a, "id:dev-file-old"));

    // The Device Shell takes the keyboard as it connects, and a press on a row
    // does not take it back: go through the filter field, as device_files_browse.
    app.press("id:dev-files-filter-toggle").unwrap();
    until(&mut app, "filter field", |a| shows(a, "id:dev-files-filter"));
    app.press("id:dev-files-filter-close").unwrap();
    settle(&mut app, 200);

    // A double click (Enter) on a folder and Up are not the path bar.
    app.press("id:dev-file-old").unwrap();
    app.press_key("enter").unwrap();
    until(&mut app, "in old/", |a| shows(a, "id:dev-file-x.log"));
    app.press("id:dev-up").unwrap();
    until(&mut app, "up", |a| shows(a, "id:dev-file-app.log"));
    assert!(history().is_empty(), "{:?}", history());

    // A path that is not there is not recorded.
    enter(&mut app, "/var/log/api/nope.log");
    enter(&mut app, "/nowhere/");
    assert!(history().is_empty(), "{:?}", history());

    // Typed and Enter: recorded, newest first.
    enter(&mut app, "/srv/data/");
    enter(&mut app, "/var/log/api/old/");
    assert_eq!(history(), ["/var/log/api/old/", "/srv/data/"]);

    // The emptied bar lists the history.
    app.clear("id:dev-path").unwrap();
    until(&mut app, "history", |a| shows(a, "label:Recent path, /var/log/api/old/") && shows(a, "label:Recent path, /srv/data/"));

    // ↓ twice and Enter opens the second one, which moves to the top.
    app.press_key("down").unwrap();
    app.press_key("down").unwrap();
    app.press_key("enter").unwrap();
    until(&mut app, "in /srv/data/", |a| shows(a, "id:dev-file-y.log"));
    settle(&mut app, 300);
    assert_eq!(history(), ["/srv/data/", "/var/log/api/old/"]);

    // Typing keeps the matching history, before the folders; a press opens it.
    app.clear("id:dev-path").unwrap();
    app.type_text("id:dev-path", "/var/log/api/o").unwrap();
    until(&mut app, "history and folder", |a| shows(a, "id:dev-recent-1") && shows(a, "id:dev-suggest-old"));
    assert!(!shows(&app, "label:Recent path, /srv/data/"));
    app.press("id:dev-recent-1").unwrap();
    until(&mut app, "in old/", |a| shows(a, "id:dev-file-x.log"));

    // Shift+Delete takes the picked entry out; × (on the picked row) the next.
    settle(&mut app, 300);
    app.clear("id:dev-path").unwrap();
    until(&mut app, "history again", |a| shows(a, "id:dev-recent-2"));
    app.press_key("down").unwrap();
    app.press_key("shift+delete").unwrap();
    until(&mut app, "one left", |a| !shows(a, "id:dev-recent-2"));
    assert_eq!(history(), ["/srv/data/"]);
    app.press_key("down").unwrap();
    until(&mut app, "its ×", |a| shows(a, "id:dev-recent-remove-1"));
    app.press("id:dev-recent-remove-1").unwrap();
    settle(&mut app, 300);
    assert!(history().is_empty(), "{:?}", history());

    // Going to the field selects the whole path: a key takes its place. So with a path too long for
    // the field, which shows only its end until then.
    let long = format!("/srv/{}", "a-long-folder/".repeat(12));
    fake.put(&format!("{long}z.log"), "z\n");
    for path in ["/srv/data/", long.as_str()] {
        enter(&mut app, path);
        let shown = app.screen().input_text("id:dev-path").unwrap().unwrap_or_default().to_string();
        assert_eq!(shown == path, path != long, "cut only when long: {shown}");
        // Only the focus: nothing is typed.
        app.type_text("id:dev-path", "").unwrap();
        settle(&mut app, 300);
        assert_eq!(app.screen().input_text("id:dev-path"), Ok(Some(path)));
        app.press_key("x").unwrap();
        settle(&mut app, 100);
        assert_eq!(app.screen().input_text("id:dev-path"), Ok(Some("x")));
        app.press_key("escape").unwrap();
        settle(&mut app, 300);
    }

    // Larger text (the system's text size): fewer letters fit, and the end of the path still shows.
    let shown = |app: &Headless| app.screen().input_text("id:dev-path").unwrap().unwrap_or_default().to_string();
    let usual = shown(&app);
    app.set_environment("fontScale", |e| e.font_scale = 1.5).unwrap();
    settle(&mut app, 500);
    let large = shown(&app);
    assert!(large.chars().count() < usual.chars().count(), "{usual} -> {large}");
    assert!(large.starts_with('…') && long.ends_with(large.trim_start_matches('…')), "{large}");

    let _ = std::fs::remove_dir_all(&root);
}
