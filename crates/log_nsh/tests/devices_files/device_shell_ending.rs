//! Closing a Device's tab, Disconnect, Reconnect and New Shell ask first while a command runs in its Shell
//! (headless, over a `FakeRemote` that says what runs; the real check is in log_core's
//! `device_shell_sshd`; `.scratch/device-shell-stability/issues/15-*.md`).

use log_core::device::{self, Device, FakeRemote, Foreground, Kind, Remote, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TAB: &str = "id:tab-page-device-prod-2";
const CLOSE: &str = "id:close-tab-page-device-prod-2";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn says(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x.contains(t))
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Waits up to 5 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if f(app) {
            return;
        }
        settle(app, 50);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// The app with prod-2 (SSH) and pixel-7 (ADB), and the Shell of `name` at its prompt.
fn start(root: &Path, name: &str) -> (Headless, Arc<FakeRemote>) {
    // SAFETY: under `serial()`, before the engine starts.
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

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 600);
    app.press("id:dock-devices").unwrap();
    settle(&mut app, 200);
    let row = format!("id:dev-{name}");
    app.press(&row).unwrap();
    app.press(&row).unwrap();
    let prompt = format!("@{name}:~$");
    until(&mut app, "the Shell's prompt", |a| says(a, &prompt));
    settle(&mut app, 300);
    (app, fake)
}

fn busy(program: &str) -> Foreground {
    Foreground::Busy(Some(program.into()))
}

fn shells(fake: &FakeRemote) -> usize {
    // Each Shell says its size once as it opens; the window does not change here.
    fake.shell_sizes.lock().unwrap().len()
}

/// Where `id` is in the window: left, top, right, bottom.
fn frame(app: &Headless, id: &str) -> (f32, f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown")).bounds;
    (b.origin.x.0, b.origin.y.0, b.origin.x.0 + b.size.width.0, b.origin.y.0 + b.size.height.0)
}

/// New Shell in the Shell's right-click menu.
fn new_shell(app: &mut Headless) {
    app.right_click("id:dev-shell").unwrap();
    until(app, "the menu", |a| shows(a, "id:dev-shell-new"));
    app.press("id:dev-shell-new").unwrap();
}

/// The Shell still takes a command.
fn goes_on(app: &mut Headless, said: &str) {
    settle(app, 100);
    app.type_text("id:dev-shell", &format!("{said}\n")).unwrap();
    until(app, "the Shell goes on", |a| says(a, said));
}

#[test]
fn closing_the_tab_of_a_busy_shell_asks() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "prod-2");
    fake.run_in_shells(busy("make"), 0);

    // ---- Cancel, Esc and Enter (Cancel has the focus) keep the tab, the Shell and the command.
    for keep in ["press", "escape", "enter"] {
        app.press(CLOSE).unwrap();
        until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
        assert!(says(&app, "Close the tab of prod-2?") && says(&app, "make is running in its shell and will be cut."), "{:?}", texts(&app));
        let (card, x) = (frame(&app, "dev-ending"), frame(&app, "close-tab-page-device-prod-2"));
        assert!(card.1 >= x.3 && card.1 - x.3 < 16.0 && card.0 < x.2 && card.2 > x.0, "under the tab's ×: {card:?} {x:?}");
        settle(&mut app, 100);
        match keep {
            "press" => app.press("id:dev-ending-cancel").unwrap(),
            key => app.press_key(key).unwrap(),
        }
        until(&mut app, "kept", |a| !shows(a, "id:dev-ending"));
        assert!(shows(&app, TAB), "{keep}");
        assert!(fake.disconnected.lock().unwrap().is_empty(), "{keep}");
        goes_on(&mut app, &format!("still-{keep}"));
    }

    // ---- The other button closes.
    app.press(CLOSE).unwrap();
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    app.press("id:dev-ending-go").unwrap();
    until(&mut app, "closed", |a| !shows(a, TAB) && !shows(a, "id:dev-ending"));
    until(&mut app, "disconnected", |_| *fake.disconnected.lock().unwrap() == ["prod-2"]);
}

#[test]
fn disconnect_and_reconnect_in_the_states_menu_ask() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "prod-2");
    fake.run_in_shells(busy("make"), 0);
    let choose = |app: &mut Headless, item: &str| {
        app.press("id:dev-state").unwrap();
        until(app, "the menu of the state", |a| shows(a, item));
        app.press(item).unwrap();
        until(app, "asked", |a| shows(a, "id:dev-ending"));
        settle(app, 100);
    };

    for (item, question) in [("id:dev-m-disconnect", "Disconnect prod-2?"), ("id:dev-m-reconnect", "Reconnect prod-2?")] {
        choose(&mut app, item);
        assert!(says(&app, question), "{:?}", texts(&app));
        let (card, state) = (frame(&app, "dev-ending"), frame(&app, "dev-state"));
        assert!(card.3 <= state.1 && state.1 - card.3 < 16.0 && card.0 < state.2, "above the state: {card:?} {state:?}");
        app.press("id:dev-ending-cancel").unwrap();
        until(&mut app, "kept", |a| !shows(a, "id:dev-ending"));
        assert!(fake.disconnected.lock().unwrap().is_empty(), "{item}");
    }

    let before = shells(&fake);
    choose(&mut app, "id:dev-m-reconnect");
    app.press("id:dev-ending-go").unwrap();
    until(&mut app, "the old connection gone", |_| fake.disconnected.lock().unwrap().len() == 1);
    until(&mut app, "a new Shell", |_| shells(&fake) > before);
    assert!(shows(&app, TAB));
}

#[test]
fn an_idle_shell_never_asks() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "prod-2");
    let before = shells(&fake);
    new_shell(&mut app);
    until(&mut app, "a new Shell", |_| shells(&fake) > before);
    assert!(!shows(&app, "id:dev-ending"));
    settle(&mut app, 300);
    app.press(CLOSE).unwrap();
    until(&mut app, "closed", |a| !shows(a, TAB));
    assert!(!shows(&app, "id:dev-ending"));
}

#[test]
fn a_new_shell_over_a_busy_one_asks() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "prod-2");
    // Its name is not known.
    fake.run_in_shells(Foreground::Busy(None), 0);
    let before = shells(&fake);
    new_shell(&mut app);
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    assert!(says(&app, "Start a new shell on prod-2?") && says(&app, "A command is running in its shell and will be cut."), "{:?}", texts(&app));
    let (card, shell) = (frame(&app, "dev-ending"), frame(&app, "dev-shell"));
    let middle = ((shell.0 + shell.2) / 2.0, (shell.1 + shell.3) / 2.0);
    assert!((card.0 - middle.0).abs() < 24.0 && (card.1 - middle.1).abs() < 24.0, "at the pointer: {card:?} {middle:?}");
    app.press("id:dev-ending-cancel").unwrap();
    until(&mut app, "kept", |a| !shows(a, "id:dev-ending"));
    goes_on(&mut app, "still-here");
    assert_eq!(shells(&fake), before);

    new_shell(&mut app);
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    app.press("id:dev-ending-go").unwrap();
    until(&mut app, "a new Shell", |a| shells(&fake) > before && !shows(a, "id:dev-ending") && !says(a, "still-here"));

    // ---- The Shell ends while it is asked about: the question goes, and nothing starts by itself.
    settle(&mut app, 300);
    let before = shells(&fake);
    new_shell(&mut app);
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    fake.exit_shells(0);
    until(&mut app, "the question gone", |a| !shows(a, "id:dev-ending") && says(a, "The shell ended"));
    settle(&mut app, 300);
    assert_eq!(shells(&fake), before);
}

#[test]
fn a_device_that_does_not_answer_closes_within_a_second_and_asks_once() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "prod-2");
    fake.run_in_shells(busy("make"), 4000);
    let pressed = Instant::now();
    app.press(CLOSE).unwrap();
    settle(&mut app, 200);
    // The window goes on: a second close is heard and changes nothing.
    assert!(shows(&app, TAB));
    app.press(CLOSE).unwrap();
    until(&mut app, "closed", |a| !shows(a, TAB));
    assert!(pressed.elapsed() < Duration::from_millis(2500), "{:?}", pressed.elapsed());
    // The late answer asks nothing.
    settle(&mut app, 4500);
    assert!(!shows(&app, "id:dev-ending") && !shows(&app, TAB));

    // ---- A slow answer within the second: two closes, one question.
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "the Shell again", |a| says(a, "@prod-2:~$"));
    settle(&mut app, 300);
    fake.run_in_shells(busy("make"), 500);
    app.press(CLOSE).unwrap();
    app.press(CLOSE).unwrap();
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    settle(&mut app, 700);
    assert_eq!(app.screen().count("id:dev-ending").unwrap(), 1);
    app.press("id:dev-ending-cancel").unwrap();
    settle(&mut app, 700);
    assert!(!shows(&app, "id:dev-ending") && shows(&app, TAB), "{:?}", texts(&app));
}

#[test]
fn what_cannot_be_known_closes_at_once() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "pixel-7");
    fake.run_in_shells(busy("make"), 0);
    app.press("id:close-tab-page-device-pixel-7").unwrap();
    until(&mut app, "an ADB tab closed", |a| !shows(a, "id:tab-page-device-pixel-7"));
    assert!(!shows(&app, "id:dev-ending"));

    // ---- A lost connection: there is nothing left to cut.
    app.press("id:dev-prod-2").unwrap();
    app.press("id:dev-prod-2").unwrap();
    until(&mut app, "the Shell", |a| says(a, "@prod-2:~$"));
    fake.set_down(true);
    fake.drop_shells();
    until(&mut app, "lost", |a| shows(a, "id:dev-lost"));
    app.press(CLOSE).unwrap();
    until(&mut app, "closed", |a| !shows(a, TAB));
    assert!(!shows(&app, "id:dev-ending"));
}

/// Close All Tabs asks for the busy Shell, and goes on or not as answered; the tab's menu is its row's.
#[test]
fn closing_all_tabs_asks_for_a_busy_shell() {
    let _serial = crate::serial();
    let root = tempfile::tempdir().unwrap();
    let (mut app, fake) = start(root.path(), "prod-2");
    app.press("id:dev-pixel-7").unwrap();
    until(&mut app, "two tabs", |a| shows(a, "id:tab-page-device-pixel-7"));
    fake.run_in_shells(busy("make"), 0);

    app.right_click(TAB).unwrap();
    settle(&mut app, 100);
    let labels: Vec<String> = app.menu().unwrap_or_default().into_iter().map(|e| e.label).collect();
    for l in ["Duplicate", "Copy address", "Delete Device…", "Close Tab", "Close Other Tabs", "Close All Tabs"] {
        assert!(labels.iter().any(|x| x.split("  ").next() == Some(l)), "{l}: {labels:?}");
    }
    app.choose_menu_item("Close All Tabs").unwrap();
    until(&mut app, "asked", |a| shows(a, "id:dev-ending"));
    app.press("id:dev-ending-cancel").unwrap();
    until(&mut app, "the other one closed", |a| !shows(a, "id:tab-page-device-pixel-7"));
    settle(&mut app, 300);
    assert!(shows(&app, TAB) && !shows(&app, "id:dev-ending"), "Cancel keeps it: {:?}", texts(&app));

    // Delete Device… asks at the tab, also with the dock closed.
    app.right_click(TAB).unwrap();
    settle(&mut app, 100);
    app.choose_menu_item("Delete Device…").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "id:dev-ask-delete-prod-2"), "{:?}", texts(&app));
    app.press("id:dev-delete-cancel").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, TAB) && !shows(&app, "id:dev-ask-delete-prod-2"));
}
