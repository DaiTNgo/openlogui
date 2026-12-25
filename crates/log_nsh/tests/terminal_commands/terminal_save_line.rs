//! "Save as command" on a line typed in the Terminal (headless, over a
//! `FakeRemote`; tickets save-typed-lines): the command does what the line
//! did, in the folder where it was typed.

use crate::shell_remote::*;
use nsh_testing::Headless;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const API: &str = "/var/log/api/api.log";

/// The app on a Live Log Space of prod-2.
fn on_prod2(test: &str) -> (Headless, PathBuf, Arc<ShellRemote>) {
    let r = ShellRemote::new();
    r.fake.put(API, "2026-12-08 10:00:01.000 INFO api starting\n");
    let (mut app, root) = start_app(test, "liveWindow\t20\n", &r);
    follow(&mut app, API);
    (app, root, r)
}

/// My commands, as their file has them.
fn mine(root: &Path) -> String {
    std::fs::read_to_string(root.join("cfg/commands.toml")).unwrap_or_default()
}

#[test]
fn a_saved_line_runs_in_the_folder_it_was_typed_in() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_folder");
    enter(&mut app, "!cd ~/app");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 ~/app ›"));
    run(&mut app, "!deploy staging", "ran: deploy staging");
    // Where the shell goes after does not matter.
    settle(&mut app, 700);
    enter(&mut app, "!cd /tmp");
    until(&mut app, "the prompt says the next folder", |a| has(a, "prod-2 /tmp ›"));

    // The console: `!cd ~/app`, its result, then the line.
    app.press("id:term-save-2").unwrap();
    settle(&mut app, 150);
    app.press("id:term-save-do").unwrap();
    until(&mut app, "saved", |_| mine(&root).contains("name = \"deploy\""));
    assert!(mine(&root).contains("run = \"cd ~/app && deploy staging\""), "{}", mine(&root));

    settle(&mut app, 700);
    enter(&mut app, "/deploy");
    until(&mut app, "it runs there", |_| r.ran("cd ~/app && deploy staging"));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_line_that_ran_on_its_own_is_saved_as_typed() {
    let _serial = crate::serial();
    let (mut app, root, r) = on_prod2("terminal_save_own");
    enter(&mut app, "!cd /srv");
    until(&mut app, "the prompt says the folder", |a| has(a, "prod-2 /srv ›"));
    // No shell to be had: the line does not run in /srv.
    r.fake.set_down(true);
    r.fake.drop_shells();
    settle(&mut app, 100);
    run(&mut app, "!deploy staging", "Could not open a shell on prod-2 (Network is unreachable); this command runs on its own");
    r.fake.set_down(false);
    app.press("id:term-save-2").unwrap();
    settle(&mut app, 150);
    app.press("id:term-save-do").unwrap();
    until(&mut app, "saved", |_| mine(&root).contains("run = \"deploy staging\""));

    drop(app);
    let _ = std::fs::remove_dir_all(&root);
}
