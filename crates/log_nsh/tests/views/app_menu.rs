//! The macOS menu bar (`shell/app_menu.rs`; ADR 0053; headless, `nsh-testing`): what it holds, its Shortcuts,
//! what is dimmed, and when it is made again.

use log_core::keymap::Command as K;
use nsh_core::desktop::{DesktopCommand, Key, MenuAction, MenuItem, MenuRole, Shortcut};
use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_core::{Command, EventKind, EventPayload, PayloadValue, ROOT_ID};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:03.000 ERROR api first failure\n\
2026-12-08 10:00:05.000 WARN cache miss\n\
2026-12-08 10:00:09.000 ERROR billing charge failed\n";

/// Every item that runs a Command: its menu, its label, the Keymap's Command and the Shortcut shown.
const ITEMS: &[(&str, &str, Option<K>, Option<&str>)] = &[
    ("openlogui", "Settings…", Some(K::OpenSettings), Some("mod+,")),
    ("openlogui", "Keymap", Some(K::OpenKeymap), None),
    ("File", "Open Files…", Some(K::NewLogSpace), Some("mod+o")),
    ("File", "Quick Connect…", Some(K::QuickConnect), Some("mod+shift+o")),
    ("File", "Follow Android logcat…", None, None),
    ("File", "Follow a browser…", None, None),
    ("File", "Rename Log Space…", None, None),
    ("File", "Add Files to Log Space…", None, None),
    ("File", "Read Files Again", None, None),
    ("File", "Close Tab", Some(K::CloseTab), Some("mod+w")),
    ("File", "Close Other Tabs", Some(K::CloseOtherTabs), Some("mod+alt+t")),
    ("File", "Close All Tabs", None, None),
    ("Edit > Find", "Find in Log", Some(K::ToggleSearch), Some("mod+f")),
    ("Edit > Find", "Find in Bottom View", Some(K::FocusFind), Some("mod+shift+f")),
    ("Edit > Find", "Next Match", Some(K::NextMatch), Some(if cfg!(target_os = "macos") { "mod+g" } else { "f3" })),
    ("Edit > Find", "Previous Match", Some(K::PrevMatch), Some(if cfg!(target_os = "macos") { "mod+shift+g" } else { "shift+f3" })),
    ("Edit > Find", "Use Regex", Some(K::ToggleRegex), Some("mod+alt+r")),
    ("View", "Command Palette…", Some(K::CommandPalette), Some("mod+shift+p")),
    ("View", "Left Sidebar", Some(K::ToggleSidebar), Some("mod+b")),
    ("View", "Right Sidebar", Some(K::ToggleContextSidebar), Some("mod+alt+b")),
    ("View", "Bottom View", Some(K::ToggleFocusPane), Some("mod+j")),
    ("View", "Terminal", Some(K::ToggleTerminal), Some("ctrl+`")),
    ("View", "Inspector", Some(K::ToggleInspector), Some("mod+i")),
    ("View > Appearance", "Follow System", None, None),
    ("View > Appearance", "Light", None, None),
    ("View > Appearance", "Dark", None, None),
    ("View > Appearance", "Select Theme…", None, None),
    ("View", "Larger Text", Some(K::ZoomIn), Some("mod+=")),
    ("View", "Smaller Text", Some(K::ZoomOut), Some("mod+-")),
    ("View", "Reset Text Size", Some(K::ResetZoom), Some("mod+0")),
    ("Go", "Go to Time…", Some(K::GoToTime), Some("ctrl+g")),
    ("Go", "Next Error", Some(K::GoNextError), Some("f8")),
    ("Go", "Previous Error", Some(K::GoPrevError), Some("shift+f8")),
    // Single letters stay out of the menu, and so do ⌥⌘↓ and ⌥⌘↑, which a text field uses.
    ("Go", "Next Warning", Some(K::GoNextWarning), None),
    ("Go", "Previous Warning", Some(K::GoPrevWarning), None),
    ("Go", "Next Bookmark", Some(K::GoNextBookmark), None),
    ("Go", "Previous Bookmark", Some(K::GoPrevBookmark), None),
    ("Go", "Next Marker", Some(K::GoNextMarker), None),
    ("Go", "Previous Marker", Some(K::GoPrevMarker), None),
    ("Go", "Next Break", Some(K::GoNextBreak), None),
    ("Go", "Previous Break", Some(K::GoPrevBreak), None),
    ("Go", "Next Tab", Some(K::NextTab), Some("ctrl+tab")),
    ("Go", "Previous Tab", Some(K::PrevTab), Some("ctrl+shift+tab")),
    ("Log", "Scope", Some(K::ShowScope), Some("mod+alt+4")),
    ("Log", "Filter", Some(K::ShowFilter), Some("mod+alt+1")),
    ("Log", "Columns", Some(K::ShowColumns), Some("mod+alt+2")),
    ("Log", "Highlights", Some(K::ShowHighlights), Some("mod+alt+3")),
    ("Log", "Add Bookmark", Some(K::AddBookmark), None),
    ("Log", "Add Marker", Some(K::AddMarker), None),
    ("Log", "Highlight Color…", Some(K::ColorSelection), Some("mod+shift+h")),
    ("Log", "Pause Filter", None, None),
    ("Log", "Clear Filter", None, None),
    ("Log", "Follow newest lines", Some(K::ToggleFollow), Some("mod+alt+f")),
    ("Log", "Pause Live Log", Some(K::TogglePause), Some("f5")),
    ("Log", "Clear Live Log", None, None),
    ("Help", "Save Diagnostics…", None, None),
];

/// The Keymap's Commands no menu has, each with why.
const NOT_IN_A_MENU: &[(K, &str)] = &[
    (K::ShowLogSpaces, "a tab of the left dock: the menu has the dock"),
    (K::ShowDevices, "a tab of the left dock"),
    (K::ShowCommands, "a tab of the left dock"),
    (K::ToggleInspectorPretty, "a switch inside the Inspector"),
    (K::ShowBookmarks, "a tab of the Bottom View: the menu has the Bottom View"),
    (K::NewFocusTab, "on the Bottom View's own row"),
    (K::CopyFocusLines, "on the Bottom View's own row"),
    (K::SaveFocusLines, "on the Bottom View's own row"),
    (K::ShowSearchHistory, "opens from the Search field"),
    (K::ShowFindHistory, "opens from the Find field"),
    (K::ToggleFindFilter, "a switch beside the Find field"),
    (K::ToggleSearchHighlight, "a switch of the Bottom View"),
    (K::HighlightEverywhere, "acts on the text under the pointer or selected"),
    (K::AddToLastBookmark, "the short way of Add Bookmark"),
];

fn stroke(s: &str) -> Shortcut {
    Shortcut::parse(s, cfg!(target_os = "macos")).unwrap()
}

/// Every menu bar the app set so far, oldest first.
fn bars(app: &Headless) -> Vec<Vec<MenuItem>> {
    let of = |c: &Command| match c {
        Command::Desktop(d) => match &**d {
            DesktopCommand::SetMenu(Some(items)) => Some(items.to_vec()),
            _ => None,
        },
        _ => None,
    };
    app.screen().commands().iter().filter_map(|(_, c)| of(c)).collect()
}

/// The actions of the menu bar set last, each with its menu ("View > Appearance").
fn actions(app: &Headless) -> Vec<(String, MenuAction)> {
    fn walk(menu: &str, items: &[MenuItem], out: &mut Vec<(String, MenuAction)>) {
        for i in items {
            match i {
                MenuItem::Action(a) => out.push((menu.to_string(), a.clone())),
                MenuItem::Submenu { label, items, .. } => {
                    let name = if menu.is_empty() { label.clone() } else { format!("{menu} > {label}") };
                    walk(&name, items, out);
                }
                MenuItem::Separator => {}
            }
        }
    }
    let mut out = Vec::new();
    walk("", &bars(app).pop().expect("the app set a menu bar"), &mut out);
    out
}

/// The actions that run a Command (the others are macOS's own).
fn commands(app: &Headless) -> Vec<(String, MenuAction)> {
    actions(app).into_iter().filter(|(_, a)| a.role.is_none()).collect()
}

fn item(app: &Headless, label: &str) -> MenuAction {
    commands(app).into_iter().find(|(_, a)| a.label == label).unwrap_or_else(|| panic!("no menu item {label:?}")).1
}

/// Chooses the item as a click on it does.
fn choose(app: &mut Headless, label: &str) {
    let id = item(app, label).id;
    app.engine().control().dispatch_event(ROOT_ID, EventKind::Menu, EventPayload::Map(vec![("id", PayloadValue::Number(f64::from(id)))]));
    app.wait(Duration::from_millis(300)).unwrap();
}

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn shows(app: &Headless, id: &str) -> bool {
    app.screen().count(&format!("id:{id}")).unwrap_or(0) > 0
}

fn press(app: &mut Headless, key: &str) {
    app.press_key(key).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
}

/// Waits until `done`, a few seconds at most.
fn until(app: &mut Headless, what: &str, done: impl Fn(&Headless) -> bool) {
    for _ in 0..100 {
        if done(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("{what}: {:?}", texts(app));
}

/// An empty folder with `api.log` in it, and the config folder of the test (`cfg`) set.
fn folder(tag: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("log_nsh_app_menu_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let path = root.join("api.log");
    std::fs::write(&path, LOG).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    (root, path)
}

fn start(os: Os, open: Option<&Path>) -> Headless {
    log_nsh::set_open_path(open.map(Path::to_path_buf));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1300.0), height: Points(860.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    until(&mut app, "the file reads", |a| texts(a).iter().any(|t| t.contains("charge failed")));
    app.wait(Duration::from_millis(300)).unwrap();
    app
}

#[test]
fn the_menu_bar_holds_the_commands_with_their_shortcuts() {
    let _serial = crate::serial();
    let (root, log) = folder("items");
    let app = start(Os::MacOs, Some(&log));

    // Every item asked for is there: one whose Command the palette has not is left out.
    let got: Vec<(String, String, Option<Shortcut>)> = commands(&app).into_iter().map(|(menu, a)| (menu, a.label, a.shortcut)).collect();
    let want: Vec<(String, String, Option<Shortcut>)> = ITEMS.iter().map(|(menu, label, _, key)| (menu.to_string(), label.to_string(), key.map(stroke))).collect();
    assert_eq!(got, want);

    // Every Command with a Keymap Shortcut is in a menu, or says why not.
    for k in K::ALL {
        let menu = ITEMS.iter().any(|(_, _, c, _)| *c == Some(k));
        let not = NOT_IN_A_MENU.iter().any(|(c, _)| *c == k);
        assert!(menu != not, "{k:?}: in a menu {menu}, an exception {not}");
    }

    // Only ⌘, ⌃ or a function key: a letter alone would run while the user types it.
    for (menu, a) in actions(&app) {
        if let Some(s) = a.shortcut {
            assert!(s.meta || s.ctrl || matches!(s.key, Key::F(_)), "{menu} > {}: {s:?}", a.label);
        }
    }

    // ⌘W is Close Tab, so the window's Close has another.
    let close = actions(&app).into_iter().find(|(_, a)| a.role == Some(MenuRole::Close)).expect("Close Window").1;
    assert_eq!((close.label.as_str(), close.shortcut), ("Close Window", Some(stroke("mod+shift+w"))));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn one_press_runs_a_command_once_and_so_does_its_menu_item() {
    let _serial = crate::serial();
    let (root, log) = folder("once");
    let mut app = start(Os::MacOs, Some(&log));

    let start = shows(&app, "space-1");
    assert_eq!(item(&app, "Left Sidebar").checked, Some(start));
    press(&mut app, "mod+b");
    assert_eq!(shows(&app, "space-1"), !start, "⌘B: {:?}", texts(&app));
    assert_eq!(item(&app, "Left Sidebar").checked, Some(!start), "the check follows");
    choose(&mut app, "Left Sidebar");
    assert_eq!(shows(&app, "space-1"), start, "the menu item: {:?}", texts(&app));

    // The Appearance in use is checked, and only that one.
    let picked = |a: &Headless| ["Follow System", "Light", "Dark"].map(|l| item(a, l).checked);
    assert_eq!(picked(&app), [Some(true), Some(false), Some(false)]);
    choose(&mut app, "Dark");
    until(&mut app, "Dark is picked", |a| picked(a) == [Some(false), Some(false), Some(true)]);

    // The Command Palette is refused by its own list; the menu opens it all the same.
    assert!(item(&app, "Command Palette…").enabled);
    choose(&mut app, "Command Palette…");
    assert!(shows(&app, "palette"), "{:?}", texts(&app));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn what_cannot_run_is_dimmed() {
    let _serial = crate::serial();
    let (root, log) = folder("dimmed");
    let mut app = start(Os::MacOs, Some(&log));

    assert!(item(&app, "Filter").enabled && item(&app, "Next Error").enabled);
    assert!(!item(&app, "Next Break").enabled, "only a Live Log Space has Breaks");

    // Settings covers the log.
    press(&mut app, "mod+,");
    assert!(shows(&app, "settings-search"));
    assert!(!item(&app, "Filter").enabled && !item(&app, "Next Error").enabled);
    assert!(item(&app, "Open Files…").enabled && item(&app, "Close Tab").enabled);

    // Back on the log.
    press(&mut app, "mod+1");
    assert!(!shows(&app, "settings-search"));
    assert!(item(&app, "Filter").enabled && item(&app, "Next Error").enabled);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_keymap_page_changes_the_menu_and_takes_its_keys_while_it_records() {
    let _serial = crate::serial();
    let (root, log) = folder("keymap");
    let mut app = start(Os::MacOs, Some(&log));

    press(&mut app, "mod+,");
    app.press("id:set-page-keys").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    app.press("id:key-log_space.new-more").unwrap();
    app.wait(Duration::from_millis(200)).unwrap();
    // The page writes keys as the computer the test runs on does.
    app.choose_menu_item(if cfg!(target_os = "macos") { "Remove ⌘O" } else { "Remove Ctrl+O" }).unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    assert_eq!(item(&app, "Open Files…").shortcut, Some(stroke("mod+p")), "its next Shortcut");

    // A row pressed hears the next key: no item may take it.
    app.type_text("id:keys-search", "keymap").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    app.press("id:key-app.keymap").unwrap();
    app.wait(Duration::from_millis(300)).unwrap();
    let with_keys: Vec<String> = commands(&app).into_iter().filter(|(_, a)| a.shortcut.is_some()).map(|(_, a)| a.label).collect();
    assert_eq!(with_keys, Vec::<String>::new());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn new_lines_do_not_make_the_menu_again() {
    let _serial = crate::serial();
    let (root, log) = folder("live");
    let saved = serde_json::json!({
        "version": 1,
        "spaces": [{ "id": 1, "name": "app", "kind": "Live", "sources": [{ "Local": log }] }],
        "tabs": [{ "space": 1, "part": null }],
        "active": 0
    });
    std::fs::write(root.join("cfg/spaces.json"), saved.to_string()).unwrap();
    let mut app = start(Os::MacOs, None);
    assert!(item(&app, "Next Break").enabled, "a Live Log Space");

    let before = bars(&app).len();
    let mut f = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    for i in 0..5 {
        writeln!(f, "2026-12-08 10:01:0{i}.000 INFO api grown {i}").unwrap();
        until(&mut app, "the new line shows", |a| texts(a).iter().any(|t| t.contains(&format!("grown {i}"))));
    }
    assert_eq!(bars(&app).len(), before, "the menu bar was set again");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_macos_gets_the_menu_bar() {
    let _serial = crate::serial();
    let (root, log) = folder("windows");
    let app = start(Os::Windows, Some(&log));
    assert!(bars(&app).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
