//! The New Command, New Set and Edit Set dialogs and a Set's menu (headless, `nsh-testing`;
//! commands-redesign 03 and 04): nothing is written before Create or Save, and ⌘Z takes a
//! change back in one step.

use log_core::device::{Device, Kind, Store};
use log_core::remote::server::{AuthMethod, Server, ServerStore};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

pub fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

pub fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

pub fn press(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap_or_else(|e| panic!("{id}: {e}\n{:?}", texts(app)));
    settle(app, 200);
}

pub fn type_in(app: &mut Headless, id: &str, text: &str) {
    app.clear(&format!("id:{id}")).unwrap();
    app.type_text(&format!("id:{id}"), text).unwrap();
    settle(app, 200);
}

pub fn value(app: &Headless, id: &str) -> String {
    app.screen().input_text(&format!("id:{id}")).unwrap().unwrap_or_default().to_string()
}

fn can_press(app: &Headless, id: &str) -> bool {
    app.screen().enabled(&format!("id:{id}")).unwrap()
}

pub fn key(app: &mut Headless, k: &str) {
    app.press_key(k).unwrap();
    settle(app, 200);
}

/// A Command of the Command Palette, by what is typed there and its id.
pub fn palette(app: &mut Headless, q: &str, id: &str) {
    key(app, "mod+k");
    type_in(app, "pal-input", q);
    press(app, &format!("pal-{id}"));
}

/// The item `item` of the menu a right click on `id` opens.
pub fn menu_of(app: &mut Headless, id: &str, item: &str) {
    app.right_click(&format!("id:{id}")).unwrap();
    settle(app, 100);
    app.choose_menu_item(item).unwrap_or_else(|e| panic!("{item}: {e}"));
    settle(app, 200);
}

pub fn read(f: &Path) -> String {
    std::fs::read_to_string(f).unwrap_or_default()
}

/// The app on a log of the Project `shop`, with the Commands dock: SSH Devices prod-2 (tag
/// prod) and stg-1, a Browser Device, /smoke in the Project, /deploy in My commands, and the
/// Set "ops" used here, which names a tag and a Device that is gone.
pub struct Setup {
    pub app: Headless,
    pub root: PathBuf,
    pub proj: PathBuf,
    pub cfg: PathBuf,
}

pub fn setup(tag: &str) -> Setup {
    setup_on(tag, Os::MacOs)
}

pub fn setup_on(tag: &str, os: Os) -> Setup {
    let root = std::env::temp_dir().join(format!("log_nsh_cmd_dialogs_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let proj = root.join("shop");
    let cfg = root.join("cfg");
    std::fs::create_dir_all(proj.join(".logviewer")).unwrap();
    std::fs::create_dir_all(cfg.join("command-sets")).unwrap();
    std::fs::write(proj.join(".logviewer/commands.toml"), "[[command]]\nname = \"smoke\"\nrun = \"true\"\n").unwrap();
    let log = proj.join("api.log");
    std::fs::write(&log, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    let mut servers = ServerStore::default();
    for (name, host) in [("prod-2", "10.20.4.12"), ("stg-1", "10.20.9.3")] {
        let agent = AuthMethod::Agent { socket: Default::default(), preferred_key: None };
        servers.save(Server::new(name, host, "deploy", agent)).unwrap();
    }
    servers.save_to(&cfg.join("servers.json")).unwrap();
    let mut browser = Device::new("chrome", Kind::Browser);
    browser.host = "localhost".into();
    Store::load().put("", &browser).unwrap();
    std::fs::write(cfg.join("commands.toml"), "[[command]]\nname = \"deploy\"\nrun = \"./deploy.sh\"\n").unwrap();
    std::fs::write(cfg.join("command-sets/ops.toml"), format!("projects = [\"{}\"]\ndevices = [\"#prod\", \"gone\"]\n\n[[command]]\nname = \"restart\"\nrun = \"true\"\n", proj.display())).unwrap();

    log_nsh::set_open_path(Some(log));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);
    press(&mut app, "dock-commands");
    Setup { app, root, proj, cfg }
}

#[test]
fn new_command_writes_nothing_until_create_and_undo_takes_it_back() {
    let _serial = crate::serial();
    let Setup { mut app, root, cfg, .. } = setup("new");
    let mine = cfg.join("commands.toml");
    let before = read(&mine);

    // The palette's "New Command…": Cancel and Esc write nothing.
    palette(&mut app, "new command", "commands-new");
    assert!(shows(&app, "id:cmds-new-dialog"), "{:?}", texts(&app));
    assert!(!can_press(&app, "cmds-new-create"), "no script yet");
    type_in(&mut app, "cmds-new-script", "systemctl restart {service}");
    assert_eq!(value(&app, "cmds-new-name"), "systemctl");
    assert!(texts(&app).iter().any(|t| t == "Asks for {service} when it runs."), "{:?}", texts(&app));
    press(&mut app, "cmds-new-cancel");
    assert!(!shows(&app, "id:cmds-new-dialog") && read(&mine) == before);
    press(&mut app, "cmds-new");
    type_in(&mut app, "cmds-new-script", "uptime");
    key(&mut app, "escape");
    assert!(!shows(&app, "id:cmds-new-dialog") && read(&mine) == before);

    // A taken name gets a number; one typed stays, and is refused while taken or unusable.
    press(&mut app, "cmds-new");
    type_in(&mut app, "cmds-new-script", "deploy now");
    assert_eq!(value(&app, "cmds-new-name"), "deploy-2");
    type_in(&mut app, "cmds-new-name", "smoke");
    assert!(shows(&app, "id:cmds-new-name-error") && !can_press(&app, "cmds-new-create"), "{:?}", texts(&app));
    type_in(&mut app, "cmds-new-name", "a b");
    assert!(shows(&app, "id:cmds-new-name-error") && !can_press(&app, "cmds-new-create"));
    type_in(&mut app, "cmds-new-name", "ship");
    type_in(&mut app, "cmds-new-script", "rsync -a . prod:");
    assert_eq!(value(&app, "cmds-new-name"), "ship", "a typed name no longer follows the script");
    key(&mut app, "mod+enter");
    assert!(!shows(&app, "id:cmds-new-dialog") && shows(&app, "id:close-tab-page-command-ship"), "{:?}", texts(&app));
    assert_eq!(read(&mine).matches("name = \"ship\"").count(), 1, "{}", read(&mine));
    // Its tab has the menu of its row, the window, and the closing ones.
    let labels = |app: &mut Headless, id: &str| {
        app.right_click(id).unwrap();
        settle(app, 100);
        let v: Vec<String> = app.menu().unwrap_or_default().into_iter().map(|e| e.label).filter(|l| !l.is_empty()).collect();
        app.press_key("escape").unwrap();
        settle(app, 100);
        v
    };
    let (row, tab) = (labels(&mut app, "id:cmds-row-ship"), labels(&mut app, "id:tab-page-command-ship"));
    assert!(row.len() > 3 && tab.starts_with(&row), "{row:?} {tab:?}");
    // Without the Shortcut after a name.
    let closing: Vec<&str> = tab[row.len()..].iter().filter_map(|l| l.split("  ").next()).collect();
    assert_eq!(closing, ["Open in New Window", "Close Tab", "Close Other Tabs", "Close All Tabs"], "{tab:?}");
    assert!(texts(&app).iter().any(|t| t.starts_with("Added /ship")), "{:?}", texts(&app));

    // Undo from the note removes it and closes its tab.
    press(&mut app, "undo");
    assert!(!read(&mine).contains("ship") && !shows(&app, "id:close-tab-page-command-ship"), "{}", read(&mine));

    // From a Set's menu it goes into that Set; ⌘Z takes it back.
    let ops = cfg.join("command-sets/ops.toml");
    let set_before = read(&ops);
    menu_of(&mut app, "cmds-set-ops", "New Command in this Set…");
    type_in(&mut app, "cmds-new-script", "df -h");
    press(&mut app, "cmds-new-create");
    assert!(read(&ops).contains("name = \"df\"") && shows(&app, "id:close-tab-page-command-df"), "{}", read(&ops));
    key(&mut app, "mod+z");
    assert_eq!(read(&ops), set_before);
    assert!(!shows(&app, "id:close-tab-page-command-df"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_set_and_edit_set_save_once_and_keep_what_is_not_offered() {
    let _serial = crate::serial();
    let Setup { mut app, root, proj, cfg } = setup("sets");
    let ops = cfg.join("command-sets/ops.toml");
    let before = read(&ops);

    // New Set: a taken name and "Only these" with nothing ticked cannot be created.
    palette(&mut app, "add set", "commands-add_set");
    type_in(&mut app, "cmds-set-name", "ops");
    assert!(shows(&app, "id:cmds-set-name-error") && !can_press(&app, "cmds-set-create"), "{:?}", texts(&app));
    type_in(&mut app, "cmds-set-name", "web");
    assert!(can_press(&app, "cmds-set-create"));
    press(&mut app, "cmds-runs-only");
    assert!(!can_press(&app, "cmds-set-create"));
    assert!(shows(&app, "id:cmds-set-dev-prod-2") && !shows(&app, "id:cmds-set-dev-chrome"), "a Browser runs no commands: {:?}", texts(&app));
    press(&mut app, "cmds-set-dev-stg-1");
    press(&mut app, "cmds-set-create");
    let web = read(&cfg.join("command-sets/web.toml"));
    assert!(web.contains("devices = [\"stg-1\"]") && web.contains(&proj.display().to_string()), "{web}");

    // From "Move to Set", the command moves into the new Set.
    menu_of(&mut app, "cmds-row-deploy", "Move to Set > New Set…");
    assert!(texts(&app).iter().any(|t| t == "/deploy moves into it."), "{:?}", texts(&app));
    type_in(&mut app, "cmds-set-name", "release");
    press(&mut app, "cmds-set-create");
    assert!(read(&cfg.join("command-sets/release.toml")).contains("name = \"deploy\""));
    assert!(!read(&cfg.join("commands.toml")).contains("name = \"deploy\""));

    // Edit Set: the tag and the Device that is gone are ticked rows; Cancel writes nothing.
    menu_of(&mut app, "cmds-set-ops", "Edit Set…");
    assert!(shows(&app, "id:cmds-set-dev-#prod") && shows(&app, "id:cmds-set-dev-gone"), "{:?}", texts(&app));
    press(&mut app, "cmds-set-dev-prod-2");
    press(&mut app, "cmds-set-cancel");
    assert_eq!(read(&ops), before);

    // Save writes Devices and Projects at once; one Undo takes both back.
    menu_of(&mut app, "cmds-set-ops", "Edit Set…");
    press(&mut app, "cmds-set-dev-prod-2");
    press(&mut app, &format!("cmds-set-project-{}", proj.display()));
    press(&mut app, "cmds-set-save");
    let now = read(&ops);
    assert!(now.contains("devices = [\"#prod\", \"gone\", \"prod-2\"]") && now.contains("projects = []"), "{now}");
    press(&mut app, "undo");
    assert_eq!(read(&ops), before);

    let _ = std::fs::remove_dir_all(&root);
}
