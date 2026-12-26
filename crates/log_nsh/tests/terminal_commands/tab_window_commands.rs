//! Move Tab to New Window as a Command (`.scratch/tab-in-own-window/issues/04`): from the Command Palette, with a
//! Shortcut, and by an agent, which also reads which tabs are in windows and puts them back.

use super::agent_commands::{off_ui, run};
use super::command_dialogs::{Setup, key, palette, press, settle, setup, shows, texts};
use log_nsh::mcp::view_testing as vt;
use nsh_testing::Headless;
use serde_json::{Value, json};

const MOVE: &str = "workspace.tab_window";
const BACK: &str = "workspace.tab_back";
const ONLY: &str = "Only the tab of a Device, a Command or a Compare can move to a window of its own";
const INSIDE: &str = "This tab is in a window of its own already";

fn start(tag: &str) -> Setup {
    vt::enable();
    setup(tag)
}

fn windows(app: &mut Headless) -> Vec<String> {
    app.window_ids().unwrap()
}

fn focused(app: &mut Headless, id: &str) -> bool {
    app.window_state(id).unwrap().is_some_and(|s| s.focused)
}

fn says(app: &Headless, t: &str) -> bool {
    texts(app).iter().any(|x| x == t)
}

fn state(app: &mut Headless) -> Value {
    off_ui(app, vt::get_state(json!({}))).unwrap()
}

/// `in_window` of the Command's tab in get_state's `pages`; None: no such tab.
fn in_window(state: &Value, name: &str) -> Option<bool> {
    state["pages"].as_array().unwrap().iter().find(|p| p["kind"] == "command" && p["name"] == name).and_then(|p| p["in_window"].as_bool())
}

#[test]
fn the_palette_and_a_shortcut_move_the_tab_in_front() {
    let _serial = crate::serial();
    let Setup { mut app, root, .. } = start("tw_keys");

    // On a log the Command Palette stays open and says why not.
    palette(&mut app, "move tab to new", "workspace-tab_window");
    assert!(shows(&app, "id:pal-input") && says(&app, ONLY), "{:?}", texts(&app));
    key(&mut app, "escape");
    key(&mut app, "escape");
    assert_eq!(windows(&mut app), ["main"]);

    press(&mut app, "cmds-row-deploy");
    settle(&mut app, 700);
    palette(&mut app, "move tab to new", "workspace-tab_window");
    settle(&mut app, 400);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(focused(&mut app, "page-1") && !shows(&app, "id:tabbar >> id:tab-page-command-deploy"), "{:?}", texts(&app));

    // No Shortcut until one is given; then it does the same, and says why not on the status bar.
    assert!(off_ui(&mut app, vt::shortcuts(MOVE)).is_empty());
    run(&mut app, None, "settings.set_shortcut", json!({ "command": "tabs.to_window", "shortcut": "cmd-alt-n" })).unwrap();
    assert_eq!(off_ui(&mut app, vt::shortcuts(MOVE)), ["mod+alt+n"]);
    key(&mut app, "mod+alt+n");
    assert_eq!(windows(&mut app), ["main", "page-1"], "in the window of the tab it does nothing");
    app.press_window_close("page-1").unwrap();
    settle(&mut app, 300);
    assert_eq!(windows(&mut app), ["main"]);
    key(&mut app, "mod+alt+n");
    assert!(says(&app, ONLY) && windows(&mut app).len() == 1, "the log is in front: {:?}", texts(&app));
    press(&mut app, "tab-page-command-deploy");
    key(&mut app, "mod+alt+n");
    settle(&mut app, 400);
    assert_eq!(windows(&mut app), ["main", "page-1"]);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_moves_a_tab_and_sees_where_it_is() {
    let _serial = crate::serial();
    let Setup { mut app, root, .. } = start("tw_agent");
    press(&mut app, "cmds-row-deploy");
    settle(&mut app, 700);
    let before = state(&mut app);
    assert_eq!((in_window(&before, "deploy"), &before["shown"]["page"]["name"]), (Some(false), &json!("deploy")));

    // Named, and there; half a name and one that is not open are refused.
    let it = json!({ "kind": "command", "name": "deploy" });
    assert!(run(&mut app, None, MOVE, json!({ "kind": "command" })).unwrap_err().contains("together"));
    assert!(run(&mut app, None, MOVE, json!({ "kind": "command", "name": "nope" })).unwrap_err().contains("no command tab \"nope\""));
    assert!(run(&mut app, None, BACK, it.clone()).unwrap_err().contains("not in a window"));
    assert_eq!(run(&mut app, None, MOVE, it.clone()).unwrap()["in_window"], true);
    settle(&mut app, 400);
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert!(focused(&mut app, "main") && !focused(&mut app, "page-1"), "the user keeps the keyboard");
    let during = state(&mut app);
    assert_eq!((in_window(&during, "deploy"), &during["shown"]["kind"]), (Some(true), &json!("log")));
    assert_eq!(run(&mut app, None, MOVE, it.clone()).unwrap_err(), INSIDE);

    // close_tab closes what is in front in the main window, never what is in a window: the log, then nothing.
    off_ui(&mut app, vt::set_setting("mcpServer", "true"));
    off_ui(&mut app, vt::set_setting("mcpControl", "true"));
    let closed = off_ui(&mut app, vt::close_shown_tab()).unwrap();
    assert!(closed.get("page").is_none(), "{closed}");
    settle(&mut app, 300);
    assert!(off_ui(&mut app, vt::close_shown_tab()).unwrap_err().contains("No tab is shown"));
    assert_eq!(windows(&mut app), ["main", "page-1"]);
    assert_eq!(in_window(&state(&mut app), "deploy"), Some(true));

    assert_eq!(run(&mut app, None, BACK, it).unwrap()["in_window"], false);
    settle(&mut app, 400);
    assert_eq!(windows(&mut app), ["main"]);
    let after = state(&mut app);
    assert_eq!((in_window(&after, "deploy"), &after["shown"]["kind"]), (Some(false), &json!("none")));
    let _ = std::fs::remove_dir_all(&root);
}
