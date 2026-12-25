//! Where a Terminal Command runs, and whether it asks, stay with the user (headless, `nsh-testing`;
//! mcp-parity 18): no Command changes "Ask before running", the Connection Types or an existing Set's
//! Devices, and a command that asks still asks once an agent copied, renamed or moved it.

use crate::agent_commands::{off_ui, run};
use crate::command_dialogs::{Setup, read, settle, setup};
use log_nsh::mcp::view_testing as vt;
use serde_json::json;

/// Every `commands.` Command and its arguments (`true`: required). A new one, or a new argument, is added
/// here on purpose: none may set "Ask before running", Connection Types or an existing Set's Devices.
/// `devices` of `commands.add_set` is for the new, empty Set it makes.
const COMMANDS: &[(&str, &[(&str, bool)])] = &[
    ("commands.add_set", &[("name", true), ("devices", false)]),
    ("commands.copy", &[("name", true)]),
    ("commands.delete", &[("name", true)]),
    ("commands.delete_set", &[("set", true), ("confirm", true)]),
    ("commands.export_set", &[("set", true)]),
    ("commands.import", &[("paths", true)]),
    ("commands.manage", &[]),
    ("commands.move", &[("name", true), ("to_set", true)]),
    ("commands.new", &[]),
    ("commands.pin", &[("name", true), ("pinned", false)]),
    ("commands.remove_here", &[("set", true)]),
    ("commands.rename", &[("name", true), ("to", true)]),
    ("commands.use_here", &[("set", true)]),
];

#[test]
fn no_command_changes_where_a_terminal_command_runs_or_whether_it_asks() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, cfg, .. } = setup("agent_limits");
    let reg = off_ui(&mut app, vt::registry());

    let mut now: Vec<(&str, &[(&str, bool)])> = reg.iter().filter(|c| c.id.starts_with("commands.")).map(|c| (c.id.as_str(), c.args.as_slice())).collect();
    now.sort();
    assert_eq!(now, COMMANDS);
    // Nor one of another area.
    for c in &reg {
        for (arg, _) in &c.args {
            assert!(!matches!(*arg, "ask" | "types" | "connection_types"), "{} takes `{arg}`", c.id);
            assert!(*arg != "devices" || c.id == "commands.add_set", "{} takes `devices`", c.id);
        }
    }

    // `commands.add_set` makes a Set; it does not change the Devices of one that is there.
    let ops = cfg.join("command-sets/ops.toml");
    let before = read(&ops);
    let err = run(&mut app, None, "commands.add_set", json!({ "name": "ops", "devices": ["stg-1"] })).unwrap_err();
    assert!(err.contains("already"), "{err}");
    assert_eq!(read(&ops), before);

    let _ = std::fs::remove_dir_all(&root);
}

/// How many commands of the Set file `text` ask, and how many run on SSH Devices only.
fn limited(text: &str) -> (usize, usize) {
    (text.matches("ask = true").count(), text.matches("types = [\"ssh\"]").count())
}

#[test]
fn a_command_that_asks_still_asks_once_an_agent_copied_renamed_or_moved_it() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, cfg, .. } = setup("agent_keeps_ask");
    let (mine, ops) = (cfg.join("commands.toml"), cfg.join("command-sets/ops.toml"));
    std::fs::write(&mine, "[[command]]\nname = \"deploy\"\nrun = \"./deploy.sh\"\ntypes = [\"ssh\"]\nask = true\n").unwrap();
    // The files are looked at again every 2 s.
    settle(&mut app, 2500);

    let out = run(&mut app, None, "commands.copy", json!({ "name": "deploy" })).unwrap();
    assert_eq!(out["copy"], "deploy-copy", "{out}");
    assert_eq!(limited(&read(&mine)), (2, 2), "{}", read(&mine));

    run(&mut app, None, "commands.rename", json!({ "name": "deploy", "to": "ship" })).unwrap();
    assert_eq!(limited(&read(&mine)), (2, 2), "{}", read(&mine));

    run(&mut app, None, "commands.move", json!({ "name": "ship", "to_set": "ops" })).unwrap();
    assert_eq!(limited(&read(&mine)), (1, 1), "{}", read(&mine));
    assert!(read(&ops).contains("name = \"ship\"") && read(&ops).contains("devices = [\"#prod\", \"gone\"]"), "{}", read(&ops));
    assert_eq!(limited(&read(&ops)), (1, 1), "{}", read(&ops));

    let _ = std::fs::remove_dir_all(&root);
}
