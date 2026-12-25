//! What an agent does with Devices and Live Log Spaces that follow them (headless, `nsh-testing`, over a
//! `FakeRemote`; mcp-parity 05, 06 and 13): the Device's box holds in the Commands themselves, a change of a
//! Device's files needs `confirm: true`, and a file a Live Glob brought can be taken out.

use crate::agent_commands::{off_ui, run};
use crate::command_dialogs::{Setup, setup};
use log_core::device::{self, FakeRemote, Store};
use log_core::live::SourceCommand;
use log_nsh::mcp::status::testing::{Fake, set_fake};
use log_nsh::mcp::view_testing as vt;
use nsh_testing::Headless;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

const LINE: &str = "2026-12-08 10:00:01.000 INFO api starting\n";
const DIR: &str = "/var/log/glob/";
const OTHER: &str = "/srv/other.log";

/// Waits up to 5 s for `f`.
fn until(app: &mut Headless, what: &str, f: impl Fn(&mut Headless) -> bool) {
    for _ in 0..100 {
        if f(app) {
            return;
        }
        app.wait(Duration::from_millis(50)).unwrap();
    }
    panic!("never: {what}");
}

/// The app of `setup` over a fake with files, Allow control on, Allow devices off.
fn start(tag: &str) -> (Setup, Arc<FakeRemote>) {
    let fake = FakeRemote::new();
    for path in [format!("{DIR}a.log"), format!("{DIR}b.log"), OTHER.to_string()] {
        fake.put(&path, LINE);
    }
    device::set_remote(fake.clone() as Arc<dyn device::Remote>);
    vt::enable();
    let mut s = setup(tag);
    set_fake(Some(Fake::Run));
    off_ui(&mut s.app, vt::set_setting("mcpServer", "true"));
    off_ui(&mut s.app, vt::set_setting("mcpControl", "true"));
    (s, fake)
}

fn connect(app: &mut Headless, name: &'static str) {
    off_ui(app, vt::let_agents_use(name, true));
    run(app, None, "devices.connect", json!({ "device": name })).unwrap();
    until(app, "connected", |a| off_ui(a, vt::devices()).iter().any(|d| d.name == name && d.connected));
}

fn files(app: &mut Headless, id: u64) -> Vec<String> {
    let mut v = off_ui(app, vt::spaces()).into_iter().find(|s| s.id == id && s.loaded).map(|s| s.files).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn an_agent_changes_a_devices_files_only_when_allowed_and_confirmed() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, fake) = start("agent_dev_files");
    let a = &mut app;
    let mkdir = |confirm: bool| json!({ "device": "prod-2", "path": "/var/log/new", "confirm": confirm });

    let err = run(a, None, "devices.mkdir", mkdir(true)).unwrap_err();
    assert!(err.contains("Allow devices"), "{err}");
    off_ui(a, vt::set_setting("mcpDevices", "true"));
    let err = run(a, None, "devices.mkdir", mkdir(true)).unwrap_err();
    assert!(err.contains("not allowed for agents"), "{err}");
    connect(a, "prod-2");

    let (log, renamed) = (format!("{DIR}a.log"), format!("{DIR}old.log"));
    for (id, args) in [
        ("devices.mkdir", mkdir(false)),
        ("devices.new_file", json!({ "device": "prod-2", "path": "/var/log/new.txt", "confirm": false })),
        ("devices.rename", json!({ "device": "prod-2", "path": log, "new_name": "old.log", "confirm": false })),
        ("devices.delete_files", json!({ "device": "prod-2", "paths": [log], "confirm": false })),
    ] {
        let err = run(a, None, id, args).unwrap_err();
        assert!(err.contains("confirm: true"), "{id}: {err}");
    }
    a.wait(Duration::from_millis(300)).unwrap();
    assert!(fake.has(&log) && !fake.has("/var/log/new") && !fake.has("/var/log/new.txt"), "nothing changed");

    run(a, None, "devices.mkdir", mkdir(true)).unwrap();
    until(a, "the folder is made", |_| fake.has("/var/log/new"));
    run(a, None, "devices.new_file", json!({ "device": "prod-2", "path": "/var/log/new.txt", "confirm": true })).unwrap();
    until(a, "the file is made", |_| fake.has("/var/log/new.txt"));
    run(a, None, "devices.rename", json!({ "device": "prod-2", "path": log, "new_name": "old.log", "confirm": true })).unwrap();
    until(a, "renamed", |_| fake.has(&renamed) && !fake.has(&log));
    run(a, None, "devices.delete_files", json!({ "device": "prod-2", "paths": [renamed], "confirm": true })).unwrap();
    until(a, "deleted", |_| !fake.has(&renamed));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_sets_an_adb_devices_logcat_defaults() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, _fake) = start("agent_dev_logcat");
    let a = &mut app;
    run(a, None, "devices.add", json!({ "name": "phone", "kind": "adb", "adb_serial": "R58N" })).unwrap();
    let saved = || Store::load().devices().into_iter().find(|d| d.name == "phone").expect("saved").logcat_buffers;

    run(a, None, "devices.edit", json!({ "device": "phone", "logcat_buffers": ["radio", "main"] })).unwrap();
    assert_eq!(saved(), ["main", "radio"]);
    let err = run(a, None, "devices.edit", json!({ "device": "phone", "logcat_buffers": ["mian"] })).unwrap_err();
    assert!(err.contains("no logcat buffer \"mian\""), "{err}");
    assert_eq!(saved(), ["main", "radio"], "unchanged");
    let err = run(a, None, "devices.edit", json!({ "device": "prod-2", "logcat_buffers": ["main"] })).unwrap_err();
    assert!(err.contains("ADB"), "{err}");

    // The default app is a Device Variable: Allow devices.
    let err = run(a, None, "devices.edit", json!({ "device": "phone", "logcat_app": "com.example.maps" })).unwrap_err();
    assert!(err.contains("Allow devices"), "{err}");
    off_ui(a, vt::set_setting("mcpDevices", "true"));
    run(a, None, "devices.edit", json!({ "device": "phone", "logcat_app": "com.example.maps" })).unwrap();
    let phone = off_ui(a, vt::devices()).into_iter().find(|d| d.name == "phone").unwrap();
    assert!(phone.variables.iter().any(|(_, v)| v == "com.example.maps"), "{phone:?}");

    // A Logcat read with a name no Logcat has is refused too, not read without it.
    off_ui(a, vt::let_agents_use("phone", true));
    let err = run(a, None, "live.open_last_boot", json!({ "device": "phone", "buffers": ["mian"] })).unwrap_err();
    assert!(err.contains("no logcat buffer \"mian\""), "{err}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_agent_takes_out_a_file_a_live_glob_brought_and_opens_it_again_only_when_every_device_is_allowed() {
    let _serial = crate::serial();
    let (Setup { mut app, root, .. }, fake) = start("agent_dev_glob");
    let a = &mut app;
    off_ui(a, vt::set_setting("mcpDevices", "true"));
    connect(a, "prod-2");
    connect(a, "stg-1");
    let before = off_ui(a, vt::space_ids());
    run(a, None, "devices.follow_logs", json!({ "device": "prod-2", "path": DIR })).unwrap();
    let new_space = |a: &mut Headless| off_ui(a, vt::spaces()).into_iter().find(|s| !before.contains(&s.id) && s.live).map(|s| s.id);
    until(a, "the Live Glob is followed", |a| new_space(a).is_some_and(|id| files(a, id) == ["a.log", "b.log"]));
    let id = new_space(a).unwrap();

    // Its glob is listed; not watched, it does not bring the file back.
    let glob = format!("{DIR}*.log");
    let out = run(a, None, "live.sources", Value::Null).unwrap();
    assert_eq!(out["globs"], json!([{ "glob": glob, "device": "prod-2", "watching": true }]), "{out}");
    run(a, None, "live.watch_glob", json!({ "glob": glob, "on": false })).unwrap();
    let out = run(a, None, "live.sources", Value::Null).unwrap();
    assert_eq!(out["globs"][0]["watching"], false, "{out}");

    // One source, two files: the second is one of them.
    let at = off_ui(a, vt::spaces()).into_iter().find(|s| s.id == id).unwrap().files.iter().position(|f| f == "b.log").unwrap();
    let out = run(a, None, "log_space.remove_file", json!({ "space": id, "file": at })).unwrap();
    assert_eq!(out["removed"], "b.log", "{out}");
    until(a, "b.log went", |a| files(a, id) == ["a.log"]);
    assert!(fake.told(&format!("{DIR}b.log")).contains(&SourceCommand::Close), "no longer followed");
    let err = run(a, None, "log_space.remove_file", json!({ "space": id, "file": 0 })).unwrap_err();
    assert!(err.contains("one file"), "{err}");

    // A file of a second Device joins; the box of a Device holds for what reads more of it.
    off_ui(a, vt::let_agents_use("stg-1", false));
    let follow = json!({ "device": "stg-1", "paths": [OTHER] });
    let err = run(a, None, "live.follow_other", follow.clone()).unwrap_err();
    assert!(err.contains("\"stg-1\" is not allowed"), "{err}");
    off_ui(a, vt::let_agents_use("stg-1", true));
    run(a, None, "live.follow_other", follow).unwrap();
    until(a, "other.log joined", |a| files(a, id) == ["a.log", "other.log"]);
    off_ui(a, vt::let_agents_use("stg-1", false));
    let err = run(a, None, "live.load_more", json!({ "lines": 10 })).unwrap_err();
    assert!(err.contains("\"stg-1\" is not allowed"), "{err}");

    // Closed, showing it connects to both Devices: refused for the second one alone.
    off_ui(a, vt::close_user_tab(id));
    until(a, "it reads nothing", |a| !off_ui(a, vt::is_loaded(id)));
    let err = run(a, None, "workspace.show", json!({ "space": id })).unwrap_err();
    assert!(err.contains("\"stg-1\" is not allowed"), "{err}");
    assert!(!off_ui(a, vt::is_loaded(id)), "not opened");
    off_ui(a, vt::let_agents_use("stg-1", true));
    run(a, None, "workspace.show", json!({ "space": id })).unwrap();
    until(a, "open again without b.log", |a| files(a, id) == ["a.log", "other.log"]);

    // Left and Dormant, Next Tab would connect again too.
    off_ui(a, vt::set_setting("warmBudget", "0"));
    run(a, None, "workspace.switch_tab", json!({ "index": 0 })).unwrap();
    a.wait(std::time::Duration::from_millis(1500)).unwrap();
    off_ui(a, vt::let_agents_use("stg-1", false));
    let err = run(a, None, "workspace.next_tab", Value::Null).unwrap_err();
    assert!(err.contains("\"stg-1\" is not allowed"), "{err}");
    off_ui(a, vt::let_agents_use("stg-1", true));
    run(a, None, "workspace.next_tab", Value::Null).unwrap();
    let _ = std::fs::remove_dir_all(&root);
}
