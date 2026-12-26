//! A button that runs a Command says its Shortcut in its tooltip (headless,
//! `nsh-testing`), as the Keymap has it: the user's own key, not the default.

use nsh_core::element::Root;
use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Environment, Idiom, Os};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use std::time::Duration;

const LOG: &str = "2026-12-08 10:00:01.000 INFO api starting\n\
2026-12-08 10:00:03.000 ERROR api first failure\n\
2026-12-08 10:00:05.000 WARN cache miss\n";

fn texts(app: &Headless) -> Vec<String> {
    app.screen().texts().into_iter().map(str::to_string).collect()
}

fn settle(app: &mut Headless, ms: u64) {
    app.wait(Duration::from_millis(ms)).unwrap();
}

/// Rests the pointer on `id` and finds `said` among the texts, then leaves.
fn tooltip_says(app: &mut Headless, id: &str, said: &str) {
    app.hover(&format!("id:{id}")).unwrap();
    settle(app, 900);
    assert!(texts(app).iter().any(|t| t == said), "{id}: no {said:?} in {:?}", texts(app));
    app.hover("id:go-to-time").unwrap();
    settle(app, 900);
}

#[test]
fn the_buttons_say_the_shortcut_of_their_command() {
    let _serial = crate::serial();
    let root = std::env::temp_dir().join(format!("log_nsh_tooltip_keys_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("cfg")).unwrap();
    let path = root.join("api.log");
    std::fs::write(&path, LOG).unwrap();
    // The user's own key for Settings.
    std::fs::write(root.join("cfg/keymap.json"), r#"{"shortcuts":{"app.settings":["cmd-alt-j"],"focus_pane.toggle_search_highlight":["cmd-alt-y"]}}"#).unwrap();
    // SAFETY: set before the engine starts, under `serial()`.
    unsafe { std::env::set_var("LOG_NSH_CONFIG_DIR", root.join("cfg")) };
    log_nsh::set_open_path(Some(path));
    let mut config = EngineConfig::new(Root::of::<log_nsh::App>());
    config.environment = Environment { os: Os::MacOs, idiom: Idiom::Desktop, ..Environment::default() };
    config.viewport = Size { width: Points(1400.0), height: Points(900.0) };
    config.environment.window = config.viewport;
    let mut app = Headless::start(config).unwrap();
    settle(&mut app, 1500);

    // The status bar's and the docks' toggles.
    tooltip_says(&mut app, "dock-spaces", "Log Spaces  ⇧⌘E");
    tooltip_says(&mut app, "dock-devices", "Devices  ⇧⌘D");
    tooltip_says(&mut app, "dock-commands", "Commands  ⇧⌘X");
    tooltip_says(&mut app, "bottom-view", "Bottom View  ⌘J — Focus, Bookmarks, Terminal, Inspector");
    tooltip_says(&mut app, "hide-right-dock", "Hide the right dock  ⌥⌘B");
    tooltip_says(&mut app, "panel-filter", "Filter: Focus below only  ⌥⌘1");
    // The counts, the title bar, Search.
    tooltip_says(&mut app, "errors", "Errors  F8 — go to the next one");
    tooltip_says(&mut app, "settings", "Settings  ⌥⌘J");
    // A setting's switch outside Settings: its key, then what it does.
    app.press_key("mod+j").unwrap();
    settle(&mut app, 300);
    app.hover("id:fp-search-highlight").unwrap();
    settle(&mut app, 900);
    assert!(texts(&app).iter().any(|t| t.starts_with("Search Highlight  ⌥⌘Y — ") && t.ends_with("Applies to all Log Spaces.")), "{:?}", texts(&app));
    // The arrows show once there is something to step through.
    app.press_key("mod+f").unwrap();
    settle(&mut app, 300);
    app.type_text("id:search", "api").unwrap();
    settle(&mut app, 900);
    tooltip_says(&mut app, "search-next", "Next match  ⌘G");
    tooltip_says(&mut app, "regex", "Regex  ⌥⌘R");

    let _ = std::fs::remove_dir_all(&root);
}
