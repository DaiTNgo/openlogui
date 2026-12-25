//! The Commands tab's head and its ⋯ (headless, `nsh-testing`): each item
//! changes the command's file or the pins, the head says the Set and what
//! differs from usual, the last Connection Type stays ticked, Rename… is
//! refused or taken (the pin follows), Duplicate and Move to Set, and what a
//! built-in's ⋯ has.

use log_core::device::{self, FakeRemote};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::sync::Arc;
use std::time::Duration;

const MINE: &str = "[[command]]\nname = \"disk\"\nrun = \"df -h\"\n\n[[command]]\nname = \"two\"\nrun = \"echo two\"\n";

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

fn has(app: &Headless, t: &str) -> bool {
    app.screen().texts().into_iter().any(|x| x == t)
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn click(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap();
    settle(app, 200);
}

/// Opens ⋯: each item's name, whether it is ticked, whether it is off.
fn more(app: &mut Headless) -> Vec<(String, Option<bool>, bool)> {
    click(app, "cmd-more");
    app.menu().expect("⋯ is open").into_iter().filter(|e| !e.label.is_empty() && !e.label.starts_with('-')).map(|e| (e.label, e.checked, e.disabled)).collect()
}

/// Chooses `item` of ⋯.
fn choose(app: &mut Headless, item: &str) {
    more(app);
    app.choose_menu_item(item).unwrap();
    settle(app, 300);
}

#[test]
fn a_commands_options_are_in_its_more_menu() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_commands_tab_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let proj = root.join("shop");
    std::fs::create_dir_all(&proj).unwrap();
    let proj = proj.canonicalize().unwrap();
    let cfg = root.join("cfg");
    let sets = cfg.join("command-sets");
    std::fs::create_dir_all(&sets).unwrap();
    // SAFETY: the tests of this binary run one at a time (`serial`).
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    std::env::set_current_dir(&proj).unwrap();
    let mine = cfg.join("commands.toml");
    let ops = sets.join("ops.toml");
    std::fs::write(&mine, MINE).unwrap();
    std::fs::write(&ops, format!("projects = [\"{}\"]\n", proj.display())).unwrap();
    let read = |f: &std::path::Path| std::fs::read_to_string(f).unwrap_or_default();
    let pins = || read(&cfg.join("pinned-commands.txt"));
    device::set_remote(FakeRemote::new() as Arc<dyn device::Remote>);

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1200);
    click(&mut app, "dock-commands");
    click(&mut app, "cmds-row-disk");
    assert!(shows(&app, "page-command") && has(&app, "Script") && has(&app, "Description (optional)") && has(&app, "Run"), "{:?}", app.screen().texts());

    let items = more(&mut app);
    for item in ["Rename…", "Move to Set > My commands", "Move to Set > ops", "Move to Set > New Set…", "Shortcut…  none", "Pin to the Terminal", "Ask before running", "Connection Types > SSH", "Connection Types > ADB", "Duplicate", "Delete"] {
        assert!(items.iter().any(|(l, _, _)| l == item), "{item}: {items:?}");
    }
    let ticked = |items: &[(String, Option<bool>, bool)], l: &str| items.iter().any(|(x, c, _)| x == l && *c == Some(true));
    assert!(ticked(&items, "Move to Set > My commands") && !ticked(&items, "Move to Set > ops"), "{items:?}");
    assert!(ticked(&items, "Connection Types > SSH") && ticked(&items, "Connection Types > ADB"), "{items:?}");
    app.close_menu().unwrap();
    settle(&mut app, 100);

    // Ask before running: written, and said in the head.
    choose(&mut app, "Ask before running");
    assert!(read(&mine).contains("ask = true"), "{}", read(&mine));
    assert!(has(&app, "My commands · asks before running"), "{:?}", app.screen().texts());

    // Connection Types: unchecking one leaves the other, which stays; both write none.
    choose(&mut app, "Connection Types > SSH");
    assert!(read(&mine).contains("types = [\"adb\"]"), "{}", read(&mine));
    assert!(has(&app, "My commands · asks before running · ADB only"), "{:?}", app.screen().texts());
    let items = more(&mut app);
    assert!(items.iter().any(|(l, _, off)| l == "Connection Types > ADB" && *off), "{items:?}");
    app.close_menu().unwrap();
    settle(&mut app, 100);
    choose(&mut app, "Connection Types > SSH");
    assert!(!read(&mine).contains("types"), "{}", read(&mine));

    choose(&mut app, "Pin to the Terminal");
    assert_eq!(pins(), "disk\n");

    // Rename…: a taken name is said in the dialog; a free one is taken, and the pin follows.
    choose(&mut app, "Rename…");
    assert!(shows(&app, "cmd-rename"));
    let before = read(&mine);
    app.clear("id:cmd-rename-name").unwrap();
    app.type_text("id:cmd-rename-name", "two").unwrap();
    app.submit("id:cmd-rename-name").unwrap();
    settle(&mut app, 200);
    assert!(shows(&app, "cmd-rename-error") && has(&app, "/two is already a command"), "{:?}", app.screen().texts());
    assert_eq!(read(&mine), before);
    app.clear("id:cmd-rename-name").unwrap();
    app.type_text("id:cmd-rename-name", "space").unwrap();
    click(&mut app, "cmd-rename-save");
    assert!(!shows(&app, "cmd-rename") && read(&mine).contains("name = \"space\""), "{}", read(&mine));
    assert_eq!(pins(), "space\n");
    assert!(shows(&app, "tab-page-command-space") && has(&app, "/space"), "{:?}", app.screen().texts());

    // Duplicate: in the same Set, opened. Move to Set, then Delete.
    choose(&mut app, "Duplicate");
    assert!(read(&mine).contains("name = \"space-copy\"") && has(&app, "/space-copy"), "{}", read(&mine));
    choose(&mut app, "Move to Set > ops");
    assert!(read(&ops).contains("space-copy") && !read(&mine).contains("space-copy"), "{}", read(&ops));
    assert!(has(&app, "ops"));
    choose(&mut app, "Delete");
    assert!(!read(&ops).contains("space-copy"), "{}", read(&ops));

    // A built-in: Shortcut, Pin and Duplicate only.
    click(&mut app, "cmds-row-clear");
    let items = more(&mut app);
    let names: Vec<&str> = items.iter().map(|(l, _, _)| l.as_str()).collect();
    assert!(names.len() == 3 && names[0].starts_with("Shortcut…") && names[1..] == ["Pin to the Terminal", "Duplicate"], "{names:?}");
    app.close_menu().unwrap();
    settle(&mut app, 100);

    let _ = std::fs::remove_dir_all(&root);
}
