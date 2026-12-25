//! The title bar (headless, `nsh-testing`): it names what the tab shows (the
//! Log Space, a page), with no app name and no `static` / `live`; the Log
//! Space's name (in a File View the file's) opens the menu of its row in the
//! Log Spaces dock, with the pointer and with the keyboard.

use log_core::device::{self, FakeRemote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use log_nsh::mcp::view_testing as vt;
use nsh_core::desktop::DesktopCommand;
use nsh_core::element::Root;
use nsh_core::geometry::{Bounds, Point, Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_core::Command;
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

fn bounds_of(app: &Headless, sel: &str) -> Bounds<Points> {
    app.screen().layout(sel).unwrap().unwrap_or_else(|| panic!("{sel} not on screen")).bounds
}

/// The place the app last asked a menu to be shown at (None: at the pointer).
fn menu_at(app: &Headless) -> Option<Point<Points>> {
    app.screen()
        .commands()
        .iter()
        .rev()
        .find_map(|(_, c)| match c {
            Command::Desktop(d) => match &**d {
                DesktopCommand::PopupMenu { at, .. } => Some(*at),
                _ => None,
            },
            _ => None,
        })
        .flatten()
}

fn assert_menu_under_the_name(app: &Headless, how: &str) {
    let name = bounds_of(app, "id:title-space");
    let at = menu_at(app).unwrap_or_else(|| panic!("{how}: the menu has no place of its own"));
    assert!((at.x.0 - name.origin.x.0).abs() < 1.0 && (at.y.0 - name.origin.y.0 - name.size.height.0).abs() < 1.0, "{how}: menu at {at:?}, name {name:?}");
}

/// Rests the pointer on the title's name, until its tooltip holds `part`.
fn name_tip(app: &mut Headless, part: &str) {
    app.hover("id:settings").unwrap();
    settle(app, 300);
    app.hover("id:title-space").unwrap();
    until(app, part, |a| texts(a).iter().any(|t| t.contains('\n') && t.contains(part)));
}

/// Runs `f` on a tokio runtime in its own thread while the test thread keeps
/// the headless app going (as the MCP Server's handlers run).
fn off_ui<R: Send + 'static>(app: &mut Headless, f: impl Future<Output = R> + Send + 'static) -> R {
    let t = std::thread::spawn(move || tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap().block_on(f));
    while !t.is_finished() {
        settle(app, 20);
    }
    t.join().unwrap()
}

/// The folder the process is in, put back when dropped (also by a failed test).
struct StartedIn(PathBuf);

impl StartedIn {
    fn new(dir: &Path) -> Self {
        let back = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir).unwrap();
        StartedIn(back)
    }
}

impl Drop for StartedIn {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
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

/// Rename… in the title's menu: the name becomes the field, no dialog asks and the bar keeps its height.
fn edit_name_in_title(app: &mut Headless, to: &str) {
    let bar = bounds_of(app, "id:titlebar");
    title_menu(app);
    app.choose_menu_item("Rename…").unwrap();
    until(app, "the field", |a| shows(a, "id:space-ask-input"));
    assert_eq!(app.screen().count("id:space-ask-input"), Ok(1), "not in the sidebar's row too");
    assert!(!shows(app, "id:space-ask") && !shows(app, "id:title-space"), "{:?}", texts(app));
    let field = bounds_of(app, "id:space-ask-input");
    assert!(field.origin.y.0 >= bar.origin.y.0 && field.origin.y.0 + field.size.height.0 <= bar.origin.y.0 + bar.size.height.0, "field {field:?}, bar {bar:?}");
    assert_eq!(bounds_of(app, "id:titlebar"), bar);
    app.clear("id:space-ask-input").unwrap();
    app.type_text("id:space-ask-input", to).unwrap();
}

fn rename_from_title(app: &mut Headless, to: &str) {
    edit_name_in_title(app, to);
    app.submit("id:space-ask-input").unwrap();
    until(app, "the name again", |a| shows(a, "id:title-space") && !shows(a, "id:space-ask-input"));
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

    // Esc puts the old name back.
    edit_name_in_title(&mut app, "no");
    app.press_key("escape").unwrap();
    until(&mut app, "the old name", |a| named(a) == "payments");

    // The Command Palette has no place of its own: a dialog asks.
    app.press_key("mod+shift+p").unwrap();
    settle(&mut app, 200);
    app.type_text("id:pal-input", "rename log space").unwrap();
    settle(&mut app, 200);
    app.press("id:pal-log_space-rename").unwrap();
    until(&mut app, "the dialog", |a| shows(a, "id:space-ask") && shows(a, "id:space-ask-input"));
    app.press_key("escape").unwrap();
    until(&mut app, "no dialog", |a| !shows(a, "id:space-ask"));

    // A long name is cut at the least width, and pushes nothing off.
    rename_from_title(&mut app, &"long-name-".repeat(20));
    app.set_viewport(Size { width: Points(720.0), height: Points(860.0) }).unwrap();
    settle(&mut app, 400);
    let (name, palette, gear) = (bounds_of(&app, "id:title-space"), bounds_of(&app, "id:palette-button"), bounds_of(&app, "id:settings"));
    assert!(name.origin.x.0 + name.size.width.0 <= palette.origin.x.0, "name {name:?}, palette {palette:?}");
    assert!(gear.origin.x.0 + gear.size.width.0 <= 720.0, "gear {gear:?}");
    // The ▾ (12 pt, after the label) is whole inside the button.
    let label = bounds_of(&app, "id:title-space-label");
    assert!(label.origin.x.0 + label.size.width.0 + 12.0 <= name.origin.x.0 + name.size.width.0, "label {label:?}, button {name:?}");
    assert!(!app.screen().layout("id:title-space").unwrap().unwrap().clipped);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_titles_menu_is_the_rows_and_in_a_file_view_the_files() {
    let _serial = crate::serial();
    let (root, api, worker) = files("menu");
    let _fake = device_prod_2(&root);
    let mut app = start(Os::MacOs, Some(&api));
    until(&mut app, "the log", |a| shows(a, "id:title-space"));

    // A Static Log Space: the same items as its row, under the name by a press and by a right click.
    let from_title = title_menu(&mut app);
    assert_menu_under_the_name(&app, "press");
    app.close_menu().unwrap();
    settle(&mut app, 100);
    app.right_click("id:title-space").unwrap();
    until(&mut app, "the menu of a right click", |a| a.menu().is_some());
    assert_eq!(menu(&app), from_title);
    assert_menu_under_the_name(&app, "right click");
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
    // Its Rename… is the file's name here; the Log Space's before it stays, and so does the file on disk.
    let space = said(&app, "id:space");
    edit_name_in_title(&mut app, "worker-eu.log");
    assert!(shows(&app, "id:space-ask-hint"), "{:?}", texts(&app));
    assert_eq!(said(&app, "id:space"), space);
    app.submit("id:space-ask-input").unwrap();
    until(&mut app, "the file's new name", |a| named(a) == "worker-eu.log");
    settle(&mut app, 500);
    assert!(shows(&app, "id:title-file") && named(&app) == "worker-eu.log", "the File View stays: {:?}", bar(&app));
    assert_eq!(said(&app, "id:space"), space);
    assert!(worker.exists());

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
fn the_titles_name_opens_with_enter_or_space_and_keeps_the_focus() {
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
    for (key, turn) in [("enter", "Enter opens"), ("space", "Space opens: Esc gave the focus back"), ("enter", "opens again")] {
        app.press_key(key).unwrap();
        until(&mut app, turn, |a| a.menu().is_some());
        assert!(menu(&app).iter().any(|i| i == "Rename…"), "{:?}", menu(&app));
        assert_menu_under_the_name(&app, key);
        app.close_menu().unwrap();
        settle(&mut app, 200);
    }
    // After a rename the name has the focus again: Enter opens its menu.
    rename_from_title(&mut app, "payments");
    settle(&mut app, 200);
    app.press_key("enter").unwrap();
    until(&mut app, "the menu after a rename", |a| a.menu().is_some());
    app.close_menu().unwrap();
    settle(&mut app, 200);
    // The focus goes elsewhere (a press does the same): the new name is kept.
    edit_name_in_title(&mut app, "payments-eu");
    app.press_key("tab").unwrap();
    until(&mut app, "the name kept", |a| shows(a, "id:title-space") && named(a) == "payments-eu");
    assert!(!shows(&app, "id:space-ask-input"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_names_tooltip_gives_where_the_lines_come_from() {
    let _serial = crate::serial();
    let (root, _, _) = files("tip");
    let _fake = device_prod_2(&root);
    let dir = root.join("payments");
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["api", "db", "worker"] {
        std::fs::write(dir.join(format!("{name}.log")), format!("2026-12-08 10:00:01.000 INFO {name} one\n")).unwrap();
    }
    let mut app = start(Os::MacOs, None);

    // Several files: how many, and the folder they are in.
    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", &dir.join("*.log").display().to_string()).unwrap();
    settle(&mut app, 300);
    app.press("id:pk-open").unwrap();
    until(&mut app, "three files", |a| shows(a, "id:title-space"));
    settle(&mut app, 500);
    name_tip(&mut app, "3 files in ");
    assert!(texts(&app).iter().any(|t| t.contains("\n3 files in ") && t.ends_with("payments")), "{:?}", texts(&app));

    // A Remote File: its Device and its path there.
    app.press_key("mod+o").unwrap();
    settle(&mut app, 150);
    app.clear("id:pk-input").unwrap();
    app.type_text("id:pk-input", "prod-2").unwrap();
    until(&mut app, "default logs ticked", |a| texts(a).iter().any(|t| t == "the newest lines"));
    app.press("id:pk-follow").unwrap();
    until(&mut app, "following", |a| texts(a).iter().any(|t| t == "Live · prod-2"));
    settle(&mut app, 500);
    name_tip(&mut app, "prod-2:/var/log/api/app.log");
    let _ = std::fs::remove_dir_all(&root);
}

const RUNS: &str = "2026-12-08 10:00:00.000 INFO START checkout\n\
2026-12-08 10:00:02.000 INFO payment ok\n\
2026-12-08 10:01:00.000 INFO START checkout\n\
2026-12-08 10:01:02.000 INFO payment ok\n\
2026-12-08 10:02:00.000 INFO START checkout\n\
2026-12-08 10:02:03.000 ERROR vnpay timeout\n";

#[test]
fn a_project_an_agent_tab_and_a_compare_are_named() {
    let _serial = crate::serial();
    let (root, _, _) = files("project");
    std::fs::create_dir_all(root.join("proj/.logviewer")).unwrap();
    std::fs::create_dir_all(root.join("proj/logs")).unwrap();
    let api = root.join("proj/logs/api.log");
    std::fs::write(&api, RUNS).unwrap();
    vt::enable();
    let mut app = start(Os::MacOs, Some(&api));
    until(&mut app, "the log", |a| shows(a, "id:title-space"));
    let name = named(&app);
    let crumbs = format!("proj/{name}");
    assert_eq!(said(&app, "id:project"), "proj");
    assert!(bar(&app).contains(&crumbs), "{:?}", bar(&app));

    // An Agent Tab on a Log Space not read: the Project of its first source, known before reading.
    let space = off_ui(&mut app, vt::shown_space()).expect("a log tab shows");
    off_ui(&mut app, vt::close_user_tab(space));
    until(&mut app, "no tab", |a| !shows(a, "id:title-space"));
    let agent = off_ui(&mut app, vt::open_agent_tab(1, space)).expect("an Agent Tab");
    off_ui(&mut app, vt::show_view(agent));
    until(&mut app, "the Agent Tab, not read", |a| shows(a, "id:title-space"));
    assert!(!off_ui(&mut app, vt::is_loaded(space)));
    assert_eq!(named(&app), name);
    assert!(bar(&app).contains(&crumbs), "{:?}", bar(&app));

    // And on one that is read.
    app.press(&format!("id:space-{space}")).unwrap();
    settle(&mut app, 1500);
    off_ui(&mut app, vt::show_view(agent));
    settle(&mut app, 300);
    assert!(off_ui(&mut app, vt::is_loaded(space)));
    assert!(bar(&app).contains(&crumbs), "{:?}", bar(&app));

    // A Compare: the name its tab has, alone.
    app.right_click(&format!("id:space-{space}")).unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Compare…").unwrap();
    until(&mut app, "the picker", |a| shows(a, "id:compare-card"));
    app.type_text("id:compare-left-keyword", "START checkout").unwrap();
    until(&mut app, "three Runs", |a| shows(a, "id:compare-left-run-3") && shows(a, "id:compare-right-run-3"));
    app.press("id:compare-open").unwrap();
    until(&mut app, "the Compare tab", |a| shows(a, "id:title-page"));
    assert_eq!(said(&app, "id:title-page"), "#2 \u{2194} #3");
    assert!(!shows(&app, "id:project") && !shows(&app, "id:title-space"), "{:?}", bar(&app));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_log_outside_the_project_the_app_started_in_is_not_named_after_it() {
    let _serial = crate::serial();
    let (root, api, _) = files("wrong_project");
    std::fs::create_dir_all(root.join("started/.logviewer")).unwrap();
    let _cwd = StartedIn::new(&root.join("started"));
    vt::enable();
    let mut app = start(Os::MacOs, Some(&api));
    until(&mut app, "the log", |a| shows(a, "id:title-space"));
    assert!(!shows(&app, "id:project"), "{:?}", bar(&app));
    let space = off_ui(&mut app, vt::shown_space()).expect("a log tab shows");

    // No tab: the Project the app was started in.
    off_ui(&mut app, vt::close_user_tab(space));
    until(&mut app, "no tab", |a| said(a, "id:project") == "started");

    // An Agent Tab on the Log Space, not read: it is not in that Project.
    let agent = off_ui(&mut app, vt::open_agent_tab(1, space)).expect("an Agent Tab");
    off_ui(&mut app, vt::show_view(agent));
    until(&mut app, "the Agent Tab", |a| shows(a, "id:title-space"));
    settle(&mut app, 300);
    assert!(!off_ui(&mut app, vt::is_loaded(space)));
    assert!(!shows(&app, "id:project"), "{:?}", bar(&app));
    let _ = std::fs::remove_dir_all(&root);
}
