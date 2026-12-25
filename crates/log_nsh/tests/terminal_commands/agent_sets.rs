//! What an agent does with a Terminal Command's name and with a Command Set (headless, `nsh-testing`;
//! mcp-parity 17): `commands.rename`, `remove_here`, `delete_set` and `export_set` do what the menus do,
//! with the same note and Undo, and give back why they were refused.

use crate::agent_commands::run;
use crate::command_dialogs::{Setup, menu_of, press, read, settle, setup, texts};
use log_nsh::mcp::view_testing as vt;
use nsh_testing::Headless;
use serde_json::{Value, json};

/// Runs Command `id` as an agent on the user's tab; the note it leaves is drawn.
fn agent(app: &mut Headless, id: &str, args: Value) -> Result<Value, String> {
    let out = run(app, None, id, args);
    settle(app, 200);
    out
}

/// Runs Command `id`, which must refuse and say `why`.
fn refused(app: &mut Headless, id: &str, args: Value, why: &str) {
    let err = agent(app, id, args.clone()).unwrap_err();
    assert!(err.contains(why), "{id} {args}: {err}");
}

fn says(app: &Headless, note: &str) -> bool {
    texts(app).iter().any(|t| t.starts_with(note))
}

#[test]
fn an_agent_renames_a_command_and_undo_gives_the_name_back() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, cfg, .. } = setup("agent_rename");
    let mine = cfg.join("commands.toml");
    let before = read(&mine);

    refused(&mut app, "commands.rename", json!({ "name": "help", "to": "aid" }), "built in");
    refused(&mut app, "commands.rename", json!({ "name": "deploy", "to": "smoke" }), "already a command");
    refused(&mut app, "commands.rename", json!({ "name": "deploy", "to": "help" }), "already a command");
    refused(&mut app, "commands.rename", json!({ "name": "deploy", "to": "a b" }), "letters");
    refused(&mut app, "commands.rename", json!({ "name": "nope", "to": "x" }), "no Terminal Command");
    refused(&mut app, "commands.rename", json!({ "name": "deploy" }), "missing `to`");
    assert_eq!(read(&mine), before);

    let out = agent(&mut app, "commands.rename", json!({ "name": "/deploy", "to": "/ship" })).unwrap();
    assert_eq!(out, json!({ "name": "ship", "was": "deploy" }));
    assert!(read(&mine).contains("name = \"ship\"") && read(&mine).contains("./deploy.sh"), "{}", read(&mine));
    assert!(says(&app, "test: Renamed /deploy to /ship"), "{:?}", texts(&app));
    press(&mut app, "undo");
    assert!(read(&mine).contains("name = \"deploy\"") && !read(&mine).contains("ship"), "{}", read(&mine));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_takes_a_set_out_of_this_project_and_undo_brings_it_back() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, proj, cfg } = setup("agent_remove_here");
    let ops = cfg.join("command-sets/ops.toml");
    let before = read(&ops);
    let here = proj.display().to_string();

    refused(&mut app, "commands.remove_here", json!({ "set": "Project" }), "always used here");
    refused(&mut app, "commands.remove_here", json!({ "set": "My commands" }), "always used here");
    refused(&mut app, "commands.remove_here", json!({ "set": "nope" }), "no Command Set");

    let out = agent(&mut app, "commands.remove_here", json!({ "set": "ops" })).unwrap();
    assert_eq!(out, json!({ "set": "ops", "here": false }));
    assert!(!read(&ops).contains(&here) && read(&ops).contains("name = \"restart\""), "{}", read(&ops));
    assert!(says(&app, "test: ops is no longer in shop"), "{:?}", texts(&app));
    refused(&mut app, "commands.remove_here", json!({ "set": "ops" }), "is not used in shop");
    press(&mut app, "undo");
    assert_eq!(read(&ops), before);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_deletes_a_set_only_with_confirm_and_undo_brings_it_back() {
    let _serial = crate::serial();
    vt::enable();
    let Setup { mut app, root, proj, cfg } = setup("agent_delete_set");
    let ops = cfg.join("command-sets/ops.toml");
    let before = read(&ops);

    refused(&mut app, "commands.delete_set", json!({ "set": "ops" }), "missing `confirm`");
    refused(&mut app, "commands.delete_set", json!({ "set": "ops", "confirm": false }), "confirm: true");
    refused(&mut app, "commands.delete_set", json!({ "set": "Project", "confirm": true }), "only a named Set");
    refused(&mut app, "commands.delete_set", json!({ "set": "My commands", "confirm": true }), "only a named Set");
    refused(&mut app, "commands.delete_set", json!({ "set": "nope", "confirm": true }), "no Command Set");
    assert_eq!(read(&ops), before);
    assert!(cfg.join("commands.toml").exists() && proj.join(".logviewer/commands.toml").exists());

    let out = agent(&mut app, "commands.delete_set", json!({ "set": "ops", "confirm": true })).unwrap();
    assert_eq!(out, json!({ "deleted": "ops", "commands": 1 }));
    assert!(!ops.exists());
    assert!(says(&app, "test: Deleted ops and its commands, in every Project"), "{:?}", texts(&app));
    press(&mut app, "undo");
    assert_eq!(read(&ops), before);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_exports_a_set_and_only_the_user_replaces_the_file() {
    let _serial = crate::serial();
    let downloads = std::env::temp_dir().join(format!("log_nsh_agent_export_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&downloads);
    std::fs::create_dir_all(&downloads).unwrap();
    // SAFETY: set before the engine starts; every test here holds `serial()`.
    unsafe { std::env::set_var("LOG_NSH_DOWNLOAD_DIR", &downloads) };
    vt::enable();
    let Setup { mut app, root, proj, cfg } = setup("agent_export");
    let ops = read(&cfg.join("command-sets/ops.toml"));
    let saved = downloads.join("ops.toml");

    let out = agent(&mut app, "commands.export_set", json!({ "set": "ops" })).unwrap();
    assert_eq!(out, json!({ "set": "ops", "path": saved.display().to_string() }));
    assert_eq!(read(&saved), ops);
    assert!(says(&app, "test: Saved ops.toml to Downloads"), "{:?}", texts(&app));

    // A file of that name: left as it is for an agent, replaced by the user's Export file….
    std::fs::write(&saved, "theirs").unwrap();
    refused(&mut app, "commands.export_set", json!({ "set": "ops" }), "already there");
    assert_eq!(read(&saved), "theirs");
    menu_of(&mut app, "cmds-set-ops", "Export file…");
    assert_eq!(read(&saved), ops);

    // The Project's and My commands too, as in their menus.
    let out = agent(&mut app, "commands.export_set", json!({ "set": "Project" })).unwrap();
    assert_eq!(out["path"], downloads.join("shop.toml").display().to_string(), "{out}");
    assert_eq!(read(&downloads.join("shop.toml")), read(&proj.join(".logviewer/commands.toml")));
    std::fs::remove_file(cfg.join("commands.toml")).unwrap();
    refused(&mut app, "commands.export_set", json!({ "set": "My commands" }), "no file yet");
    refused(&mut app, "commands.export_set", json!({ "set": "nope" }), "no Command Set");
    assert_eq!(std::fs::read_dir(&downloads).unwrap().count(), 2, "nothing else written");

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&downloads);
}
