//! The Commands dock's frame and tree (headless, `nsh-testing`): the head and the filter stand where the Devices
//! dock's stand, the ▾ menu, the Sets in their order, folding (kept, and set aside while the filter has text), the
//! selected row, the end of a row under the pointer, and an import said in the app's note with Undo.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

const MINE: &str = "[[command]]\nname = \"disk\"\nrun = \"echo disk\"\n\n[[command]]\nname = \"logs\"\nabout = \"Service log\"\nkey = \"f7\"\nrun = \"echo logs\"\n";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn has(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn shows(app: &Headless, sel: &str) -> bool {
    app.screen().count(sel).unwrap_or(0) > 0
}

fn settle(app: &mut Headless) {
    app.wait(Duration::from_millis(200)).unwrap();
}

fn click(app: &mut Headless, id: &str) {
    app.press(&format!("id:{id}")).unwrap();
    settle(app);
}

/// Waits up to 3 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&Headless) -> bool) {
    for _ in 0..15 {
        if f(app) {
            return;
        }
        settle(app);
    }
    panic!("never: {what}\n{:?}", texts(app));
}

/// Where `id` stands: x, y, width, height.
fn bounds(app: &Headless, id: &str) -> (f32, f32, f32, f32) {
    let b = app.screen().layout(&format!("id:{id}")).unwrap().unwrap_or_else(|| panic!("{id} is not shown: {:?}", texts(app))).bounds;
    (b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0)
}

fn expanded(app: &Headless, id: &str) -> Option<bool> {
    app.screen().accessibility_state(&format!("id:{id}")).unwrap().expanded
}

fn selected(app: &Headless, id: &str) -> bool {
    app.screen().accessibility_state(&format!("id:{id}")).unwrap().selected
}

#[test]
fn the_dock_is_a_tree_under_the_head_of_the_other_docks() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_commands_dock_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let proj = root.join("shop");
    std::fs::create_dir_all(proj.join(".logviewer")).unwrap();
    std::fs::write(proj.join(".logviewer/commands.toml"), "[[command]]\nname = \"pcmd\"\nrun = \"echo project\"\n").unwrap();
    let proj = proj.canonicalize().unwrap();
    let cfg = root.join("cfg");
    let sets = cfg.join("command-sets");
    std::fs::create_dir_all(&sets).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", &cfg) };
    std::env::set_current_dir(&proj).unwrap();
    std::fs::write(cfg.join("commands.toml"), MINE).unwrap();
    let p = proj.display();
    std::fs::write(sets.join("empty.toml"), format!("projects = [\"{p}\"]\n")).unwrap();
    std::fs::write(sets.join("ops.toml"), format!("projects = [\"{p}\"]\n\n[[command]]\nname = \"uptime\"\nrun = \"uptime\"\n")).unwrap();

    log_nsh::set_open_path(None);
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    app.wait(Duration::from_millis(1200)).unwrap();

    // ---- The head and the filter stand where the Devices dock's stand.
    click(&mut app, "dock-devices");
    let (head, filter) = (bounds(&app, "left-head"), bounds(&app, "dock-filter"));
    click(&mut app, "dock-commands");
    until(&mut app, "the Commands dock", |a| shows(a, "id:cmds-row-logs"));
    assert_eq!(bounds(&app, "left-head"), head);
    assert_eq!(bounds(&app, "dock-filter"), filter);
    assert!(shows(&app, "id:cmds-new") && has(&app, "New Command…") && shows(&app, "id:cmds-filter"), "{:?}", texts(&app));
    for gone in ["cmds-count", "cmds-add-set", "cmds-target", "cmds-import", "cmds-banner"] {
        assert!(!shows(&app, &format!("id:{gone}")), "{gone}");
    }

    // ---- ▾: the three ways.
    click(&mut app, "cmds-add-more");
    let menu: Vec<String> = app.menu().unwrap_or_default().into_iter().map(|e| e.label).collect();
    for item in ["New Set…", "Import Set from file…"] {
        assert!(menu.iter().any(|l| l == item), "{item}: {menu:?}");
    }
    app.close_menu().unwrap();
    settle(&mut app);

    // ---- The order: the Project's Set, the named Sets, My commands, Built in.
    let ys: Vec<f32> = ["shop", "empty", "ops", "Mine", "built"].iter().map(|s| bounds(&app, &format!("cmds-set-{s}")).1).collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
    assert!(has(&app, ".logviewer/commands.toml") && has(&app, "Built in") && !has(&app, "every Project"), "{:?}", texts(&app));
    // An empty Set does not fold and has no line about it.
    assert_eq!(expanded(&app, "cmds-set-empty"), None);
    assert!(!texts(&app).iter().any(|t| t.starts_with("Empty.")), "{:?}", texts(&app));

    // ---- A press folds; + in a Set does not.
    assert_eq!(expanded(&app, "cmds-set-Mine"), Some(true));
    click(&mut app, "cmds-plus-Mine");
    app.press_key("escape").unwrap();
    settle(&mut app);
    assert_eq!(expanded(&app, "cmds-set-Mine"), Some(true));
    click(&mut app, "cmds-set-Mine");
    assert_eq!(expanded(&app, "cmds-set-Mine"), Some(false));
    assert!(!shows(&app, "id:cmds-row-logs"));
    // Kept while another dock shows (⇧⌘D and ⇧⌘X go between them).
    app.press_key("mod+shift+d").unwrap();
    until(&mut app, "⇧⌘D shows Devices", |a| !shows(a, "id:cmds-set-Mine"));
    app.press_key("mod+shift+x").unwrap();
    until(&mut app, "⇧⌘X shows Commands", |a| shows(a, "id:cmds-set-Mine"));
    assert!(!shows(&app, "id:cmds-row-logs"));

    // ---- A filter unfolds what matches and leaves the other Sets out; cleared, the folding is back.
    app.type_text("id:cmds-filter", "service").unwrap();
    settle(&mut app);
    assert!(shows(&app, "id:cmds-row-logs") && !shows(&app, "id:cmds-row-disk") && !shows(&app, "id:cmds-set-shop") && !shows(&app, "id:cmds-set-built"), "{:?}", texts(&app));
    app.clear("id:cmds-filter").unwrap();
    app.type_text("id:cmds-filter", "zzz").unwrap();
    settle(&mut app);
    assert!(has(&app, "No command matches “zzz”"), "{:?}", texts(&app));
    app.clear("id:cmds-filter").unwrap();
    settle(&mut app);
    assert!(shows(&app, "id:cmds-set-shop") && !shows(&app, "id:cmds-row-logs"));
    click(&mut app, "cmds-set-Mine");

    // ---- Nothing moves under the pointer.
    let (row, run) = (bounds(&app, "cmds-row-logs"), bounds(&app, "cmds-run-logs"));
    app.hover("id:cmds-row-logs").unwrap();
    settle(&mut app);
    assert_eq!((bounds(&app, "cmds-row-logs"), bounds(&app, "cmds-run-logs")), (row, run));
    // Its key gives way to the buttons there, so the tooltip has it.
    until(&mut app, "the key in the tooltip", |a| has(a, "Service log  F7\nClick: edit · Double-click: run"));
    let set = bounds(&app, "cmds-set-ops");
    app.hover("id:cmds-set-ops").unwrap();
    settle(&mut app);
    assert_eq!(bounds(&app, "cmds-set-ops"), set);

    // ---- The row whose tab shows is the selected one.
    assert!(!selected(&app, "cmds-row-logs"));
    click(&mut app, "cmds-row-logs");
    assert!(shows(&app, "id:page-command") && selected(&app, "cmds-row-logs") && !selected(&app, "cmds-row-disk"));

    // ---- A dropped file becomes a Set; the note says it, with what is hidden, and takes it back.
    let dropped = root.join("team.toml");
    std::fs::write(&dropped, "[[command]]\nname = \"pcmd\"\nrun = \"echo other\"\n").unwrap();
    app.drop_files("id:cmds-list", vec![format!("file://{}", dropped.display())]).unwrap();
    until(&mut app, "imported", |a| shows(a, "id:cmds-set-team"));
    assert!(texts(&app).iter().any(|t| t.contains("/pcmd is hidden by the Project's")), "{:?}", texts(&app));
    click(&mut app, "undo");
    until(&mut app, "taken back", |a| !shows(a, "id:cmds-set-team"));
    assert!(!sets.join("team.toml").exists());

    let _ = std::fs::remove_dir_all(&root);
}
