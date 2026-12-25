//! The title bar (headless, `nsh-testing`): it names what the tab shows (the
//! Log Space, a page), with no app name and no `static` / `live`; the Log
//! Space's name (in a File View the file's) opens the menu of its row in the
//! Log Spaces dock, with the pointer and with the keyboard.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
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

/// What the view `sel` says.
fn said(app: &Headless, sel: &str) -> String {
    app.screen().match_texts(sel).unwrap_or_default().concat()
}

fn bar(app: &Headless) -> String {
    said(app, "id:titlebar")
}

/// The name on the title's button.
fn named(app: &Headless) -> String {
    said(app, "id:title-space-label")
}

fn menu(app: &Headless) -> Vec<String> {
    app.menu().unwrap_or_default().into_iter().map(|e| e.label.to_string()).filter(|l| !l.is_empty() && !l.starts_with('-')).collect()
}

fn title_menu(app: &mut Headless) -> Vec<String> {
    app.press("id:title-space").unwrap();
    until(app, "the title's menu", |a| a.menu().is_some());
    menu(app)
}

fn row_menu(app: &mut Headless, row: &str) -> Vec<String> {
    app.right_click(row).unwrap();
    settle(app, 100);
    let items = menu(app);
    app.close_menu().unwrap();
    settle(app, 100);
    items
}

/// A fresh folder with `api.log` and `worker.log`, in no Project, and the config folder in it.
fn files(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_title_bar_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let (api, worker) = (root.join("api.log"), root.join("worker.log"));
    std::fs::write(&api, "2026-12-08 10:00:01.000 INFO api starting\n2026-12-08 10:00:03.000 ERROR api failed\n").unwrap();
    std::fs::write(&worker, "2026-12-08 10:00:02.000 INFO worker starting\n").unwrap();
    // SAFETY: set before the engine starts, behind `serial`.
    unsafe {
        std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg"));
        std::env::set_var("LOG_NSH_DOWNLOAD_DIR", root.join("downloads"));
    }
    (root, api, worker)
}

fn start(os: Os, path: Option<&Path>) -> Headless {
    log_nsh::set_open_path(path.map(Path::to_path_buf));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    app
}

/// The Device `prod-2`, with one log, over a `FakeRemote`.
fn device_prod_2(root: &Path) -> Arc<FakeRemote> {
    let mut servers = ServerStore::default();
    let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
    servers.save(Server::new("prod-2", "10.20.4.12", "deploy", agent)).unwrap();
    servers.save_to(&root.join("cfg/servers.json")).unwrap();
    let mut store = Store::load();
    let mut p2 = store.devices().into_iter().find(|d| d.name == "prod-2").unwrap();
    p2.default_logs = "/var/log/api/".into();
    store.put("prod-2", &p2).unwrap();
    let fake = FakeRemote::new();
    fake.put("/var/log/api/app.log", "2026-12-08 10:00:01.000 INFO api one\n");
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    fake
}

fn rename_from_title(app: &mut Headless, to: &str) {
    title_menu(app);
    app.choose_menu_item("Rename…").unwrap();
    until(app, "the Rename card", |a| shows(a, "id:space-ask-input"));
    app.clear("id:space-ask-input").unwrap();
    app.type_text("id:space-ask-input", to).unwrap();
    app.submit("id:space-ask-input").unwrap();
    settle(app, 300);
}

#[test]
fn the_title_follows_the_tab_shown() {
    let _serial = crate::serial();
    let (root, api, _) = files("follows");
    let _fake = device_prod_2(&root);
    let mut app = start(Os::MacOs, Some(&api));
    until(&mut app, "the log", |a| shows(a, "id:title-space"));
    let name = named(&app);
    assert!(name.contains("api"), "{name:?}");
    // In no Project: the name alone, no app name, no `static`.
    assert!(!shows(&app, "id:project"), "{:?}", bar(&app));
    assert!(!bar(&app).contains("openlogui") && !bar(&app).contains("static"), "{:?}", bar(&app));

    app.press("id:settings").unwrap();
    settle(&mut app, 300);
    assert_eq!(said(&app, "id:title-page"), "Settings");
    assert!(!shows(&app, "id:title-space") && !shows(&app, "id:space"), "a page is named alone: {:?}", bar(&app));

    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "the Device tab", |a| said(a, "id:title-page") == "prod-2");

    app.press("id:close-tab-page-device-prod-2").unwrap();
    settle(&mut app, 200);
    app.press("id:close-tab-page-settings").unwrap();
    until(&mut app, "the log again", |a| named(a) == name && !shows(a, "id:title-page"));

    // A rename shows at once, and is done from the title with the left dock hidden.
    app.press_key("mod+b").unwrap();
    settle(&mut app, 300);
    assert!(!shows(&app, "id:left-dock"), "{:?}", texts(&app));
    rename_from_title(&mut app, "payments");
    assert_eq!(named(&app), "payments");
    assert!(shows(&app, "label:payments, Log Space actions"));
    assert!(app.screen().accessibility_state("id:title-space").unwrap().has_popup, "it says that it opens a menu");

    // A long name is cut at the least width, and pushes nothing off.
    rename_from_title(&mut app, &"long-name-".repeat(20));
    app.set_viewport(Size { width: Points(720.0), height: Points(860.0) }).unwrap();
    settle(&mut app, 400);
    let bounds = |id: &str| app.screen().layout(id).unwrap().unwrap_or_else(|| panic!("{id} not on screen")).bounds;
    let (name, palette, gear) = (bounds("id:title-space"), bounds("id:palette-button"), bounds("id:settings"));
    assert!(name.origin.x.0 + name.size.width.0 <= palette.origin.x.0, "name {name:?}, palette {palette:?}");
    assert!(gear.origin.x.0 + gear.size.width.0 <= 720.0, "gear {gear:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_titles_menu_is_the_rows_and_in_a_file_view_the_files() {
    let _serial = crate::serial();
    let (root, api, worker) = files("menu");
    let _fake = device_prod_2(&root);
    let mut app = start(Os::MacOs, Some(&api));
    until(&mut app, "the log", |a| shows(a, "id:title-space"));

    // A Static Log Space: the same items as its row.
    let from_title = title_menu(&mut app);
    app.close_menu().unwrap();
    settle(&mut app, 100);
    assert_eq!(from_title, row_menu(&mut app, "id:space-1"));

    // Two files, then one of them alone: the title's menu is that file's.
    app.right_click("id:space-1").unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Add files…").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pk-input", &worker.display().to_string()).unwrap();
    settle(&mut app, 300);
    app.submit("id:pk-input").unwrap();
    until(&mut app, "two files", |a| shows(a, "id:space-1-file-1"));
    app.press("id:space-1-file-1").unwrap();
    until(&mut app, "the File View", |a| named(a) == "worker.log" && shows(a, "id:title-file"));
    assert!(said(&app, "id:space").contains("api"), "the Log Space's name comes first: {:?}", bar(&app));
    let from_title = title_menu(&mut app);
    app.close_menu().unwrap();
    settle(&mut app, 100);
    assert_eq!(from_title, row_menu(&mut app, "id:space-1-file-1"));
    assert!(from_title.iter().any(|i| i == "Remove from Log Space"), "{from_title:?}");

    // A Live Log Space: the same items as its row.
    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", "prod-2").unwrap();
    until(&mut app, "default logs ticked", |a| texts(a).iter().any(|t| t == "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| texts(a).iter().any(|t| t == "Live · prod-2"));
    assert!(!said(&app, "id:title-space-label").contains("live"));
    let id = (2..64).find(|n| shows(&app, &format!("id:space-{n}"))).expect("the Live Log Space's row");
    let from_title = title_menu(&mut app);
    app.close_menu().unwrap();
    settle(&mut app, 100);
    assert_eq!(from_title, row_menu(&mut app, &format!("id:space-{id}")));
    let _ = std::fs::remove_dir_all(&root);
}

/// On Linux: the headless keyboard gives key presses to a focused view there.
#[test]
fn the_titles_name_opens_with_enter_and_keeps_the_focus() {
    let _serial = crate::serial();
    let (root, api, _) = files("keys");
    let mut app = start(Os::Linux, Some(&api));
    until(&mut app, "the log", |a| shows(a, "id:title-space"));
    // Tab until the name has the focus: its tooltip, with the path, shows then.
    let path = api.display().to_string();
    let tip = |a: &Headless| texts(a).iter().any(|t| t.contains('\n') && t.contains(&path));
    let mut tabs = 0;
    while !tip(&app) && tabs < 60 {
        app.press_key("tab").unwrap();
        settle(&mut app, 200);
        tabs += 1;
    }
    assert!(tip(&app), "never focused: {:?}", texts(&app));
    for turn in ["opens", "opens again: Esc gave the focus back"] {
        app.press_key("enter").unwrap();
        until(&mut app, turn, |a| a.menu().is_some());
        assert!(menu(&app).iter().any(|i| i == "Rename…"), "{:?}", menu(&app));
        app.close_menu().unwrap();
        settle(&mut app, 200);
    }
    let _ = std::fs::remove_dir_all(&root);
}
