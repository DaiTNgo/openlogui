//! What the menus do and an agent could not (mcp-parity 20 and 21): replace, remove and reset a
//! Shortcut; take a file out of a Live Log Space.

use crate::agent_commands::{off_ui, run};
use crate::command_dialogs::{Setup, setup};
use log_nsh::mcp::view_testing as vt;
use nsh_testing::Headless;
use serde_json::{Value, json};
use std::time::Duration;

const NEXT: &str = "navigate.next_error";

fn keys(app: &mut Headless, id: &'static str) -> Vec<String> {
    off_ui(app, vt::shortcuts(id))
}

fn message(out: &Value) -> &str {
    out["message"].as_str().unwrap_or_default()
}

#[test]
fn an_agent_replaces_removes_and_resets_a_shortcut() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, .. } = setup("agent_shortcuts");
    let a = &mut app;
    let default = keys(a, NEXT);
    assert_eq!(default, ["f8", "e"]);

    run(a, None, "settings.set_shortcut", json!({ "command": NEXT, "shortcut": "cmd-alt-e" })).unwrap();
    assert_eq!(keys(a, NEXT), ["f8", "e", "mod+alt+e"], "added to those it has");
    let out = run(a, None, "settings.reset_shortcut", json!({ "command": NEXT, "shortcut": "e" })).unwrap();
    assert!(message(&out).contains("no longer runs"), "{out}");
    assert_eq!(keys(a, NEXT), ["f8", "mod+alt+e"], "only that one goes");
    let err = run(a, None, "settings.reset_shortcut", json!({ "command": NEXT, "shortcut": "e" })).unwrap_err();
    assert!(err.contains("does not run") && err.contains("f8"), "it says which it has: {err}");
    let err = run(a, None, "settings.reset_shortcut", json!({ "command": "nope.nothing" })).unwrap_err();
    assert!(err.contains("no Shortcut"), "{err}");

    run(a, None, "settings.set_shortcut", json!({ "command": NEXT, "shortcut": "cmd-alt-j", "replace": true })).unwrap();
    assert_eq!(keys(a, NEXT), ["mod+alt+j"], "in place of all it had");
    let out = run(a, None, "settings.reset_shortcut", json!({ "command": NEXT })).unwrap();
    assert!(message(&out).contains("back to its default"), "{out}");
    assert_eq!(keys(a, NEXT), default);

    // A default given to another command stays there, and the answer says so.
    run(a, None, "settings.set_shortcut", json!({ "command": "navigate.prev_error", "shortcut": "f8" })).unwrap();
    let out = run(a, None, "settings.reset_shortcut", json!({ "command": NEXT })).unwrap();
    assert!(message(&out).contains("stays with"), "{out}");
    assert_eq!(keys(a, NEXT), ["e"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_takes_a_file_out_of_a_live_log_space() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, cfg, .. } = setup("agent_live_file");
    let a = &mut app;
    let paths: Vec<String> = ["left.log", "stays.log"]
        .iter()
        .map(|n| {
            let p = root.join(n);
            std::fs::write(&p, "2026-12-08 10:00:01.000 INFO api starting\n").unwrap();
            p.display().to_string()
        })
        .collect();
    let before: Vec<u64> = off_ui(a, vt::spaces()).into_iter().map(|s| s.id).collect();
    run(a, None, "workspace.open", json!({ "paths": paths, "kind": "live", "name": "two" })).unwrap();
    let mut id = None;
    for _ in 0..80 {
        id = off_ui(a, vt::spaces()).into_iter().find(|s| !before.contains(&s.id) && s.live && s.loaded && s.files.len() == 2).map(|s| s.id);
        if id.is_some() {
            break;
        }
        a.wait(Duration::from_millis(50)).unwrap();
    }
    let id = id.expect("the Live Log Space follows both files");

    let err = run(a, None, "log_space.remove_file", json!({ "space": id, "file": 2 })).unwrap_err();
    assert!(err.contains("has 2 files"), "{err}");
    let out = run(a, None, "log_space.remove_file", json!({ "space": id, "file": 0 })).unwrap();
    assert_eq!(out["removed"], "left.log", "{out}");
    a.wait(Duration::from_millis(1500)).unwrap();

    let now = off_ui(a, vt::spaces()).into_iter().find(|s| s.id == id).expect("the Log Space stays");
    assert!(now.live, "still Live: {now:?}");
    assert_eq!(now.files, ["stays.log"]);
    let followed = run(a, None, "live.sources", Value::Null).unwrap();
    let names: Vec<&str> = followed["sources"].as_array().unwrap().iter().filter_map(|s| s["name"].as_str()).collect();
    assert_eq!(names, ["stays.log"], "no longer followed: {followed}");
    // Nor when the Log Space opens again.
    let kept = std::fs::read_to_string(cfg.join("spaces.json")).unwrap();
    assert!(kept.contains("stays.log") && !kept.contains("left.log"), "{kept}");

    let err = run(a, None, "log_space.remove_file", json!({ "space": id, "file": 0 })).unwrap_err();
    assert!(err.contains("one file"), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}
